//! XnGine's direction and step between points (C2000, C2043 with its
//! scaling C2143): what a missile flies along and how far it goes a
//! frame. A direction is a 16.16 unit vector quartered (2.14), as
//! 14BDF7 (collide::unit) makes it.

use crate::collide::unit;
use crate::machine::Machine;

/// C2000(from, to, out): the direction from the point at `from` to the
/// point at `to` (each three dwords), 14BDF7's unit vector with each
/// component (+2) >> 2, into `out`; `out` back. The same point: 0, `out`
/// untouched.
pub fn direction(m: &mut Machine, from: u32, to: u32, out: u32) -> Option<u32> {
    m.guard(|m| {
        let (tx, tz, ty) = (m.r32(to), m.r32(to + 8), m.r32(to + 4));
        let x = tx.wrapping_sub(m.r32(from));
        let y = ty.wrapping_sub(m.r32(from + 4));
        let z = tz.wrapping_sub(m.r32(from + 8));
        if x | y | z == 0 {
            return 0;
        }
        let (x, y, z) = unit(x, y, z);
        let q = |v: u32| ((v.wrapping_add(2) as i32) >> 2) as u32;
        m.w32(out, q(x));
        m.w32(out + 4, q(y));
        m.w32(out + 8, q(z));
        out
    })
}

/// C2143(x, y, z, len): the direction scaled by `len` (each component
/// times it, + 2000h, >> 14); None (carry) when `len` is 10000h or more
/// (signed).
pub fn scale(x: u32, y: u32, z: u32, len: u32) -> Option<(u32, u32, u32)> {
    if len as i32 >= 0x10000 {
        return None;
    }
    let s = |v: u32| ((v.wrapping_mul(len).wrapping_add(0x2000) as i32) >> 14) as u32;
    Some((s(x), s(y), s(z)))
}

/// C2043(dir, len, p): the step `len` along the direction at `dir` added
/// to the point at `p`; `p` back, or 0 (nothing added) when `len` is
/// too long.
pub fn step(m: &mut Machine, dir: u32, len: u32, p: u32) -> Option<u32> {
    m.guard(|m| {
        let (y, z, x) = (m.r32(dir + 4), m.r32(dir + 8), m.r32(dir));
        let Some((sx, sy, sz)) = scale(x, y, z, len) else {
            return 0;
        };
        m.w32(p, m.r32(p).wrapping_add(sx));
        m.w32(p + 4, m.r32(p + 4).wrapping_add(sy));
        m.w32(p + 8, m.r32(p + 8).wrapping_add(sz));
        p
    })
}

/// C2088/C20B8 (C2068 stores them): the angles of the vector (x, y, z) -
/// made a unit vector (14BDF7), each component << 12, kept at C1F00.. -
/// as (pitch, yaw): the yaw the arcsine (1371D5) of -x, mirrored about
/// 400h when z is negative, & 7FFh; the pitch the arcsine of -y (2.28)
/// over the yaw's cosine - 10000000h, negative with the product's sign,
/// when |-y| is past the cosine or the cosine is 0; a quotient past 32
/// bits is the divide handler's 0.
pub fn angles(m: &mut Machine, x: u32, y: u32, z: u32) -> (u32, u32) {
    let (x, y, z) = unit(x, y, z);
    let (x, y, z) = (x << 12, y << 12, z << 12);
    m.w32(0xC_1F00, x);
    m.w32(0xC_1F04, y);
    m.w32(0xC_1F08, z);
    let mut a = crate::view::arcsine(m, x.wrapping_neg());
    if (z as i32) < 0 {
        let (r, o) = (a.wrapping_neg() as i32).overflowing_add(0x400);
        a = r as u32;
        if (r < 0) != o {
            a = a.wrapping_add(0x800);
        }
    }
    let yaw = a & 0x7FF;
    let c = m.r32(0x15_0A00 + yaw * 4) as i32;
    let ny = y.wrapping_neg();
    let lo = ny << 28;
    let (sum, carry) = lo.overflowing_add(0x800_0000);
    let hi = ((ny as i32) >> 4).wrapping_add(carry as i32);
    let r = (((((hi as u32 as u64) << 32) | sum as u64) >> 28) as u32 as i32).wrapping_abs();
    let v = if c != 0 && r <= c.wrapping_abs() {
        let n = (((hi as u32 as u64) << 32) | lo as u64) as i64;
        let q = n / c as i64;
        if q < i32::MIN as i64 || q > i32::MAX as i64 { 0 } else { q as u32 }
    } else if (hi as i64 * c as i64) >> 32 < 0 {
        0xF000_0000
    } else {
        0x1000_0000
    };
    (crate::view::arcsine(m, v), yaw)
}

/// `a` times the table dword `t` (signed), the product >> 28 (imul then
/// shld edx, eax, 4): a 4.28 sine or cosine applied.
fn times(a: u32, t: u32) -> u32 {
    (((a as i32 as i64) * (t as i32 as i64)) >> 28) as u32
}

/// CE6D4(v, angle): `v` times the sine at `angle` (the table at 150200,
/// the angle unmasked: any index reads where it lands).
pub fn by_sine(m: &mut Machine, v: u32, angle: u32) -> Option<u32> {
    m.guard(|m| times(v, m.r32(angle.wrapping_mul(4).wrapping_add(0x15_0200))))
}

/// What CE70D adds, as (x, y, z): `len` by the sine and the cosine of the
/// yaw (x and z) and by the sine of the pitch (y), both & 7FFh.
pub fn ahead_by(m: &Machine, pitch: u32, yaw: u32, len: u32) -> [u32; 3] {
    let y = yaw & 0x7FF;
    [
        times(m.r32(0x15_0200 + y * 4), len),
        times(m.r32(0x15_0200 + (pitch & 0x7FF) * 4), len),
        times(m.r32(0x15_0A00 + y * 4), len),
    ]
}

/// CE70D(pitch, yaw, len, p): the point at `p` moved `len` along the
/// headings (`ahead_by`), +8 first, then +0, then +4.
pub fn ahead(m: &mut Machine, pitch: u32, yaw: u32, len: u32, p: u32) -> Option<()> {
    m.guard(|m| {
        let [dx, dy, dz] = ahead_by(m, pitch, yaw, len);
        m.w32(p.wrapping_add(8), m.r32(p.wrapping_add(8)).wrapping_add(dz));
        m.w32(p, m.r32(p).wrapping_add(dx));
        m.w32(p.wrapping_add(4), m.r32(p.wrapping_add(4)).wrapping_add(dy));
    })
}
