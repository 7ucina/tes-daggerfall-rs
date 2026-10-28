//! pflc.c: the game's FLC player (the daedra's summoning movies,
//! ARENA2\*.FLC). A player is a 2Ch-byte record:
//!
//! - +0 flags (word): 1, 2, 40h the three buffers allocated here (and
//!   freed by the close); 4 stop; 8 a new palette to send; 10h ignore
//!   palette chunks; 80h a whole-frame chunk goes to the frame buffer, not
//!   the screen
//! - +2 the file's handle (word), +4 its frames, +6 the frames left in
//!   this pass, +8 the ticks a frame lasts (the header's speed / 55 + 1)
//! - +0Ah the second frame's offset (where a loop starts again)
//! - +0Eh x, +10h y, +12h width, +14h height (words)
//! - +16h the chunk buffer, +1Ah the palette (300h, then 300h of the
//!   chunk read and 202h more), +1Eh the frame buffer
//! - +2Bh the passes left (FFh: for ever)
//!
//! Each frame (5247B) skips to the next F1FAh frame chunk and decodes its
//! sub-chunks into the frame buffer, which is then copied to the screen
//! (144F68). The decoders are the game's own variants of the FLC ones:
//! the line-compressed 0Ch reads one column skip per line, not per
//! packet; the word-delta 7 takes 8000h words as a line of their own.
use crate::clib;
use crate::cstring::{memcpy_at, memset_at, strlen};
use crate::heap;
use crate::machine::Machine;
use crate::screen;

/// pflc.c's name, for the checked copies and allocations.
pub const PFLC_C: u32 = 0x17_5404;
/// The working screen.
const SCREEN: u32 = 0x14_3550;
/// The BIOS tick count.
const TICKS: u32 = 0x46C;
/// The text the movie's lines are drawn from (a TEXT.RSC record or a
/// quest's message).
pub const LINES: u32 = 0x19_0FE4;
/// The running quest's record (4A748 reads its message, else 4A6B5).
const QUEST: u32 = 0x19_9764;
/// The mouse's buttons, and their last state.
const MOUSE: u32 = 0x12_AC00;
const MOUSE_WAS: u32 = 0x19_6279;
/// The escape key's and the space bar's states.
const ESCAPE: u32 = 0x14_231D;
const SPACE: u32 = 0x14_2339;
/// The original's stack locals: a chunk header (and the open's 10-byte
/// read), the frame's chunk count, the open's 80h-byte header.
const LOCAL: u32 = crate::disk::SCRATCH + 0xC000;
const COUNT: u32 = crate::disk::SCRATCH + 0xC010;
const HEADER: u32 = crate::disk::SCRATCH + 0xC020;

/// What the player reaches by address.
pub trait FlcHooks {
    /// 6CD6E: open a data file; the handle.
    fn open(&mut self, m: &mut Machine, name: u32) -> u32;
    /// 9DEA7: close a handle.
    fn close(&mut self, m: &mut Machine, h: u32);
    /// 12D887: the VGA's palette read into `buf` (300h bytes).
    fn dac_read(&mut self, m: &mut Machine, buf: u32);
    /// CD33A: `n` entries of the palette at `pal` from index `from` sent.
    fn palette(&mut self, m: &mut Machine, pal: u32, from: u32, n: u32);
    /// A1023 of the screen to the VGA's A0000h (at pflc.c's `line`).
    fn present(&mut self, m: &mut Machine, line: u32);
    /// 12B136: the mouse read.
    fn mouse(&mut self, m: &mut Machine);
    /// 4A6B5: TEXT.RSC's record `id` into 190FE4.
    fn text_record(&mut self, m: &mut Machine, id: u32);
    /// 4A748: quest `quest`'s message `msg` into 190FE4.
    fn quest_message(&mut self, m: &mut Machine, quest: u32, msg: u32);
    /// A0ED9, A0F5C and 50069: the movie wasn't found; the fatal box.
    fn fatal(&mut self, m: &mut Machine, name: u32);
    /// 7CA85: `s` centred on x with a shadow.
    fn text(&mut self, m: &mut Machine, s: u32, x: i32, y: i32, fg: u8, shadow: u8) {
        let _ = screen::text_centred_in(m, s, x, y, fg, shadow);
    }
    /// CE92C: XnGine's wait for every key to be let go (with its handler
    /// installed, [142306]); nothing where none is held.
    fn keys_up(&mut self, _m: &mut Machine) {
        crate::engine::noop(0xC_E92C);
    }
}

fn sx16(v: u32) -> i32 {
    v as u16 as i16 as i32
}

fn w(m: &Machine, p: u32) -> i32 {
    sx16(m.r16(p.wrapping_add(0x12)) as u32)
}

fn fb(m: &Machine, p: u32) -> u32 {
    m.r32(p.wrapping_add(0x1E))
}

/// The frame buffer's byte at row `y`, column `x`.
fn at(m: &Machine, p: u32, y: i32, x: i32) -> u32 {
    (y.wrapping_mul(w(m, p)) as u32).wrapping_add(fb(m, p)).wrapping_add(x as u32)
}

/// 527D6: a colour chunk at `data` into the palette at `pal`: packets of
/// a skip (entries), a count (0: 100h) and the count's RGB triples, copied
/// as they are or (`shift`) each shifted down to six bits.
pub fn colours(m: &mut Machine, mut pal: u32, mut data: u32, shift: bool) {
    let n = m.r16(data) as i16;
    data = data.wrapping_add(2);
    let mut i: u32 = 0;
    while (i as i16) < n {
        pal = pal.wrapping_add(m.r8(data) as u32 * 3);
        let mut cnt = m.r8(data.wrapping_add(1)) as u32;
        data = data.wrapping_add(2);
        cnt = if cnt as u16 == 0 { 0x100 } else { sx16(cnt) as u32 };
        if shift {
            let mut j: u32 = 0;
            while (j as i16) < cnt as i16 {
                for k in 0..3 {
                    m.w8(pal.wrapping_add(k), m.r8(data.wrapping_add(k)) >> 2);
                }
                j = j.wrapping_add(1);
                data = data.wrapping_add(3);
                pal = pal.wrapping_add(3);
            }
        } else {
            let len = sx16(cnt.wrapping_mul(3));
            memcpy_at(m, pal, data, len as u32, PFLC_C, 0x19C, 4);
            data = data.wrapping_add(len as u32);
            pal = pal.wrapping_add(len as u32);
        }
        if m.faulted() {
            return;
        }
        i = i.wrapping_add(1);
    }
}

/// 528FB: a byte-run chunk (0Fh): each line a packet count (skipped), then
/// runs - a positive count and the byte it repeats, a negative one and as
/// many bytes - until the width is filled.
pub fn byte_run(m: &mut Machine, mut buf: u32, p: u32) {
    let mut y: i32 = 0;
    while (y as i16 as i32) < sx16(m.r16(p.wrapping_add(0x14)) as u32) {
        buf = buf.wrapping_add(1);
        let mut x: u16 = 0;
        loop {
            let c = m.r8(buf) as i8;
            buf = buf.wrapping_add(1);
            if c > 0 {
                let d = at(m, p, y as i16 as i32, x as i16 as i32);
                memset_at(m, d, m.r8(buf) as u32, c as i32 as u32, PFLC_C, 0x1BB, 4);
                x = x.wrapping_add(c as i16 as u16);
                buf = buf.wrapping_add(1);
            } else if c < 0 {
                let d = at(m, p, y as i16 as i32, x as i16 as i32);
                memcpy_at(m, d, buf, (-(c as i32)) as u32, PFLC_C, 0x1C1, 4);
                x = x.wrapping_sub(c as i16 as u16);
                buf = buf.wrapping_sub(c as i32 as u32);
            }
            if m.faulted() {
                return;
            }
            if (x as i16 as i32) >= w(m, p) {
                break;
            }
        }
        y = y.wrapping_add(1);
    }
}

/// 529FA: a line-compressed chunk (0Ch): the first line and the lines;
/// each line a packet count, one column skip, then packets - a negative
/// count and the byte it repeats, a positive one and as many bytes.
pub fn line_delta(m: &mut Machine, mut buf: u32, p: u32) {
    let start = sx16(m.r16(buf) as u32);
    let lines = sx16(m.r16(buf.wrapping_add(2)) as u32);
    buf = buf.wrapping_add(4);
    let mut y = start as u32;
    while sx16(y) < start + lines {
        let pk = m.r8(buf);
        buf = buf.wrapping_add(1);
        if pk != 0 {
            let mut x = m.r8(buf) as u16;
            buf = buf.wrapping_add(1);
            let mut j: u32 = 0;
            while (pk as i32) > (j as i16 as i32) {
                let c = m.r8(buf) as i8;
                buf = buf.wrapping_add(1);
                let row = (sx16(y).wrapping_mul(w(m, p)) as u32).wrapping_add(fb(m, p));
                if c < 0 {
                    let d = (x as u32).wrapping_add(row);
                    memset_at(m, d, m.r8(buf) as u32, (-(c as i32)) as u32, PFLC_C, 0x1EC, 4);
                    x = x.wrapping_sub(c as i16 as u16);
                    buf = buf.wrapping_add(1);
                } else if c > 0 {
                    let d = (x as u32).wrapping_add(row);
                    memcpy_at(m, d, buf, c as u32, PFLC_C, 0x1F2, 4);
                    x = x.wrapping_add(c as i16 as u16);
                    buf = buf.wrapping_add(c as i32 as u32);
                }
                if m.faulted() {
                    return;
                }
                j = j.wrapping_add(1);
            }
        }
        y = y.wrapping_add(1);
    }
}

/// CE483: `n` bytes (rounded down to words) of the word `v` at `d`.
fn fill_words(m: &mut Machine, d: u32, v: u16, n: u32) {
    let words = (n & 0xFFFF) >> 1;
    for i in 0..words {
        m.w16(d.wrapping_add(i * 2), v);
        if m.faulted() {
            return;
        }
    }
}

/// 52B50: a word-delta chunk (7): the lines; each a word - C000h and up
/// lines skipped, 8000h a line's last byte, 0 an empty line, else the
/// packets (with a column skip before each) - a negative count and the
/// word it repeats, a positive one and as many words; at most 200 lines.
pub fn word_delta(m: &mut Machine, mut buf: u32, p: u32) {
    let lines = m.r16(buf) as i16;
    buf = buf.wrapping_add(2);
    let mut n: u32 = 0;
    let mut y: u32 = 0;
    while sx16(y) < 200 && (n as i16) < lines {
        let wv = m.r16(buf) as u32;
        buf = buf.wrapping_add(2);
        if sx16(wv) as u32 & 0xC000 == 0xC000 {
            y = y.wrapping_sub(wv);
        } else if sx16(wv) as u32 & 0xC000 == 0x8000 {
            let d = (w(m, p).wrapping_mul(sx16(y).wrapping_add(1)) as u32).wrapping_add(fb(m, p)).wrapping_sub(1);
            m.w8(d, wv as u8);
        } else if wv as u16 != 0 {
            let mut x = m.r8(buf) as u16;
            buf = buf.wrapping_add(1);
            let mut j: u32 = 0;
            while (j as i16) < wv as i16 {
                let c = m.r8(buf) as i8;
                buf = buf.wrapping_add(1);
                let row = (w(m, p).wrapping_mul(sx16(y)) as u32).wrapping_add(fb(m, p));
                if c < 0 {
                    let n2 = ((-(c as i32)) * 2) as u32;
                    fill_words(m, (x as u32).wrapping_add(row), m.r16(buf), n2);
                    x = x.wrapping_sub((c as i16 as u16).wrapping_mul(2));
                    buf = buf.wrapping_add(2);
                } else if c > 0 {
                    let n2 = (c as i32 * 2) as u32;
                    memcpy_at(m, (x as u32).wrapping_add(row), buf, n2, PFLC_C, 0x234, 4);
                    x = x.wrapping_add((c as i16 as u16).wrapping_mul(2));
                    buf = buf.wrapping_add(n2);
                }
                if m.faulted() {
                    return;
                }
                if (j as i16 as i32) < sx16(wv) - 1 {
                    x = x.wrapping_add(m.r8(buf) as u16);
                    buf = buf.wrapping_add(1);
                }
                j = j.wrapping_add(1);
            }
            y = y.wrapping_add(1);
            n = n.wrapping_add(1);
        } else {
            y = y.wrapping_add(1);
            n = n.wrapping_add(1);
        }
        if m.faulted() {
            return;
        }
    }
}

/// The handle (the record's +2 word).
fn handle(m: &Machine, p: u32) -> u32 {
    m.r16(p.wrapping_add(2)) as u32
}

/// A palette chunk (4 or 0Bh): skipped under flag 10h, else the VGA's
/// palette read after the palette, the chunk read over it and decoded.
fn palette_chunk(m: &mut Machine, h: &mut impl FlcHooks, p: u32, size: u32) {
    let hd = handle(m, p);
    if m.r16(p) & 0x10 != 0 {
        clib::lseek(m, hd, size & 0xFFFF, 1);
        return;
    }
    let pal = m.r32(p.wrapping_add(0x1A));
    h.dac_read(m, pal.wrapping_add(0x300));
    if m.stopped() {
        return;
    }
    clib::read(m, hd, pal.wrapping_add(0x300), size & 0xFFFF);
    let pal = m.r32(p.wrapping_add(0x1A));
    colours(m, pal, pal.wrapping_add(0x300), false);
    if m.stopped() {
        return;
    }
    m.w8(p, m.r8(p) | 8);
}

/// 5247B: the next frame: past chunks to an F1FAh frame, its sub-chunks
/// decoded, the frame buffer copied to the screen at (x, y).
pub fn frame(m: &mut Machine, h: &mut impl FlcHooks, p: u32) -> Option<()> {
    m.guard(|m| frame_in(m, h, p))?
}

fn frame_in(m: &mut Machine, h: &mut impl FlcHooks, p: u32) -> Option<()> {
    let hd = handle(m, p);
    // the chunk header's local (its size, its kind) and the count's; a
    // short read leaves what was there
    loop {
        clib::read(m, hd, LOCAL, 6);
        if m.r16(LOCAL.wrapping_add(4)) == 0xF1FA {
            break;
        }
        // past the file's end the search never ends
        if m.count_bound(0x5_247B, 0x10000) {
            return None;
        }
        clib::lseek(m, hd, m.r32(LOCAL).wrapping_sub(6), 1);
    }
    clib::read(m, hd, COUNT, 2);
    let count = sx16(m.r16(COUNT) as u32);
    clib::lseek(m, hd, 8, 1);
    let mut i: u32 = 0;
    while ((i & 0xFFFF) as i32) < count {
        clib::read(m, hd, LOCAL, 6);
        let size = m.r32(LOCAL).wrapping_sub(6);
        m.w32(LOCAL, size);
        let kind = m.r16(LOCAL.wrapping_add(4));
        let chunk = m.r32(p.wrapping_add(0x16));
        match kind {
            4 | 0xB => palette_chunk(m, h, p, size),
            7 => {
                clib::read(m, hd, chunk, size & 0xFFFF);
                word_delta(m, m.r32(p.wrapping_add(0x16)), p);
            }
            0xC => {
                clib::read(m, hd, chunk, size & 0xFFFF);
                line_delta(m, m.r32(p.wrapping_add(0x16)), p);
            }
            0xD => {
                let n = sx16(m.r16(p.wrapping_add(0x12)) as u32).wrapping_mul(sx16(m.r16(p.wrapping_add(0x14)) as u32));
                memset_at(m, fb(m, p), 0, n as u32, PFLC_C, 0x15B, 4);
            }
            0xF => {
                clib::read(m, hd, chunk, size & 0xFFFF);
                byte_run(m, m.r32(p.wrapping_add(0x16)), p);
            }
            0x10 => {
                let to = if m.r16(p) & 0x80 == 0 { m.r32(SCREEN) } else { fb(m, p) };
                clib::read(m, hd, to, size & 0xFFFF);
            }
            _ => {
                clib::lseek(m, hd, size, 1);
            }
        }
        if m.stopped() {
            return None;
        }
        i = i.wrapping_add(1);
    }
    let r16 = |m: &Machine, o: u32| sx16(m.r16(p.wrapping_add(o)) as u32);
    screen::blit(m, r16(m, 0xE), r16(m, 0x10), r16(m, 0x12), r16(m, 0x14), fb(m, p))?;
    Some(())
}

/// 523C1: a frame (unless stopped: then the passes cleared and 1); a new
/// palette sent; 0.
pub fn step(m: &mut Machine, h: &mut impl FlcHooks, p: u32) -> Option<u32> {
    m.guard(|m| step_in(m, h, p))?
}

/// 5209D: open the movie `name` into the record `p`: the header (frames,
/// speed, size, the second frame's offset), the buffers allocated where
/// none are given, a position chunk (F100h, kind 3) centring it, the
/// file at the first frame. 0 if it didn't open (a handle of 0).
pub fn open(m: &mut Machine, h: &mut impl FlcHooks, name: u32, p: u32) -> Option<u32> {
    m.guard(|m| open_in(m, h, name, p))?
}

fn open_in(m: &mut Machine, h: &mut impl FlcHooks, name: u32, p: u32) -> Option<u32> {
    let hd = h.open(m, name);
    if m.stopped() {
        return None;
    }
    m.w16(p.wrapping_add(2), hd as u16);
    if (hd & 0xFFFF) < 1 {
        return Some(0);
    }
    let hd = hd & 0xFFFF;
    let b = HEADER;
    clib::read(m, hd, b, 0x80);
    let rd = |m: &Machine, o: u32| m.r32(b.wrapping_add(o));
    m.w16(p.wrapping_add(4), rd(m, 6) as u16);
    m.w16(p.wrapping_add(8), (rd(m, 0x10) / 0x37 + 1) as u16);
    m.w16(p.wrapping_add(0x12), rd(m, 8) as u16);
    m.w16(p.wrapping_add(0x14), rd(m, 0xA) as u16);
    m.w16(p.wrapping_add(0xE), 0);
    m.w16(p.wrapping_add(0x10), 0);
    let first = rd(m, 0x50);
    m.w32(p.wrapping_add(0xA), rd(m, 0x54));
    let area = |m: &Machine| sx16(m.r16(p.wrapping_add(0x14)) as u32).wrapping_mul(sx16(m.r16(p.wrapping_add(0x12)) as u32)) as u32;
    if m.r32(p.wrapping_add(0x16)) == 0 {
        m.w8(p, m.r8(p) | 1);
        let a = heap::alloc(m, area(m), PFLC_C, 0xE1);
        m.w32(p.wrapping_add(0x16), a);
    }
    if m.r32(p.wrapping_add(0x1A)) == 0 {
        m.w8(p, m.r8(p) | 2);
        let a = heap::alloc(m, 0x802, PFLC_C, 0xE7);
        m.w32(p.wrapping_add(0x1A), a);
    }
    memset_at(m, m.r32(p.wrapping_add(0x1A)), 0, 0x802, PFLC_C, 0xE9, 4);
    if m.stopped() {
        return None;
    }
    // the 10-byte local: a chunk's size and kind, then (re-read) the
    // position chunk's kind, x and y
    let c = LOCAL;
    clib::read(m, hd, c, 10);
    if m.r16(c.wrapping_add(4)) == 0xF100 {
        clib::read(m, hd, c, 8);
        if m.r16(c) as i16 == 3 {
            let x = sx16(m.r16(c.wrapping_add(4)) as u32) - (sx16(m.r16(p.wrapping_add(0x12)) as u32) >> 1);
            m.w16(p.wrapping_add(0xE), x as u16);
            let y = sx16(m.r16(c.wrapping_add(6)) as u32) - (sx16(m.r16(p.wrapping_add(0x14)) as u32) >> 1);
            m.w16(p.wrapping_add(0x10), y as u16);
        }
    }
    clib::lseek(m, hd, first, 0);
    m.w16(p.wrapping_add(6), 1);
    if m.r32(p.wrapping_add(0x1E)) == 0 {
        m.w8(p, m.r8(p) | 0x40);
        let a = heap::alloc(m, area(m), PFLC_C, 0xFF);
        m.w32(p.wrapping_add(0x1E), a);
    }
    if m.stopped() {
        return None;
    }
    Some(1)
}

/// 522B7: the buffers this record allocated freed (and marked 97979797h),
/// the file closed.
pub fn close(m: &mut Machine, h: &mut impl FlcHooks, p: u32) -> Option<()> {
    m.guard(|m| close_in(m, h, p))?
}

fn close_in(m: &mut Machine, h: &mut impl FlcHooks, p: u32) -> Option<()> {
    for (bit, off, line) in [(1u16, 0x16u32, 0x107u32), (2, 0x1A, 0x108), (0x40, 0x1E, 0x109)] {
        if m.r16(p) & bit != 0 {
            let b = m.r32(p.wrapping_add(off));
            if b != 0 && b != 0x9797_9797 {
                heap::release(m, b, PFLC_C, line);
                m.w32(p.wrapping_add(off), 0x9797_9797);
            }
        }
        if m.stopped() {
            return None;
        }
    }
    h.close(m, handle(m, p));
    Some(())
}

/// 52D3C: up to four of the lines at `s` drawn centred (y 96h on, 10
/// apart); the rest, or 0 at their end.
pub fn lines(m: &mut Machine, h: &mut impl FlcHooks, s: u32) -> Option<u32> {
    m.guard(|m| lines_in(m, h, s))?
}

/// 51CF9: the frame shown: a picture smaller than the screen put on it
/// (144FB4) first; the screen to the VGA (but a whole-screen one's last
/// frame only while passes remain).
pub fn show(m: &mut Machine, h: &mut impl FlcHooks, p: u32) -> Option<()> {
    m.guard(|m| show_in(m, h, p))?
}

fn show_in(m: &mut Machine, h: &mut impl FlcHooks, p: u32) -> Option<()> {
    let r = |m: &Machine, o: u32| sx16(m.r16(p.wrapping_add(o)) as u32);
    if r(m, 0x12) != 0x140 || r(m, 0x14) != 0xC8 {
        screen::picture(m, r(m, 0xE), r(m, 0x10), r(m, 0x12), r(m, 0x14), fb(m, p))?;
        h.present(m, 0x71);
    } else if m.r16(p.wrapping_add(6)) != 0 {
        h.present(m, 0x75);
    } else if m.r8(p.wrapping_add(0x2B)) > 1 {
        h.present(m, 0x76);
    }
    Some(())
}

/// A key down ([142307], the last scan code) or a mouse button.
fn interrupted(m: &Machine) -> bool {
    m.r8(0x14_2307) != 0 || m.r8(MOUSE) & 3 != 0
}

/// 51B3E: the questionnaire's film `name` with the record `p` (its caller
/// clears it and sets the flags 10h): 1 where it doesn't open; the
/// button's release waited for, the keys' (CE92C); a movie of over 100h
/// frames plays 10h fewer (kept). Each frame stepped (523C1: a stop ends
/// the pass) and shown (51CF9), then held its ticks; a key or a button
/// ends it (closed, the keys waited for: 1). At a pass's end: no passes
/// left ([+2Bh] 0) ends it the same way (1); counted passes down to 0
/// end it with 0 (+2Ah FFh first); else the file back at the second
/// frame. Passes of 0 play one frame fewer than the movie has.
pub fn film(m: &mut Machine, h: &mut impl FlcHooks, name: u32, p: u32) -> Option<u32> {
    m.guard(|m| film_in(m, h, name, p))?
}

fn film_in(m: &mut Machine, h: &mut impl FlcHooks, name: u32, p: u32) -> Option<u32> {
    if open_in(m, h, name, p)? == 0 {
        return Some(1);
    }
    m.w8(p.wrapping_add(0x2A), 0xFF);
    while m.r8(MOUSE) != 0 {
        h.mouse(m);
        if m.stopped() || m.count_bound(0x5_1B3E, 0x10_0000) {
            return None;
        }
    }
    h.keys_up(m);
    if m.stopped() {
        return None;
    }
    if m.r16(p.wrapping_add(4)) > 0x100 {
        m.w16(p.wrapping_add(4), m.r16(p.wrapping_add(4)).wrapping_sub(0x10));
    }
    loop {
        let left = m.r16(p.wrapping_add(6)).wrapping_add(m.r16(p.wrapping_add(4)));
        m.w16(p.wrapping_add(6), left);
        if m.r8(p.wrapping_add(0x2B)) == 0 {
            m.w16(p.wrapping_add(6), m.r16(p.wrapping_add(6)).wrapping_sub(1));
        }
        loop {
            let n = m.r16(p.wrapping_add(6));
            m.w16(p.wrapping_add(6), n.wrapping_sub(1));
            if n == 0 {
                break;
            }
            let start = m.r32(TICKS);
            if step_in(m, h, p)? != 0 {
                break;
            }
            show_in(m, h, p)?;
            h.mouse(m);
            if m.stopped() {
                return None;
            }
            if interrupted(m) {
                return film_end(m, h, p, 1);
            }
            loop {
                let held = m.r32(TICKS).wrapping_sub(start) as i32;
                if held >= m.r16(p.wrapping_add(8)) as i32 {
                    break;
                }
                h.mouse(m);
                if m.stopped() {
                    return None;
                }
                if interrupted(m) {
                    return film_end(m, h, p, 1);
                }
                if m.count_bound(0x5_1B3E, 0x10_0000) {
                    return None;
                }
            }
        }
        let passes = m.r8(p.wrapping_add(0x2B));
        if passes == 0 {
            return film_end(m, h, p, 1);
        }
        if passes != 0xFF {
            m.w8(p.wrapping_add(0x2B), passes - 1);
            if passes - 1 == 0 {
                m.w8(p.wrapping_add(0x2A), 0xFF);
                return film_end(m, h, p, 0);
            }
        }
        let first = m.r32(p.wrapping_add(0xA));
        clib::lseek(m, handle(m, p), first, 0);
        m.w16(p.wrapping_add(6), 0);
    }
}

/// The film's end (522B7, CE92C): `v`.
fn film_end(m: &mut Machine, h: &mut impl FlcHooks, p: u32, v: u32) -> Option<u32> {
    close_in(m, h, p)?;
    h.keys_up(m);
    if m.stopped() { None } else { Some(v) }
}

/// 51DCF: play the movie `name` with the record `p` and the text `text`
/// (TEXT.RSC's record, or the running quest's message): each frame
/// stepped and shown, its lines drawn four at a time, each held its ticks
/// (a click moves the text on, or past its end with `skippable` 0 ends
/// the movie); with `skippable`, escape gives 1 and space 2 once the
/// text is through; else 0 at the end of its passes.
pub fn play(m: &mut Machine, h: &mut impl FlcHooks, name: u32, p: u32, text: u32, skippable: u32) -> Option<u32> {
    m.guard(|m| play_in(m, h, name, p, text, skippable))?
}

fn play_in(m: &mut Machine, h: &mut impl FlcHooks, name: u32, p: u32, text: u32, skippable: u32) -> Option<u32> {
    memset_at(m, p, 0, 0x2C, PFLC_C, 0x7F, 4);
    if m.stopped() {
        return None;
    }
    if open_in(m, h, name, p)? == 0 {
        h.fatal(m, name);
        if m.stopped() {
            return None;
        }
    }
    memset_at(m, m.r32(SCREEN), 0, 0xFA00, PFLC_C, 0x87, 4);
    m.w8(p.wrapping_add(0x2B), 0xFF);
    let q = m.r32(QUEST);
    if q != 0 {
        h.quest_message(m, q, text);
    } else {
        h.text_record(m, text);
    }
    if m.stopped() {
        return None;
    }
    let mut i: u32 = 0;
    while m.r8(LINES.wrapping_add(i)) != 0 {
        if m.r8(LINES.wrapping_add(i)) & 0x80 != 0 {
            m.w8(LINES.wrapping_add(i), 0);
        }
        i = i.wrapping_add(1);
    }
    let mut shown = LINES;
    loop {
        let left = m.r16(p.wrapping_add(6)).wrapping_add(m.r16(p.wrapping_add(4)));
        m.w16(p.wrapping_add(6), left);
        if m.r8(p.wrapping_add(0x2B)) == 0 {
            m.w16(p.wrapping_add(6), m.r16(p.wrapping_add(6)).wrapping_sub(1));
        }
        loop {
            let n = m.r16(p.wrapping_add(6));
            m.w16(p.wrapping_add(6), n.wrapping_sub(1));
            if n == 0 {
                break;
            }
            let start = m.r32(TICKS);
            if step_in(m, h, p)? != 0 {
                break;
            }
            let rest = lines_in(m, h, shown)?;
            if m.r16(p.wrapping_add(6)) != 0 {
                h.present(m, 0xA3);
            } else if m.r8(p.wrapping_add(0x2B)) > 1 {
                h.present(m, 0xA4);
            }
            if m.stopped() {
                return None;
            }
            loop {
                m.w8(MOUSE_WAS, m.r8(MOUSE));
                h.mouse(m);
                if m.stopped() {
                    return None;
                }
                if rest == 0 && skippable != 0 {
                    if m.r8(ESCAPE) != 0 {
                        close_in(m, h, p)?;
                        return Some(1);
                    }
                    if m.r8(SPACE) != 0 {
                        close_in(m, h, p)?;
                        return Some(2);
                    }
                }
                if m.r8(MOUSE) != 0 && m.r8(MOUSE_WAS) == 0 {
                    if rest != 0 {
                        shown = rest;
                    } else if skippable == 0 {
                        close_in(m, h, p)?;
                        return Some(0);
                    }
                }
                let held = m.r32(TICKS).wrapping_sub(start) as i32;
                if held >= m.r16(p.wrapping_add(8)) as i32 {
                    break;
                }
                if m.count_bound(0x5_1DCF, 0x10_0000) {
                    return None;
                }
            }
        }
        let passes = m.r8(p.wrapping_add(0x2B));
        if passes == 0 {
            break;
        }
        if passes != 0xFF {
            m.w8(p.wrapping_add(0x2B), passes - 1);
            if passes - 1 == 0 {
                break;
            }
        }
        let first = m.r32(p.wrapping_add(0xA));
        clib::lseek(m, handle(m, p), first, 0);
        m.w16(p.wrapping_add(6), 0);
    }
    close_in(m, h, p)?;
    Some(0)
}

fn step_in(m: &mut Machine, h: &mut impl FlcHooks, p: u32) -> Option<u32> {
    if m.r16(p) & 4 == 0 {
        frame_in(m, h, p)?;
        if m.r16(p) & 4 == 0 {
            if m.r16(p) & 8 != 0 && m.r16(p) & 0x10 == 0 {
                m.w8(p, m.r8(p) & 0xF7);
                let pal = m.r32(p.wrapping_add(0x1A));
                h.palette(m, pal, 0, 0x100);
                if m.stopped() {
                    return None;
                }
            }
            return Some(0);
        }
    }
    m.w8(p.wrapping_add(0x2B), 0);
    Some(1)
}

fn lines_in(m: &mut Machine, h: &mut impl FlcHooks, mut s: u32) -> Option<u32> {
    let mut i = 0;
    let mut y: u32 = 0x96;
    while m.r8(s) != 0 && i < 4 {
        h.text(m, s, 0xA0, sx16(y), 0x91, 0x9C);
        if m.stopped() {
            return None;
        }
        y = y.wrapping_add(0xA);
        i += 1;
        s = s.wrapping_add(strlen(m, s)).wrapping_add(1);
    }
    Some(if m.r8(s) != 0 { s } else { 0 })
}
