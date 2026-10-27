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

/// What opening and leaving the logbook reach outside the port.
pub trait LogOpenHooks {
    /// 42F0F: whether action `a`'s key is down.
    fn key(&mut self, m: &mut Machine, a: u32) -> u32;
    /// 6CB53(name, 0): a picture file loaded; its memory.
    fn load(&mut self, m: &mut Machine, name: u32) -> u32;
    /// 6ABA8: the entries gathered from the quests' logs.
    fn gather(&mut self, m: &mut Machine);
    /// 69938: a sound.
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32);
    /// The keyboard interrupt letting go of the key [142309] that 6A852
    /// waits on (the hook clears it).
    fn release_key(&mut self, m: &mut Machine);
    /// 3B1F3(1): the character sheet opened again (the logbook was
    /// opened from it).
    fn sheet(&mut self, m: &mut Machine);
}

/// The game's mode byte (0Eh while the logbook is up) and the previous one.
const GAME_MODE: u32 = 0x19_6274;
const LAST_MODE: u32 = 0x19_626F;
/// The copy page is shown (1A3FA4).
const COPY_PAGE: u32 = 0x1A_3FA4;
const FREED: u32 = 0x9797_9797;

/// 6A683: open the logbook: 1 at once from the inventory's view of it
/// (the last mode 0Eh, the mode 8). Asked for (`forced`, a dword, or in
/// the game, mode 0, by action 18h): the mode 0Eh, LGBK00I0.IMG loaded,
/// the first entry and the copy page 0, the creatures stopped, the
/// entries gathered (6ABA8) and sound EDh. 1 while the mode is 0Eh.
pub fn open(m: &mut Machine, h: &mut impl LogOpenHooks, forced: u32) -> Option<u32> {
    if m.r8(LAST_MODE) == 0xE && m.r8(GAME_MODE) == 8 {
        return Some(1);
    }
    if forced != 0 || (m.r8(GAME_MODE) == 0 && h.key(m, 0x18) != 0) {
        m.w8(GAME_MODE, 0xE);
        m.w8(0x19_6272, 1);
        let p = h.load(m, 0x17_5C79);
        m.w32(BACKGROUND, p);
        m.w32(FIRST, 0);
        m.w32(COPY_PAGE, m.r32(FIRST));
        m.w8(0x18_7CA8, 0);
        h.gather(m);
        let source = m.r32(0x19_5AA4);
        h.sound(m, 0xED, source, 0x64);
    }
    if m.stopped() {
        return None;
    }
    Some((m.r8(GAME_MODE) == 0xE) as u32)
}

/// 6B0ED: back from the copy page: [1A3FA4]'s low bit flipped, the
/// first entry 0, the entries gathered again (6ABA8) and sound EDh.
pub fn back(m: &mut Machine, h: &mut impl LogOpenHooks) {
    m.w8(COPY_PAGE, m.r8(COPY_PAGE) ^ 1);
    m.w32(FIRST, 0);
    h.gather(m);
    let source = m.r32(0x19_5AA4);
    h.sound(m, 0xED, source, 0x64);
}

/// 6A852: a key in the logbook: once it is let go, back from the copy
/// page (6B0ED; 0) or the logbook closed: the mode ended, the
/// background freed (A0024, line 50h; marked 97979797h), then the sheet
/// reopened when the logbook came from it ([1940D8] bit 20h, cleared),
/// else the creatures moving again. 1 when closed.
pub fn key(m: &mut Machine, h: &mut impl LogOpenHooks) -> Option<u32> {
    m.w32(0x19_5D94, 0);
    if m.r8(0x14_2309) != 0 {
        h.release_key(m);
    }
    if m.r32(COPY_PAGE) != 0 {
        back(m, h);
        return if m.stopped() { None } else { Some(0) };
    }
    m.w8(GAME_MODE, 0);
    m.w8(0x19_6272, 0);
    let p = m.r32(BACKGROUND);
    if p != 0 && p != FREED {
        crate::heap::release(m, p, LOGBOOK_C, 0x50);
        if m.stopped() {
            return None;
        }
        m.w32(BACKGROUND, FREED);
    }
    if m.r8(0x19_40D8) & 0x20 != 0 {
        m.w8(0x19_40D8, m.r8(0x19_40D8) & 0xDF);
        h.sheet(m);
    } else {
        m.w8(0x18_7CA8, 1);
    }
    if m.stopped() {
        return None;
    }
    Some(1)
}

/// What gathering the entries reaches outside the port: the quests'
/// messages (4A748, through `TextHooks` - text::quest_message) and the
/// copy page's file (6CB53).
pub trait GatherHooks: crate::text::TextHooks {
    /// 6CB53(name, dest): the file loaded into `dest`; None where the
    /// game ends (its fatal box) or the original faults.
    fn load_into(&mut self, m: &mut Machine, name: u32, dest: u32) -> Option<u32>;
}

/// The copy page's file name "copyfile.dat" ([186E20] points at it).
const COPY_FILE: u32 = 0x18_6E20;
const COPY_NAME: u32 = 0x17_5C6C;
/// Set while 6ABA8 gathers (a message's codes read it).
const GATHERING: u32 = 0x19_6295;
/// The entry's place in the player's log ([195D94]) and its list word
/// ([190BE4]) for the message's codes; the expanded message (190FE4).
const LOG_PLACE: u32 = 0x19_5D94;
const LIST_WORD: u32 = 0x19_0BE4;
const MESSAGE: u32 = 0x19_0FE4;
/// The player's object (its block +47h holds the quest slots).
const PLAYER_OBJ: u32 = 0x19_59B0;

/// 6ABA8: the logbook's entries gathered into [195C44] + 20000: with the
/// copy page up and copyfile.dat on the hard disk, the file's strings
/// (6AD60); else each of the player's 32 quest slots (the block +47h's
/// words): a quest no longer running has its slot and its ten message
/// words cleared; a running one's messages expanded (4A748, width 0, the
/// slot's place +7C0h + 20h each and its list dword +2C0h + 28h each
/// noted for the codes) and each non-empty one copied as an entry. The
/// entries end with an empty string. None where the game ends or the
/// original faults.
pub fn gather(m: &mut Machine, h: &mut impl GatherHooks) -> Option<()> {
    m.guard(|m| {
        let mut buf = m.r32(WORK).wrapping_add(ENTRIES);
        if m.r32(COPY_PAGE) != 0 && crate::disk::exists_hd(m, m.r32(COPY_FILE))? != 0 {
            return copy_page(m, h);
        }
        m.w8(GATHERING, 1);
        m.w32(COUNT, 0);
        let base = m.r32(PLAYER_OBJ).wrapping_add(0x47);
        for i in 0..0x20u32 {
            let slot = base.wrapping_add(i * 2);
            if m.r16(slot) == 0 {
                continue;
            }
            let q = crate::quests::find(m, m.r16(slot) as i16 as i32 as u32);
            if q == 0 {
                m.w16(slot, 0);
                let words = base.wrapping_add(0x40).wrapping_add(i * 0x14);
                crate::cstring::memset_at(m, words, 0, 0x14, LOGBOOK_C, 0xCC, 0x14);
                continue;
            }
            for j in 0..10u32 {
                let w = base.wrapping_add(i * 0x14).wrapping_add(2 * j).wrapping_add(0x40);
                if m.r16(w) == 0 {
                    continue;
                }
                m.w32(LOG_PLACE, base.wrapping_add(0x7C0).wrapping_add(i << 5));
                let list = base.wrapping_add(i * 0x28).wrapping_add(j << 2).wrapping_add(0x2C0);
                m.w32(LIST_WORD, m.r32(list));
                m.w8(MESSAGE, 0);
                let msg = m.r16(w) as i16 as i32 as u32;
                crate::text::quest_message(m, h, q, msg, 0)?;
                if m.r8(MESSAGE) != 0 {
                    crate::cstring::strcpy_at(m, buf, MESSAGE, 4, LOGBOOK_C, 0xD8);
                    buf = buf.wrapping_add(strlen(m, buf).wrapping_add(1));
                    m.w32(COUNT, m.r32(COUNT).wrapping_add(1));
                }
            }
        }
        m.w8(buf, 0);
        m.w32(LOG_PLACE, 0);
        m.w8(GATHERING, 0);
        Some(())
    })
    .flatten()
}

/// 6AD60: the copy page's entries: the buffer cleared (88B8h bytes),
/// copyfile.dat loaded into it, its strings counted onto [1A3FA8], two
/// zeros after them.
fn copy_page(m: &mut Machine, h: &mut impl GatherHooks) -> Option<()> {
    let mut buf = m.r32(WORK).wrapping_add(ENTRIES);
    crate::cstring::memset_at(m, buf, 0, 0x88B8, LOGBOOK_C, 0xE9, 4);
    h.load_into(m, COPY_NAME, buf)?;
    while m.r8(buf) != 0 && !m.faulted() {
        buf = buf.wrapping_add(strlen(m, buf).wrapping_add(1));
        m.w32(COUNT, m.r32(COUNT).wrapping_add(1));
    }
    m.w8(buf, 0);
    m.w8(buf.wrapping_add(1), 0);
    Some(())
}


/// 6AED1(quest, message, slot): a quest's line noted in the logbook (the
/// block at [1959B0] + 47h: 20h quest-number words, then 14h-byte entries
/// of ten message words at +40h, ten clock dwords per entry at +2C0h (28h
/// apart) and a 20h-byte place name per entry at +7C0h). The entries of
/// quests no longer running are forgotten first (6B2E2), then again in the
/// walk (4BB64, each emptied with A0040); the quest's own entry is found,
/// else the first empty one taken and cleared (none free: entry -1, the
/// bytes just before the first cleared). The message goes to `slot` (mod
/// 10 above 9), with the clock [195BF4], and the place [195BDC] copied
/// (A0AD9, 20h).
pub fn add_entry(m: &mut Machine, quest: u32, message: u32, slot: u32) {
    let quest = quest as u8 as u32;
    let ids = m.r32(0x19_59B0).wrapping_add(0x47);
    let mut found: u32 = 0xFFFF_FFFF;
    let mut fresh = true;
    crate::qinit::logbook_tidy(m);
    for i in 0..0x20u32 {
        let at = ids.wrapping_add(2 * i);
        if m.r16(at) != 0 && crate::quests::find(m, m.r16(at) as i16 as i32 as u32) == 0 {
            m.w16(at, 0);
            crate::cstring::memset_at(m, ids.wrapping_add(0x40 + 0x14 * i), 0, 0x14, LOGBOOK_C, 0x12D, 0x14);
        }
        if m.r16(at) == 0 && found == 0xFFFF_FFFF {
            found = i;
            continue;
        }
        if quest as u16 == m.r16(at) {
            fresh = false;
            found = i;
            break;
        }
    }
    if fresh {
        let entry = ids.wrapping_add(0x40).wrapping_add(found.wrapping_mul(0x14));
        crate::cstring::memset_at(m, entry, 0, 0x14, LOGBOOK_C, 0x13F, 0x14);
    }
    m.w16(ids.wrapping_add(found.wrapping_mul(2)), quest as u16);
    let slot = if slot as i32 > 9 { (slot as i32 % 10) as u32 } else { slot };
    let word = ids.wrapping_add(found.wrapping_mul(0x14)).wrapping_add(slot.wrapping_mul(2)).wrapping_add(0x40);
    m.w16(word, message as u16);
    let clock = ids.wrapping_add(found.wrapping_mul(0x28)).wrapping_add(slot.wrapping_mul(4)).wrapping_add(0x2C0);
    m.w32(clock, m.r32(0x19_5BF4));
    let place = ids.wrapping_add(0x7C0).wrapping_add(found.wrapping_shl(5));
    crate::cstring::strcpy_at(m, place, m.r32(0x19_5BDC), 0x20, LOGBOOK_C, 0x145);
}

/// The copy page's text (talk's "copy to the logbook" button 15F1E
/// appends [147954] + 95000 when [1966BB] is set).
const COPY_WORK: u32 = 0x14_7954;
const COPY_ON: u32 = 0x19_66BB;

/// 15F1E: talk's copy button: the conversation's text at [147954] +
/// 95000 appended to copyfile.dat (6B130) when copying is on ([1966BB]).
pub fn copy_button(m: &mut Machine, h: &mut impl crate::archive::ArchiveHooks) -> Option<()> {
    if m.r8(COPY_ON) != 0 {
        copy_append(m, h, m.r32(COPY_WORK).wrapping_add(95000))?;
    }
    Some(())
}

/// 6B130: the text at `text` appended to copyfile.dat under the hard disk
/// (opened if it's there (6CE7E, 6CDAB), else created (6CE0D)), wound to
/// its end. Each character goes out as it is but for a space once the
/// line's width (5A442, summed) is past F0h: that space goes out as a NUL
/// (the local byte, still 0) and the width starts again. Then the text's
/// NUL, a space and a NUL; the file closed, and trimmed (6B24F) when it
/// had been longer than 8000h.
pub fn copy_append(m: &mut Machine, h: &mut impl crate::archive::ArchiveHooks, text: u32) -> Option<()> {
    let name = m.r32(COPY_FILE);
    let fd = if crate::disk::exists_hd(m, name)? != 0 {
        crate::disk::open_hd(m, name)?
    } else {
        crate::rumour::create_hd(m, name)?
    };
    if fd == u32::MAX {
        return Some(());
    }
    let old = crate::clib::lseek(m, fd, 0, 2);
    let mut width = 0i32;
    let mut p = text;
    loop {
        let c = m.r8(p);
        if m.faulted() {
            return None;
        }
        if c == 0 {
            break;
        }
        width = width.wrapping_add(crate::text::char_width(m, c) as i32);
        if width > 0xF0 && c == 0x20 {
            write_local(m, fd, 0);
            width = 0;
        } else {
            crate::clib::write(m, fd, p, 1);
        }
        if m.faulted() {
            return None;
        }
        p = p.wrapping_add(1);
    }
    crate::clib::write(m, fd, p, 1);
    write_local(m, fd, 0x20);
    write_local(m, fd, 0);
    crate::clib::close(m, fd);
    if m.faulted() {
        return None;
    }
    if old as i32 > 0x8000 {
        copy_trim(m, h)?;
    }
    Some(())
}

/// Where the port keeps 6B130's one-byte stack local (the original's is on
/// its stack; no compared state lives there).
const COPY_LOCAL: u32 = crate::disk::SCRATCH + 0xA100;

fn write_local(m: &mut Machine, fd: u32, b: u8) {
    m.w8(COPY_LOCAL, b);
    crate::clib::write(m, fd, COPY_LOCAL, 1);
}

/// 6B24F: copyfile.dat cut back to at most 8000h bytes: loaded (6CB53)
/// into [147954] (its length at [C0BA8]), then while the length is past
/// 8000h the first string goes - the rest moved down over it, always A000h
/// bytes (the checked memcpy A1023, logbook.c line 191h) - and the length
/// drops by the string and its NUL; the rest written back (6CD10).
pub fn copy_trim(m: &mut Machine, h: &mut impl crate::archive::ArchiveHooks) -> Option<()> {
    let work = m.r32(COPY_WORK);
    crate::disk::load_file(m, h, m.r32(COPY_FILE), work)?;
    while (m.r32(crate::disk::LOADED_LENGTH) as i32) > 0x8000 {
        let buf = m.r32(COPY_WORK);
        let mut q = buf;
        while m.r8(q) != 0 {
            q = q.wrapping_add(1);
        }
        if m.faulted() {
            return None;
        }
        memcpy_at(m, buf, q.wrapping_add(1), 0xA000, LOGBOOK_C, 0x191, 4);
        if m.faulted() {
            return None;
        }
        let gone = q.wrapping_add(1).wrapping_sub(m.r32(COPY_WORK));
        m.w32(crate::disk::LOADED_LENGTH, m.r32(crate::disk::LOADED_LENGTH).wrapping_sub(gone));
    }
    crate::disk::write_hd(m, m.r32(COPY_FILE), m.r32(COPY_WORK), m.r32(crate::disk::LOADED_LENGTH))?;
    Some(())
}
