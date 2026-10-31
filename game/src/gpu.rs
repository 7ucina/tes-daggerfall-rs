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

use std::collections::HashMap;

use daggerfall::scene::{Pictures, Scene};
use wgpu::util::DeviceExt;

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
}

const SHADER: &str = r#"
struct U { proj: vec4<f32>, view0: vec4<f32>, view1: vec4<f32>, view2: vec4<f32>, misc: vec4<f32>, offset: vec4<f32> };
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var pics: texture_2d_array<u32>;
@group(0) @binding(2) var pal: texture_2d<f32>;
@group(0) @binding(3) var shade: texture_2d<u32>;
@group(0) @binding(4) var screen: texture_2d<u32>;
@group(0) @binding(5) var mask: texture_2d<u32>;

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) layer: u32,
    @location(2) @interpolate(flat) size: u32,
    @location(3) @interpolate(flat) flags: u32,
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
        (v.z - n) * f / (f - n),
        v.z);
    o.uv = uv;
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
    let w = i32(i.size & 0xFFFFu);
    let h = i32(i.size >> 16u);
    let tx = ((i32(floor(i.uv.x)) % w) + w) % w;
    let ty = ((i32(floor(i.uv.y)) % h) + h) % h;
    let t = textureLoad(pics, vec2<i32>(tx, ty), i32(i.layer), 0).r;
    if ((i.flags & 1u) != 0u && t == 0u) {
        discard;
    }
    return colour(t, i.flags);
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
    pictures: Pictures,
    format: wgpu::TextureFormat,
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
        let world = pipeline("vs", "fs", &vbuf, depth(true, wgpu::CompareFunction::Less));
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
        Some(Gpu {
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
    fn vertices(&mut self, sc: &Scene) -> Vec<Vert> {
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
        let bflags = if sc.flats_unlit { 3 } else { 1 };
        for b in &sc.billboards {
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
        let verts = self.vertices(sc);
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
            misc: [8.0, 2_000_000.0, if sc.shade_row.is_some() { 1.0 } else { 0.0 }, 0.0],
            offset: [0.0; 4],
        };
        self.queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&u));
        let ground = sc.ground.as_ref().and_then(|g| self.ground.as_ref().filter(|c| c.0 == g.key));
        if let Some((_, _, _, o)) = ground {
            let c = sc.camera.pos;
            let gu = Uniforms { offset: [(o[0] - c[0]) as f32, (o[1] - c[1]) as f32, (o[2] - c[2]) as f32, 0.0], ..u };
            self.queue.write_buffer(&self.ground_uniforms, 0, bytemuck::bytes_of(&gu));
        }
        let tv = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
        let pics_view = self.pics.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.uniforms.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&pics_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&tv(&self.pal)) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&tv(&self.shade)) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&tv(&self.sky_tex)) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&tv(&self.mask_tex)) },
            ],
        });
        let bind_ground = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.ground_uniforms.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&pics_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&tv(&self.pal)) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&tv(&self.shade)) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&tv(&self.sky_tex)) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&tv(&self.mask_tex)) },
            ],
        });
        let bind_over = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.uniforms.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&pics_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&tv(&self.pal)) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&tv(&self.shade)) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&tv(&self.over_tex)) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&tv(&self.mask_tex)) },
            ],
        });
        let vb = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: if verts.is_empty() { &[0u8; 32] } else { bytemuck::cast_slice(&verts) },
            usage: wgpu::BufferUsages::VERTEX,
        });
        let depth = self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let dview = tv(&depth);
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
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
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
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
            pass.set_bind_group(0, &bind_over, &[]);
            pass.set_pipeline(&self.over);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([enc.finish()]);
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
