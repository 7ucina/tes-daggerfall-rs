//! The save and load screen (loadsave.c 7B222..7B9A0): LOAD00I0.IMG with
//! SAVE00I0.IMG over it when saving; the six slots' thumbnails
//! (savex\image.raw, 4000 bytes each, into [147954]) and names
//! (savex\savename.txt, 20h bytes each, into [195C44]); tab steps the
//! selection, escape leaves, enter acts on the selection; a click on one of
//! the 14 buttons at 187A90 (x0, y0, x1, y1 signed words and a handler,
//! 0Ch each) runs its handler: the slots' pictures and names (7B5AF: the
//! selection), the act (7B624: load, or the name asked in a box and the
//! game saved) and cancel (7B72D).
//!
//! What it reaches by address goes to [`SaveScreenHooks::call`]: 6CB53
//! (a file loaded: name, 0), 9DC59 (open: path, 200h), A00CB (read:
//! handle, buffer, size), 9DEA7 (close), 12B136 (the mouse read), 69938
//! (sound, source, volume), CDD81 (the frame shown; the hook may stop the
//! machine), 3EC2A (the box: text, 2), 7A638 (save: slot, name) and
//! 7A983 (load: slot).
use crate::machine::Machine;
use crate::{cstring, heap, input, printf, screen, textfield, xnline};

pub trait SaveScreenHooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

const LOADSAVE_C: u32 = 0x17_6884;
const FREED: u32 = 0x9797_9797;
/// The load screen's picture and the save one's.
pub const LOAD_PIC: u32 = 0x19_5BE8;
pub const SAVE_PIC: u32 = 0x19_5B5C;
/// The six names (20h bytes each) and, past them, the box's text (at
/// +D6D8h).
pub const NAMES: u32 = 0x19_5C44;
/// The six thumbnails (4000 bytes each).
pub const THUMBS: u32 = 0x14_7954;
/// The path built (its digit at +4).
const PATH: u32 = 0x19_03A4;
/// The name typed, the format of the box's text and its argument.
pub const TYPED: u32 = 0x19_0FE4;
const FORMAT: u32 = 0x17_69BC;
const PROMPT: u32 = 0x18_46F8;
/// The buttons.
pub const BUTTONS: u32 = 0x18_7A90;
const MOUSE: u32 = 0x12_AC00;
const MOUSE_X: u32 = 0x12_AC04;
const MOUSE_Y: u32 = 0x12_AC06;
/// Enter's "the act" flag during its handler.
const ACTING: u32 = 0x12_AC02;
const HELD: u32 = 0x19_6279;
const ARROW: u32 = 0x19_5BE4;
const SOUND_SOURCE: u32 = 0x19_5AA4;
/// The box's answer (2: cancelled).
const BOX_ANSWER: u32 = 0x19_966C;
/// Cancelled (1) or acted on (0).
pub const CANCELLED: u32 = 0x19_0D16;

fn word(m: &Machine, a: u32) -> i16 {
    m.r16(a) as i16
}

/// Whether the mouse is strictly inside button `i`.
fn inside(m: &Machine, i: u32) -> bool {
    let b = BUTTONS + i * 0xC;
    let (x, y) = (word(m, MOUSE_X), word(m, MOUSE_Y));
    word(m, b) < x && x < word(m, b + 4) && word(m, b + 2) < y && y < word(m, b + 6)
}

/// A slot's column and row: the left three, the right three.
fn row(i: i32) -> i32 {
    i % 3
}

/// 7B222: the screen; `save` nonzero saving. None where the original
/// faults or the hooks stop the machine.
pub fn run(m: &mut Machine, h: &mut impl SaveScreenHooks, save: u32) -> Option<()> {
    let mut done = false;
    let mut used = 0u32;
    let mut sel = 0u32;
    let pic = h.call(m, 0x6_CB53, &[0x17_697F, 0]);
    m.w32(LOAD_PIC, pic);
    let mut local = m.r32(LOAD_PIC);
    let p = h.call(m, 0x6_CB53, &[0x17_698C, 0]);
    m.w32(SAVE_PIC, p);
    cstring::memset_at(m, m.r32(NAMES), 0, 0x100, LOADSAVE_C, 0x35E, 4);
    cstring::strcpy_at(m, PATH, 0x17_6999, 0xA0, LOADSAVE_C, 0x360);
    if m.stopped() {
        return None;
    }
    for i in 0..6u32 {
        m.w8(PATH + 4, 0x30 + i as u8);
        let f = h.call(m, 0x9_DC59, &[PATH, 0x200]);
        if (f as i32) >= 1 {
            let buf = m.r32(THUMBS).wrapping_add(i * 0xFA0);
            h.call(m, 0xA_00CB, &[f, buf, 0xFA0]);
            h.call(m, 0x9_DEA7, &[f]);
            used |= 1 << i;
        }
        if m.stopped() {
            return None;
        }
    }
    cstring::strcpy_at(m, PATH, 0x17_69A9, 0xA0, LOADSAVE_C, 0x36A);
    for i in 0..6u32 {
        m.w8(PATH + 4, 0x30 + i as u8);
        m.w8(m.r32(NAMES).wrapping_add(i << 5), 0);
        let f = h.call(m, 0x9_DC59, &[PATH, 0x200]);
        if (f as i32) >= 1 {
            let buf = m.r32(NAMES).wrapping_add(i << 5);
            h.call(m, 0xA_00CB, &[f, buf, 0x20]);
            h.call(m, 0x9_DEA7, &[f]);
        }
        if m.stopped() {
            return None;
        }
    }
    while !done {
        if input::key_pressed(m, 0xF) != 0 {
            sel = sel.wrapping_add(1);
            if sel == 6 {
                sel = 0;
            }
        }
        if input::key_pressed(m, 1) != 0 {
            done = true;
        }
        draw(m, save, used, sel)?;
        m.w8(HELD, m.r8(MOUSE));
        h.call(m, 0x12_B136, &[]);
        if m.stopped() {
            return None;
        }
        let (x, y) = (word(m, MOUSE_X) as i32, word(m, MOUSE_Y) as i32);
        screen::picture(m, x, y, 10, 10, m.r32(ARROW))?;
        if input::key_pressed(m, 0x1C) != 0 {
            m.w8(ACTING, 1);
            sel = slot(m, h, save, save, sel, used)?;
            m.w8(ACTING, 0);
        } else if m.r8(ACTING) != 0 || (m.r8(MOUSE) != 0 && m.r8(HELD) == 0) {
            for i in 0..0xEu32 {
                if inside(m, i) {
                    let source = m.r32(SOUND_SOURCE);
                    h.call(m, 0x6_9938, &[0xCB, source, 100]);
                    let f = m.r32(BUTTONS + i * 0xC + 8);
                    sel = handler(m, h, f, i, save, sel, used)?;
                }
                if sel == 0xFFFF_FFFF {
                    break;
                }
            }
        }
        h.call(m, 0xC_DD81, &[1]);
        if m.stopped() {
            return None;
        }
        if sel == 0xFFFF_FFFF {
            done = true;
        }
    }
    if local != 0 && local != FREED {
        heap::release(m, local, LOADSAVE_C, 0x39C);
        local = FREED;
    }
    let _ = local;
    let p = m.r32(SAVE_PIC);
    if p != 0 && p != FREED {
        heap::release(m, p, LOADSAVE_C, 0x39D);
        m.w32(SAVE_PIC, FREED);
    }
    (!m.stopped()).then_some(())
}

/// A button's handler by its address (the table's: 7B5AF, 7B624, 7B72D;
/// any other by address, the original's call through the table): the
/// selection after.
fn handler(m: &mut Machine, h: &mut impl SaveScreenHooks, f: u32, i: u32, save: u32, sel: u32, used: u32) -> Option<u32> {
    match f {
        0x7_B5AF => slot(m, h, i, save, sel, used),
        0x7_B624 => act(m, h, save, sel),
        0x7_B72D => Some(cancel(m)),
        _ => {
            let r = h.call(m, f, &[i, save, sel, used]);
            (!m.stopped()).then_some(r)
        }
    }
}

/// 7B5AF(i, save, sel, used): with [12AC02] set (enter) the act on the
/// selection (7B624) and -1; else the slot of button `i` (the pictures
/// and names of the left column, i % 3; of the right, i % 3 + 3).
pub fn slot(m: &mut Machine, h: &mut impl SaveScreenHooks, i: u32, save: u32, sel: u32, _used: u32) -> Option<u32> {
    if m.r8(ACTING) != 0 {
        act(m, h, save, sel)?;
        return Some(0xFFFF_FFFF);
    }
    let i = i as i32;
    Some(if i < 6 { row(i) } else { row(i) + 3 } as u32)
}

/// 7B624(_, save, slot): loading, the game in `slot` loaded (7A983).
/// Saving, its name copied for the field (190FE4), the box's text made
/// ("%s : \xF8" of [1846F8], at [195C44]+D6D8h), the field opened on the
/// name (1Fh) and the box shown (3EC2A, 2): cancelled ([19966C] 2) 0;
/// else the game saved under the name typed (7A638). Then [190D16]
/// cleared and -1.
pub fn act(m: &mut Machine, h: &mut impl SaveScreenHooks, save: u32, slot: u32) -> Option<u32> {
    if save == 0 {
        let loaded = h.call(m, 0x7_A983, &[slot]);
        // fixes::LOAD_SCREEN_BACK: an empty slot loads nothing
        if loaded == 0 && !m.stopped() && m.fix(&crate::fixes::LOAD_SCREEN_BACK) {
            return Some(cancel(m));
        }
    } else {
        let name = m.r32(NAMES).wrapping_add(slot << 5);
        cstring::strcpy_at(m, TYPED, name, 0x800, LOADSAVE_C, 0x3B4);
        m.w8(screen::COLOUR, 0x92);
        let text = m.r32(NAMES).wrapping_add(0xD6D8);
        heap::mc_site(m, LOADSAVE_C, 0x3B7);
        printf::sprintf_args(m, text, FORMAT, &[m.r32(PROMPT)])?;
        let n = cstring::strlen(m, text);
        m.w8(n.wrapping_add(text).wrapping_add(1), 0);
        textfield::flush(m);
        textfield::open(m, TYPED, 0x1F);
        m.w8(HELD, 0);
        m.w8(MOUSE, 0);
        if m.stopped() {
            return None;
        }
        h.call(m, 0x3_EC2A, &[text, 2]);
        if m.stopped() {
            return None;
        }
        if m.r8(BOX_ANSWER) == 2 {
            return Some(0);
        }
        h.call(m, 0x7_A638, &[slot, TYPED]);
    }
    if m.stopped() {
        return None;
    }
    m.w8(CANCELLED, 0);
    Some(0xFFFF_FFFF)
}

/// 7B72D: cancel: [190D16] set; -1.
pub fn cancel(m: &mut Machine) -> u32 {
    m.w8(CANCELLED, 1);
    0xFFFF_FFFF
}

/// 7B75C(save, used, sel): the load screen's picture copied over the
/// screen (A1023), the save one's over it when saving, each used slot's
/// thumbnail (80x50 at x 28h or C8h, y 4 + 41h a row) and name (centred
/// on x 50h or F6h, y 39h + 41h a row, colours 91h and 9Ch), and a frame
/// in colour 92h one pixel round the selection's picture button.
pub fn draw(m: &mut Machine, save: u32, used: u32, sel: u32) -> Option<()> {
    cstring::memcpy_at(m, m.r32(screen::SCREEN), m.r32(LOAD_PIC), 0xFA00, LOADSAVE_C, 0x3D1, 4);
    if m.stopped() {
        return None;
    }
    if save != 0 {
        let p = m.r32(SAVE_PIC);
        let (x, y, w, hh) = (m.r16(p) as i32, m.r16(p + 2) as i32, m.r16(p + 4) as i32, m.r16(p + 6) as i32);
        if m.stopped() {
            return None;
        }
        screen::blit(m, x, y, w, hh, p.wrapping_add(0xC))?;
    }
    for i in 0..6i32 {
        if used & (1 << i) == 0 {
            continue;
        }
        let src = m.r32(THUMBS).wrapping_add((i as u32).wrapping_mul(0xFA0));
        let x = if i < 3 { 0x28 } else { 0xC8 };
        screen::blit(m, x, row(i) * 0x41 + 4, 0x50, 0x32, src)?;
        let s = ((i as u32) << 5).wrapping_add(m.r32(NAMES));
        let tx = if i < 3 { 0x50 } else { 0xF6 };
        let ty = (row(i) * 0x41 + 0x39) as i16 as i32;
        screen::text_centred_in(m, s, tx, ty, 0x91, 0x9C)?;
    }
    let j = if (sel as i32) < 3 { sel } else { sel.wrapping_add(3) };
    let b = BUTTONS.wrapping_add(j.wrapping_mul(0xC));
    m.w8(screen::COLOUR, 0x92);
    let (x0, y0, x1, y1) = (word(m, b), word(m, b + 2), word(m, b + 4), word(m, b + 6));
    if m.stopped() {
        return None;
    }
    m.w16(xnline::PEN_X, x0.wrapping_sub(1) as u16);
    m.w16(xnline::PEN_Y, y0.wrapping_sub(1) as u16);
    let (l, t, r, bo) = (
        x0.wrapping_sub(1) as i32,
        y0.wrapping_sub(1) as i32,
        x1.wrapping_add(1) as i32,
        y1.wrapping_add(1) as i32,
    );
    xnline::line_to(m, r, t)?;
    xnline::line_to(m, r, bo)?;
    xnline::line_to(m, l, bo)?;
    xnline::line_to(m, l, t)?;
    Some(())
}
