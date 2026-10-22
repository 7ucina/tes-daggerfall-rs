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
