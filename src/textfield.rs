//! The text field the message box types into (the travel map's find
//! prompt, a riddle's answer, the spellmaker's name): 8C566 sets it up on
//! a buffer; the box's loop then runs its frame 8C5C9 (`frame`: the text
//! and its cursor drawn, a key read and applied).
use crate::machine::Machine;

/// XnGine's scan table (as input.rs's KEYS) and the scan code of the
/// last key pressed (its keyboard handler's; 0 at a key let go).
const KEYS: u32 = 0x14_2308;
const KEY_COUNT: u32 = 0x14_2307;
/// The field: a key held over from the last frame (cleared), its buffer,
/// the text as it was (A0h bytes), its length and its room.
const HELD: u32 = 0x1A_9AB0;
pub const BUFFER: u32 = 0x19_5B94;
const BEFORE: u32 = 0x19_0B44;
const LENGTH: u32 = 0x1A_9AAE;
const ROOM: u32 = 0x1A_9AAC;
/// 8C566's source file name for the checked copy (A0AD9, line 79h).
const FILE: u32 = 0x17_6E2C;

/// 142790 (XnGine): the scan table's 80h bytes and the key count cleared.
pub fn flush(m: &mut Machine) {
    for i in 0..0x20 {
        m.w32(KEYS + 4 * i, 0);
    }
    m.w8(KEY_COUNT, 0);
}

/// 8C566: the keys flushed (142790), no key held, `buf` the field's
/// buffer, its text kept as it was (A0AD9 into 190B44, the size noted as
/// A0h), its length (strlen A0DF4) and its room `n` as words.
pub fn open(m: &mut Machine, buf: u32, n: u32) {
    flush(m);
    m.w8(HELD, 0);
    m.w32(BUFFER, buf);
    crate::cstring::strcpy_at(m, BEFORE, m.r32(BUFFER), 0xA0, FILE, 0x79);
    m.w16(LENGTH, crate::cstring::strlen(m, buf) as u16);
    m.w16(ROOM, n as u16);
}

/// The field's x and y (words), the cursor's x and y it notes, the text
/// colour, digits only, the answer to enter (atoi of the text).
const AT_X: u32 = 0x19_5F36;
const AT_Y: u32 = 0x19_5F38;
const CURSOR_X: u32 = 0x14_2928;
const CURSOR_Y: u32 = 0x14_292C;
const COLOUR: u32 = 0x12_B508;
const DIGITS: u32 = 0x1A_9AB0;
pub const NUMBER: u32 = 0x19_5B8C;
/// XnGine: its keyboard handler installed, the shift bits (1 left, 2
/// right shift), its key tables' pointer (80h unshifted, 80h shifted),
/// the font's height, the clip's right edge.
const HANDLER: u32 = 0x14_2306;
const SHIFTS: u32 = 0x14_2388;
const KEY_TABLES: u32 = 0x14_2393;
const FONT_HEIGHT: u32 = 0x12_DA44;
const CLIP_RIGHT: u32 = 0x14_2948;
/// The BIOS clock (bit 2 shows the cursor).
const CLOCK: u32 = 0x46C;
/// 8C6E9's answers: nothing yet, escape.
const GOING_ON: u32 = 0x8765_4321;
const ESCAPED: u32 = 0x8000;

/// 1427A8: XnGine's last key [142307] (its scan code) through its key
/// tables (shifted with either shift down), the key taken (0). Without
/// its keyboard handler the BIOS is asked (int 16h): no key, 0.
pub fn last_key(m: &mut Machine) -> u8 {
    if m.r8(HANDLER) == 0 {
        return 0;
    }
    let k = m.r8(KEY_COUNT) as u32;
    if k == 0 {
        m.w8(KEY_COUNT, 0);
        return 0;
    }
    let shift = (m.r32(SHIFTS) & 3 != 0) as u32;
    let c = m.r8((k - 1).wrapping_add(m.r32(KEY_TABLES)).wrapping_add(shift << 7));
    m.w8(KEY_COUNT, 0);
    c
}

/// 8C462: the key typed: XnGine's last key's character, else the
/// arrows held - left 80h, right 81h, home 83h, end 82h - else 0.
pub fn key(m: &mut Machine) -> u8 {
    let c = last_key(m);
    if c != 0 {
        c
    } else if m.r8(KEYS + 0x4B) != 0 {
        0x80
    } else if m.r8(KEYS + 0x4D) != 0 {
        0x81
    } else if m.r8(KEYS + 0x47) != 0 {
        0x83
    } else if m.r8(KEYS + 0x4F) != 0 {
        0x82
    } else {
        0
    }
}

fn len(m: &Machine) -> u32 {
    m.r16(LENGTH) as i16 as u32
}

/// 8C9D2: the width (5A4A9, a signed word) of the text's first `n` bytes
/// (the byte at `n` zeroed meanwhile).
fn width_to(m: &mut Machine, s: u32, n: u32) -> u32 {
    let at = s.wrapping_add(n);
    let kept = m.r8(at);
    m.w8(at, 0);
    let w = crate::talk::text_width(m, s);
    m.w8(at, kept);
    w as u16 as i16 as u32
}

/// 8C6E9: the key `c` applied to the field: backspace (8) and delete
/// (7Fh) close up the text (checked copies, lines D9h and E2h), the
/// arrows, home and end move the cursor, enter (0Dh) answers the text's
/// number (12B3ED, the mouse shown, first; atoi A0D13), escape (1Bh)
/// 8000h (the mouse shown); a character below 80h goes in at the cursor
/// (opening the text up, the checked move at line F5h) while the text is
/// shorter than its room (unsigned), a digit if digits only, and it fits
/// left of the clip's right edge. Anything else: 87654321h, going on.
pub fn edit(m: &mut Machine, h: &mut impl crate::picture::PictureHooks, c: u8) -> u32 {
    let buf = m.r32(BUFFER);
    match c {
        8 => {
            if m.r16(LENGTH) != 0 {
                let n = crate::cstring::strlen(m, buf).wrapping_sub(len(m)).wrapping_add(1);
                let at = len(m).wrapping_add(buf);
                crate::cstring::memcpy_at(m, at.wrapping_sub(1), at, n, FILE, 0xD9, 4);
                m.w16(LENGTH, m.r16(LENGTH).wrapping_sub(1));
            }
        }
        0xD => {
            h.call(m, 0x12_B3ED, &[]);
            return crate::character::atoi(m, m.r32(BUFFER)) as u32;
        }
        0x1B => {
            h.call(m, 0x12_B3ED, &[]);
            return ESCAPED;
        }
        0x7F => {
            if len(m) < crate::cstring::strlen(m, buf) {
                let n = crate::cstring::strlen(m, buf).wrapping_sub(len(m)).wrapping_add(1);
                let at = len(m).wrapping_add(buf);
                crate::cstring::memcpy_at(m, at, at.wrapping_add(1), n, FILE, 0xE2, 4);
            }
        }
        0x80 => {
            if m.r16(LENGTH) != 0 {
                m.w16(LENGTH, m.r16(LENGTH).wrapping_sub(1));
            }
        }
        0x81 => {
            if len(m) < crate::cstring::strlen(m, buf) {
                m.w16(LENGTH, m.r16(LENGTH).wrapping_add(1));
            }
        }
        0x82 => {
            let n = crate::cstring::strlen(m, buf);
            m.w16(LENGTH, n as u16);
        }
        0x83 => m.w16(LENGTH, 0),
        _ => insert(m, c),
    }
    GOING_ON
}

/// 8C6E9's character in at the cursor (see `edit`).
fn insert(m: &mut Machine, c: u8) {
    let buf = m.r32(BUFFER);
    if c >= 0x80 || crate::cstring::strlen(m, buf) >= m.r16(ROOM) as i16 as u32 {
        return;
    }
    if m.r8(DIGITS) != 0 && !(0x30..=0x39).contains(&c) {
        return;
    }
    let w = crate::talk::text_width(m, buf)
        .wrapping_add(crate::text::char_width(m, c))
        .wrapping_add(m.r16(AT_X) as u32);
    if w as i32 >= m.r16(CLIP_RIGHT) as i16 as i32 {
        return;
    }
    if len(m) == crate::cstring::strlen(m, buf) {
        let at = len(m);
        m.w16(LENGTH, m.r16(LENGTH).wrapping_add(1));
        m.w8(m.r32(BUFFER).wrapping_add(at), c);
        m.w8(len(m).wrapping_add(m.r32(BUFFER)), 0);
    } else {
        let n = crate::cstring::strlen(m, buf).wrapping_sub(len(m)).wrapping_add(1);
        let at = len(m).wrapping_add(buf);
        crate::cstring::memmove_at(m, at.wrapping_add(1), at, n, FILE, 0xF5, 4);
        let at = len(m);
        m.w16(LENGTH, m.r16(LENGTH).wrapping_add(1));
        m.w8(at.wrapping_add(m.r32(BUFFER)), c);
    }
}

/// 8C5C9: the field's frame: the cursor's place noted (the text's width
/// to the cursor past the field's x; the field's y) and, while the BIOS
/// clock's bit 2 is set, the cursor drawn as a line the font's height
/// tall (1531F0) in the colour 5 up; the text drawn at the field (5A54A);
/// then the key typed applied. Answers 0 (going on), 1 (enter: its
/// number in [195B8C]) or 2 (escape: the text put back as it was, A0AD9
/// at line 9Dh). None at a fault.
pub fn frame(m: &mut Machine, h: &mut impl crate::picture::PictureHooks) -> Option<u32> {
    m.w8(COLOUR, m.r8(COLOUR).wrapping_add(5));
    let w = width_to(m, m.r32(BUFFER), len(m));
    m.w16(CURSOR_X, (w as u16).wrapping_add(m.r16(AT_X)));
    m.w16(CURSOR_Y, m.r16(AT_Y));
    if m.r8(CLOCK) & 4 != 0 {
        let x = m.r16(CURSOR_X) as i16 as i32;
        let y = m.r16(CURSOR_Y) as i16 as i32;
        let bottom = m.r16(CURSOR_Y).wrapping_add(m.r16(FONT_HEIGHT)).wrapping_sub(1) as i16 as i32;
        crate::xnline::line(m, x, y, x, bottom)?;
    }
    m.w8(COLOUR, m.r8(COLOUR).wrapping_sub(5));
    crate::screen::text(m, m.r16(AT_X) as i16 as i32, m.r16(AT_Y) as i16 as i32, m.r32(BUFFER))?;
    let c = key(m);
    if c == 0 {
        return Some(0);
    }
    let r = edit(m, h, c);
    if m.faulted() {
        return None;
    }
    Some(match r {
        GOING_ON => 0,
        ESCAPED => {
            crate::cstring::strcpy_at(m, m.r32(BUFFER), BEFORE, 4, FILE, 0x9D);
            2
        }
        n => {
            m.w32(NUMBER, n);
            1
        }
    })
}

/// 8C2D7: the editor's own loop (the town map's and the automap's find):
/// the mouse hidden (12B2EB), the keys flushed (142790), `buf` the
/// field's buffer, its text kept as it was (A0AD9 into 190B44 at line
/// 38h), its length and its room `room` as words. Then until a key
/// answers: with no key typed, a frame - the box `x`, `y`, `w`, `h` (as
/// signed words) cleared in colour 0 (144D00), the cursor's place noted,
/// its line (1531F0) in colour 0Ch while the BIOS clock's bit 5 is set,
/// the colour put back, the text drawn at `x`, `y` (5A54A), the frame's
/// end (CDD81(1), CD308, CD31A); a key is applied (8C6E9, `edit`):
/// escape puts the text back (A0AD9 at line 53h) and answers 0, enter
/// the text's number. None at a fault.
#[allow(clippy::too_many_arguments)]
pub fn editor(
    m: &mut Machine,
    h: &mut impl crate::picture::PictureHooks,
    buf: u32,
    x: u32,
    y: u32,
    w: u32,
    ht: u32,
    room: u32,
) -> Option<u32> {
    let sx = |v: u32| v as u16 as i16 as i32;
    h.call(m, 0x12_B2EB, &[]);
    flush(m);
    m.w32(BUFFER, buf);
    crate::cstring::strcpy_at(m, BEFORE, m.r32(BUFFER), 0xA0, FILE, 0x38);
    m.w16(LENGTH, crate::cstring::strlen(m, m.r32(BUFFER)) as u16);
    m.w16(ROOM, room as u16);
    loop {
        if m.faulted() {
            return None;
        }
        let c = key(m);
        if c == 0 {
            let kept = m.r8(COLOUR);
            m.w8(COLOUR, 0);
            h.call(m, 0x14_4D00, &[sx(x) as u32, sx(y) as u32, sx(w) as u32, sx(ht) as u32]);
            m.w8(COLOUR, 0xC);
            let wd = width_to(m, m.r32(BUFFER), len(m));
            m.w16(CURSOR_X, (x as u16).wrapping_add(wd as u16));
            m.w16(CURSOR_Y, y as u16);
            if m.r8(CLOCK) & 0x20 != 0 {
                let cx = m.r16(CURSOR_X) as i16 as i32;
                let cy = m.r16(CURSOR_Y) as i16 as i32;
                let bottom = m.r16(CURSOR_Y).wrapping_add(m.r16(FONT_HEIGHT)).wrapping_sub(1) as i16 as i32;
                crate::xnline::line(m, cx, cy, cx, bottom)?;
            }
            m.w8(COLOUR, kept);
            crate::screen::text(m, sx(x), sx(y), m.r32(BUFFER))?;
            h.call(m, 0xC_DD81, &[1]);
            h.call(m, 0xC_D308, &[]);
            h.call(m, 0xC_D31A, &[]);
            continue;
        }
        let was = m.r16(LENGTH);
        let r = edit(m, h, c);
        if m.faulted() {
            return None;
        }
        match r {
            // an arrow, home or end held: the original passes here, showing
            // nothing, until its keyboard interrupt notes the key let go;
            // once the cursor has got where it goes, the next input is taken
            GOING_ON if c >= 0x80 && m.r16(LENGTH) == was => {
                h.call(m, 0xC_DD81, &[1]);
                if m.stopped() {
                    return None;
                }
            }
            GOING_ON => {}
            ESCAPED => {
                crate::cstring::strcpy_at(m, m.r32(BUFFER), BEFORE, 4, FILE, 0x53);
                return if m.faulted() { None } else { Some(0) };
            }
            n => return Some(n),
        }
    }
}
