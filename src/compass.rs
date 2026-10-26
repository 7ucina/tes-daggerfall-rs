//! The compass 5DB95, which main's loop draws each turn (EAX 0) and the
//! automap (EAX nonzero, from 26E51).
//!
//! **EAX 0**: only with the view the whole screen (bit 0 of the settings
//! word [195BF8]) and no screen up ([196274] 0): the compass's box
//! picture [195D9C] (x, y, w, h words, the pixels at +0Ch) copied to the
//! screen (144F68), then 13 rows of the compass strip [195D88] (142h a
//! row) 41h wide at (FDh, B9h..C5h) from the player's heading ([195AA4]
//! +3, & 7FFh, / 8); and with a quest's target [195A7C] a marker of colour
//! F5h over the strip - five, three and one pixels in rows down from
//! E21Dh - moved along by how far the target's heading (C808D) turns from
//! the player's (62EF7), / 8 and at most 20h, to the side it turns.
//! **EAX nonzero**: the box 250 left and 11 up, the strip at (3, AEh..BAh)
//! from XnGine's camera heading [C23BC].
//!
//! The strip's rows go through the checked memcpy (A1023, line 1B8h or
//! 1CCh of the file named at 175898h). A heading turned not at all leaves
//! 62EF7's side unset - its stack slot stale - but the marker's offset is
//! the turn (0) times that side, so the stale value never shows.

use crate::machine::Machine;

const SETTINGS: u32 = 0x19_5BF8;
const SCREEN_UP: u32 = 0x19_6274;
const BOX: u32 = 0x19_5D9C;
const STRIP: u32 = 0x19_5D88;
const PLAYER: u32 = 0x19_5AA4;
const TARGET: u32 = 0x19_5A7C;
const CAMERA_HEADING: u32 = 0xC_23BC;
const SCREEN: u32 = 0x14_3550;
const FILE: u32 = 0x17_5898;
const MARK: u8 = 0xF5;

/// `x * 32 / 256` as the code divides (towards zero).
fn eighth(x: u32) -> u32 {
    ((x << 5) as i32 / 256) as u32
}

/// 5DB95. None where a copy or the heading faults.
pub fn compass(m: &mut Machine, automap: u32) -> Option<()> {
    let b = m.r32(BOX);
    if automap == 0 {
        if m.r16(m.r32(SETTINGS)) & 1 == 0 || m.r8(SCREEN_UP) != 0 {
            return Some(());
        }
        let (x, y, w, h) = (m.r16(b), m.r16(b.wrapping_add(2)), m.r16(b.wrapping_add(4)), m.r16(b.wrapping_add(6)));
        crate::screen::blit(m, x as i32, y as i32, w as i32, h as i32, b.wrapping_add(0xC))?;
        let off = eighth(m.r16(m.r32(PLAYER).wrapping_add(3)) as u32 & 0x7FF);
        strip(m, 0xB9, 0xC5, 0xFD, off, 0x1B8)?;
        let target = m.r32(TARGET);
        if target == 0 {
            return Some(());
        }
        let p = m.r32(PLAYER);
        let to = crate::text::heading(
            m,
            m.r32(p.wrapping_add(7)),
            m.r32(p.wrapping_add(0xF)),
            m.r32(target.wrapping_add(7)),
            m.r32(target.wrapping_add(0xF)),
        )?;
        let from = m.r16(m.r32(PLAYER).wrapping_add(3)) as i16 as u32;
        let mut side = 0;
        let mut t = eighth(crate::attack::turn(from, to, &mut side));
        if t as i32 > 0x20 {
            t = 0x20;
        }
        let at = t.wrapping_mul(side).wrapping_add(0xE21D);
        for (row, xs) in [(0u32, -2i32..=2), (1, -1..=1), (2, 0..=0)] {
            for dx in xs.rev() {
                let a = m.r32(SCREEN).wrapping_add(at).wrapping_add(row * 0x140).wrapping_add(dx as u32);
                m.w8(a, MARK);
                if m.faulted() {
                    return None;
                }
            }
        }
        Some(())
    } else {
        let (x, y, w, h) = (m.r16(b), m.r16(b.wrapping_add(2)), m.r16(b.wrapping_add(4)), m.r16(b.wrapping_add(6)));
        let x = (x as u32).wrapping_sub(0xFA) as i32;
        let y = (y as u32).wrapping_sub(0xB) as i32;
        crate::screen::blit(m, x, y, w as i32, h as i32, b.wrapping_add(0xC))?;
        let off = eighth(m.r32(CAMERA_HEADING) & 0x7FF);
        strip(m, 0xAE, 0xBA, 3, off, 0x1CC)
    }
}

/// The strip's rows `first..=last` from `off` into the screen at `x`.
fn strip(m: &mut Machine, first: u32, last: u32, x: u32, off: u32, line: u32) -> Option<()> {
    for row in first..=last {
        let dst = m.r32(SCREEN).wrapping_add(row * 0x140 + x);
        let src = m.r32(STRIP).wrapping_add(off).wrapping_add((row - first) * 0x142);
        crate::cstring::memcpy_at(m, dst, src, 0x41, FILE, line, 4);
        if m.faulted() {
            return None;
        }
    }
    Some(())
}
