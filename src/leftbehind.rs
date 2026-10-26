//! 3C6F1: what a journey would leave behind - before the travel map's
//! journey starts (9C3E7), the world's objects are walked (8E3F7 with
//! 3C610) for the player's things that wouldn't come along, and each
//! one's TEXT.RSC notice is gathered into one text the journey asks about.

use crate::cstring::{strcat_at, strlen};
use crate::machine::Machine;
use crate::text::{TextHooks, load_record};

/// The world's object list (+3Fh, its first child).
const WORLD: u32 = 0x19_5AA0;
/// The work buffer: the notice codes at +EA60h, the text at +D6D8h.
const WORK: u32 = 0x19_5C44;
const CODES: u32 = 0xEA60;
const TEXT: u32 = 0xD6D8;
/// How many codes ([195B84]).
const COUNT: u32 = 0x19_5B84;
/// Something would be left ([1962A2]); the one 75h notice taken ([1962A7]).
const LEAVING: u32 = 0x19_62A2;
const NOTED: u32 = 0x19_62A7;
/// The notices' source file name ("sheet.c"'s for the checked calls) and
/// the line break appended after each.
const SOURCE: u32 = 0x17_0C67;
const BREAK: u32 = 0x17_0D0F;

fn push(m: &mut Machine, code: u8) {
    let n = m.r32(COUNT);
    m.w8(m.r32(WORK).wrapping_add(n).wrapping_add(CODES), code);
    m.w32(COUNT, n.wrapping_add(1));
}

/// 3C610 (8E3F7's routine): for an item (kind 0Bh) whose block's first
/// byte is 80h or more with a word at +1Dh, the first such one notes code
/// 75h; an item under 64h is something left, and noted (its byte + 64h)
/// when it carries flag 8000h at +15h and a word at +1Dh.
pub fn note(m: &mut Machine, o: u32) {
    if m.r8(o) != 0xB {
        return;
    }
    let b = o.wrapping_add(0x47);
    let k = m.r8(b);
    if k >= 0x80 && m.r8(NOTED) == 0 && m.r16(b.wrapping_add(0x1D)) != 0 {
        m.w8(LEAVING, 1);
        push(m, 0x75);
        m.w8(NOTED, 1);
        return;
    }
    if k >= 0x64 {
        return;
    }
    m.w8(LEAVING, 1);
    if m.r16(o.wrapping_add(0x15)) & 0x8000 == 0 || m.r16(b.wrapping_add(0x1D)) == 0 {
        return;
    }
    push(m, k.wrapping_add(0x64));
}

/// 3C6F1: the codes gathered (3C610 over the world's objects); none gives
/// 0. Else the text at [195C44] + D6D8h: each code's TEXT.RSC record (3D412
/// on [195D6C], flags 0, width 136h) appended and freed, a line break after
/// each; a second NUL after the text. Returns the text. None where the
/// original faults, a record's expansion gives None, or the walk is bound.
pub fn left_behind(m: &mut Machine, h: &mut impl TextHooks) -> Option<u32> {
    m.w8(LEAVING, 0);
    m.w8(NOTED, m.r8(LEAVING));
    m.w32(COUNT, 0);
    let first = m.r32(m.r32(WORLD).wrapping_add(0x3F));
    crate::objwalk::walk(m, first, &mut |m, o| {
        note(m, o);
        Some(())
    })?;
    if m.r32(COUNT) == 0 {
        return Some(0);
    }
    let out = m.r32(WORK).wrapping_add(TEXT);
    let mut k = 0u16;
    m.w8(out, k as u8);
    while (k as i16 as i32) < m.r32(COUNT) as i32 {
        if m.faulted() {
            return None;
        }
        let code = m.r8(m.r32(WORK).wrapping_add(k as i16 as i32 as u32).wrapping_add(CODES)) as u32;
        let rec = load_record(m, h, code, 0, 0x136)?;
        strcat_at(m, out, rec, SOURCE, 0x20D, 4);
        if rec != 0 && rec != 0x9797_9797 {
            crate::heap::release(m, rec, SOURCE, 0x20E);
        }
        strcat_at(m, out, BREAK, SOURCE, 0x20F, 4);
        k = k.wrapping_add(1);
    }
    let len = strlen(m, out);
    m.w8(out.wrapping_add(len).wrapping_add(1), 0);
    if m.faulted() {
        return None;
    }
    Some(out)
}
