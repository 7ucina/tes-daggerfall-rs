//! XnGine's polygon pass: a model's polygons into the S-buffer (renderer
//! phase 4; src/spans.rs has the edge walker and the span insert they end
//! in, src/render.rs the span back end).
//!
//! - **1403AF**, the polygon loop of one queued model (ESI the model): the
//!   per-vertex "done" flags cleared (140A28: an unrolled run of byte
//!   stores at D4AC0 + 12 x i, cut short by a `ret` patched in after the
//!   model's vertex count), then per polygon (+3Ch the polygon list, +34h
//!   one 12-byte normal each, +8 the count) the backface test (the normal
//!   times the view-space eye direction plus the polygon's +14h, kept if
//!   negative), 1404FA for its vertices, the depth gradient from the
//!   normal (into the surface's +58h/+5Ch and [15B980]), 158420 to spans,
//!   and, if spans were made, the surface at [CEA64]: +0 the polygon, +4
//!   the object, +18h.. its first vertex's view-space position, +40h the
//!   texture record (135D00, a hook), +3Ch the first drawer from the table
//!   at 12A009 by the record's +10h.
//! - **1404FA**: each vertex of a polygon not yet done this model -
//!   model-space position (+30h the vertex array) plus the object's
//!   translation, through the view matrix (13749E) into CEAC0.. (12 bytes
//!   a vertex, by the vertex's offset), the outcode against the view
//!   frustum into D4AC2.., and, when inside, its projection into D1AC0..
//!   (x in 1/32 pixel, row, 1/z). Returns the AND and OR of the polygon's
//!   outcodes in BL and BH.
//! - **158420**'s projecting branch (BH not 0: some vertex outside): the
//!   view-space vertices copied into the ring 158EA0 (16 bytes: x, y, z,
//!   outcode), clipped (158678: one pass of 1587D4 per plane the polygon
//!   crosses - near 10h, far 20h, then x = -z (1), y = z (4), x = z (2),
//!   y = -z (8) - each new vertex made by the plane's routine, the rings
//!   158EA0/1590A0 swapped after each pass), projected as 1404FA does, and
//!   walked (spans.rs) through the static lists 159294 or 1592FC by ring.
//!   The projected branch is spans::polygon.
//! - **15810E**, the queue sort (a recursive Hoare quicksort of 8-byte
//!   entries by their signed first dword, the middle entry's key as the
//!   pivot), and **12A7D0**, the queue's walk: sort, then each queued
//!   object through 140284 (a hook here) until one sets the carry.
//!
//! The routines keep their per-model and per-object values in their own
//! instructions' immediates (the vertex array base 14051C.., the object's
//! translation 14052D.., the matrix 14053E, the eye direction 14040B..,
//! the gradient factors 140446.., the object 140497, the normals' end
//! 1404EB; the projection's scale and centre 1405B4.. and 1584AD.., set by
//! the view's set-up), so here as there they are memory.
//!
//! Divisions follow the game's divide-error handler: a zero divisor or a
//! quotient that doesn't fit gives EAX = EDX = 0. All register-level
//! transliterations: each compare in its signed or unsigned form, each
//! store in the original's order.

use crate::machine::Machine;
use crate::spans;

/// The view's near and far depths (the frustum's z planes).
pub const NEAR: u32 = 0xC_EA20;
pub const FAR: u32 = 0xC_EA24;
/// The surface pool's next surface (64h bytes each).
pub const SURFACE: u32 = 0xC_EA64;
/// Polygons seen (a counter 1403AF adds each model's count to).
pub const SEEN: u32 = 0xC_EA4C;
/// Per vertex by offset: view-space x, y, z (12 bytes from CEAC0), the
/// projection (D1AC0: x in 1/32 pixel, row, 1/z), the "done" flag
/// (D4AC0) and the outcode (D4AC2).
pub const VIEW: u32 = 0xC_EAC0;
pub const PROJ: u32 = 0xD_1AC0;
pub const DONE: u32 = 0xD_4AC0;
pub const CODE: u32 = 0xD_4AC2;
/// The clipper's rings (16 bytes a vertex: x, y, z, outcode), the
/// current source and destination ring, the source's end, the plane
/// routine, and its AND (low byte) / OR (high byte) of the outcodes.
pub const RING: u32 = spans::RING;
pub const RING2: u32 = 0x15_90A0;
pub const SRC: u32 = 0x15_8200;
pub const DST: u32 = 0x15_8204;
pub const END: u32 = 0x15_8208;
pub const FUNC: u32 = 0x15_820C;
pub const FLAGS: u32 = 0x15_8210;
/// The vertex-pointer lists for a polygon in the second ring.
pub const LISTS2: u32 = 0x15_92FC;
/// The first drawer by texture kind.
pub const DRAWERS: u32 = 0x12_A009;
/// The queue: whether it's on, its end, its first entry (8 bytes: key,
/// object).
pub const QUEUE_ON: u32 = 0x13_F76C;
pub const QUEUE_END: u32 = 0x13_F780;
pub const QUEUE: u32 = 0x13_F784;

/// The patched immediates (see the module doc).
pub mod imm {
    pub const VX: u32 = 0x14_051C;
    pub const VY: u32 = 0x14_0522;
    pub const VZ: u32 = 0x14_0528;
    pub const TX: u32 = 0x14_052D;
    pub const TY: u32 = 0x14_0533;
    pub const TZ: u32 = 0x14_0539;
    pub const MATRIX: u32 = 0x14_053E;
    pub const EYE_X: u32 = 0x14_040B;
    pub const EYE_Y: u32 = 0x14_0412;
    pub const EYE_Z: u32 = 0x14_0419;
    pub const GRAD_X: u32 = 0x14_0446;
    pub const GRAD_Y: u32 = 0x14_044D;
    pub const GRAD_Z: u32 = 0x14_0454;
    pub const OBJECT: u32 = 0x14_0497;
    pub const NORMALS_END: u32 = 0x14_04EB;
    /// 1404FA's projection: x scale, x centre, y scale, y centre.
    pub const P_XS: u32 = 0x14_05B4;
    pub const P_XC: u32 = 0x14_05BC;
    pub const P_YS: u32 = 0x14_05CC;
    pub const P_YC: u32 = 0x14_05D4;
    /// 158420's projection (the same four).
    pub const C_XS: u32 = 0x15_84AD;
    pub const C_XC: u32 = 0x15_84B5;
    pub const C_YS: u32 = 0x15_84C3;
    pub const C_YC: u32 = 0x15_84CB;
}

/// 1403AF's unrolled flag clear: 400h stores of 6 bytes each from here,
/// then a `ret` (142228).
pub const CLEAR: u32 = 0x14_0A28;

/// What the polygon pass can't do itself.
pub trait PolyHooks {
    /// 135D00: the picture record of texture file `file`, picture
    /// `index` (EBX -1). None is the carry (no record: the frame stops).
    fn picture(&mut self, m: &mut Machine, file: u32, index: u32) -> Option<u32>;
    /// 140284, one queued object (ESI the entry, EDI its object): true is
    /// the carry (stop the queue).
    fn object(&mut self, m: &mut Machine, entry: u32, object: u32) -> bool;
}

/// `idiv` of EDX:EAX by `d` (signed), under the divide-error handler.
pub fn idiv64(hi: u32, lo: u32, d: u32) -> u32 {
    let n = ((hi as u64) << 32 | lo as u64) as i64 as i128;
    let d = d as i32 as i128;
    if d == 0 {
        return 0;
    }
    let q = n / d;
    if q > i32::MAX as i128 || q < i32::MIN as i128 {
        return 0;
    }
    q as i32 as u32
}

/// `div` of EDX:EAX by `d` (unsigned), under the divide-error handler.
pub fn udiv64(hi: u32, lo: u32, d: u32) -> u32 {
    if d == 0 {
        return 0;
    }
    let q = ((hi as u64) << 32 | lo as u64) / d as u64;
    if q > u32::MAX as u64 {
        return 0;
    }
    q as u32
}

/// One-operand `imul`: EDX:EAX = a x b, signed.
fn imul(a: u32, b: u32) -> (u32, u32) {
    let p = (a as i32 as i64).wrapping_mul(b as i32 as i64) as u64;
    (p as u32, (p >> 32) as u32)
}

fn hi(a: u32, b: u32) -> u32 {
    imul(a, b).1
}

/// 13749E: (x, y, z) through the 3x3 matrix at `mat` (2.30, row by row),
/// each coordinate times 16 first and the high dword of each product
/// summed.
pub fn transform(m: &Machine, x: u32, y: u32, z: u32, mat: u32) -> (u32, u32, u32) {
    let (x, y, z) = (x.wrapping_mul(16), y.wrapping_mul(16), z.wrapping_mul(16));
    let e = |i: u32| m.r32(mat.wrapping_add(4 * i));
    let nx = hi(x, e(0)).wrapping_add(hi(y, e(1))).wrapping_add(hi(z, e(2)));
    let ny = hi(x, e(3)).wrapping_add(hi(y, e(4))).wrapping_add(hi(z, e(5)));
    let nz = hi(z, e(8)).wrapping_add(hi(x, e(6))).wrapping_add(hi(y, e(7)));
    (nx, ny, nz)
}

/// 137514: the same through the matrix transposed.
pub fn transform_t(m: &Machine, x: u32, y: u32, z: u32, mat: u32) -> (u32, u32, u32) {
    let (x, y, z) = (x.wrapping_mul(16), y.wrapping_mul(16), z.wrapping_mul(16));
    let e = |i: u32| m.r32(mat.wrapping_add(4 * i));
    let nx = hi(x, e(0)).wrapping_add(hi(y, e(3))).wrapping_add(hi(z, e(6)));
    let ny = hi(x, e(1)).wrapping_add(hi(y, e(4))).wrapping_add(hi(z, e(7)));
    let nz = hi(z, e(8)).wrapping_add(hi(x, e(2))).wrapping_add(hi(y, e(5)));
    (nx, ny, nz)
}

fn gt(a: u32, b: u32) -> bool {
    (a as i32) > (b as i32)
}

fn lt(a: u32, b: u32) -> bool {
    (a as i32) < (b as i32)
}

/// 15830C: the frustum outcode of a view-space vertex (the flat corners'
/// routine; every clipper copy and 1404FA have it inline): 10h nearer than [CEA20], 20h farther than
/// [CEA24], 2 x > z, 4 y > z, 1 x < -z, 8 y < -z.
pub fn outcode(m: &Machine, x: u32, y: u32, z: u32) -> u8 {
    let mut c = 0x3Fu8;
    if !lt(z, m.r32(NEAR)) {
        c ^= 0x10;
    }
    if !gt(z, m.r32(FAR)) {
        c ^= 0x20;
    }
    if !gt(x, z) {
        c ^= 2;
    }
    if !gt(y, z) {
        c ^= 4;
    }
    let nz = z.wrapping_neg();
    if !lt(x, nz) {
        c ^= 1;
    }
    if !lt(y, nz) {
        c ^= 8;
    }
    c
}

/// A new vertex at `edi` (x, y, z), its outcode stored after it and
/// folded into [158210]/[158211]; EDI moves on 10h.
fn emit(m: &mut Machine, edi: u32, x: u32, y: u32, z: u32) -> u32 {
    let c = outcode(m, x, y, z);
    m.w8(edi.wrapping_add(0xC), c);
    let or = m.r8(FLAGS + 1) | c;
    m.w8(FLAGS + 1, or);
    let and = m.r8(FLAGS) & c;
    m.w8(FLAGS, and);
    edi.wrapping_add(0x10)
}

/// 158864 / 1588F0 / 158978 / 158A04 / 158A90 / 158B1C: the plane routines
/// (B inside, S outside, the new vertex at EDI): the
/// intersection's fraction t = num / (2 den) as a 0.32 quotient, each
/// coordinate B + high(2 (S - B) t). Returns the new EDI.
pub fn intersect(m: &mut Machine, plane: u8, b: u32, s: u32, edi: u32) -> u32 {
    let r = |m: &Machine, a: u32, o: u32| m.r32(a.wrapping_add(o));
    let (bx, by, bz) = (r(m, b, 0), r(m, b, 4), r(m, b, 8));
    let (sx, sy, sz) = (r(m, s, 0), r(m, s, 4), r(m, s, 8));
    let step = |t: u32, sv: u32, bv: u32| hi(sv.wrapping_sub(bv).wrapping_mul(2), t).wrapping_add(bv);
    match plane {
        // 158864: x = -z
        1 => {
            let num = bx.wrapping_add(bz);
            let den = num.wrapping_sub(sx).wrapping_sub(sz).wrapping_mul(2);
            let t = idiv64(num, 0, den);
            let x = step(t, sx, bx);
            m.w32(edi, x);
            m.w32(edi.wrapping_add(8), x.wrapping_neg());
            let y = step(t, sy, by);
            m.w32(edi.wrapping_add(4), y);
            let (x, z) = (m.r32(edi), m.r32(edi.wrapping_add(8)));
            emit(m, edi, x, y, z)
        }
        // 1588F0: x = z
        2 => {
            let den = sz.wrapping_sub(sx).wrapping_add(bx.wrapping_sub(bz)).wrapping_mul(2);
            let t = idiv64(bx.wrapping_sub(bz), 0, den);
            let x = step(t, sx, bx);
            m.w32(edi, x);
            m.w32(edi.wrapping_add(8), x);
            let y = step(t, sy, by);
            m.w32(edi.wrapping_add(4), y);
            let (x, z) = (m.r32(edi), m.r32(edi.wrapping_add(8)));
            emit(m, edi, x, y, z)
        }
        // 158978: y = z
        4 => {
            let den = sy.wrapping_sub(by).wrapping_sub(sz).wrapping_add(bz).wrapping_mul(2);
            let t = idiv64(bz.wrapping_sub(by), 0, den);
            let x = step(t, sx, bx);
            m.w32(edi, x);
            let y = step(t, sy, by);
            let x = m.r32(edi);
            m.w32(edi.wrapping_add(4), y);
            m.w32(edi.wrapping_add(8), y);
            emit(m, edi, x, y, y)
        }
        // 158A04: y = -z
        8 => {
            let num = by.wrapping_add(bz);
            let den = num.wrapping_sub(sy).wrapping_sub(sz).wrapping_mul(2);
            let t = idiv64(num, 0, den);
            let x = step(t, sx, bx);
            m.w32(edi, x);
            let y = step(t, sy, by);
            let x = m.r32(edi);
            m.w32(edi.wrapping_add(4), y);
            m.w32(edi.wrapping_add(8), y.wrapping_neg());
            emit(m, edi, x, y, y.wrapping_neg())
        }
        // 158A90 near, 158B1C far: z = the plane
        _ => {
            let plane_z = m.r32(if plane == 0x10 { NEAR } else { FAR });
            let den = bz.wrapping_sub(sz).wrapping_mul(2);
            let t = idiv64(bz.wrapping_sub(plane_z), 0, den);
            let x = step(t, sx, bx);
            m.w32(edi, x);
            let y = step(t, sy, by);
            let z = m.r32(if plane == 0x10 { NEAR } else { FAR });
            m.w32(edi.wrapping_add(4), y);
            m.w32(edi.wrapping_add(8), z);
            let x = m.r32(edi);
            emit(m, edi, x, y, z)
        }
    }
}

/// The plane routine 158678 stores in [15820C] for each plane bit.
fn routine(plane: u8) -> u32 {
    match plane {
        0x10 => 0x15_8A90,
        0x20 => 0x15_8B1C,
        1 => 0x15_8864,
        4 => 0x15_8978,
        2 => 0x15_88F0,
        _ => 0x15_8A04,
    }
}

/// 1587D4: one plane's pass over the source ring into the destination
/// (the first two vertices copied past the end so each vertex has a
/// neighbour either side), then the rings swapped.
fn pass(m: &mut Machine, plane: u8) {
    m.w16(FLAGS, 0x7F);
    let src = m.r32(SRC);
    let end = m.r32(END);
    // rep movsd, 8 dwords: forward, so an overlap re-reads what it wrote
    for i in 0..8u32 {
        let v = m.r32(src.wrapping_add(4 * i));
        m.w32(end.wrapping_add(4 * i), v);
    }
    let end = end.wrapping_add(0x10);
    m.w32(END, end);
    let mut edi = m.r32(DST);
    let mut esi = src;
    'outer: loop {
        esi = esi.wrapping_add(0x10);
        let ebx = m.r32(END);
        if esi == ebx {
            break;
        }
        loop {
            if m.faulted() {
                return;
            }
            let al = m.r8(esi.wrapping_add(0xC));
            if al & plane != 0 {
                if m.r8(esi.wrapping_sub(4)) & plane == 0 {
                    edi = intersect(m, plane, esi.wrapping_sub(0x10), esi, edi);
                }
                if m.r8(esi.wrapping_add(0x1C)) & plane == 0 {
                    edi = intersect(m, plane, esi.wrapping_add(0x10), esi, edi);
                }
                continue 'outer;
            }
            for i in 0..4u32 {
                let v = m.r32(esi.wrapping_add(4 * i));
                m.w32(edi.wrapping_add(4 * i), v);
            }
            esi = esi.wrapping_add(0x10);
            edi = edi.wrapping_add(0x10);
            let or = m.r8(FLAGS + 1) | al;
            m.w8(FLAGS + 1, or);
            let and = m.r8(FLAGS) & al;
            m.w8(FLAGS, and);
            if esi == ebx {
                break 'outer;
            }
        }
    }
    m.w32(END, edi);
    let s = m.r32(SRC);
    let d = m.r32(DST);
    m.w32(DST, s);
    m.w32(SRC, d);
}

/// 158678: clip the ring against each plane its outcodes' OR names.
/// true (the carry) if anything is left inside, false if all of it is
/// outside one plane. None where the original faults.
pub fn clip(m: &mut Machine) -> Option<bool> {
    clip_ebp(m, 0).map(|c| c.0)
}

/// 158678 with EBP as it leaves it: `ebp` on entry, or the last plane
/// it clipped against (each pass sets EBP to its plane's bit).
pub fn clip_ebp(m: &mut Machine, mut ebp: u32) -> Option<(bool, u32)> {
    for (plane, clear) in [(0x10u8, 0xFFu8), (0x20, 0xFF), (1, 0xFE), (4, 0xFA), (2, 0xF8), (8, 0xF0)] {
        if m.r8(FLAGS + 1) & plane == 0 {
            continue;
        }
        ebp = plane as u32;
        m.w32(FUNC, routine(plane));
        pass(m, plane);
        if m.faulted() {
            return None;
        }
        if clear != 0xFF {
            let or = m.r8(FLAGS + 1) & clear;
            m.w8(FLAGS + 1, or);
        }
        if m.r8(FLAGS + 1) & 0x7F == 0 {
            return Some((true, ebp));
        }
        if m.r8(FLAGS) & 0x7F != 0 {
            return Some((false, ebp));
        }
    }
    Some((true, ebp))
}

/// The projection 1404FA and 158420 share: 1/z as (100h << 32) / z, then
/// x and y scaled, multiplied by it and centred (x >> 3: 1/32 pixel, y
/// >> 8: a row).
fn project(m: &Machine, x: u32, y: u32, z: u32, imms: [u32; 4]) -> (u32, u32, u32) {
    let w = udiv64(0x100, 0, z);
    let px = hi(x.wrapping_mul(m.r32(imms[0])), w).wrapping_add(m.r32(imms[1])) >> 3;
    let py = hi(y.wrapping_mul(m.r32(imms[2])), w).wrapping_add(m.r32(imms[3])) >> 8;
    (px, py, w)
}

/// 158420 for any polygon (EBX from 1404FA: BH the outcodes' OR): the
/// projected branch (spans::polygon) or the projecting one. Some(carry):
/// true when the walker made spans (the pool moved), false when it made
/// none or the clipper left nothing. None where the original faults.
pub fn polygon(m: &mut Machine, poly: u32, ebx: u32) -> Option<bool> {
    if (ebx >> 8) & 0xFF == 0 {
        let old = m.r32(spans::POOL);
        spans::polygon(m, poly)?;
        return Some(old < m.r32(spans::POOL));
    }
    let mut cl = m.r8(poly);
    let mut esi = poly.wrapping_add(8);
    m.w16(FLAGS, ebx as u16);
    let mut edi = RING;
    m.w32(SRC, RING);
    m.w32(DST, RING + 0x200);
    loop {
        let v = m.r32(esi);
        esi = esi.wrapping_add(8);
        let ch = m.r8(v.wrapping_add(CODE));
        let x = m.r32(v.wrapping_add(VIEW));
        let y = m.r32(v.wrapping_add(VIEW + 4));
        let z = m.r32(v.wrapping_add(VIEW + 8));
        m.w32(edi, x);
        m.w32(edi.wrapping_add(4), y);
        m.w32(edi.wrapping_add(8), z);
        m.w8(edi.wrapping_add(0xC), ch);
        edi = edi.wrapping_add(0x10);
        cl = cl.wrapping_sub(1);
        if m.faulted() {
            return None;
        }
        if cl == 0 {
            break;
        }
    }
    m.w32(END, edi);
    if !clip(m)? {
        return Some(false);
    }
    let mut esi = m.r32(SRC);
    let mut top = 0x7FFF_FFFFu32;
    let mut ecx = 0u32;
    let mut ebp = 0u32;
    let imms = [imm::C_XS, imm::C_XC, imm::C_YS, imm::C_YC];
    loop {
        let z = m.r32(esi.wrapping_add(8));
        let (x, y) = (m.r32(esi), m.r32(esi.wrapping_add(4)));
        let (px, py, w) = project(m, x, y, z, imms);
        m.w32(esi.wrapping_add(8), w);
        m.w32(esi, px);
        m.w32(esi.wrapping_add(4), py);
        esi = esi.wrapping_add(0x10);
        if !gt(py, top) {
            top = py;
            ebp = ecx;
        }
        ecx = ecx.wrapping_add(1);
        if m.faulted() {
            return None;
        }
        if esi == m.r32(END) {
            break;
        }
    }
    if ecx as u8 >= 0x1C {
        return Some(false);
    }
    m.w8(spans::EDGES, ecx as u8);
    let lists = if m.r32(SRC) == RING { spans::LISTS } else { LISTS2 };
    let list = (ebp << 2).wrapping_add(m.r32(ecx.wrapping_mul(4).wrapping_add(lists)));
    let old = m.r32(spans::POOL);
    if m.faulted() {
        return None;
    }
    spans::walk(m, top, list)?;
    Some(old < m.r32(spans::POOL))
}

/// 1404FA: the vertices of the polygon at `poly` into view space,
/// outcodes and projections (each vertex once a model: its flag at
/// D4AC0). Returns EBX: BL the outcodes' AND, BH their OR. None where
/// the original faults.
pub fn vertices(m: &mut Machine, poly: u32) -> Option<u32> {
    let mut ebp = m.r8(poly) as u32;
    let mut ebx = 0xFFu32;
    let mut esi = poly;
    let imms = [imm::P_XS, imm::P_XC, imm::P_YS, imm::P_YC];
    loop {
        let edi = m.r32(esi.wrapping_add(8));
        let cl;
        if m.r8(edi.wrapping_add(DONE)) & 1 != 0 {
            cl = m.r8(edi.wrapping_add(CODE));
        } else {
            m.w8(edi.wrapping_add(DONE), 1);
            let x = m.r32(edi.wrapping_add(m.r32(imm::VX))).wrapping_add(m.r32(imm::TX));
            let y = m.r32(edi.wrapping_add(m.r32(imm::VY))).wrapping_add(m.r32(imm::TY));
            let z = m.r32(edi.wrapping_add(m.r32(imm::VZ))).wrapping_add(m.r32(imm::TZ));
            let (x, y, z) = transform(m, x, y, z, m.r32(imm::MATRIX));
            m.w32(edi.wrapping_add(VIEW), x);
            m.w32(edi.wrapping_add(VIEW + 4), y);
            m.w32(edi.wrapping_add(VIEW + 8), z);
            cl = outcode(m, x, y, z);
            m.w8(edi.wrapping_add(CODE), cl);
            if cl == 0 {
                let (px, py, w) = project(m, x, y, z, imms);
                m.w32(edi.wrapping_add(PROJ + 8), w);
                m.w32(edi.wrapping_add(PROJ), px);
                m.w32(edi.wrapping_add(PROJ + 4), py);
            }
        }
        esi = esi.wrapping_add(8);
        ebx = (ebx & !0xFFFF) | ((((ebx >> 8) as u8 | cl) as u32) << 8) | (ebx as u8 & cl) as u32;
        ebp = ebp.wrapping_sub(1);
        if m.faulted() {
            return None;
        }
        if ebp == 0 {
            return Some(ebx);
        }
    }
}

/// 1403AF / 140A28: the polygons of the model at `model` into the S-buffer
/// (140A28, the unrolled per-vertex flag clear, inline at its start) and
/// their surfaces. Some(carry): true when the picture lookup failed (the
/// frame stops), false otherwise. None where the original faults.
pub fn polygons(m: &mut Machine, h: &mut impl PolyHooks, model: u32) -> Option<bool> {
    let n = m.r32(model.wrapping_add(4));
    let k = n.wrapping_mul(6);
    let at = k.wrapping_add(CLEAR);
    m.w8(at, 0xC3);
    // 140A28: one byte store per vertex, up to the patched ret (or the
    // ret at 142228 after 400h)
    let stores = if k < 0x1800 { k / 6 } else { 0x400 };
    for i in 0..stores {
        m.w8(DONE.wrapping_add(12 * i), 0);
    }
    m.w8(at, 0x88);
    let verts = model.wrapping_add(m.r32(model.wrapping_add(0x30)));
    m.w32(imm::VX, verts);
    m.w32(imm::VY, verts.wrapping_add(4));
    m.w32(imm::VZ, verts.wrapping_add(8));
    let mut ebx = m.r32(model.wrapping_add(0x34));
    let p = m.r32(model.wrapping_add(8));
    m.w32(SEEN, m.r32(SEEN).wrapping_add(p));
    ebx = ebx.wrapping_add(model);
    let end = p.wrapping_mul(12).wrapping_add(ebx);
    let mut esi = model.wrapping_add(m.r32(model.wrapping_add(0x3C)));
    m.w32(imm::NORMALS_END, end);
    loop {
        if m.faulted() {
            return None;
        }
        let a = m.r32(ebx).wrapping_mul(m.r32(imm::EYE_X));
        let d = m.r32(ebx.wrapping_add(4)).wrapping_mul(m.r32(imm::EYE_Y));
        let c = m.r32(ebx.wrapping_add(8)).wrapping_mul(m.r32(imm::EYE_Z)).wrapping_add(d);
        let a = a.wrapping_add(m.r32(esi.wrapping_add(0x14)));
        // jge after `add eax, ecx`: the exact sum's sign
        let facing = a.wrapping_add(c);
        if (a as i32 as i64) + (c as i32 as i64) < 0 {
            let codes = vertices(m, esi)?;
            if codes & 0xFF == 0 {
                let edi = m.r32(SURFACE);
                let g = m
                    .r32(ebx)
                    .wrapping_mul(m.r32(imm::GRAD_X))
                    .wrapping_add(m.r32(ebx.wrapping_add(8)).wrapping_mul(m.r32(imm::GRAD_Z)))
                    .wrapping_add(m.r32(ebx.wrapping_add(4)).wrapping_mul(m.r32(imm::GRAD_Y)));
                let q = idiv64(((g as i32) >> 19) as u32, g << 13, facing);
                m.w32(edi.wrapping_add(0x58), q);
                let q3 = ((q as i32) >> 3) as u32;
                m.w32(edi.wrapping_add(0x48), ebx);
                m.w32(edi.wrapping_add(0x5C), q3);
                m.w32(spans::GRAD, q3);
                if m.faulted() {
                    return None;
                }
                if polygon(m, esi, codes)? {
                    m.w32(SURFACE, m.r32(SURFACE).wrapping_add(0x64));
                    m.w32(edi, esi);
                    let v = m.r32(esi.wrapping_add(8));
                    m.w32(edi.wrapping_add(4), m.r32(imm::OBJECT));
                    let x = m.r32(v.wrapping_add(VIEW));
                    let y = m.r32(v.wrapping_add(VIEW + 4));
                    let z = m.r32(v.wrapping_add(VIEW + 8));
                    m.w32(edi.wrapping_add(0x18), x);
                    m.w32(edi.wrapping_add(0x1C), y);
                    m.w32(edi.wrapping_add(0x20), z);
                    // mov ax, [esi+2]: EAX's high half is the vertex offset's
                    let id = (v & 0xFFFF_0000) | m.r16(esi.wrapping_add(2)) as u32;
                    if m.faulted() {
                        return None;
                    }
                    let Some(rec) = h.picture(m, id >> 7, id & 0x7F) else {
                        return Some(true);
                    };
                    if m.faulted() {
                        return None;
                    }
                    let kind = m.r32(rec.wrapping_add(0x10));
                    m.w32(edi.wrapping_add(0x40), rec);
                    let drawer = m.r32(kind.wrapping_add(DRAWERS));
                    m.w32(edi.wrapping_add(0x3C), drawer);
                }
            }
        }
        let count = m.r8(esi) as u32;
        ebx = ebx.wrapping_add(0xC);
        esi = esi.wrapping_add(count * 8 + 8);
        if ebx == m.r32(imm::NORMALS_END) {
            return Some(false);
        }
    }
}

/// The sort's recursion bound: the ESI bug can recurse without end (the
/// original until its stack runs into other memory); the port stops
/// here (`Machine::bound_stop`, a result-only line).
pub const SORT_DEPTH: u32 = 0x1000;

/// 15811C: sort the 8-byte entries from byte offset `lo` to `hi` (EDX,
/// EBX) of the array at `base` (EAX) by their signed first dword. Returns
/// ESI as it leaves: the first recursion doesn't save it, so the second
/// starts from where the inner call left ESI, not from the partition
/// point (a kept bug - the queue can come out unsorted).
fn quick(m: &mut Machine, base: u32, lo: u32, hi_: u32, depth: u32) -> u32 {
    if depth >= SORT_DEPTH {
        m.bound_stop();
        return lo;
    }
    let key = |m: &Machine, o: u32| m.r32(base.wrapping_add(o)) as i32;
    let mut esi = lo;
    let mut edi = hi_;
    let mid = (esi.wrapping_add(edi) >> 4) << 3;
    let pivot = key(m, mid);
    loop {
        while key(m, esi) < pivot {
            esi = esi.wrapping_add(8);
            if m.faulted() {
                return esi;
            }
        }
        while pivot < key(m, edi) {
            edi = edi.wrapping_sub(8);
            if m.faulted() {
                return esi;
            }
        }
        if (esi as i32) <= (edi as i32) {
            for o in [0u32, 4] {
                let a = base.wrapping_add(esi).wrapping_add(o);
                let b = base.wrapping_add(edi).wrapping_add(o);
                let x = m.r32(a);
                let y = m.r32(b);
                m.w32(b, x);
                m.w32(a, y);
            }
            esi = esi.wrapping_add(8);
            edi = edi.wrapping_sub(8);
        }
        if m.faulted() {
            return esi;
        }
        if (esi as i32) > (edi as i32) {
            break;
        }
    }
    if (lo as i32) < (edi as i32) {
        esi = quick(m, base, lo, edi, depth + 1);
        if m.faulted() {
            return esi;
        }
    }
    if (esi as i32) < (hi_ as i32) {
        esi = quick(m, base, esi, hi_, depth + 1);
    }
    esi
}

/// 15810E: the queue sort (EAX the array, EDX and EBX the first and last
/// entries' byte offsets). None where the original faults.
pub fn sort(m: &mut Machine, base: u32, lo: u32, hi_: u32) -> Option<()> {
    if (hi_ as i32) > (lo as i32) {
        quick(m, base, lo, hi_, 0);
    }
    if m.faulted() || m.stopped() {
        return None;
    }
    Some(())
}

/// 12A7D0: if the queue is on, sort it and pass each entry to 140284
/// until one sets the carry. Some(()) either way; None where the
/// original faults.
pub fn queue(m: &mut Machine, h: &mut impl PolyHooks) -> Option<()> {
    queue_carry(m, h).map(|_| ())
}

/// 12A7D0 with its carry (true: an object stopped the queue, and
/// 12A870 refuses the frame).
pub fn queue_carry(m: &mut Machine, h: &mut impl PolyHooks) -> Option<bool> {
    if m.r32(QUEUE_ON) == 0 {
        return Some(false);
    }
    let last = m.r32(QUEUE_END).wrapping_sub(QUEUE).wrapping_sub(8);
    sort(m, QUEUE, 0, last)?;
    let mut ecx = last >> 3;
    let mut esi = QUEUE;
    loop {
        let obj = m.r32(esi.wrapping_add(4));
        if m.faulted() {
            return None;
        }
        let stop = h.object(m, esi, obj);
        if m.faulted() {
            return None;
        }
        if stop {
            return Some(true);
        }
        esi = esi.wrapping_add(8);
        ecx = ecx.wrapping_sub(1);
        if (ecx as i32) < 0 {
            return Some(false);
        }
    }
}
