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
//! The world pass is drawn with 4x multisampling (MSAA) and resolved
//! into the target; with `smooth` each texel's colour is blended with its
//! neighbours' (bilinear in linear light, a billboard's clear texels left
//! out), as palette indices can't be filtered by the sampler.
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
    /// The billboards' right, level right and up (the camera's, or across
    /// the sun's direction for its shadows).
    bb_right: [f32; 4],
    bb_flat: [f32; 4],
    bb_up: [f32; 4],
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
    /// x: the flats unshaded (1); w: the scene's light level (gamma, 1 the
    /// day's).
    lamp: [f32; 4],
    /// The scene's point lights (camera-relative position, reach in w),
    /// their strengths in `light_k`, and how many.
    lights: [[f32; 4]; 16],
    light_k: [[f32; 4]; 4],
    nlights: [u32; 4],
    /// The sky's colour overhead (linear), and the time in seconds (w).
    zenith: [f32; 4],
    /// The camera's place, wrapped to 2^20 units (the waves' world places).
    cam: [f32; 4],
    /// The virtual frame: its width in the original's columns (320 at its
    /// own shape, more on a wider screen) and the columns added each side.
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
}

/// The shadows' map size, and the half-width and depth they cover (world
/// units about the camera).
const SHADOW: u32 = 2048;
const SHADOW_HALF: f32 = 6000.0;
const SHADOW_DEPTH: f32 = 40000.0;

const SHADER: &str = r#"
struct U { proj: vec4<f32>, view0: vec4<f32>, view1: vec4<f32>, view2: vec4<f32>, misc: vec4<f32>,
            bb_right: vec4<f32>, bb_flat: vec4<f32>, bb_up: vec4<f32>,
            sun: vec4<f32>, light: vec4<f32>, fog: vec4<f32>,
            sh_r: vec4<f32>, sh_u: vec4<f32>, sh_f: vec4<f32>, lamp: vec4<f32>,
            lights: array<vec4<f32>, 16>, light_k: array<vec4<f32>, 4>, nlights: vec4<u32>, zenith: vec4<f32>, cam: vec4<f32>,
            frame: vec4<f32>, pano: vec4<u32>, pano2: vec4<u32>, cover: vec4<f32>, mist: vec4<f32> };
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var pics: texture_2d_array<u32>;
@group(0) @binding(2) var pal: texture_2d<f32>;
@group(0) @binding(3) var shade: texture_2d<u32>;
@group(0) @binding(4) var screen: texture_2d<u32>;
@group(0) @binding(5) var mask: texture_2d<u32>;
@group(0) @binding(6) var shadow_map: texture_depth_2d;
@group(0) @binding(7) var shadow_cmp: sampler_comparison;
@group(0) @binding(8) var water_mask: texture_2d<u32>;
@group(0) @binding(9) var sky_pano: texture_2d<u32>;
// the cells drawn in detail about the camera (the coarse land not over them)
@group(0) @binding(10) var cover_tex: texture_2d<u32>;
// the ground pictures' mean colours, by layer (what a far pixel covers)
@group(0) @binding(11) var mean_tex: texture_2d<f32>;
// the self-lit colours: those the scene's shade row leaves as they are
// (a lit window's glass at night), drawn at their own colour unshaded
@group(0) @binding(12) var lit_mask: texture_2d<u32>;

// A picture's texels over a pixel's footprint (`dx`, `dy`: the texel place's
// change across it), up to 4 x 4 of them averaged in linear light; `w` x `h`
// the picture (repeating).
fn footprint(uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, layer: u32, w: i32, h: i32) -> vec3<f32> {
    let fw = max(length(dx), length(dy));
    let n = clamp(i32(ceil(fw)), 1, 4);
    var acc = vec3<f32>(0.0);
    for (var a = 0; a < n; a++) {
        for (var b = 0; b < n; b++) {
            let p = uv + dx * ((f32(a) + 0.5) / f32(n) - 0.5) + dy * ((f32(b) + 0.5) / f32(n) - 0.5);
            let q = vec2<i32>(((i32(floor(p.x)) % w) + w) % w, ((i32(floor(p.y)) % h) + h) % h);
            let t = textureLoad(pics, q, i32(layer), 0).r;
            acc += pow(textureLoad(pal, vec2<i32>(i32(t), 0), 0).rgb, vec3<f32>(2.2));
        }
    }
    return pow(acc / f32(n * n), vec3<f32>(1.0 / 2.2));
}

// water: the sky reflected (its horizon and overhead colours by the
// reflection's height) over the water's own dark colour by the Fresnel
// term, small moving waves, and the sun's glint where the sun reaches
fn water(c: vec3<f32>, p: vec3<f32>, wp: vec3<f32>, lit: f32) -> vec3<f32> {
    let t = u.zenith.w;
    let q = wp.xz * 0.004;
    let nx = 0.035 * sin(q.x * 3.1 + t * 1.3) + 0.02 * sin(q.y * 5.3 + q.x * 1.7 + t * 2.1);
    let nz = 0.035 * cos(q.y * 2.7 + t * 1.1) + 0.02 * cos(q.x * 4.9 - q.y * 2.3 + t * 1.7);
    let n = normalize(vec3<f32>(nx, -1.0, nz));
    let v = normalize(p);
    let r = reflect(v, n);
    let sky = mix(u.fog.rgb, u.zenith.rgb, clamp(-r.y * 2.5, 0.0, 1.0));
    let fres = 0.03 + 0.97 * pow(1.0 - max(dot(-v, n), 0.0), 5.0);
    let glint = pow(max(dot(r, u.sun.xyz), 0.0), 300.0) * u.sun.w * 6.0 * lit;
    return mix(c * 0.6, sky, clamp(fres + 0.25, 0.0, 1.0)) + vec3<f32>(glint);
}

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

struct VIn {
    @location(0) pos: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) layer: u32,
    @location(3) size: u32, @location(4) flags: u32, @location(5) ext: vec2<f32>,
    @location(6) r0: vec4<f32>, @location(7) r1: vec4<f32>, @location(8) r2: vec4<f32>, @location(9) t: vec4<f32>,
};

// a vertex's place from the camera: the instance's turn and offset, a
// billboard's corner turned to u.bb_*
fn place(v: VIn) -> vec3<f32> {
    var c = vec3<f32>(dot(v.r0.xyz, v.pos), dot(v.r1.xyz, v.pos), dot(v.r2.xyz, v.pos)) + v.t.xyz;
    if ((v.flags & 1u) != 0u) {
        let sx = select(-1.0, 1.0, (v.flags & 16u) != 0u);
        let top = (v.flags & 32u) != 0u;
        if ((v.flags & 64u) != 0u) {
            c += u.bb_flat.xyz * sx * v.ext.x + vec3<f32>(0.0, -v.ext.y, 0.0) * select(0.0, 1.0, top);
        } else {
            c += u.bb_right.xyz * sx * v.ext.x + u.bb_up.xyz * select(-0.5, 0.5, top) * v.ext.y;
        }
    }
    return c;
}

@vertex
fn vs_shadow(v: VIn) -> VOut {
    let p = place(v);
    let uv = v.uv;
    let layer = v.layer;
    let size = v.size;
    let flags = v.flags;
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
        let tx = clamp(i32(floor(i.uv.x)), 0, w - 1);
        let ty = clamp(i32(floor(i.uv.y)), 0, h - 1);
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
    // (the coarse land's share under trees, interpolated)
    @location(5) woods: f32,
};

@vertex
fn vs(vi: VIn) -> VOut {
    let p = place(vi);
    let uv = vi.uv;
    let layer = vi.layer;
    let size = vi.size;
    let flags = vi.flags;
    let v = vec3<f32>(dot(u.view0.xyz, p), dot(u.view1.xyz, p), dot(u.view2.xyz, p));
    let n = u.misc.x;
    let f = u.misc.y;
    var o: VOut;
    // the original's projection: column = x xs / z + xc, row = y ys / z + yc
    // over a 320 x 200 frame
    o.clip = vec4<f32>(
        (v.x * u.proj.x + (u.proj.y - 160.0) * v.z) / (u.frame.x * 0.5),
        (100.0 * v.z - (v.y * u.proj.z + u.proj.w * v.z)) / 100.0,
        // reverse depth: n / z, 1 at the near plane falling to 0 far off
        n,
        v.z);
    o.uv = uv;
    o.wp = p;
    o.layer = layer;
    o.size = size;
    o.flags = flags;
    o.woods = select(0.0, vi.ext.x, (flags & 4u) != 0u);
    return o;
}

fn colour(i: u32, flags: u32) -> vec4<f32> {
    var k = i;
    if (u.misc.z > 0.5 && !((flags & 1u) != 0u && u.lamp.x > 0.5)) {
        k = textureLoad(shade, vec2<i32>(i32(i), 0), 0).r;
    }
    return textureLoad(pal, vec2<i32>(i32(k), 0), 0);
}

@fragment
fn fs(i: VOut) -> @location(0) vec4<f32> {
    // the surface's facing from the position's change across the pixel
    // (before any discard: derivatives want every pixel of the quad)
    let geo = cross(dpdx(i.wp), dpdy(i.wp));
    // the texel place's change across the pixel (its footprint, in texels)
    let duv = dpdx(i.uv);
    let dvv = dpdy(i.uv);
    let fw = max(length(duv), length(dvv));
    var base: vec3<f32>;
    var alpha = 1.0;
    var self_lit = false;
    var is_water = (i.flags & 128u) != 0u;
    if ((i.flags & 4u) != 0u) {
        // a colour of its own (the coarse land): r, g, b in `size`
        base = vec3<f32>(f32(i.size & 0xFFu), f32((i.size >> 8u) & 0xFFu), f32((i.size >> 16u) & 0xFFu)) / 255.0;
        // not over a cell drawn in detail
        let cc = vec2<i32>(floor(vec2<f32>(i.wp.x - u.cover.x, u.cover.y - i.wp.z) / 32768.0));
        if (all(cc >= vec2<i32>(0)) && all(cc < vec2<i32>(32)) && textureLoad(cover_tex, cc, 0).r != 0u) {
            discard;
        }
        if (i.woods > 0.01) {
            // the trees beyond the drawn cells: their crowns' dark green and
            // the gaps between, as many as the game would grow there (a
            // canopy far off, a mottle nearer)
            let n = fbm(vec2<f32>(i.wp.x + u.cam.x, i.wp.z + u.cam.z) / 900.0);
            let canopy = vec3<f32>(0.16, 0.22, 0.14) * (0.75 + 0.5 * n);
            let cover = clamp(i.woods * 1.6, 0.0, 0.92) * smoothstep(0.35, 0.65, n + 0.3 * i.woods);
            base = mix(base, canopy, cover);
        }
        if ((i.flags & 2u) != 0u) {
            // its band's ground picture over the pixel (the band's mean
            // colour where a pixel covers so many texels they would shimmer)
            let far = smoothstep(4.0, 16.0, fw);
            if (far < 1.0) {
                base = mix(footprint(i.uv, duv, dvv, i.layer, 64, 64), base, far);
            }
        }
    } else {
        let w = i32(i.size & 0xFFFFu);
        let h = i32(i.size >> 16u);
        var tx = ((i32(floor(i.uv.x)) % w) + w) % w;
        var ty = ((i32(floor(i.uv.y)) % h) + h) % h;
        if ((i.flags & 1u) != 0u) {
            // a billboard's picture is not repeated: a sample just past its
            // edge (multisampling reaches there) takes the edge's texel, not
            // the far side's (a line of the trunk's foot over the crown)
            tx = clamp(i32(floor(i.uv.x)), 0, w - 1);
            ty = clamp(i32(floor(i.uv.y)), 0, h - 1);
        }
        let t = textureLoad(pics, vec2<i32>(tx, ty), i32(i.layer), 0).r;
        // (smoothed, a billboard's clear texels are weighed below instead)
        if ((i.flags & 1u) != 0u && t == 0u && !(u.lamp.y > 0.5 && u.light.z > 0.5)) {
            discard;
        }
        if (u.light.z < 0.5) {
            return colour(t, i.flags);
        }
        base = textureLoad(pal, vec2<i32>(i32(t), 0), 0).rgb;
        if ((i.flags & 9u) == 8u && fw > 1.0) {
            // the ground far off: its texels over the pixel, toward the
            // picture's mean colour where they are too many to take
            let m = textureLoad(mean_tex, vec2<i32>(i32(i.layer), 0), 0);
            base = footprint(i.uv, duv, dvv, i.layer, w, h);
            if (m.a > 0.5) {
                base = mix(base, m.rgb, smoothstep(4.0, 16.0, fw));
            }
        } else if (u.lamp.y > 0.5) {
            // smoothed: the four texels about the point blended (clear ones
            // of a billboard left out), in linear light, sharply
            let g = i.uv - vec2<f32>(0.5);
            // (sharp: the texel flat at its middle, blended only over the
            // last screen pixel to its neighbour - no stair steps up close,
            // no blur; far off, where a texel is a pixel or less, plain
            // bilinear)
            let px = max(vec2<f32>(fwidth(i.uv.x), fwidth(i.uv.y)), vec2<f32>(1e-4));
            let fr = fract(g);
            let f = clamp((fr - 0.5) / min(px, vec2<f32>(1.0)) + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
            let b0 = vec2<i32>(floor(g));
            var acc = vec3<f32>(0.0);
            var wsum = 0.0;
            for (var k = 0; k < 4; k++) {
                let o = vec2<i32>(k & 1, k >> 1);
                let q = b0 + o;
                let qx = ((q.x % w) + w) % w;
                let qy = ((q.y % h) + h) % h;
                var tk = textureLoad(pics, vec2<i32>(qx, qy), i32(i.layer), 0).r;
                // (a billboard's picture does not repeat: past it is clear)
                if ((i.flags & 1u) != 0u && (q.x < 0 || q.y < 0 || q.x >= w || q.y >= h)) {
                    tk = 0u;
                }
                let wk = select(1.0 - f.x, f.x, o.x == 1) * select(1.0 - f.y, f.y, o.y == 1);
                if (tk != 0u || (i.flags & 1u) == 0u) {
                    acc += pow(textureLoad(pal, vec2<i32>(i32(tk), 0), 0).rgb, vec3<f32>(2.2)) * wk;
                    wsum += wk;
                }
            }
            if (wsum > 0.0) {
                base = pow(acc / wsum, vec3<f32>(1.0 / 2.2));
            }
            if ((i.flags & 1u) != 0u) {
                // a billboard's edge: as much of the pixel as the opaque
                // texels about the point weigh (softened between them)
                alpha = clamp((wsum - 0.25) * 2.0, 0.0, 1.0);
                if (alpha <= 0.0) {
                    discard;
                }
            }
        }
        is_water = (i.flags & 8u) != 0u && textureLoad(water_mask, vec2<i32>(i32(t), 0), 0).r != 0u;
        self_lit = textureLoad(lit_mask, vec2<i32>(i32(t), 0), 0).r != 0u;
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
    var lit = 1.0;
    if (diffuse > 0.0) {
        lit = sunlit(i.wp, n);
        diffuse *= lit;
    }
    // (the ground and land the more by their slope: the sky's light falls
    // on a level face, less on a mountainside)
    let up = max(-n.y, 0.0);
    let ambient = u.light.x * select(0.85 + 0.15 * up, 0.45 + 0.55 * up * up, (i.flags & 12u) != 0u);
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
    // the ground (and the coarse land beyond it) as the original's ground
    // drawer lights it: darker than its walls (0.64 of them on the screen,
    // by its pictures)
    let k = select(1.0, 0.4, (i.flags & 12u) != 0u);
    // the surface's own light (its plane's or flat's shade levels over the
    // scene's), as bright as the original draws it
    let own = f32((i.flags >> 16u) & 0xFFu) / 31.0;
    if (own > 0.0) {
        // at most the full level: unlit, the palette's own colour
        point += vec3<f32>(max(pow(min(g + own, 1.0), 2.2) - pow(g, 2.2), 0.0)) / max(u.light.y, 1e-4);
    }
    // the lights bring a surface up to the full level at most, as the
    // original clamps to its last shade table: the palette's own colour, not
    // a wall burnt white up close (the sun's own light aside)
    let room = max(1.0 / max(u.light.y, 1e-4) - ambient - diffuse, 0.0);
    point *= min(1.0, room / max(max(point.x, max(point.y, point.z)), 1e-6));
    // a low sun's light warm (golden, rosier lower); white at midday
    let warm = u.mist.w;
    let sun_tint = mix(vec3<f32>(1.0), vec3<f32>(1.25, 0.82, 0.55), warm);
    // (the sky's light the colour of the sky about the horizon: its hue,
    // brightness kept; much of it under a low sun, a little at midday)
    let lum = max(dot(u.fog.rgb, vec3<f32>(0.2126, 0.7152, 0.0722)), 1e-3);
    let hue = clamp(u.fog.rgb / lum, vec3<f32>(0.0), vec3<f32>(2.0));
    let sky_tint = mix(vec3<f32>(1.0), hue, 0.15 + 0.55 * warm);
    var c = albedo * k * (ambient * sky_tint + diffuse * sun_tint + point) * u.light.y;
    if ((i.flags & 1u) != 0u) {
        // a billboard keeps the original's level for flats (full where it
        // draws them unshaded), the sun only shading it a little
        let level = select(pow(min(g + own, 1.0), 2.2), 1.0, u.lamp.x > 0.5);
        c = albedo * level * (1.0 + 0.15 * diffuse / max(u.sun.w, 0.001));
    }
    if (self_lit) {
        // drawn at its own colour, as the original's full-bright drawer
        // draws it, a little over (it glows against the night)
        c = albedo * 1.15;
    }
    if (is_water) {
        c = water(c, i.wp, i.wp + u.cam.xyz, lit);
    }
    let d = length(i.wp);
    c = mix(c, u.fog.rgb, 1.0 - exp(-d * u.fog.w));
    // the mist: as thick as the point lies under the eye (y is down), up to
    // a full depth; a little lighter than the haze
    let low = clamp(i.wp.y * u.mist.y, 0.0, 1.0);
    c = mix(c, mix(u.fog.rgb, vec3<f32>(1.0), 0.15), 1.0 - exp(-d * u.mist.x * low));
    return vec4<f32>(pow(c, vec3<f32>(1.0 / 2.2)), alpha);
}

// the full-screen passes: the original's screen (its sky behind, its
// interface over) by the mask
struct SOut { @builtin(position) clip: vec4<f32>, @location(0) at: vec2<f32> };

@vertex
fn vs_screen(@builtin(vertex_index) k: u32) -> SOut {
    let p = vec2<f32>(f32((k << 1u) & 2u), f32(k & 2u));
    var o: SOut;
    o.clip = vec4<f32>(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
    o.at = vec2<f32>(p.x * u.frame.x - u.frame.y, p.y * 200.0);
    return o;
}

fn sky_texel(p: vec2<i32>) -> vec3<f32> {
    var q = clamp(p, vec2<i32>(-100000, 0), vec2<i32>(100000, 199));
    var k: u32;
    if (q.x >= 0 && q.x < 320) {
        k = textureLoad(screen, q, 0).r;
    } else if (u.pano2.y != 0u) {
        // past the original's columns: its day sky's panorama
        if (u32(q.y) >= u.pano.z) {
            k = u.pano2.x;
        } else {
            let col = u32((i32(u.pano.x) + q.x) % 2048 + 2048) % 2048u;
            let pic = select(0u, 1u, (col >> 9u) == u.pano.w);
            let row = min(u.pano.y + u32(q.y), 212u);
            k = textureLoad(sky_pano, vec2<i32>(i32(pic * 512u + (col & 511u)), i32(row)), 0).r;
        }
    } else {
        // no panorama (night, overcast): the edge columns carried on
        k = textureLoad(screen, vec2<i32>(clamp(q.x, 0, 319), q.y), 0).r;
    }
    return textureLoad(pal, vec2<i32>(i32(k), 0), 0).rgb;
}

// the original's sky, smoothed (bilinear between its palette colours),
// with the sun's disc and glow where the game's sun is
@fragment
fn fs_sky(i: SOut) -> @location(0) vec4<f32> {
    if (u.light.z < 0.5) {
        return vec4<f32>(sky_texel(vec2<i32>(i32(floor(i.at.x)), i32(i.at.y))), 1.0);
    }
    let g = i.at - vec2<f32>(0.5);
    let p0 = vec2<i32>(floor(g));
    let f = g - floor(g);
    let top = mix(sky_texel(p0), sky_texel(p0 + vec2<i32>(1, 0)), f.x);
    let bot = mix(sky_texel(p0 + vec2<i32>(0, 1)), sky_texel(p0 + vec2<i32>(1, 1)), f.x);
    var c = pow(mix(top, bot, f.y), vec3<f32>(2.2));
    // the pixel's direction in the world: the view matrix undone
    let v = vec3<f32>((i.at.x - u.proj.y) / u.proj.x, (i.at.y - u.proj.w) / u.proj.z, 1.0);
    let a = u.view0.xyz;
    let b = u.view1.xyz;
    let e = u.view2.xyz;
    let d = normalize(v.x * cross(b, e) + v.y * cross(e, a) + v.z * cross(a, b));
    let s = max(dot(d, u.sun.xyz), 0.0);
    // a dull sky (the original's a flat fill): a cloud deck overhead, its
    // billows a little lighter and darker than the fill, drifting
    if (u.mist.z > 0.5 && d.y < 0.0) {
        let up = -d.y;
        let p = d.xz / max(up, 0.04) * 1.6 + vec2<f32>(u.zenith.w * 0.004, u.zenith.w * 0.0015) + u.cam.xz / 400000.0;
        let n = fbm(p) - 0.5;
        let fade = smoothstep(0.0, 0.25, up);
        c *= 1.0 + (n * 1.0 - 0.05 * up) * fade;
        // (lighter toward the horizon, as under a real overcast, and the
        // whole a little lighter than the original's dim fill)
        c *= (1.0 + 0.45 * pow(1.0 - up, 4.0)) * 1.25;
    }
    if (u.sun.w > 0.0 && u.cam.w < 0.5) {
        let warm = vec3<f32>(1.0, 0.85, 0.6);
        c += warm * (pow(s, 6.0) * 0.12 + pow(s, 60.0) * 0.35) * u.light.y + vec3<f32>(1.0, 0.97, 0.9) * smoothstep(0.9993, 0.9996, s) * 3.0;
    }
    return vec4<f32>(pow(c, vec3<f32>(1.0 / 2.2)), 1.0);
}

// an integer hash of a lattice point in 0..1
fn ihash(p: vec2<i32>) -> f32 {
    var h = u32(p.x) * 374761393u + u32(p.y) * 668265263u;
    h = (h ^ (h >> 13u)) * 1274126177u;
    h = h ^ (h >> 16u);
    return f32(h & 0xFFFFFFu) / 16777215.0;
}

// value noise in 0..1, and five octaves of it (each turned, so no grid
// shows)
fn vnoise(p: vec2<f32>) -> f32 {
    let i = vec2<i32>(floor(p));
    let f = fract(p);
    let w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a = ihash(i);
    let b = ihash(i + vec2<i32>(1, 0));
    let c = ihash(i + vec2<i32>(0, 1));
    let d = ihash(i + vec2<i32>(1, 1));
    return mix(mix(a, b, w.x), mix(c, d, w.x), w.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    var s = 0.0;
    var a = 0.5;
    var q = p;
    let r = mat2x2<f32>(0.8, 0.6, -0.6, 0.8);
    for (var k = 0; k < 5; k++) {
        s += a * vnoise(q);
        q = r * q * 2.03 + vec2<f32>(1.7, 9.2);
        a *= 0.5;
    }
    return s / 0.97;
}

fn hash2(p: vec2<f32>) -> vec2<f32> {
    let q = vec2<f32>(dot(p, vec2<f32>(127.1, 311.7)), dot(p, vec2<f32>(269.5, 183.3)));
    return fract(sin(q) * 43758.5453);
}

// the weather (cam.w: 5 rain, 4 snow) drawn over the world in three
// layers, far to near: rain as slanted streaks, snow as drifting flakes
@fragment
fn fs_weather(i: SOut) -> @location(0) vec4<f32> {
    let t = u.zenith.w;
    var a = 0.0;
    for (var k = 0; k < 3; k++) {
        let kf = f32(k);
        if (u.cam.w > 4.5) {
            var sp = vec2<f32>(i.at.x / (2.0 + kf * 1.5), i.at.y / (14.0 + kf * 8.0));
            sp.y -= t * (9.0 + kf * 4.0);
            sp.x += sp.y * 0.12;
            let cell = floor(sp);
            let f = fract(sp);
            let h = hash2(cell + vec2<f32>(kf * 17.0, 3.0));
            if (h.x > 0.62) {
                let d = abs(f.x - h.y);
                let along = clamp(1.0 - f.y / 0.8, 0.0, 1.0);
                a += (0.4 + kf * 0.15) * along * smoothstep(0.22, 0.0, d) * step(f.y, 0.8);
            }
        } else {
            var sp = i.at / (5.0 + kf * 4.0);
            sp.y -= t * (0.8 + kf * 0.6);
            sp.x += sin(t * 0.7 + sp.y * 0.9 + kf) * 0.25;
            let cell = floor(sp);
            let f = fract(sp);
            let h = hash2(cell + vec2<f32>(kf * 31.0, 7.0));
            if (h.x > 0.55) {
                let c = vec2<f32>(0.2 + 0.6 * h.y, 0.2 + 0.6 * fract(h.x * 7.3));
                let r = 0.06 + kf * 0.03;
                a += (0.5 + kf * 0.2) * smoothstep(r, r * 0.3, length(f - c));
            }
        }
    }
    let colour = select(vec3<f32>(0.95, 0.97, 1.0), vec3<f32>(0.75, 0.8, 0.85), u.cam.w > 4.5);
    return vec4<f32>(colour, clamp(a, 0.0, 0.85));
}

@fragment
fn fs_over(i: SOut) -> @location(0) vec4<f32> {
    if (i.at.x < 0.0 || i.at.x >= 320.0) {
        discard;
    }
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
    sky: wgpu::RenderPipeline,
    over: wgpu::RenderPipeline,
    weather: wgpu::RenderPipeline,
    pics: wgpu::Texture,
    /// The layers by picture and frame.
    layers: HashMap<(u32, usize), (u32, u32)>,
    max_layers: u32,
    pal: wgpu::Texture,
    shade: wgpu::Texture,
    sky_tex: wgpu::Texture,
    over_tex: wgpu::Texture,
    mask_tex: wgpu::Texture,
    uniforms: wgpu::Buffer,
    shadow_uniforms: wgpu::Buffer,
    /// The bind groups: the world's (with the shadow map or without), the
    /// interface's, the shadow pass's.
    bind_lit: wgpu::BindGroup,
    bind_dark: wgpu::BindGroup,
    bind_over: wgpu::BindGroup,
    bind_shadow: wgpu::BindGroup,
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
    /// The models' meshes by fingerprint, with the frame each was last used.
    meshes: HashMap<u64, (wgpu::Buffer, u32, u64)>,
    frame: u64,
    /// Set when the pictures' layers were dropped (the kept buffers name
    /// them): everything kept is made again.
    stale: bool,
    /// The depth buffer, kept while the size stays.
    depth: Option<wgpu::Texture>,
    /// `draw_wait`'s target.
    target: Option<wgpu::Texture>,
    /// The multisampled colour the world pass draws into.
    msaa: Option<wgpu::Texture>,
    /// Textures filtered between texels (else the original's crisp ones).
    pub smooth: bool,
    pictures: Pictures,
    format: wgpu::TextureFormat,
    /// The modern lighting (else the original's shade rows).
    pub lit: bool,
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
                entry(8, utex(wgpu::TextureViewDimension::D2)),
                entry(9, utex(wgpu::TextureViewDimension::D2)),
                entry(10, utex(wgpu::TextureViewDimension::D2)),
                entry(11, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }),
                entry(12, utex(wgpu::TextureViewDimension::D2)),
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
        let attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Uint32, 3 => Uint32, 4 => Uint32, 5 => Float32x2];
        let iattrs = wgpu::vertex_attr_array![6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x4];
        let vbuf = [
            wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Vert>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &attrs },
            wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Inst>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &iattrs },
        ];
        let target = [Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })];
        // (a2c: the fragment's alpha as its share of the multisampled pixel,
        // the trees' edges soft)
        let pipeline = |vs: &str, fs: &str, buffers: &[wgpu::VertexBufferLayout], depth_stencil, a2c: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: None,
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &module, entry_point: Some(vs), compilation_options: Default::default(), buffers },
                fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some(fs), compilation_options: Default::default(), targets: &target }),
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil,
                multisample: wgpu::MultisampleState { count: MSAA, alpha_to_coverage_enabled: a2c, ..Default::default() },
                multiview: None,
                cache: None,
            })
        };
        let world = pipeline("vs", "fs", &vbuf, depth(true, wgpu::CompareFunction::Greater), true);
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
        let sky = pipeline("vs_screen", "fs_sky", &[], depth(false, wgpu::CompareFunction::Always), false);
        let over = pipeline("vs_screen", "fs_over", &[], depth(false, wgpu::CompareFunction::Always), false);
        let blended = [Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })];
        let weather = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_screen"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs_weather"), compilation_options: Default::default(), targets: &blended }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: depth(false, wgpu::CompareFunction::Always),
            multisample: wgpu::MultisampleState { count: MSAA, ..Default::default() },
            multiview: None,
            cache: None,
        });
        let pics = tex(&device, LAYER, LAYER, max_layers, wgpu::TextureFormat::R8Uint);
        let pal = tex(&device, 256, 1, 1, wgpu::TextureFormat::Rgba8Unorm);
        let shade = tex(&device, 256, 1, 1, wgpu::TextureFormat::R8Uint);
        let sky_tex = tex(&device, 320, 200, 1, wgpu::TextureFormat::R8Uint);
        let over_tex = tex(&device, 320, 200, 1, wgpu::TextureFormat::R8Uint);
        let mask_tex = tex(&device, 320, 200, 1, wgpu::TextureFormat::R8Uint);
        let water_tex = tex(&device, 256, 1, 1, wgpu::TextureFormat::R8Uint);
        let pano_tex = tex(&device, 1024, 213, 1, wgpu::TextureFormat::R8Uint);
        let cover_tex = tex(&device, COVER as u32, COVER as u32, 1, wgpu::TextureFormat::R8Uint);
        let mean_tex = tex(&device, max_layers, 1, 1, wgpu::TextureFormat::Rgba8Unorm);
        let lit_mask = tex(&device, 256, 1, 1, wgpu::TextureFormat::R8Uint);
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shadow_uniforms = device.create_buffer(&wgpu::BufferDescriptor {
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
        let tv = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
        let pics_view = pics.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        let group = |uniforms: &wgpu::Buffer, screen: &wgpu::Texture, shadows: &wgpu::Texture| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&pics_view) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&tv(&pal)) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&tv(&shade)) },
                    wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&tv(screen)) },
                    wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&tv(&mask_tex)) },
                    wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(&tv(shadows)) },
                    wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::Sampler(&shadow_cmp) },
                    wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::TextureView(&tv(&water_tex)) },
                    wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::TextureView(&tv(&pano_tex)) },
                    wgpu::BindGroupEntry { binding: 10, resource: wgpu::BindingResource::TextureView(&tv(&cover_tex)) },
                    wgpu::BindGroupEntry { binding: 11, resource: wgpu::BindingResource::TextureView(&tv(&mean_tex)) },
                    wgpu::BindGroupEntry { binding: 12, resource: wgpu::BindingResource::TextureView(&tv(&lit_mask)) },
                ],
            })
        };
        let bind_lit = group(&uniforms, &sky_tex, &shadow_map);
        let bind_dark = group(&uniforms, &sky_tex, &no_shadow);
        let bind_over = group(&uniforms, &over_tex, &no_shadow);
        let bind_shadow = group(&shadow_uniforms, &sky_tex, &no_shadow);
        Some(Gpu {
            msaa: None,
            smooth: false,
            uploads: Default::default(),
            land_job: None,
            ground_job: None,
            town_job: None,
            towns: HashMap::new(),
            target: None,
            depth: None,
            trees: None,
            land: None,
            meshes: HashMap::new(),
            frame: 0,
            stale: false,
            shadow_uniforms,
            bind_lit,
            bind_dark,
            bind_over,
            bind_shadow,
            shadow,
            shadow_map,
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
            shade,
            sky_tex,
            over_tex,
            mask_tex,
            uniforms,
            pictures: Pictures::background(),
            format,
            lit: true,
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
        let base = BB | if b.upright { UPRIGHT } else { 0 } | (b.glow as u32) << 16;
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
            if self.ground.as_ref().is_none_or(|c| c.0 != g.key)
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
                e.2 = self.frame;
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
            self.meshes.insert(key, (buf, vs.len() as u32, self.frame));
        }
        self.upload_step();
        // meshes unused for a minute's frames go
        if self.meshes.len() > 512 {
            let now = self.frame;
            self.meshes.retain(|_, e| now - e.2 < 4000);
        }
    }

    /// Draw `sc` into `view` (w x h), the original's final screen `screen`
    /// laid over where it drew after its view.
    pub fn draw(&mut self, sc: &Scene, screen: &[u8], view: &wgpu::TextureView, w: u32, h: u32) {
        let t0 = std::time::Instant::now();
        self.keep(sc);
        let c = sc.camera.pos;
        let rel = |p: [f64; 3]| [p[0] - c[0], p[1] - c[1], p[2] - c[2]];
        // the queued billboards, from the camera
        let mut bills = Vec::with_capacity(sc.billboards.len() * 6);
        for b in &sc.billboards {
            let p = rel(b.pos);
            self.billboard(b, [p[0] as f32, p[1] as f32, p[2] as f32], sc.clock, &mut bills);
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
            draws.push((i.mesh.key, e.1, insts.len() as u32 - 1));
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
            misc: [8.0, 2_000_000.0, if sc.shade_row.is_some() { 1.0 } else { 0.0 }, if std::env::var_os("GPU_SHADOW_DEBUG").is_some() { 1.0 } else { 0.0 }],
            bb_right: right,
            bb_flat: flat,
            bb_up: axis([0.0, -1.0, 0.0]),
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
            zenith: [0.0; 4],
            cam: [(c[0] % 1_048_576.0) as f32, (c[1] % 1_048_576.0) as f32, (c[2] % 1_048_576.0) as f32, sc.weather as f32],
            frame: [vw, (vw - 320.0) / 2.0, 0.0, 0.0],
            pano: sc.sky.as_ref().map_or([0; 4], |p| [p.start, p.off_rows, p.down, p.other]),
            pano2: [sc.sky.as_ref().map_or(0, |p| p.fill as u32), sc.sky.is_some() as u32, 0, 0],
            cover: cover_at,
            mist: [0.0; 4],
        };
        let mut u = self.lighting(sc, u);
        u.zenith[3] = self.start.elapsed().as_secs_f32() % 3600.0;
        u.lamp[0] = if sc.flats_unlit { 1.0 } else { 0.0 };
        u.lamp[1] = if self.smooth { 1.0 } else { 0.0 };
        self.queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&u));
        let sunny = self.lit && u.sun[3] > 0.0;
        if sunny {
            // the billboards turned across the sun's direction for its shadows
            let (d0, d2) = (u.sun[0], u.sun[2]);
            let n = (d0 * d0 + d2 * d2).sqrt();
            let across = if n < 1e-6 { flat } else { [-d2 / n, 0.0, d0 / n, 0.0] };
            let su = Uniforms { bb_right: across, bb_flat: across, ..u };
            self.queue.write_buffer(&self.shadow_uniforms, 0, bytemuck::bytes_of(&su));
        }
        let vb = self.buffer(&bills, wgpu::BufferUsages::VERTEX);
        let ib = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&insts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        if self.depth.as_ref().is_none_or(|d| (d.width(), d.height()) != (w, h)) {
            self.msaa = Some(self.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: MSAA,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            }));
            self.depth = Some(self.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: MSAA,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            }));
        }
        let dview = self.depth.as_ref().unwrap().create_view(&wgpu::TextureViewDescriptor::default());
        let msaa_view = self.msaa.as_ref().unwrap().create_view(&wgpu::TextureViewDescriptor::default());
        let shadow_view = self.shadow_map.create_view(&wgpu::TextureViewDescriptor::default());
        let ground = sc.ground.as_ref().and(self.ground.as_ref());
        let trees = sc.ground.as_ref().and(self.trees.as_ref());
        let land = sc.land.as_ref().and(self.land.as_ref());
        // everything but the land: (vertices, count, instance)
        let mut solids: Vec<(&wgpu::Buffer, u32, u32)> = Vec::new();
        // the other towns: drawn, but past the shadows' reach
        let mut far: Vec<(&wgpu::Buffer, u32, u32)> = Vec::new();
        if !bills.is_empty() {
            solids.push((&vb, bills.len() as u32, 0));
        }
        for k in [ground, trees].into_iter().flatten() {
            solids.push((&k.1, k.2, 1));
        }
        for (key, n, inst) in &draws {
            if let Some(e) = self.meshes.get(key) {
                solids.push((&e.0, *n, *inst));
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
            pass.set_bind_group(0, &self.bind_shadow, &[]);
            pass.set_vertex_buffer(1, ib.slice(..));
            for &(buf, n, i) in &solids {
                pass.set_vertex_buffer(0, buf.slice(..));
                pass.draw(0..n, i..i + 1);
            }
        }
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &msaa_view,
                    resolve_target: Some(view),
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Discard },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &dview,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_bind_group(0, if sunny { &self.bind_lit } else { &self.bind_dark }, &[]);
            pass.set_pipeline(&self.sky);
            pass.draw(0..3, 0..1);
            pass.set_pipeline(&self.world);
            pass.set_vertex_buffer(1, ib.slice(..));
            // GPU_NO_TOWNS: the other towns left out (to measure what they add)
            if std::env::var_os("GPU_NO_TOWNS").is_some() {
                far.clear();
            }
            for &(buf, n, i) in solids.iter().chain(far.iter()).chain(land.map(|k| (&k.1, k.2, 2)).iter()) {
                pass.set_vertex_buffer(0, buf.slice(..));
                pass.draw(0..n, i..i + 1);
            }
            if sc.weather != 0 {
                pass.set_pipeline(&self.weather);
                pass.draw(0..3, 0..1);
            }
            pass.set_bind_group(0, &self.bind_over, &[]);
            pass.set_pipeline(&self.over);
            pass.draw(0..3, 0..1);
        }
        let t_enc = t0.elapsed();
        self.queue.submit([enc.finish()]);
        if std::env::var_os("GPU_TIMES").is_some() {
            let _ = self.device.poll(wgpu::Maintain::Wait);
            eprintln!("{} draws, {} billboard vertices: prepared {:?}, encoded {:?}, done {:?}", solids.len(), bills.len(), t_verts, t_enc, t0.elapsed());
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
        // under an overcast sky, fog, rain or snow the sun is hidden (a soft
        // light from the sky); half hidden under clouds
        let kind = sc.sky_weather & 0x7F;
        let dull = sc.weather != 0 || sc.sky_weather & 0x80 != 0 || kind >= 3;
        let cloudy = kind == 1 || kind == 2;
        let (strength, ambient) = if dull {
            (0.15 * height.sqrt(), 0.6)
        } else if cloudy {
            (0.6 * height.sqrt(), 0.48)
        } else {
            (height.sqrt(), 0.4)
        };
        // a level ground under the sun comes out as bright as the
        // original's ground at this light
        // (the shade row's ratio is of gamma-encoded colours: linear, it
        // is its 2.2th power)
        // (past the full level - under rain the game's light runs on to 3Fh,
        // the original then drawing all unshaded - the day's light)
        let level = sc.brightness.clamp(0.05, 1.0).powf(2.2);
        // the reference: level ground in the sun comes out as the original
        // draws it (walls in shade darker, as under a sun they are)
        let exposure = level / (ambient + strength * height);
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
        let warm = if dull { 0.0 } else { 1.0 - ((height - 0.26) / (0.64 - 0.26)).clamp(0.0, 1.0) };
        u.mist = [if kind == 3 { 1.0 / 30_000.0 } else if dull { 1.0 / 120_000.0 } else { 1.0 / 400_000.0 }, 1.0 / 6_000.0, dull as u32 as f32, warm];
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
        let base = BB | UPRIGHT;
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
    /// The last world frame: its scene and the screen it was shown with.
    last: Option<(Scene, Vec<u8>)>,
}

/// The scene to draw a frame by: the frame's own (kept as the last world
/// frame), or with a screen up (no scene) the last world frame's, with
/// only what changed from its screen laid over (the box over the world);
/// none before any world frame.
pub fn over_last(last: &mut Option<(Scene, Vec<u8>)>, scene: Option<&Scene>, screen: &[u8]) -> Option<Scene> {
    match scene {
        Some(sc) => {
            *last = Some((sc.clone(), screen.to_vec()));
            Some(sc.clone())
        }
        None => last.as_ref().map(|(sc, shown)| Scene { after: shown.clone(), weather_drawn: Vec::new(), ..sc.clone() }),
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
            present_mode: wgpu::PresentMode::AutoVsync,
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
        match over_last(&mut self.last, scene, screen) {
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
