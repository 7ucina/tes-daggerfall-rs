//! The player's motion each frame: the frame's time step (7E097), the
//! step bob (77A23) and the walking controller (intrface.c 81425 and its
//! steps), against the original (harness/gen_motion.py).

use crate::machine::Machine;

/// The timer's ticks since the last frame (the timer interrupt adds).
pub const TICKS: u32 = 0x1A_3F40;
/// The frame's time step: [TICKS] x 724h / 256, at most 100.
pub const STEP: u32 = 0x19_5AB0;
/// XnGine's running clock (19 bits).
pub const CLOCK: u32 = 0x13_43C0;
/// The step bob's phase (0..999) and its last value.
const BOB: u32 = 0x1A_4FD0;
const BOB_LAST: u32 = 0x1A_4FD8;
/// The eye's drop for the bob: 10 words at 18767Ch by phase / 100.
const BOB_TABLE: u32 = 0x18_767C;
/// The eye's drop (frame.rs's camera reads it).
pub const BOB_DROP: u32 = 0x19_5D70;
/// Set while the player walks (81EF4: the speed over 2).
pub const WALKING: u32 = 0x19_628E;

/// 7E097: the frame's time step from the ticks the timer counted:
/// [TICKS] x 724h / 256 (rounded toward zero), at most 100, into [STEP];
/// XnGine's clock moves on by it (19 bits) and the ticks go back to 0.
pub fn frame_time(m: &mut Machine) {
    let t = (m.r32(TICKS).wrapping_mul(0x724) as i32) / 256;
    let t = if t > 100 { 100 } else { t };
    m.w32(STEP, t as u32);
    m.w32(CLOCK, m.r32(CLOCK).wrapping_add(t as u32));
    // and word [1343C2], 7: the high word keeps 3 bits
    m.w16(CLOCK + 2, m.r16(CLOCK + 2) & 7);
    m.w32(TICKS, 0);
}

/// 77A23: the step bob. No bob ([BOB_DROP] 0) unless [195BF8]'s word has
/// bit 1, not climbing ([1940DB] bit 20h), not swimming ([19627D]) and the
/// player's +89h without bit 3. Walking ([WALKING]) the phase moves on by
/// the time step; it goes modulo 1000 (a signed remainder), and back to 0
/// when it did not grow and the player stands; the drop is the table's
/// entry for phase / 100.
pub fn step_bob(m: &mut Machine) {
    let flags = m.r16(m.r32(0x19_5BF8)) as u32;
    let player = m.r32(0x19_5BE0);
    if flags & 2 == 0
        || m.r8(0x19_40DB) & 0x20 != 0
        || m.r8(0x19_627D) != 0
        || m.r8(player + 0x89) & 8 != 0
    {
        m.w32(BOB_DROP, 0);
        return;
    }
    if m.r8(WALKING) != 0 {
        m.w32(BOB, m.r32(BOB).wrapping_add(m.r32(STEP)));
    }
    let p = crate::random::rem0(m.r32(BOB) as i32, 1000);
    m.w32(BOB, p as u32);
    if (m.r32(BOB_LAST) as i32) >= p && m.r8(WALKING) == 0 {
        m.w32(BOB, 0);
    }
    let p = m.r32(BOB);
    m.w32(BOB_LAST, p);
    let i = crate::random::div0(p as i32, 100) as u32;
    m.w32(BOB_DROP, m.r32(BOB_TABLE.wrapping_add(i.wrapping_mul(4))));
}
