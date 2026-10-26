//! The logbook's screen (logbook.c 6A75C): when open (6A683, a hook) its
//! background [195BE8] is copied to the screen, then the entries are drawn
//! from the one shown first, [1A3FA0], in font 4 down to the page's foot
//! (6ADDB, each entry's line through 6A907 and book.c's 5A13D); a key
//! closes or pages (6A852) and a click strictly inside one of the four
//! buttons at 186DF0 runs its handler (hooks).
use crate::book::{self, CENTRED, LINE_LEN, PEN_X, PEN_Y, sw};
use crate::cstring::{memcpy_at, strlen};
use crate::machine::Machine;
use crate::screen;

/// The logbook's hooks: opening it, what a key or a button does, and
/// book.c's picture loader.
pub trait LogHooks {
    /// 6A683: open the logbook (`forced` 0: only if a key asked); 1 while
    /// it is open.
    fn open(&mut self, m: &mut Machine, forced: u32) -> u32;
    /// 6A852: a key closes the logbook or turns back from the copy page.
    fn key(&mut self, m: &mut Machine);
    /// A button's handler, called with its number.
    fn button(&mut self, m: &mut Machine, handler: u32, n: u32);
    /// 5A1C8: a picture named in the text (after F7h) loaded.
    fn picture(&mut self, m: &mut Machine, name: u32);
}

const BACKGROUND: u32 = 0x19_5BE8;
const WORK: u32 = 0x19_5C44;
/// The entries are kept 20000 bytes into the work buffer.
const ENTRIES: u32 = 20000;
/// The entry shown first, and how many there are (dwords).
pub const FIRST: u32 = 0x1A_3FA0;
pub const COUNT: u32 = 0x1A_3FA8;
pub const BUTTONS: u32 = 0x18_6DF0;
const LOGBOOK_C: u32 = 0x17_5C86;
/// The pen's left margin, and the page's last row for a line to start.
const MARGIN: u16 = 0x1E;
const FOOT: i32 = 0xA0;

/// 6AE87: the entry `n` entries after `p` (each a string; an empty one
/// after it, a paragraph's end, is passed over too). `n` counts down to
/// -1 as a dword.
pub fn entry(m: &Machine, mut p: u32, mut n: u32) -> u32 {
    loop {
        n = n.wrapping_sub(1);
        if n == u32::MAX || m.stopped() {
            return p;
        }
        p = p.wrapping_add(strlen(m, p)).wrapping_add(1);
        if m.r8(p) == 0 {
            p = p.wrapping_add(1);
        }
    }
}

/// The pen to the margin and down a line of the current font.
fn newline(m: &mut Machine) {
    let h = m.r16(screen::HEIGHT);
    m.w16(PEN_X, MARGIN);
    m.w16(PEN_Y, m.r16(PEN_Y).wrapping_add(h));
}

/// 6A907: one entry's text at `p` in 92h, gathered into book.c's line
/// and drawn line by line: 01h draws what is gathered, F7h names a
/// picture (5A1C8; the name runs to its 0), F9h draws, then selects the
/// font in the next byte, FAh sets the colour from the next byte, FBh the
/// pen's x from the next word, FCh draws and moves to the next line (FDh
/// centred): past the page's foot it stops there. The 0 at the end draws.
/// Either way the pen is left at the margin a line further down.
pub fn line(m: &mut Machine, h: &mut impl LogHooks, mut p: u32) -> Option<()> {
    m.w8(screen::COLOUR, 0x92);
    loop {
        if m.stopped() {
            return None;
        }
        let b = m.r8(p);
        match b {
            0 => {
                book::end_line(m);
                book::flush(m)?;
                break;
            }
            1 => {
                p = p.wrapping_add(1);
                book::end_line(m);
                book::flush(m)?;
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
                book::flush(m)?;
                screen::font_select(m, m.r8(p.wrapping_add(1)) as u32);
                p = p.wrapping_add(2);
            }
            0xFA => {
                m.w8(screen::COLOUR, m.r8(p.wrapping_add(1)));
                p = p.wrapping_add(2);
            }
            0xFB => {
                m.w16(PEN_X, m.r16(p.wrapping_add(1)));
                p = p.wrapping_add(3);
            }
            0xFC | 0xFD => {
                newline(m);
                p = p.wrapping_add(1);
                book::end_line(m);
                if b == 0xFD {
                    m.w16(CENTRED, 1);
                }
                book::flush(m)?;
                m.w16(LINE_LEN, 0);
                if sw(m, PEN_Y) > FOOT {
                    break;
                }
            }
            _ => {
                book::append(m, b);
                p = p.wrapping_add(1);
            }
        }
    }
    newline(m);
    Some(())
}

/// 6ADDB: the pen at (1Eh, 19h), not centred, font 4; the entries from
/// [1A3FA0] while there are any ([1A3FA8], signed) and the pen is not
/// below the page's foot, each followed by 8 rows more after a
/// paragraph's end.
pub fn draw(m: &mut Machine, h: &mut impl LogHooks) -> Option<()> {
    m.w16(PEN_X, MARGIN);
    m.w16(PEN_Y, 0x19);
    m.w16(CENTRED, 0);
    screen::font_select(m, 4);
    let first = m.r32(FIRST);
    let mut p = entry(m, m.r32(WORK).wrapping_add(ENTRIES), first);
    let mut i = first as i32;
    while i < m.r32(COUNT) as i32 && sw(m, PEN_Y) <= FOOT {
        line(m, h, p)?;
        p = p.wrapping_add(strlen(m, p)).wrapping_add(1);
        if m.r8(p) == 0 {
            p = p.wrapping_add(1);
            m.w16(PEN_Y, m.r16(PEN_Y).wrapping_add(8));
        }
        i = i.wrapping_add(1);
    }
    Some(())
}

/// 6A75C: the logbook's frame: when open, the background copied to the
/// screen (A1023) and the entries drawn; a key goes to 6A852; with a
/// button held (and [196279] clear) each button the mouse is strictly
/// inside runs its handler.
pub fn frame(m: &mut Machine, h: &mut impl LogHooks) -> Option<()> {
    if h.open(m, 0) == 0 {
        return Some(());
    }
    let (screen, back) = (m.r32(screen::SCREEN), m.r32(BACKGROUND));
    memcpy_at(m, screen, back, 0xFA00, LOGBOOK_C, 0x35, 4);
    if m.stopped() {
        return None;
    }
    draw(m, h)?;
    if m.r8(0x14_2309) != 0 {
        h.key(m);
    }
    if m.r8(0x12_AC00) == 0 || m.r8(0x19_6279) != 0 {
        return Some(());
    }
    for i in 0..4u32 {
        let b = BUTTONS + i * 0xC;
        let (x, y) = (m.r16(0x12_AC04) as i16, m.r16(0x12_AC06) as i16);
        let w = |m: &Machine, at: u32| m.r16(b + at) as i16;
        if x > w(m, 0) && x < w(m, 4) && y > w(m, 2) && y < w(m, 6) {
            let handler = m.r32(b + 8);
            h.button(m, handler, i);
        }
    }
    Some(())
}
