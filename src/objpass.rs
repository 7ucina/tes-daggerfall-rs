//! XnGine's object pass, 140284: one queued object (EDI) through the
//! renderer - visibility against the S-buffer (140910), its matrix
//! (137000 from its three headings, times the view matrix by 137804 into
//! the next slot at [CEA70]), the camera into object space (137514) for
//! the backface test and the vertex translation, the frame's vertex and
//! normal arrays (14037A, 140790 the polygons' plane distances), then its
//! polygons (poly::polygons), the lights in range (140606) and the
//! matrix's scaled copies (1406D6).
//!
//! 140910 is the occlusion test: the object's centre into view space
//! (13749E with the view matrix 136E00), its bounding square (radius
//! +0Ch of the model) projected (1376E1) and clamped to the view (15E400),
//! and each row's spans walked over the square: any gap, or any span
//! farther at the square's left edge than the object's 1/z, makes it
//! visible; the carry (hidden) only when every row is covered nearer.
//! An object whose centre is behind the near plane, whose square is off
//! the view, or whose model has 4 polygons or fewer is always drawn.
//!
//! As in poly.rs, the routines keep values in their own immediates (the
//! object's position for the lights' distance test 140666.., the radius
//! squared 14068B, the scale factors 14030A and 1406DD.. set by the view's
//! set-up) and the light records are 1Dh bytes from 136540 ([13690D] of
//! them, ended by a record whose +0Ch is not above 0).

use crate::machine::Machine;
use crate::poly::{self, transform, transform_t, PolyHooks};

/// The view's matrix (13749E's for the object's centre) and its derived
/// form 137804 multiplies object matrices by.
pub const VIEW_MATRIX: u32 = 0x13_6E00;
pub const VIEW_DERIVED: u32 = 0x13_6E24;
/// The object's own matrix (137000's output, 137514's input).
pub const OBJ_MATRIX: u32 = 0x13_F748;
/// The next matrix slot (24h bytes each; 1406D6 also writes 1C20h past
/// it) and the light list's next entry.
pub const MATRIX_SLOT: u32 = 0xC_EA70;
pub const LIGHT_SLOT: u32 = 0xC_EA68;
/// The camera's position (object positions are relative to it).
pub const CAMERA: u32 = 0xC_23C4;
/// The view's centre (x, y) and the projection's scales (x at +8, y at
/// +10h).
pub const CENTRE_X: u32 = 0xC_EA30;
pub const CENTRE_Y: u32 = 0xC_EA34;
pub const SCALE_X: u32 = 0xC_EA38;
pub const SCALE_Y: u32 = 0xC_EA40;
/// The view's clip rectangle: left, top, right, bottom.
pub const CLIP: u32 = 0x14_2940;
/// The S-buffer's rows and the view's width (140910's size checks).
pub const ROWS: u32 = 0x14_2934;
pub const COLS: u32 = 0x14_2930;
/// The sine and cosine tables (800h entries, 4.28).
pub const SIN: u32 = 0x15_0200;
pub const COS: u32 = 0x15_0A00;
/// Objects drawn this frame.
pub const DRAWN: u32 = 0x13_F770;
/// 137000's three products it keeps in its own data (13719F..).
const KEEP: u32 = 0x13_719F;
/// 140981's projected square (13FDC5..13FDD1).
const SQUARE: u32 = 0x13_FDC5;
/// The light records.
pub const LIGHTS: u32 = 0x13_6540;

/// The scale immediates (see the module doc).
pub mod imm {
    pub const NORMAL_SCALE: u32 = 0x14_030A;
    pub const LIGHT_X: u32 = 0x14_0666;
    pub const LIGHT_Y: u32 = 0x14_066C;
    pub const LIGHT_Z: u32 = 0x14_0672;
    pub const RADIUS2: u32 = 0x14_068B;
    pub const ROW0_A: u32 = 0x14_06DD;
    pub const ROW0_B: u32 = 0x14_06E2;
    pub const ROW1_A: u32 = 0x14_072A;
    pub const ROW1_B: u32 = 0x14_072F;
}

fn imul(a: u32, b: u32) -> (u32, u32) {
    let p = (a as i32 as i64).wrapping_mul(b as i32 as i64) as u64;
    (p as u32, (p >> 32) as u32)
}

/// `add eax, 8000000h; adc edx, 0; shrd eax, edx, 1Ch` over a 64-bit
/// product: 4.28 rounding.
fn round28(lo: u32, hi: u32) -> u32 {
    let (l, c) = lo.overflowing_add(0x800_0000);
    let h = hi.wrapping_add(c as u32);
    (l >> 28) | (h << 4)
}

fn mul28(a: u32, b: u32) -> u32 {
    let (l, h) = imul(a, b);
    round28(l, h)
}

/// 137000: the rotation matrix for headings (yaw, pitch, roll) into `out`
/// (4.28, from the sine and cosine tables), keeping three products at
/// 13719F.. as the original does.
pub fn heading_matrix(m: &mut Machine, a: u32, b: u32, c: u32, out: u32) {
    let (p, s, d) = ((a & 0x7FF) << 2, (b & 0x7FF) << 2, (c & 0x7FF) << 2);
    let sin = |m: &Machine, o: u32| m.r32(SIN + o);
    let cos = |m: &Machine, o: u32| m.r32(COS + o);
    let k0 = mul28(sin(m, d), sin(m, s));
    m.w32(KEEP, k0);
    let k1 = mul28(sin(m, s), cos(m, d));
    m.w32(KEEP + 4, k1);
    let k2 = mul28(sin(m, p), cos(m, s));
    m.w32(KEEP + 8, k2);
    // [ecx] = round(sin p * k0 + cos d * cos s)
    let sum = |a: (u32, u32), b: (u32, u32)| {
        let (l, c) = a.0.overflowing_add(b.0);
        (l, a.1.wrapping_add(b.1).wrapping_add(c as u32))
    };
    let (l, h) = sum(imul(sin(m, p), m.r32(KEEP)), imul(cos(m, d), cos(m, s)));
    m.w32(out, round28(l, h));
    m.w32(out + 4, mul28(sin(m, d).wrapping_neg(), cos(m, p)));
    let v = mul28(sin(m, d), m.r32(KEEP + 8)).wrapping_sub(m.r32(KEEP + 4));
    m.w32(out + 8, v);
    let (l, h) = sum(imul(sin(m, p).wrapping_neg(), m.r32(KEEP + 4)), imul(sin(m, d), cos(m, s)));
    m.w32(out + 0xC, round28(l, h));
    m.w32(out + 0x10, mul28(cos(m, p), cos(m, d)));
    let v = mul28(cos(m, d).wrapping_neg(), m.r32(KEEP + 8)).wrapping_sub(m.r32(KEEP));
    m.w32(out + 0x14, v);
    m.w32(out + 0x18, mul28(sin(m, s), cos(m, p)));
    m.w32(out + 0x1C, sin(m, p));
    m.w32(out + 0x20, mul28(cos(m, p), cos(m, s)));
}

/// 137804: `out` = a x b (3x3, each sum of three 64-bit products shifted
/// left 4 and its high dword kept), written row by row.
pub fn multiply(m: &mut Machine, a: u32, b: u32, out: u32) {
    let mut o = out;
    for i in 0..3u32 {
        for j in 0..3u32 {
            let mut acc: u64 = 0;
            for k in 0..3u32 {
                let p = (m.r32(a + 12 * i + 4 * k) as i32 as i64).wrapping_mul(m.r32(b + 12 * k + 4 * j) as i32 as i64);
                acc = acc.wrapping_add(p as u64);
            }
            // shld ebp, ecx, 4: the high dword of the sum shifted left 4
            m.w32(o, ((acc << 4) >> 32) as u32);
            o = o.wrapping_add(4);
        }
    }
}

/// 1376E1: (x, y) over z into screen units: x x [CEA38] / z, y x
/// [CEA40] / z (signed, under the divide-error handler).
fn perspective(m: &Machine, x: u32, y: u32, z: u32) -> (u32, u32) {
    let (l, h) = imul(y, m.r32(SCALE_Y));
    let ny = poly::idiv64(h, l, z);
    let (l, h) = imul(x, m.r32(SCALE_X));
    let nx = poly::idiv64(h, l, z);
    (nx, ny)
}

/// 140981: the object's screen square. Some((left, top, right, bottom,
/// 1/z)) or None (the carry: its centre at or behind the near plane).
fn square(m: &mut Machine, model: u32, obj: u32) -> Option<(u32, u32, u32, u32, u32)> {
    let x = m.r32(obj + 0x20).wrapping_sub(m.r32(CAMERA)) << 8;
    let y = m.r32(obj + 0x24).wrapping_sub(m.r32(CAMERA + 4)) << 8;
    let z = m.r32(obj + 0x28).wrapping_sub(m.r32(CAMERA + 8)) << 8;
    let (x, y, z) = transform(m, x, y, z, VIEW_MATRIX);
    if (z as i32) <= (m.r32(poly::NEAR) as i32) {
        return None;
    }
    let r = m.r32(model + 0xC);
    let (l, t) = perspective(m, x.wrapping_sub(r), y.wrapping_sub(r), z);
    let (l, t) = (l.wrapping_add(m.r32(CENTRE_X)), t.wrapping_add(m.r32(CENTRE_Y)));
    m.w32(SQUARE, l);
    m.w32(SQUARE + 4, t);
    let (rr, b) = perspective(m, x.wrapping_add(r), y.wrapping_add(r), z);
    let (rr, b) = (rr.wrapping_add(m.r32(CENTRE_X)), b.wrapping_add(m.r32(CENTRE_Y)));
    m.w32(SQUARE + 8, rr);
    m.w32(SQUARE + 0xC, b);
    let w = poly::udiv64(0x100, 0, z);
    Some((m.r32(SQUARE), m.r32(SQUARE + 4), m.r32(SQUARE + 8), m.r32(SQUARE + 0xC), w))
}

/// 15E400: clamp (left, top, right, bottom) to the view; None (the
/// carry) if it lies wholly outside.
fn clamp(m: &Machine, mut l: u32, mut t: u32, mut r: u32, mut b: u32) -> Option<(u32, u32, u32, u32)> {
    let (cl, ct, cr, cb) = (m.r32(CLIP), m.r32(CLIP + 4), m.r32(CLIP + 8), m.r32(CLIP + 0xC));
    let s = |v: u32| v as i32;
    if s(l) >= s(cr) || s(r) <= s(cl) || s(t) >= s(cb) || s(b) <= s(ct) {
        return None;
    }
    if s(l) < s(cl) {
        l = cl;
    }
    if s(r) > s(cr) {
        r = cr;
    }
    if s(t) < s(ct) {
        t = ct;
    }
    if s(b) > s(cb) {
        b = cb;
    }
    Some((l, t, r, b))
}

/// 140910: true (the carry) when the object is hidden behind the S-
/// buffer's spans. None where the original faults.
pub fn hidden(m: &mut Machine, model: u32, obj: u32) -> Option<bool> {
    if (m.r32(model + 8) as i32) <= 4 {
        return Some(false);
    }
    let Some((l, t, r, b, w)) = square(m, model, obj) else {
        return Some(false);
    };
    let Some((l, t, r, b)) = clamp(m, l, t, r, b) else {
        return Some(false);
    };
    let mut rows = b.wrapping_sub(t);
    let width = r.wrapping_sub(l);
    if rows >= m.r32(ROWS) || width >= m.r32(COLS) {
        return Some(false);
    }
    let right = width.wrapping_add(l);
    let mut head = (t << 4).wrapping_add(0xF_39F0);
    loop {
        let mut eax = l;
        let mut esi = head;
        loop {
            esi = m.r32(esi);
            if m.faulted() {
                return None;
            }
            if (m.r16(esi + 4) as i16) <= (eax as u16 as i16) {
                continue;
            }
            let d = (eax as u16).wrapping_sub(m.r16(esi + 6));
            eax = (eax & 0xFFFF_0000) | d as u32;
            if d != 0 {
                if (d as i16) < 0 {
                    return Some(false);
                }
                let surf = m.r32(esi + 0xC);
                eax = eax.wrapping_mul(m.r32(surf + 0x5C));
            }
            eax = eax.wrapping_add(m.r32(esi + 8));
            let diff = (eax as i32 as i64) - (w as i32 as i64);
            if diff < 0 {
                return Some(false);
            }
            eax = m.r16(esi + 4) as u32;
            if m.faulted() {
                return None;
            }
            if (eax as i32) >= (right as i32) {
                break;
            }
        }
        head = head.wrapping_add(0x10);
        rows = rows.wrapping_sub(1);
        if rows == 0 {
            return Some(true);
        }
    }
}

/// 140790: each polygon's plane distance (its first vertex dotted with its
/// normal, at +14h) and the normal's pointer (+1Ch), for the model at
/// `model`.
fn planes(m: &mut Machine, model: u32) {
    let mut ecx = m.r32(model + 8);
    let verts = m.r32(model + 0x30).wrapping_add(model);
    let mut ebx = m.r32(model + 0x34).wrapping_add(model);
    let mut ebp = m.r32(model + 0x18).wrapping_add(model);
    let mut esi = m.r32(model + 0x3C).wrapping_add(model);
    loop {
        let v = m.r32(esi + 8);
        let a = m.r32(verts.wrapping_add(v)).wrapping_mul(m.r32(ebx));
        let b = m.r32(verts.wrapping_add(v).wrapping_add(4)).wrapping_mul(m.r32(ebx + 4));
        let c = m.r32(verts.wrapping_add(v).wrapping_add(8)).wrapping_mul(m.r32(ebx + 8));
        m.w32(esi + 0x14, a.wrapping_add(b).wrapping_add(c));
        m.w32(esi + 0x1C, ebp);
        ebp = ebp.wrapping_add(0x18);
        let n = m.r8(esi) as u32;
        ebx = ebx.wrapping_add(0xC);
        esi = esi.wrapping_add(n * 8 + 8);
        ecx = ecx.wrapping_sub(1);
        if ecx == 0 || m.faulted() {
            return;
        }
    }
}

/// 14037A: the model's frame `f` (clamped to 0..count-1): its vertex and
/// normal arrays and +18h from the frame table (+14h, 16 bytes each),
/// then 140790.
fn frame(m: &mut Machine, model: u32, f: u32, count: u32) {
    let last = count.wrapping_sub(1);
    let f = if (f as i32) < 0 { 0 } else if (f as i32) > (last as i32) { last } else { f };
    let at = (f << 4).wrapping_add(m.r32(model + 0x14));
    m.w32(model + 0x30, m.r32(model.wrapping_add(at)));
    m.w32(model + 0x34, m.r32(model.wrapping_add(at).wrapping_add(4)));
    m.w32(model + 0x18, m.r32(model.wrapping_add(at).wrapping_add(8)));
    planes(m, model);
}

/// 140606: the lights near enough to the object into the light list at
/// [CEA68] (24 bytes each: the light, its position in object space, its
/// +0Ch, its range x 16; ended by -1), the object's +4 the list's start.
fn lights(m: &mut Machine) {
    let obj = m.r32(poly::imm::OBJECT);
    m.w32(imm::LIGHT_X, m.r32(obj + 0x20));
    m.w32(imm::LIGHT_Y, m.r32(obj + 0x24));
    m.w32(imm::LIGHT_Z, m.r32(obj + 0x28));
    let r = m.r32(m.r32(obj) + 0xC);
    let (l, h) = imul(r, r);
    let (l, c) = l.overflowing_add(0x8000);
    let h = h.wrapping_add(c as u32);
    m.w32(imm::RADIUS2, (l >> 16) | (h << 16));
    let mut edi = m.r32(LIGHT_SLOT);
    m.w32(obj + 4, edi);
    let mut esi = LIGHTS;
    loop {
        if m.faulted() || (m.r32(esi + 0xC) as i32) <= 0 {
            break;
        }
        let (mut x, mut y, mut z) = (m.r32(esi), m.r32(esi + 4), m.r32(esi + 8));
        let near = if m.r32(esi + 0x18) == 8 {
            true
        } else {
            x = x.wrapping_sub(m.r32(imm::LIGHT_X));
            y = y.wrapping_sub(m.r32(imm::LIGHT_Y));
            z = z.wrapping_sub(m.r32(imm::LIGHT_Z));
            let d = x
                .wrapping_mul(x)
                .wrapping_add(y.wrapping_mul(y))
                .wrapping_add(z.wrapping_mul(z))
                .wrapping_sub(m.r32(imm::RADIUS2))
                .wrapping_sub(m.r32(esi + 0x14));
            if (d as i32) < 0 {
                x <<= 8;
                y <<= 8;
                z <<= 8;
                true
            } else {
                false
            }
        };
        if near {
            let (x, y, z) = transform_t(m, x, y, z, OBJ_MATRIX);
            m.w32(edi, esi);
            m.w32(edi + 4, x);
            m.w32(edi + 8, y);
            m.w32(edi + 0xC, z);
            m.w32(edi + 0x10, m.r32(esi + 0xC));
            m.w32(edi + 0x14, m.r32(esi + 0x14) << 4);
            edi = edi.wrapping_add(0x18);
        }
        esi = esi.wrapping_add(0x1D);
    }
    m.w32(edi, 0xFFFF_FFFF);
    m.w32(LIGHT_SLOT, edi.wrapping_add(4));
}

/// 1406D6: the current matrix's rows scaled - each of the first row's
/// entries times [1406DD] (the high dword doubled, stored 1C20h on) and
/// that times [1406E2] (high dword, in place); the second row likewise
/// with [14072A]/[14072F]; the third row copied 1C38h on, then doubled
/// in place.
fn scale_matrix(m: &mut Machine) {
    let esi = m.r32(MATRIX_SLOT);
    for (row, a, b) in [(0u32, imm::ROW0_A, imm::ROW0_B), (0xC, imm::ROW1_A, imm::ROW1_B)] {
        let (ka, kb) = (m.r32(a), m.r32(b));
        for k in 0..3u32 {
            let o = esi.wrapping_add(row + 4 * k);
            let d = imul(m.r32(o), ka).1.wrapping_mul(2);
            m.w32(o.wrapping_add(0x1C20), d);
            m.w32(o, imul(d, kb).1);
        }
    }
    for k in 0..3u32 {
        let v = m.r32(esi.wrapping_add(0x18 + 4 * k));
        m.w32(esi.wrapping_add(0x1C38 + 4 * k), v);
    }
    for k in 0..3u32 {
        let o = esi.wrapping_add(0x18 + 4 * k);
        m.w32(o, m.r32(o) << 1);
    }
}

/// 140284: the queued object at `obj` (EDI). Some(carry): true stops the
/// queue (a picture lookup failed). An object found hidden gets bit 0 of
/// its +39h set and is skipped. None where the original faults.
pub fn object(m: &mut Machine, h: &mut impl PolyHooks, obj: u32) -> Option<bool> {
    let model = m.r32(obj);
    if hidden(m, model, obj)? {
        m.w8(obj + 0x39, m.r8(obj + 0x39) | 1);
        return Some(false);
    }
    m.w32(DRAWN, m.r32(DRAWN).wrapping_add(1));
    m.w32(poly::imm::OBJECT, obj);
    heading_matrix(m, m.r32(obj + 0x2C), m.r32(obj + 0x30), m.r32(obj + 0x34), OBJ_MATRIX);
    multiply(m, VIEW_DERIVED, OBJ_MATRIX, m.r32(MATRIX_SLOT));
    let (x, y, z) = transform_t(m, m.r32(obj + 0x14), m.r32(obj + 0x18), m.r32(obj + 0x1C), OBJ_MATRIX);
    m.w32(obj + 0x14, x);
    m.w32(obj + 0x18, y);
    m.w32(obj + 0x1C, z);
    m.w32(poly::imm::EYE_X, x);
    m.w32(poly::imm::TX, x);
    m.w32(poly::imm::EYE_Y, y);
    m.w32(poly::imm::TY, y);
    m.w32(poly::imm::EYE_Z, z);
    m.w32(poly::imm::TZ, z);
    let slot = m.r32(MATRIX_SLOT);
    let k = m.r32(imm::NORMAL_SCALE);
    m.w32(poly::imm::GRAD_X, imul(m.r32(slot), k).1);
    m.w32(poly::imm::GRAD_Y, imul(m.r32(slot + 4), k).1);
    m.w32(poly::imm::GRAD_Z, imul(m.r32(slot + 8), k).1);
    let model = m.r32(obj);
    m.w32(obj + 8, slot);
    m.w32(poly::imm::MATRIX, slot);
    let frames = m.r32(model + 0x10);
    if frames != 0 {
        frame(m, model, m.r8(obj + 0x38) as u32, frames);
    }
    if m.faulted() {
        return None;
    }
    if poly::polygons(m, h, model)? {
        return Some(true);
    }
    lights(m);
    scale_matrix(m);
    m.w32(MATRIX_SLOT, m.r32(MATRIX_SLOT).wrapping_add(0x24));
    if m.faulted() {
        return None;
    }
    Some(false)
}
