//! XnGine's tests of a model against a segment (14A300), a set of spheres
//! (14AA92) and a creature's box (14B1C7/14B1E0), with the geometry under
//! them: the rotation matrix from three headings (137000), a vector
//! through it and through its transpose (13749E/137514), the 3x3 matrix
//! product (15D170/15D1B7) and transposed copy (15D2EC), a segment
//! against a sphere (14C904, and 16.16 as 14C7E5, with the far-point test
//! 14CA97), two spheres apart (14CA44), a sphere against a plane
//! (14C711), a segment through a plane (14C2AD, the vertical case in
//! 14C3D9's body), a point inside a face (15CB00), a sphere against a
//! face's edges (15CE7E), the box's height band (14CAEA) and XnGine's
//! approximate length (14BD94).
//!
//! The answer (as `collide.rs` reads it): FFFFFFFFh when nothing is met
//! (the model's bounding sphere is missed, or no face is), 0 for a quick
//! "something is met" (mode 2, and mode 1 at the first plane met), else
//! the hit list at [147954]: +0 its count, then 1Eh bytes a face from +4
//! (+4 the point met, +10h the face's offset in the model, +14h..+1Ch its
//! normal turned back to the world, +20h the depth along the segment).
//!
//! A model reference (an object's +47h): +0 the model, +20h..+28h its
//! position, +2Ch..+34h its headings. A model: +0Ch its radius << 8, +1Ch
//! (from the model) its planes, +20h their count, +30h the vertices' base
//! (faces name a vertex by its offset from there), +34h the normals' base
//! (the faces' plane lists name a normal by its word index, times 3 bytes,
//! so an index 4n names normal n). A plane: a sphere x, y, z, r (model
//! units << 8), a word count at +10h, then that many 6-byte entries (a
//! face's offset in the model, its normal's index) sorted by offset, high
//! to low. A face: its vertex count byte at +0, then from +8 the vertices'
//! offsets, 8 bytes apart; its first vertex is the plane's point.
//!
//! Everything is the original's arithmetic, register for register: the
//! globals it keeps between steps (14A100.. matrices and points, the
//! plane lists' merge at 14A68F.., 14AF0C.., the temporaries at 14BB3C..,
//! 15C500.., 15CC2E, 15CED6, 15D1E9..) are written where it writes them.
//! The one call out is 135DE4 (a picture's record: the box's size) in
//! `ModelHooks`.
//!
//! Kept bugs:
//! - 14AA92 with mode 1 pops two dwords too many on its "first plane met"
//!   exit and returns into its caller's stack: no caller passes mode 1
//!   (21B04..23458 pass 0 or 2), so `sphere` gives None there.
//! - 14B1C7's callers pass a scale of 0 (22526's pushes 0, 0, 4), so the
//!   creature's box has no height or width: the bounding test is a
//!   point's, and the band test (14CAEA) of a box with no height always
//!   fails - in the game a creature's box is never met.
//! - The planes' face lists are merged as if sorted high to low; an
//!   unsorted list makes the merged list keep or drop faces by that order.
use crate::machine::Machine;

/// XnGine's scratch for the hit lists ([147954] points at it).
pub const SCRATCH_PTR: u32 = 0x14_7954;

/// The sine and cosine tables (2048 entries, 1.0 = 1 << 28).
const SIN: u32 = 0x15_0200;
const COS: u32 = 0x15_0A00;

// 14A300/14AA92/14B1E0's globals
const MAT_T2: u32 = 0x14_A100; // the sphere set's own rotation
const UNIT: u32 = 0x14_A13C; // the box's segment direction (14BDF7)
const MAT: u32 = 0x14_A148; // the model's rotation
const MAT_T: u32 = 0x14_A16C; // its transpose
const REF: u32 = 0x14_A190;
const SET: u32 = 0x14_A194; // 14AA92's sphere set
const SEG_B: u32 = 0x14_A198;
const SEG_A: u32 = 0x14_A19C;
const B_M: u32 = 0x14_A1A0; // a point in model space
const A_M: u32 = 0x14_A1AC;
const DEPTH: u32 = 0x14_A1B8;
const MODE: u32 = 0x14_A1BC;
const CENTRE: u32 = 0x14_A1C0; // the set's or box's offset
const MAT3: u32 = 0x14_A1CC; // the set's rotation in model space
const SHIFT: u32 = 0x14_A249; // 14B1E0's shift table (byte, every other)

// 14A300's merge state (data after its code)
const V_BASE: u32 = 0x14_A68F;
const N_BASE: u32 = 0x14_A693;
const MODEL: u32 = 0x14_A697;
const NORMAL: u32 = 0x14_A69B;
const LIST: u32 = 0x14_A69F;
const LIST2: u32 = 0x14_A6A3;
const LCOUNT: u32 = 0x14_A6A7;
const OUT: u32 = 0x14_A6AB;
const OUTP: u32 = 0x14_A6AF;

// 14AA92's (data after its code)
const S_VBASE: u32 = 0x14_AF0C;
const S_NBASE: u32 = 0x14_AF10;
const S_MODEL: u32 = 0x14_AF14;
const S_OUT: u32 = 0x14_AF18;
const S_OUTP: u32 = 0x14_AF1C;
const S_LIST: u32 = 0x14_AF20;
const S_LIST2: u32 = 0x14_AF24;
const S_LCOUNT: u32 = 0x14_AF28;
const S_COUNT: u32 = 0x14_AF2C;

// 14B1E0's
const BOX_H: u32 = 0x14_B453;
const BOX_W: u32 = 0x14_B457;

// temporaries
const T3C: u32 = 0x14_BB3C;
const T40: u32 = 0x14_BB40;
const T44: u32 = 0x14_BB44;
const T48: u32 = 0x14_BB48;
const ROT_T: u32 = 0x13_719F; // 137000's three products

/// The one call 14B1E0 makes out of the geometry.
pub trait ModelHooks {
    /// 135DE4(archive, record, 0): a picture's record (+4 width, +6 height
    /// words).
    fn picture(&mut self, m: &mut Machine, archive: u32, record: u32) -> u32;
}

fn mul(a: u32, b: u32) -> i64 {
    (a as i32 as i64).wrapping_mul(b as i32 as i64)
}

fn hi(v: i64) -> u32 {
    (v >> 32) as u32
}

/// `add eax, 8000h / adc edx, 0 / shrd eax, edx, 16`.
fn fix16(v: i64) -> u32 {
    (v.wrapping_add(0x8000) >> 16) as u32
}

/// `add 8000000h / adc / shrd 1Ch` (137000's rounding).
fn fix28(v: i64) -> u32 {
    (v.wrapping_add(0x800_0000) >> 28) as u32
}

/// `shrd x, y, 16` without rounding (15CB00's cross products).
fn trunc16(v: i64) -> u32 {
    (v >> 16) as u32
}

/// idiv under the game's divide-error handler: a quotient past 32 bits
/// leaves EAX 0 (the divisor is never 0 where these divide).
fn idiv(n: i64, d: u32) -> u32 {
    let d = d as i32 as i64;
    if d == 0 {
        return 0;
    }
    match n.checked_div(d) {
        Some(q) if q >= i32::MIN as i64 && q <= i32::MAX as i64 => q as u32,
        _ => 0,
    }
}

fn sar(v: u32, n: u32) -> u32 {
    ((v as i32) >> (n & 31)) as u32
}

fn r3(m: &Machine, p: u32) -> (u32, u32, u32) {
    (m.r32(p), m.r32(p.wrapping_add(4)), m.r32(p.wrapping_add(8)))
}

fn w3(m: &mut Machine, p: u32, (x, y, z): (u32, u32, u32)) {
    m.w32(p, x);
    m.w32(p.wrapping_add(4), y);
    m.w32(p.wrapping_add(8), z);
}

/// 137000(a, b, c, out): the rotation matrix for headings a, b, c (each
/// & 7FFh), 1.0 = 1 << 28, nine dwords at `out`.
pub fn rotation(m: &mut Machine, a: u32, b: u32, c: u32, out: u32) {
    let s = |m: &Machine, x: u32| m.r32(SIN + (x & 0x7FF) * 4);
    let k = |m: &Machine, x: u32| m.r32(COS + (x & 0x7FF) * 4);
    let t1 = fix28(mul(s(m, c), s(m, b)));
    m.w32(ROT_T, t1);
    let t2 = fix28(mul(s(m, b), k(m, c)));
    m.w32(ROT_T + 4, t2);
    let t3 = fix28(mul(s(m, a), k(m, b)));
    m.w32(ROT_T + 8, t3);
    let v0 = fix28(mul(s(m, a), m.r32(ROT_T)).wrapping_add(mul(k(m, c), k(m, b))));
    m.w32(out, v0);
    let v1 = fix28(mul(s(m, c).wrapping_neg(), k(m, a)));
    m.w32(out + 4, v1);
    let v2 = fix28(mul(s(m, c), m.r32(ROT_T + 8))).wrapping_sub(m.r32(ROT_T + 4));
    m.w32(out + 8, v2);
    let v3 = fix28(mul(s(m, a).wrapping_neg(), m.r32(ROT_T + 4)).wrapping_add(mul(s(m, c), k(m, b))));
    m.w32(out + 0xC, v3);
    let v4 = fix28(mul(k(m, a), k(m, c)));
    m.w32(out + 0x10, v4);
    let v5 = fix28(mul(k(m, c).wrapping_neg(), m.r32(ROT_T + 8))).wrapping_sub(m.r32(ROT_T));
    m.w32(out + 0x14, v5);
    let v6 = fix28(mul(s(m, b), k(m, a)));
    m.w32(out + 0x18, v6);
    let v7 = s(m, a);
    m.w32(out + 0x1C, v7);
    let v8 = fix28(mul(k(m, a), k(m, b)));
    m.w32(out + 0x20, v8);
}

/// 13749E(x, y, z, mat): the vector through the matrix (rows).
pub fn turn(m: &Machine, x: u32, y: u32, z: u32, mat: u32) -> (u32, u32, u32) {
    let (a, b, c) = (x.wrapping_shl(4), y.wrapping_shl(4), z.wrapping_shl(4));
    let e = |i: u32| m.r32(mat + 4 * i);
    let rx = hi(mul(a, e(0))).wrapping_add(hi(mul(b, e(1)))).wrapping_add(hi(mul(c, e(2))));
    let ry = hi(mul(a, e(3))).wrapping_add(hi(mul(b, e(4)))).wrapping_add(hi(mul(c, e(5))));
    let rz = hi(mul(c, e(8))).wrapping_add(hi(mul(a, e(6)))).wrapping_add(hi(mul(b, e(7))));
    (rx, ry, rz)
}

/// 137514(x, y, z, mat): the vector through the transpose (columns).
pub fn turn_back(m: &Machine, x: u32, y: u32, z: u32, mat: u32) -> (u32, u32, u32) {
    let (a, b, c) = (x.wrapping_shl(4), y.wrapping_shl(4), z.wrapping_shl(4));
    let e = |i: u32| m.r32(mat + 4 * i);
    let rx = hi(mul(a, e(0))).wrapping_add(hi(mul(b, e(3)))).wrapping_add(hi(mul(c, e(6))));
    let ry = hi(mul(a, e(1))).wrapping_add(hi(mul(b, e(4)))).wrapping_add(hi(mul(c, e(7))));
    let rz = hi(mul(c, e(8))).wrapping_add(hi(mul(a, e(2)))).wrapping_add(hi(mul(b, e(5))));
    (rx, ry, rz)
}

/// 15D170 / 15D1B7(a, b, out, rows, inner, cols, shift): the matrix
/// product, each sum's low dword of `>> shift` (15D1B7, its inner loop); strides kept at 15D1E9.. as the
/// original keeps them.
#[allow(clippy::too_many_arguments)]
pub fn product(m: &mut Machine, a: u32, b: u32, out: u32, rows: u32, inner: u32, cols: u32, shift: u32) {
    m.w32(0x15_D1E9, inner.wrapping_shl(2));
    m.w32(0x15_D1ED, cols.wrapping_shl(2));
    m.w32(0x15_D1F1, shift);
    let (mut esi, mut ebx) = (a, out);
    let mut rows = rows;
    loop {
        let (mut edi, mut eb) = (b, ebx);
        let mut c = cols;
        loop {
            let (mut p, mut q) = (esi, edi);
            let mut sum = 0i64;
            let mut k = inner;
            loop {
                sum = sum.wrapping_add(mul(m.r32(p), m.r32(q)));
                p = p.wrapping_add(4);
                q = q.wrapping_add(m.r32(0x15_D1ED));
                k = k.wrapping_sub(1);
                if k == 0 || m.faulted() {
                    break;
                }
            }
            // shrd ebp, ebx, cl: the low dword of the 64-bit sum >> cl
            let cl = m.r32(0x15_D1F1) & 31;
            m.w32(eb, ((sum as u64) >> cl) as u32);
            edi = edi.wrapping_add(4);
            eb = eb.wrapping_add(4);
            c = c.wrapping_sub(1);
            if c == 0 || m.faulted() {
                break;
            }
        }
        esi = esi.wrapping_add(m.r32(0x15_D1E9));
        ebx = ebx.wrapping_add(m.r32(0x15_D1ED));
        rows = rows.wrapping_sub(1);
        if rows == 0 || m.faulted() {
            return;
        }
    }
}

/// 15D2EC(from, to): the 3x3 matrix copied, transposed.
pub fn transpose(m: &mut Machine, from: u32, to: u32) {
    for i in 0..9 {
        let v = m.r32(from + 4 * i);
        m.w32(to + 4 * i, v);
    }
    for (a, b) in [(4, 0xC), (8, 0x18), (0x14, 0x1C)] {
        let (x, y) = (m.r32(to + a), m.r32(to + b));
        m.w32(to + b, x);
        m.w32(to + a, y);
    }
}

/// 14BD94(x, y, z): XnGine's length: the largest |component| plus a
/// quarter of the others.
pub fn length(x: u32, y: u32, z: u32) -> u32 {
    let abs = |v: u32| if (v as i32) < 0 { v.wrapping_neg() } else { v };
    let (mut a, mut d, mut b) = (abs(x), abs(y), abs(z));
    if a as i32 >= d as i32 {
        if b as i32 >= a as i32 {
            a >>= 2;
            d >>= 2;
        } else {
            d >>= 2;
            b >>= 2;
        }
    } else if b as i32 >= d as i32 {
        a >>= 2;
        d >>= 2;
    } else {
        a >>= 2;
        b >>= 2;
    }
    a.wrapping_add(d).wrapping_add(b)
}

/// 14CA97(c, r, p): r^2 - |p - c|^2, its high dword (sign: the point p
/// within r of c).
fn within(m: &mut Machine, (x, y, z): (u32, u32, u32), r: u32, p: u32) -> u32 {
    m.w32(T40, y);
    m.w32(T44, z);
    let s = mul(m.r32(p).wrapping_sub(x), m.r32(p).wrapping_sub(x))
        .wrapping_add({
            let d = m.r32(p + 4).wrapping_sub(m.r32(T40));
            mul(d, d)
        })
        .wrapping_add({
            let d = m.r32(p + 8).wrapping_sub(m.r32(T44));
            mul(d, d)
        });
    hi(mul(r, r).wrapping_sub(s))
}

/// 14C904(c, r, a, b): the segment a..b (pointers) against the sphere c,
/// r: 1 when either end is inside, else r^2 less the squared distance of
/// c from the segment (32-bit, as the original squares), or -1 when c's
/// foot is outside the segment (or the segment has no length).
pub fn segment_sphere(m: &mut Machine, c: (u32, u32, u32), r: u32, a: u32, b: u32) -> u32 {
    if (within(m, c, r, a) as i32) >= 0 {
        return 1;
    }
    if (within(m, c, r, b) as i32) >= 0 {
        return 1;
    }
    // xchg: esi the second end now
    let (p, q) = (b, a);
    let d0 = c.0.wrapping_sub(m.r32(p));
    m.w32(T48, d0);
    let d1 = c.1.wrapping_sub(m.r32(p + 4));
    m.w32(T48 + 4, d1);
    let d2 = c.2.wrapping_sub(m.r32(p + 8));
    m.w32(T48 + 8, d2);
    let c2 = d2.wrapping_mul(d2).wrapping_add(d0.wrapping_mul(d0).wrapping_add(d1.wrapping_mul(d1)));
    let e0 = m.r32(q).wrapping_sub(m.r32(p));
    m.w32(T48 + 0xC, e0);
    let e1 = m.r32(q + 4).wrapping_sub(m.r32(p + 4));
    m.w32(T48 + 0x10, e1);
    let e2 = m.r32(q + 8).wrapping_sub(m.r32(p + 8));
    m.w32(T48 + 0x14, e2);
    let len = e0.wrapping_mul(e0).wrapping_add(e1.wrapping_mul(e1)).wrapping_add(e2.wrapping_mul(e2));
    if len == 0 {
        return 0xFFFF_FFFF;
    }
    let dot = m.r32(T48)
        .wrapping_mul(m.r32(T48 + 0xC))
        .wrapping_add(m.r32(T48 + 4).wrapping_mul(m.r32(T48 + 0x10)))
        .wrapping_add(m.r32(T48 + 8).wrapping_mul(m.r32(T48 + 0x14)));
    if (dot as i32) < 0 || dot as i32 > len as i32 {
        return 0xFFFF_FFFF;
    }
    let q = idiv(mul(dot, dot), len);
    r.wrapping_mul(r).wrapping_sub(c2.wrapping_sub(q))
}

/// 14C7E5(c, r, a, b): 14C904 in 16.16 (64-bit squares, rounded).
pub fn segment_sphere16(m: &mut Machine, c: (u32, u32, u32), r: u32, a: u32, b: u32) -> u32 {
    if (within(m, c, r, a) as i32) >= 0 {
        return 1;
    }
    if (within(m, c, r, b) as i32) >= 0 {
        return 1;
    }
    let (p, q) = (b, a);
    m.w32(T40, c.1);
    m.w32(T44, c.2);
    let d0 = c.0.wrapping_sub(m.r32(p));
    m.w32(T48, d0);
    let d1 = m.r32(T40).wrapping_sub(m.r32(p + 4));
    m.w32(T48 + 4, d1);
    let d2 = m.r32(T44).wrapping_sub(m.r32(p + 8));
    m.w32(T48 + 8, d2);
    let c2 = fix16(mul(d0, d0).wrapping_add(mul(d1, d1)).wrapping_add(mul(d2, d2)));
    let e0 = m.r32(q).wrapping_sub(m.r32(p));
    m.w32(T48 + 0xC, e0);
    let e1 = m.r32(q + 4).wrapping_sub(m.r32(p + 4));
    m.w32(T48 + 0x10, e1);
    let e2 = m.r32(q + 8).wrapping_sub(m.r32(p + 8));
    m.w32(T48 + 0x14, e2);
    let len = fix16(mul(e0, e0).wrapping_add(mul(e1, e1)).wrapping_add(mul(e2, e2)));
    if len == 0 {
        return 0xFFFF_FFFF;
    }
    let dot = fix16(
        mul(m.r32(T48), m.r32(T48 + 0xC))
            .wrapping_add(mul(m.r32(T48 + 4), m.r32(T48 + 0x10)))
            .wrapping_add(mul(m.r32(T48 + 8), m.r32(T48 + 0x14))),
    );
    if (dot as i32) < 0 || dot as i32 > len as i32 {
        return 0xFFFF_FFFF;
    }
    let q = idiv(mul(dot, dot), len);
    fix16(mul(r, r)).wrapping_sub(c2.wrapping_sub(q))
}

/// 14CA44(c, r, p, r2): (r + r2)^2 - |c - p|^2, its high dword.
pub fn spheres(m: &mut Machine, c: (u32, u32, u32), r: u32, p: u32, r2: u32) -> u32 {
    m.w32(T40, c.1);
    m.w32(T44, c.2);
    let d0 = c.0.wrapping_sub(m.r32(p));
    let d1 = m.r32(T40).wrapping_sub(m.r32(p + 4));
    let d2 = m.r32(T44).wrapping_sub(m.r32(p + 8));
    let s = mul(d0, d0).wrapping_add(mul(d1, d1)).wrapping_add(mul(d2, d2));
    let t = r.wrapping_add(r2);
    hi(mul(t, t).wrapping_sub(s))
}

/// 14C711(n, s, q, r): the sphere at `s` of radius r against the plane
/// through `q` with normal n: r - |n.(s - q)| (16.16 rounded).
pub fn sphere_plane(m: &mut Machine, n: (u32, u32, u32), s: u32, q: u32, r: u32) -> u32 {
    m.w32(T40, n.1);
    m.w32(T44, n.2);
    let v = mul(n.0, m.r32(s).wrapping_sub(m.r32(q)))
        .wrapping_add(mul(m.r32(s + 4).wrapping_sub(m.r32(q + 4)), m.r32(T40)))
        .wrapping_add(mul(m.r32(s + 8).wrapping_sub(m.r32(q + 8)), m.r32(T44)));
    let t = fix16(v);
    let a = if (t as i32) < 0 { t } else { t.wrapping_neg() };
    a.wrapping_add(r)
}

/// 14C2AD(n, a, b, q): the segment a..b (pointers) through the plane of
/// normal n through `q`: (x, y, z, t) the point met and its fraction
/// along a..b (16.16), or t = FFFFFFFFh when both ends lie on one side
/// (or the segment runs nearly along the plane). A segment with no x or z
/// extent takes the vertical case (14C3D9's body from 14C3EC).
pub fn segment_plane(m: &mut Machine, n: (u32, u32, u32), a: u32, b: u32, q: u32) -> (u32, u32, u32, u32) {
    m.w32(T3C, n.0);
    m.w32(T40, n.1);
    m.w32(T44, n.2);
    let vertical = m.r32(b) == m.r32(a) && m.r32(b + 8) == m.r32(a + 8);
    let num = mul(n.0, m.r32(q).wrapping_sub(m.r32(a)))
        .wrapping_add(mul(n.2, m.r32(q + 8).wrapping_sub(m.r32(a + 8))))
        .wrapping_add(mul(m.r32(q + 4).wrapping_sub(m.r32(a + 4)), m.r32(T40)));
    let den = mul(m.r32(q).wrapping_sub(m.r32(b)), m.r32(T3C))
        .wrapping_add(mul(m.r32(q + 4).wrapping_sub(m.r32(b + 4)), m.r32(T40)))
        .wrapping_add(mul(m.r32(q + 8).wrapping_sub(m.r32(b + 8)), m.r32(T44)));
    let fail = (num as u32, hi(num), den as u32, 0xFFFF_FFFF);
    // xor ebp, edx / js: the two ends on the plane's two sides
    if (hi(den) ^ hi(num)) as i32 >= 0 {
        return fail;
    }
    let d = if vertical {
        mul(m.r32(b + 4).wrapping_sub(m.r32(a + 4)), m.r32(T40))
    } else {
        mul(m.r32(b).wrapping_sub(m.r32(a)), m.r32(T3C))
            .wrapping_add(mul(m.r32(b + 4).wrapping_sub(m.r32(a + 4)), m.r32(T40)))
            .wrapping_add(mul(m.r32(b + 8).wrapping_sub(m.r32(a + 8)), m.r32(T44)))
    };
    let dd = fix16(d);
    // sub 8 / +10h / xor / jns: |d| at least 8 (the two signs agree)
    let lo = dd.wrapping_sub(8);
    if (lo ^ lo.wrapping_add(0x10)) as i32 >= 0 {
        // ok
    } else {
        return (fail.0, fail.1, fail.2, 0xFFFF_FFFF);
    }
    let t = idiv(num, dd);
    let along = |m: &Machine, k: u32| fix16(mul(m.r32(b + k).wrapping_sub(m.r32(a + k)), t)).wrapping_add(m.r32(a + k));
    if vertical {
        let y = along(m, 4);
        (m.r32(a), y, m.r32(a + 8), t)
    } else {
        let y = along(m, 4);
        let z = along(m, 8);
        let x = along(m, 0);
        (x, y, z, t)
    }
}

/// 15CB00(p, face, vbase, n): 1 when the point p lies inside the face
/// (its edges' cross products against the normal n all >= 0), else the
/// high dword of the first negative one.
pub fn inside_face(m: &mut Machine, p: (u32, u32, u32), face: u32, vbase: u32, n: u32) -> u32 {
    m.w32(0x15_C518, p.0);
    m.w32(0x15_C51C, p.1);
    m.w32(0x15_C520, p.2);
    m.w32(0x15_CC2E, n);
    m.w32(0x15_CC32, vbase);
    let count = m.r8(face);
    let pairs = m.r32(0x15_C524 + count as u32 * 4);
    let mut k: u32 = 0;
    loop {
        if m.faulted() {
            return 0;
        }
        let ia = m.r32(pairs.wrapping_add(k.wrapping_mul(4)));
        let ib = m.r32(pairs.wrapping_add(k.wrapping_mul(4)).wrapping_add(4));
        let va = m.r32(ia.wrapping_add(face).wrapping_add(8)).wrapping_add(m.r32(0x15_CC32));
        let vb = m.r32(ib.wrapping_add(face).wrapping_add(8)).wrapping_add(m.r32(0x15_CC32));
        let a1 = m.r32(va.wrapping_add(4)).wrapping_sub(m.r32(0x15_C51C));
        m.w32(0x15_C504, a1);
        let b2 = m.r32(vb.wrapping_add(8)).wrapping_sub(m.r32(0x15_C520));
        m.w32(0x15_C514, b2);
        let a2 = m.r32(va.wrapping_add(8)).wrapping_sub(m.r32(0x15_C520));
        m.w32(0x15_C508, a2);
        let b1 = m.r32(vb.wrapping_add(4)).wrapping_sub(m.r32(0x15_C51C));
        m.w32(0x15_C510, b1);
        let cx = trunc16(mul(a1, b2).wrapping_sub(mul(a2, b1)));
        let b0 = m.r32(vb).wrapping_sub(m.r32(0x15_C518));
        m.w32(0x15_C50C, b0);
        let a0 = m.r32(va).wrapping_sub(m.r32(0x15_C518));
        m.w32(0x15_C500, a0);
        let cy = trunc16(mul(b0, m.r32(0x15_C508)).wrapping_sub(mul(a0, m.r32(0x15_C514))));
        let cz = trunc16(mul(m.r32(0x15_C500), m.r32(0x15_C510)).wrapping_sub(mul(m.r32(0x15_C504), m.r32(0x15_C50C))));
        if cx | cy | cz != 0 {
            let nn = m.r32(0x15_CC2E);
            let s = mul(cx, m.r32(nn)).wrapping_add(mul(cy, m.r32(nn.wrapping_add(4)))).wrapping_add(mul(cz, m.r32(nn.wrapping_add(8))));
            if s < 0 {
                return hi(s);
            }
        }
        k = k.wrapping_add(1);
        // cmp dl, [ecx] / jl: signed bytes
        if (k as u8 as i8) >= (m.r8(face) as i8) {
            return 1;
        }
    }
}

/// 15CE7E(c, face, r, vbase): the sphere c, r against the face's edges
/// (each vertex to the next, the last to the first): 1 when one touches,
/// else FFFFFFFFh.
pub fn sphere_edges(m: &mut Machine, c: (u32, u32, u32), face: u32, r: u32, vbase: u32) -> u32 {
    m.w32(0x15_CEDA, vbase);
    let mut n = m.r8(face) as u32;
    let first = face.wrapping_add(8);
    m.w32(0x15_CED6, first);
    let mut e = first;
    loop {
        if m.faulted() {
            return 0;
        }
        let a = m.r32(e).wrapping_add(m.r32(0x15_CEDA));
        let mut next = e.wrapping_add(8);
        if n == 1 {
            next = m.r32(0x15_CED6);
        }
        let b = m.r32(next).wrapping_add(m.r32(0x15_CEDA));
        // 14C7E5 takes the pointers in ESI (a) and EDI (b)
        if (segment_sphere16(m, c, r, a, b) as i32) >= 0 {
            return 1;
        }
        e = e.wrapping_add(8);
        n = n.wrapping_sub(1);
        if n == 0 {
            return 0xFFFF_FFFF;
        }
    }
}

/// 14CAEA(p, q, w, h): the box of width w and height h (both << 8) at
/// `q` against the point p: FFFFFFFFh when p's height is outside the box's
/// band, else (w/2)^2 - the horizontal distance^2 (high dword).
pub fn box_band(m: &Machine, p: (u32, u32, u32), q: u32, w: u32, h: u32) -> u32 {
    let half = sar(h, 1);
    let mut dy = p.1.wrapping_sub(m.r32(q + 4));
    dy = dy.wrapping_sub(half);
    let top = dy.wrapping_add(half).wrapping_add(half);
    if (top ^ dy) as i32 >= 0 {
        return 0xFFFF_FFFF;
    }
    let dx = p.0.wrapping_sub(m.r32(q));
    let dz = p.2.wrapping_sub(m.r32(q + 8));
    let s = mul(dx, dx).wrapping_add(mul(dz, dz));
    let r = sar(w, 1);
    hi(mul(r, r).wrapping_sub(s))
}

/// The plane lists' merge (14A498.. / 14AD0B..): the plane's entries
/// merged into the list kept so far (both high to low, an equal entry
/// dropped), into the other buffer; the buffers then swap.
fn merge(m: &mut Machine, plane: u32, list: u32, list2: u32, count: u32) {
    let mut edi = m.r32(list);
    let mut ebp = m.r16(plane + 0x10) as u32;
    let mut edx = m.r32(count);
    m.w32(count, 0);
    let mut esi = plane + 0x12;
    let mut ecx = m.r32(list2);
    let copy = |m: &mut Machine, from: u32, to: u32| {
        let v = m.r32(from);
        m.w32(to, v);
        let w = m.r16(from + 4);
        m.w16(to + 4, w);
        let c = m.r32(count);
        m.w32(count, c.wrapping_add(1));
    };
    'outer: {
        if edx != 0 {
            loop {
                if m.faulted() {
                    return;
                }
                let a = m.r32(edi);
                let b = m.r32(esi);
                if (a as i32) < (b as i32) {
                    copy(m, esi, ecx);
                    ecx = ecx.wrapping_add(6);
                } else if a != b {
                    copy(m, edi, ecx);
                    edi = edi.wrapping_add(6);
                    ecx = ecx.wrapping_add(6);
                    edx = edx.wrapping_sub(1);
                    if edx != 0 {
                        continue;
                    }
                    break;
                }
                esi = esi.wrapping_add(6);
                ebp = ebp.wrapping_sub(1);
                if ebp != 0 {
                    continue;
                }
                // the rest of the old list
                while edx != 0 {
                    if m.faulted() {
                        return;
                    }
                    copy(m, edi, ecx);
                    edi = edi.wrapping_add(6);
                    ecx = ecx.wrapping_add(6);
                    edx = edx.wrapping_sub(1);
                }
                break 'outer;
            }
        }
        // the rest of the plane's
        while ebp != 0 {
            if m.faulted() {
                return;
            }
            copy(m, esi, ecx);
            esi = esi.wrapping_add(6);
            ecx = ecx.wrapping_add(6);
            ebp = ebp.wrapping_sub(1);
        }
    }
    let (a, b) = (m.r32(list), m.r32(list2));
    m.w32(list, b);
    m.w32(list2, a);
}

fn next_plane(m: &Machine, p: u32) -> u32 {
    let n = m.r16(p + 0x10) as u32;
    p.wrapping_add(n * 6).wrapping_add(0x12)
}

/// 14A300(reference, a, b, mode): the segment a..b (pointers to x, y, z)
/// against the model. None on a fault.
pub fn segment(m: &mut Machine, rf: u32, a: u32, b: u32, mode: u32) -> Option<u32> {
    m.guard(|m| segment_in(m, rf, a, b, mode)).flatten()
}

fn segment_in(m: &mut Machine, rf: u32, a: u32, b: u32, mode: u32) -> Option<u32> {
    m.w32(REF, rf);
    m.w32(SEG_A, a);
    m.w32(SEG_B, b);
    m.w32(MODE, mode);
    let pos = r3(m, rf + 0x20);
    let rad = m.r32(m.r32(rf).wrapping_add(0xC)) >> 8;
    if (segment_sphere(m, pos, rad, a, b) as i32) < 0 {
        return Some(0xFFFF_FFFF);
    }
    if m.r32(MODE) == 2 {
        return Some(0);
    }
    let rf = m.r32(REF);
    let (h0, h1, h2) = r3(m, rf + 0x2C);
    rotation(m, h0, h1, h2, MAT);
    let into = |m: &Machine, p: u32| {
        let rf = m.r32(REF);
        let d = |k: u32| m.r32(p + k).wrapping_sub(m.r32(rf + 0x20 + k)).wrapping_shl(8);
        turn_back(m, d(0), d(4), d(8), MAT)
    };
    let bm = into(m, m.r32(SEG_B));
    w3(m, B_M, bm);
    let am = into(m, m.r32(SEG_A));
    w3(m, A_M, am);
    let mdl = m.r32(m.r32(REF));
    let v = m.r32(mdl + 0x30).wrapping_add(mdl);
    m.w32(V_BASE, v);
    let nb = m.r32(mdl + 0x34).wrapping_add(mdl);
    m.w32(N_BASE, nb);
    m.w32(MODEL, mdl);
    let s = m.r32(SCRATCH_PTR);
    m.w32(LIST, s.wrapping_add(0x2000));
    m.w32(LIST2, s.wrapping_add(0x3000));
    m.w32(LCOUNT, 0);
    m.w32(OUT, s);
    m.w32(s, 0);
    m.w32(OUTP, s.wrapping_add(4));
    let mut p = m.r32(mdl + 0x1C).wrapping_add(mdl);
    let mut planes = m.r32(mdl + 0x20);
    if planes as i32 <= 0 {
        return Some(0);
    }
    loop {
        if m.faulted() {
            return None;
        }
        let c = r3(m, p);
        let r = m.r32(p + 0xC);
        if (segment_sphere16(m, c, r, A_M, B_M) as i32) >= 0 {
            if m.r32(MODE) == 1 {
                return Some(0);
            }
            merge(m, p, LIST, LIST2, LCOUNT);
        }
        p = next_plane(m, p);
        planes = planes.wrapping_sub(1);
        if planes == 0 {
            break;
        }
    }
    let mut n = m.r32(LCOUNT);
    if n == 0 {
        return Some(0xFFFF_FFFF);
    }
    let mut e = m.r32(LIST);
    loop {
        if m.faulted() {
            return None;
        }
        let np = (m.r16(e + 4) as u32).wrapping_mul(3).wrapping_add(m.r32(N_BASE));
        m.w32(NORMAL, np);
        let face = m.r32(MODEL).wrapping_add(m.r32(e));
        let q = m.r32(face + 8).wrapping_add(m.r32(V_BASE));
        let nv = r3(m, np);
        let nv = (nv.0.wrapping_shl(8), nv.1.wrapping_shl(8), nv.2.wrapping_shl(8));
        let (x, y, z, t) = segment_plane(m, nv, A_M, B_M, q);
        m.w32(DEPTH, t);
        if (t as i32) >= 0 {
            let face = m.r32(e).wrapping_add(m.r32(MODEL));
            let (vb, nn) = (m.r32(V_BASE), m.r32(NORMAL));
            if (inside_face(m, (x, y, z), face, vb, nn) as i32) >= 0 {
                let o = m.r32(OUTP);
                let (wx, wy, wz) = turn(m, x, y, z, MAT);
                let rf = m.r32(REF);
                let back = |v: u32, k: u32| sar(v.wrapping_add(0x80), 8).wrapping_add(m.r32(rf + 0x20 + k));
                let pt = (back(wx, 0), back(wy, 4), back(wz, 8));
                w3(m, o, pt);
                let np = m.r32(NORMAL);
                let (n0, n1, n2) = r3(m, np);
                let nw = turn(m, n0, n1, n2, MAT);
                w3(m, o + 0x10, nw);
                let off = m.r32(e);
                m.w32(o + 0xC, off);
                let d = sar(m.r32(DEPTH), 1) as u16;
                m.w16(o + 0x1C, d);
                m.w32(OUTP, o.wrapping_add(0x1E));
                let out = m.r32(OUT);
                let c = m.r32(out);
                m.w32(out, c.wrapping_add(1));
            }
        }
        e = e.wrapping_add(6);
        n = n.wrapping_sub(1);
        if n == 0 {
            break;
        }
    }
    let out = m.r32(OUT);
    Some(if m.r32(out) as i32 >= 1 { out } else { 0xFFFF_FFFF })
}

/// 14AA92(reference, set, mode): the sphere set at `set` (+0 its point,
/// +0Ch its headings, word +18h its count, from +1Ah 10h-byte spheres
/// x, y, z, r about the point) against the model. None on a fault, and
/// for mode 1's broken exit (see the module doc).
pub fn sphere(m: &mut Machine, rf: u32, set: u32, mode: u32) -> Option<u32> {
    m.guard(|m| sphere_in(m, rf, set, mode)).flatten()
}

fn sphere_in(m: &mut Machine, rf: u32, set: u32, mode: u32) -> Option<u32> {
    m.w32(REF, rf);
    m.w32(SET, set);
    m.w32(MODE, mode);
    let mut count = m.r16(set + 0x18) as u32;
    if count == 0 {
        return Some(0xFFFF_FFFF);
    }
    let c = r3(m, set);
    w3(m, CENTRE, c);
    let mut s = set + 0x1A;
    let rad = m.r32(m.r32(rf).wrapping_add(0xC)) >> 8;
    let pos = rf + 0x20;
    let mut keep = m.r32(SCRATCH_PTR).wrapping_add(0x1000);
    let mut met: u32 = 0;
    loop {
        if m.faulted() {
            return None;
        }
        let x = m.r32(s).wrapping_add(m.r32(CENTRE));
        let y = m.r32(s + 4).wrapping_add(m.r32(CENTRE + 4));
        let z = m.r32(s + 8).wrapping_add(m.r32(CENTRE + 8));
        let r = m.r32(s + 0xC);
        if (spheres(m, (x, y, z), r, pos, rad) as i32) >= 0 {
            if m.r32(MODE) == 2 {
                return Some(0);
            }
            m.w32(keep, s);
            keep = keep.wrapping_add(4);
            met = met.wrapping_add(1);
        }
        s = s.wrapping_add(0x10);
        count = count.wrapping_sub(1);
        if count == 0 {
            break;
        }
    }
    if met as i32 <= 0 {
        return Some(0xFFFF_FFFF);
    }
    m.w32(S_COUNT, met);
    let rf = m.r32(REF);
    let (h0, h1, h2) = r3(m, rf + 0x2C);
    rotation(m, h0, h1, h2, MAT);
    transpose(m, MAT, MAT_T);
    let set = m.r32(SET);
    let d = |m: &Machine, k: u32| m.r32(set + k).wrapping_sub(m.r32(rf + 0x20 + k)).wrapping_shl(8);
    let (dx, dy, dz) = (d(m, 0), d(m, 4), d(m, 8));
    let bm = turn(m, dx, dy, dz, MAT_T);
    w3(m, B_M, bm);
    let (h0, h1, h2) = r3(m, set + 0xC);
    rotation(m, h0, h1, h2, MAT_T2);
    product(m, MAT_T, MAT_T2, MAT3, 3, 3, 3, 0x1C);
    if m.faulted() {
        return None;
    }
    let mut src = m.r32(SCRATCH_PTR).wrapping_add(0x1000);
    let mut dst = src.wrapping_add(0x400);
    let mut k = m.r32(S_COUNT);
    loop {
        if m.faulted() {
            return None;
        }
        let sp = m.r32(src);
        let (x, y, z) = r3(m, sp);
        let (tx, ty, tz) = turn(m, x.wrapping_shl(8), y.wrapping_shl(8), z.wrapping_shl(8), MAT3);
        let p = (
            tx.wrapping_add(m.r32(B_M)),
            ty.wrapping_add(m.r32(B_M + 4)),
            tz.wrapping_add(m.r32(B_M + 8)),
        );
        w3(m, dst, p);
        let r = m.r32(sp + 0xC).wrapping_shl(8);
        m.w32(dst + 0xC, r);
        dst = dst.wrapping_add(0x10);
        src = src.wrapping_add(4);
        k = k.wrapping_sub(1);
        if k == 0 {
            break;
        }
    }
    let mdl = m.r32(m.r32(REF));
    let v = m.r32(mdl + 0x30).wrapping_add(mdl);
    m.w32(S_VBASE, v);
    let nb = m.r32(mdl + 0x34).wrapping_add(mdl);
    m.w32(S_NBASE, nb);
    m.w32(S_MODEL, mdl);
    let sc = m.r32(SCRATCH_PTR);
    m.w32(S_LIST, sc.wrapping_add(0x2000));
    m.w32(S_LIST2, sc.wrapping_add(0x3000));
    m.w32(S_LCOUNT, 0);
    m.w32(S_OUT, sc);
    m.w32(sc, 0);
    m.w32(S_OUTP, sc.wrapping_add(4));
    let mut p = m.r32(mdl + 0x1C).wrapping_add(mdl);
    let mut planes = m.r32(mdl + 0x20);
    if planes as i32 <= 0 {
        return Some(0);
    }
    loop {
        if m.faulted() {
            return None;
        }
        let pr = m.r32(p + 0xC);
        let mut t = m.r32(SCRATCH_PTR).wrapping_add(0x1400);
        let mut n = m.r32(S_COUNT);
        let mut hit = false;
        loop {
            if m.faulted() {
                return None;
            }
            let c = r3(m, t);
            let r = m.r32(t + 0xC);
            if (spheres(m, c, r, p, pr) as i32) >= 0 {
                hit = true;
                break;
            }
            t = t.wrapping_add(0x10);
            n = n.wrapping_sub(1);
            if n == 0 {
                break;
            }
        }
        if hit {
            if m.r32(MODE) == 1 {
                // 14AEF2: two pops too many, then a return into the
                // caller's stack - no caller passes mode 1
                return None;
            }
            merge(m, p, S_LIST, S_LIST2, S_LCOUNT);
        }
        p = next_plane(m, p);
        planes = planes.wrapping_sub(1);
        if planes == 0 {
            break;
        }
    }
    let mut n = m.r32(S_LCOUNT);
    if n == 0 {
        return Some(0xFFFF_FFFF);
    }
    let mut e = m.r32(S_LIST);
    loop {
        if m.faulted() {
            return None;
        }
        let face = m.r32(S_MODEL).wrapping_add(m.r32(e));
        let q = m.r32(face + 8).wrapping_add(m.r32(S_VBASE));
        let np = (m.r16(e + 4) as u32).wrapping_mul(3).wrapping_add(m.r32(S_NBASE));
        let (n0, n1, n2) = r3(m, np);
        let nv = (n0.wrapping_shl(8), n1.wrapping_shl(8), n2.wrapping_shl(8));
        let mut sp = m.r32(SCRATCH_PTR).wrapping_add(0x1400);
        let mut k = m.r32(S_COUNT);
        loop {
            if m.faulted() {
                return None;
            }
            let r = m.r32(sp + 0xC);
            let mut met = (sphere_plane(m, nv, sp, q, r) as i32) >= 0;
            if met {
                let c = r3(m, sp);
                let face = m.r32(S_MODEL).wrapping_add(m.r32(e));
                let np = (m.r16(e + 4) as u32).wrapping_mul(3).wrapping_add(m.r32(S_NBASE));
                let vb = m.r32(S_VBASE);
                if (inside_face(m, c, face, vb, np) as i32) < 0 {
                    let r = m.r32(sp + 0xC);
                    let vb = m.r32(S_VBASE);
                    met = (sphere_edges(m, c, face, r, vb) as i32) >= 0;
                }
            }
            if met {
                let o = m.r32(S_OUTP);
                let off = m.r32(e);
                m.w32(o + 0xC, off);
                m.w16(o + 0x1C, 0xFFFF);
                let np = (m.r16(e + 4) as u32).wrapping_mul(3).wrapping_add(m.r32(S_NBASE));
                let (n0, n1, n2) = r3(m, np);
                let nw = turn(m, n0, n1, n2, MAT);
                w3(m, o + 0x10, nw);
                m.w32(S_OUTP, o.wrapping_add(0x1E));
                let out = m.r32(S_OUT);
                let c = m.r32(out);
                m.w32(out, c.wrapping_add(1));
                break;
            }
            sp = sp.wrapping_add(0x10);
            k = k.wrapping_sub(1);
            if k == 0 {
                break;
            }
        }
        e = e.wrapping_add(6);
        n = n.wrapping_sub(1);
        if n == 0 {
            break;
        }
    }
    let out = m.r32(S_OUT);
    Some(if m.r32(out) as i32 >= 1 { out } else { 0xFFFF_FFFF })
}

/// 14B1C7 / 14B1E0(at, a, b, size, four, scale, mode): 14B1C7 puts its
/// stack arguments in ESI, EDI, EBP for the body 14B1E0: the box of the picture `size` (archive
/// size >> 7, record & 7Fh) scaled by `scale` / 256 at `at` against the
/// segment a..b. The game passes four 4, scale 0, mode 0.
#[allow(clippy::too_many_arguments)]
pub fn body(m: &mut Machine, h: &mut impl ModelHooks, at: u32, a: u32, b: u32, size: u32, four: u32, scale: u32, mode: u32) -> Option<u32> {
    m.guard(|m| body_in(m, h, at, a, b, size, four, scale, mode)).flatten()
}

#[allow(clippy::too_many_arguments)]
fn body_in(m: &mut Machine, h: &mut impl ModelHooks, at: u32, a: u32, b: u32, size: u32, four: u32, scale: u32, mode: u32) -> Option<u32> {
    m.w32(REF, at);
    m.w32(SEG_A, a);
    m.w32(SEG_B, b);
    m.w32(MODE, mode);
    let rec = h.picture(m, size >> 7, size & 0x7F);
    if m.stopped() {
        return None;
    }
    let ht = sar((m.r16(rec.wrapping_add(6)) as u32).wrapping_mul(scale), 8);
    let wd = sar((m.r16(rec.wrapping_add(4)) as u32).wrapping_mul(scale), 8);
    m.w32(BOX_H, ht);
    m.w32(BOX_W, wd);
    let len = length(sar(ht, 1), sar(wd, 1), 0);
    let r = sar(len, 3).wrapping_add(len);
    let k = (four >> 1) & 0xF;
    let cl = m.r8(SHIFT + k * 2) as u32;
    let up = sar(m.r32(BOX_H), cl).wrapping_sub(sar(m.r32(BOX_H), 1));
    w3(m, CENTRE, (0, up, 0));
    let at = m.r32(REF);
    let c = (m.r32(at), up.wrapping_add(m.r32(at + 4)), m.r32(at + 8));
    let (sa, sb) = (m.r32(SEG_A), m.r32(SEG_B));
    if (segment_sphere(m, c, r, sa, sb) as i32) < 0 {
        return Some(0xFFFF_FFFF);
    }
    if m.r32(MODE) == 2 {
        return Some(0);
    }
    let at = m.r32(REF);
    let local = |m: &Machine, p: u32| {
        let d = |k: u32| {
            m.r32(p + k).wrapping_sub(m.r32(at + k)).wrapping_sub(m.r32(CENTRE + k)).wrapping_shl(8)
        };
        (d(0), d(4), d(8))
    };
    let am = local(m, m.r32(SEG_A));
    w3(m, A_M, am);
    let bm = local(m, m.r32(SEG_B));
    w3(m, B_M, bm);
    let dir = crate::collide::unit(
        m.r32(B_M).wrapping_sub(m.r32(A_M)),
        0,
        m.r32(B_M + 8).wrapping_sub(m.r32(A_M + 8)),
    );
    w3(m, UNIT, dir);
    let (x, y, z, t) = segment_plane(m, dir, A_M, B_M, CENTRE);
    if (t as i32) < 0 {
        return Some(0xFFFF_FFFF);
    }
    m.w32(DEPTH, t);
    let w = m.r32(BOX_W).wrapping_shl(8);
    let hh = m.r32(BOX_H).wrapping_shl(8);
    if (box_band(m, (x, y, z), CENTRE, w, hh) as i32) < 0 {
        return Some(0xFFFF_FFFF);
    }
    let s = m.r32(SCRATCH_PTR);
    m.w32(s, 1);
    let o = s.wrapping_add(4);
    let at = m.r32(REF);
    let pt = |v: u32, k: u32, m: &Machine| {
        sar(v.wrapping_add(0x80), 8).wrapping_add(m.r32(at + k)).wrapping_add(m.r32(CENTRE + k))
    };
    let p = (pt(x, 0, m), pt(y, 4, m), pt(z, 8, m));
    w3(m, o, p);
    let (u0, u1, u2) = r3(m, UNIT);
    let nv = |v: u32, k: u32, m: &Machine| sar(v.wrapping_add(0x80), 8).wrapping_add(m.r32(at + k));
    let n = (nv(u0, 0, m), nv(u1, 4, m), nv(u2, 8, m));
    w3(m, o + 0x10, n);
    m.w32(o + 0xC, 0xFFFF_FFFF);
    let d = sar(m.r32(DEPTH), 1) as u16;
    m.w16(o + 0x1C, d);
    Some(s)
}
