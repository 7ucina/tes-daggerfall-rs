//! question.c: character creation's class questionnaire. Ten questions
//! drawn at random from TEXT.RSC's record 9000 (each "{n." followed by the
//! question and its three answers "a)", "b)", "c)"), shown on CHGN00I0.IMG
//! under a scroll (SCRL00I0.GFX / SCRL01I0.GFX, 8 frames each, rolled by
//! the mouse or the arrow keys); each answer clicked counts towards one of
//! three kinds (the table at 18520B), plays its film (pflc.c) and tints a
//! palette entry. The three counts then pick the class from CLASSES.DAT
//! (51A5A), which is offered (3B0B4) and, if taken, loaded from
//! CLASSnn.CFG into [195BEC].
//!
//! State:
//!   19980C  10 bytes  the questions asked (1..40, 0 ends the list)
//!   199816  3 bytes   the line of answers a, b, c (1997B5 + the letter)
//!   199819  3 bytes   the answers counted per kind (at most 10)
//!   190D64  word      the text's scroll (pixel rows)
//!   190D66  word      its limit: the lines' height less 34h
//!   190D68  word      the question shown
//!   1959AC  dword     the scroll's frame (0..7)
//!
//! Drawing runs for real (the scroll CD126, the text 12DBCC, the picture
//! copy 144FB4); input, sound, films, the palette and the flips to the
//! VGA page are hooks.

use crate::cstring::{memcpy_at, memset_at, strchr, strlen};
use crate::heap::{alloc, release};
use crate::machine::Machine;
use crate::text::TextHooks;

pub const ASKED: u32 = 0x19_980C;
pub const ANSWER_LINES: u32 = 0x19_9816;
pub const COUNTS: u32 = 0x19_9819;
pub const SCROLL: u32 = 0x19_0D64;
pub const SCROLL_MAX: u32 = 0x19_0D66;
pub const QUESTION: u32 = 0x19_0D68;
pub const FRAME: u32 = 0x19_59AC;
/// The letter's line, by its byte: 1997B5 + 'a' is 199816.
const LETTER_LINES: u32 = 0x19_97B5;
const BUF: u32 = 0x19_03A4;
const LINE_HEIGHT: u32 = 0x12_DA44;
const SCREEN: u32 = 0x14_3550;
const ROWS: u32 = 0x14_2950;
const WORK: u32 = 0x19_5C44;
const CLASS: u32 = 0x19_5BEC;
const QUESTION_C: u32 = 0x17_539B;
const CHGN: u32 = 0x17_53A6;
const SCRL0: u32 = 0x17_53B3;
const SCRL1: u32 = 0x17_53C0;
const CLASS_FMT: u32 = 0x17_53CD;
const CLASSES_DAT: u32 = 0x17_53DB;
const INVALID: u32 = 0x17_53E7;
/// The kind each question's answers count towards: 3 bytes a question.
const KINDS: u32 = 0x18_520B;
/// The blue an answer's kind shows, by its count (<< 2).
const SHADES: u32 = 0x18_5284;
/// The palette entry each kind tints.
const TINTED: u32 = 0x18_528E;
/// The class each CLASSES.DAT entry stands for.
const CLASSES: u32 = 0x18_5291;
/// The answers' films (pflc.c), a pointer each.
const FILMS: u32 = 0x18_52A3;
/// C8017's row buffer.
const ROW_BUF: u32 = 0x0C_B104;
const FREED: u32 = 0x9797_9797;

pub trait QuestionHooks: TextHooks {
    /// 6CB53: load the data file named at `name` into `dest` (0: a new
    /// block); the block. None where the original stops (a fatal box, a
    /// fault).
    fn load_file(&mut self, m: &mut Machine, name: u32, dest: u32) -> Option<u32>;
    /// The checked memcpy (A1023) of the screen to the VGA page A0000h at
    /// question.c's line `line` (a flip to the display).
    fn flip(&mut self, m: &mut Machine, line: u32);
    /// 12B136: read the mouse (12AC00..). False when no more input comes
    /// (the screen waits for ever: the port stops there).
    fn mouse(&mut self, m: &mut Machine) -> bool;
    /// 12B2D3: draw the mouse cursor at (x, y).
    fn cursor(&mut self, m: &mut Machine, x: i32, y: i32);
    /// 12B2EB / 12B3ED: hide / show the mouse.
    fn hide_mouse(&mut self, m: &mut Machine);
    fn show_mouse(&mut self, m: &mut Machine);
    /// 4FF57(0): the key combination's handler (ctrl, alt and a third key
    /// held).
    fn keys(&mut self, m: &mut Machine);
    /// CD367: the 256-colour palette at `pal`; CD33A: `n` entries from
    /// `first` (the original's bytes on its stack: `rgb`).
    fn palette(&mut self, m: &mut Machine, pal: u32);
    fn colours(&mut self, m: &mut Machine, rgb: [u8; 3], first: u32, n: u32);
    /// 4FF2E: the palette back to the game's.
    fn restore_palette(&mut self, m: &mut Machine);
    /// 143914(0): clear the screen.
    fn clear(&mut self, m: &mut Machine);
    /// 6998C: play sound `n`.
    fn sound(&mut self, m: &mut Machine, n: u32);
    /// 51B3E: play the film named at `name` (the parameters a cleared
    /// 2Ch block led by the word 10h).
    fn film(&mut self, m: &mut Machine, name: u32);
    /// 3B0B4: text `id` in a box asking yes or no (the picture 0; 4, 5,
    /// 15h, 31h): nonzero when the player says no.
    fn confirm(&mut self, m: &mut Machine, id: u32) -> u32;
}

/// CE46D: copy from `src` to `dst` up to the byte `stop` or a NUL, then
/// end `dst`.
fn copy_until(m: &mut Machine, mut dst: u32, mut src: u32, stop: u8) {
    loop {
        let c = m.r8(src);
        if c == stop || c == 0 || m.faulted() {
            break;
        }
        m.w8(dst, c);
        src = src.wrapping_add(1);
        dst = dst.wrapping_add(1);
    }
    m.w8(dst, 0);
}

/// CE49E: `c` in the first NUL from `p` on.
fn append_byte(m: &mut Machine, mut p: u32, c: u8) {
    while m.r8(p) != 0 && !m.faulted() {
        p = p.wrapping_add(1);
    }
    m.w8(p, c);
}

/// A1079 memchr (n bytes; 0 when absent).
fn memchr(m: &Machine, p: u32, c: u8, n: u32) -> u32 {
    for i in 0..n {
        let a = p.wrapping_add(i);
        if m.faulted() {
            return 0;
        }
        if m.r8(a) == c {
            return a;
        }
    }
    0
}

fn sx16(v: u32) -> i32 {
    v as u16 as i16 as i32
}

/// CD126: frame [1959AC] of the GFX at `gfx` (a word count of frames, the
/// width and the height; each frame a table of row dwords, the row's
/// offset from the GFX, or with bit 31 set a coded row C8017 unpacks
/// into CB104h) at (x, y) on [143550], its zero bytes left out.
pub fn gfx(m: &mut Machine, gfx: u32, x: u32, y: u32) -> Option<()> {
    let mut edi = x.wrapping_add(m.r32(ROWS.wrapping_add(y.wrapping_mul(4)))).wrapping_add(m.r32(SCREEN));
    let frames = m.r16(gfx);
    let width = m.r16(gfx.wrapping_add(2));
    let mut rows = m.r16(gfx.wrapping_add(4));
    let mut esi = gfx.wrapping_add(0xE);
    if frames != 1 {
        if frames == 0 {
            // the original divides by zero here
            m.r8(crate::machine::MEM_TOP);
            return None;
        }
        let f = (m.r16(FRAME) % frames).wrapping_mul(rows).wrapping_shl(2);
        esi = esi.wrapping_add(f as u32);
    }
    loop {
        let e = m.r32(esi);
        let src = if e & 0x8000_0000 != 0 {
            crate::image::coded_row(m, (e & 0x7FFF_FFFF).wrapping_add(gfx), ROW_BUF)?;
            ROW_BUF
        } else {
            gfx.wrapping_add(e)
        };
        let mut d = edi;
        let mut s = src;
        let mut n = width;
        loop {
            let b = m.r8(s);
            if b != 0 {
                m.w8(d, b);
            }
            if m.faulted() {
                return None;
            }
            s = s.wrapping_add(1);
            d = d.wrapping_add(1);
            n = n.wrapping_sub(1);
            if n == 0 {
                break;
            }
        }
        esi = esi.wrapping_add(4);
        edi = edi.wrapping_add(0x140);
        rows = rows.wrapping_sub(1);
        if rows == 0 {
            return Some(());
        }
    }
}

/// 5175B: roll the text by `dir` (signed: up while above 0, down while
/// below the limit), then the scroll's frame (the roll's low 3 bits) from
/// the GFX the roll's bit 3 picks of the two at `scrolls`, at y 77h.
pub fn roll(m: &mut Machine, scrolls: [u32; 2], dir: u32) -> Option<()> {
    let d = dir as u16;
    if (d as i16) < 0 && m.r16(SCROLL) != 0 {
        m.w16(SCROLL, m.r16(SCROLL).wrapping_add(d));
    } else if (d as i16) > 0 && (m.r16(SCROLL) as i16) < (m.r16(SCROLL_MAX) as i16) {
        m.w16(SCROLL, m.r16(SCROLL).wrapping_add(d));
    }
    let s = m.r16(SCROLL);
    m.w32(FRAME, (s & 7) as u32);
    let which = (s & 0xF) as i16 as i32 >> 3;
    gfx(m, scrolls[which as usize], 0, 0x77)
}

/// 516FD: the mouse hidden, the text rolled by `dir` (5175B), the text's
/// window (320x48 at y 87h, from [195C44] down the roll) drawn over it,
/// the mouse shown.
pub fn show(m: &mut Machine, h: &mut impl QuestionHooks, scrolls: [u32; 2], dir: u32) -> Option<()> {
    h.hide_mouse(m);
    roll(m, scrolls, dir)?;
    let src = (m.r16(SCROLL) as i16 as i32).wrapping_mul(0x140).wrapping_add(m.r32(WORK) as i32) as u32;
    crate::screen::picture(m, 0, 0x87, 0x140, 0x30, src)?;
    h.show_mouse(m);
    Some(())
}

/// 51490: a question not yet asked (rand % 40 + 1 until one isn't in
/// 19980C; the first draw is always taken past the 0 the list starts
/// with), noted; its text from record 9000 ("{n." found by atoi, the
/// text from 2 bytes on up to the next "{"), laid out line by line (each
/// up to FCh) into [195C44] at x 14h, a line height apart - "x)" noting
/// the line of answer x - with the screen kept aside; the roll's limit
/// set and the text shown from the top.
pub fn page(m: &mut Machine, h: &mut impl QuestionHooks, scrolls: [u32; 2]) -> Option<()> {
    m.guard(|m| page_inner(m, h, scrolls)).flatten()
}

fn page_inner(m: &mut Machine, h: &mut impl QuestionHooks, scrolls: [u32; 2]) -> Option<()> {
    let mut lines: u32 = 0;
    let mut q: u32 = 0;
    m.w16(SCROLL, 0);
    loop {
        let found = memchr(m, ASKED, sx16(q) as u8, 10);
        if m.faulted() {
            return None;
        }
        if found == 0 {
            break;
        }
        let v = crate::random::rand(m) as i32;
        q = (v % 0x28 + 1) as u32;
    }
    append_byte(m, ASKED, sx16(q) as u8);
    if m.faulted() {
        return None;
    }
    let rec = crate::text::load_record(m, h, 0x2328, 8, 0)?;
    let mut p = rec;
    let mut searched = 0u32;
    m.w16(QUESTION, q as u16);
    loop {
        let at = memchr(m, p, b'{', 0x7D00);
        if m.faulted() {
            return None;
        }
        p = at.wrapping_add(1);
        copy_until(m, BUF, p, b'.');
        let n = crate::character::atoi(m, BUF);
        if m.faulted() {
            return None;
        }
        if n == sx16(q) {
            break;
        }
        searched += 1;
        if searched > 0x10000 {
            // the original searches on for ever (no record 9000 holds it)
            m.bound_stop();
            return None;
        }
    }
    p = p.wrapping_add(2);
    let end = memchr(m, p, b'{', 0x7D00);
    m.w8(end, 0);
    if m.faulted() {
        return None;
    }
    let kept = alloc(m, 64000, QUESTION_C, 0xB0);
    memcpy_at(m, kept, m.r32(SCREEN), 64000, QUESTION_C, 0xB2, 4);
    memset_at(m, m.r32(SCREEN), 0, 64000, QUESTION_C, 0xB3, 4);
    if m.faulted() {
        return None;
    }
    while m.r8(p) != 0 && m.r8(p.wrapping_sub(1)) != 0 {
        copy_until(m, BUF, p, 0xFC);
        p = p.wrapping_add(strlen(m, BUF)).wrapping_add(1);
        let s = strchr(m, BUF, 0x29);
        if s != 0 {
            let letter = m.r8(s.wrapping_sub(1)) as u32;
            m.w8(LETTER_LINES.wrapping_add(letter), lines as u8);
        }
        let y = (sx16(lines)).wrapping_mul(sx16(m.r16(LINE_HEIGHT) as u32));
        crate::screen::text(m, 0x14, y as i16 as i32, BUF)?;
        lines = (lines & 0xFFFF_0000) | (lines.wrapping_add(1) & 0xFFFF);
        if m.faulted() {
            return None;
        }
    }
    memcpy_at(m, m.r32(WORK), m.r32(SCREEN), 64000, QUESTION_C, 0xC1, 4);
    memcpy_at(m, m.r32(SCREEN), kept, 64000, QUESTION_C, 0xC2, 4);
    if m.faulted() {
        return None;
    }
    if kept != 0 && kept != FREED {
        release(m, kept, QUESTION_C, 0xC3);
    }
    m.w16(SCROLL_MAX, (m.r16(LINE_HEIGHT) as u32).wrapping_mul(lines).wrapping_sub(0x34) as u16);
    show(m, h, scrolls, 0)?;
    if rec != 0 && rec != FREED {
        release(m, rec, QUESTION_C, 0xC7);
    }
    if m.faulted() { None } else { Some(()) }
}

/// 51991: lines `a` to `b` (a line height each) on the text's window as
/// rolled: the rows they cover (from 87h, cut to 87h..B7h) when any shows.
pub fn band(m: &Machine, a: u32, b: u32) -> Option<(u16, u16)> {
    let lh = m.r16(LINE_HEIGHT);
    let top = (a as u16).wrapping_mul(lh) as i16;
    let bot = (b as u16).wrapping_mul(lh) as i16;
    let s = m.r16(SCROLL) as i16;
    if top as i32 >= s as i32 + 0x30 || bot <= s {
        return None;
    }
    let y0 = if top < s { 0x87 } else { (top as u16).wrapping_sub(s as u16).wrapping_add(0x87) };
    let y1 = if bot as i32 > s as i32 + 0x30 { 0xB7 } else { (bot as u16).wrapping_sub(s as u16).wrapping_add(0x87) };
    Some((y0, y1))
}

/// 5183B: the answer chosen: 1-3 by the keys at 142326 / 142338 /
/// 142336, else by a click newly down (bit 0, [196279] the buttons
/// before) strictly inside an answer's rows (51991: a to b, b to c, c to
/// the last line's end); 0 for none.
pub fn chosen(m: &Machine) -> u32 {
    if m.r8(0x14_2326) != 0 {
        return 1;
    }
    if m.r8(0x14_2338) != 0 {
        return 2;
    }
    if m.r8(0x14_2336) != 0 {
        return 3;
    }
    let buttons = m.r8(0x12_AC00);
    if buttons & 1 == 0 || m.r8(0x19_6279) == buttons {
        return 0;
    }
    let y = m.r16(0x12_AC06) as i16;
    let line = |i: u32| m.r8(ANSWER_LINES + i) as u32;
    let last = sx16(m.r16(SCROLL_MAX).wrapping_add(0x30) as u32) as u32;
    for (k, (a, b)) in [(line(0), line(1)), (line(1), line(2)), (line(2), last)].into_iter().enumerate() {
        if let Some((y0, y1)) = band(m, a, b) {
            if (y0 as i16) < y && y < (y1 as i16) {
                return k as u32 + 1;
            }
        }
    }
    0
}

/// 51A5A: CLASSES.DAT loaded into [195C44]; the three counts (a, b, c as
/// a 24-bit key) looked up among its 3-byte keys from +12h: the first 30h
/// give class key/4, the next 12h key/4 + 0Ch; none ends the game ("Invalid
/// answer combination").
pub fn class_of(m: &mut Machine, h: &mut impl QuestionHooks) -> Option<u32> {
    h.load_file(m, CLASSES_DAT, m.r32(WORK))?;
    let mut p = m.r32(WORK).wrapping_add(0x12);
    let key = (m.r8(COUNTS + 2) as u32) << 16 | (m.r8(COUNTS + 1) as u32) << 8 | m.r8(COUNTS) as u32;
    for i in 0..0x30u32 {
        if m.r32(p) & 0xFF_FFFF == key {
            return Some(i >> 2);
        }
        p = p.wrapping_add(3);
    }
    for i in 0..0x12u32 {
        if m.r32(p) & 0xFF_FFFF == key {
            return Some((i >> 2) + 0xC);
        }
        p = p.wrapping_add(3);
    }
    if m.faulted() {
        return None;
    }
    if m.fatal_box(|m| h.error(m, INVALID)) {
        return None;
    }
    Some(0)
}

/// 517EC: answer kind `k`'s film (its sound 12h first).
fn film(m: &mut Machine, h: &mut impl QuestionHooks, k: u32) {
    h.sound(m, 0x12);
    let name = m.r32(FILMS.wrapping_add((k as u16 as i16 as i32 as u32).wrapping_mul(4)));
    h.film(m, name);
}

fn free_block(m: &mut Machine, p: u32, line: u32) -> u32 {
    if p != 0 && p != FREED {
        release(m, p, QUESTION_C, line);
        return FREED;
    }
    p
}

/// 51026: the questionnaire. The screen cleared and shown, the asked list
/// and the counts cleared, CHGN00I0.IMG (its palette times 4) on the
/// screen, the two scrolls loaded; ten questions (51490), each until an
/// answer is chosen (5183B), the text rolled up by a click on rows
/// 79h..8Bh (or the key at 142350), down by one on B5h..C7h (or 142358);
/// an answer counts its question's kind (up to 10), plays its film and
/// tints the kind's palette entry. Then the class (51A5A) offered: taken,
/// its CLASSnn.CFG into [195BEC]; refused, -1. Returns the class or -1
/// (signed 16-bit). None where the original stops or the input ends.
pub fn run(m: &mut Machine, h: &mut impl QuestionHooks) -> Option<u32> {
    m.guard(|m| run_inner(m, h)).flatten()
}

fn run_inner(m: &mut Machine, h: &mut impl QuestionHooks) -> Option<u32> {
    let mut left: u32 = 10;
    memset_at(m, m.r32(SCREEN), 0, 64000, QUESTION_C, 0x4F, 4);
    h.flip(m, 0x50);
    memset_at(m, ASKED, 0, 10, QUESTION_C, 0x51, 10);
    memset_at(m, COUNTS, 0, 3, QUESTION_C, 0x52, 3);
    if m.faulted() {
        return None;
    }
    // the tint's colour: red, green 0, blue by the count
    let mut rgb = [0u8; 3];
    m.w8(0x14_7964, m.r8(0x14_7964) & 0xFE);
    h.load_file(m, CHGN, m.r32(WORK))?;
    for i in 0..0x300u32 {
        let a = m.r32(WORK).wrapping_add(i).wrapping_add(0xFA00);
        m.w8(a, m.r8(a) << 2);
    }
    if m.faulted() {
        return None;
    }
    h.palette(m, m.r32(WORK).wrapping_add(0xFA00));
    memcpy_at(m, m.r32(SCREEN), m.r32(WORK), 64000, QUESTION_C, 0x5A, 4);
    let s0 = h.load_file(m, SCRL0, 0)?;
    let s1 = h.load_file(m, SCRL1, 0)?;
    // the two scrolls' pointers (the frame's locals)
    let mut scrolls = [s0, s1];
    loop {
        left = left.wrapping_sub(1);
        if left as u16 == 0xFFFF {
            break;
        }
        let mut done = false;
        m.w8(0x14_7964, m.r8(0x14_7964) & 0xFE);
        page(m, h, scrolls)?;
        while !done {
            if m.r8(0x14_2325) != 0 && m.r8(0x14_2335) != 0 && m.r8(0x14_2332) != 0 {
                h.keys(m);
            }
            m.w8(0x19_6279, m.r8(0x12_AC00));
            if !h.mouse(m) {
                m.bound_stop();
                return None;
            }
            let (x, y) = (m.r16(0x12_AC04) as i16 as i32, m.r16(0x12_AC06) as i16 as i32);
            h.cursor(m, x, y);
            let down = m.r8(0x12_AC00) & 1 != 0;
            let inside = |lo: i32, hi: i32| down && x > 0 && x < 0x140 && y > lo && y < hi;
            if inside(0x78, 0x8C) || m.r8(0x14_2350) != 0 {
                show(m, h, scrolls, 0xFFFF_FFFF)?;
            } else if inside(0xB4, 0xC8) || m.r8(0x14_2358) != 0 {
                show(m, h, scrolls, 1)?;
            }
            let a = chosen(m);
            if a != 0 {
                let at = ((m.r16(QUESTION) as i16 as i32 - 1) * 3 + a as i32) as u32;
                let k = m.r8(KINDS.wrapping_add(at)) as u32;
                if m.r8(COUNTS + k) < 10 {
                    m.w8(COUNTS + k, m.r8(COUNTS + k).wrapping_add(1));
                }
                rgb[2] = m.r8(SHADES + m.r8(COUNTS + k) as u32) << 2;
                film(m, h, k);
                let first = m.r8(TINTED + k) as u32;
                h.colours(m, rgb, first, 1);
                done = true;
            }
            h.flip(m, 0x7A);
            if m.faulted() {
                return None;
            }
        }
    }
    h.clear(m);
    h.flip(m, 0x7F);
    h.restore_palette(m);
    let k = class_of(m, h)?;
    let mut class = m.r8(CLASSES.wrapping_add(k)) as u32;
    if h.confirm(m, sx16(class.wrapping_add(0x834)) as u32) != 0 {
        class = 0xFFFF_FFFF;
    }
    if class as u16 != 0xFFFF {
        crate::heap::mc_site(m, QUESTION_C, 0x86);
        crate::printf::sprintf_args(m, BUF, CLASS_FMT, &[sx16(class) as u32])?;
        h.load_file(m, BUF, m.r32(CLASS))?;
    }
    scrolls[0] = free_block(m, scrolls[0], 0x8A);
    scrolls[1] = free_block(m, scrolls[1], 0x8B);
    let _ = scrolls;
    memset_at(m, m.r32(SCREEN), 0, 64000, QUESTION_C, 0x8C, 4);
    h.flip(m, 0x8D);
    h.restore_palette(m);
    if m.faulted() {
        return None;
    }
    Some(sx16(class) as u32)
}
