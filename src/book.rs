//! book.c's text lines, which the logbook (logbook.c) draws through as
//! well: a line is gathered at 1903A4 (its length the word at 190D64,
//! which the buffer runs into after 9C0h bytes) and drawn by 5A13D at the
//! pen ([142928], [14292C]) in [12B508] with a 9Ch shadow, or centred on
//! A0h when [190D66] asks for it. The reader's frame 59C84 reads a page
//! of the open book (59F24) and draws it through the same line.
use crate::machine::Machine;
use crate::screen::{self, text_centred_in, text_in};

/// The line being gathered.
pub const LINE: u32 = 0x19_03A4;
/// Its length, a word (signed where it is used).
pub const LINE_LEN: u32 = 0x19_0D64;
/// A word: the line is centred.
pub const CENTRED: u32 = 0x19_0D66;
/// The pen, two words.
pub const PEN_X: u32 = 0x14_2928;
pub const PEN_Y: u32 = 0x14_292C;

/// A signed word, as an i32.
pub fn sw(m: &Machine, a: u32) -> i32 {
    m.r16(a) as i16 as i32
}

/// End the line: a 0 at its length (sign-extended), the length kept.
pub fn end_line(m: &mut Machine) {
    let i = sw(m, LINE_LEN);
    m.w8(LINE.wrapping_add(i as u32), 0);
}

/// Append byte `b`: the length is stepped first, the byte stored at the
/// old length.
pub fn append(m: &mut Machine, b: u8) {
    let i = m.r16(LINE_LEN);
    m.w16(LINE_LEN, i.wrapping_add(1));
    m.w8(LINE.wrapping_add(i as i16 as u32), b);
}

/// 5A13D: draw the line (7CA85 centred on A0h at the pen's y when
/// [190D66], else 7CA1F at the pen), shadow 9Ch, in the colour [12B508];
/// then the line is emptied and the centring cleared.
pub fn flush(m: &mut Machine) -> Option<()> {
    let colour = m.r8(screen::COLOUR);
    let y = sw(m, PEN_Y);
    if m.r16(CENTRED) != 0 {
        text_centred_in(m, LINE, 0xA0, y, colour, 0x9C)?;
    } else {
        let x = sw(m, PEN_X);
        text_in(m, LINE, x, y, colour, 0x9C)?;
    }
    m.w16(CENTRED, 0);
    m.w16(LINE_LEN, 0);
    m.w8(LINE, 0);
    Some(())
}

/// The book reader's hooks: book.c's picture loader, closing the book,
/// the sound and the buttons.
pub trait ReaderHooks {
    /// 5A1C8: a picture named in the text (after F7h) loaded.
    fn picture(&mut self, m: &mut Machine, name: u32);
    /// 59E2B: a key closes the book.
    fn close(&mut self, m: &mut Machine);
    /// 69938: a sound.
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32);
    /// A button's handler, called with its number.
    fn button(&mut self, m: &mut Machine, handler: u32, n: u32);
}

/// The open book's file handle (a word; none below 1), its page offsets
/// (a dword each), the page shown and how many there are (words).
pub const HANDLE: u32 = 0x19_9D5A;
pub const OFFSETS: u32 = 0x19_9C6C;
pub const PAGE: u32 = 0x19_9D5C;
pub const PAGES: u32 = 0x19_9D60;
pub const BUTTONS: u32 = 0x18_5BE4;
const BACKGROUND: u32 = 0x19_5BE8;
const WORK: u32 = 0x19_5C44;
const SOUND_SOURCE: u32 = 0x19_5AA4;
const BOOK_C: u32 = 0x17_57A8;
/// The page's left margin.
const MARGIN: u16 = 0xA;

/// 59F24: page `n` (a signed word) read from the book (16000 bytes from
/// its offset into the work buffer) and drawn in font 4 from (0Ah, 14h),
/// 91h: 00h draws the line and moves down by the tallest font the line
/// used, 01h draws, F7h names a picture (5A1C8; the name runs to its 0),
/// F9h draws (the line not ended: what lies past it is drawn too) and
/// selects the font in the next byte, FAh sets the colour from the next
/// byte, FBh the pen's x from the next word, FDh centres the line; F6h
/// ends the page, drawing what is gathered when the line's first byte is
/// set.
pub fn page(m: &mut Machine, h: &mut impl ReaderHooks, n: u32) -> Option<()> {
    screen::font_select(m, 4);
    let handle = sw(m, HANDLE) as u32;
    let at = m.r32(OFFSETS).wrapping_add((n as u16 as i16 as u32).wrapping_shl(2));
    let offset = m.r32(at);
    crate::clib::lseek(m, handle, offset, 0);
    crate::clib::read(m, sw(m, HANDLE) as u32, m.r32(WORK), 16000);
    let mut p = m.r32(WORK);
    m.w8(screen::COLOUR, 0x91);
    m.w16(LINE_LEN, 0);
    let mut tallest = m.r16(screen::HEIGHT);
    m.w16(PEN_X, MARGIN);
    m.w16(PEN_Y, 0x14);
    loop {
        if m.stopped() {
            return None;
        }
        let b = m.r8(p);
        match b {
            0xF6 => {
                if m.r8(LINE) != 0 {
                    end_line(m);
                    flush(m)?;
                }
                return Some(());
            }
            0 => {
                p = p.wrapping_add(1);
                end_line(m);
                flush(m)?;
                m.w16(PEN_X, MARGIN);
                m.w16(PEN_Y, m.r16(PEN_Y).wrapping_add(tallest));
                tallest = m.r16(screen::HEIGHT);
            }
            1 => {
                p = p.wrapping_add(1);
                end_line(m);
                flush(m)?;
            }
            0xF7 => {
                h.picture(m, p.wrapping_add(1));
                loop {
                    let c = m.r8(p);
                    p = p.wrapping_add(1);
                    if c == 0 || m.stopped() {
                        break;
                    }
                }
            }
            0xF9 => {
                flush(m)?;
                screen::font_select(m, m.r8(p.wrapping_add(1)) as u32);
                p = p.wrapping_add(2);
                let fh = m.r16(screen::HEIGHT);
                if (tallest as i16) < fh as i16 {
                    tallest = fh;
                }
            }
            0xFA => {
                m.w8(screen::COLOUR, m.r8(p.wrapping_add(1)));
                p = p.wrapping_add(2);
            }
            0xFB => {
                m.w16(PEN_X, m.r16(p.wrapping_add(1)));
                p = p.wrapping_add(3);
            }
            0xFD => {
                m.w16(CENTRED, 1);
                p = p.wrapping_add(1);
            }
            _ => {
                append(m, b);
                p = p.wrapping_add(1);
            }
        }
    }
}

/// 5A337: back a page (sound CDh) unless at the first.
pub fn back(m: &mut Machine, h: &mut impl ReaderHooks) {
    if m.r16(PAGE) != 0 {
        let source = m.r32(SOUND_SOURCE);
        h.sound(m, 0xCD, source, 100);
        m.w16(PAGE, m.r16(PAGE).wrapping_sub(1));
    }
}

/// 5A375: on a page (sound CDh) unless at the last.
pub fn on(m: &mut Machine, h: &mut impl ReaderHooks) {
    if sw(m, PAGE) != sw(m, PAGES).wrapping_sub(1) {
        let source = m.r32(SOUND_SOURCE);
        h.sound(m, 0xCD, source, 100);
        m.w16(PAGE, m.r16(PAGE).wrapping_add(1));
    }
}

/// 59C84: the book reader's frame, while a book is open: [1940D8] bit
/// 4 set, the background copied to the screen (A1023), the page drawn; a
/// pending jump ([190D68], unless [196274] is 8) to a page past the book
/// ([195B8C] not above the pages) sounds CDh and goes to the page before
/// [195B8C] (the jump is cleared either way); a key closes the book;
/// Page Up (49h) and Page Down (51h) turn; with a button held (and
/// [196279] clear) each of the four buttons the mouse is strictly inside
/// sounds CBh and runs its handler.
pub fn frame(m: &mut Machine, h: &mut impl ReaderHooks) -> Option<()> {
    if sw(m, HANDLE) < 1 {
        return Some(());
    }
    m.w8(0x19_40D8, m.r8(0x19_40D8) | 0x10);
    let (scr, back_pic) = (m.r32(screen::SCREEN), m.r32(BACKGROUND));
    crate::cstring::memcpy_at(m, scr, back_pic, 0xFA00, BOOK_C, 0x41, 4);
    if m.stopped() {
        return None;
    }
    page(m, h, sw(m, PAGE) as u32)?;
    if m.r16(0x19_0D68) != 0 && m.r8(0x19_6274) != 8 {
        m.w16(0x19_0D68, 0);
        if sw(m, PAGES) >= m.r32(0x19_5B8C) as i32 {
            let source = m.r32(SOUND_SOURCE);
            h.sound(m, 0xCD, source, 100);
            m.w16(PAGE, m.r16(0x19_5B8C).wrapping_sub(1));
        }
    }
    if m.r8(0x14_2309) != 0 {
        h.close(m);
    }
    if crate::input::key_pressed(m, 0x49) != 0 {
        back(m, h);
    }
    if crate::input::key_pressed(m, 0x51) != 0 {
        on(m, h);
    }
    if m.r8(0x12_AC00) == 0 || m.r8(0x19_6279) != 0 {
        return Some(());
    }
    for i in 0..4u32 {
        let b = BUTTONS + i * 0xC;
        let (x, y) = (m.r16(0x12_AC04) as i16, m.r16(0x12_AC06) as i16);
        let w = |m: &Machine, at: u32| m.r16(b + at) as i16;
        if x > w(m, 0) && x < w(m, 4) && y > w(m, 2) && y < w(m, 6) {
            let source = m.r32(SOUND_SOURCE);
            h.sound(m, 0xCB, source, 100);
            let handler = m.r32(b + 8);
            h.button(m, handler, i);
        }
    }
    Some(())
}
