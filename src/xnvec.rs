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
