//! The modern renderer: the world `daggerfall::scene` reads out of the
//! game each frame, drawn on the GPU (wgpu) at any size, behind the
//! original's own interface. It only reads the scene: the game is the
//! original's either way.
//!
//! The pictures stay palette indices (a 256 x 256 layer each of an R8 array,
//! fetched exactly and wrapped by their own size), the palette and the
//! light's shade row are 256-entry lookups, so the colours are the
//! original's; positions go to the GPU relative to the camera (worked out in
//! f64: the world's coordinates run to 30 million) and through the
//! original's own view matrix and projection, so the picture lines up with
//! the original's frame. The original's sky (its screen before the view) is
//! the background; what it drew after the view (the interface, the hands,
//! text, rain) and the rows below the view are laid over the result.
//!
//! The lighting (on unless `lit` is off: then the original's shade rows):
//! each texel's palette colour in linear light, lit by the game's own sun
//! (the direction the sky works out, 1985C8) by each surface's facing,
//! with shadows from a 2048 x 2048 map of the sun's view about the camera
//! (billboards turned to the sun there, cut out by their clear texels),
//! and a sky light; the exposure set so the ground comes out as bright as
//! the original's light row makes it, and the distance hazed towards the
//! horizon's colour in the original's sky. GPU_SHADOW_DEBUG=1 shows the
//! sunlit share (red) and the sun's depth (green) instead.

use std::collections::HashMap;

use daggerfall::scene::{Pictures, Scene};
use wgpu::util::DeviceExt;

/// The loaded cells' trees, each with the tile it stands on.
type Trees = Vec<(daggerfall::scene::Billboard, (i64, i64))>;

/// A layer's size in texels.
const LAYER: u32 = 256;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vert {
    pos: [f32; 3],
    uv: [f32; 2],
    layer: u32,
    /// The picture's width | height << 16.
    size: u32,
    /// Bit 0: colour 0 is clear (a billboard); bit 1: unshaded.
    flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    /// xs, xc / 256, ys, yc / 256.
    proj: [f32; 4],
    view0: [f32; 4],
    view1: [f32; 4],
    view2: [f32; 4],
    /// near, far, shade on (1), unused.
    misc: [f32; 4],
    /// Added to every position (the ground's origin less the camera).
    offset: [f32; 4],
    /// Toward the sun (normalized), and its strength (0 below the horizon).
    sun: [f32; 4],
    /// Ambient, exposure, lit (1: the modern lighting; 0 the original's
    /// shade rows), unused.
    light: [f32; 4],
    /// The haze's colour (linear) and density per world unit.
    fog: [f32; 4],
    /// The sun's view for the shadows: its right, up (each over the
    /// covered half-width) and forward (over twice the depth range) axes.
    sh_r: [f32; 4],
    sh_u: [f32; 4],
    sh_f: [f32; 4],
    /// w: the scene's light level (gamma, 1 the day's).
    lamp: [f32; 4],
    /// The scene's point lights (camera-relative position, reach in w),
    /// their strengths in `light_k`, and how many.
    lights: [[f32; 4]; 16],
    light_k: [[f32; 4]; 4],
    nlights: [u32; 4],
}

/// The shadows' map size, and the half-width and depth they cover (world
/// units about the camera).
const SHADOW: u32 = 2048;
const SHADOW_HALF: f32 = 6000.0;
const SHADOW_DEPTH: f32 = 40000.0;

const SHADER: &str = r#"
struct U { proj: vec4<f32>, view0: vec4<f32>, view1: vec4<f32>, view2: vec4<f32>, misc: vec4<f32>, offset: vec4<f32>,
            sun: vec4<f32>, light: vec4<f32>, fog: vec4<f32>,
            sh_r: vec4<f32>, sh_u: vec4<f32>, sh_f: vec4<f32>, lamp: vec4<f32>,
            lights: array<vec4<f32>, 16>, light_k: array<vec4<f32>, 4>, nlights: vec4<u32> };
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var pics: texture_2d_array<u32>;
@group(0) @binding(2) var pal: texture_2d<f32>;
@group(0) @binding(3) var shade: texture_2d<u32>;
@group(0) @binding(4) var screen: texture_2d<u32>;
@group(0) @binding(5) var mask: texture_2d<u32>;
@group(0) @binding(6) var shadow_map: texture_depth_2d;
@group(0) @binding(7) var shadow_cmp: sampler_comparison;

// a camera-relative point in the sun's view: x, y in -1..1, depth 0..1
fn sun_space(p: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(dot(p, u.sh_r.xyz) * u.sh_r.w, dot(p, u.sh_u.xyz) * u.sh_u.w, 0.5 + dot(p, u.sh_f.xyz) * u.sh_f.w);
}

// how much of the sun reaches p (3 x 3 filtered)
fn sunlit(p: vec3<f32>, n: vec3<f32>) -> f32 {
    let s = sun_space(p + n * 12.0);
    if (abs(s.x) > 0.98 || abs(s.y) > 0.98) {
        return 1.0;
    }
    let uv = vec2<f32>(s.x * 0.5 + 0.5, 0.5 - s.y * 0.5);
    let texel = 1.0 / 2048.0;
    var lit = 0.0;
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            lit += textureSampleCompareLevel(shadow_map, shadow_cmp, uv + vec2<f32>(f32(dx), f32(dy)) * texel, s.z - 0.0005);
        }
    }
    return lit / 9.0;
}

@vertex
fn vs_shadow(@location(0) pos: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) layer: u32,
             @location(3) size: u32, @location(4) flags: u32) -> VOut {
    let p = pos + u.offset.xyz;
    let s = sun_space(p);
    var o: VOut;
    o.clip = vec4<f32>(s.x, s.y, s.z, 1.0);
    o.uv = uv;
    o.wp = p;
    o.layer = layer;
    o.size = size;
    o.flags = flags;
    return o;
}

@fragment
fn fs_shadow(i: VOut) {
    if ((i.flags & 1u) != 0u) {
        let w = i32(i.size & 0xFFFFu);
        let h = i32(i.size >> 16u);
        let tx = ((i32(floor(i.uv.x)) % w) + w) % w;
        let ty = ((i32(floor(i.uv.y)) % h) + h) % h;
        if (textureLoad(pics, vec2<i32>(tx, ty), i32(i.layer), 0).r == 0u) {
            discard;
        }
    }
}

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) layer: u32,
    @location(2) @interpolate(flat) size: u32,
    @location(3) @interpolate(flat) flags: u32,
    @location(4) wp: vec3<f32>,
};

@vertex
fn vs(@location(0) pos: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) layer: u32,
      @location(3) size: u32, @location(4) flags: u32) -> VOut {
    let p = pos + u.offset.xyz;
    let v = vec3<f32>(dot(u.view0.xyz, p), dot(u.view1.xyz, p), dot(u.view2.xyz, p));
    let n = u.misc.x;
    let f = u.misc.y;
    var o: VOut;
    // the original's projection: column = x xs / z + xc, row = y ys / z + yc
    // over a 320 x 200 frame
    o.clip = vec4<f32>(
        (v.x * u.proj.x + (u.proj.y - 160.0) * v.z) / 160.0,
        (100.0 * v.z - (v.y * u.proj.z + u.proj.w * v.z)) / 100.0,
        // reverse depth: n / z, 1 at the near plane falling to 0 far off
        n,
        v.z);
    o.uv = uv;
    o.wp = p;
    o.layer = layer;
    o.size = size;
    o.flags = flags;
    return o;
}

fn colour(i: u32, flags: u32) -> vec4<f32> {
    var k = i;
    if (u.misc.z > 0.5 && (flags & 2u) == 0u) {
        k = textureLoad(shade, vec2<i32>(i32(i), 0), 0).r;
    }
    return textureLoad(pal, vec2<i32>(i32(k), 0), 0);
}

@fragment
fn fs(i: VOut) -> @location(0) vec4<f32> {
    // the surface's facing from the position's change across the pixel
    // (before any discard: derivatives want every pixel of the quad)
    let geo = cross(dpdx(i.wp), dpdy(i.wp));
    var base: vec3<f32>;
    if ((i.flags & 4u) != 0u) {
        // a colour of its own (the coarse land): r, g, b in `size`
        base = vec3<f32>(f32(i.size & 0xFFu), f32((i.size >> 8u) & 0xFFu), f32((i.size >> 16u) & 0xFFu)) / 255.0;
    } else {
        let w = i32(i.size & 0xFFFFu);
        let h = i32(i.size >> 16u);
        let tx = ((i32(floor(i.uv.x)) % w) + w) % w;
        let ty = ((i32(floor(i.uv.y)) % h) + h) % h;
        let t = textureLoad(pics, vec2<i32>(tx, ty), i32(i.layer), 0).r;
        if ((i.flags & 1u) != 0u && t == 0u) {
            discard;
        }
        if (u.light.z < 0.5) {
            return colour(t, i.flags);
        }
        base = textureLoad(pal, vec2<i32>(i32(t), 0), 0).rgb;
    }
    let albedo = pow(base, vec3<f32>(2.2));
    var n: vec3<f32>;
    if ((i.flags & 1u) != 0u) {
        // a billboard: lit as facing up and towards the eye
        n = normalize(vec3<f32>(0.0, -0.7, 0.0) - 0.3 * normalize(i.wp));
    } else {
        n = normalize(geo);
        if (dot(n, i.wp) > 0.0) {
            n = -n;
        }
    }
    var diffuse = max(dot(n, u.sun.xyz), 0.0) * u.sun.w;
    if (u.misc.w > 0.5) {
        let sp = sun_space(i.wp);
        return vec4<f32>(sunlit(i.wp, n), sp.z, 0.5 + 0.5 * sp.x, 1.0);
    }
    if (diffuse > 0.0) {
        diffuse *= sunlit(i.wp, n);
    }
    let ambient = u.light.x * (0.85 + 0.15 * max(-n.y, 0.0));
    // the game's lights (the player's own among them) as 155610 adds
    // them: count x 256 / distance shade levels within their reach, here in
    // linear light over the scene's level, eased off near the reach, warm
    let g = u.lamp.w;
    var point = vec3<f32>(0.0);
    for (var k = 0u; k < u.nlights.x; k++) {
        let l = u.lights[k];
        let to = l.xyz - i.wp;
        let d = max(length(to), 16.0);
        let edge = clamp((l.w - d) / (0.25 * l.w), 0.0, 1.0);
        // (a quarter of 155610's sum for flats: the walls' generated light
        // routines light them so, by the original's pictures)
        let add = u.light_k[k / 4u][k % 4u] * 256.0 / d / 31.0 * edge * 0.25;
        let delta = pow(min(g + add, 2.03), 2.2) - pow(g, 2.2);
        point += vec3<f32>(1.0, 0.8, 0.6) * delta / max(u.light.y, 1e-4) * max(dot(n, to / d), 0.3);
    }
    var c = albedo * (vec3<f32>(ambient + diffuse) + point) * u.light.y;
    if ((i.flags & 1u) != 0u) {
        // a billboard keeps the original's level for flats (full where it
        // draws them unshaded), the sun only shading it a little
        let level = select(u.light.w, 1.0, (i.flags & 2u) != 0u);
        c = albedo * level * (0.85 + 0.15 * diffuse / max(u.sun.w, 0.001));
    }
    let d = length(i.wp);
    c = mix(c, u.fog.rgb, 1.0 - exp(-d * u.fog.w));
    return vec4<f32>(pow(c, vec3<f32>(1.0 / 2.2)), 1.0);
}

// the full-screen passes: the original's screen (its sky behind, its
// interface over) by the mask
struct SOut { @builtin(position) clip: vec4<f32>, @location(0) at: vec2<f32> };

@vertex
fn vs_screen(@builtin(vertex_index) k: u32) -> SOut {
    let p = vec2<f32>(f32((k << 1u) & 2u), f32(k & 2u));
    var o: SOut;
    o.clip = vec4<f32>(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
    o.at = p * vec2<f32>(320.0, 200.0);
    return o;
}

@fragment
fn fs_sky(i: SOut) -> @location(0) vec4<f32> {
    let p = vec2<i32>(i32(i.at.x), i32(i.at.y));
    return textureLoad(pal, vec2<i32>(i32(textureLoad(screen, p, 0).r), 0), 0);
}

@fragment
fn fs_over(i: SOut) -> @location(0) vec4<f32> {
    let p = vec2<i32>(i32(i.at.x), i32(i.at.y));
    if (textureLoad(mask, p, 0).r == 0u) {
        discard;
    }
    return textureLoad(pal, vec2<i32>(i32(textureLoad(screen, p, 0).r), 0), 0);
}
"#;

pub struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    world: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    shadow_map: wgpu::Texture,
    no_shadow: wgpu::Texture,
    shadow_cmp: wgpu::Sampler,
    sky: wgpu::RenderPipeline,
    over: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    pics: wgpu::Texture,
    layers: HashMap<u32, (u32, u32)>,
    max_layers: u32,
    pal: wgpu::Texture,
    shade: wgpu::Texture,
    sky_tex: wgpu::Texture,
    over_tex: wgpu::Texture,
    mask_tex: wgpu::Texture,
    uniforms: wgpu::Buffer,
    ground_uniforms: wgpu::Buffer,
    /// The ground's mesh for its maps' fingerprint: vertices, count, origin.
    ground: Option<(u64, wgpu::Buffer, u32, [f64; 3])>,
    /// The coarse land's, likewise (its key with the ground's).
    land: Option<(u64, wgpu::Buffer, u32, [f64; 3])>,
    land_uniforms: wgpu::Buffer,
    /// The loaded cells' trees for the ground's key.
    trees: Option<(u64, Trees)>,
    /// The depth buffer, kept while the size stays.
    depth: Option<wgpu::Texture>,
    pictures: Pictures,
    format: wgpu::TextureFormat,
    /// The modern lighting (else the original's shade rows).
    pub lit: bool,
}

fn tex(device: &wgpu::Device, w: u32, h: u32, layers: u32, format: wgpu::TextureFormat) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: layers },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn write(queue: &wgpu::Queue, t: &wgpu::Texture, layer: u32, w: u32, h: u32, bpp: u32, data: &[u8]) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo { texture: t, mip_level: 0, origin: wgpu::Origin3d { x: 0, y: 0, z: layer }, aspect: wgpu::TextureAspect::All },
        data,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * bpp), rows_per_image: Some(h) },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
}

impl Gpu {
    /// A renderer on the system's GPU drawing into `format` targets; None
    /// without one.
    pub fn new(instance: &wgpu::Instance, surface: Option<&wgpu::Surface>, format: wgpu::TextureFormat) -> Option<Gpu> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface,
            force_fallback_adapter: false,
        }))?;
        let max_layers = adapter.limits().max_texture_array_layers.min(2048);
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: None,
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits { max_texture_array_layers: max_layers, ..wgpu::Limits::default() },
                memory_hints: wgpu::MemoryHints::Performance,
            },
            None,
        ))
        .ok()?;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
        let entry = |binding: u32, ty: wgpu::BindingType| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        };
        let utex = |dim| wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Uint, view_dimension: dim, multisampled: false };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                entry(0, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }),
                entry(1, utex(wgpu::TextureViewDimension::D2Array)),
                entry(2, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }),
                entry(3, utex(wgpu::TextureViewDimension::D2)),
                entry(4, utex(wgpu::TextureViewDimension::D2)),
                entry(5, utex(wgpu::TextureViewDimension::D2)),
                entry(6, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }),
                entry(7, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison)),
            ],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[&layout], push_constant_ranges: &[] });
        let depth = |write: bool, cmp| {
            Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: write,
                depth_compare: cmp,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            })
        };
        let attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Uint32, 3 => Uint32, 4 => Uint32];
        let vbuf = [wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Vert>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &attrs }];
        let target = [Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })];
        let pipeline = |vs: &str, fs: &str, buffers: &[wgpu::VertexBufferLayout], depth_stencil| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: None,
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &module, entry_point: Some(vs), compilation_options: Default::default(), buffers },
                fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some(fs), compilation_options: Default::default(), targets: &target }),
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            })
        };
        let world = pipeline("vs", "fs", &vbuf, depth(true, wgpu::CompareFunction::Greater));
        let shadow = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_shadow"), compilation_options: Default::default(), buffers: &vbuf },
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs_shadow"), compilation_options: Default::default(), targets: &[] }),
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 },
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let depth_tex = |size: u32, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage,
                view_formats: &[],
            })
        };
        let shadow_map = depth_tex(SHADOW, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING);
        let no_shadow = depth_tex(1, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING);
        let shadow_cmp = device.create_sampler(&wgpu::SamplerDescriptor {
            compare: Some(wgpu::CompareFunction::LessEqual),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let sky = pipeline("vs_screen", "fs_sky", &[], depth(false, wgpu::CompareFunction::Always));
        let over = pipeline("vs_screen", "fs_over", &[], depth(false, wgpu::CompareFunction::Always));
        let pics = tex(&device, LAYER, LAYER, max_layers, wgpu::TextureFormat::R8Uint);
        let pal = tex(&device, 256, 1, 1, wgpu::TextureFormat::Rgba8Unorm);
        let shade = tex(&device, 256, 1, 1, wgpu::TextureFormat::R8Uint);
        let sky_tex = tex(&device, 320, 200, 1, wgpu::TextureFormat::R8Uint);
        let over_tex = tex(&device, 320, 200, 1, wgpu::TextureFormat::R8Uint);
        let mask_tex = tex(&device, 320, 200, 1, wgpu::TextureFormat::R8Uint);
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let ground_uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // the dummy shadow map cleared to "nothing in the way"
        {
            let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
            let v = no_shadow.create_view(&wgpu::TextureViewDescriptor::default());
            enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &v,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            queue.submit([enc.finish()]);
        }
        let land_uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Some(Gpu {
            depth: None,
            trees: None,
            land: None,
            land_uniforms,
            shadow,
            shadow_map,
            no_shadow,
            shadow_cmp,
            ground_uniforms,
            ground: None,
            device,
            queue,
            world,
            sky,
            over,
            layout,
            pics,
            layers: HashMap::new(),
            max_layers,
            pal,
            shade,
            sky_tex,
            over_tex,
            mask_tex,
            uniforms,
            pictures: Pictures::default(),
            format,
            lit: true,
        })
    }

    /// The layer holding picture `pic`, uploaded the first time (all layers
    /// dropped when they run out); its (layer, width | height << 16).
    fn layer(&mut self, pic: u32) -> Option<(u32, u32)> {
        if let Some(&l) = self.layers.get(&pic) {
            return Some(l);
        }
        let p = self.pictures.get(pic)?.clone();
        if self.layers.len() as u32 >= self.max_layers {
            self.layers.clear();
        }
        let layer = self.layers.len() as u32;
        let (w, h) = (p.w.min(256) as u32, p.h.min(256) as u32);
        let px: Vec<u8> = (0..h as usize).flat_map(|y| p.px[y * p.w..y * p.w + w as usize].to_vec()).collect();
        write(&self.queue, &self.pics, layer, w, h, 1, &px);
        let l = (layer, w | h << 16);
        self.layers.insert(pic, l);
        Some(l)
    }

    /// The scene's triangles and billboards as vertices relative to the
    /// camera.
    /// `toward`: the billboards turned to face that way (the sun, for its
    /// shadows) instead of the camera.
    fn vertices(&mut self, sc: &Scene, toward: Option<[f32; 3]>) -> Vec<Vert> {
        let c = sc.camera.pos;
        let rel = |p: [f32; 3]| [(p[0] as f64 - c[0]) as f32, (p[1] as f64 - c[1]) as f32, (p[2] as f64 - c[2]) as f32];
        let mut out = Vec::with_capacity(sc.triangles.len() + sc.billboards.len() * 6);
        for t in sc.triangles.chunks(3) {
            let Some((layer, size)) = self.layer(t[0].pic) else { continue };
            for v in t {
                out.push(Vert { pos: rel(v.pos), uv: v.uv, layer, size, flags: 0 });
            }
        }
        // the camera's right and up in the world, for the billboards
        let inv = invert(&sc.camera.view);
        let axis = |v: [f64; 3]| -> [f64; 3] {
            let r = [0, 1, 2].map(|i| inv[i][0] * v[0] + inv[i][1] * v[1] + inv[i][2] * v[2]);
            let n = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt().max(1e-9);
            r.map(|x| x / n)
        };
        let right = axis([1.0, 0.0, 0.0]);
        let up = axis([0.0, -1.0, 0.0]);
        let flat_right = {
            let n = (right[0] * right[0] + right[2] * right[2]).sqrt().max(1e-9);
            [right[0] / n, 0.0, right[2] / n]
        };
        // facing the sun: across its direction on the level
        let (right, flat_right) = match toward {
            Some(d) => {
                let n = ((d[0] * d[0] + d[2] * d[2]) as f64).sqrt();
                let across = if n < 1e-6 { flat_right } else { [-d[2] as f64 / n, 0.0, d[0] as f64 / n] };
                (across, across)
            }
            None => (right, flat_right),
        };
        let bflags = if sc.flats_unlit { 3 } else { 1 };
        // the loaded cells' trees past the original's own 32 x 32 tiles
        // (those are in its queue), within 1200 m
        let mut extra = Vec::new();
        if let Some(g) = &sc.ground {
            if self.trees.as_ref().is_none_or(|t| t.0 != g.key) {
                self.trees = Some((g.key, g.trees()));
            }
            let zz = g.origin_z - c[2];
            // 13E8C8's first cell: 16 back from the camera's each way
            let fx = (((c[0] as i64) >> 8) as u8).wrapping_sub(0x10);
            let fz = (((zz as i64) >> 8) as u8).wrapping_sub(0x10);
            for (b, (tx, tz)) in &self.trees.as_ref().unwrap().1 {
                if (*tx as u8).wrapping_sub(fx) < 0x20 && (*tz as u8).wrapping_sub(fz) < 0x20 {
                    continue;
                }
                let (dx, dz) = (b.pos[0] as f64 - c[0], b.pos[2] as f64 - c[2]);
                // the shadows want only those their map covers
                let reach = if toward.is_some() { SHADOW_HALF as f64 * 1.5 } else { 48_000.0 };
                if dx * dx + dz * dz < reach * reach {
                    extra.push(*b);
                }
            }
        }
        for b in sc.billboards.iter().chain(extra.iter()) {
            let Some((layer, size)) = self.layer(b.pic) else { continue };
            let Some(p) = self.pictures.get(b.pic) else { continue };
            let k = (b.scale as f64 + p.scale as f64) / 256.0;
            let (w, h) = (p.w as f64 * k, p.h as f64 * k);
            let (pw, ph) = (p.w as f32, p.h as f32);
            let base = [b.pos[0] as f64, b.pos[1] as f64, b.pos[2] as f64];
            let (ax, (bot, top)) = if b.upright {
                (flat_right, ([0.0, 0.0, 0.0], [0.0, -h, 0.0]))
            } else {
                (right, ([-up[0] * h / 2.0, -up[1] * h / 2.0, -up[2] * h / 2.0], [up[0] * h / 2.0, up[1] * h / 2.0, up[2] * h / 2.0]))
            };
            let corner = |s: f64, v: [f64; 3]| -> [f32; 3] {
                let p = [base[0] + ax[0] * s * w / 2.0 + v[0], base[1] + ax[1] * s * w / 2.0 + v[1], base[2] + ax[2] * s * w / 2.0 + v[2]];
                rel([p[0] as f32, p[1] as f32, p[2] as f32])
            };
            let q = [
                Vert { pos: corner(-1.0, top), uv: [0.0, 0.0], layer, size, flags: bflags },
                Vert { pos: corner(1.0, top), uv: [pw - 0.001, 0.0], layer, size, flags: bflags },
                Vert { pos: corner(-1.0, bot), uv: [0.0, ph - 0.001], layer, size, flags: bflags },
                Vert { pos: corner(1.0, bot), uv: [pw - 0.001, ph - 0.001], layer, size, flags: bflags },
            ];
            out.extend([q[0], q[1], q[2], q[1], q[3], q[2]]);
        }
        out
    }

    /// Draw `sc` into `view` (w x h), the original's final screen `screen`
    /// laid over where it drew after its view.
    pub fn draw(&mut self, sc: &Scene, screen: &[u8], view: &wgpu::TextureView, w: u32, h: u32) {
        let t0 = std::time::Instant::now();
        let verts = self.vertices(sc, None);
        let t_verts = t0.elapsed();
        if let Some(g) = &sc.ground {
            if self.ground.as_ref().is_none_or(|c| c.0 != g.key) {
                let (origin, mesh) = g.mesh();
                let mut vs = Vec::with_capacity(mesh.len());
                for v in &mesh {
                    let Some((layer, size)) = self.layer(v.pic) else { continue };
                    vs.push(Vert { pos: v.pos, uv: v.uv, layer, size, flags: 0 });
                }
                let buf = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: None,
                    contents: if vs.is_empty() { &[0u8; 32] } else { bytemuck::cast_slice(&vs) },
                    usage: wgpu::BufferUsages::VERTEX,
                });
                self.ground = Some((g.key, buf, vs.len() as u32, origin));
            }
        }
        if let Some(l) = &sc.land {
            let key = l.key ^ sc.ground.as_ref().map_or(0, |g| g.key).rotate_left(17);
            if self.land.as_ref().is_none_or(|c| c.0 != key) {
                let (origin, vs) = land_mesh(l, sc.ground.as_deref());
                let buf = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: None,
                    contents: if vs.is_empty() { &[0u8; 32] } else { bytemuck::cast_slice(&vs) },
                    usage: wgpu::BufferUsages::VERTEX,
                });
                self.land = Some((key, buf, vs.len() as u32, origin));
            }
        }
        let mut pal = [0u8; 1024];
        for i in 0..256 {
            for k in 0..3 {
                pal[i * 4 + k] = (sc.dac.get(i * 3 + k).copied().unwrap_or(0) as u32 * 255 / 63) as u8;
            }
            pal[i * 4 + 3] = 255;
        }
        write(&self.queue, &self.pal, 0, 256, 1, 4, &pal);
        if let Some(row) = &sc.shade_row {
            write(&self.queue, &self.shade, 0, 256, 1, 1, row);
        }
        let sky = if sc.before.len() == 64000 { sc.before.clone() } else { vec![0; 64000] };
        write(&self.queue, &self.sky_tex, 0, 320, 200, 1, &sky);
        let over = if screen.len() == 64000 { screen.to_vec() } else { vec![0; 64000] };
        write(&self.queue, &self.over_tex, 0, 320, 200, 1, &over);
        // the interface: what changed after the view, and the rows below it
        let rows = (2.0 * sc.camera.half_h).clamp(0.0, 200.0) as usize;
        let mask: Vec<u8> = (0..64000)
            .map(|i| (i / 320 >= rows || (sc.after.len() == 64000 && over[i] != sc.after[i])) as u8)
            .collect();
        write(&self.queue, &self.mask_tex, 0, 320, 200, 1, &mask);
        let v = &sc.camera.view;
        let u = Uniforms {
            proj: [sc.camera.proj[0] as f32, (sc.camera.proj[1] / 256.0) as f32, sc.camera.proj[2] as f32, (sc.camera.proj[3] / 256.0) as f32],
            view0: [v[0][0] as f32, v[0][1] as f32, v[0][2] as f32, 0.0],
            view1: [v[1][0] as f32, v[1][1] as f32, v[1][2] as f32, 0.0],
            view2: [v[2][0] as f32, v[2][1] as f32, v[2][2] as f32, 0.0],
            misc: [8.0, 2_000_000.0, if sc.shade_row.is_some() { 1.0 } else { 0.0 }, if std::env::var_os("GPU_SHADOW_DEBUG").is_some() { 1.0 } else { 0.0 }],
            offset: [0.0; 4],
            sun: [0.0; 4],
            light: [0.0; 4],
            fog: [0.0; 4],
            sh_r: [0.0; 4],
            sh_u: [0.0; 4],
            sh_f: [0.0; 4],
            lamp: [0.0; 4],
            lights: [[0.0; 4]; 16],
            light_k: [[0.0; 4]; 4],
            nlights: [0; 4],
        };
        let u = self.lighting(sc, u);
        self.queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&u));
        let sverts = if self.lit && u.sun[3] > 0.0 { self.vertices(sc, Some([u.sun[0], u.sun[1], u.sun[2]])) } else { Vec::new() };
        let ground = sc.ground.as_ref().and_then(|g| self.ground.as_ref().filter(|c| c.0 == g.key));
        if let Some((_, _, _, o)) = ground {
            let c = sc.camera.pos;
            let gu = Uniforms { offset: [(o[0] - c[0]) as f32, (o[1] - c[1]) as f32, (o[2] - c[2]) as f32, 0.0], ..u };
            self.queue.write_buffer(&self.ground_uniforms, 0, bytemuck::bytes_of(&gu));
        }
        let land = if sc.land.is_some() { self.land.as_ref() } else { None };
        if let Some((_, _, _, o)) = land {
            let c = sc.camera.pos;
            let lu = Uniforms { offset: [(o[0] - c[0]) as f32, (o[1] - c[1]) as f32, (o[2] - c[2]) as f32, 0.0], ..u };
            self.queue.write_buffer(&self.land_uniforms, 0, bytemuck::bytes_of(&lu));
        }
        let tv = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
        let pics_view = self.pics.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        let shadow_view = tv(&self.shadow_map);
        let no_shadow_view = tv(&self.no_shadow);
        let group = |uniforms: &wgpu::Buffer, screen: &wgpu::Texture, shadows: &wgpu::TextureView| {
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&pics_view) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&tv(&self.pal)) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&tv(&self.shade)) },
                    wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&tv(screen)) },
                    wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&tv(&self.mask_tex)) },
                    wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(shadows) },
                    wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::Sampler(&self.shadow_cmp) },
                ],
            })
        };
        let sunny = self.lit && u.sun[3] > 0.0;
        let lit_view = if sunny { &shadow_view } else { &no_shadow_view };
        let bind = group(&self.uniforms, &self.sky_tex, lit_view);
        let bind_ground = group(&self.ground_uniforms, &self.sky_tex, lit_view);
        let bind_land = group(&self.land_uniforms, &self.sky_tex, lit_view);
        let bind_over = group(&self.uniforms, &self.over_tex, lit_view);
        // the shadow pass binds the dummy map (the real one is its target)
        let sbind = group(&self.uniforms, &self.sky_tex, &no_shadow_view);
        let sbind_ground = group(&self.ground_uniforms, &self.sky_tex, &no_shadow_view);
        let vb = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: if verts.is_empty() { &[0u8; 32] } else { bytemuck::cast_slice(&verts) },
            usage: wgpu::BufferUsages::VERTEX,
        });
        if self.depth.as_ref().is_none_or(|d| (d.width(), d.height()) != (w, h)) {
            self.depth = Some(self.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            }));
        }
        let dview = tv(self.depth.as_ref().unwrap());
        let svb = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: if sverts.is_empty() { &[0u8; 32] } else { bytemuck::cast_slice(&sverts) },
            usage: wgpu::BufferUsages::VERTEX,
        });
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        if sunny {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &shadow_view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.shadow);
            if !sverts.is_empty() {
                pass.set_bind_group(0, &sbind, &[]);
                pass.set_vertex_buffer(0, svb.slice(..));
                pass.draw(0..sverts.len() as u32, 0..1);
            }
            if let Some((_, buf, n, _)) = ground {
                pass.set_bind_group(0, &sbind_ground, &[]);
                pass.set_vertex_buffer(0, buf.slice(..));
                pass.draw(0..*n, 0..1);
            }
        }
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &dview,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_bind_group(0, &bind, &[]);
            pass.set_pipeline(&self.sky);
            pass.draw(0..3, 0..1);
            if !verts.is_empty() {
                pass.set_pipeline(&self.world);
                pass.set_vertex_buffer(0, vb.slice(..));
                pass.draw(0..verts.len() as u32, 0..1);
            }
            if let Some((_, buf, n, _)) = ground {
                pass.set_bind_group(0, &bind_ground, &[]);
                pass.set_pipeline(&self.world);
                pass.set_vertex_buffer(0, buf.slice(..));
                pass.draw(0..*n, 0..1);
            }
            if let Some((_, buf, n, _)) = land {
                pass.set_bind_group(0, &bind_land, &[]);
                pass.set_pipeline(&self.world);
                pass.set_vertex_buffer(0, buf.slice(..));
                pass.draw(0..*n, 0..1);
            }
            pass.set_bind_group(0, &bind_over, &[]);
            pass.set_pipeline(&self.over);
            pass.draw(0..3, 0..1);
        }
        let t_enc = t0.elapsed();
        self.queue.submit([enc.finish()]);
        if std::env::var_os("GPU_TIMES").is_some() {
            let _ = self.device.poll(wgpu::Maintain::Wait);
            eprintln!("verts {} ({} shadow): {:?}, encoded {:?}, done {:?}", verts.len(), sverts.len(), t_verts, t_enc, t0.elapsed());
        }
    }

    /// The sun, the ambient and exposure (the overall level the original's
    /// light row gives, the time of day's), and the haze toward the
    /// horizon's colour in the original's own sky.
    fn lighting(&self, sc: &Scene, mut u: Uniforms) -> Uniforms {
        let s = sc.sun;
        let n = (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt().max(1e-6);
        let dir = [s[0] / n, s[1] / n, s[2] / n];
        // the sun's height: y grows downwards
        let height = (-dir[1]).max(0.0);
        let strength = 1.0 * height.sqrt();
        let ambient = 0.4;
        // a level ground under the sun comes out as bright as the
        // original's ground at this light
        // (the shade row's ratio is of gamma-encoded colours: linear, it
        // is its 2.2th power)
        let level = sc.brightness.max(0.05).powf(2.2);
        // the reference: three parts level ground in the sun, one part a
        // wall in shade
        let exposure = level / (0.75 * (ambient + strength * height) + 0.25 * ambient * 0.85);
        u.sun = [dir[0], dir[1], dir[2], strength];
        // the sun's view: forward along the light (away from the sun)
        let f = [-dir[0], -dir[1], -dir[2]];
        let up = if f[1].abs() > 0.95 { [0.0, 0.0, 1.0] } else { [0.0, -1.0, 0.0] };
        let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let norm = |a: [f32; 3]| {
            let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-6);
            [a[0] / l, a[1] / l, a[2] / l]
        };
        let r = norm(cross(f, up));
        let uu = norm(cross(r, f));
        u.sh_r = [r[0], r[1], r[2], 1.0 / SHADOW_HALF];
        u.sh_u = [uu[0], uu[1], uu[2], 1.0 / SHADOW_HALF];
        u.sh_f = [f[0], f[1], f[2], 0.5 / SHADOW_DEPTH];
        u.light = [ambient, exposure, if self.lit { 1.0 } else { 0.0 }, level];
        // indoors and in dungeons the player's light brings the near walls
        // up to the day's brightness, falling off down the corridor
        u.lamp = [0.0, 0.0, 0.0, sc.brightness];
        // the nearest 16 of the game's lights
        let c = sc.camera.pos;
        let mut ls: Vec<_> = sc
            .lights
            .iter()
            .map(|&(p, k, r)| ([(p[0] as f64 - c[0]) as f32, (p[1] as f64 - c[1]) as f32, (p[2] as f64 - c[2]) as f32], k, r))
            .collect();
        ls.sort_by(|a, b| (a.0[0].hypot(a.0[2])).total_cmp(&b.0[0].hypot(b.0[2])));
        for (i, (p, k, r)) in ls.iter().take(16).enumerate() {
            u.lights[i] = [p[0], p[1], p[2], r.max(1.0)];
            u.light_k[i / 4][i % 4] = *k;
        }
        u.nlights[0] = ls.len().min(16) as u32;
        // the horizon's colour: the sky's row a little above the horizon
        let row = ((sc.camera.proj[3] / 256.0) as usize).saturating_sub(4).min(199);
        let mut c = [0f32; 3];
        if sc.before.len() == 64000 {
            for x in 0..320 {
                let i = sc.before[row * 320 + x] as usize * 3;
                for (k, v) in c.iter_mut().enumerate() {
                    *v += (sc.dac.get(i + k).copied().unwrap_or(0) as f32 / 63.0).powf(2.2) / 320.0;
                }
            }
        }
        u.fog = [c[0], c[1], c[2], 1.0 / 90_000.0];
        u
    }

    /// Draw `sc` off screen at w x h; the picture as RGBA rows.
    pub fn shot(&mut self, sc: &Scene, screen: &[u8], w: u32, h: u32) -> Vec<u8> {
        let target = self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        self.draw(sc, screen, &view, w, h);
        let row = (w * 4).div_ceil(256) * 256;
        let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (row * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &target, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) } },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.queue.submit([enc.finish()]);
        let slice = buf.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        let _ = self.device.poll(wgpu::Maintain::Wait);
        let data = slice.get_mapped_range();
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h as usize {
            out.extend_from_slice(&data[y * row as usize..y * row as usize + (w * 4) as usize]);
        }
        out
    }
}

/// The coarse land's mesh: quads between its places, those inside the
/// loaded cells left out (the ground draws them), set 40 units lower so a
/// seam with the ground never shows the sky; positions from the returned
/// world origin, each vertex its place's colour.
fn land_mesh(l: &daggerfall::farview::Land, ground: Option<&daggerfall::scene::Ground>) -> ([f64; 3], Vec<Vert>) {
    let origin = [l.x0, 0.0, l.origin_z - l.z0];
    let loaded: Vec<u32> = ground.map_or(Vec::new(), |g| g.slots.iter().copied().filter(|&c| c != 0xFFFF_FFFF).collect());
    let n = l.n;
    let mut out = Vec::with_capacity((n - 1) * (n - 1) * 6);
    let at = |i: usize, j: usize| -> Vert {
        let k = i * n + j;
        let c = l.colour[k];
        Vert {
            pos: [(j as f64 * 8192.0) as f32, -l.level[k] + 40.0, -(i as f64 * 8192.0) as f32],
            uv: [0.0, 0.0],
            layer: 0,
            size: c[0] as u32 | (c[1] as u32) << 8 | (c[2] as u32) << 16,
            flags: 4,
        }
    };
    for i in 0..n - 1 {
        for j in 0..n - 1 {
            // the quad's cell
            let (x, zz) = (l.x0 + (j as f64 + 0.5) * 8192.0, l.z0 + (i as f64 + 0.5) * 8192.0);
            let cell = (zz / 32768.0) as u32 * 1000 + (x / 32768.0) as u32;
            if loaded.contains(&cell) {
                continue;
            }
            let (a, b, c, d) = (at(i, j), at(i, j + 1), at(i + 1, j), at(i + 1, j + 1));
            out.extend([a, b, d, a, d, c]);
        }
    }
    (origin, out)
}

/// A headless renderer (no window), for shots.
pub fn headless() -> Option<Gpu> {
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
    Gpu::new(&instance, None, wgpu::TextureFormat::Rgba8Unorm)
}

fn invert(a: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let det = a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1]) - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
        + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]);
    let det = if det.abs() < 1e-12 { 1.0 } else { det };
    let c = |r0: usize, c0: usize, r1: usize, c1: usize| a[r0][c0] * a[r1][c1] - a[r0][c1] * a[r1][c0];
    [
        [c(1, 1, 2, 2) / det, -c(0, 1, 2, 2) / det, c(0, 1, 1, 2) / det],
        [-c(1, 0, 2, 2) / det, c(0, 0, 2, 2) / det, -c(0, 0, 1, 2) / det],
        [c(1, 0, 2, 1) / det, -c(0, 0, 2, 1) / det, c(0, 0, 1, 1) / det],
    ]
}

/// The modern renderer drawing a window.
pub struct Windowed {
    gpu: Gpu,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
}

impl Windowed {
    /// On `window`'s surface, in a format without sRGB conversion (the
    /// palette's colours as they are); None without a GPU.
    pub fn new(window: std::sync::Arc<winit::window::Window>) -> Option<Windowed> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let surface = instance.create_surface(window.clone()).ok()?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))?;
        let caps = surface.get_capabilities(&adapter);
        let format = caps.formats.iter().copied().find(|f| !f.is_srgb()).or(caps.formats.first().copied())?;
        drop(adapter);
        let gpu = Gpu::new(&instance, Some(&surface), format)?;
        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
        };
        surface.configure(&gpu.device, &config);
        Some(Windowed { gpu, surface, config })
    }

    /// Draw a frame: `scene` (none: the original's frame alone) with the
    /// palette `dac` and the original's final screen.
    pub fn present(&mut self, scene: Option<&Scene>, dac: &[u8], screen: &[u8], w: u32, h: u32) {
        if w == 0 || h == 0 {
            return;
        }
        if (w, h) != (self.config.width, self.config.height) {
            self.config.width = w;
            self.config.height = h;
            self.surface.configure(&self.gpu.device, &self.config);
        }
        let Ok(frame) = self.surface.get_current_texture() else {
            self.surface.configure(&self.gpu.device, &self.config);
            return;
        };
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        match scene {
            Some(sc) => self.gpu.draw(sc, screen, &view, w, h),
            None => {
                // the whole screen the original's: everything laid over
                let sc = Scene { dac: dac.to_vec(), ..Scene::default() };
                self.gpu.draw(&sc, screen, &view, w, h);
            }
        }
        frame.present();
    }
}
