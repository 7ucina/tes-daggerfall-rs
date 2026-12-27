// The modern renderer's shaders (gpu.rs). The world is drawn in linear
// light into a high-range target (`fs`), the light in the air and the
// corners' shade worked out at half size from its depth (`fs_air`), the
// bright parts' glow at falling sizes (`fs_down`, `fs_up`), and all put
// together for the screen (`fs_final`); the weather and the original's
// interface go over that.
struct U {
    proj: vec4<f32>, view0: vec4<f32>, view1: vec4<f32>, view2: vec4<f32>,
    // the view matrix's inverse (rows)
    inv0: vec4<f32>, inv1: vec4<f32>, inv2: vec4<f32>,
    // near, far, the shadow map drawn (its pass), debug
    misc: vec4<f32>,
    bb_right: vec4<f32>, bb_flat: vec4<f32>, bb_up: vec4<f32>,
    sun: vec4<f32>, light: vec4<f32>, fog: vec4<f32>,
    // the sun's axes, and each shadow map's middle on them (x, y), one
    // over its half-width and its texel's size
    sh_r: vec4<f32>, sh_u: vec4<f32>, sh_f: vec4<f32>, casc: array<vec4<f32>, 3>,
    lamp: vec4<f32>,
    // the lights (w the reach), their strengths, the shadow cube each has
    // (-1 none)
    lights: array<vec4<f32>, 16>, light_k: array<vec4<f32>, 4>, light_s: array<vec4<f32>, 4>,
    nlights: vec4<u32>, zenith: vec4<f32>, cam: vec4<f32>,
    frame: vec4<f32>, pano: vec4<u32>, pano2: vec4<u32>, cover: vec4<f32>, mist: vec4<f32>,
    // the sun's (or the moon's) colour, w: 1 the moon
    sun_tint: vec4<f32>,
    // the air: the lamps' glow in it, the sun's shafts; the corners' shade;
    // how wet the ground is
    air: vec4<f32>,
    // the target's size and one over it
    size: vec4<f32>,
    // the grass's origin from the camera, how far it reaches
    grass: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var pics: texture_2d_array<u32>;
// the palette, in linear light
@group(0) @binding(2) var pal: texture_2d<f32>;
@group(0) @binding(4) var screen: texture_2d<u32>;
@group(0) @binding(5) var mask: texture_2d<u32>;
@group(0) @binding(6) var shadow_map: texture_depth_2d_array;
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
// the lamps' shadow cubes: six faces each
@group(0) @binding(13) var cube_map: texture_depth_2d_array;

// the passes after the world: its depth, and what each reads
@group(1) @binding(0) var depth_ms: texture_depth_multisampled_2d;
@group(1) @binding(1) var ta: texture_2d<f32>;
@group(1) @binding(2) var tb: texture_2d<f32>;
@group(1) @binding(3) var tc: texture_2d<f32>;
@group(1) @binding(4) var lin: sampler;

// a shadow cube's face being drawn: the lamp's place, the face
struct Face { at: vec4<f32>, axes: vec4<u32> };
@group(1) @binding(5) var<uniform> face: Face;

fn palette(k: u32) -> vec3<f32> {
    return textureLoad(pal, vec2<i32>(i32(k), 0), 0).rgb;
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// A picture's texel: its linear colour, and 0 where a billboard is clear
// (its picture does not repeat, others do).
fn texel(q: vec2<i32>, layer: u32, w: i32, h: i32, flat: bool) -> vec4<f32> {
    if (flat && (q.x < 0 || q.y < 0 || q.x >= w || q.y >= h)) {
        return vec4<f32>(0.0);
    }
    let t = textureLoad(pics, vec2<i32>(((q.x % w) + w) % w, ((q.y % h) + h) % h), i32(layer), 0).r;
    if (flat && t == 0u) {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(palette(t), 1.0);
}

// A picture over a pixel's footprint (`dx`, `dy`: the texel place's change
// across it), more places taken along its longer side; w the share covered.
fn footprint(uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, layer: u32, w: i32, h: i32, flat: bool) -> vec4<f32> {
    let lx = length(dx);
    let ly = length(dy);
    var na = clamp(i32(ceil(lx)), 1, 4);
    var nb = clamp(i32(ceil(ly)), 1, 4);
    if (na == 1) { nb = clamp(i32(ceil(ly)), 1, 8); }
    if (nb == 1) { na = clamp(i32(ceil(lx)), 1, 8); }
    var acc = vec4<f32>(0.0);
    for (var a = 0; a < na; a++) {
        for (var b = 0; b < nb; b++) {
            let p = uv + dx * ((f32(a) + 0.5) / f32(na) - 0.5) + dy * ((f32(b) + 0.5) / f32(nb) - 0.5);
            acc += texel(vec2<i32>(floor(p)), layer, w, h, flat);
        }
    }
    return vec4<f32>(acc.rgb / max(acc.a, 1e-4), acc.a / f32(na * nb));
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
    return mix(c * 0.6, sky, clamp(fres + 0.25, 0.0, 1.0)) + u.sun_tint.rgb * glint * u.light.y;
}

// how much of the sun reaches p: the nearest of the three maps that has
// it, softened over 4 texels
fn sunlit(p: vec3<f32>, n: vec3<f32>) -> f32 {
    let q = vec3<f32>(dot(p, u.sh_r.xyz), dot(p, u.sh_u.xyz), dot(p, u.sh_f.xyz));
    let nn = vec3<f32>(dot(n, u.sh_r.xyz), dot(n, u.sh_u.xyz), dot(n, u.sh_f.xyz));
    for (var k = 0; k < 3; k++) {
        let c = u.casc[k];
        let s = (q.xy + nn.xy * c.w * 1.5 - c.xy) * c.z;
        let far = max(abs(s.x), abs(s.y));
        if (far > 0.97) {
            continue;
        }
        let uv = vec2<f32>(s.x * 0.5 + 0.5, 0.5 - s.y * 0.5);
        let z = 0.5 + (q.z + nn.z * c.w * 1.5) * u.sh_f.w - (0.6 + c.w * 0.5) * u.sh_f.w;
        let texel = 1.0 / 2048.0;
        var lit = 0.0;
        for (var dy = -1; dy <= 1; dy++) {
            for (var dx = -1; dx <= 1; dx++) {
                let w = f32((2 - abs(dx)) * (2 - abs(dy))) / 16.0;
                lit += w * textureSampleCompareLevel(shadow_map, shadow_cmp, uv + vec2<f32>(f32(dx), f32(dy)) * texel, k, z);
            }
        }
        // the last map's edge eased off
        if (k == 2) {
            lit = mix(lit, 1.0, smoothstep(0.8, 0.97, far));
        }
        return lit;
    }
    return 1.0;
}

// how much of a lamp at l reaches p, by its shadow cube
fn lamplit(p: vec3<f32>, l: vec3<f32>, cube: i32, n: vec3<f32>) -> f32 {
    let d = p + n * 2.5 - l;
    let a = abs(d);
    var f = 0;
    var z = a.x;
    var st = vec2<f32>(d.z, d.y);
    if (a.x >= a.y && a.x >= a.z) {
        f = select(1, 0, d.x > 0.0);
    } else if (a.y >= a.z) {
        f = select(3, 2, d.y > 0.0);
        z = a.y;
        st = vec2<f32>(d.x, d.z);
    } else {
        f = select(5, 4, d.z > 0.0);
        z = a.z;
        st = vec2<f32>(d.x, d.y);
    }
    let uv = vec2<f32>(0.5 + 0.5 * st.x / z, 0.5 - 0.5 * st.y / z);
    let ref_z = 1.0 - 12.0 / max(z - 1.5 - z * 0.006, 12.0);
    let e = 1.2 / 512.0;
    let k = cube * 6 + f;
    var lit = 0.0;
    lit += textureSampleCompareLevel(cube_map, shadow_cmp, uv + vec2<f32>(-e, -0.4 * e), k, ref_z);
    lit += textureSampleCompareLevel(cube_map, shadow_cmp, uv + vec2<f32>(0.4 * e, -e), k, ref_z);
    lit += textureSampleCompareLevel(cube_map, shadow_cmp, uv + vec2<f32>(e, 0.4 * e), k, ref_z);
    lit += textureSampleCompareLevel(cube_map, shadow_cmp, uv + vec2<f32>(-0.4 * e, e), k, ref_z);
    return lit * 0.25;
}

struct VIn {
    @location(0) pos: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) layer: u32,
    @location(3) size: u32, @location(4) flags: u32, @location(5) ext: vec2<f32>,
    @location(6) r0: vec4<f32>, @location(7) r1: vec4<f32>, @location(8) r2: vec4<f32>, @location(9) t: vec4<f32>,
};

struct Placed { p: vec3<f32>, axis: vec3<f32> };

// a vertex's place from the camera: the instance's turn and offset, a
// billboard's corner turned to u.bb_* (and the same height on its middle
// line, where its light is taken); trees sway at the top
fn place(v: VIn) -> Placed {
    var c = vec3<f32>(dot(v.r0.xyz, v.pos), dot(v.r1.xyz, v.pos), dot(v.r2.xyz, v.pos)) + v.t.xyz;
    var axis = c;
    if ((v.flags & 1u) != 0u) {
        let sx = select(-1.0, 1.0, (v.flags & 16u) != 0u);
        let top = (v.flags & 32u) != 0u;
        if ((v.flags & 64u) != 0u) {
            axis = c + vec3<f32>(0.0, -v.ext.y, 0.0) * select(0.0, 1.0, top);
            if ((v.flags & 256u) != 0u && top && v.ext.y > 90.0) {
                let w = c.xz + u.cam.xz;
                let t = u.zenith.w;
                let a = sin(t * 0.9 + w.x * 0.004 + w.y * 0.003) + 0.5 * sin(t * 2.3 + w.x * 0.011);
                let gust = u.air.w * 0.012 + 0.008;
                axis += vec3<f32>(a, 0.0, 0.6 * a) * v.ext.y * gust;
            }
            c = axis + u.bb_flat.xyz * sx * v.ext.x;
        } else {
            axis = c + u.bb_up.xyz * select(-0.5, 0.5, top) * v.ext.y;
            c = axis + u.bb_right.xyz * sx * v.ext.x;
        }
    }
    return Placed(c, axis);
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
    // a billboard's middle line
    @location(6) axis: vec3<f32>,
};

fn vout(v: VIn, q: Placed, clip: vec4<f32>) -> VOut {
    var o: VOut;
    o.clip = clip;
    o.uv = v.uv;
    o.wp = q.p;
    o.layer = v.layer;
    o.size = v.size;
    o.flags = v.flags;
    o.woods = select(0.0, v.ext.x, (v.flags & 4u) != 0u);
    o.axis = q.axis;
    return o;
}

@vertex
fn vs_shadow(v: VIn) -> VOut {
    let q = place(v);
    let c = u.casc[i32(u.misc.z)];
    let s = (vec2<f32>(dot(q.p, u.sh_r.xyz), dot(q.p, u.sh_u.xyz)) - c.xy) * c.z;
    return vout(v, q, vec4<f32>(s.x, s.y, 0.5 + dot(q.p, u.sh_f.xyz) * u.sh_f.w, 1.0));
}

@vertex
fn vs_cube(v: VIn) -> VOut {
    let q = place(v);
    let d = q.p - face.at.xyz;
    let f = face.axes.x;
    let sgn = select(-1.0, 1.0, (f & 1u) == 0u);
    var z = d.x * sgn;
    var st = vec2<f32>(d.z, d.y);
    if (f >= 4u) {
        z = d.z * sgn;
        st = vec2<f32>(d.x, d.y);
    } else if (f >= 2u) {
        z = d.y * sgn;
        st = vec2<f32>(d.x, d.z);
    }
    return vout(v, q, vec4<f32>(st, z - 12.0, z));
}

// A see-through figure's texel: how thick it is there (the original's blend
// level, 1 to 13), whether anything is, whether it is an eye.
fn wisp(q: vec2<i32>, layer: u32, w: i32, h: i32) -> vec3<f32> {
    if (q.x < 0 || q.y < 0 || q.x >= w || q.y >= h) {
        return vec3<f32>(0.0);
    }
    let t = textureLoad(pics, q, i32(layer), 0).r;
    let eye = t == 14u || t == 15u;
    return vec3<f32>(select(min(f32(t), 13.0) / 13.0, 0.0, eye), select(1.0, 0.0, t == 0u), select(0.0, 1.0, eye));
}

// The ghosts: a cold light as thick as their picture's levels, drifting,
// thinner toward the ground, their eyes burning.
@fragment
fn fs_ghost(i: VOut) -> @location(0) vec4<f32> {
    let w = i32(i.size & 0xFFFFu);
    let h = i32(i.size >> 16u);
    let g = i.uv - vec2<f32>(0.5);
    let b = vec2<i32>(floor(g));
    let f = fract(g);
    let s = mix(mix(wisp(b, i.layer, w, h), wisp(b + vec2<i32>(1, 0), i.layer, w, h), f.x),
        mix(wisp(b + vec2<i32>(0, 1), i.layer, w, h), wisp(b + vec2<i32>(1, 1), i.layer, w, h), f.x), f.y);
    if (s.y <= 0.0) {
        discard;
    }
    let up = 1.0 - i.uv.y / f32(h);
    let t = u.zenith.w;
    let mist = fbm(vec2<f32>(i.uv.x / 14.0 + t * 0.15, i.uv.y / 20.0 + t * 0.7));
    let thick = s.y * mix(0.35, 1.0, smoothstep(0.0, 0.55, up)) * (0.55 + 0.9 * mist);
    let a = clamp((0.08 + 0.55 * s.x) * thick, 0.0, 0.85);
    let shine = (0.05 + 0.85 * s.x * s.x) * thick;
    let haze = exp(-length(i.wp) * u.fog.w);
    let c = vec3<f32>(0.46, 0.72, 1.0) * shine + vec3<f32>(3.2, 0.16, 0.05) * s.z;
    return vec4<f32>(c, max(a, s.z)) * haze;
}

@fragment
fn fs_shadow(i: VOut) {
    if ((i.flags & 1u) != 0u) {
        let w = i32(i.size & 0xFFFFu);
        let h = i32(i.size >> 16u);
        if (texel(vec2<i32>(floor(i.uv)), i.layer, w, h, true).a == 0.0) {
            discard;
        }
    }
}

@vertex
fn vs(vi: VIn) -> VOut {
    let q = place(vi);
    let v = vec3<f32>(dot(u.view0.xyz, q.p), dot(u.view1.xyz, q.p), dot(u.view2.xyz, q.p));
    // the original's projection: column = x xs / z + xc, row = y ys / z + yc
    // over a 320 x 200 frame; reverse depth: n / z, 1 at the near plane
    // falling to 0 far off
    return vout(vi, q, vec4<f32>(
        (v.x * u.proj.x + (u.proj.y - 160.0) * v.z) / (u.frame.x * 0.5),
        (100.0 * v.z - (v.y * u.proj.z + u.proj.w * v.z)) / 100.0,
        u.misc.x,
        v.z));
}

// a tuft of grass: four blades of three corners each (two far off), bent
// by the wind, lower toward the edge of its reach
@vertex
fn vs_grass(@location(0) foot: vec3<f32>, @location(1) look: u32, @builtin(vertex_index) k: u32, @builtin(instance_index) id: u32) -> VOut {
    let base = foot + u.grass.xyz;
    let d = length(base.xz);
    let blade = k / 3u;
    let corner = k % 3u;
    let h = hash2(vec2<f32>(f32(id % 4093u), f32(blade) * 7.3 + f32(id / 4093u)));
    let turn = h.x * 6.2832;
    let side = vec2<f32>(cos(turn), sin(turn));
    let away = hash2(h * 91.7) * 2.0 - 1.0;
    let near = 1.0 - smoothstep(u.grass.w * 0.55, u.grass.w * 0.98, d);
    let tall = f32(look >> 24u) / 255.0 * (7.0 + 9.0 * h.y) * near;
    let wide = max(0.9, d * 0.0016) * near;
    var p = base + vec3<f32>(away.x, 0.0, away.y) * 9.0;
    let top = corner == 2u;
    if (top) {
        let w = p.xz + u.cam.xz;
        let t = u.zenith.w;
        let gust = sin(t * 1.7 + w.x * 0.012 + w.y * 0.008) + 0.5 * sin(t * 3.9 + w.x * 0.05 + h.x * 6.0);
        let lean = away.yx * 0.45 + vec2<f32>(0.75, 0.45) * gust * (0.22 + 0.3 * u.air.w);
        p += vec3<f32>(lean.x * tall, -tall, lean.y * tall);
    } else {
        p += vec3<f32>(side.x, 0.0, side.y) * wide * select(-1.0, 1.0, corner == 1u) + vec3<f32>(0.0, 1.0, 0.0);
    }
    let v = vec3<f32>(dot(u.view0.xyz, p), dot(u.view1.xyz, p), dot(u.view2.xyz, p));
    var o: VOut;
    o.clip = vec4<f32>(
        (v.x * u.proj.x + (u.proj.y - 160.0) * v.z) / (u.frame.x * 0.5),
        (100.0 * v.z - (v.y * u.proj.z + u.proj.w * v.z)) / 100.0,
        u.misc.x,
        v.z);
    if (near <= 0.0 || (blade > 1u && d > u.grass.w * 0.5)) {
        o.clip = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    o.uv = vec2<f32>(h.y, select(0.0, 1.0, top));
    o.wp = p;
    o.layer = 0u;
    o.size = look;
    o.flags = 512u;
    o.woods = 0.0;
    o.axis = p;
    return o;
}

@fragment
fn fs(i: VOut) -> @location(0) vec4<f32> {
    // the surface's facing from the position's change across the pixel, and
    // the texel place's (its footprint, in texels), before any discard:
    // derivatives want every pixel of the quad
    let px = dpdx(i.wp);
    let py = dpdy(i.wp);
    let duv = dpdx(i.uv);
    let dvv = dpdy(i.uv);
    let fw = max(length(duv), length(dvv));
    let flat = (i.flags & 1u) != 0u;
    let grass = (i.flags & 512u) != 0u;
    let earth = (i.flags & 12u) != 0u || grass;
    let w = i32(i.size & 0xFFFFu);
    let h = i32(i.size >> 16u);
    var albedo: vec3<f32>;
    var alpha = 1.0;
    var self_lit = false;
    // the picture's own light and dark across a texel (its relief)
    var relief = vec2<f32>(0.0);
    var is_water = (i.flags & 128u) != 0u;
    if (grass) {
        // the ground's own colour at its foot, darker there, lighter and a
        // little yellower at the tip
        let look = vec3<f32>(f32(i.size & 0xFFu), f32((i.size >> 8u) & 0xFFu), f32((i.size >> 16u) & 0xFFu)) / 255.0;
        albedo = pow(look, vec3<f32>(2.2)) * mix(vec3<f32>(0.55), vec3<f32>(1.75, 1.7, 1.2) * (0.75 + 0.5 * i.uv.x), i.uv.y);
    } else if ((i.flags & 4u) != 0u) {
        // a colour of its own (the coarse land): r, g, b in `size`
        var base = vec3<f32>(f32(i.size & 0xFFu), f32((i.size >> 8u) & 0xFFu), f32((i.size >> 16u) & 0xFFu)) / 255.0;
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
        albedo = pow(base, vec3<f32>(2.2));
        if ((i.flags & 2u) != 0u) {
            // its band's ground picture over the pixel (the band's mean
            // colour where a pixel covers so many texels they would shimmer)
            let far = smoothstep(4.0, 16.0, fw);
            if (far < 1.0) {
                albedo = mix(footprint(i.uv, duv, dvv, i.layer, 64, 64, false).rgb, albedo, far);
            }
        }
    } else {
        var at = vec2<i32>(floor(i.uv));
        if (flat) {
            // (a sample just past a billboard's edge - multisampling reaches
            // there - takes the edge's texel)
            at = clamp(at, vec2<i32>(0), vec2<i32>(w - 1, h - 1));
        }
        let t = textureLoad(pics, vec2<i32>(((at.x % w) + w) % w, ((at.y % h) + h) % h), i32(i.layer), 0).r;
        if (fw > 1.0) {
            // far off: the texels over the pixel, the ground's toward its
            // picture's mean colour where they are too many to take
            let s = footprint(i.uv, duv, dvv, i.layer, w, h, flat);
            albedo = s.rgb;
            if (flat) {
                alpha = clamp(s.a * 1.3, 0.0, 1.0);
            } else if (earth) {
                let m = textureLoad(mean_tex, vec2<i32>(i32(i.layer), 0), 0);
                if (m.a > 0.5) {
                    albedo = mix(albedo, pow(m.rgb, vec3<f32>(2.2)), smoothstep(4.0, 16.0, fw));
                }
            }
        } else if (u.lamp.y > 0.5) {
            // smoothed: the four texels about the point blended (clear ones
            // of a billboard left out), sharply: the texel flat at its
            // middle, blended only over the last screen pixel to its
            // neighbour - no stair steps up close, no blur
            let g = i.uv - vec2<f32>(0.5);
            let pw = max(vec2<f32>(fwidth(i.uv.x), fwidth(i.uv.y)), vec2<f32>(1e-4));
            let fr = fract(g);
            let f = clamp((fr - 0.5) / min(pw, vec2<f32>(1.0)) + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
            let b0 = vec2<i32>(floor(g));
            let t00 = texel(b0, i.layer, w, h, flat);
            let t10 = texel(b0 + vec2<i32>(1, 0), i.layer, w, h, flat);
            let t01 = texel(b0 + vec2<i32>(0, 1), i.layer, w, h, flat);
            let t11 = texel(b0 + vec2<i32>(1, 1), i.layer, w, h, flat);
            let s = mix(mix(t00, t10, f.x), mix(t01, t11, f.x), f.y);
            albedo = s.rgb / max(s.a, 1e-4);
            if (flat) {
                // a billboard's edge: as much of the pixel as the opaque
                // texels about the point weigh (softened between them)
                alpha = clamp((s.a - 0.25) * 2.0, 0.0, 1.0);
            } else {
                let l = sqrt(vec4<f32>(luma(t00.rgb), luma(t10.rgb), luma(t01.rgb), luma(t11.rgb)));
                let e = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), fr);
                relief = vec2<f32>(mix(l.y - l.x, l.w - l.z, e.y), mix(l.z - l.x, l.w - l.y, e.x)) * (1.0 - smoothstep(0.4, 1.0, fw));
            }
        } else {
            albedo = palette(t);
            alpha = select(1.0, 0.0, flat && t == 0u);
        }
        if (alpha <= 0.0) {
            discard;
        }
        is_water = (i.flags & 8u) != 0u && textureLoad(water_mask, vec2<i32>(i32(t), 0), 0).r != 0u;
        self_lit = textureLoad(lit_mask, vec2<i32>(i32(t), 0), 0).r != 0u;
    }
    let toward = -normalize(i.wp);
    var n: vec3<f32>;
    // the facing its shadows are taken by (without the relief)
    var face_n: vec3<f32>;
    let own = f32((i.flags >> 16u) & 0xFFu) / 31.0;
    if (flat) {
        // a billboard: round about its middle line, a tree's crown more
        // than a figure, and facing up a little
        let x = i.uv.x / f32(w) * 2.0 - 1.0;
        let y = 1.0 - i.uv.y / f32(h) * 2.0;
        let round = select(0.45, 0.85, (i.flags & 256u) != 0u);
        n = normalize(u.bb_flat.xyz * x * round + vec3<f32>(0.0, -0.35 - 0.4 * y * round, 0.0) + 0.6 * vec3<f32>(toward.x, 0.0, toward.z));
        face_n = vec3<f32>(0.0);
    } else {
        n = normalize(cross(px, py));
        if (dot(n, i.wp) > 0.0) {
            n = -n;
        }
        if (grass) {
            // (as the ground it grows from, its side a little)
            n = normalize(vec3<f32>(0.0, -1.0, 0.0) + 0.35 * n);
        }
        face_n = n;
        if (any(relief != vec2<f32>(0.0)) && !is_water) {
            // the relief: light texels stand out from dark ones, the slope
            // between them taken into the facing
            let r1 = cross(py, n);
            let r2 = cross(n, px);
            let det = dot(px, r1);
            let slope = (r1 * (duv.x * relief.x + duv.y * relief.y) + r2 * (dvv.x * relief.x + dvv.y * relief.y)) / select(det, 1e-6, abs(det) < 1e-6);
            let sl = slope * 5.0;
            n = normalize(n - sl / max(1.0, length(sl) / 0.9));
        }
    }
    var lit = 1.0;
    var diffuse = 0.0;
    if (u.sun.w > 0.0) {
        diffuse = max(dot(n, u.sun.xyz), 0.0) * u.sun.w;
        if (flat) {
            lit = sunlit(i.axis + u.sun.xyz * 14.0, face_n);
        } else if (dot(face_n, u.sun.xyz) > 0.0) {
            lit = sunlit(i.wp, face_n);
        } else {
            lit = 0.0;
        }
        diffuse *= lit;
    }
    // (the ground and land the more by their slope: the sky's light falls
    // on a level face, less on a mountainside)
    let up = max(-n.y, 0.0);
    let ambient = u.light.x * select(0.85 + 0.15 * up, 0.45 + 0.55 * up * up, earth);
    // the game's lights (the player's own among them) as 155610 adds
    // them: count x 256 / distance shade levels within their reach, here in
    // linear light over the scene's level, eased off near the reach, warm
    let g = u.lamp.w;
    let bright = 1.0 / max(u.light.y, 1e-4);
    var point = vec3<f32>(0.0);
    var shine = vec3<f32>(0.0);
    for (var k = 0u; k < u.nlights.x; k++) {
        let l = u.lights[k];
        let spot = select(i.wp, i.axis, flat);
        let to = l.xyz - spot;
        let dist = length(to);
        if (dist >= l.w) {
            continue;
        }
        let d = max(dist, 16.0);
        let edge = clamp((l.w - d) / (0.25 * l.w), 0.0, 1.0);
        // (a quarter of 155610's sum for flats: the walls' generated light
        // routines light them so, by the original's pictures)
        let add = u.light_k[k / 4u][k % 4u] * 256.0 / d / 31.0 * edge * 0.25;
        let delta = pow(min(g + add, 2.03), 2.2) - pow(g, 2.2);
        let dir = to / d;
        let cube = i32(u.light_s[k / 4u][k % 4u]);
        var reach = 1.0;
        if (cube >= 0) {
            // (some of a lamp's light comes round by the walls)
            reach = 0.18 + 0.82 * lamplit(spot, l.xyz, cube, face_n);
        }
        let facing = select(max(dot(n, dir), 0.0) * 0.8 + 0.2, 0.7 + 0.3 * dot(n, dir), flat);
        let c = vec3<f32>(1.0, 0.82, 0.62) * delta * bright * reach;
        point += c * facing;
        // (not the player's own light's: it is at the eye)
        if (!flat && dot(l.xyz, l.xyz) > 3600.0) {
            let half_v = normalize(dir + toward);
            shine += c * pow(max(dot(n, half_v), 0.0), 28.0);
        }
    }
    // the ground (and the coarse land beyond it) as the original's ground
    // drawer lights it: darker than its walls (0.64 of them on the screen,
    // by its pictures)
    let k = select(1.0, 0.4, earth);
    // the surface's own light (its plane's or flat's shade levels over the
    // scene's), as bright as the original draws it: at most the full level,
    // the palette's own colour
    if (own > 0.0) {
        point += vec3<f32>(max(pow(min(g + own, 1.0), 2.2) - pow(g, 2.2), 0.0)) * bright;
    }
    // the lights bring a surface up to the full level at most, as the
    // original clamps to its last shade table: the palette's own colour, not
    // a wall burnt white up close (the sun's own light aside)
    let room = max(bright - ambient - diffuse, 0.0);
    point *= min(1.0, room / max(max(point.x, max(point.y, point.z)), 1e-6));
    // (the sky's light a little the colour of the sky about the horizon)
    let hue = clamp(u.fog.rgb / max(luma(u.fog.rgb), 1e-3), vec3<f32>(0.4), vec3<f32>(1.6));
    let sky_tint = mix(vec3<f32>(1.0), hue, 0.12 + 0.2 * u.mist.w);
    var c: vec3<f32>;
    if (flat) {
        // a billboard keeps the original's level for flats (full where it
        // draws them unshaded), under the sun lighter on its sunny side
        // and darker away from it or in shade
        let level = select(pow(min(g + own, 1.0), 2.2), 1.0, u.lamp.x > 0.5);
        let sunny = min(u.sun.w * 1.2, 1.0);
        let turn = clamp(0.35 + 0.65 * dot(n, u.sun.xyz), 0.0, 1.0) * lit;
        let shape = mix(vec3<f32>(1.0), mix(0.55 * sky_tint, 1.3 * u.sun_tint.rgb, turn), sunny);
        let lamps = min(point * u.light.y, vec3<f32>(max(1.0 - level, 0.0)));
        c = albedo * (level * shape + lamps);
        // (fires and lamps shine)
        c *= 1.0 + 0.45 * own * smoothstep(0.3, 0.9, luma(albedo));
    } else {
        c = albedo * k * (ambient * sky_tint + diffuse * u.sun_tint.rgb + point) * u.light.y;
        c += shine * u.light.y * sqrt(max(luma(albedo), 0.0)) * 0.10;
    }
    if (self_lit) {
        // drawn at its own colour, as the original's full-bright drawer
        // draws it, and over (it glows against the night)
        c = albedo * (1.15 + 1.3 * clamp(1.0 - g, 0.0, 1.0));
    }
    if (is_water) {
        c = water(c, i.wp, i.wp + u.cam.xyz, lit);
    } else if (u.air.w > 0.0 && !flat && !self_lit) {
        // rain: darker surfaces, the sky in the puddles
        let level_f = smoothstep(0.75, 0.97, -face_n.y);
        c *= 1.0 - 0.28 * u.air.w;
        if (level_f > 0.0) {
            let q = i.wp.xz + u.cam.xz;
            let pool = smoothstep(0.5, 0.62, fbm(q / 140.0)) * level_f;
            let r = reflect(-toward, normalize(vec3<f32>((n.x - face_n.x) * 0.15, -1.0, (n.z - face_n.z) * 0.15)));
            let fres = 0.05 + 0.95 * pow(1.0 - max(toward.y * -1.0, 0.0), 5.0);
            let sky = mix(u.fog.rgb, u.zenith.rgb, clamp(-r.y * 2.0, 0.0, 1.0));
            c = mix(c, sky, clamp(fres * (0.25 + 0.75 * pool), 0.0, 1.0) * u.air.w * level_f * select(1.0, 0.25, grass));
        }
    }
    let d = length(i.wp);
    c = mix(c, u.fog.rgb, 1.0 - exp(-d * u.fog.w));
    // the mist: as thick as the point lies under the eye (y is down), up to
    // a full depth; a little lighter than the haze
    let low = clamp(i.wp.y * u.mist.y, 0.0, 1.0);
    c = mix(c, mix(u.fog.rgb, vec3<f32>(1.0), 0.15), 1.0 - exp(-d * u.mist.x * low));
    return vec4<f32>(c, alpha);
}

// the full-screen passes
struct SOut { @builtin(position) clip: vec4<f32>, @location(0) at: vec2<f32>, @location(1) uv: vec2<f32> };

@vertex
fn vs_screen(@builtin(vertex_index) k: u32) -> SOut {
    let p = vec2<f32>(f32((k << 1u) & 2u), f32(k & 2u));
    var o: SOut;
    o.clip = vec4<f32>(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
    o.at = vec2<f32>(p.x * u.frame.x - u.frame.y, p.y * 200.0);
    o.uv = p;
    return o;
}

// the direction (from the camera, z 1 deep) of a place on the original's
// frame
fn ray(at: vec2<f32>) -> vec3<f32> {
    let v = vec3<f32>((at.x - u.proj.y) / u.proj.x, (at.y - u.proj.w) / u.proj.z, 1.0);
    return vec3<f32>(dot(u.inv0.xyz, v), dot(u.inv1.xyz, v), dot(u.inv2.xyz, v));
}

fn sky_texel(p: vec2<i32>) -> vec3<f32> {
    let y = clamp(p.y, 0, 199);
    var k: u32;
    if (p.x >= 0 && p.x < 320) {
        k = textureLoad(screen, vec2<i32>(p.x, y), 0).r;
    } else if (u.pano2.y != 0u) {
        // past the original's columns: its sky's panorama (511 columns a
        // picture, scene.rs `SkyPanorama`)
        if (u32(y) >= u.pano.z) {
            k = u.pano2.x;
        } else {
            let col = i32(u.pano.x & 511u) + p.x;
            let turns = i32(floor(f32(col) / 511.0));
            let half = i32(u.pano.x >> 9u) + turns;
            let pic = select(0u, 1u, half != 4 && u32(half & 3) == u.pano.w);
            let row = min(u.pano.y + u32(y), 212u);
            k = textureLoad(sky_pano, vec2<i32>(i32(pic * 512u) + col - turns * 511, i32(row)), 0).r;
        }
    } else {
        // no panorama (overcast): the edge columns carried on
        k = textureLoad(screen, vec2<i32>(clamp(p.x, 0, 319), y), 0).r;
    }
    return palette(k);
}

// the original's sky, smoothed (a cubic between its pixels), with the
// sun's disc and glow where the game's sun is
@fragment
fn fs_sky(i: SOut) -> @location(0) vec4<f32> {
    let g = i.at - vec2<f32>(0.5);
    let p0 = vec2<i32>(floor(g));
    let f = g - floor(g);
    // (a cubic B-spline's weights part way to Catmull-Rom's: smooth, not
    // soft)
    let f2 = f * f;
    let f3 = f2 * f;
    var wx = array<vec2<f32>, 4>(
        -0.35 * f3 + 0.7 * f2 - 0.35 * f + 0.03 * (1.0 - f) * (1.0 - f),
        1.65 * f3 - 2.65 * f2 + 1.0,
        -1.65 * f3 + 2.3 * f2 + 0.35 * f,
        0.35 * f3 - 0.35 * f2 + 0.03 * f * f);
    var acc = vec3<f32>(0.0);
    var sum = 0.0;
    for (var b = 0; b < 4; b++) {
        for (var a = 0; a < 4; a++) {
            let w = wx[a].x * wx[b].y;
            acc += sky_texel(p0 + vec2<i32>(a - 1, b - 1)) * w;
            sum += w;
        }
    }
    var c = max(acc / sum, vec3<f32>(0.0));
    let d = normalize(ray(i.at));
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
    if (u.sun.w > 0.0 && u.mist.z < 0.5 && u.sun_tint.w < 0.5) {
        c += u.sun_tint.rgb * (pow(s, 6.0) * 0.10 + pow(s, 60.0) * 0.30) * min(u.light.y, 1.5) + mix(vec3<f32>(1.0), u.sun_tint.rgb, 0.6) * smoothstep(0.9993, 0.9996, s) * 6.0;
    }
    return vec4<f32>(c, 1.0);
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

// the depth's view distance at a pixel (far off where nothing is drawn)
fn depth_at(p: vec2<i32>) -> f32 {
    let d = textureLoad(depth_ms, clamp(p, vec2<i32>(0), vec2<i32>(u.size.xy) - 1), 0);
    return select(u.misc.x / max(d, 1e-9), 1.0e7, d <= 0.0);
}

fn place_at(p: vec2<i32>, z: f32) -> vec3<f32> {
    let uv = (vec2<f32>(p) + 0.5) * u.size.zw;
    return ray(vec2<f32>(uv.x * u.frame.x - u.frame.y, uv.y * 200.0)) * z;
}

// a pixel's noise that a 4 x 4 blur evens out
fn grain(p: vec2<i32>) -> f32 {
    return fract(52.9829189 * fract(dot(vec2<f32>(p), vec2<f32>(0.06711056, 0.00583715))));
}

// at half size: the light the air sends to the eye (the lamps' glow, the
// sun's shafts between what shades it), and w: how open the corners are
@fragment
fn fs_air(i: SOut) -> @location(0) vec4<f32> {
    let hp = vec2<i32>(i.clip.xy);
    let p = hp * 2;
    let z = depth_at(p);
    let here = place_at(p, z);
    let noise = grain(hp);
    // the corners' shade: how much of the near space over the surface is
    // taken up, by 10 places about the pixel
    var open = 1.0;
    if (z < 9000.0 && u.air.z > 0.0) {
        let l = depth_at(p + vec2<i32>(-1, 0));
        let r = depth_at(p + vec2<i32>(1, 0));
        let t = depth_at(p + vec2<i32>(0, -1));
        let b = depth_at(p + vec2<i32>(0, 1));
        var ex: vec3<f32>;
        var ey: vec3<f32>;
        if (abs(l - z) < abs(r - z)) {
            ex = here - place_at(p + vec2<i32>(-1, 0), l);
        } else {
            ex = place_at(p + vec2<i32>(1, 0), r) - here;
        }
        if (abs(t - z) < abs(b - z)) {
            ey = here - place_at(p + vec2<i32>(0, -1), t);
        } else {
            ey = place_at(p + vec2<i32>(0, 1), b) - here;
        }
        var n = normalize(cross(ex, ey));
        if (dot(n, here) > 0.0) {
            n = -n;
        }
        let reach = 56.0;
        let rp = min(reach * u.proj.x / z * u.size.x / u.frame.x, 0.16 * u.size.y);
        if (rp > 2.0) {
            var sum = 0.0;
            for (var k = 0; k < 10; k++) {
                let a = (f32(k) + noise) * 2.39996 + noise * 6.2832;
                let rr = sqrt((f32(k) + 0.5) / 10.0) * rp;
                let q = p + vec2<i32>(vec2<f32>(cos(a), sin(a)) * rr);
                let v = (place_at(q, depth_at(q)) - here) / reach;
                let vv = dot(v, v);
                let f = max(1.0 - vv, 0.0);
                sum += f * f * max(dot(v, n) - 0.04 - 0.00002 * z, 0.0) / (vv + 0.02);
            }
            open = max(1.0 - sum * u.air.z * 0.1, 0.0);
            open = mix(open, 1.0, smoothstep(5000.0, 9000.0, z));
        }
    }
    let far = length(here);
    let dir = here / far;
    var glow = vec3<f32>(0.0);
    // (indoors nothing past the walls: the void seen through a crack is dark)
    if (u.air.x > 0.0 && !(z >= 1.0e6 && u.frame.z > 0.5)) {
        // a lamp's light over the ray, scattered: 1 / d^2 summed along it
        for (var k = 0u; k < u.nlights.x; k++) {
            let l = u.lights[k];
            let own_light = dot(l.xyz, l.xyz) < 3600.0;
            if (own_light) {
                continue;
            }
            let t0 = dot(l.xyz, dir);
            let off = length(l.xyz - dir * t0);
            if (off > l.w || t0 < -l.w) {
                continue;
            }
            let o = max(off, 7.0);
            let end = min(far, t0 + l.w);
            let sum = (atan((end - t0) / o) - atan(-t0 / o)) / o;
            let ease = 1.0 - smoothstep(0.35, 1.0, off / l.w);
            glow += vec3<f32>(1.0, 0.72, 0.42) * u.light_k[k / 4u][k % 4u] * max(sum, 0.0) * ease * u.air.x;
        }
    }
    if (u.air.y > 0.0 && u.sun.w > 0.0) {
        let end = min(far, 9000.0);
        let steps = 14;
        var sum = 0.0;
        for (var k = 0; k < steps; k++) {
            // (closer together near the eye)
            let f0 = f32(k) / f32(steps);
            let a = (f32(k) + noise) / f32(steps);
            let at = dir * end * a * a;
            let len = end * (2.0 * a) / f32(steps);
            let q = vec3<f32>(dot(at, u.sh_r.xyz), dot(at, u.sh_u.xyz), dot(at, u.sh_f.xyz));
            for (var m = 0; m < 3; m++) {
                let c = u.casc[m];
                let s = (q.xy - c.xy) * c.z;
                if (max(abs(s.x), abs(s.y)) < 0.98) {
                    sum += len * textureSampleCompareLevel(shadow_map, shadow_cmp, vec2<f32>(s.x * 0.5 + 0.5, 0.5 - s.y * 0.5), m, 0.5 + q.z * u.sh_f.w);
                    break;
                }
            }
        }
        let mu = dot(dir, u.sun.xyz);
        let phase = 0.12 + 0.45 * pow(max(mu, 0.0), 6.0) + 0.9 * pow(max(mu, 0.0), 40.0);
        glow += u.sun_tint.rgb * sum * phase * u.air.y * u.sun.w * u.light.y;
    }
    return vec4<f32>(glow, open);
}

// the half-size picture's grain evened out over 4 x 4, not across edges
@fragment
fn fs_blur(i: SOut) -> @location(0) vec4<f32> {
    let hp = vec2<i32>(i.clip.xy);
    let size = vec2<i32>(textureDimensions(ta));
    let z = depth_at(hp * 2);
    var acc = vec4<f32>(0.0);
    var sum = 0.0;
    for (var y = -2; y < 2; y++) {
        for (var x = -2; x < 2; x++) {
            let q = clamp(hp + vec2<i32>(x, y), vec2<i32>(0), size - 1);
            let w = exp(-abs(depth_at(q * 2) - z) / (0.02 * z + 2.0));
            acc += textureLoad(ta, q, 0) * w;
            sum += w;
        }
    }
    return acc / max(sum, 1e-4);
}

// the glow: the bright part at half size, then each size half the last
@fragment
fn fs_bright(i: SOut) -> @location(0) vec4<f32> {
    let e = 1.0 / vec2<f32>(textureDimensions(ta));
    var acc = vec3<f32>(0.0);
    var sum = 0.0;
    for (var k = 0; k < 4; k++) {
        let o = vec2<f32>(f32(k & 1) * 2.0 - 1.0, f32(k >> 1) * 2.0 - 1.0);
        let c = min(textureSampleLevel(ta, lin, i.uv + o * e, 0.0).rgb, vec3<f32>(8.0));
        // (a lone bright pixel weighed down: no sparkle)
        let w = 1.0 / (1.0 + luma(c));
        let m = max(c.r, max(c.g, c.b));
        acc += c * smoothstep(0.85, 1.6, m) * w;
        sum += w;
    }
    return vec4<f32>(acc / sum, 1.0);
}

@fragment
fn fs_down(i: SOut) -> @location(0) vec4<f32> {
    let e = 1.0 / vec2<f32>(textureDimensions(ta));
    var acc = textureSampleLevel(ta, lin, i.uv, 0.0).rgb * 4.0;
    for (var k = 0; k < 4; k++) {
        let o = vec2<f32>(f32(k & 1) * 2.0 - 1.0, f32(k >> 1) * 2.0 - 1.0);
        acc += textureSampleLevel(ta, lin, i.uv + o * e, 0.0).rgb;
    }
    return vec4<f32>(acc / 8.0, 1.0);
}

// and back up, each size added to the next (blended by the pipeline)
@fragment
fn fs_up(i: SOut) -> @location(0) vec4<f32> {
    let e = 1.0 / vec2<f32>(textureDimensions(ta));
    var acc = vec3<f32>(0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let w = f32((2 - abs(x)) * (2 - abs(y))) / 16.0;
            acc += textureSampleLevel(ta, lin, i.uv + vec2<f32>(f32(x), f32(y)) * e, 0.0).rgb * w;
        }
    }
    return vec4<f32>(acc, 1.0);
}

// all together (ta the world, tb the air, tc the glow): the bright end
// eased to white instead of cut, encoded, with a grain under one step of
// the screen's (no bands in the haze or the night)
@fragment
fn fs_final(i: SOut) -> @location(0) vec4<f32> {
    let p = vec2<i32>(i.clip.xy);
    var c = textureLoad(ta, p, 0).rgb;
    let z = depth_at(p);
    let hs = vec2<i32>(textureDimensions(tb));
    let g = (vec2<f32>(p) + 0.5) * 0.5 - 0.5;
    let b = vec2<i32>(floor(g));
    let f = fract(g);
    var air = vec4<f32>(0.0);
    var sum = 0.0;
    for (var k = 0; k < 4; k++) {
        let o = vec2<i32>(k & 1, k >> 1);
        let q = clamp(b + o, vec2<i32>(0), hs - 1);
        let w = (select(1.0 - f.x, f.x, o.x == 1) * select(1.0 - f.y, f.y, o.y == 1) + 0.01) * exp(-abs(depth_at(q * 2) - z) / (0.02 * z + 2.0)) + 1e-5;
        air += textureLoad(tb, q, 0) * w;
        sum += w;
    }
    air /= sum;
    if (u.misc.w > 0.5) {
        return vec4<f32>(vec3<f32>(air.a), 1.0);
    }
    // (what shines itself keeps its light in a corner)
    c *= mix(air.a, 1.0, smoothstep(0.7, 1.5, max(c.r, max(c.g, c.b))));
    c += air.rgb;
    c += textureSampleLevel(tc, lin, i.uv, 0.0).rgb * 0.22;
    let m = max(c.r, max(c.g, c.b));
    if (m > 0.75) {
        let to = 0.75 + 0.25 * (1.0 - exp(-(m - 0.75) / 0.25));
        c = mix(c * to / m, vec3<f32>(to), clamp((m - 1.2) * 0.08, 0.0, 0.6));
    }
    let n = ihash(p) - 0.5;
    return vec4<f32>(pow(c, vec3<f32>(1.0 / 2.2)) + n / 255.0, 1.0);
}

// the weather (cam.w: 4 rain, 5 snow) drawn over the world in layers, far
// to near: rain as thin slanted streaks, snow as drifting flakes
@fragment
fn fs_weather(i: SOut) -> @location(0) vec4<f32> {
    let t = u.zenith.w;
    var a = 0.0;
    if (u.cam.w < 4.5) {
        for (var k = 0; k < 4; k++) {
            let kf = f32(k);
            let wide = 0.9 + kf * 0.8;
            let tall = 16.0 + kf * 14.0;
            var x = (i.at.x + i.at.y * (0.05 + 0.015 * kf)) / wide;
            let col = floor(x);
            let hc = hash2(vec2<f32>(col, kf * 17.0 + 3.0));
            let y = i.at.y / tall - t * (5.5 + kf * 1.2 + hc.x) + hc.y * 40.0;
            let cell = floor(y);
            let h = hash2(vec2<f32>(col + kf * 57.0, cell));
            if (h.x > 0.72) {
                let fy = fract(y);
                let d = abs(fract(x) - 0.5) * wide * u.size.y / 200.0;
                let thin = 0.6 + kf * 0.35;
                let body = smoothstep(0.0, 0.7, fy) * (1.0 - smoothstep(0.93, 1.0, fy));
                a += (0.13 + kf * 0.05) * (0.5 + 0.5 * h.y) * body * (1.0 - smoothstep(thin, thin + 1.2, d));
            }
        }
        return vec4<f32>(vec3<f32>(0.78, 0.83, 0.9) * mix(0.35, 1.0, clamp(u.light.w, 0.0, 1.0)), clamp(a, 0.0, 0.6));
    }
    for (var k = 0; k < 5; k++) {
        let kf = f32(k);
        var sp = i.at / (3.5 + kf * 3.2);
        sp.y -= t * (1.5 + kf * 0.35);
        sp.x += sin(t * 0.6 + sp.y * 0.7 + kf * 1.7) * 0.35 + t * 0.15;
        let cell = floor(sp);
        let f = fract(sp);
        let h = hash2(cell + vec2<f32>(kf * 31.0, 7.0));
        if (h.x > 0.5) {
            let c = vec2<f32>(0.25 + 0.5 * h.y, 0.25 + 0.5 * fract(h.x * 7.3));
            let r = 0.07 + 0.07 * fract(h.y * 13.1);
            a += (0.55 + kf * 0.08) * smoothstep(r, r * 0.25, length(f - c));
        }
    }
    return vec4<f32>(vec3<f32>(0.95, 0.97, 1.0) * mix(0.4, 1.0, clamp(u.light.w, 0.0, 1.0)), clamp(a, 0.0, 0.9));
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
    return vec4<f32>(pow(palette(textureLoad(screen, p, 0).r), vec3<f32>(1.0 / 2.2)), 1.0);
}
