//! The options screen (options.c 433DA, its opening 4330A, drawing 4359C
//! and closing 434F2): OPTN00I0.IMG over the screen as it was when the
//! screen opened, two check boxes and three sliders from the settings at
//! [195BF8], and ten buttons (the table at 17B790) whose handlers are
//! hooks.
use crate::machine::Machine;
use crate::{cstring, heap, input, screen};

/// What the screen reaches by address: 7EE38, 6CB53 (a file loaded: its
/// name and 0; the block returned), 6B2E2, 69938 (sound, source, volume),
/// a button's handler, and the two spins on escape (4333B, 43500), each
/// standing for the keyboard interrupt letting the key go.
pub trait OptionsHooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

const MODE: u32 = 0x19_6274;
const SHOWN: u32 = 0x19_6272;
const PAUSED: u32 = 0x18_7CA8;
/// The picture (OPTN00I0.IMG: x, y, width, height words, the bytes from
/// +0Ch) and the screen saved under it.
pub const PICTURE: u32 = 0x19_970C;
pub const SAVED: u32 = 0x19_9710;
/// The settings: a word of check boxes (bits 0, 1) and the third slider
/// (high byte), then the first two sliders' words.
pub const SETTINGS: u32 = 0x19_5BF8;
/// The buttons: x0, y0, x1, y1 (signed words, inclusive) and a handler,
/// 0Ch bytes each; 6 and 7 are the check boxes'.
pub const BUTTONS: u32 = 0x17_B790;
const NAME: u32 = 0x17_0EDB;
const OPTIONS_C: u32 = 0x17_0EE8;
const ESCAPE: u32 = input::KEYS + 1;
const MOUSE: u32 = 0x12_AC00;
const HELD: u32 = 0x19_6279;
const SOUND_SOURCE: u32 = 0x19_5AA4;
const FREED: u32 = 0x9797_9797;
/// The spins on escape still down.
pub const SPIN_OPEN: u32 = 0x4_333B;
pub const SPIN_CLOSE: u32 = 0x4_3500;

/// The spin at `at` while escape is down: the hook lets it go; left down
/// the original spins for ever (None).
fn key_wait(m: &mut Machine, h: &mut impl OptionsHooks, at: u32) -> Option<()> {
    if m.r8(ESCAPE) != 0 {
        h.call(m, at, &[]);
    }
    (m.r8(ESCAPE) == 0).then_some(())
}

/// 4330A: open the screen when `forced` (a word) or, with no screen up,
/// on escape (7D068): once escape is let go, 7EE38, the game not paused
/// ([187CA8] 0), mode 7, the picture loaded, shown 1, the screen saved
/// into a new block and 6B2E2. 1 while the mode is 7.
pub fn open(m: &mut Machine, h: &mut impl OptionsHooks, forced: u32) -> Option<u32> {
    if forced as u16 != 0 || (m.r8(MODE) == 0 && input::key_pressed(m, 1) != 0) {
        key_wait(m, h, SPIN_OPEN)?;
        h.call(m, 0x7_EE38, &[]);
        m.w8(PAUSED, 0);
        m.w8(MODE, 7);
        let p = h.call(m, 0x6_CB53, &[NAME, 0]);
        m.w32(PICTURE, p);
        m.w8(SHOWN, 1);
        let s = heap::alloc(m, 64000, OPTIONS_C, 0x78);
        m.w32(SAVED, s);
        cstring::memcpy_at(m, m.r32(SAVED), m.r32(screen::SCREEN), 64000, OPTIONS_C, 0x79, 4);
        if m.faulted() {
            return None;
        }
        h.call(m, 0x6_B2E2, &[]);
    }
    Some((m.r8(MODE) == 7) as u32)
}

/// 434F2: close: once escape is let go, the game unpaused, mode 0, the
/// picture and the saved screen freed, shown 0. Returns 1.
pub fn close(m: &mut Machine, h: &mut impl OptionsHooks) -> Option<u32> {
    key_wait(m, h, SPIN_CLOSE)?;
    m.w8(PAUSED, 1);
    m.w8(MODE, 0);
    let p = m.r32(PICTURE);
    if p != 0 && p != FREED {
        heap::release(m, p, OPTIONS_C, 0xA4);
        m.w32(PICTURE, FREED);
    }
    m.w8(SHOWN, 0);
    let s = m.r32(SAVED);
    if s != 0 && s != FREED {
        heap::release(m, s, OPTIONS_C, 0xA6);
        m.w32(SAVED, FREED);
    }
    Some(1)
}

/// A slider's length: the setting (signed) times 6Ch over 128, toward 0.
fn slider(v: i32) -> u32 {
    (v.wrapping_mul(0x6C) / 128) as i16 as i32 as u32
}

/// 4359C: the saved screen put back, the picture copied at its own x and
/// y, then in F6h a 3 x 3 mark on each set check box (its button's right
/// edge less 5, top plus 3) and each nonzero slider's bar (3 high at x 5Bh;
/// y 40h, 48h, 50h).
pub fn draw(m: &mut Machine) -> Option<()> {
    cstring::memcpy_at(m, m.r32(screen::SCREEN), m.r32(SAVED), 64000, OPTIONS_C, 0xB0, 4);
    if m.faulted() {
        return None;
    }
    let p = m.r32(PICTURE);
    let w = |m: &Machine, at: u32| m.r16(p.wrapping_add(at)) as i32;
    let (x, y, pw, ph) = (w(m, 0), w(m, 2), w(m, 4), w(m, 6));
    screen::blit(m, x, y, pw, ph, p.wrapping_add(0xC))?;
    if m.faulted() {
        return None;
    }
    m.w8(screen::COLOUR, 0xF6);
    let set = m.r32(SETTINGS);
    for k in 0..2u32 {
        if m.r16(set) as u32 & (1 << k) != 0 {
            let b = BUTTONS + (k + 6) * 0xC;
            let x = m.r16(b + 4).wrapping_sub(5) as i16 as i32;
            let y = m.r16(b + 2).wrapping_add(3) as i16 as i32;
            screen::fill(m, x, y, 3, 3)?;
        }
    }
    for (at, y) in [(2u32, 0x40), (4, 0x48)] {
        let v = m.r16(set.wrapping_add(at));
        if v != 0 {
            screen::fill(m, 0x5B, y, slider(v as i16 as i32), 3)?;
        }
    }
    let v = m.r16(set);
    if v & 0xFF00 != 0 {
        screen::fill(m, 0x5B, 0x50, slider((v >> 8) as i32), 3)?;
    }
    Some(())
}

/// 433DA: the options screen's frame: with the screen open (4330A), font
/// 4; escape closes it (434F2); otherwise it is drawn and a click (with no
/// button held from before) on a button sounds CBh and runs the first
/// button's handler whose rectangle holds the mouse.
pub fn frame(m: &mut Machine, h: &mut impl OptionsHooks) -> Option<()> {
    m.guard(|m| frame_body(m, h)).flatten()
}

fn frame_body(m: &mut Machine, h: &mut impl OptionsHooks) -> Option<()> {
    if open(m, h, 0)? == 0 {
        return Some(());
    }
    screen::font_select(m, 4);
    if input::key_pressed(m, 1) != 0 {
        close(m, h)?;
        return Some(());
    }
    draw(m)?;
    if m.r8(MOUSE) == 0 || m.r8(HELD) != 0 {
        return Some(());
    }
    let (mx, my) = (m.r16(MOUSE + 4) as i16, m.r16(MOUSE + 6) as i16);
    for i in 0..10u32 {
        let b = BUTTONS + i * 0xC;
        let w = |m: &Machine, at: u32| m.r16(b + at) as i16;
        if mx >= w(m, 0) && mx <= w(m, 4) && my >= w(m, 2) && my <= w(m, 6) {
            let source = m.r32(SOUND_SOURCE);
            h.call(m, 0x6_9938, &[0xCB, source, 0x64]);
            let handler = m.r32(b + 8);
            h.call(m, handler, &[]);
            return Some(());
        }
    }
    Some(())
}

/// 7EE38: the save's thumbnail - every fourth pixel of every fourth row
/// of the screen [143550], 80 x 50, into [147954] + 5DC0h on. Faults
/// where a read or a write lies past memory.
pub fn thumbnail(m: &mut Machine) -> Option<()> {
    m.guard(|m| {
        let mut at = 0x5DC0u32;
        for y in (0..0xC8u32).step_by(4) {
            for x in (0..0x140u32).step_by(4) {
                let s = m.r32(screen::SCREEN).wrapping_add(y * 0x140 + x);
                let d = at.wrapping_add(m.r32(0x14_7954));
                at = at.wrapping_add(1);
                let v = m.r8(s);
                if m.faulted() {
                    return;
                }
                m.w8(d, v);
                if m.faulted() {
                    return;
                }
            }
        }
    })
}
