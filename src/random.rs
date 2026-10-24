//! The Watcom C library's rand/srand, which the game calls for nearly all
//! its rolls (197 call sites of rand, 77 of srand).

use crate::machine::Machine;

/// Address of the seed (a dword in the data object).
pub const SEED: u32 = 0x18_89F0;

/// 9DC49 srand.
pub fn srand(m: &mut Machine, seed: u32) {
    m.w32(SEED, seed);
}

/// 9DC25 rand: the ANSI LCG, 15 bits out.
pub fn rand(m: &mut Machine) -> u32 {
    let s = m.r32(SEED).wrapping_mul(0x41C6_4E6D).wrapping_add(0x3039);
    m.w32(SEED, s);
    (s >> 16) & 0x7FFF
}

/// 7D6AE (support.c): `lo + rand() % (hi - lo + 1)`, a signed division.
/// An empty range (hi == lo - 1) divides by zero, and the game's
/// divide-error handler (see `div0`) leaves a remainder of 0: `lo`.
/// Always Some (kept an Option for its many callers).
pub fn range(m: &mut Machine, lo: i32, hi: i32) -> Option<i32> {
    let span = hi.wrapping_sub(lo).wrapping_add(1);
    let r = rand(m) as i32;
    Some(lo.wrapping_add(rem0(r, span)))
}

/// The game's divide-error handler (XnGine 149FC8, installed by 149F4C in
/// main's init): a div/idiv by zero is skipped and execution goes on with
/// EAX = EDX = 0 - quotient and remainder both 0. Every division in the
/// ported routines is a form it resumes correctly (tools/divsites.py), so
/// ported code divides with these. (`div0` names the convention.)
/// An idiv whose quotient overflows (i32::MIN / -1) faults the same way
/// and also gives 0.
pub fn div0(a: i32, b: i32) -> i32 {
    a.checked_div(b).unwrap_or(0)
}

/// Signed remainder with the handler's 0 for a zero divisor.
pub fn rem0(a: i32, b: i32) -> i32 {
    a.checked_rem(b).unwrap_or(0)
}

/// Unsigned quotient with the handler's 0 for a zero divisor.
pub fn udiv0(a: u32, b: u32) -> u32 {
    a.checked_div(b).unwrap_or(0)
}

/// Unsigned remainder with the handler's 0 for a zero divisor.
pub fn urem0(a: u32, b: u32) -> u32 {
    a.checked_rem(b).unwrap_or(0)
}
