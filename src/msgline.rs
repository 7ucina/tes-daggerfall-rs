//! The message lines at the top of the view: 7CBA1 puts a line of text
//! into the first of sixteen free slots, 7CC66 draws the slots each frame
//! (centred on x A0h from y 2, 9 rows apart, in colours 91h with a 9Ch
//! shadow, font 4) and empties the ones whose time is up.
//!
//! The slots: their text (50h bytes each from 1A5428), their pointers at
//! 195BFC and their times at 195B98 (a BIOS tick count, 0 for a free
//! slot). The frame's "Climbing mode" (frame.rs) writes slot 0's pointer
//! and time itself. One more line, [195C3C] until [195BD8], is drawn below
//! the sixteen.
use crate::machine::Machine;

/// The slots' text, 50h bytes each.
pub const TEXT: u32 = 0x1A_5428;
/// The slots' times (0: free) and their text pointers.
pub const TIMES: u32 = 0x19_5B98;
pub const LINES: u32 = 0x19_5BFC;
pub const SLOTS: u32 = 0x10;
/// The extra line's text and time.
const EXTRA: u32 = 0x19_5C3C;
const EXTRA_TIME: u32 = 0x19_5BD8;
/// Bit 0: the lines stay (the times aren't checked).
const FLAGS: u32 = 0x19_40DA;
const TICKS: u32 = 0x46C;
/// 7CBA1's source file name and line for the checked copy (A0AD9).
const FILE: u32 = 0x17_6A10;

/// 7CBA1: `text` into the first free slot (A0AD9, the copy's size noted
/// as 4), shown until 24h ticks from now; the slot's text pointer, or 0
/// when all sixteen are taken.
pub fn line(m: &mut Machine, text: u32) -> u32 {
    for i in 0..SLOTS {
        if m.r32(TIMES + 4 * i) != 0 {
            continue;
        }
        let at = TEXT + 0x50 * i;
        crate::cstring::strcpy_at(m, at, text, 4, FILE, 0x75);
        m.w32(TIMES + 4 * i, m.r32(TICKS).wrapping_add(0x24));
        m.w32(LINES + 4 * i, at);
        return m.r32(LINES + 4 * i);
    }
    0
}

/// 7CC66: font 4; each slot with a time is drawn (7CA85, centred on A0h,
/// colours 91h and 9Ch) at y 2 + 9 x its number, after its time is
/// cleared once the BIOS clock has passed it (unless [1940DA] bit 0); then
/// the extra line likewise at y 146 while [195BD8] is set. None where the
/// font isn't loaded (the original shuts down and exits there) or the
/// drawing faults.
pub fn draw(m: &mut Machine) -> Option<()> {
    if !crate::screen::font_select(m, 4) {
        return None;
    }
    let mut y = 2i32;
    for i in 0..SLOTS {
        let t = TIMES + 4 * i;
        if m.r32(t) != 0 {
            if m.r8(FLAGS) & 1 == 0 && m.r32(TICKS) > m.r32(t) {
                m.w32(t, 0);
            }
            crate::screen::text_centred_in(m, m.r32(LINES + 4 * i), 0xA0, y, 0x91, 0x9C)?;
        }
        y += 9;
    }
    if m.r32(EXTRA_TIME) != 0 {
        if m.r8(FLAGS) & 1 == 0 && m.r32(TICKS) > m.r32(EXTRA_TIME) {
            m.w32(EXTRA_TIME, 0);
        }
        crate::screen::text_centred_in(m, m.r32(EXTRA), 0xA0, y, 0x91, 0x9C)?;
    }
    Some(())
}
