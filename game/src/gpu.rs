//! The modern renderer: the world `daggerfall::scene` reads out of the
//! game each frame, drawn on the GPU (wgpu) at any size, behind the
//! original's own interface. It only reads the scene: the game is the
//! original's either way.
//!
//! What doesn't change stays on the GPU: each model's mesh (made once on
//! the game's side, scene.rs `Mesh`), the loaded ground, its trees and the
//! coarse land are buffers kept while they last, placed each frame by an
//! instance transform (a turn and the offset from the camera, worked out in
//! f64); billboards are turned to the camera (or to the sun for its
//! shadows) in the vertex shader, so a frame sends only the instances, the
//! queued billboards, the uniforms and the original's screen.
//!
//! The world is drawn in linear light into a 4x multisampled half-float
//! target and resolved; with `smooth` each texel's colour is blended with
//! its neighbours' (bilinear in linear light, a billboard's clear texels
//! left out), as palette indices can't be filtered by the sampler. The
//! passes over it (gpu.wgsl): the air (at half size: shade in corners, the
//! lamps' glow, the sun's shafts), a bloom of six levels, and the final one
//! that eases the bright end and dithers; then rain or snow, and the
//! original's interface.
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
//! The lighting: each texel's palette colour in linear light, lit by the
//! game's own sun (the direction the sky works out, 1985C8; by night a
//! bluish moon opposite it) by each surface's facing, with shadows from
//! three 2048 x 2048 maps of the sun's view, each wider than the last
//! (billboards turned to the sun there, cut out by their clear texels), a
//! sky light, and the game's own lamps, the nearest six casting shadows
//! from cube maps kept while the lamp and what stands about it don't
//! change (two redrawn a frame at most). The exposure is set so the ground
//! comes out about as bright as the original's light row makes it, and the
//! distance hazed towards the horizon's colour in the original's sky. The
//! pictures' own light and dark gives surfaces a slight relief; rain wets
//! them; grass stands where the ground's own picture is green, in its
//! colours (`grassy`). The ghosts, whose texels are levels of the original's
//! blend table and not colours, are drawn last, a pale light as thick as
//! their levels (`GHOSTS`, gpu.wgsl `fs_ghost`).
//!
//! For working on it: GPU_WGSL=FILE reads the shaders from a file,
//! GPU_CORNERS=1 shows the corner shade alone, GPU_TIMES=1 and
//! GPU_TRACE=FILE give the times; in the window, GPU_FRAMES=FILE each
//! frame's moment and GPU_UNCAPPED=1 frames as fast as they come.

use std::collections::HashMap;

use daggerfall::scene::{Pictures, Scene};
use wgpu::util::DeviceExt;

/// A lamp's shadow face to draw: which, the lamp's place from the camera,
/// and the models in it by mesh and instance.
type Face = (u32, [f32; 3], Vec<(u64, u32)>);

/// A ground being made on its thread: its key, and the origin, ground and
/// tree vertices when done.
type GroundJob = (u64, std::sync::mpsc::Receiver<([f64; 3], Vec<Vert>, Vec<Vert>)>);

/// Where an upload goes when it has all arrived.
#[derive(Clone, Copy, PartialEq)]
enum Slot {
    Ground,
    Trees,
    Land,
    Town(u32),
    /// A distant cell's ground and its trees (Scene.far).
    Far(u32),
    FarTrees(u32),
}

/// The distant cells kept about the side of the cover texture (cells).
const COVER: usize = 32;

/// A kept buffer being filled a part a frame: its slot, key, origin, the
/// vertices and how many have gone up.
struct Upload {
    slot: Slot,
    key: u64,
    origin: [f64; 3],
    verts: Vec<Vert>,
    buf: wgpu::Buffer,
    done: usize,
}

/// The most bytes uploaded a frame (the rest wait for the next).
const UPLOAD_BUDGET: usize = 3 << 20;

/// Where a mesh made on a thread comes: its origin and vertices.
type MeshJob = std::sync::mpsc::Receiver<([f64; 3], Vec<Vert>)>;
/// A distant cell's ground and trees being made.
type FarJob = std::sync::mpsc::Receiver<([f64; 3], Vec<Vert>, Vec<Vert>)>;

/// A kept buffer: its key, vertices, count and world origin.
type Kept = (u64, wgpu::Buffer, u32, [f64; 3]);

/// The world pass's samples a pixel (anti-aliasing; resolved into the
/// target at the pass's end).
const MSAA: u32 = 4;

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
    /// Bit 0: a billboard (colour 0 clear; `pos` its place, turned to the
    /// eye by the corner bits 4 (right) and 5 (top), upright with bit 6);
    /// bit 2: a colour of its own in `size` (the coarse land).
    flags: u32,
    /// A billboard's half width and height.
    ext: [f32; 2],
}

/// An instance: its turn (rows) and its offset from the camera.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Inst {
    r0: [f32; 4],
    r1: [f32; 4],
    r2: [f32; 4],
    t: [f32; 4],
}

/// A tuft of grass: its foot, and its colour with its height (a byte each).
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Tuft {
    pos: [f32; 3],
    look: u32,
}

/// The tiles about the camera the grass covers (256 units each), and the
/// places for a tuft along a tile.
const GRASS_TILES: i64 = 6;
const GRASS_ROW: usize = 17;

/// A tile's tufts, about its first corner: one at each place (a little
/// moved) where the ground's own picture is green, in its colour there.
fn tufts_of(g: &daggerfall::scene::Ground, tx: i64, tz: i64, p: &daggerfall::scene::Picture, dac: &[u8]) -> Vec<Tuft> {
    let mut out = Vec::new();
    let Some((y, split, _, uv)) = g.tile(tx, tz) else { return out };
    let mut h = (tx as u32).wrapping_mul(0x9E37_79B1) ^ (tz as u32).wrapping_mul(0x85EB_CA77);
    let mut next = || {
        h ^= h << 13;
        h ^= h >> 17;
        h ^= h << 5;
        (h & 0xFFFF) as f32 / 65536.0
    };
    next();
    for k in 0..GRASS_ROW * GRASS_ROW {
        let (a, b) = (((k % GRASS_ROW) as f32 + next()) / GRASS_ROW as f32, ((k / GRASS_ROW) as f32 + next()) / GRASS_ROW as f32);
        let tall = next();
        // the ground's height there, on the tile's triangle
        let on = if split {
            if a + b < 1.0 { y[0] + (y[1] - y[0]) * a + (y[2] - y[0]) * b } else { y[3] + (y[2] - y[3]) * (1.0 - a) + (y[1] - y[3]) * (1.0 - b) }
        } else if a > b {
            y[0] + (y[1] - y[0]) * a + (y[3] - y[1]) * b
        } else {
            y[0] + (y[3] - y[2]) * a + (y[2] - y[0]) * b
        };
        let place = |i: usize| (uv[0][i] + (uv[1][i] - uv[0][i]) * a + (uv[2][i] - uv[0][i]) * b) as usize & 63;
        // (its colour the mean of a few texels there)
        let mut c = [0u32; 3];
        for (du, dv) in [(0, 0), (1, 0), (0, 1), (62, 0), (0, 62)] {
            let (px, py) = ((place(0) + du) & 63, (place(1) + dv) & 63);
            let t = p.px.get((py % p.h) * p.w + px % p.w).copied().unwrap_or(0) as usize;
            for (i, v) in c.iter_mut().enumerate() {
                *v += dac.get(t * 3 + i).copied().unwrap_or(0) as u32;
            }
        }
        let [r, gr, bl] = c.map(|v| v as f32 / 315.0);
        let green = (gr - r.max(bl * 0.9)) / gr.max(0.05);
        if green < 0.06 {
            continue;
        }
        let high = (0.45 + 0.55 * tall) * (green * 5.0).min(1.0);
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u32;
        out.push(Tuft { pos: [a * 256.0, on, -b * 256.0], look: byte(r) | byte(gr) << 8 | byte(bl) << 16 | byte(high) << 24 });
    }
    out
}

impl Inst {
    fn at(t: [f64; 3]) -> Inst {
        Inst { r0: [1.0, 0.0, 0.0, 0.0], r1: [0.0, 1.0, 0.0, 0.0], r2: [0.0, 0.0, 1.0, 0.0], t: [t[0] as f32, t[1] as f32, t[2] as f32, 0.0] }
    }
}

const BB: u32 = 1;
/// The loaded ground: lit darker, as the original's ground drawer lights it.
const GROUND: u32 = 8;
/// The coarse land at sea level: water.
const SEA: u32 = 128;
const OWN_COLOUR: u32 = 4;
/// (with OWN_COLOUR) the coarse land textured near by its band's ground
/// picture (`layer`; 64 x 64), its own colour far off
const LAND_TEX: u32 = 2;
const RIGHT: u32 = 16;
const TOP: u32 = 32;
const UPRIGHT: u32 = 64;
/// A growing thing's flat: shaded round, moved by the wind.
const TREE: u32 = 256;
/// The texture files of the growing things (TEXTURE.500 to .511).
const NATURE: std::ops::RangeInclusive<u32> = 500..=511;
/// The see-through figures' texture files (the ghost, the wraith, King
/// Lysandus): their texels are not colours but levels, 1 to 13, of the
/// original's blend table (157E20), and 14 and 15 the eyes. Drawn by
/// `fs_ghost`, over the finished world, casting no shadow.
const GHOSTS: [u32; 3] = [273, 278, 473];

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    /// xs, xc / 256, ys, yc / 256.
    proj: [f32; 4],
    view0: [f32; 4],
    view1: [f32; 4],
    view2: [f32; 4],
    /// The view matrix's inverse, rows.
    inv0: [f32; 4],
    inv1: [f32; 4],
    inv2: [f32; 4],
    /// near, far, the shadow map being drawn (its pass), debug.
    misc: [f32; 4],
    /// The billboards' right, level right and up (the camera's, or across
    /// the sun's direction for its shadows).
    bb_right: [f32; 4],
    bb_flat: [f32; 4],
    bb_up: [f32; 4],
    /// Toward the sun (normalized), and its strength (0 below the horizon).
    sun: [f32; 4],
    /// Ambient, exposure, unused, the scene's level (linear).
    light: [f32; 4],
    /// The haze's colour (linear) and density per world unit.
    fog: [f32; 4],
    /// The sun's view for the shadows: its right, up and forward axes
    /// (w of the last: one over twice the depth range), and each map's
    /// middle on the first two, one over its half-width, a texel's size.
    sh_r: [f32; 4],
    sh_u: [f32; 4],
    sh_f: [f32; 4],
    casc: [[f32; 4]; CASCADES],
    /// x: the flats unshaded (1); w: the scene's light level (gamma, 1 the
    /// day's).
    lamp: [f32; 4],
    /// The scene's point lights (camera-relative position, reach in w),
    /// their strengths in `light_k`, and how many.
    lights: [[f32; 4]; 16],
    light_k: [[f32; 4]; 4],
    /// The shadow cube each has (-1 none).
    light_s: [[f32; 4]; 4],
    nlights: [u32; 4],
    /// The sky's colour overhead (linear), and the time in seconds (w).
    zenith: [f32; 4],
    /// The camera's place, wrapped to 2^20 units (the waves' world places).
    cam: [f32; 4],
    /// The virtual frame: its width in the original's columns (320 at its
    /// own shape, more on a wider screen) and the columns added each side;
    /// z: 1 indoors.
    frame: [f32; 4],
    /// The day sky's panorama: its column at screen column 0, picture row
    /// at row 0, rows drawn, the half from the second picture; its fill
    /// colour and whether there is one.
    pano: [u32; 4],
    pano2: [u32; 4],
    /// The cover texture's first cell from the camera: world x less the
    /// camera's, and the camera's flipped z less the cell's (units).
    cover: [f32; 4],
    /// The mist in the hollows: its density (per unit, a full depth under
    /// the eye) and one over that depth; z: a dull sky (its cloud deck
    /// drawn); w: the low sun's warmth (0..1).
    mist: [f32; 4],
    /// The sun's (or the moon's) colour; w: 1 the moon.
    sun_tint: [f32; 4],
    /// The air's part: the lamps' glow in it, the sun's shafts; the
    /// corners' shade; how wet the ground is.
    air: [f32; 4],
    /// The target's size, and one over it.
    size: [f32; 4],
    /// The grass's origin from the camera, and how far it reaches.
    grass: [f32; 4],
}

/// The sun's shadow maps' size, how many there are, the half-width each
/// covers (world units, 40 a metre: 25 m, 125 m, 600 m) about a place
/// ahead of the camera, and the depth they cover.
const SHADOW: u32 = 2048;
const CASCADES: usize = 3;
const SHADOW_HALF: [f64; CASCADES] = [1000.0, 5000.0, 24000.0];
const SHADOW_DEPTH: f32 = 40000.0;

/// The lamps' shadow cubes: how many lamps have one, a face's size.
const CUBES: usize = 6;
const CUBE: u32 = 512;

/// The glow's sizes, each half the last (the first half the target's).
const GLOWS: usize = 6;

/// A lamp's glow in the air for its strength.
const GLOW: f32 = 0.002;

/// The world's target: linear light, over 1 where it shines.
const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// The passes' targets, kept while the size stays.
struct Targets {
    size: (u32, u32),
    msaa: wgpu::TextureView,
    depth: wgpu::TextureView,
    /// The world resolved.
    hdr: wgpu::TextureView,
    /// The air and the corners at half size, and evened out.
    air: [wgpu::TextureView; 2],
    glow: Vec<wgpu::TextureView>,
    /// What each pass after the world reads: the air's, its evening out,
    /// the glow's (the bright part, then down), the glow's way up, the last.
    b_air: wgpu::BindGroup,
    b_blur: wgpu::BindGroup,
    b_down: Vec<wgpu::BindGroup>,
    b_up: Vec<wgpu::BindGroup>,
    b_final: wgpu::BindGroup,
}

/// A model's vertices on the GPU: how many, the frame last used, how far
/// they reach from its place.
struct MeshBuf {
    buf: wgpu::Buffer,
    n: u32,
    last: u64,
    radius: f32,
}

/// A model as the lamps' shadows know it: turned and placed so, seen last
/// in a frame (those out of view still cast).
struct Caster {
    rot: [[f32; 3]; 3],
    pos: [f64; 3],
    radius: f32,
    last: u64,
}

const SHADER: &str = include_str!("gpu.wgsl");

pub struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    world: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    /// The sun's maps, a view each to draw into.
    shadow_views: Vec<wgpu::TextureView>,
    /// The lamps' cubes: their pipeline, a view a face, the faces' uniforms.
    cube: wgpu::RenderPipeline,
    cube_views: Vec<wgpu::TextureView>,
    faces: wgpu::Buffer,
    bind_faces: wgpu::BindGroup,
    /// Each cube's lamp and what it was drawn with.
    cubes: [Option<([i64; 3], u64)>; CUBES],
    casters: HashMap<(u64, [i64; 3]), Caster>,
    casters_for: (u8, Option<[i64; 3]>),
    /// The grass about the camera: its pipeline, the tiles' tufts (by tile;
    /// for a ground and a palette), and those now drawn: how many, about
    /// which tile.
    grass: wgpu::RenderPipeline,
    ghost: wgpu::RenderPipeline,
    tufts: HashMap<(i64, i64), Vec<Tuft>>,
    tufts_for: (u64, Vec<u8>),
    grass_buf: Option<(wgpu::Buffer, u32, (i64, i64), f64)>,
    /// Grass drawn (unless --gpu-no-grass).
    pub grassy: bool,
    /// The passes after the world.
    air: wgpu::RenderPipeline,
    blur: wgpu::RenderPipeline,
    bright: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    last: wgpu::RenderPipeline,
    post_layout: wgpu::BindGroupLayout,
    linear: wgpu::Sampler,
    targets: Option<Targets>,
    sky: wgpu::RenderPipeline,
    over: wgpu::RenderPipeline,
    weather: wgpu::RenderPipeline,
    pics: wgpu::Texture,
    /// The layers by picture and frame.
    layers: HashMap<(u32, usize), (u32, u32)>,
    max_layers: u32,
    pal: wgpu::Texture,
    sky_tex: wgpu::Texture,
    over_tex: wgpu::Texture,
    mask_tex: wgpu::Texture,
    uniforms: wgpu::Buffer,
    shadow_uniforms: Vec<wgpu::Buffer>,
    /// The bind groups: the world's, the interface's, the shadow passes'.
    bind_world: wgpu::BindGroup,
    bind_over: wgpu::BindGroup,
    bind_shadow: Vec<wgpu::BindGroup>,
    /// The ground's mesh for its maps' fingerprint: vertices, count, origin.
    ground: Option<Kept>,
    /// The coarse land's, likewise (its key with the ground's).
    land: Option<Kept>,
    /// The loaded cells' trees (the ground's key and origin).
    trees: Option<Kept>,
    /// A new ground being made: its key and where its vertices come.
    ground_job: Option<GroundJob>,
    /// Kept buffers being filled.
    uploads: std::collections::VecDeque<Upload>,
    /// The land's mesh being made: its key and where it comes.
    land_job: Option<(u64, MeshJob)>,
    /// A town's vertices being made: its id and where they come.
    town_job: Option<(u32, MeshJob)>,
    /// The other towns' baked meshes, by location.
    towns: HashMap<u32, Kept>,
    /// The models' meshes by fingerprint.
    meshes: HashMap<u64, MeshBuf>,
    frame: u64,
    /// A single shot: everything made at once.
    settling: bool,
    /// Set when the pictures' layers were dropped (the kept buffers name
    /// them): everything kept is made again.
    stale: bool,
    /// `draw_wait`'s target.
    target: Option<wgpu::Texture>,
    /// Textures filtered between texels (else the original's crisp ones).
    pub smooth: bool,
    pictures: Pictures,
    format: wgpu::TextureFormat,
    /// The seconds the moving things (waves, wind, flames, rain) go by;
    /// none: the clock's.
    pub time: Option<f32>,
    /// The interface left out (a film's).
    pub bare: bool,
    /// The ground file's water colours (its record 0's), by palette entry.
    water_tex: wgpu::Texture,
    /// The day sky's panorama, and the texels last sent.
    pano_tex: wgpu::Texture,
    /// The cells drawn in detail about the camera (`COVER` a side).
    cover_tex: wgpu::Texture,
    /// The ground pictures' mean colours by layer (alpha 1 where made), and
    /// what they were made for (the ground file, the palette).
    mean_tex: wgpu::Texture,
    mean_for: Option<(u32, Vec<u8>)>,
    /// The self-lit colours (the shade row's fixed points, 0 aside; none
    /// when there are more than a few: a row near the identity).
    lit_mask: wgpu::Texture,
    /// The distant cells' ground and trees (by cell: the key they were made
    /// for), and those being made.
    far: HashMap<u32, (u64, Option<Kept>, Option<Kept>)>,
    far_jobs: HashMap<u32, (u64, FarJob)>,
    pano_sent: Vec<u8>,
    /// The picture widened to the target's shape (else the original's).
    pub wide: bool,
    water_file: u32,
    start: std::time::Instant,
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
        let max_layers = adapter.limits().max_texture_array_layers.min(std::env::var("GPU_LAYERS").ok().and_then(|v| v.parse().ok()).unwrap_or(2048));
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
        // GPU_WGSL=FILE: the shaders read from FILE (to try a change without a
        // build)
        let source = std::env::var("GPU_WGSL").ok().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_else(|| SHADER.into());
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(source.into()) });
        let entry = |binding: u32, ty: wgpu::BindingType| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        };
        let utex = |dim| wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Uint, view_dimension: dim, multisampled: false };
        let depth_array = wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                entry(0, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }),
                entry(1, utex(wgpu::TextureViewDimension::D2Array)),
                entry(2, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }),
                entry(4, utex(wgpu::TextureViewDimension::D2)),
                entry(5, utex(wgpu::TextureViewDimension::D2)),
                entry(6, depth_array),
                entry(7, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison)),
                entry(8, utex(wgpu::TextureViewDimension::D2)),
                entry(9, utex(wgpu::TextureViewDimension::D2)),
                entry(10, utex(wgpu::TextureViewDimension::D2)),
                entry(11, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }),
                entry(12, utex(wgpu::TextureViewDimension::D2)),
                entry(13, depth_array),
            ],
        });
        let filtered = wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
        let post_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                entry(0, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2, multisampled: true }),
                entry(1, filtered),
                entry(2, filtered),
                entry(3, filtered),
                entry(4, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            ],
        });
        let face_size = std::num::NonZeroU64::new(32);
        let face_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[entry(5, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: true, min_binding_size: face_size })],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[&layout], push_constant_ranges: &[] });
        let pl_post = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[&layout, &post_layout], push_constant_ranges: &[] });
        let pl_cube = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[&layout, &face_layout], push_constant_ranges: &[] });
        let depth = |write: bool, cmp| {
            Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: write,
                depth_compare: cmp,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            })
        };
        let attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Uint32, 3 => Uint32, 4 => Uint32, 5 => Float32x2];
        let iattrs = wgpu::vertex_attr_array![6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x4];
        let vbuf = [
            wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Vert>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &attrs },
            wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Inst>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &iattrs },
        ];
        let target = [Some(wgpu::ColorTargetState { format: HDR, blend: None, write_mask: wgpu::ColorWrites::ALL })];
        let over = [Some(wgpu::ColorTargetState { format: HDR, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })];
        // (a2c: the fragment's alpha as its share of the multisampled pixel,
        // the trees' edges soft)
        let pipeline = |vs: &str, fs: &str, buffers: &[wgpu::VertexBufferLayout], depth_stencil, a2c: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: None,
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &module, entry_point: Some(vs), compilation_options: Default::default(), buffers },
                fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some(fs), compilation_options: Default::default(), targets: if fs == "fs_ghost" { &over } else { &target } }),
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil,
                multisample: wgpu::MultisampleState { count: MSAA, alpha_to_coverage_enabled: a2c, ..Default::default() },
                multiview: None,
                cache: None,
            })
        };
        let world = pipeline("vs", "fs", &vbuf, depth(true, wgpu::CompareFunction::Greater), true);
        let tuft_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Uint32];
        let tuft_buf = [wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Tuft>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &tuft_attrs }];
        let grass = pipeline("vs_grass", "fs", &tuft_buf, depth(true, wgpu::CompareFunction::Greater), false);
        // the shadow maps' (the sun's, a lamp's cube faces')
        let casting = |vs: &str, layout: &wgpu::PipelineLayout, bias: wgpu::DepthBiasState| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: None,
                layout: Some(layout),
                vertex: wgpu::VertexState { module: &module, entry_point: Some(vs), compilation_options: Default::default(), buffers: &vbuf },
                fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs_shadow"), compilation_options: Default::default(), targets: &[] }),
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: wgpu::StencilState::default(),
                    bias,
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            })
        };
        let shadow = casting("vs_shadow", &pl, wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 });
        let cube = casting("vs_cube", &pl_cube, wgpu::DepthBiasState { constant: 2, slope_scale: 1.5, clamp: 0.0 });
        let depth_tex = |size: u32, layers: u32| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: layers },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
        let array = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        let layers_of = |t: &wgpu::Texture| -> Vec<wgpu::TextureView> {
            (0..t.depth_or_array_layers())
                .map(|k| t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2), base_array_layer: k, array_layer_count: Some(1), ..Default::default() }))
                .collect()
        };
        let shadow_map = depth_tex(SHADOW, CASCADES as u32);
        let cube_map = depth_tex(CUBE, 6 * CUBES as u32);
        let no_shadow = depth_tex(1, 1);
        let shadow_cmp = device.create_sampler(&wgpu::SamplerDescriptor {
            compare: Some(wgpu::CompareFunction::LessEqual),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let linear = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let sky = pipeline("vs_screen", "fs_sky", &[], depth(false, wgpu::CompareFunction::Equal), false);
        let ghost = pipeline("vs", "fs_ghost", &vbuf, depth(false, wgpu::CompareFunction::Greater), false);
        // the passes after the world, a whole screen each
        let screen = |fs: &str, layout: &wgpu::PipelineLayout, format, blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: None,
                layout: Some(layout),
                vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_screen"), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            })
        };
        let over = screen("fs_over", &pl, format, None);
        let weather = screen("fs_weather", &pl, format, Some(wgpu::BlendState::ALPHA_BLENDING));
        let air = screen("fs_air", &pl_post, HDR, None);
        let blur = screen("fs_blur", &pl_post, HDR, None);
        let bright = screen("fs_bright", &pl_post, HDR, None);
        let down = screen("fs_down", &pl_post, HDR, None);
        let adding = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };
        let up = screen("fs_up", &pl_post, HDR, Some(wgpu::BlendState { color: adding, alpha: adding }));
        let last = screen("fs_final", &pl_post, format, None);
        let pics = tex(&device, LAYER, LAYER, max_layers, wgpu::TextureFormat::R8Uint);
        let pal = tex(&device, 256, 1, 1, wgpu::TextureFormat::Rgba32Float);
        let sky_tex = tex(&device, 320, 200, 1, wgpu::TextureFormat::R8Uint);
        let over_tex = tex(&device, 320, 200, 1, wgpu::TextureFormat::R8Uint);
        let mask_tex = tex(&device, 320, 200, 1, wgpu::TextureFormat::R8Uint);
        let water_tex = tex(&device, 256, 1, 1, wgpu::TextureFormat::R8Uint);
        let pano_tex = tex(&device, 1024, 213, 1, wgpu::TextureFormat::R8Uint);
        let cover_tex = tex(&device, COVER as u32, COVER as u32, 1, wgpu::TextureFormat::R8Uint);
        let mean_tex = tex(&device, max_layers, 1, 1, wgpu::TextureFormat::Rgba8Unorm);
        let lit_mask = tex(&device, 256, 1, 1, wgpu::TextureFormat::R8Uint);
        let uniform = |size: u64| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let uniforms = uniform(std::mem::size_of::<Uniforms>() as u64);
        let shadow_uniforms: Vec<_> = (0..CASCADES).map(|_| uniform(std::mem::size_of::<Uniforms>() as u64)).collect();
        let faces = uniform(256 * 6 * CUBES as u64);
        let bind_faces = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &face_layout,
            entries: &[wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &faces, offset: 0, size: face_size }) }],
        });
        let tv = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
        let pics_view = pics.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        let group = |uniforms: &wgpu::Buffer, screen: &wgpu::Texture, shadows: &wgpu::Texture, cubes: &wgpu::Texture| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&pics_view) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&tv(&pal)) },
                    wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&tv(screen)) },
                    wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&tv(&mask_tex)) },
                    wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(&array(shadows)) },
                    wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::Sampler(&shadow_cmp) },
                    wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::TextureView(&tv(&water_tex)) },
                    wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::TextureView(&tv(&pano_tex)) },
                    wgpu::BindGroupEntry { binding: 10, resource: wgpu::BindingResource::TextureView(&tv(&cover_tex)) },
                    wgpu::BindGroupEntry { binding: 11, resource: wgpu::BindingResource::TextureView(&tv(&mean_tex)) },
                    wgpu::BindGroupEntry { binding: 12, resource: wgpu::BindingResource::TextureView(&tv(&lit_mask)) },
                    wgpu::BindGroupEntry { binding: 13, resource: wgpu::BindingResource::TextureView(&array(cubes)) },
                ],
            })
        };
        let bind_world = group(&uniforms, &sky_tex, &shadow_map, &cube_map);
        let bind_over = group(&uniforms, &over_tex, &no_shadow, &no_shadow);
        let bind_shadow = shadow_uniforms.iter().map(|b| group(b, &sky_tex, &no_shadow, &no_shadow)).collect();
        let (shadow_views, cube_views) = (layers_of(&shadow_map), layers_of(&cube_map));
        Some(Gpu {
            smooth: false,
            uploads: Default::default(),
            land_job: None,
            ground_job: None,
            town_job: None,
            towns: HashMap::new(),
            target: None,
            trees: None,
            land: None,
            meshes: HashMap::new(),
            settling: false,
            frame: 0,
            stale: false,
            shadow_uniforms,
            bind_world,
            bind_over,
            bind_shadow,
            shadow,
            shadow_views,
            cube,
            cube_views,
            faces,
            bind_faces,
            cubes: [None; CUBES],
            grass,
            ghost,
            tufts: HashMap::new(),
            tufts_for: (0, Vec::new()),
            grass_buf: None,
            grassy: !std::env::args().any(|a| a == "--gpu-no-grass"),
            casters: HashMap::new(),
            casters_for: (0, None),
            air,
            blur,
            bright,
            down,
            up,
            last,
            post_layout,
            linear,
            targets: None,
            ground: None,
            device,
            queue,
            world,
            sky,
            over,
            weather,
            pics,
            layers: HashMap::new(),
            max_layers,
            pal,
            sky_tex,
            over_tex,
            mask_tex,
            uniforms,
            pictures: Pictures::background(),
            format,
            time: None,
            bare: false,
            water_tex,
            pano_tex,
            cover_tex,
            mean_tex,
            mean_for: None,
            lit_mask,
            far: HashMap::new(),
            far_jobs: HashMap::new(),
            pano_sent: Vec::new(),
            wide: true,
            water_file: u32::MAX,
            start: std::time::Instant::now(),
        })
    }

    /// The layer holding picture `pic`, uploaded the first time (all layers
    /// dropped when they run out); its (layer, width | height << 16).
    fn layer(&mut self, pic: u32) -> Option<(u32, u32)> {
        self.layer_frame(pic, 0)
    }

    /// `layer` for frame `frame` of an animated picture.
    fn layer_frame(&mut self, pic: u32, frame: usize) -> Option<(u32, u32)> {
        if let Some(&l) = self.layers.get(&(pic, frame)) {
            return Some(l);
        }
        let p = self.pictures.get(pic)?;
        let p = daggerfall::scene::Picture { px: p.texels(frame).to_vec(), frames: Vec::new(), ..p.clone() };
        if self.layers.len() as u32 >= self.max_layers {
            self.layers.clear();
            self.stale = true;
        }
        let layer = self.layers.len() as u32;
        let (w, h) = (p.w.min(256) as u32, p.h.min(256) as u32);
        let px: Vec<u8> = (0..h as usize).flat_map(|y| p.px[y * p.w..y * p.w + w as usize].to_vec()).collect();
        write(&self.queue, &self.pics, layer, w, h, 1, &px);
        let l = (layer, w | h << 16);
        self.layers.insert((pic, frame), l);
        Some(l)
    }

    /// A billboard's six vertices at `pos` (from its instance's origin).
    #[allow(dead_code)]
    fn billboard(&mut self, b: &daggerfall::scene::Billboard, pos: [f32; 3], clock: u32, out: &mut Vec<Vert>) {
        let frame = self.pictures.get(b.pic).map_or(0, |p| p.frame_index(b.frame, clock));
        let Some((layer, size)) = self.layer_frame(b.pic, frame) else { return };
        let Some(p) = self.pictures.get(b.pic) else { return };
        let k = (b.scale as f32 + p.scale as f32) / 256.0;
        let ext = [p.w as f32 * k / 2.0, p.h as f32 * k];
        let (pw, ph) = (p.w as f32 - 0.001, p.h as f32 - 0.001);
        let base = BB | if b.upright { UPRIGHT } else { 0 } | if NATURE.contains(&(b.pic >> 7)) { TREE } else { 0 } | (b.glow as u32) << 16;
        let v = |corner: u32, uv: [f32; 2]| Vert { pos, uv, layer, size, flags: base | corner, ext };
        let (tl, tr, bl, br) = (v(TOP, [0.0, 0.0]), v(TOP | RIGHT, [pw, 0.0]), v(0, [0.0, ph]), v(RIGHT, [pw, ph]));
        out.extend([tl, tr, bl, tr, br, bl]);
    }

    /// A kept buffer of `verts` (an empty one holds a dummy vertex).
    fn buffer(&self, verts: &[Vert], usage: wgpu::BufferUsages) -> wgpu::Buffer {
        let dummy = [0u8; std::mem::size_of::<Vert>()];
        self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: if verts.is_empty() { &dummy } else { bytemuck::cast_slice(verts) },
            usage,
        })
    }

    /// The kept buffers brought up to the scene's ground, trees, land and
    /// models.
    fn keep(&mut self, sc: &Scene) {
        if std::mem::take(&mut self.stale) {
            self.mean_for = None;
            self.far.clear();
            self.far_jobs.clear();
            self.ground = None;
            self.trees = None;
            self.ground_job = None;
            self.land_job = None;
            self.uploads.clear();
            self.land = None;
            self.meshes.clear();
            self.towns.clear();
            self.town_job = None;
        }
        if let Some(g) = &sc.ground {
            if self.water_file != g.file && (0..64).all(|r| self.pictures.ready((g.file << 7) | r)) {
                // the palette entries that make up more than 1% of record 0
                // (open water) of the ground's file and under 0.5% of the
                // rest (in winter the ice shares the snow's colours: the snow
                // is not water)
                let mut count = [0u32; 256];
                let px = self.pictures.get(g.file << 7).map(|p| p.px.clone()).unwrap_or_default();
                for &t in &px {
                    count[t as usize] += 1;
                }
                let mut land = [0u32; 256];
                let mut total = 0usize;
                for r in 1..64 {
                    if let Some(p) = self.pictures.get((g.file << 7) | r) {
                        for &t in &p.px {
                            land[t as usize] += 1;
                        }
                        total += p.px.len();
                    }
                }
                let mask: Vec<u8> = (0..256).map(|i| (count[i] as usize * 100 > px.len() && land[i] as usize * 200 <= total) as u8).collect();
                write(&self.queue, &self.water_tex, 0, 256, 1, 1, &mask);
                self.water_file = g.file;
            }
            // the ground pictures' mean colours (linear light), when its file
            // or the palette changes
            if self.mean_for.as_ref().is_none_or(|m| m.0 != g.file || m.1 != sc.dac) && (0..64).all(|r| self.pictures.ready((g.file << 7) | r)) {
                for r in 0..64 {
                    let pic = (g.file << 7) | r;
                    let Some((layer, _)) = self.layer(pic) else { continue };
                    let Some(p) = self.pictures.get(pic) else { continue };
                    let mut sum = [0f64; 3];
                    for &t in p.texels(0) {
                        for (k, v) in sum.iter_mut().enumerate() {
                            *v += (sc.dac.get(t as usize * 3 + k).copied().unwrap_or(0) as f64 / 63.0).powf(2.2);
                        }
                    }
                    let n = p.texels(0).len().max(1) as f64;
                    let c = sum.map(|v| ((v / n).powf(1.0 / 2.2) * 255.0).round() as u8);
                    self.queue.write_texture(
                        wgpu::TexelCopyTextureInfo { texture: &self.mean_tex, mip_level: 0, origin: wgpu::Origin3d { x: layer, y: 0, z: 0 }, aspect: wgpu::TextureAspect::All },
                        &[c[0], c[1], c[2], 255],
                        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4), rows_per_image: Some(1) },
                        wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                    );
                }
                self.mean_for = Some((g.file, sc.dac.clone()));
            }
            // a new ground: its pictures' layers made here, its vertices on a
            // thread of their own (the old ground drawn meanwhile)
            let wanted: Vec<u32> = (0..64).map(|r| (g.file << 7) | r).chain((0..0x21).map(|r| (g.flat_file << 7) | r)).collect();
            // (one being uploaded is on its way: made again it would start
            // its upload over, for ever where that outlasts the making)
            let pending = self.uploads.iter().any(|u| u.slot == Slot::Ground && u.key == g.key);
            if self.ground.as_ref().is_none_or(|c| c.0 != g.key)
                && !pending
                && self.ground_job.as_ref().is_none_or(|j| j.0 != g.key)
                && self.pictures.all_ready(wanted)
            {
                let mut pics = HashMap::new();
                let flat_pics = (0..0x21).map(|r| (g.flat_file << 7) | r);
                for pic in (0..64).map(|r| (g.file << 7) | r).chain(flat_pics) {
                    if let (Some(l), Some(p)) = (self.layer(pic), self.pictures.get(pic)) {
                        pics.insert(pic, (l.0, l.1, p.w as f32, p.h as f32, p.scale as f32));
                    }
                }
                let (tx, rx) = std::sync::mpsc::channel();
                let ground = g.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(ground_verts(&ground, &pics));
                });
                self.ground_job = Some((g.key, rx));
            }
        }
        if let Some((key, rx)) = &self.ground_job {
            if let Ok((origin, gv, tv)) = rx.try_recv() {
                let key = *key;
                self.begin_upload(Slot::Ground, key, origin, gv);
                self.begin_upload(Slot::Trees, key, origin, tv);
                self.ground_job = None;
            }
        }
        // the distant cells (Scene.far's not loaded), nearest first, each
        // made on a thread of its own, two at a time
        let wanted = far_wanted(sc);
        self.far.retain(|c, _| wanted.iter().any(|w| w.0 == *c));
        self.far_jobs.retain(|c, _| wanted.iter().any(|w| w.0 == *c));
        let mut made = Vec::new();
        for (c, (key, rx)) in &self.far_jobs {
            if let Ok(r) = rx.try_recv() {
                made.push((*c, *key, r));
            }
        }
        for (c, key, (origin, gv, tv)) in made {
            self.far_jobs.remove(&c);
            self.begin_upload(Slot::Far(c), key, origin, gv);
            self.begin_upload(Slot::FarTrees(c), key, origin, tv);
        }
        let towns = town_boxes(sc);
        for (c, key, g, step) in &wanted {
            let key = &(key ^ town_blocks_key(&towns, *c));
            let kept = self.far.get(c).is_some_and(|e| e.0 == *key && e.1.is_some() && e.2.is_some());
            if kept || self.far_jobs.get(c).is_some_and(|j| j.0 == *key) || self.uploads.iter().any(|u| u.key == *key) {
                continue;
            }
            if self.far_jobs.len() >= 2 {
                break;
            }
            let wanted: Vec<u32> = (0..64).map(|r| (g.file << 7) | r).chain((0..0x21).map(|r| (g.flat_file << 7) | r)).collect();
            if !self.pictures.all_ready(wanted.clone()) {
                continue;
            }
            let mut pics = HashMap::new();
            for pic in wanted {
                if let (Some(l), Some(p)) = (self.layer(pic), self.pictures.get(pic)) {
                    pics.insert(pic, (l.0, l.1, p.w as f32, p.h as f32, p.scale as f32));
                }
            }
            let (tx, rx) = std::sync::mpsc::channel();
            let (g, cell, step) = (g.clone(), *c, *step);
            let blocks = town_blocks(sc, cell);
            std::thread::spawn(move || {
                // (the towns over it: their streets and yards laid first)
                let g = if blocks.is_empty() { g } else { std::sync::Arc::new(g.with_blocks(&blocks)) };
                let _ = tx.send(ground_verts_of(&g, Some(cell), step, &pics));
            });
            self.far_jobs.insert(*c, (*key, rx));
        }
        if let Some(l) = &sc.land {
            // the bands' ground pictures' layers, where they are loaded
            let file = sc.ground.as_ref().map(|g| g.file);
            let tex: [Option<u32>; 4] = std::array::from_fn(|b| {
                let pic = (file? << 7) | l.records[b] as u32;
                self.pictures.ready(pic).then(|| self.layer(pic)).flatten().map(|l| l.0)
            });
            let key = l.key ^ sc.ground.as_ref().map_or(0, |g| g.key).rotate_left(17) ^ tex.iter().flatten().count() as u64;
            let pending = self.uploads.iter().any(|u| u.slot == Slot::Land && u.key == key);
            if self.land.as_ref().is_none_or(|c| c.0 != key) && self.land_job.as_ref().is_none_or(|j| j.0 != key) && !pending {
                let (tx, rx) = std::sync::mpsc::channel();
                let (l, g) = (l.clone(), sc.ground.clone());
                std::thread::spawn(move || {
                    let _ = tx.send(land_mesh(&l, g.as_deref(), tex));
                });
                self.land_job = Some((key, rx));
            }
        }
        if let Some((key, rx)) = &self.land_job {
            if let Ok((origin, vs)) = rx.try_recv() {
                let key = *key;
                self.begin_upload(Slot::Land, key, origin, vs);
                self.land_job = None;
            }
        }
        self.frame += 1;
        // the other towns' baked meshes: their pictures' layers made here,
        // their vertices on a thread (one town at a time), uploaded when done
        if let Some((id, rx)) = &self.town_job {
            if let Ok((origin, vs)) = rx.try_recv() {
                let id = *id;
                self.begin_upload(Slot::Town(id), id as u64, origin, vs);
                self.town_job = None;
            }
        }
        if self.town_job.is_none() {
            let uploading: Vec<u32> = self.uploads.iter().filter_map(|u| if let Slot::Town(t) = u.slot { Some(t) } else { None }).collect();
            let next = sc.towns.iter().find(|t| !self.towns.contains_key(&t.id) && !uploading.contains(&t.id)).cloned();
            if let Some(t) = next.filter(|t| self.pictures.all_ready(t.pics.iter().copied())) {
                let mut layers = HashMap::new();
                for &pic in &t.pics {
                    if let Some(l) = self.layer(pic) {
                        layers.insert(pic, l);
                    }
                }
                let (tx, rx) = std::sync::mpsc::channel();
                let (tid, town) = (t.id, t.clone());
                std::thread::spawn(move || {
                    let mut vs = Vec::with_capacity(town.verts.len());
                    for tri in town.verts.chunks(3) {
                        let Some(&(layer, size)) = layers.get(&tri[0].pic) else { continue };
                        for v in tri {
                            vs.push(Vert { pos: v.pos, uv: v.uv, layer, size, flags: (v.glow as u32) << 16, ext: [0.0; 2] });
                        }
                    }
                    let _ = tx.send((town.origin, vs));
                });
                self.town_job = Some((tid, rx));
            }
        }
        for i in &sc.models {
            let key = i.mesh.key;
            if let Some(e) = self.meshes.get_mut(&key) {
                e.last = self.frame;
                continue;
            }
            if !self.pictures.all_ready(i.mesh.verts.iter().step_by(3).map(|v| v.pic)) {
                continue;
            }
            let mut vs = Vec::with_capacity(i.mesh.verts.len());
            for t in i.mesh.verts.chunks(3) {
                let Some((layer, size)) = self.layer(t[0].pic) else { continue };
                for v in t {
                    vs.push(Vert { pos: v.pos, uv: v.uv, layer, size, flags: (v.glow as u32) << 16, ext: [0.0; 2] });
                }
            }
            let buf = self.buffer(&vs, wgpu::BufferUsages::VERTEX);
            let radius = vs.iter().map(|v| v.pos.iter().map(|p| p * p).sum::<f32>()).fold(0.0, f32::max).sqrt();
            self.meshes.insert(key, MeshBuf { buf, n: vs.len() as u32, last: self.frame, radius });
        }
        self.upload_step();
        // meshes unused for a minute's frames go
        if self.meshes.len() > 512 {
            let now = self.frame;
            let casters = &self.casters;
            let casting: std::collections::HashSet<u64> = casters.keys().map(|k| k.0).collect();
            self.meshes.retain(|k, e| now - e.last < 4000 || casting.contains(k));
        }
    }

    /// The grass about the camera made (a tile's once), and gathered again
    /// when the camera is over another tile.
    fn grow(&mut self, sc: &Scene) {
        let Some(g) = sc.ground.as_ref().filter(|_| self.grassy && sc.area == 1) else {
            self.grass_buf = None;
            return;
        };
        if self.tufts_for.0 != g.key || self.tufts_for.1 != sc.dac {
            if !(0..64).all(|r| self.pictures.ready((g.file << 7) | r)) {
                return;
            }
            self.tufts.clear();
            self.tufts_for = (g.key, sc.dac.clone());
            self.grass_buf = None;
        }
        let c = sc.camera.pos;
        let here = ((c[0] / 256.0).floor() as i64, ((g.origin_z - c[2]) / 256.0).floor() as i64);
        if self.grass_buf.as_ref().is_some_and(|b| b.2 == here) {
            return;
        }
        let mut all: Vec<Tuft> = Vec::new();
        for dz in -GRASS_TILES..=GRASS_TILES {
            for dx in -GRASS_TILES..=GRASS_TILES {
                if dx * dx + dz * dz > (GRASS_TILES + 1) * (GRASS_TILES + 1) {
                    continue;
                }
                let (tx, tz) = (here.0 + dx, here.1 + dz);
                let pictures = &mut self.pictures;
                let tile = self.tufts.entry((tx, tz)).or_insert_with(|| {
                    let Some(p) = g.tile(tx, tz).and_then(|t| pictures.get(t.2)) else { return Vec::new() };
                    tufts_of(g, tx, tz, p, &sc.dac)
                });
                all.extend(tile.iter().map(|t| Tuft { pos: [t.pos[0] + (dx * 256) as f32, t.pos[1], t.pos[2] - (dz * 256) as f32], look: t.look }));
            }
        }
        if self.tufts.len() > 4000 {
            self.tufts.retain(|k, _| (k.0 - here.0).abs() <= 2 * GRASS_TILES && (k.1 - here.1).abs() <= 2 * GRASS_TILES);
        }
        let dummy = [0u8; std::mem::size_of::<Tuft>()];
        let buf = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: if all.is_empty() { &dummy } else { bytemuck::cast_slice(&all) },
            usage: wgpu::BufferUsages::VERTEX,
        });
        self.grass_buf = Some((buf, all.len() as u32, here, g.origin_z));
    }

    /// Draw `sc` into `view` (w x h), the original's final screen `screen`
    /// laid over where it drew after its view.
    pub fn draw(&mut self, sc: &Scene, screen: &[u8], view: &wgpu::TextureView, w: u32, h: u32) {
        let t0 = std::time::Instant::now();
        self.keep(sc);
        self.grow(sc);
        let c = sc.camera.pos;
        let rel = |p: [f64; 3]| [p[0] - c[0], p[1] - c[1], p[2] - c[2]];
        // the queued billboards, from the camera
        let mut bills = Vec::with_capacity(sc.billboards.len() * 6);
        let mut order: Vec<_> = sc.billboards.iter().collect();
        // (the see-through ones last, the far before the near)
        let away = |b: &daggerfall::scene::Billboard| rel(b.pos).iter().map(|v| v * v).sum::<f64>();
        order.sort_by(|a, b| match (GHOSTS.contains(&(a.pic >> 7)), GHOSTS.contains(&(b.pic >> 7))) {
            (true, true) => away(b).total_cmp(&away(a)),
            (a, b) => a.cmp(&b),
        });
        let mut solid_bills = 0;
        for b in order {
            let p = rel(b.pos);
            self.billboard(b, [p[0] as f32, p[1] as f32, p[2] as f32], sc.clock, &mut bills);
            if !GHOSTS.contains(&(b.pic >> 7)) {
                solid_bills = bills.len() as u32;
            }
        }
        // the instances: 0 the camera's, 1 the ground's (and its trees'),
        // 2 the land's, then the models'
        let origin = |k: &Option<Kept>| k.as_ref().map_or([0.0; 3], |k| k.3);
        let mut insts = vec![Inst::at([0.0; 3]), Inst::at(rel(origin(&self.ground))), Inst::at(rel(origin(&self.land)))];
        let mut draws = Vec::with_capacity(sc.models.len());
        for i in &sc.models {
            let Some(e) = self.meshes.get(&i.mesh.key) else { continue };
            let t = rel(i.pos);
            let row = |r: [f32; 3]| [r[0], r[1], r[2], 0.0];
            insts.push(Inst { r0: row(i.rot[0]), r1: row(i.rot[1]), r2: row(i.rot[2]), t: [t[0] as f32, t[1] as f32, t[2] as f32, 0.0] });
            draws.push((i.mesh.key, e.n, insts.len() as u32 - 1, t, e.radius));
        }
        // the distant cells drawn (their ground's instance, its trees'), and
        // the cover texture: the cells drawn in detail, the coarse land left
        // out under them
        let wanted = far_wanted(sc);
        let mut far_insts = Vec::new();
        // (the cells wholly outside the view left out: their eight corners -
        // the cell's square, from far under the eye to the ranges' tops -
        // all on the outer side of one of the view's four planes, as the
        // vertex shader projects them)
        let oz = sc.ground.as_ref().map(|g| g.origin_z).or(sc.far.first().map(|g| g.origin_z)).unwrap_or(0.0);
        let vwide = if self.wide { (200.0 * w as f64 / h.max(1) as f64).max(320.0) } else { 320.0 };
        let (px, py, pz, pw) = (sc.camera.proj[0], sc.camera.proj[1] / 256.0, sc.camera.proj[2], sc.camera.proj[3] / 256.0);
        let vm = sc.camera.view;
        let outside = |cell: u32| {
            let (x0, zz0) = ((cell % 1000) as f64 * 32768.0, (cell / 1000) as f64 * 32768.0);
            let mut out = [true; 5];
            for k in 0..8 {
                let (x, zz) = (x0 + (k & 1) as f64 * 32768.0, zz0 + ((k >> 1) & 1) as f64 * 32768.0);
                let y = if k & 4 == 0 { -60_000.0 } else { 4_000.0 };
                let p = [x - c[0], y - c[1], (oz - zz) - c[2]];
                let v = |r: usize| vm[r][0] * p[0] + vm[r][1] * p[1] + vm[r][2] * p[2];
                let (vx, vy, vz) = (v(0), v(1), v(2));
                out[0] &= vx * px + (py - 160.0 - vwide / 2.0) * vz > 0.0;
                out[1] &= vx * px + (py - 160.0 + vwide / 2.0) * vz < 0.0;
                out[2] &= -vy * pz - pw * vz > 0.0;
                out[3] &= 200.0 * vz - vy * pz - pw * vz < 0.0;
                out[4] &= vz < 8.0;
            }
            out.iter().any(|&o| o)
        };
        for (c, ..) in &wanted {
            if outside(*c) {
                continue;
            }
            if let Some(e) = self.far.get(c) {
                for (ground, k) in [(true, &e.1), (false, &e.2)] {
                    if let Some(k) = k {
                        insts.push(Inst::at(rel(k.3)));
                        far_insts.push((*c, ground, insts.len() as u32 - 1));
                    }
                }
            }
        }
        let mut cover = vec![0u8; COVER * COVER];
        let mut cover_at = [0f32; 4];
        if let Some(oz) = sc.ground.as_ref().map(|g| g.origin_z).or(sc.far.first().map(|g| g.origin_z)) {
            let (col, row) = ((c[0] / 32768.0).floor() as i64, ((oz - c[2]) / 32768.0).floor() as i64);
            let (c0, r0) = (col - COVER as i64 / 2, row - COVER as i64 / 2);
            let mut mark = |cell: u32| {
                let (i, j) = ((cell % 1000) as i64 - c0, (cell / 1000) as i64 - r0);
                if (0..COVER as i64).contains(&i) && (0..COVER as i64).contains(&j) {
                    cover[j as usize * COVER + i as usize] = 1;
                }
            };
            for &cell in sc.ground.as_ref().map_or(&[][..], |g| &g.slots[..]) {
                if cell != 0xFFFF_FFFF {
                    mark(cell);
                }
            }
            for (cell, ..) in &wanted {
                if self.far.get(cell).is_some_and(|e| e.1.is_some()) {
                    mark(*cell);
                }
            }
            cover_at = [(c0 as f64 * 32768.0 - c[0]) as f32, (oz - c[2] - r0 as f64 * 32768.0) as f32, 0.0, 0.0];
        }
        write(&self.queue, &self.cover_tex, 0, COVER as u32, COVER as u32, 1, &cover);
        let mut town_insts = Vec::with_capacity(sc.towns.len());
        for t in &sc.towns {
            if let Some(k) = self.towns.get(&t.id) {
                insts.push(Inst::at(rel(k.3)));
                town_insts.push((t.id, insts.len() as u32 - 1));
            }
        }
        let t_verts = t0.elapsed();
        let mut pal = [0f32; 1024];
        for i in 0..256 {
            for k in 0..3 {
                pal[i * 4 + k] = (sc.dac.get(i * 3 + k).copied().unwrap_or(0) as f32 / 63.0).powf(2.2);
            }
            pal[i * 4 + 3] = 1.0;
        }
        write(&self.queue, &self.pal, 0, 256, 1, 16, bytemuck::cast_slice(&pal));
        // (only where the row darkens the rest: a row near the identity, a
        // dull day's, leaves many colours as they are that are not lit)
        let mut lit: Vec<u8> = match &sc.shade_row {
            Some(row) => (0..256).map(|i| (i != 0 && row.get(i) == Some(&(i as u8))) as u8).collect(),
            None => vec![0; 256],
        };
        if lit.iter().filter(|&&v| v != 0).count() > 8 {
            lit.fill(0);
        }
        write(&self.queue, &self.lit_mask, 0, 256, 1, 1, &lit);
        // the virtual frame's width: the target's shape at the original's
        // 200 rows (320 at 16:10 or narrower)
        let vw = if self.wide { (200.0 * w as f32 / h.max(1) as f32).max(320.0) } else { 320.0 };
        if let Some(p) = &sc.sky {
            if self.pano_sent != p.texels {
                write(&self.queue, &self.pano_tex, 0, 1024, p.rows.min(213), 1, &p.texels[..(1024 * p.rows.min(213)) as usize]);
                self.pano_sent = p.texels.clone();
            }
        }
        let blank = [0u8; 64000];
        write(&self.queue, &self.sky_tex, 0, 320, 200, 1, if sc.before.len() == 64000 { &sc.before } else { &blank });
        let over: &[u8] = if screen.len() == 64000 { screen } else { &blank };
        write(&self.queue, &self.over_tex, 0, 320, 200, 1, over);
        // the interface: what changed after the view, and the rows below it
        let rows = (2.0 * sc.camera.half_h).clamp(0.0, 200.0) as usize;
        let after = (sc.after.len() == 64000).then_some(&sc.after);
        // the original's weather left out (drawn here at full size), where
        // nothing drew over it after
        let rain = (sc.weather_after.len() == 64000 && sc.weather_drawn.len() == 64000).then_some((&sc.weather_after, &sc.weather_drawn));
        // (plain loops over the rows above the interface, the rest all
        // interface)
        let top = (rows * 320).min(64000);
        let mut mask = vec![1u8; 64000];
        match after {
            Some(a) => mask[..top].iter_mut().zip(&over[..top]).zip(&a[..top]).for_each(|((m, o), a)| *m = (o != a) as u8),
            None => mask[..top].fill(0),
        }
        if let Some((wa, wd)) = rain {
            for (((m, o), w), d) in mask.iter_mut().zip(over).zip(wa.iter()).zip(wd.iter()) {
                *m &= !(*d && o == w) as u8;
            }
        }
        write(&self.queue, &self.mask_tex, 0, 320, 200, 1, &mask);
        let v = &sc.camera.view;
        // the camera's right and up in the world, for the billboards
        let inv = invert(v);
        let axis = |d: [f64; 3]| -> [f32; 4] {
            let r = [0, 1, 2].map(|i| inv[i][0] * d[0] + inv[i][1] * d[1] + inv[i][2] * d[2]);
            let n = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt().max(1e-9);
            [(r[0] / n) as f32, (r[1] / n) as f32, (r[2] / n) as f32, 0.0]
        };
        let right = axis([1.0, 0.0, 0.0]);
        let flat = {
            let n = (right[0] * right[0] + right[2] * right[2]).sqrt().max(1e-9);
            [right[0] / n, 0.0, right[2] / n, 0.0]
        };
        let u = Uniforms {
            proj: [sc.camera.proj[0] as f32, (sc.camera.proj[1] / 256.0) as f32, sc.camera.proj[2] as f32, (sc.camera.proj[3] / 256.0) as f32],
            view0: [v[0][0] as f32, v[0][1] as f32, v[0][2] as f32, 0.0],
            view1: [v[1][0] as f32, v[1][1] as f32, v[1][2] as f32, 0.0],
            view2: [v[2][0] as f32, v[2][1] as f32, v[2][2] as f32, 0.0],
            inv0: [inv[0][0] as f32, inv[0][1] as f32, inv[0][2] as f32, 0.0],
            inv1: [inv[1][0] as f32, inv[1][1] as f32, inv[1][2] as f32, 0.0],
            inv2: [inv[2][0] as f32, inv[2][1] as f32, inv[2][2] as f32, 0.0],
            misc: [8.0, 2_000_000.0, 0.0, if std::env::var_os("GPU_CORNERS").is_some() { 1.0 } else { 0.0 }],
            bb_right: right,
            bb_flat: flat,
            bb_up: axis([0.0, -1.0, 0.0]),
            sun: [0.0; 4],
            light: [0.0; 4],
            fog: [0.0; 4],
            sh_r: [0.0; 4],
            sh_u: [0.0; 4],
            sh_f: [0.0; 4],
            casc: [[0.0; 4]; CASCADES],
            lamp: [0.0; 4],
            lights: [[0.0; 4]; 16],
            light_k: [[0.0; 4]; 4],
            light_s: [[-1.0; 4]; 4],
            nlights: [0; 4],
            zenith: [0.0; 4],
            cam: [(c[0] % 1_048_576.0) as f32, (c[1] % 1_048_576.0) as f32, (c[2] % 1_048_576.0) as f32, sc.weather as f32],
            frame: [vw, (vw - 320.0) / 2.0, if sc.area == 1 { 0.0 } else { 1.0 }, 0.0],
            pano: sc.sky.as_ref().map_or([0; 4], |p| [p.start, p.off_rows, p.down, p.other]),
            pano2: [sc.sky.as_ref().map_or(0, |p| p.fill as u32), sc.sky.is_some() as u32, 0, 0],
            cover: cover_at,
            mist: [0.0; 4],
            sun_tint: [1.0, 1.0, 1.0, 0.0],
            air: [0.0; 4],
            grass: [0.0; 4],
            size: [w as f32, h as f32, 1.0 / w.max(1) as f32, 1.0 / h.max(1) as f32],
        };
        let time = self.time.unwrap_or_else(|| self.start.elapsed().as_secs_f32()) % 3600.0;
        let mut u = self.lighting(sc, u, time);
        u.zenith[3] = time;
        u.lamp[0] = if sc.flats_unlit { 1.0 } else { 0.0 };
        u.lamp[1] = if self.smooth { 1.0 } else { 0.0 };
        if let Some((_, _, at, oz)) = &self.grass_buf {
            u.grass = [(at.0 as f64 * 256.0 - c[0]) as f32, -c[1] as f32, (oz - at.1 as f64 * 256.0 - c[2]) as f32, GRASS_TILES as f32 * 256.0];
        }
        let sunny = u.sun[3] > 0.0;
        // the lamps' cubes to draw this frame: each its faces' instances
        let cube_draws = self.lamp_cubes(sc, &mut u, &mut insts);
        self.queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&u));
        {
            // the billboards turned across the sun's direction for its shadows
            let (d0, d2) = (u.sun[0], u.sun[2]);
            let n = (d0 * d0 + d2 * d2).sqrt();
            let across = if n < 1e-6 { flat } else { [-d2 / n, 0.0, d0 / n, 0.0] };
            for (k, b) in self.shadow_uniforms.iter().enumerate() {
                let su = Uniforms { bb_right: across, bb_flat: across, misc: [u.misc[0], u.misc[1], k as f32, 0.0], ..u };
                self.queue.write_buffer(b, 0, bytemuck::bytes_of(&su));
            }
        }
        let vb = self.buffer(&bills, wgpu::BufferUsages::VERTEX);
        let ib = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&insts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        self.size_targets(w, h);
        let ground = sc.ground.as_ref().and(self.ground.as_ref());
        let trees = sc.ground.as_ref().and(self.trees.as_ref());
        let land = sc.land.as_ref().and(self.land.as_ref());
        // everything but the land: (vertices, count, instance), the models'
        // last with their places from the camera and their reach
        let mut solids: Vec<(&wgpu::Buffer, u32, u32)> = Vec::new();
        let mut models: Vec<(&wgpu::Buffer, u32, u32, [f64; 3], f32)> = Vec::new();
        // the other towns and the distant cells
        let mut far: Vec<(&wgpu::Buffer, u32, u32)> = Vec::new();
        if solid_bills > 0 {
            solids.push((&vb, solid_bills, 0));
        }
        for k in [ground, trees].into_iter().flatten() {
            solids.push((&k.1, k.2, 1));
        }
        for (key, n, inst, at, radius) in &draws {
            if let Some(e) = self.meshes.get(key) {
                models.push((&e.buf, *n, *inst, *at, *radius));
            }
        }
        for (t, inst) in &town_insts {
            if let Some(k) = self.towns.get(t) {
                far.push((&k.1, k.2, *inst));
            }
        }
        for (cell, ground, inst) in &far_insts {
            if let Some(e) = self.far.get(cell) {
                if let Some(k) = if *ground { e.1.as_ref() } else { e.2.as_ref() } {
                    far.push((&k.1, k.2, *inst));
                }
            }
        }
        // GPU_NO_TOWNS: the other towns left out (to measure what they add)
        if std::env::var_os("GPU_NO_TOWNS").is_some() {
            far.clear();
        }
        let targets = self.targets.as_ref().unwrap();
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        let casting = |enc: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, draw: &mut dyn FnMut(&mut wgpu::RenderPass)| {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_vertex_buffer(1, ib.slice(..));
            draw(&mut pass);
        };
        if sunny {
            for (k, view) in self.shadow_views.iter().enumerate() {
                casting(&mut enc, view, &mut |pass| {
                    pass.set_pipeline(&self.shadow);
                    pass.set_bind_group(0, &self.bind_shadow[k], &[]);
                    for &(buf, n, i) in &solids {
                        pass.set_vertex_buffer(0, buf.slice(..));
                        pass.draw(0..n, i..i + 1);
                    }
                    // (the models that reach over the map)
                    let c = u.casc[k];
                    for &(buf, n, i, p, radius) in &models {
                        let on = |a: [f32; 4], mid: f32| ((p[0] as f32 * a[0] + p[1] as f32 * a[1] + p[2] as f32 * a[2]) - mid).abs() < 1.0 / c[2] + radius;
                        if on(u.sh_r, c[0]) && on(u.sh_u, c[1]) {
                            pass.set_vertex_buffer(0, buf.slice(..));
                            pass.draw(0..n, i..i + 1);
                        }
                    }
                });
            }
        }
        for (face, at, cast) in &cube_draws {
            let data: [f32; 8] = [at[0], at[1], at[2], 0.0, f32::from_bits(face % 6), 0.0, 0.0, 0.0];
            self.queue.write_buffer(&self.faces, *face as u64 * 256, bytemuck::cast_slice(&data));
            casting(&mut enc, &self.cube_views[*face as usize], &mut |pass| {
                pass.set_pipeline(&self.cube);
                pass.set_bind_group(0, &self.bind_shadow[0], &[]);
                pass.set_bind_group(1, &self.bind_faces, &[face * 256]);
                for (key, i) in cast {
                    if let Some(e) = self.meshes.get(key) {
                        pass.set_vertex_buffer(0, e.buf.slice(..));
                        pass.draw(0..e.n, *i..*i + 1);
                    }
                }
            });
        }
        // (nothing but the original's screen before the world is up)
        let world = sc.area != 0;
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &targets.msaa,
                    resolve_target: Some(&targets.hdr),
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Discard },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &targets.depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            if world {
                pass.set_bind_group(0, &self.bind_world, &[]);
                pass.set_pipeline(&self.world);
                pass.set_vertex_buffer(1, ib.slice(..));
                // (the near first: what they hide is not shaded)
                let models = models.iter().map(|m| (m.0, m.1, m.2));
                for (buf, n, i) in models.chain(solids.iter().copied()).chain(far.iter().copied()).chain(land.map(|k| (&k.1, k.2, 2))) {
                    pass.set_vertex_buffer(0, buf.slice(..));
                    pass.draw(0..n, i..i + 1);
                }
                if let Some((buf, n, ..)) = self.grass_buf.as_ref().filter(|b| b.1 > 0) {
                    pass.set_pipeline(&self.grass);
                    pass.set_vertex_buffer(0, buf.slice(..));
                    pass.draw(0..12, 0..*n);
                }
                // the sky where nothing is drawn
                pass.set_pipeline(&self.sky);
                pass.draw(0..3, 0..1);
                // the ghosts, over what is behind them
                if solid_bills < bills.len() as u32 {
                    pass.set_pipeline(&self.ghost);
                    pass.set_vertex_buffer(0, vb.slice(..));
                    pass.draw(solid_bills..bills.len() as u32, 0..1);
                }
            }
        }
        let on_screen = |enc: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, keep: bool, steps: &[(&wgpu::RenderPipeline, &wgpu::BindGroup, Option<&wgpu::BindGroup>)]| {
            let load = if keep { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color::BLACK) };
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, resolve_target: None, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            for (pipe, zero, one) in steps {
                pass.set_pipeline(pipe);
                pass.set_bind_group(0, *zero, &[]);
                if let Some(b) = one {
                    pass.set_bind_group(1, *b, &[]);
                }
                pass.draw(0..3, 0..1);
            }
        };
        let g = &self.bind_world;
        let mut last = Vec::new();
        if world {
            on_screen(&mut enc, &targets.air[0], false, &[(&self.air, g, Some(&targets.b_air))]);
            on_screen(&mut enc, &targets.air[1], false, &[(&self.blur, g, Some(&targets.b_blur))]);
            for (k, view) in targets.glow.iter().enumerate() {
                let pipe = if k == 0 { &self.bright } else { &self.down };
                on_screen(&mut enc, view, false, &[(pipe, g, Some(&targets.b_down[k]))]);
            }
            for k in (0..targets.glow.len() - 1).rev() {
                on_screen(&mut enc, &targets.glow[k], true, &[(&self.up, g, Some(&targets.b_up[k]))]);
            }
            last.push((&self.last, g, Some(&targets.b_final)));
            if sc.weather != 0 {
                last.push((&self.weather, g, None));
            }
        }
        if !(self.bare && world) {
            last.push((&self.over, &self.bind_over, None));
        }
        on_screen(&mut enc, view, false, &last);
        let t_enc = t0.elapsed();
        self.queue.submit([enc.finish()]);
        if std::env::var_os("GPU_TIMES").is_some() {
            let _ = self.device.poll(wgpu::Maintain::Wait);
            eprintln!("{} draws, {} billboard vertices, {} cube faces: prepared {:?}, encoded {:?}, done {:?}", solids.len() + models.len() + far.len(), bills.len(), cube_draws.len(), t_verts, t_enc, t0.elapsed());
        }
    }

    /// The passes' targets at w x h (kept while that stays).
    fn size_targets(&mut self, w: u32, h: u32) {
        if self.targets.as_ref().is_some_and(|t| t.size == (w, h)) {
            return;
        }
        let make = |w: u32, h: u32, samples: u32, format, more: wgpu::TextureUsages| {
            self.device
                .create_texture(&wgpu::TextureDescriptor {
                    label: None,
                    size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: samples,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | more,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        let read = wgpu::TextureUsages::TEXTURE_BINDING;
        let msaa = make(w, h, MSAA, HDR, wgpu::TextureUsages::empty());
        let depth = make(w, h, MSAA, wgpu::TextureFormat::Depth32Float, read);
        let hdr = make(w, h, 1, HDR, read);
        let (hw, hh) = (w.div_ceil(2), h.div_ceil(2));
        let air = [make(hw, hh, 1, HDR, read), make(hw, hh, 1, HDR, read)];
        let glow: Vec<_> = (0..GLOWS).map(|k| make(hw >> k, hh >> k, 1, HDR, read)).collect();
        let bind = |a: &wgpu::TextureView, b: &wgpu::TextureView, c: &wgpu::TextureView| {
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.post_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&depth) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(a) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(b) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(c) },
                    wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.linear) },
                ],
            })
        };
        let one = |a: &wgpu::TextureView| bind(a, a, a);
        self.targets = Some(Targets {
            size: (w, h),
            b_air: one(&hdr),
            b_blur: one(&air[0]),
            b_down: (0..GLOWS).map(|k| one(if k == 0 { &hdr } else { &glow[k - 1] })).collect(),
            b_up: (0..GLOWS - 1).map(|k| one(&glow[k + 1])).collect(),
            b_final: bind(&hdr, &air[1], &glow[0]),
            msaa,
            depth,
            hdr,
            air,
            glow,
        });
    }

    /// The shadow cubes given to the nearest lamps (`u.light_s`), and the
    /// faces to draw for those whose lamp or models changed: the face, the
    /// lamp's place from the camera, and the models by mesh and instance.
    /// A cube is kept while its lamp and the models in its reach stay as
    /// they are, so a still room costs nothing; two are drawn a frame at
    /// most.
    fn lamp_cubes(&mut self, sc: &Scene, u: &mut Uniforms, insts: &mut Vec<Inst>) -> Vec<Face> {
        let c = sc.camera.pos;
        let whole = |p: [f64; 3]| p.map(|v| (v * 4.0).round() as i64);
        // a new place: nothing remembered
        let place = (sc.area, (sc.area == 2).then(|| whole(sc.models.first().map_or([0.0; 3], |m| m.pos)).map(|v| v >> 18)));
        if self.casters_for != place {
            self.casters_for = place;
            self.casters.clear();
            self.cubes = [None; CUBES];
        }
        for i in &sc.models {
            if let Some(m) = self.meshes.get(&i.mesh.key) {
                self.casters.insert((i.mesh.key, whole(i.pos)), Caster { rot: i.rot, pos: i.pos, radius: m.radius, last: self.frame });
            }
        }
        // those near, in front and not drawn lately have moved or gone
        let (now, view) = (self.frame, sc.camera.view);
        self.casters.retain(|_, k| {
            let d = [k.pos[0] - c[0], k.pos[1] - c[1], k.pos[2] - c[2]];
            let v = |r: usize| view[r][0] * d[0] + view[r][1] * d[1] + view[r][2] * d[2];
            let far = d.iter().map(|v| v * v).sum::<f64>().sqrt();
            let ahead = v(2) > 0.0 && v(0).abs() < 0.5 * v(2) && v(1).abs() < 0.3 * v(2) && far < 700.0;
            far < 9000.0 && !(ahead && now - k.last > 6)
        });
        // the lamps that get one: the nearest but the player's own light
        let lamps: Vec<(usize, [f64; 3], f32)> = (0..u.nlights[0] as usize)
            .map(|i| (i, u.lights[i]))
            .filter(|(_, l)| l[0] * l[0] + l[1] * l[1] + l[2] * l[2] > 3600.0)
            .take(CUBES)
            .map(|(i, l)| (i, [l[0] as f64 + c[0], l[1] as f64 + c[1], l[2] as f64 + c[2]], l[3]))
            .collect();
        let mut out = Vec::new();
        let mut drawn = 0;
        let at_most = if self.settling { CUBES } else { 2 };
        for (i, pos, reach) in &lamps {
            let id = whole(*pos);
            let cast: Vec<_> = self
                .casters
                .iter()
                .filter(|(_, k)| (0..3).map(|a| (k.pos[a] - pos[a]).powi(2)).sum::<f64>().sqrt() < (reach + k.radius) as f64)
                .collect();
            let mut key = cast.len() as u64;
            for ((mesh, at), k) in &cast {
                let mut h = *mesh;
                for v in at.iter().map(|&v| v as u64).chain(k.rot.iter().flatten().map(|v| v.to_bits() as u64)) {
                    h = (h ^ v).wrapping_mul(0x100_0000_01B3).rotate_left(29);
                }
                key = key.wrapping_add(h);
            }
            let had = self.cubes.iter().position(|s| s.is_some_and(|s| s.0 == id));
            let slot = had.or_else(|| {
                // one of no lamp now near
                self.cubes.iter().position(|s| s.is_none_or(|s| !lamps.iter().any(|l| whole(l.1) == s.0)))
            });
            let Some(slot) = slot else { continue };
            let fresh = self.cubes[slot].is_some_and(|s| s == (id, key));
            if !fresh && drawn < at_most {
                drawn += 1;
                let first = insts.len() as u32;
                let mut list = Vec::with_capacity(cast.len());
                for (n, ((mesh, _), k)) in cast.iter().enumerate() {
                    let row = |r: [f32; 3]| [r[0], r[1], r[2], 0.0];
                    let t = [(k.pos[0] - c[0]) as f32, (k.pos[1] - c[1]) as f32, (k.pos[2] - c[2]) as f32, 0.0];
                    insts.push(Inst { r0: row(k.rot[0]), r1: row(k.rot[1]), r2: row(k.rot[2]), t });
                    list.push((*mesh, first + n as u32));
                }
                let at = [u.lights[*i][0], u.lights[*i][1], u.lights[*i][2]];
                for f in 0..6 {
                    out.push((slot as u32 * 6 + f, at, list.clone()));
                }
                self.cubes[slot] = Some((id, key));
            } else if !fresh && had.is_none() {
                // (not drawn yet: no shadow till it is)
                continue;
            }
            u.light_s[i / 4][i % 4] = slot as f32;
        }
        out
    }

    /// The sun, the ambient and exposure (the overall level the original's
    /// light row gives, the time of day's), and the haze toward the
    /// horizon's colour in the original's own sky.
    fn lighting(&self, sc: &Scene, mut u: Uniforms, time: f32) -> Uniforms {
        let s = sc.sun;
        let n = (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt().max(1e-6);
        let mut dir = [s[0] / n, s[1] / n, s[2] / n];
        // by night the moon, across the sky from the sun
        let moon = dir[1] > 0.0;
        if moon {
            dir = [-dir[0], -dir[1], -dir[2]];
        }
        // the sun's height: y grows downwards
        let height = (-dir[1]).max(0.0);
        // under an overcast sky, fog, rain or snow the sun is hidden (a soft
        // light from the sky); half hidden under clouds
        let kind = sc.sky_weather & 0x7F;
        let dull = sc.weather != 0 || sc.sky_weather & 0x80 != 0 || kind >= 3;
        let cloudy = kind == 1 || kind == 2;
        let (strength, ambient) = if dull {
            (0.15 * height.sqrt(), 0.6)
        } else if moon {
            (0.55 * height.sqrt(), 0.55)
        } else if cloudy {
            (0.6 * height.sqrt(), 0.48)
        } else {
            (height.sqrt(), 0.4)
        };
        // a level ground under the sun comes out as bright as the
        // original's ground at this light
        // (the shade row's ratio is of gamma-encoded colours: linear, it
        // is its 2.2th power)
        // (past the full level - under snow the game's light runs on to 3Fh,
        // the original then drawing all unshaded - the day's light)
        let level = sc.brightness.clamp(0.05, if sc.weather == 5 { 1.25 } else { 1.0 }).powf(2.2);
        // (indoors no sun)
        let strength = if sc.area == 1 { strength } else { 0.0 };
        // the reference: level ground in the sun comes out as the original
        // draws it (walls in shade darker, as under a sun they are)
        // (a clear day a little brighter than that: the bright end is eased,
        // not cut)
        let day = if dull || moon || sc.area != 1 { 1.0 } else { 1.0 + 0.3 * height.sqrt() };
        let exposure = level * day / (ambient + strength * height);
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
        u.sh_r = [r[0], r[1], r[2], 0.0];
        u.sh_u = [uu[0], uu[1], uu[2], 0.0];
        u.sh_f = [f[0], f[1], f[2], 0.5 / SHADOW_DEPTH];
        // each map's middle ahead of the camera, moved in whole texels of
        // the world so its edges stay put as the camera moves
        let (v, at) = (sc.camera.view[2], sc.camera.pos);
        let ahead = [v[0], v[1], v[2]];
        for (k, half) in SHADOW_HALF.iter().enumerate() {
            let texel = 2.0 * half / SHADOW as f64;
            let on = |a: [f32; 3]| -> f32 {
                let d = |p: [f64; 3]| p[0] * a[0] as f64 + p[1] * a[1] as f64 + p[2] * a[2] as f64;
                let world = d(at);
                (((world + d(ahead) * half * 0.7) / texel).round() * texel - world) as f32
            };
            u.casc[k] = [on(r), on(uu), (1.0 / half) as f32, texel as f32];
        }
        u.light = [ambient, exposure, 0.0, level];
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
            // (a flame's flicker, each its own; the player's light steady)
            let id = ((p[0] as f64 + c[0]) * 0.37 + (p[2] as f64 + c[2]) * 0.73).rem_euclid(100.0) as f32;
            let own = p[0] * p[0] + p[1] * p[1] + p[2] * p[2] < 3600.0;
            let flicker = if own { 0.0 } else { 0.035 * (time * 9.1 + id).sin() + 0.03 * (time * 14.3 + id * 2.1).sin() + 0.02 * (time * 23.7 + id * 3.7).sin() };
            u.light_k[i / 4][i % 4] = *k * (1.0 + flicker);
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
        // the haze: half way to the horizon's colour at about 6 km (closer
        // under a dull sky, and in fog), and a mist lying in the hollows
        // below the eye (the denser the duller the day)
        let haze = if kind == 3 { 20.0 } else if dull { 12.0 } else { 1.0 };
        u.fog = [c[0], c[1], c[2], haze / 340_000.0];
        // the original's own fog: its colour, and 95% of it at three times
        // its far end on a foggy day, ten on an overcast one (the modern
        // view reaches far past the original's: not a wall at arm's length)
        if let Some((start, far, colour)) = sc.fog {
            let k = colour as usize * 3;
            let fc = [0, 1, 2].map(|i| (sc.dac.get(k + i).copied().unwrap_or(32) as f32 / 63.0).powf(2.2));
            // (a foggy day's thick; an overcast day's, which the original
            // fogs alike, a light mist)
            let depth = ((if kind == 3 { 3.0 } else { 10.0 }) * far - start).max(400.0);
            u.fog = [fc[0], fc[1], fc[2], 3.0 / depth];
        }
        // w: how warm the sun's light is (a clear sky's low sun: full under
        // some 15 degrees, none from 40)
        let warm = if dull || moon || sc.area != 1 { 0.0 } else { 1.0 - ((height - 0.26) / (0.64 - 0.26)).clamp(0.0, 1.0) };
        u.mist = [if kind == 3 { 1.0 / 30_000.0 } else if dull { 1.0 / 120_000.0 } else { 1.0 / 400_000.0 }, 1.0 / 6_000.0, dull as u32 as f32, warm];
        u.sun_tint = if moon {
            [0.72, 0.86, 1.25, 1.0]
        } else {
            let to = [1.28, 0.84, 0.54];
            let t = [0, 1, 2].map(|i| 1.0 + (to[i] - 1.0) * warm);
            [t[0], t[1], t[2], 0.0]
        };
        // the air: shafts in a clear sky, the more the lower the sun; the
        // lamps' glow by night, indoors and (thickest) in a dungeon
        let shafts = if dull || moon || sc.area != 1 { 0.0 } else { (0.5 + 1.5 * warm) / 100_000.0 };
        let glow = match sc.area {
            2 => 0.6,
            3 => 1.6,
            _ => 1.2 * (1.0 - sc.brightness).clamp(0.0, 1.0),
        };
        u.air = [glow * GLOW, shafts, 1.0, if sc.weather == 4 { 1.0 } else { 0.0 }];
        // overhead: the sky's top rows
        let mut z = [0f32; 3];
        if sc.before.len() == 64000 {
            for x in 0..320 {
                let i = sc.before[2 * 320 + x] as usize * 3;
                for (k, v) in z.iter_mut().enumerate() {
                    *v += (sc.dac.get(i + k).copied().unwrap_or(0) as f32 / 63.0).powf(2.2) / 320.0;
                }
            }
        }
        u.zenith = [z[0], z[1], z[2], 0.0];
        u
    }

    /// Draw `sc` off screen at w x h into a kept target and wait for the
    /// GPU (a frame's whole cost, for timing).
    pub fn draw_wait(&mut self, sc: &Scene, screen: &[u8], w: u32, h: u32) {
        if self.target.as_ref().is_none_or(|t| (t.width(), t.height()) != (w, h)) {
            self.target = Some(self.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            }));
        }
        let view = self.target.as_ref().unwrap().create_view(&wgpu::TextureViewDescriptor::default());
        self.draw(sc, screen, &view, w, h);
        let _ = self.device.poll(wgpu::Maintain::Wait);
    }

    /// A kept buffer to fill over the next frames, into `slot` when done.
    fn begin_upload(&mut self, slot: Slot, key: u64, origin: [f64; 3], verts: Vec<Vert>) {
        self.uploads.retain(|u| u.slot != slot);
        let size = (verts.len().max(1) * std::mem::size_of::<Vert>()) as u64;
        let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.uploads.push_back(Upload { slot, key, origin, verts, buf, done: 0 });
    }

    /// Up to UPLOAD_BUDGET bytes of the waiting uploads sent; those all sent
    /// put in their slots.
    fn upload_step(&mut self) {
        let mut budget = UPLOAD_BUDGET;
        let vsize = std::mem::size_of::<Vert>();
        while budget > 0 {
            let Some(u) = self.uploads.front_mut() else { break };
            let n = (budget / vsize).min(u.verts.len() - u.done);
            if n > 0 {
                let bytes: &[u8] = bytemuck::cast_slice(&u.verts[u.done..u.done + n]);
                self.queue.write_buffer(&u.buf, (u.done * vsize) as u64, bytes);
                u.done += n;
                budget -= n * vsize;
            }
            if u.done < u.verts.len() {
                break;
            }
            let u = self.uploads.pop_front().unwrap();
            let kept = (u.key, u.buf, u.verts.len() as u32, u.origin);
            match u.slot {
                Slot::Ground => self.ground = Some(kept),
                Slot::Trees => self.trees = Some(kept),
                Slot::Land => self.land = Some(kept),
                Slot::Town(id) => {
                    self.towns.insert(id, kept);
                }
                Slot::Far(c) | Slot::FarTrees(c) => {
                    let e = self.far.entry(c).or_insert((kept.0, None, None));
                    if e.0 != kept.0 {
                        *e = (kept.0, None, None);
                    }
                    if matches!(u.slot, Slot::Far(_)) {
                        e.1 = Some(kept);
                    } else {
                        e.2 = Some(kept);
                    }
                }
            }
        }
    }

    /// Everything the scene wants made made now (a single shot's: the
    /// window and the trace take them as they come).
    fn settle(&mut self, sc: &Scene) {
        for _ in 0..2500 {
            self.keep(sc);
            let land = sc.land.is_none() || (self.land.is_some() && self.land_job.is_none());
            let ground = sc.ground.as_ref().is_none_or(|g| self.ground.as_ref().is_some_and(|k| k.0 == g.key));
            if ground
                && land
                && self.uploads.is_empty()
                && self.ground_job.is_none()
                && self.town_job.is_none()
                && self.far_jobs.is_empty()
                && far_wanted(sc).iter().all(|(c, k, ..)| self.far.get(c).is_some_and(|e| e.0 == k ^ town_blocks_key(&town_boxes(sc), *c) && e.1.is_some() && e.2.is_some()))
                && sc.towns.iter().all(|t| self.towns.contains_key(&t.id))
                && sc.models.iter().all(|i| self.meshes.contains_key(&i.mesh.key))
                && sc.billboards.iter().all(|b| self.pictures.ready(b.pic))
            {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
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
        self.settle(sc);
        self.settling = true;
        self.draw(sc, screen, &view, w, h);
        self.settling = false;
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
/// The blocks' ground of the scene's other towns over world cell `cell`.
fn town_blocks(sc: &Scene, cell: u32) -> Vec<daggerfall::townblock::BlockGround> {
    let Some(oz) = sc.ground.as_ref().map(|g| g.origin_z).or(sc.far.first().map(|g| g.origin_z)) else { return Vec::new() };
    let (c0, r0) = ((cell % 1000) as f64 * 32768.0, (cell / 1000) as f64 * 32768.0);
    sc.towns
        .iter()
        .flat_map(|t| t.ground.iter())
        .filter(|b| {
            let (x, zz) = (b.x as f64, oz - b.z as f64);
            x + 4096.0 > c0 && x < c0 + 32768.0 && zz + 4096.0 > r0 && zz < r0 + 32768.0
        })
        .cloned()
        .collect()
}

/// The scene's other towns that have blocks' ground: their ids and the
/// world x and flipped z their blocks reach (first and last).
fn town_boxes(sc: &Scene) -> Vec<(u32, [f64; 4])> {
    let Some(oz) = sc.ground.as_ref().map(|g| g.origin_z).or(sc.far.first().map(|g| g.origin_z)) else { return Vec::new() };
    sc.towns
        .iter()
        .filter(|t| !t.ground.is_empty())
        .map(|t| {
            let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
            for g in &t.ground {
                let (x, zz) = (g.x as f64, oz - g.z as f64);
                b = [b[0].min(x), b[1].min(zz), b[2].max(x + 4096.0), b[3].max(zz + 4096.0)];
            }
            (t.id, b)
        })
        .collect()
}

/// What `town_blocks` takes from: the towns over the cell (their ids, by
/// their blocks' reach: `town_boxes`), so a cell is made again once a town
/// over it is read.
fn town_blocks_key(towns: &[(u32, [f64; 4])], cell: u32) -> u64 {
    let (c0, r0) = ((cell % 1000) as f64 * 32768.0, (cell / 1000) as f64 * 32768.0);
    let mut k = 0u64;
    for (id, b) in towns {
        if b[2] > c0 && b[0] < c0 + 32768.0 && b[3] > r0 && b[1] < r0 + 32768.0 {
            k = (k ^ *id as u64).wrapping_mul(0x100_0000_01B3);
        }
    }
    k
}

/// The distant cells to draw: those of the scene's far blocks not loaded,
/// nearest the camera's cell first, each with the key its mesh is made
/// for, its block's ground and its quads' size in tiles (2 within two
/// cells, 4 beyond).
fn far_wanted(sc: &Scene) -> Vec<(u32, u64, std::sync::Arc<daggerfall::scene::Ground>, i64)> {
    // GPU_NO_FAR: none (to measure what they add)
    if std::env::var_os("GPU_NO_FAR").is_some() {
        return Vec::new();
    }
    let loaded: Vec<u32> = sc.ground.as_ref().map_or(Vec::new(), |g| g.slots.to_vec());
    let Some(oz) = sc.ground.as_ref().map(|g| g.origin_z).or(sc.far.first().map(|g| g.origin_z)) else { return Vec::new() };
    let (col, row) = ((sc.camera.pos[0] / 32768.0).floor() as i64, ((oz - sc.camera.pos[2]) / 32768.0).floor() as i64);
    let mut out = Vec::new();
    for g in &sc.far {
        for &c in &g.slots {
            if c == 0xFFFF_FFFF || loaded.contains(&c) || out.iter().any(|o: &(u32, u64, _, i64, i64)| o.0 == c) {
                continue;
            }
            let d = ((c % 1000) as i64 - col).abs().max(((c / 1000) as i64 - row).abs());
            let step = if d <= 2 { 2 } else { 4 };
            let key = g.key ^ (c as u64).rotate_left(23) ^ (step as u64) << 60;
            out.push((c, key, g.clone(), step, d));
        }
    }
    out.sort_by_key(|o| o.4);
    out.into_iter().map(|(c, k, g, s, _)| (c, k, g, s)).collect()
}

fn land_mesh(l: &daggerfall::farview::Land, ground: Option<&daggerfall::scene::Ground>, tex: [Option<u32>; 4]) -> ([f64; 3], Vec<Vert>) {
    let origin = [l.x0, 0.0, l.origin_z - l.z0];
    let loaded: Vec<u32> = ground.map_or(Vec::new(), |g| g.slots.iter().copied().filter(|&c| c != 0xFFFF_FFFF).collect());
    let n = l.n;
    let mut out = Vec::with_capacity((n - 1) * (n - 1) * 6);
    let at = |i: usize, j: usize| -> Vert {
        let k = i * n + j;
        let c = l.colour[k];
        let t = tex[l.band[k] as usize & 3];
        Vert {
            pos: [(j as f64 * l.step) as f32, -l.level[k] + 40.0, -(i as f64 * l.step) as f32],
            // texels (four world units each, as the ground's), repeating
            uv: [(j as f64 * l.step / 4.0) as f32, (i as f64 * l.step / 4.0) as f32],
            layer: t.unwrap_or(0),
            size: c[0] as u32 | (c[1] as u32) << 8 | (c[2] as u32) << 16,
            flags: OWN_COLOUR | if t.is_some() { LAND_TEX } else { 0 } | if l.level[k] <= 0.0 { SEA } else { 0 },
            // (its share under trees, 0..1)
            ext: [l.woods.get(k).map_or(0.0, |&w| w as f32 / 255.0), 0.0],
        }
    };
    for i in 0..n - 1 {
        for j in 0..n - 1 {
            // the quad's cell
            let (x, zz) = (l.x0 + (j as f64 + 0.5) * l.step, l.z0 + (i as f64 + 0.5) * l.step);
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

/// The ground's and its trees' vertices about the ground's origin, the
/// pictures' layers and sizes from `pics` (pic -> layer, size, width,
/// height, scale) - a worker thread's part of a new ground.
fn ground_verts(g: &daggerfall::scene::Ground, pics: &HashMap<u32, (u32, u32, f32, f32, f32)>) -> ([f64; 3], Vec<Vert>, Vec<Vert>) {
    ground_verts_of(g, None, 1, pics)
}

/// `ground_verts` of the one cell `only` where given, its quads `step`
/// tiles a side (a distant cell's).
fn ground_verts_of(g: &daggerfall::scene::Ground, only: Option<u32>, step: i64, pics: &HashMap<u32, (u32, u32, f32, f32, f32)>) -> ([f64; 3], Vec<Vert>, Vec<Vert>) {
    let (origin, mesh) = g.mesh_of(only, step);
    let mut gv = Vec::with_capacity(mesh.len());
    for v in &mesh {
        let Some(&(layer, size, ..)) = pics.get(&v.pic) else { continue };
        gv.push(Vert { pos: v.pos, uv: v.uv, layer, size, flags: GROUND, ext: [0.0; 2] });
    }
    let mut tv = Vec::new();
    for (b, _) in g.trees_of(only) {
        let Some(&(layer, size, w, h, scale)) = pics.get(&b.pic) else { continue };
        let pos = [(b.pos[0] - origin[0]) as f32, (b.pos[1] - origin[1]) as f32, (b.pos[2] - origin[2]) as f32];
        let k = (b.scale as f32 + scale) / 256.0;
        let ext = [w * k / 2.0, h * k];
        let (pw, ph) = (w - 0.001, h - 0.001);
        let base = BB | UPRIGHT | TREE;
        let v = |corner: u32, uv: [f32; 2]| Vert { pos, uv, layer, size, flags: base | corner, ext };
        let (tl, tr, bl, br) = (v(TOP, [0.0, 0.0]), v(TOP | RIGHT, [pw, 0.0]), v(0, [0.0, ph]), v(RIGHT, [pw, ph]));
        tv.extend([tl, tr, bl, tr, br, bl]);
    }
    (origin, gv, tv)
}

/// A headless renderer (no window), for shots.
pub fn headless() -> Option<Gpu> {
    BACKENDS.iter().find_map(|&b| Gpu::new(&instance(b), None, wgpu::TextureFormat::Rgba8Unorm))
}

/// The backends tried, in turn: the primary ones (Vulkan here) alone first,
/// so the GL drivers are not loaded besides (some 20 MB), then any.
const BACKENDS: [wgpu::Backends; 2] = [wgpu::Backends::PRIMARY, wgpu::Backends::all()];

fn instance(backends: wgpu::Backends) -> wgpu::Instance {
    wgpu::Instance::new(&wgpu::InstanceDescriptor { backends, ..wgpu::InstanceDescriptor::default() })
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
    last: LastWorld,
}

/// The last world frame kept for the screens over it: its scene, the
/// screen it was shown with and its palette.
pub type LastWorld = Option<(Scene, Vec<u8>, Vec<u8>)>;

/// Whether `dac` is `world` as it is or faded (each entry scaled alike),
/// not a palette of its own (a movie's, whose colours the world's pictures
/// don't have).
pub fn same_palette(dac: &[u8], world: &[u8]) -> bool {
    let sum = |p: &[u8]| p.iter().map(|&c| c as f32).sum::<f32>();
    let k = sum(dac) / sum(world).max(1.0);
    let off: f32 = dac.iter().zip(world).map(|(&a, &b)| (a as f32 - k * b as f32).abs()).sum();
    off <= 0.25 * sum(dac) + 256.0
}

/// The scene to draw a frame by: the frame's own (kept as the last world
/// frame), or with a screen up (no scene) the last world frame's, with
/// only what changed from its screen laid over (the box over the world);
/// none before any world frame, or under a screen in a palette of its own.
pub fn over_last(last: &mut LastWorld, scene: Option<&Scene>, screen: &[u8], dac: &[u8]) -> Option<Scene> {
    match scene {
        Some(sc) => {
            *last = Some((sc.clone(), screen.to_vec(), dac.to_vec()));
            Some(sc.clone())
        }
        None => last
            .as_ref()
            .filter(|(_, _, pal)| same_palette(dac, pal))
            .map(|(sc, shown, _)| {
                // (a screen over all of it is laid over whole: what happens
                // to be as it was, a message still up, is its own)
                let changed = shown.iter().zip(screen).filter(|(a, b)| a != b).count();
                let after = if changed * 100 > screen.len() * 85 { screen.iter().map(|&c| !c).collect() } else { shown.clone() };
                Scene { after, weather_drawn: Vec::new(), ..sc.clone() }
            }),
    }
}

impl Windowed {
    /// On `window`'s surface, in a format without sRGB conversion (the
    /// palette's colours as they are); None without a GPU.
    pub fn new(window: std::sync::Arc<winit::window::Window>) -> Option<Windowed> {
        BACKENDS.iter().find_map(|&b| Windowed::with(window.clone(), b))
    }

    fn with(window: std::sync::Arc<winit::window::Window>, backends: wgpu::Backends) -> Option<Windowed> {
        let instance = instance(backends);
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
            // the newest frame at each refresh, never torn: the game keeps
            // its own pace. Waiting in line (Fifo) on Wayland, NVIDIA's
            // driver gave no frame back for a second at a time (7 frames a
            // second, the input held up as long)
            present_mode: if caps.present_modes.contains(&wgpu::PresentMode::Mailbox) {
                wgpu::PresentMode::Mailbox
            } else if std::env::var_os("GPU_UNCAPPED").is_some() {
                wgpu::PresentMode::AutoNoVsync
            } else {
                wgpu::PresentMode::AutoVsync
            },
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
        };
        surface.configure(&gpu.device, &config);
        Some(Windowed { gpu, surface, config, last: None })
    }

    /// Textures filtered between texels.
    pub fn set_smooth(&mut self, on: bool) {
        self.gpu.smooth = on;
    }

    /// The picture widened to the window's shape.
    pub fn set_wide(&mut self, on: bool) {
        self.gpu.wide = on;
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
        match over_last(&mut self.last, scene, screen, dac) {
            Some(sc) => self.gpu.draw(&Scene { dac: dac.to_vec(), ..sc }, screen, &view, w, h),
            None => {
                // no world yet: the original's screen laid over all
                let sc = Scene { dac: dac.to_vec(), ..Scene::default() };
                self.gpu.draw(&sc, screen, &view, w, h);
            }
        }
        frame.present();
    }
}
