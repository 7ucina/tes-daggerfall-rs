//! The rumour ticker (rumor.c 13C56, its start 13D2D and stop 13DB6): a
//! line of text scrolled right to left along the screen at y 8Ch, two
//! pixels a frame, in 92h.
//!
//! [196474] points at the text's first character still on the screen
//! (0: no ticker), [196470] is where it is drawn (a signed dword, 140h
//! at the start; below 0 once the first character is partly off the
//! left edge). [178E54] is a heap block to free when the ticker stops
//! (the text itself, when [1940DA] bit 3 asked for that at the start).
use crate::machine::Machine;
use crate::{cstring, heap, screen, text};

pub const TEXT: u32 = 0x19_6474;
pub const X: u32 = 0x19_6470;
pub const OWNED: u32 = 0x17_8E54;
const FLAGS: u32 = 0x19_40DA;
/// The buffer the shown part is copied into.
const LINE: u32 = 0x19_03A4;
const RUMOR_C: u32 = 0x17_02CC;
const FREED: u32 = 0x9797_9797;

fn free_owned(m: &mut Machine, line: u32) {
    let p = m.r32(OWNED);
    if p != 0 && p != FREED {
        heap::release(m, p, RUMOR_C, line);
    }
}

/// 13D2D: start the ticker on `text` at x 140h. The block to free from
/// before goes; the new text is kept to free only with [1940DA] bit 3,
/// which is then cleared.
pub fn start(m: &mut Machine, text: u32) {
    free_owned(m, 0x34);
    let keep = if m.r8(FLAGS) & 8 != 0 { text } else { 0 };
    m.w32(OWNED, keep);
    m.w32(TEXT, text);
    m.w32(X, 0x140);
    m.w8(FLAGS, m.r8(FLAGS) & 0xF7);
}

/// 13DB6: stop the ticker, freeing its block.
pub fn stop(m: &mut Machine) {
    free_owned(m, 0x3E);
    m.w32(OWNED, 0);
    m.w32(TEXT, 0);
}

/// 13C56: one frame of the ticker. As many characters as fit, a quarter
/// of the room right of x (signed, toward 0; at most 50h), are copied
/// (A1023) and drawn at (x, 8Ch) as a word (5A54A); x moves two left.
/// Once the first character's width is less than -x it is passed (x
/// moves right by it); at the text's end the ticker stops. None where
/// the original faults.
pub fn frame(m: &mut Machine) -> Option<()> {
    m.guard(frame_body).flatten()
}

fn frame_body(m: &mut Machine) -> Option<()> {
    if m.r32(TEXT) == 0 {
        return Some(());
    }
    m.w8(screen::COLOUR, 0x92);
    let room = 0x140i32.wrapping_sub(m.r32(X) as i32) / 4;
    let n = room.min(0x50) as u32;
    cstring::memcpy_at(m, LINE, m.r32(TEXT), n, RUMOR_C, 0x23, 0xA0);
    if m.faulted() {
        return None;
    }
    m.w8(LINE.wrapping_add(n), 0);
    screen::text(m, m.r32(X) as u16 as i16 as i32, 0x8C, LINE)?;
    if m.faulted() {
        return None;
    }
    m.w32(X, m.r32(X).wrapping_sub(2));
    let w = text::char_width(m, m.r8(m.r32(TEXT))) as i32;
    if (m.r32(X) as i32).wrapping_neg() > w {
        m.w32(TEXT, m.r32(TEXT).wrapping_add(1));
        m.w32(X, m.r32(X).wrapping_add(w as u32));
    }
    if m.r8(m.r32(TEXT)) == 0 {
        stop(m);
    }
    Some(())
}
