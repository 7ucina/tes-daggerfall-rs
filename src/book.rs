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

/// What opening and closing a book reach by address: 6CB53 (a file
/// loaded: its name and 0; the block returned), 69938 (sound, source,
/// volume), 926AD (2, [195D38], [196288]: back to the inventory), and
/// the spin 59E39 on the key [142309], standing for the keyboard
/// interrupt letting it go.
pub trait BookOpenHooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

/// The pictures a page named (5A1C8; [199D5E] of them).
pub const PICTURES: u32 = 0x19_9C2C;
pub const PICTURE_COUNT: u32 = 0x19_9D5E;
const FREED: u32 = 0x9797_9797;
/// "books\bok%05u.txt", "book00i0.img".
const BOOK_FMT: u32 = 0x17_57AF;
const BOOK_PIC: u32 = 0x17_57C1;
const NAME: u32 = 0x19_03A4;
/// The spin on the key 59E2B waits out.
pub const SPIN_CLOSE: u32 = 0x5_9E39;

/// "books\%s" for a picture's name; "%s : " and the field's codes (F8h,
/// blanks, FCh) for the jump's prompt.
const PICTURE_FMT: u32 = 0x17_57CE;
const JUMP_FMT: u32 = 0x17_57D7;

/// 5A1C8: the picture `name` (after F7h in a page) loaded: book.c's
/// sprintf (A0ED9 at line DAh, A0F5C) of "books\name" into 1903A4 (the line being
/// gathered), loaded by 6CB53(that, 0) into the next of the page's
/// pictures (the count [199D5E] stepped, the slot by its old value
/// sign-extended - no bound). None where it faults.
pub fn picture(m: &mut Machine, h: &mut impl BookOpenHooks, name: u32) -> Option<()> {
    crate::heap::mc_site(m, BOOK_C, 0xDA);
    crate::printf::sprintf_args(m, NAME, PICTURE_FMT, &[name])?;
    let p = h.call(m, 0x6_CB53, &[NAME, 0]);
    let i = m.r16(PICTURE_COUNT);
    m.w16(PICTURE_COUNT, i.wrapping_add(1));
    m.w32(PICTURES.wrapping_add((i as i16 as i32 as u32).wrapping_shl(2)), p);
    if m.faulted() { None } else { Some(()) }
}

/// 5A3BC: the second button, a jump to a page: [12B508] 92h; book.c's
/// sprintf (line 10Ch) of the prompt [17D1E6] into [195C44] +
/// D6D8h, a 0 one past its end, shown in the box (3EC2A(text, 2)); the
/// number field (8C4E4) at the page shown + 1; [190D68] 4 (the frame
/// takes the answer). None where it faults.
pub fn jump(m: &mut Machine, h: &mut impl BookOpenHooks) -> Option<()> {
    m.w8(screen::COLOUR, 0x92);
    let buf = m.r32(WORK).wrapping_add(0xD6D8);
    crate::heap::mc_site(m, BOOK_C, 0x10C);
    let prompt = m.r32(0x17_D1E6);
    crate::printf::sprintf_args(m, buf, JUMP_FMT, &[prompt])?;
    let n = crate::cstring::strlen(m, buf);
    m.w8(n.wrapping_add(buf).wrapping_add(1), 0);
    if m.faulted() {
        return None;
    }
    h.call(m, 0x3_EC2A, &[buf, 2]);
    h.call(m, 0x8_C4E4, &[(sw(m, PAGE) as u32).wrapping_add(1)]);
    m.w16(0x19_0D68, 4);
    if m.faulted() { None } else { Some(()) }
}

/// 5A230: the pictures the pages named freed (line E4h; marked
/// 97979797h), none left.
pub fn free_pictures(m: &mut Machine) {
    let mut i = 0u32;
    while (m.r16(PICTURE_COUNT) as i16 as i32) > i as i32 {
        let at = PICTURES + i * 4;
        let p = m.r32(at);
        if p != 0 && p != FREED {
            crate::heap::release(m, p, BOOK_C, 0xE4);
            m.w32(at, FREED);
        }
        i += 1;
        if m.faulted() {
            return;
        }
    }
    m.w16(PICTURE_COUNT, 0);
}

/// 59B7B: open book `n` (a signed word): "books\bok%05u.txt" opened
/// (6CD6E) into [199D5A], its EAh-byte header read to 199C70, its page
/// count (a word) to [199D60], that many page offsets read into a new
/// block [199C6C] (line 2Bh), BOOK00I0.IMG loaded, the pages' pictures
/// freed, the first page, [190D68] 0, mode 0Bh, shown 1, not paused, and
/// sound EDh.
pub fn open(m: &mut Machine, h: &mut impl BookOpenHooks, n: u32) -> Option<()> {
    crate::heap::mc_site(m, BOOK_C, 0x25);
    crate::printf::sprintf_args(m, NAME, BOOK_FMT, &[n as u16 as i16 as i32 as u32])?;
    let fh = crate::disk::open(m, NAME)?;
    m.w16(HANDLE, fh as u16);
    let fh = m.r16(HANDLE) as i16 as i32 as u32;
    crate::clib::read(m, fh, 0x19_9C70, 0xEA);
    crate::clib::read(m, fh, PAGES, 2);
    let n4 = (m.r16(PAGES) as i16 as i32 as u32).wrapping_shl(2);
    let offsets = crate::heap::alloc(m, n4, BOOK_C, 0x2B);
    m.w32(OFFSETS, offsets);
    let n4 = (m.r16(PAGES) as i16 as i32 as u32).wrapping_shl(2);
    crate::clib::read(m, fh, m.r32(OFFSETS), n4);
    let p = h.call(m, 0x6_CB53, &[BOOK_PIC, 0]);
    m.w32(BACKGROUND, p);
    free_pictures(m);
    m.w16(PAGE, 0);
    m.w16(0x19_0D68, 0);
    m.w8(0x19_6274, 0xB);
    m.w8(0x19_6272, 1);
    m.w8(0x18_7CA8, 0);
    let source = m.r32(SOUND_SOURCE);
    h.call(m, 0x6_9938, &[0xED, source, 100]);
    if m.faulted() { None } else { Some(()) }
}

/// 59E2B: once the key [142309] is let go, with a book open ([199D5A]
/// at least 1): [1940D8] bit 10h cleared, the book closed (9DEA7), the
/// background and the offsets freed (lines 65h, 66h), the pages'
/// pictures freed, no book, mode 0, shown 0, paused; and, opened from the
/// inventory ([1940D8] bit 80h, cleared), back to it (926AD).
pub fn close(m: &mut Machine, h: &mut impl BookOpenHooks) -> Option<()> {
    if m.r8(0x14_2309) != 0 {
        h.call(m, SPIN_CLOSE, &[]);
        if m.r8(0x14_2309) != 0 {
            return None;
        }
    }
    if (m.r16(HANDLE) as i16) < 1 {
        return Some(());
    }
    m.w8(0x19_40D8, m.r8(0x19_40D8) & 0xEF);
    crate::clib::close(m, m.r16(HANDLE) as i16 as i32 as u32);
    for (at, line) in [(BACKGROUND, 0x65), (OFFSETS, 0x66)] {
        let p = m.r32(at);
        if p != 0 && p != FREED {
            crate::heap::release(m, p, BOOK_C, line);
            m.w32(at, FREED);
        }
    }
    free_pictures(m);
    m.w16(HANDLE, 0);
    m.w8(0x19_6274, 0);
    m.w8(0x19_6272, 0);
    m.w8(0x18_7CA8, 1);
    if m.r8(0x19_40D8) & 0x80 != 0 {
        m.w8(0x19_40D8, m.r8(0x19_40D8) & 0x7F);
        let (a, b) = (m.r32(0x19_5D38), m.r8(0x19_6288) as u32);
        h.call(m, 0x9_26AD, &[2, a, b]);
    }
    if m.faulted() { None } else { Some(()) }
}
