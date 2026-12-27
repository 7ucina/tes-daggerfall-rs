//! XnGine's snow C9A89 and rain C9CB9, which sky.rs's 3533F calls outdoors
//! in snow (weather kind 5) or rain (4) after the view is drawn, onto the
//! screen [143550] inside the window 142940 (left), 142944 (top), 142948
//! (right) and [14294C] (the bottom row 3533F sets), rows through the
//! table 142950.
//!
//! **Snow**: the 100 flakes C9BF7 scattered at C7B8B (x and y in 1/64ths,
//! a direction of +-1; xninit::stars) each move by [C5400] (the frame's
//! pace, 64ths) across, wrapping to 8 inside the far side when off the
//! window, and start over at random near the top once at the bottom; each
//! is drawn in colour 70h - the first 50 as 2x2, the rest as a pixel - and
//! falls by its speed ([C7DEB], [C7DE7], [C7DE3] by the same thirds,
//! pace.rs), drifting by [C7DEF] and turning at random (153990 below
//! 400h). A flake started over judges its size by ECX as the start left it
//! (the window's width), not by its place in the list - kept. [C5400] is
//! cleared after.
//!
//! **Rain**: 50 streaks a frame at random places (none kept), each the 30
//! rows of the streak's column C7DF1 drawn down from it, cut at the window's
//! top and not drawn at all where it would cross the bottom. The column is
//! drawn by an unrolled loop C9D89 of 31 entries of 9 bytes (`mov al,
//! [esi+k]; mov [edi+d],al`) with `ret` patched over the entry past the
//! count and put back after: the patch is written here too, so a streak
//! that faults leaves it as the original does.
//!
//! A divide by a window of no width or height is resumed by the game's
//! handler (`random::urem0`). Either routine can go round for ever (a flake
//! wrapped off both sides at once, or started over below the bottom
//! again): after `SPINS` turns of one flake that's `Machine::bound_stop`.

use crate::machine::Machine;
use crate::random::urem0;
use crate::xninit::rng;

const SCREEN: u32 = 0x14_3550;
const LEFT: u32 = 0x14_2940;
const TOP: u32 = 0x14_2944;
const RIGHT: u32 = 0x14_2948;
const BOTTOM: u32 = 0x14_294C;
const ROWS: u32 = 0x14_2950;
/// The flakes (x, y, direction: words) and the frame's pace.
pub const FLAKES: u32 = 0xC_7B8B;
pub const PACE: u32 = 0xC_5400;
/// The fall speeds (small, middle, big flakes) and the drift (a word).
const SPEED_SMALL: u32 = 0xC_7DE3;
const SPEED_MID: u32 = 0xC_7DE7;
const SPEED_BIG: u32 = 0xC_7DEB;
const DRIFT: u32 = 0xC_7DEF;
/// The raindrop's column of 31 bytes, and the unrolled loop drawing it.
pub const STREAK: u32 = 0xC_7DF1;
pub const STREAK_LOOP: u32 = 0xC_9D89;
/// A flake's turns at going round (wrapped or started over) before it's
/// taken for the original's endless loop.
const SPINS: u32 = 0x1_0000;
const COLOUR: u8 = 0x70;

fn row(m: &Machine, y: u32) -> u32 {
    m.r32(ROWS.wrapping_add(y.wrapping_mul(4)))
}

/// C9A89: the snow's frame.
pub fn snow(m: &mut Machine) -> Option<()> {
    let screen = m.r32(SCREEN);
    let mut d = FLAKES;
    for count in (1..=100u32).rev() {
        // ECX: the flake's count, or the width a start-over left in it
        let mut ecx = count;
        let mut spins = 0;
        let (x, y) = loop {
            spins += 1;
            if spins > SPINS {
                m.bound_stop();
                return None;
            }
            let pace = m.r32(PACE);
            m.w16(d, m.r16(d).wrapping_add((pace << 6) as u16));
            let x = (m.r16(d) >> 6) as u32;
            let y = (m.r16(d.wrapping_add(2)) >> 6) as u32;
            let (left, right) = (m.r32(LEFT), m.r32(RIGHT));
            if x as i32 <= left as i32 || x as i32 >= right as i32 {
                // off the window: 8 inside the other side
                let to = if x as i32 <= left as i32 { right.wrapping_sub(8) } else { left.wrapping_add(8) };
                m.w16(d, (to << 6) as u16);
                continue;
            }
            if y >= m.r32(BOTTOM).wrapping_sub(4) {
                // at the bottom: started over at random near the top
                let r = rng(m);
                m.w16(d.wrapping_add(4), if r & 0x20 != 0 { 0xFFFF } else { 1 });
                ecx = m.r32(RIGHT).wrapping_sub(m.r32(LEFT));
                let x = (urem0(r & 0xFFFF, ecx & 0xFFFF) as u16).wrapping_add(m.r16(LEFT));
                m.w16(d, x << 6);
                let r = rng(m);
                let y = (r & 7).wrapping_add(m.r32(TOP));
                m.w16(d.wrapping_add(2), (y as u16) << 6);
                continue;
            }
            break (x, y);
        };
        let at = screen.wrapping_add(row(m, y).wrapping_add(x));
        let size = ecx as u16;
        let speed = if size >= 0x50 {
            SPEED_BIG
        } else if size >= 0x32 {
            SPEED_MID
        } else {
            SPEED_SMALL
        };
        if size >= 0x32 {
            m.w16(at, 0x7070);
            m.w16(at.wrapping_add(0x140), 0x7070);
        } else {
            m.w8(at, COLOUR);
        }
        if m.faulted() {
            return None;
        }
        let speed = m.r32(speed);
        let x = m.r16(d) as u32;
        let y = (m.r16(d.wrapping_add(2)) as u32).wrapping_add(speed);
        let mut drift = m.r16(DRIFT) as u32;
        if (m.r16(d.wrapping_add(4)) as i16) < 0 {
            drift = drift.wrapping_neg();
        }
        if (rng(m) as u16) < 0x400 {
            m.w16(d.wrapping_add(4), m.r16(d.wrapping_add(4)).wrapping_neg());
            drift = drift.wrapping_neg();
        }
        m.w16(d, x.wrapping_add(drift) as u16);
        m.w16(d.wrapping_add(2), y as u16);
        d = d.wrapping_add(6);
    }
    m.w32(PACE, 0);
    Some(())
}

/// C9CB9: the rain's frame.
pub fn rain(m: &mut Machine) -> Option<()> {
    for _ in 0..0x32 {
        let r = rng(m);
        let span = (m.r32(BOTTOM).wrapping_sub(m.r32(TOP)) as u16).wrapping_add(0x28);
        let y = (urem0(r & 0xFFFF, span as u32) as u16)
            .wrapping_add(m.r16(TOP))
            .wrapping_sub(0x14);
        let r = rng(m);
        let width = m.r32(RIGHT).wrapping_sub(m.r32(LEFT)) as u16;
        let x = (urem0(r & 0xFFFF, width as u32) as u16).wrapping_add(m.r16(LEFT));
        streak(m, x as i16 as u32, y as i16 as u32)?;
    }
    Some(())
}

/// C9D19: a streak's column down from (x, y): cut at the window's top,
/// not drawn where its 30 rows would reach the bottom.
///
/// The patch reads its address as `n * 9` past the loop: a patch inside
/// the read-ahead of the entries themselves can't happen (n <= 30 lands on
/// an entry's first byte, anything else below the loop).
fn streak(m: &mut Machine, x: u32, y: u32) -> Option<()> {
    let top = m.r32(TOP);
    let (mut src, n, at) = if (y as i32) < top as i32 {
        let cut = top.wrapping_sub(y);
        (STREAK.wrapping_add(cut), 0x1E_u32.wrapping_sub(cut), x.wrapping_add(row(m, top)))
    } else {
        if (y.wrapping_add(0x1E) as i32) >= m.r32(BOTTOM) as i32 {
            return Some(());
        }
        (STREAK, 0x1E, x.wrapping_add(row(m, y)))
    };
    let at = at.wrapping_add(m.r32(SCREEN));
    // `ret` over the entry past the count, the entry's byte put back after;
    // a count off the loop (a streak cut by more than its height) patches
    // below it and runs all 31 entries
    let patch = STREAK_LOOP.wrapping_add(n.wrapping_mul(9));
    let kept = m.r8(patch);
    m.w8(patch, 0xC3);
    if m.faulted() {
        return None;
    }
    let entries = if n <= 0x1E { n } else { 0x1F };
    for k in 0..entries {
        let b = m.r8(src);
        m.w8(at.wrapping_add(k * 0x140), b);
        if m.faulted() {
            return None;
        }
        src = src.wrapping_add(1);
    }
    m.w8(patch, kept);
    (!m.faulted()).then_some(())
}
