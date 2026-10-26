//! Per-frame steps scaled by the frame's time [195AB0] (in 1/1000ths of a
//! frame's worth): C9C70, from 1025B every frame, sets the steps XnGine's
//! turning and looking use (C9A89 and its kin read them).
use crate::machine::Machine;

const RATE: u32 = 0x19_5AB0;
/// The full step, half of it and three quarters of it (C7DE3, C7DE7,
/// C7DEB), and a word for the slow step (C7DEF).
pub const STEP: u32 = 0xC_7DEB;
pub const HALF: u32 = 0xC_7DE3;
pub const THREE_QUARTERS: u32 = 0xC_7DE7;
pub const SLOW: u32 = 0xC_7DEF;

/// C9C70: the steps for this frame: [195AB0] * C80h / 1000 (the product
/// to 32 bits, unsigned), its half and three quarters (the full step less
/// a quarter, both by shifts), and the low word of [195AB0] * 500h / 1000.
pub fn speeds(m: &mut Machine) {
    let rate = m.r32(RATE);
    let step = rate.wrapping_mul(0xC80) / 1000;
    m.w32(STEP, step);
    m.w32(HALF, step >> 1);
    m.w32(THREE_QUARTERS, step - (step >> 2));
    m.w16(SLOW, (rate.wrapping_mul(0x500) / 1000) as u16);
}
