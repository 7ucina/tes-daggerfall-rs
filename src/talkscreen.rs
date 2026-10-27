//! talk.c's conversation screen: its frame (14EA8), the drawing (15176:
//! the person's name, the face 16B5A, the log 16E61, the tone's mark, the
//! tone and page pictures from TALK02I0.IMG and TALK03I0.IMG, the list of
//! the page shown and the question it asks, the heading 16F74) and the
//! list's scrolling (160D0 up, 1612F down). The lists, the log's layout
//! and the ending are converse.rs's; talk.c's own small button handlers
//! are `button`'s. The person's name (8B48B), the other handlers (copy
//! 15F1E, end 15F4E, the list 17348, ask 1625D), the sound and the spins
//! on escape are hooks.
//!
//! Globals (besides converse.rs's):
//!   1966B3  byte   redraw: the screen drawn afresh (15176) next frame
//!   1966B0  byte   the "where is" answers up (page 1, category 0)
//!   1966B7  byte   drawn once
//!   179B78  the 13h buttons: 0Ch bytes each (x0, y0, x1, y1 words, the
//!           handler); 6..8 the tones, 2.. the categories' tabs, 0..1 the
//!           pages' rectangles

use crate::converse;
use crate::cstring::{memcpy_at, strcpy_at};
use crate::machine::Machine;
use crate::random::{rand, srand};
use crate::screen::{self, COLOUR};
use crate::talk::{TalkHooks, FACE, TALKED_TO};
use crate::text::{text_record, WORK};

/// What the screen reaches by address: 8B48B (a person's name: the object;
/// the text returned), 69938 (sound, source, volume), a button's handler
/// (its number) and the spins on escape (SPIN_END in 15F4E, SPIN_HELD),
/// each standing for the keyboard interrupt letting the key go.
pub trait TalkScreenHooks: TalkHooks {
    fn screen(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

/// 15F4E's spin on escape and the frame's own.
pub const SPIN_END: u32 = 0x1_5F5C;
pub const SPIN_HELD: u32 = 0x1_4FCE;

const TALK_C: u32 = 0x17_03F0;
const BUTTONS: u32 = 0x17_9B78;
const REDRAW: u32 = 0x19_66B3;
const ANSWERS_UP: u32 = 0x19_66B0;
const DRAWN: u32 = 0x19_66B7;
const PAGE: u32 = 0x19_66AE;
const CATEGORY: u32 = 0x19_66B1;
const TONE: u32 = 0x19_66B2;
const REFUSES: u32 = 0x19_66BA;
const SEED: u32 = 0x19_65C8;
const FACTION: u32 = 0x19_6590;
const BACKGROUND: u32 = 0x19_5BE8;
const TONES: u32 = 0x19_65E4;
const PAGES: u32 = 0x19_65F8;
const COPY: u32 = 0x19_658C;
const SCRATCH: u32 = 0x14_7954;
const NEWS: u32 = 0x19_657C;
const CHOSEN: u32 = 0x19_65E8;
const CHOSEN_TEXT: u32 = 0x19_6620;
const HEADING: u32 = 0x19_0D0F;
const WIDEST: u32 = 0x19_6578;
const SHOWN: u32 = 0x19_65B8;
const FIRST_SHOWN: u32 = 0x19_65F4;
const LAST_SHOWN: u32 = 0x19_65F0;
const LINES: u32 = 0x19_65A8;
const FIRST_LINE: u32 = 0x19_65B4;
const TABLE: u32 = 0x19_6588;
const HEAD_AT: u32 = 0x19_6570;
const HEAD_LINES: u32 = 0x19_65D8;
const ESCAPE: u32 = 0x14_2309;
const MOUSE: u32 = 0x12_AC00;
const HELD: u32 = 0x19_6279;
const FLAGS: u32 = 0x19_40D4;
const SOURCE: u32 = 0x19_5AA4;

fn s16(v: u16) -> i32 {
    v as i16 as i32
}

/// Button `i`'s word `k` (0 x0, 1 y0, 2 x1, 3 y1), sign-extended.
fn edge(m: &Machine, i: u32, k: u32) -> i32 {
    s16(m.r16(BUTTONS.wrapping_add(i.wrapping_mul(0xC)).wrapping_add(2 * k)))
}

fn dropped(m: &Machine) -> Option<()> {
    if m.faulted() { None } else { Some(()) }
}

/// 14EA8: the conversation's frame: while talking (14AE8 with 0), the
/// screen copied back from the kept copy (or, to be drawn afresh, from the
/// background) and drawn afresh (15176); the arrows scroll the list (one
/// row, or ten with the second keys); escape with a list up ends the
/// conversation (15F4E), and escape still held asks for a redraw and puts
/// the answers up once it is let go. Then, with no pick list ([1940D4] bit
/// 2) and a click (none held from before), the enter key ([142324]) or
/// escape, every button whose rectangle (strictly) holds the mouse sounds
/// CBh and runs its handler with its number: only 10..16 for one who
/// refuses to talk, and only button 0Fh (the list) without a click. None
/// where the original faults.
pub fn frame(m: &mut Machine, h: &mut impl TalkScreenHooks) -> Option<()> {
    m.guard(|m| frame_body(m, h)).flatten()
}

fn frame_body(m: &mut Machine, h: &mut impl TalkScreenHooks) -> Option<()> {
    if converse::converse(m, h, 0)? == 0 {
        return Some(());
    }
    let (src, line) = if m.r8(REDRAW) == 0 { (m.r32(COPY), 0x144) } else { (m.r32(BACKGROUND), 0x146) };
    memcpy_at(m, m.r32(screen::SCREEN), src, 0xFA00, TALK_C, line, 4);
    dropped(m)?;
    if m.r8(REDRAW) != 0 {
        draw(m, h)?;
    }
    if m.r8(0x14_2350) != 0 {
        scroll_up(m);
    } else if m.r8(0x14_2358) != 0 {
        scroll_down(m);
    } else if m.r8(0x14_2351) != 0 {
        for _ in 0..10 {
            scroll_up(m);
        }
    } else if m.r8(0x14_2359) != 0 {
        for _ in 0..10 {
            scroll_down(m);
        }
    }
    if (m.r8(CATEGORY) != 0 || m.r8(ANSWERS_UP) != 0) && m.r8(ESCAPE) != 0 {
        h.screen(m, SPIN_END, &[]);
        converse::end(m, h)?;
    }
    if m.r8(ESCAPE) != 0 {
        m.w8(REDRAW, 1);
        h.screen(m, SPIN_HELD, &[]);
        m.w8(ANSWERS_UP, 1);
    }
    if m.r8(FLAGS) & 4 != 0 {
        return Some(());
    }
    let click = m.r8(MOUSE) != 0 && m.r8(HELD) == 0;
    if !click && m.r8(0x14_2324) == 0 && m.r8(ESCAPE) == 0 {
        return Some(());
    }
    let refuses = m.r8(REFUSES) != 0;
    let range = if refuses { 10..0x11 } else { 0..0x13 };
    for i in range {
        let (x, y) = (s16(m.r16(0x12_AC04)), s16(m.r16(0x12_AC06)));
        let inside = edge(m, i, 0) < x && x < edge(m, i, 2) && edge(m, i, 1) < y && y < edge(m, i, 3);
        if inside && (refuses || m.r8(MOUSE) != 0 || i == 0xF) {
            let src = m.r32(SOURCE);
            h.screen(m, 0x6_9938, &[0xCB, src, 0x6E]);
            let handler = m.r32(BUTTONS.wrapping_add(i * 0xC).wrapping_add(8));
            if !button(m, handler, i) {
                h.screen(m, handler, &[i]);
            }
            dropped(m)?;
        }
    }
    Some(())
}

/// 15CF9 / 15BCA / 15E1E / 15E58 / 15E88 / 15EB8 / 15EE8 / 16192 / 161C1 / 161FA / 16228:
/// talk.c's own button handlers (number `i`), with the scrolls 160D0 /
/// 1612F; false for one reached by address (15F1E copy, 15F4E end, 17348
/// the list, 1625D ask). Each asks a redraw ([1966B3]):
/// - 15CF9 / 15BCA: page 0 / 1, the list's window from the top
///   ([1965F4] 0, [1965F0] 0Dh), the log scrolled home ([196580]), the
///   choice [1965E8] 0 / 1;
/// - 15E1E, 15E58, 15E88, 15EB8: category 0..3 ([1966B1]), the log home
///   (15E1E also chooses row 1);
/// - 15EE8: the tone `i` - 6 ([1966B2]), its reaction (19067) at [1965BC];
/// - 160D0 / 1612F: the list scrolled;
/// - 16192 / 161C1: the log 4 rows back while [196580] is below 0 / on
///   while its widest + 6 + [196580] is over 64h (signed) - a redraw
///   only when it moves;
/// - 161FA / 16228 (buttons 10h / 11h): the log's first line shown
///   [1965B4] back while not 0 / on while below its line count [1965A8]
///   - 12h (signed).
pub fn button(m: &mut Machine, handler: u32, i: u32) -> bool {
    const LOG: u32 = 0x19_6580;
    const FIRST_LINE: u32 = 0x19_65B4;
    match handler {
        0x1_5CF9 | 0x1_5BCA => {
            let page = (handler == 0x1_5BCA) as u32;
            m.w32(FIRST_SHOWN, 0);
            m.w32(LAST_SHOWN, 0xD);
            m.w32(LOG, 0);
            m.w32(CHOSEN, page);
            m.w8(PAGE, page as u8);
        }
        0x1_5E1E => {
            m.w32(CHOSEN, 1);
            m.w32(LOG, 0);
            m.w8(CATEGORY, 0);
        }
        0x1_5E58 | 0x1_5E88 | 0x1_5EB8 => {
            m.w32(LOG, 0);
            m.w8(CATEGORY, ((handler - 0x1_5E28) / 0x30) as u8);
        }
        0x1_5EE8 => {
            m.w8(TONE, (i as u8).wrapping_sub(6));
            let r = converse::reaction(m);
            m.w32(0x19_65BC, r);
        }
        0x1_60D0 => {
            scroll_up(m);
            return true;
        }
        0x1_612F => {
            scroll_down(m);
            return true;
        }
        // (these two ask the redraw only when the log moves)
        0x1_6192 => {
            if (m.r32(LOG) as i32) < 0 {
                m.w32(LOG, m.r32(LOG).wrapping_add(4));
                m.w8(REDRAW, 1);
            }
            return true;
        }
        0x1_61C1 => {
            let v = m.r32(WIDEST).wrapping_add(6).wrapping_add(m.r32(LOG));
            if v as i32 > 0x64 {
                m.w32(LOG, m.r32(LOG).wrapping_sub(4));
                m.w8(REDRAW, 1);
            }
            return true;
        }
        0x1_61FA => {
            if m.r32(FIRST_LINE) != 0 {
                m.w32(FIRST_LINE, m.r32(FIRST_LINE).wrapping_sub(1));
            }
        }
        0x1_6228 => {
            if (m.r32(FIRST_LINE) as i32) < m.r32(0x19_65A8).wrapping_sub(0x12) as i32 {
                m.w32(FIRST_LINE, m.r32(FIRST_LINE).wrapping_add(1));
            }
        }
        _ => return false,
    }
    m.w8(REDRAW, 1);
    true
}

/// The scrolls' condition: not while the "where is" answers are up.
fn can_scroll(m: &Machine) -> bool {
    m.r8(CATEGORY) != 0 || m.r8(PAGE) != 1 || m.r8(ANSWERS_UP) == 0
}

/// 160D0: the list a row up (its window [1965F4]..+0Dh), a redraw asked.
pub fn scroll_up(m: &mut Machine) {
    if can_scroll(m) && m.r32(FIRST_SHOWN) != 0 {
        let v = m.r32(FIRST_SHOWN).wrapping_sub(1);
        m.w32(FIRST_SHOWN, v);
        m.w32(LAST_SHOWN, v.wrapping_add(0xD));
        m.w8(REDRAW, 1);
    }
}

/// 1612F: the list a row down while its window's end is short of the rows
/// counted ([1965B8], signed).
pub fn scroll_down(m: &mut Machine) {
    if can_scroll(m) && (m.r32(LAST_SHOWN) as i32) < m.r32(SHOWN) as i32 {
        let v = m.r32(FIRST_SHOWN).wrapping_add(1);
        m.w32(FIRST_SHOWN, v);
        m.w32(LAST_SHOWN, v.wrapping_add(0xD));
        m.w8(REDRAW, 1);
    }
}

/// The question the list asks (TEXT.RSC `id` into 190FE4) laid out as the
/// heading (checked strcpy into [147954] + 90000, 16B91 at 86h..F5h).
fn heading(m: &mut Machine, h: &mut impl TalkScreenHooks, id: u32, line: u32) -> Option<()> {
    text_record(m, h, id, 0, 0)?;
    m.w8(HEADING, 1);
    let at = m.r32(SCRATCH).wrapping_add(90000);
    strcpy_at(m, at, WORK, 4, TALK_C, line);
    let at = m.r32(SCRATCH).wrapping_add(90000);
    converse::layout(m, at, 0x86, 0xF5);
    m.w8(HEADING, 0);
    dropped(m)
}

/// 15176: the screen drawn afresh, the dice seeded with [1965C8] meanwhile
/// (one rand() drawn first and put back as the seed after): the name (a
/// faction of kind 4's own, else the person's, 8B48B) centred at (D5h,
/// 35h); the face; the log; a fresh heading; the chosen tone's button
/// filled in F4h; the tone picture at (4, 1Ah); on page 1 the chosen
/// category's tab copied from the background; the page's picture rows
/// (6Bh wide, 42Eh bytes a page) over its rectangle; then by page and
/// category the list and the heading's question: category 3 the work
/// record (1C2Bh, kept at 196620) and the tone's 1C2Ch; page 0 the news
/// (1889E) and 1C3Fh or, with a news entry chosen, 1C2Ch; page 1 the
/// "where is" answers (18172) or the topics (17179, then 1C39h when there
/// are any). The heading drawn (16F74) and the screen kept. None where the
/// original faults.
pub fn draw(m: &mut Machine, h: &mut impl TalkScreenHooks) -> Option<()> {
    let kept = rand(m);
    srand(m, m.r32(SEED));
    let f = m.r32(FACTION);
    let name = if m.r8(f) == 4 {
        f.wrapping_add(3)
    } else {
        let o = m.r32(TALKED_TO);
        h.screen(m, 0x8_B48B, &[o])
    };
    screen::text_centred_in(m, name, 0xD5, 0x35, 0x91, 0x9C)?;
    dropped(m)?;
    screen::blit(m, 0x77, 0x41, 0x40, 0x40, m.r32(FACE))?;
    dropped(m)?;
    log(m, 0xBE, 0x42, 0xB8)?;
    converse::reset_heading(m);
    m.w32(WIDEST, 0);
    m.w8(COLOUR, 0xF4);
    let t = m.r8(TONE) as u32 + 6;
    let w = (m.r16(BUTTONS + t * 0xC + 4).wrapping_sub(m.r16(BUTTONS + t * 0xC)).wrapping_add(1)) as i16 as i32;
    let ht = (m.r16(BUTTONS + t * 0xC + 6).wrapping_sub(m.r16(BUTTONS + t * 0xC + 2)).wrapping_add(1)) as i16 as i32;
    screen::fill(m, edge(m, t, 0), edge(m, t, 1), w as u32, ht as u32)?;
    screen::blit(m, 4, 0x1A, 0x6B, 0x28, m.r32(TONES))?;
    dropped(m)?;
    if m.r8(PAGE) != 0 {
        let c = m.r8(CATEGORY) as u32 + 2;
        let mut off = edge(m, c, 1).wrapping_mul(0x140);
        while off <= edge(m, c, 3).wrapping_mul(0x140) {
            let x = edge(m, c, 0) as u32;
            let dst = m.r32(screen::SCREEN).wrapping_add(off as u32).wrapping_add(x);
            let src = x.wrapping_add(m.r32(BACKGROUND)).wrapping_add(off as u32);
            memcpy_at(m, dst, src, 0x6B, TALK_C, 0x1A1, 4);
            dropped(m)?;
            off = off.wrapping_add(0x140);
        }
    }
    let p = m.r8(PAGE) as u32;
    let mut src = p.wrapping_mul(0x42E);
    let mut off = edge(m, p, 1).wrapping_mul(0x140);
    while off <= edge(m, p, 3).wrapping_mul(0x140) {
        let dst = m.r32(screen::SCREEN).wrapping_add(off as u32).wrapping_add(edge(m, p, 0) as u32);
        memcpy_at(m, dst, m.r32(PAGES).wrapping_add(src), 0x6B, TALK_C, 0x1A7, 4);
        dropped(m)?;
        off = off.wrapping_add(0x140);
        src = src.wrapping_add(0x6B);
    }
    m.w8(DRAWN, 1);
    // (the tone read as each question is asked: a chosen row's text copied
    // to 196620 + 41h x row can run over it)
    let tone = |m: &Machine| m.r8(TONE) as u32;
    if m.r8(CATEGORY) == 3 {
        text_record(m, h, 0x1C2B, 0, 0)?;
        strcpy_at(m, CHOSEN_TEXT, WORK, 4, TALK_C, 0x1AE);
        dropped(m)?;
        heading(m, h, tone(m) + 0x1C2C, 0x1B1)?;
    } else if p == 0 {
        converse::any_news(m, h)?;
        let at = m.r32(CHOSEN).wrapping_mul(6).wrapping_add(m.r32(NEWS));
        let id = if m.r16(at) == 0 && m.r16(at.wrapping_add(2)) == 0 { 0x1C3F } else { 0x1C2C };
        dropped(m)?;
        heading(m, h, tone(m) + id, 0x1CD)?;
    } else if p == 1 {
        if m.r8(ANSWERS_UP) != 0 && m.r8(CATEGORY) == 0 {
            converse::answer_lines(m, h);
            dropped(m)?;
        } else {
            converse::topic_lines(m, h)?;
            if m.r32(SHOWN) != 0 {
                heading(m, h, tone(m) + 0x1C39, 0x1C0)?;
            }
        }
    }
    head(m, 0x7D, 0xA, 0x2D)?;
    memcpy_at(m, m.r32(COPY), m.r32(screen::SCREEN), 0xFA00, TALK_C, 0x1D5, 4);
    dropped(m)?;
    m.w8(REDRAW, 0);
    srand(m, kept);
    Some(())
}

/// 16E61: the log's lines from [1965B4] on (checked strcpy into 190FE4 -
/// the first byte's bit 7 drawn in 60h, else 91h, and cleared - leading
/// spaces skipped) at `x`, 7 rows apart from `y` down, until a row at or
/// past `end` (signed) is drawn.
fn log(m: &mut Machine, x: u32, y: u32, end: u32) -> Option<()> {
    if m.r32(LINES) == 0 {
        return Some(());
    }
    let mut row = 0u32;
    let mut i = m.r32(FIRST_LINE);
    loop {
        if i as i32 >= m.r32(LINES) as i32 {
            return Some(());
        }
        let s = m.r32(m.r32(TABLE).wrapping_add(i << 2));
        strcpy_at(m, WORK, s, 0x800, TALK_C, 0x4A8);
        dropped(m)?;
        i = i.wrapping_add(1);
        let colour = if m.r8(WORK) & 0x80 != 0 { 0x60 } else { 0x91 };
        m.w8(WORK, m.r8(WORK) & 0x7F);
        let mut k = 0u32;
        while m.r8(WORK.wrapping_add(k)) == 0x20 {
            k = k.wrapping_add(1);
        }
        let yy = y.wrapping_add(row.wrapping_mul(7));
        screen::text_in(m, WORK.wrapping_add(k), x as i16 as i32, yy as i16 as i32, colour, 0x9C)?;
        dropped(m)?;
        row = row.wrapping_add(1);
        if yy as i32 >= end as i32 {
            return Some(());
        }
    }
}

/// 16F74: the heading's last lines (as many as fit above `end` less `y` /
/// 7) at `x`, 7 rows apart from `y`, in 91h.
fn head(m: &mut Machine, x: u32, y: u32, end: u32) -> Option<()> {
    let n = m.r32(HEAD_LINES);
    if n == 0 {
        return Some(());
    }
    let fit = end.wrapping_sub((y as i32 / 7) as u32);
    let mut i = if (n as i32) < fit as i32 { 0 } else { n.wrapping_sub(fit) };
    let mut row = 0u16;
    while (i as i32) < m.r32(HEAD_LINES) as i32 {
        let s = m.r32(m.r32(HEAD_AT).wrapping_add(i << 2));
        let yy = row.wrapping_mul(7).wrapping_add(y as u16);
        screen::text_in(m, s, x as i16 as i32, s16(yy), 0x91, 0x9C)?;
        dropped(m)?;
        row = row.wrapping_add(1);
        i = i.wrapping_add(1);
    }
    Some(())
}
