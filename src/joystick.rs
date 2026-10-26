//! XnGine's joystick axes (152D00, called once a frame by the walk).
//!
//! The axes' state lives in XnGine's data at 152A00:
//!   01 byte  a joystick present (0: none)
//!   02 byte  its kind (2: digital, no axes worked out)
//!   04, 08   dword the stick's centre, x and y
//!   0C       dword the dead zone
//!   10/14    dword x's least and greatest reading so far
//!   18/1C    dword y's
//!   20, 24   dword the x and y deflections worked out (out)
//!   28, 2C   dword the raw x and y readings
//!   40/44, 48/4C  the second stick's ranges; 50, 54 its deflections
//!     (only zeroed), 58, 5C its raw readings
use crate::machine::Machine;

const J: u32 = 0x15_2A00;

/// x86 `cdq; idiv d` of v, with the game's divide handler: a #DE (zero
/// divisor or a quotient past 32 bits) leaves EAX = 0 and goes on.
fn idiv(v: u32, d: u32) -> u32 {
    let (n, d) = (v as i32 as i64, d as i32 as i64);
    match n.checked_div(d) {
        Some(q) if q >= i32::MIN as i64 && q <= i32::MAX as i64 => q as i32 as u32,
        _ => 0,
    }
}

/// A reading's range widened to take it: [lo] the least, [hi] the
/// greatest (signed).
fn widen(m: &mut Machine, lo: u32, hi: u32, v: u32) {
    if (v as i32) < m.r32(lo) as i32 {
        m.w32(lo, v);
    }
    if (v as i32) > m.r32(hi) as i32 {
        m.w32(hi, v);
    }
}

/// One axis: the reading's distance from the centre, outside the dead
/// zone, scaled by 1000h over the range on its side and clamped to
/// -FFFh..FFFh, added to `out`.
fn axis(m: &mut Machine, v: u32, centre: u32, lo: u32, hi: u32, out: u32) {
    let mut ebp = m.r32(lo);
    let mut eax = v.wrapping_sub(m.r32(centre));
    if eax as i32 >= 0 {
        eax = eax.wrapping_neg();
        ebp = m.r32(hi);
    }
    ebp = ebp.wrapping_sub(m.r32(centre));
    let mut edx = eax;
    if (edx as i32) < 0 {
        edx = edx.wrapping_neg();
    }
    // `sub edx, [0C]; jle`: the signed compare, overflow included
    if (edx as i32 as i64) - (m.r32(J + 0x0C) as i32 as i64) <= 0 {
        return;
    }
    let q = idiv(eax << 12, ebp).wrapping_neg() as i32;
    let q = q.clamp(-0xFFF, 0xFFF);
    m.w32(out, m.r32(out).wrapping_add(q as u32));
}

/// 152D00: the frame's joystick deflections. All four zeroed; with a
/// joystick of axes, each reading widens its range and the first stick's
/// two give its deflections at 152A20/24.
pub fn axes(m: &mut Machine) {
    for o in [0x20, 0x24, 0x50, 0x54] {
        m.w32(J + o, 0);
    }
    if m.r8(J + 2) == 2 || m.r8(J + 1) == 0 {
        return;
    }
    let (x, y) = (m.r32(J + 0x28), m.r32(J + 0x2C));
    let (x2, y2) = (m.r32(J + 0x58), m.r32(J + 0x5C));
    widen(m, J + 0x10, J + 0x14, x);
    widen(m, J + 0x18, J + 0x1C, y);
    widen(m, J + 0x40, J + 0x44, x2);
    widen(m, J + 0x48, J + 0x4C, y2);
    axis(m, x, J + 0x04, J + 0x10, J + 0x14, J + 0x20);
    axis(m, y, J + 0x08, J + 0x18, J + 0x1C, J + 0x24);
}
