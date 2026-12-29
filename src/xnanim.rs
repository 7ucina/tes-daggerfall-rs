//! XnGine's flat animations (C0100..C0320): a creature's (object +2C1h)
//! animation record stepped by its script, once per tick of its rate.
//!
//! The record: +0, +2 the frame (both words), +4 the script's base, +8
//! where the script is (0: stopped), +0Ch the rate (ticks of [1343C0] per
//! step), +0Eh the last step's tick, +10h flags, +12h the wait (FFh: none),
//! +13h, +14h a state asked for (FFh: none), +16h, +17h the state.
//!
//! **C013B** (a frame of it): a state asked for is taken - the script
//! moved to its entry (the word at base + 6 + 2 x state; 8000h: the first
//! entry) - when the script is stopped, is waiting (+12h above 0,
//! signed), or stands on op 3 or 4; then C019C until it carries.
//!
//! **C019C**: stopped, or the tick ([1343C0] / rate) the same as the last
//! step's: carry. Else the tick kept, and a wait counted down (FFh: none
//! kept) or the script run (C01EB) from where it is; no carry.
//!
//! **C01EB** runs ops (the byte; a handler from the table at C0000) until
//! one carries; a negative byte is a frame (-b - 1) and ends the run:
//! - 0: [+3] a random byte in [+1]..[+2] (C02E9 when they differ);
//! - 1: count [base + w+1 + 3] down: on to w+1's op + 4 while it isn't 0;
//! - 2: the flags or'ed with w+1;  3: the frame b+1, the wait b+2 (0: FFh),
//!   carry;  4: to w+1;  5: to base's word +2, kept at +8 (the offset, not
//!   base plus it: the next op is read from there);  6: stopped, carry;
//! - 7: unless a random 0..64h is above b+1, to w+2;  8: to w+3 when the
//!   flags and w+1;  9: the flags' 8000h from b+1;  0Ah: +13h = b+1;
//! - 0Bh: +16h = b+1 (the carry of edi + 2).
//!
//! An op past 0Bh calls the table's data (the seed at C0030, zeros): the
//! port stops the run there (`bound_stop`) - no script does that. A script
//! that loops without a frame never returns: bounded at `STEPS` ops.

use crate::machine::Machine;
use crate::random::udiv0;

const CLOCK: u32 = 0x13_43C0;
/// C0307's seed.
const SEED: u32 = 0xC_0030;
const TABLE: u32 = 0xC_0000;
/// Ops one run may take before the port gives up (harness: bound.count at
/// C01EB).
pub const STEPS: u32 = 10_000;

/// C0307: the next random word.
fn next(m: &mut Machine) -> u16 {
    let v = m.r16(SEED).wrapping_mul(0x5E5).wrapping_add(0x29);
    m.w16(SEED, v);
    v
}

/// C02E9: a random byte in lo..=hi (8 bits; a range of 256 divides by 0,
/// which the game's handler skips with EDX 0: 0).
fn random(m: &mut Machine, lo: u8, hi: u8) -> u8 {
    let a = next(m) & 0x7F;
    let d = hi.wrapping_sub(lo).wrapping_add(1) as u16;
    if d == 0 {
        return 0;
    }
    lo.wrapping_add((a % d) as u8)
}

/// C010F: the animation record `a` cleared: its frame, flags and wait, and
/// the script stopped (+8 0). The state asked for (+14h) stays.
pub fn reset(m: &mut Machine, a: u32) {
    m.w8(a + 0x13, 0xFF);
    m.w16(a + 2, 0);
    m.w16(a, 0);
    m.w16(a + 0x10, 0);
    m.w8(a + 0x12, 0);
    m.w8(a + 0x15, 0);
    m.w8(a + 0x16, 0);
    m.w32(a + 8, 0);
}

/// C013B: a frame of the animation record `a`.
pub fn step(m: &mut Machine, a: u32) {
    let state = m.r8(a + 0x14);
    if state != 0xFF {
        let at = m.r32(a + 8);
        let take = at == 0 || (m.r8(a + 0x12) as i8) > 0 || matches!(m.r8(at), 3 | 4);
        if take {
            m.w8(a + 0x12, 0);
            m.w8(a + 0x17, state);
            let base = m.r32(a + 4);
            let mut w = m.r16(base.wrapping_add(6).wrapping_add(state as u32 * 2)) as u32;
            if w == 0x8000 {
                w = m.r16(base.wrapping_add(6)) as u32;
            }
            m.w32(a + 8, w.wrapping_add(base));
            m.w8(a + 0x14, 0xFF);
        }
    }
    while !tick(m, a) {
        if m.stopped() {
            return;
        }
    }
}

/// C019C: true where it carries (see the module doc).
fn tick(m: &mut Machine, a: u32) -> bool {
    if m.r32(a + 8) == 0 {
        return true;
    }
    let t = udiv0(m.r32(CLOCK), m.r16(a + 0xC) as u32) as u16;
    if t == m.r16(a + 0xE) {
        return true;
    }
    m.w16(a + 0xE, t);
    let wait = m.r8(a + 0x12);
    if wait == 0xFF {
        return false;
    }
    if wait != 0 {
        m.w8(a + 0x12, wait - 1);
        return false;
    }
    let at = run(m, a, m.r32(a + 8));
    m.w32(a + 8, at);
    false
}

/// C01EB: the script from `at`; where it ended.
fn run(m: &mut Machine, a: u32, mut at: u32) -> u32 {
    loop {
        if m.count_bound(0xC_01EB, STEPS) || m.stopped() {
            return at;
        }
        let op = m.r8(at) as i8;
        if op < 0 {
            let f = (op as i16).wrapping_neg().wrapping_sub(1) as u16;
            m.w16(a + 2, f);
            m.w16(a, f);
            return at.wrapping_add(1);
        }
        let b1 = m.r8(at.wrapping_add(1));
        let w1 = m.r16(at.wrapping_add(1)) as u32;
        let base = m.r32(a + 4);
        let carry = match m.r32(TABLE + op as u32 * 4) {
            0xC_020A => {
                let hi = m.r8(at.wrapping_add(2));
                let v = if b1 != hi { random(m, b1, hi) } else { b1 };
                m.w8(at.wrapping_add(3), v);
                at = at.wrapping_add(4);
                false
            }
            0xC_0221 => {
                let t = base.wrapping_add(w1);
                let n = m.r8(t.wrapping_add(3)).wrapping_sub(1);
                m.w8(t.wrapping_add(3), n);
                at = if n == 0 { at.wrapping_add(3) } else { t.wrapping_add(4) };
                false
            }
            0xC_023B => {
                m.w16(a + 0x10, m.r16(a + 0x10) | w1 as u16);
                at = at.wrapping_add(3);
                false
            }
            0xC_027F => {
                m.w16(a + 2, b1 as u16);
                m.w16(a, b1 as u16);
                let w = m.r8(at.wrapping_add(2));
                at = at.wrapping_add(3);
                m.w8(a + 0x12, if w == 0 { 0xFF } else { w });
                true
            }
            0xC_029C => {
                at = base.wrapping_add(w1);
                false
            }
            0xC_026B => {
                let off = m.r16(base.wrapping_add(2)) as u32;
                m.w32(a + 8, off);
                at = off;
                false
            }
            0xC_027B => {
                at = 0;
                true
            }
            0xC_02A7 => {
                if random(m, 0, 0x64) > b1 {
                    at = at.wrapping_add(4);
                } else {
                    at = base.wrapping_add(m.r16(at.wrapping_add(2)) as u32);
                }
                false
            }
            0xC_02C5 => {
                if m.r16(a + 0x10) & w1 as u16 != 0 {
                    at = base.wrapping_add(m.r16(at.wrapping_add(3)) as u32);
                } else {
                    at = at.wrapping_add(5);
                }
                false
            }
            0xC_0253 => {
                let f = m.r16(a + 0x10) & 0x7FFF;
                m.w16(a + 0x10, if b1 != 0 { f | 0x8000 } else { f });
                at = at.wrapping_add(2);
                false
            }
            0xC_0248 => {
                m.w8(a + 0x13, b1);
                at = at.wrapping_add(2);
                false
            }
            0xC_02DF => {
                let (n, c) = at.overflowing_add(2);
                at = n;
                m.w8(a + 0x16, b1);
                c
            }
            _ => {
                m.bound_stop();
                return at;
            }
        };
        if carry {
            return at;
        }
    }
}
