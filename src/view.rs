//! The Engine's 3D view: the routines the frame's view (10B11, frame.rs's
//! `camera`) and the area loaders reach by address, routed to their ports
//! so the Engine draws the world as the original does; and the world's
//! objects into XnGine's queues (82DF6), ported here.
//!
//! Routed (`route`): XnGine's picture path (picture.rs, texture.rs) -
//! 135D00 (a record, loaded from TEXTURE.nnn if need be), 135DE4 (its
//! header), 135E39 (drop every picture), 135E90 (clear the use counts);
//! disk.c's path resolver 6D13E XnGine's loaders call through [1A4A04];
//! the view's set-up - 12A4F0 (the S-buffer emptied), 136AB4 (the light
//! slots), 137000 (a heading matrix), 137725 (the view's scale); 82DF6;
//! the frame 12A870 (render.rs, with its queues and drawers); the ground
//! 13E600 (terrain.rs); the outdoor world maps C2D81, C2FF5, C2E05 and
//! C3A60 (xnworld.rs).
//!
//! **82DF6** (the objects, every frame the view is drawn): [1A949C] the
//! climate's byte from 195E2A, [1A949D] (the redraw flag) cleared, the
//! deletion and hit counts cleared; the pending object at 1961AE when
//! set; unless [1940DB] bit 0 the camera's own light (136AD8 at the
//! camera, 3Ch up: 10h, 80h, 0; or 86149 when the player's +89h bit 10h);
//! then the objects about the camera through 830C7: in a dungeon the
//! cells 7E815 walks, else the town cells (7EB0B) in the open or the
//! parent's children (8E4A8); then each object under the world (but
//! kind 26h, in a dungeon 2Fh) and, unless its +15h bit 0, its children;
//! outdoors 34EC1; last the queued hits (7D7BA) and deletions (7D723).
//!
//! **830C7** (one object; EAX 1 while [1A949D] is set, else 0), by kind:
//! - 2: record 3E6h number 0: a model (8523E) at 1A945E placed and
//!   headed by 73B3E/73ADF and queued (1401D4); else as 21h;
//! - 6, 20h: its model (8523E, +47h) at its position, headed (C7F14 from
//!   its +1/+3+24h/+5 and the record's; C7F98 when +23h isn't FFh; 3E6h
//!   through 73B3E/73ADF) and queued;
//! - 7: a light (136AD8): of its +1Bh, FFh when its parent is kind 4, else
//!   flickering by C5280 of x ^ z and [1343C0] / 28h;
//! - 8, 21h (and 22h with [1A5C25]), 2Ch: a flat (154D00) unless its
//!   picture is 0, FFFFh or 200 (kinds 21h/22h/2Ch: file 0D2h scaled
//!   3Fh); kind 8 only 0 and FFFFh;
//! - 9: in flight (+15h bit 2000h) a flat of its +17h picture (frame
//!   +1Dh & 7FFFh while it has frames, 5C6A2 first at 8000h);
//! - 12h: a creature (C013B its animation, then a flat of its frame, 1Eh
//!   lower when it flies above its floor);
//! - 2Ah: 7E1A7 (gone: 7D6EA) else a flat and 7E246;
//! - 2Bh, 38h: their model lists (8523E, 1401D4) and flat lists (with
//!   lights for file 0D2h; 38h's also 85DE4);
//! - 35h: a flat, animated by the BIOS clock past picture 4.
//!
//! The XnGine pieces: **1401E0** (a model's record into the object queue
//! 13F784 when its sphere is in view, keyed by distance), **154D20** (a
//! flat into the flats queue as a surface), **136AF0** (a light record at
//! [1368FD] when in view), **15CF18** (a sphere against the frustum),
//! **C5280** (value noise), **C7F14** (a model's heading: two heading
//! matrices multiplied, back to angles by C2173 with 1371D5's arcsine).
//!
//! Ported here too: 86149 (the player's light), 73ADF (record 3E6h's
//! heading, with xnvec.rs's angles C2068), 85DE4 (a town flat's sound),
//! 7E1A7/7E246 (kind 2Ah's frames), 99A37 (the moving doors); C013B is
//! xnanim.rs, 7D6EA money.rs; 5C6A2 (an area spell) is routed to
//! missile.rs. Through `ViewHooks`' `call` by address, unported: 73B3E
//! (record 3E6h's flight), the sounds 69938/699D8, 5ABE6 (a queued hit).

use crate::machine::Machine;
use crate::model::{self, ModelHooks};
use crate::picture::{self, PictureHooks};
use crate::texture::{self, TexHooks};

/// What the view's ports reach outside themselves: `PictureHooks::call`
/// answers the routines still reached by address.
pub trait ViewHooks: PictureHooks + TexHooks + ModelHooks + crate::xninit::XnHooks {}

impl<T: PictureHooks + TexHooks + ModelHooks + crate::xninit::XnHooks> ViewHooks for T {}

/// `addr` called with `args` (EAX, EDX, EBX, ECX, then the stack), when it
/// is one this module routes: Some(EAX). None: not routed here. A port that
/// stops (the game ended, a fault) answers 0; the machine holds why.
pub fn route(m: &mut Machine, h: &mut impl ViewHooks, addr: u32, args: &[u32]) -> Option<u32> {
    let a = |i: usize| args.get(i).copied().unwrap_or(0);
    Some(match addr {
        0x13_5D00 => picture::fetch(m, h, a(0), a(1), a(2)).unwrap_or(0),
        0x13_5DE4 => picture::header(m, h, a(0), a(1), a(2)).unwrap_or(0),
        0x6_D13E => crate::disk::path(m, a(0)).unwrap_or(0),
        0x13_5E39 => {
            texture::reset(m, h);
            0
        }
        0x13_5E90 => {
            texture::clear_uses(m);
            0
        }
        // 15C2F0: the pixel routines' pool emptied (texture::reset's call)
        0x15_C2F0 => {
            m.w32(crate::pixcomp::COUNT, 0);
            0
        }
        0xC_E808 => model_bottom(m, a(0)),
        // C013B: a creature's animation a frame (xnanim.rs)
        0xC_013B => {
            crate::xnanim::step(m, a(0));
            0
        }
        0x7_D6EA => {
            crate::money::queue_delete(m, a(0));
            0
        }
        0x7_E1A7 => played(m, h, a(0), a(2)),
        0x7_3ADF => {
            own_heading(m, a(0));
            0
        }
        0x8_5DE4 => {
            block_sound(m, h, a(0), a(1), a(2), a(3), a(4));
            0
        }
        // 5C6A2: an area spell goes off (missile.rs; 830C7's kind 9)
        0x5_C6A2 => {
            let _ = crate::missile::area(m, &mut Hits(h), a(0));
            0
        }
        0x9_9A37 => {
            doors(m, h);
            0
        }
        0x8_6149 => {
            player_light(m);
            0
        }
        // 12F79C: the water's surface over the frame (water.rs)
        0x12_F79C => {
            crate::water::surface(m);
            0
        }
        0x7_E246 => {
            advance(m, h, a(0), a(2));
            0
        }
        // C7F07(a, b, c, rec): a model's own headings, words at +2/+4/+6
        0xC_7F07 => {
            m.w16(a(3).wrapping_add(2), a(0) as u16);
            m.w16(a(3).wrapping_add(4), a(1) as u16);
            m.w16(a(3).wrapping_add(6), a(2) as u16);
            a(0)
        }
        // XnGine's outdoor world maps (xnworld.rs)
        0xC_2D81 => crate::xnworld::cell(m, a(0), a(1)),
        0xC_2FF5 => {
            crate::xnworld::set_camera(h, m);
            0
        }
        0xC_2E05 => {
            crate::xnworld::scroll(h, m);
            0
        }
        0xC_3A60 => {
            crate::xnworld::tile_quarter(m, a(0));
            0
        }
        // 14B45B(x, z): the ground's height under a point (collide.rs)
        0x14_B45B => crate::collide::height(m, a(0), a(1)),
        // C3FCB: the heights' bit 7 again (enter.rs's 88732 after it
        // levels a location's ground)
        0xC_3FCB => {
            crate::xnworld::diagonals(m);
            0
        }
        0x12_A4F0 => {
            crate::render::reset_spans(m);
            0
        }
        0x13_6AB4 => {
            crate::xninit::shader_slots(m);
            0
        }
        0x13_7000 => {
            crate::objpass::heading_matrix(m, a(0), a(1), a(2), a(3));
            0
        }
        0x13_7725 => {
            crate::flats::scale_view(m, a(0), a(1));
            0
        }
        0x8_2DF6 => {
            let _ = objects(m, h);
            0
        }
        0x12_A870 => crate::render::draw(m, &mut Draw(h), a(0)).unwrap_or(0),
        0x13_E600 => {
            let _ = crate::terrain::pass(m, &mut Draw(h));
            0
        }
        _ => return None,
    })
}

/// CE808: the largest y of the model's vertices ([+4] of them, 0Ch each
/// from +[+30h]; y grows downwards: its bottom), from -100000; a count
/// of 0 runs on until a read faults.
pub fn model_bottom(m: &mut Machine, model: u32) -> u32 {
    let mut n = m.r32(model.wrapping_add(4));
    let mut v = model.wrapping_add(m.r32(model.wrapping_add(0x30)));
    let mut top = 0xFFFE_7960u32;
    loop {
        let y = m.r32(v.wrapping_add(4));
        if m.faulted() {
            return top;
        }
        if (top as i32) <= (y as i32) {
            top = y;
        }
        v = v.wrapping_add(0xC);
        n = n.wrapping_sub(1);
        if n == 0 {
            return top;
        }
    }
}

/// The frame's and the ground's hooks on a `ViewHooks`: 135D00 for real,
/// anything else by address.
struct Draw<'a, H>(&'a mut H);

impl<H: ViewHooks> crate::render::RenderHooks for Draw<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        PictureHooks::call(self.0, m, addr, args)
    }
    fn picture(&mut self, m: &mut Machine, file: u32, index: u32, frame: u32) -> Option<u32> {
        match picture::fetch(m, self.0, file, index, frame)? {
            0 => None,
            r => Some(r),
        }
    }
}

impl<H: ViewHooks> crate::terrain::TerrainHooks for Draw<'_, H> {
    fn picture(&mut self, m: &mut Machine, file: u32, index: u32) -> (u32, bool) {
        match picture::fetch(m, self.0, file, index, 0xFFFF_FFFF) {
            Some(r) if r != 0 => (r, false),
            Some(r) => (r, true),
            None => (0, true),
        }
    }
}

// ---- XnGine's queues and tests (registers as the original passes them) ----

/// XnGine's camera (x, y, z) the queues measure from.
const CAMERA: u32 = 0xC_23C4;
/// The view matrix 13749E turns positions by for the queues.
const VIEW: u32 = 0x13_6E24;
/// The near and far planes, the frustum's x and y slopes and the four
/// side planes' normals.
const NEAR: u32 = 0xC_EA20;
const FAR: u32 = 0xC_EA24;
const SCALE_X: u32 = 0xC_EA7C;
const SCALE_Y: u32 = 0xC_EA84;
/// 15CF18's view-space centre: x and y scaled (the high dwords), z.
const SPHERE: u32 = 0x12_0288;
/// The outcode 15CF18 keeps (in XnGine's code segment).
const OUTCODE: u32 = 0x15_8211;
/// The object queue: its count and its end.
const OBJECTS: u32 = 0x13_F76C;
const OBJECTS_END: u32 = 0x13_F780;
/// The flats queue's count (flats.rs's ON) and end, the surface pool.
const FLATS: u32 = crate::flats::ON;
const FLATS_END: u32 = crate::flats::END;
const SURFACES: u32 = 0xC_EA64;
/// The light records: the next, and the count.
const LIGHT: u32 = 0x13_68FD;
const LIGHTS: u32 = 0x13_690D;

fn imul(a: u32, b: u32) -> (u32, u32) {
    let p = (a as i32 as i64).wrapping_mul(b as i32 as i64) as u64;
    (p as u32, (p >> 32) as u32)
}

fn s(v: u32) -> i32 {
    v as i32
}

/// A position less the camera's, times 256.
fn relative(m: &Machine, x: u32, y: u32, z: u32) -> (u32, u32, u32) {
    (
        x.wrapping_sub(m.r32(CAMERA)) << 8,
        y.wrapping_sub(m.r32(CAMERA + 4)) << 8,
        z.wrapping_sub(m.r32(CAMERA + 8)) << 8,
    )
}

/// 15D03C / 15D05C: a side plane (normal `a`, `b`) against the sphere's
/// scaled `c` (x or y) and z: (EAX, whether the sphere is wholly outside
/// - the `jle` after `add edx, edi`).
fn side(m: &Machine, a: u32, b: u32, c: u32, r: u32) -> (u32, bool) {
    let (l1, h1) = imul(a, c);
    let t = (l1 >> 16) | (h1 << 16);
    let (l2, h2) = imul(b, m.r32(SPHERE + 8));
    let mut d = ((h2 << 16) | (l2 >> 16)).wrapping_add(t);
    if s(d) >= 0 {
        d = d.wrapping_neg();
    }
    (l2, s(d) as i64 + s(r) as i64 <= 0)
}

/// 15CF18: the sphere of radius `r` about (x, y, z) (relative to the
/// camera, times 256) against the view: (EAX as it leaves, the carry -
/// wholly outside one plane).
pub fn sphere(m: &mut Machine, x: u32, y: u32, z: u32, r: u32) -> (u32, bool) {
    let (eax, edx, ebx) = crate::poly::transform(m, x, y, z, VIEW);
    let mut cl: u8 = 0x3F;
    if s(ebx) >= s(m.r32(NEAR)) {
        cl ^= 0x10;
    }
    if s(ebx) <= s(m.r32(FAR)) {
        cl ^= 0x20;
    }
    if s(eax) <= s(ebx) {
        cl ^= 2;
    }
    if s(edx) <= s(ebx) {
        cl ^= 4;
    }
    let nz = ebx.wrapping_neg();
    if s(eax) >= s(nz) {
        cl ^= 1;
    }
    if s(edx) >= s(nz) {
        cl ^= 8;
    }
    let (_, hx) = imul(eax.wrapping_add(eax), m.r32(SCALE_X));
    m.w32(SPHERE, hx);
    let (mut eax, hy) = imul(edx.wrapping_add(edx), m.r32(SCALE_Y));
    m.w32(SPHERE + 4, hy);
    m.w32(SPHERE + 8, ebx);
    if cl == 0 {
        return (eax, false);
    }
    m.w8(OUTCODE, cl);
    let cl = m.r8(OUTCODE);
    if cl & 0x10 != 0 {
        eax = m.r32(NEAR).wrapping_sub(ebx).wrapping_sub(r);
        if s(eax) >= 0 {
            return (eax, true);
        }
    }
    if cl & 0x20 != 0 {
        let d = ebx.wrapping_sub(r);
        eax = d.wrapping_sub(m.r32(FAR));
        if s(d) >= s(m.r32(FAR)) {
            return (eax, true);
        }
    }
    let planes = [
        (1u8, m.r32(0xC_EA88), m.r32(0xC_EA8C), SPHERE),
        (2, m.r32(0xC_EA88).wrapping_neg(), m.r32(0xC_EA8C), SPHERE),
        (4, m.r32(0xC_EA90).wrapping_neg(), m.r32(0xC_EA94), SPHERE + 4),
        (8, m.r32(0xC_EA90), m.r32(0xC_EA94), SPHERE + 4),
    ];
    for (bit, a, b, c) in planes {
        if cl & bit != 0 {
            let (e, out) = side(m, a, b, m.r32(c), r);
            eax = e;
            if out {
                return (eax, true);
            }
        }
    }
    (eax, false)
}

/// 136AD8 / 136AF0: a light at (x, y, z) of `count` (ECX, at most 20h) and
/// strength `level` (at most 200h), kind `kind` (8: kept without a test)
/// into the record at [1368FD] while fewer than 20h are kept and its
/// sphere is in view. Returns EAX as it leaves.
pub fn light(m: &mut Machine, x: u32, y: u32, z: u32, count: u32, level: u32, kind: u32) -> u32 {
    if s(count) <= 0 {
        return x;
    }
    m.w32(LIGHTS, m.r32(LIGHTS).wrapping_add(1));
    if m.r32(LIGHTS) >= 0x20 {
        return x;
    }
    let rec = m.r32(LIGHT);
    let count = if s(count) > 0x20 { 0x20 } else { count };
    m.w32(rec + 0x18, kind);
    m.w32(rec + 0xC, count);
    m.w32(rec, x);
    m.w32(rec + 4, y);
    m.w32(rec + 8, z);
    if kind == 8 {
        m.w32(LIGHT, rec.wrapping_add(0x1D));
        return x;
    }
    let level = if s(level) > 0x200 { 0x200 } else { level };
    let half = count >> 1;
    m.w32(rec + 0x10, half.wrapping_mul(level));
    m.w32(rec + 0x14, level.wrapping_mul(level).wrapping_mul(half));
    let (rx, ry, rz) = relative(m, x, y, z);
    let r = m.r32(rec + 0x10) << 6;
    let (eax, out) = sphere(m, rx, ry, rz, r);
    if out {
        m.w32(LIGHTS, m.r32(LIGHTS).wrapping_sub(1));
        return eax;
    }
    m.w32(LIGHT, rec.wrapping_add(0x1D));
    eax
}

/// 1401D4 / 1401E0: the model record at `rec` (+0 the model, +20h.. its
/// position; `tag` into +38h) into the object queue when its sphere (the
/// model's +0Ch) is in view and fewer than C8h are queued, keyed by its
/// distance less its radius (0 behind the camera).
pub fn queue_model(m: &mut Machine, rec: u32, tag: u8) {
    m.w8(rec + 0x38, tag);
    m.w8(rec + 0x39, 0);
    let (x, y, z) = relative(m, m.r32(rec + 0x20), m.r32(rec + 0x24), m.r32(rec + 0x28));
    m.w32(rec + 0x14, x);
    m.w32(rec + 0x18, y);
    m.w32(rec + 0x1C, z);
    let r = m.r32(m.r32(rec).wrapping_add(0xC));
    if sphere(m, x, y, z, r).1 {
        return;
    }
    m.w32(OBJECTS, m.r32(OBJECTS).wrapping_add(1));
    if m.r32(OBJECTS) >= 0xC8 {
        return;
    }
    let at = m.r32(OBJECTS_END);
    let z = m.r32(SPHERE + 8);
    let mut d = 0;
    if s(z) >= 0 {
        let sq = |v: u32| {
            let v = (s(v) >> 8) as u32;
            v.wrapping_mul(v)
        };
        let sum = sq(m.r32(SPHERE)).wrapping_add(sq(m.r32(SPHERE + 4))).wrapping_add(sq(z));
        d = crate::flatdraw::sqrt(m, sum).wrapping_sub((s(r) >> 8) as u32);
        if s(d) < 0 {
            d = 0;
        }
    }
    m.w32(OBJECTS_END, at.wrapping_add(8));
    m.w32(at + 4, rec);
    m.w32(at, d);
}

/// 154D00 / 154D20: a flat at (x, y, z), picture `pic`, frame `frame`,
/// kind `kind`, scale `scale` into the flats queue as a surface while its
/// depth is in (0, far) and the queue holds fewer than 201h. EAX: the
/// surface, or `scale` where it isn't queued.
#[allow(clippy::too_many_arguments)]
pub fn queue_flat(m: &mut Machine, x: u32, y: u32, z: u32, pic: u32, frame: u32, kind: u32, scale: u32) -> u32 {
    queue_flat_ebx(m, x, y, z, pic, frame, kind, scale).0
}

/// 154D00 with the EBX it leaves: the view depth, negated when queued.
#[allow(clippy::too_many_arguments)]
pub fn queue_flat_ebx(m: &mut Machine, x: u32, y: u32, z: u32, pic: u32, frame: u32, kind: u32, scale: u32) -> (u32, u32) {
    let (rx, ry, rz) = relative(m, x, y, z);
    let (tx, ty, tz) = crate::poly::transform(m, rx, ry, rz, VIEW);
    if s(tz) <= 0 || s(tz) >= s(m.r32(FAR)) {
        return (scale, tz);
    }
    m.w32(FLATS, m.r32(FLATS).wrapping_add(1));
    if s(m.r32(FLATS)) > 0x200 {
        return (scale, tz);
    }
    let surf = m.r32(SURFACES);
    m.w32(SURFACES, surf.wrapping_add(0x64));
    m.w32(surf, pic);
    m.w32(surf + 0x4C, frame);
    m.w32(surf + 0x14, kind);
    m.w32(surf + 0x50, tx);
    m.w32(surf + 0x54, ty);
    m.w32(surf + 0x58, tz);
    m.w32(surf + 4, 0);
    let q = m.r32(FLATS_END);
    m.w32(FLATS_END, q.wrapping_add(8));
    m.w32(q + 4, surf);
    m.w32(q, tz.wrapping_neg());
    m.w32(surf + 0x44, scale);
    (surf, tz.wrapping_neg())
}

/// C5280: value noise at (a, b) (each 8.8 over the 256-entry table at
/// C4100, eased by C4D04's curve).
pub fn noise(m: &Machine, a: u32, b: u32) -> u32 {
    let t = |i: u32| m.r32(0xC_4100u32.wrapping_add(i.wrapping_mul(4)));
    let ease = |i: u32| m.r32(0xC_4D04u32.wrapping_add(i.wrapping_mul(4)));
    let (fa, fb) = (a & 0xFF, b & 0xFF);
    let a = a >> 8;
    let d = (b >> 8) & 0xFF;
    let w = ease(fa);
    let lerp = |i: u32| {
        let lo = t(i);
        ((t(i + 1).wrapping_sub(lo).wrapping_mul(w) as i32) >> 8) as u32
    };
    let i = a.wrapping_add(t(d)) & 0xFF;
    let p = lerp(i).wrapping_add(t(i));
    let j = a.wrapping_add(t(d + 1)) & 0xFF;
    let q = lerp(j).wrapping_add(t(j));
    let e = ((q.wrapping_sub(p).wrapping_mul(ease(fb)) as i32) >> 8) as u32;
    e.wrapping_add(p)
}

/// 1371D5: the angle (11 bits) whose sine (the table at 150200, 2.30) is
/// nearest `v`, clamped to +-1/16: from the guess table 15DC00, walked
/// to where the sine passes `v`.
pub fn arcsine(m: &Machine, v: u32) -> u32 {
    let sine = |i: u32| m.r32(0x15_0200 + (i & 0x7FF) * 4);
    let v = s(v).clamp(s(0xF000_0000), 0x1000_0000) as u32;
    let i = (s(v.wrapping_add(0x4_0000)) >> 19).clamp(-0x200, 0x1FF);
    let g = m.r32(0x15_DC00u32.wrapping_add((i as u32).wrapping_mul(4))) & 0x7FF;
    if v == sine(g) {
        return g;
    }
    let (mut lo, mut hi, step) = if s(v) > s(sine(g)) { (g, (g + 1) & 0x7FF, 1u32) } else { ((g.wrapping_sub(1)) & 0x7FF, g, 0x7FF) };
    // `lo` is the one compared first (ESI), `hi` the other (EDI)
    loop {
        let a = sine(lo);
        if a == v {
            return lo;
        }
        let b = sine(hi).wrapping_sub(v);
        let a = a.wrapping_sub(v);
        if s(a ^ b) < 0 {
            let (aa, bb) = (s(a).wrapping_abs(), s(b).wrapping_abs());
            return if aa > bb { hi } else { lo };
        }
        lo = lo.wrapping_add(step) & 0x7FF;
        hi = hi.wrapping_add(step) & 0x7FF;
    }
}

/// C2173's division: `v` (4.28 in 2.30 units) over the cosine `c`, its
/// arcsine, mirrored to the other half when `sign` is negative. None
/// where |v| rounded is over |c|.
fn half_angle(m: &Machine, v: u32, c: u32, sign: u32) -> Option<u32> {
    let mut edx = (s(v) >> 4) as u32;
    let eax = v << 28;
    let (ebp, carry) = eax.overflowing_add(0x800_0000);
    edx = edx.wrapping_add(carry as u32);
    let mut r = (ebp >> 28) | (edx << 4);
    if s(r) < 0 {
        r = r.wrapping_neg();
    }
    if s(r) > s(c).wrapping_abs() {
        return None;
    }
    let q = crate::poly::idiv64(edx, eax, c);
    let mut a = arcsine(m, q);
    if s(sign) < 0 {
        let n = a.wrapping_neg();
        a = n.wrapping_add(0x400);
        if (s(n) as i64) + 0x400 < 0 {
            a = a.wrapping_add(0x800);
        }
    }
    Some(a)
}

/// C2173: the headings (pitch, yaw, roll) of the 3x3 matrix at `mat`;
/// None (the carry) when its cosine is 0 or a ratio is out of range.
pub fn angles(m: &Machine, mat: u32) -> Option<(u32, u32, u32)> {
    let pitch = arcsine(m, m.r32(mat + 0x1C));
    let c = m.r32(0x15_0A00 + pitch * 4);
    if c == 0 {
        return None;
    }
    let yaw = half_angle(m, m.r32(mat + 0x18), c, m.r32(mat + 0x20))?;
    let roll = half_angle(m, m.r32(mat + 4).wrapping_neg(), c, m.r32(mat + 0x10))?;
    Some((pitch, yaw, roll))
}

/// The scratch matrices C7F14 builds in.
const MAT_A: u32 = 0xC_5408;
const MAT_B: u32 = 0xC_542C;
const MAT_AB: u32 = 0xC_5450;
/// Or'ed into the model's own headings (3 for one model).
const HEADING_OR: u32 = 0xC_5404;

/// C7F14: the model record's headings (+20h..) from its own (+2, +4, +6,
/// each or [C5404]) turned by (a, b, c): the product of the two heading
/// matrices back to angles (C2173), or its own (signed) where that fails.
pub fn heading(m: &mut Machine, rec: u32, a: u32, b: u32, c: u32) {
    let o = m.r32(HEADING_OR);
    let own = |m: &Machine, k: u32| m.r16(rec + k) as u32 | o;
    let (h0, h1, h2) = (own(m, 2), own(m, 4), own(m, 6));
    crate::objpass::heading_matrix(m, h0, h1, h2, MAT_A);
    crate::objpass::heading_matrix(m, a, b, c, MAT_B);
    crate::objpass::multiply(m, MAT_A, MAT_B, MAT_AB);
    let (x, y, z) = match angles(m, MAT_AB) {
        Some(v) => v,
        None => {
            let sx = |k: u32| m.r16(rec + k) as i16 as i32 as u32;
            (sx(2), sx(4), sx(6))
        }
    };
    m.w32(rec + 0x20, x);
    m.w32(rec + 0x24, y);
    m.w32(rec + 0x28, z);
}

/// C7F98: the model record's headings (+20h..) its own, the second plus
/// `d`.
pub fn heading_plus(m: &mut Machine, rec: u32, d: u32) {
    let w = |m: &Machine, k: u32| m.r16(rec + k) as u32;
    let (x, y, z) = (w(m, 2), w(m, 4).wrapping_add(d), w(m, 6));
    m.w32(rec + 0x20, x);
    m.w32(rec + 0x24, y);
    m.w32(rec + 0x28, z);
}

// ---- 82DF6 and 830C7 ----

const AREA: u32 = 0x17_89FA;
const REDRAW: u32 = 0x1A_949D;
const CLIMATE: u32 = 0x1A_949C;
const PLAYER: u32 = 0x19_5BE0;
const CAMERA_OBJ: u32 = 0x19_5AA4;
const WORLD: u32 = 0x19_5AC4;
const FRAME_NO: u32 = 0x19_59AC;
/// XnGine's clock.
const CLOCK: u32 = 0x13_43C0;
/// Markers shown (the debug view).
const MARKERS: u32 = 0x1A_5C25;
/// The pending object 82DF6 shows first.
const PENDING: u32 = 0x19_61AE;
/// 830C7's own model record for record 3E6h.
const OWN_RECORD: u32 = 0x1A_945E;

fn sx16(m: &Machine, a: u32) -> u32 {
    m.r16(a) as i16 as i32 as u32
}

fn call(h: &mut impl ViewHooks, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
    PictureHooks::call(h, m, addr, args)
}

/// 8523E with the climate's variant ([19627B] x 4 + [1A949C]).
pub(crate) fn model_of(m: &mut Machine, h: &mut impl ViewHooks, a: u32, b: u32) -> u32 {
    let c = (m.r8(0x19_627B) as u32) * 4 + m.r8(CLIMATE) as u32;
    model::lookup_parts(m, h, a, b, c).unwrap_or(0)
}

/// File 0D2h's flats and lights are scaled 3Fh.
fn lit(pic: u32) -> u32 {
    if pic >> 7 == 0xD2 { 0x3F } else { 0 }
}

/// [1343C0] / 28h << 7: the flicker's second coordinate.
fn flicker(m: &Machine, o: u32) -> u32 {
    let t = (s(m.r32(CLOCK)) / 0x28) as u32;
    let n = noise(m, m.r32(o + 7) ^ m.r32(o + 0xF), t << 7);
    0x100u32.wrapping_sub((s(n) >> 3) as u32)
}

/// The kinds 21h/22h/2Ch flat (and kind 2's when not a model).
fn plain_flat(m: &mut Machine, o: u32) {
    m.w16(o + 1, m.r16(FRAME_NO));
    let pic = m.r16(o + 0x1B) as u32;
    if pic == 0 || pic == 0xFFFF || pic == 0xC8 {
        return;
    }
    let r = queue_flat(m, m.r32(o + 7), m.r32(o + 0xB), m.r32(o + 0xF), pic, 0xFFFF_FFFF, 4, (lit(pic) << 16) + 0x100);
    m.w32(o + 0x2F, r);
}

/// A model kind's (2 for record 3E6h, 6, 20h) record 3E6h: placed and
/// headed by 73B3E/73ADF; false where 73B3E refuses it.
pub(crate) fn own_model(m: &mut Machine, h: &mut impl ViewHooks, o: u32, rec: u32) -> bool {
    if call(h, m, 0x7_3B3E, &[o]) == 0 {
        return false;
    }
    own_heading(m, o);
    m.w32(rec + 0x2C, m.r16(o + 0x17) as u32);
    m.w32(rec + 0x30, sx16(m, o + 5));
    m.w32(rec + 0x34, 0);
    true
}

/// A list of models (+0 kind, +2 number, +4 the model; 42h each).
fn model_list(m: &mut Machine, h: &mut impl ViewHooks, mut at: u32, n: u32) {
    for _ in 0..n {
        let r = model_of(m, h, m.r16(at) as u32, m.r8(at + 2) as u32);
        m.w32(at + 4, r);
        if m.r32(at + 4) != 0 {
            queue_model(m, at + 4, 0);
        }
        at = at.wrapping_add(0x42);
    }
}

/// 830C7: one object (see the module doc). EAX. The caller's EBX is
/// taken as 0 (it reaches 135DE4's saved frame argument through 7E1A7).
pub fn object(m: &mut Machine, h: &mut impl ViewHooks, o: u32) -> u32 {
    object_ebx(m, h, o, 0)
}

/// 830C7 with the caller's EBX.
pub fn object_ebx(m: &mut Machine, h: &mut impl ViewHooks, o: u32, ebx: u32) -> u32 {
    if m.r8(REDRAW) != 0 {
        return 1;
    }
    if m.r16(o + 0x15) & 0x200 != 0 {
        return 0;
    }
    let kind = m.r8(o);
    if kind != 9 {
        m.w32(o + 0x2F, 0);
    }
    m.w32(HEADING_OR, 0);
    let (x, y, z) = (m.r32(o + 7), m.r32(o + 0xB), m.r32(o + 0xF));
    match kind {
        2 => {
            if m.r16(o + 0x1D) == 0x3E6 && m.r16(o + 0x1B) == 0 {
                let r = model_of(m, h, 0x3E6, 0);
                m.w32(OWN_RECORD, r);
                if r != 0 {
                    m.w32(OWN_RECORD + 0x20, x);
                    m.w32(OWN_RECORD + 0x24, y);
                    m.w32(OWN_RECORD + 0x28, z);
                    if own_model(m, h, o, OWN_RECORD) {
                        queue_model(m, OWN_RECORD, 0);
                    }
                    return 0;
                }
            }
            plain_flat(m, o);
        }
        6 | 0x20 => {
            if m.r16(o + 0x1D) == 0 {
                return 0;
            }
            let rec = o + 0x47;
            let r = model_of(m, h, m.r16(o + 0x1D) as u32, m.r16(o + 0x1B) as u32);
            m.w32(rec, r);
            if m.r32(rec) == 0 {
                return 0;
            }
            m.w32(rec + 0x20, x);
            m.w32(rec + 0x24, y);
            m.w32(rec + 0x28, z);
            if m.r16(o + 0x1D) == 0x3E6 {
                if !own_model(m, h, o, rec) {
                    return 0;
                }
            } else if m.r8(o + 0x23) != 0xFF {
                heading_plus(m, o + 0x53, sx16(m, o + 0x24));
            } else {
                if m.r16(o + 0x1D) == 0x262 && m.r16(o + 0x1B) == 0x20 {
                    m.w32(HEADING_OR, 3);
                }
                let b = sx16(m, o + 0x24).wrapping_add(sx16(m, o + 3));
                heading(m, o + 0x53, sx16(m, o + 1), b, sx16(m, o + 5));
            }
            queue_model(m, rec, 0);
        }
        7 => {
            let pic = m.r16(o + 0x1B) as u32;
            let r = if m.r8(m.r32(o + 0x43)) == 4 {
                light(m, x, y, z, pic, 0xFF, 0)
            } else {
                let f = flicker(m, o);
                let level = ((m.r16(o + 0x17) as u32).wrapping_mul(f) as i32 >> 8) as u32;
                light(m, x, y, z, pic, level, 0)
            };
            m.w32(o + 0x2F, r);
        }
        8 => {
            m.w16(o + 1, m.r16(FRAME_NO));
            let pic = m.r16(o + 0x1B) as u32;
            if pic != 0 && pic != 0xFFFF {
                let r = queue_flat(m, x, y, z, pic, 0xFFFF_FFFF, 4, 0x100);
                m.w32(o + 0x2F, r);
            }
        }
        9 => {
            if m.r16(o + 0x15) & 0x2000 == 0 {
                return 0;
            }
            let pic = m.r16(o + 0x17) as u32;
            if m.r16(o + 0x1D) & 0x8000 == 0 {
                queue_flat(m, x, y, z, pic, 0xFFFF_FFFF, 1, 0x100);
                return 0;
            }
            if m.r16(o + 0x1D) == 0x8000 {
                call(h, m, 0x5_C6A2, &[o]);
            }
            let hdr = picture::header(m, h, pic >> 7, pic & 0x7F, ebx).unwrap_or(0);
            let f = (m.r16(o + 0x1D) & 0x7FFF) as u32;
            if f >= m.r16(hdr + 0x14) as u32 {
                m.w16(o + 0x1D, 0x8FFF);
                return 0;
            }
            queue_flat(m, x, y, z, m.r16(o + 0x17) as u32, f, 1, 0x3F_0100);
            m.w16(o + 0x1D, m.r16(o + 0x1D).wrapping_add(1));
            let c = m.r32(o + 0x3F);
            m.w16(c + 0x17, m.r16(c + 0x17) >> 1);
        }
        0x12 => creature(m, h, o, ebx),
        0x21 | 0x2C => plain_flat(m, o),
        0x22 => {
            if m.r8(MARKERS) != 0 {
                plain_flat(m, o);
            }
        }
        0x2A => {
            if played(m, h, o, ebx) != 0 {
                crate::money::queue_delete(m, o);
                return 0;
            }
            let (r, bx) = queue_flat_ebx(m, x, y, z, m.r16(o + 0x1B) as u32, m.r16(o + 0x17) as u32, 1, 0x100);
            m.w32(o + 0x2F, r);
            // EBX as 154D00 leaves it
            advance(m, h, o, bx);
        }
        0x2B => {
            let models = m.r32(o + 0x4C);
            let flats = m.r32(o + 0x50);
            model_list(m, h, models, m.r8(o + 0x47) as u32);
            let mut f = flats;
            for _ in 0..m.r8(o + 0x48) as u32 {
                block_flat(m, o, f, false);
                f = f.wrapping_add(0x11);
            }
        }
        0x35 => {
            m.w16(o + 1, m.r16(FRAME_NO));
            let k = if m.r16(o + 0x15) & 0x4000 != 0 { 0x24 } else { 4 };
            let pic = m.r16(o + 0x1B) as u32;
            let frame = if pic & 0x7F < 5 { 0xFFFF_FFFF } else { (m.r32(0x46C) & 0x20) >> 5 };
            let r = queue_flat(m, x, y, z, pic, frame, k, 0x100);
            m.w32(o + 0x2F, r);
        }
        0x38 => {
            let n = m.r16(o + 0x1B) as u32;
            let models = o + 0x47;
            model_list(m, h, models, n);
            let mut f = models.wrapping_add(n.wrapping_mul(0x42));
            for _ in 0..m.r16(o + 0x17) as u32 {
                if block_flat(m, o, f, true) {
                    let pic = m.r16(f + 0xC) as u32;
                    block_sound(m, h, m.r32(f), m.r32(f + 4), m.r32(f + 8), pic >> 7, pic & 0x7F);
                }
                f = f.wrapping_add(0x11);
            }
        }
        _ => {}
    }
    0
}

/// 7E1A7/7E246's header: 135DE4 of the object's picture +1Bh, once more
/// after every picture is dropped (135E39) when it gives 0.
fn flat_header(m: &mut Machine, h: &mut impl ViewHooks, o: u32, ebx: u32) -> u32 {
    let pic = m.r16(o + 0x1B) as u32;
    let hdr = picture::header(m, h, pic >> 7, pic & 0x7F, ebx).unwrap_or(0);
    if hdr != 0 {
        return hdr;
    }
    texture::reset(m, h);
    let pic = m.r16(o + 0x1B) as u32;
    picture::header(m, h, pic >> 7, pic & 0x7F, ebx).unwrap_or(0)
}

/// 7E1A7: has kind 2Ah's animation played (its frame +17h at or past the
/// picture's frame count, header +14h)? 1 or 0.
pub fn played(m: &mut Machine, h: &mut impl ViewHooks, o: u32, ebx: u32) -> u32 {
    let hdr = flat_header(m, h, o, ebx);
    (m.r16(o + 0x17) >= m.r16(hdr + 0x14)) as u32
}

/// 7E246: kind 2Ah's next frame once its time has come: the ticks since
/// its last frame (+13h, [1343C0] / 20h), x 20h - out of 0..7D0h taken as
/// the picture's rate (header +16h) - at least that rate.
pub fn advance(m: &mut Machine, h: &mut impl ViewHooks, o: u32, ebx: u32) {
    let hdr = flat_header(m, h, o, ebx);
    let now = (m.r32(CLOCK) as i32) >> 5;
    let mut t = now.wrapping_sub(m.r16(o + 0x13) as i32).wrapping_shl(5);
    if !(0..=0x7D0).contains(&t) {
        t = m.r16(hdr + 0x16) as i32;
    }
    if (m.r16(hdr + 0x16) as i32) <= t {
        m.w16(o + 0x13, now as u16);
        m.w16(o + 0x17, m.r16(o + 0x17).wrapping_add(1));
    }
}

/// A block's flat (+0 x, +4 y, +8 z, +0Ch picture, +0Eh its light (2Bh:
/// count | level << 8) or, in a town's 38h, a word that must be 0, +10h
/// its height): file 0C7h only with markers shown; file 0D2h lit (2Bh: by
/// its +0Eh, 10h up; 38h: flickering by the object `o`'s place at 40h,
/// 3 x +10h up, unless [199808]). True when queued (38h then has 85DE4
/// called).
fn block_flat(m: &mut Machine, o: u32, f: u32, town: bool) -> bool {
    let pic = m.r16(f + 0xC) as u32;
    if pic == 0 || pic == 0xFFFF || (pic >> 7 == 0xC7 && m.r8(MARKERS) == 0) {
        return false;
    }
    if town && m.r16(f + 0xE) != 0 {
        return false;
    }
    let (x, y, z) = (m.r32(f), m.r32(f + 4), m.r32(f + 8));
    let mut scale = 0;
    if !town && pic >> 7 == 0xD2 {
        let w = m.r16(f + 0xE) as u32;
        light(m, x, y.wrapping_sub(0x10), z, w & 0xFF, w >> 8, 0);
        scale = 0x3F;
    } else if town && pic >> 7 == 0xD2 && m.r32(0x19_9808) == 0 {
        scale = (flicker(m, o).wrapping_mul(0xE1) as i32 >> 8) as u32;
        let up = (m.r8(f + 0x10) as u32).wrapping_mul(3);
        light(m, x, y.wrapping_sub(up), z, 0x40, scale, 0);
    }
    queue_flat(m, x, y, z, pic, 0xFFFF_FFFF, 4, (scale << 16) + 0x100);
    true
}

/// Kind 12h: a creature (+2C1h its animation, advanced by C013B; +47h its
/// creature record).
fn creature(m: &mut Machine, h: &mut impl ViewHooks, o: u32, ebx: u32) {
    m.w16(o + 1, m.r16(FRAME_NO));
    let anim = o + 0x2C1;
    crate::xnanim::step(m, anim);
    let f = (m.r8(anim + 0x16) as u16).wrapping_add(m.r8(anim + 0x15) as u16);
    m.w16(o + 0x1B, (m.r16(o + 0x1B) & 0xFF80) | f);
    let pic = m.r16(o + 0x1B) as u32;
    // EBX holds the picture word over the caller's high half (EDX's high
    // half, or'ed in too, taken as 0)
    let hdr = picture::header(m, h, pic >> 7, pic & 0x7F, (ebx & 0xFFFF_0000) | pic).unwrap_or(0);
    m.w16(anim + 0xC, m.r16(hdr + 0x16));
    let file = (m.r16(o + 0x1B) as u32) >> 7;
    let mut up = 0;
    if file == 0x118 || file == 0x119 {
        light(m, m.r32(o + 7), m.r32(o + 0xB), m.r32(o + 0xF), 0x1F, 0x100, 0);
        up = 0x40_0000;
    }
    let rec = o + 0x47;
    if m.r8(rec + 0x89) & 4 != 0 {
        return;
    }
    let k = m.r8(rec + 0x43) as u32;
    let flies = m.r16(0x18_487E + k * 0x1D) & 1 != 0 && k != 0x1D;
    let mut y = m.r32(o + 0xB);
    if flies && s(y.wrapping_sub(0x5A)) > s(m.r32(rec + 0x58)) {
        y = y.wrapping_sub(0x1E);
    }
    let kind = ((m.r16(anim + 0x10) as u32) >> 10) & 0x20 | 4;
    let r = queue_flat(m, m.r32(o + 7), y, m.r32(o + 0xF), m.r16(o + 0x1B) as u32, sx16(m, anim), kind, up + 0x100);
    m.w32(o + 0x2F, r);
}

/// The walker the cell walks use ([195CD0]: 8E357 or 8E4A8; any other by
/// address) over the objects from `first`.
fn walk_cell(m: &mut Machine, h: &mut impl ViewHooks, first: u32) {
    let walker = m.r32(crate::sweep::WALKER);
    let mut f = |m: &mut Machine, o: u32| object(m, h, o);
    match walker {
        0x8_E357 => crate::object::pre_order(m, first, &mut f),
        0x8_E4A8 => crate::object::pre_order_open(m, first, &mut f),
        a => {
            call(h, m, a, &[first, 0x8_30C7]);
        }
    }
}

/// 82DF6: the objects into the queues (see the module doc). None where
/// the original faults.
pub fn objects(m: &mut Machine, h: &mut impl ViewHooks) -> Option<()> {
    m.guard(|m| objects_(m, h))?
}

fn objects_(m: &mut Machine, h: &mut impl ViewHooks) -> Option<()> {
    let k = crate::map::climate_kind(m);
    m.w8(CLIMATE, m.r8(0x19_5E2A + k));
    m.w8(REDRAW, 0);
    m.w32(0x19_5D68, 0);
    m.w32(0x19_5D5C, 0);
    if m.r8(PENDING) != 0 {
        object(m, h, PENDING);
    }
    let dungeon = m.r8(AREA) >= 3;
    if m.r8(0x19_40DB) & 1 == 0 {
        if m.r8(m.r32(PLAYER) + 0x89) & 0x10 != 0 {
            player_light(m);
        } else {
            let c = m.r32(CAMERA_OBJ);
            light(m, m.r32(c + 7), m.r32(c + 0xB).wrapping_sub(0x3C), m.r32(c + 0xF), 0x10, 0x80, 0);
        }
    }
    let cam = m.r32(CAMERA_OBJ);
    if dungeon {
        crate::sweep::dungeon_cells_by(m, cam, &mut |m, at| {
            let first = m.r32(m.r32(at) + 0x3F);
            walk_cell(m, h, first);
        });
    } else if m.r8(m.r32(cam + 0x43)) == 1 {
        crate::sweep::town_cells_by(m, cam, &mut |m, at| {
            let first = m.r32(m.r32(at) + 0x3F);
            walk_cell(m, h, first);
        });
    } else {
        let first = m.r32(m.r32(cam + 0x43) + 0x3F);
        crate::object::pre_order_open(m, first, &mut |m, o| object(m, h, o));
    }
    let skip = if dungeon { 0x2F } else { 0x26 };
    let mut c = m.r32(m.r32(WORLD) + 0x3F);
    while c != 0 {
        if m.faulted() {
            return None;
        }
        let next = m.r32(c + 0x37);
        let child = m.r32(c + 0x3F);
        let flags = m.r16(c + 0x15);
        if m.r8(c) != skip {
            object(m, h, c);
            if flags & 1 == 0 {
                crate::object::pre_order_open(m, child, &mut |m, o| object(m, h, o));
            }
        }
        c = next;
    }
    if !dungeon && m.r8(AREA) == 1 {
        sun(m);
    }
    crate::missile::cast_queued(m, &mut Hits(h))?;
    crate::keep::deferred(m)?;
    if m.faulted() {
        return None;
    }
    Some(())
}

/// 73ADF: record 3E6h's heading from its flight direction (+8Eh, three
/// dwords, copied through the checked memcpy A1023): C2068's angles, the
/// pitch & 7FFh to +17h and the yaw to +5.
pub fn own_heading(m: &mut Machine, o: u32) {
    // the copy goes to 73ADF's stack frame: here onto itself (the same
    // bytes; the memory checker's bookkeeping as the original's)
    let v = o.wrapping_add(0x8E);
    crate::cstring::memcpy_at(m, v, v, 0xC, 0x17_615C, 0x1AA, 0xC);
    let (pitch, yaw) = crate::xnvec::angles(m, m.r32(v), m.r32(v + 4), m.r32(v + 8));
    m.w16(o + 0x17, (pitch & 0x7FF) as u16);
    m.w16(o + 5, (yaw & 0x7FF) as u16);
}

/// 99A37: the moving doors (attack.rs's list at 1AA604, 10h slots): each
/// one not yet held open (+2Eh bit 80h clear) that the camera stands in
/// (99B86) starts again from now (+2Bh = [46Ch] | C0000000h). Its swing
/// is (ticks since +2Bh's low 30 bits) x 16h & 7FFh; at 200h or past it
/// is done - 200h, its slot emptied, +2Eh bit 40h cleared and, unless
/// held open, the door's sound (69938: 169h in a town, area 2, else 1Ah,
/// at it, 64h). The angle +24h is the swing, or 200h less it while the
/// door isn't held open.
pub fn doors(m: &mut Machine, h: &mut impl ViewHooks) {
    for i in 0..0x10 {
        let slot = crate::attack::MOVING + 4 * i;
        let d = m.r32(slot);
        if d == 0 {
            continue;
        }
        if m.r8(d + 0x2E) & 0x80 == 0 && in_door(m, d) {
            m.w32(d + 0x2B, m.r32(0x46C) | 0xC000_0000);
        }
        let t = m.r32(0x46C).wrapping_sub(m.r32(d + 0x2B) & 0x3FFF_FFFF).wrapping_mul(0x16) & 0x7FF;
        let mut t = t as i32;
        if t >= 0x200 {
            t = 0x200;
            m.w32(slot, 0);
            m.w8(d + 0x2E, m.r8(d + 0x2E) & 0xBF);
            if m.r8(d + 0x2E) & 0x80 == 0 {
                let id = if m.r8(AREA) == 2 { 0x169 } else { 0x1A };
                call(h, m, 0x6_9938, &[id, d, 0x64]);
            }
        }
        if m.r8(d + 0x2E) & 0x80 == 0 {
            t = 0x200 - t;
        }
        m.w16(d + 0x24, t as u16);
    }
}

/// 99B86: does the camera (its place kept at 187B6Eh) stand in door `d`'s
/// model (+47h; 14AA92 mode 0 gives neither 0 nor -1)?
fn in_door(m: &mut Machine, d: u32) -> bool {
    let c = m.r32(CAMERA_OBJ);
    m.w32(0x18_7B6E, m.r32(c + 7));
    m.w32(0x18_7B72, m.r32(c + 0xB));
    m.w32(0x18_7B76, m.r32(c + 0xF));
    let r = d.wrapping_add(0x47);
    if m.r32(r) == 0 {
        return false;
    }
    let v = crate::modeltest::sphere(m, r, 0x18_7B6E, 0).unwrap_or(0);
    v != 0 && v != 0xFFFF_FFFF
}

/// 85DE4: a town flat of file C9h now and then (rand() at most 64h)
/// sounds when it is within 300h of the camera (C7FD9): by its record 0-1
/// sound 16Fh, 3-4 173h, 5-6 172h, 7-8 171h, 9-0Ah 170h (699D8 at it,
/// volume 64h); 2 and past 0Ah none.
pub fn block_sound(m: &mut Machine, h: &mut impl ViewHooks, x: u32, y: u32, z: u32, file: u32, rec: u32) {
    if file != 0xC9 || crate::random::rand(m) as i32 > 0x64 {
        return;
    }
    let c = m.r32(CAMERA_OBJ);
    if crate::attack::across(x, z, m.r32(c + 7), m.r32(c + 0xF)) as i32 > 0x300 {
        return;
    }
    let id = match rec {
        0..=1 => 0x16F,
        3..=4 => 0x173,
        5..=6 => 0x172,
        7..=8 => 0x171,
        9..=0xA => 0x170,
        _ => return,
    };
    call(h, m, 0x6_99D8, &[id, x, y, z, 0x64]);
}

/// 86149: the player's own light (player +89h bit 10h): ticks
/// [1343C0] / 28h x 40h, noise of the camera's x ^ z (twice), x + z and
/// x - z at them, each >> 3; a light of 32h at strength (100h - the
/// first) x C0h >> 8, and the flat 6903h (frame -1, kind 1, 190h), both
/// C0h along the camera's heading +3 plus [1959BC], 32h up, moved by the
/// other three noises less 10h.
pub fn player_light(m: &mut Machine) {
    let t = ((s(m.r32(CLOCK)) / 0x28) as u32).wrapping_shl(6);
    let c = m.r32(CAMERA_OBJ);
    let (x, y, z) = (m.r32(c + 7), m.r32(c + 0xB), m.r32(c + 0xF));
    let n = |m: &Machine, a: u32| (s(noise(m, a, t)) >> 3) as u32;
    let a = 0x100u32.wrapping_sub(n(m, x ^ z));
    let level = (s(a.wrapping_mul(0xC0)) >> 8) as u32;
    let dx = n(m, x ^ z);
    let dy = n(m, x.wrapping_add(z));
    let dz = n(m, x.wrapping_sub(z));
    let turn = (sx16(m, c + 3).wrapping_add(m.r32(0x19_59BC))) & 0x7FF;
    let (px, pz) = crate::ai::polar(m, turn, 0xC0);
    let lx = x.wrapping_add(px).wrapping_add(dx.wrapping_sub(0x10));
    let ly = y.wrapping_sub(0x32).wrapping_add(dy.wrapping_sub(0x10));
    let lz = z.wrapping_add(pz).wrapping_add(dz.wrapping_sub(0x10));
    light(m, lx, ly, lz, 0x32, level, 0);
    queue_flat(m, lx, ly, lz, 0x6903, 0xFFFF_FFFF, 1, 0x190);
}

/// 34EC1: outdoors, the sun: while its count [19857C] is set, a kind-8
/// light of that count along the camera's place plus the sun's offset
/// [1985C8].. made a unit vector (14BDDD), x and z negated.
pub fn sun(m: &mut Machine) {
    let count = m.r32(0x19_857C);
    if count == 0 {
        return;
    }
    let c = m.r32(CAMERA_OBJ);
    let x = m.r32(c + 7).wrapping_add(m.r32(0x19_85C8));
    let y = m.r32(c + 0xB).wrapping_add(m.r32(0x19_85CC));
    let z = m.r32(c + 0xF).wrapping_add(m.r32(0x19_85D0));
    let (x, y, z) = crate::collide::unit(x, y, z);
    light(m, x.wrapping_neg(), y, z.wrapping_neg(), count, 0, 8);
}

/// 7D7BA's caster on a `ViewHooks`.
struct Hits<'a, H>(&'a mut H);

impl<H: ViewHooks> crate::missile::MissileHooks for Hits<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        PictureHooks::call(self.0, m, addr, args)
    }
}
