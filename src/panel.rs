//! The frame's text panel (7CD98, set by 7CD64): the text at [1A59E8],
//! its lines (carriage-return separated) centred on the view in a box
//! darkened through the shade table (CD0F1), drawn each frame until a
//! click lets it go.
//!
//! Nothing in the game calls 7CD64, so [1A59E8] stays 0 and the panel
//! never shows; the frame calls 7CD98 every time all the same.
use crate::machine::Machine;
use crate::{screen, talk};

/// The panel's text, or 0.
pub const TEXT: u32 = 0x1A_59E8;
/// The shown state and the one it goes back to.
const SHOWN: u32 = 0x19_6272;
const SHOWN_BEFORE: u32 = 0x19_6275;
const MOUSE: u32 = 0x12_AC00;
const HELD: u32 = 0x19_6279;
/// The line being measured or drawn.
const LINE: u32 = 0x19_03A4;
/// The shade tables' base; row 14h darkens.
const SHADES: u32 = 0x13_6915;

/// 7CD64: show `text` in the panel (the shown state kept to go back to,
/// then 2).
pub fn show(m: &mut Machine, text: u32) {
    m.w8(SHOWN_BEFORE, m.r8(SHOWN));
    m.w8(SHOWN, 2);
    m.w32(TEXT, text);
}

/// CE300: the line at `src` into `dst`, up to a NUL or a carriage return
/// (ending it with a NUL); past what ended it.
pub fn split_line(m: &mut Machine, mut dst: u32, mut src: u32) -> u32 {
    loop {
        let mut c = m.r8(src);
        src = src.wrapping_add(1);
        if m.faulted() {
            return src;
        }
        if c == 0xD {
            c = 0;
        }
        m.w8(dst, c);
        if c == 0 || m.faulted() {
            return src;
        }
        dst = dst.wrapping_add(1);
    }
}

/// CD0F1: darken the `w` x `h` box at (x, y) through row 14h of the
/// shade table: each byte replaced by the table's entry for it (the
/// table's low address byte the pixel itself). Rows 140h apart from the
/// row table's start; a width or height of 0 runs round the 32 bits.
pub fn shade(m: &mut Machine, x: u32, y: u32, w: u32, h: u32) {
    let mut row = x
        .wrapping_add(m.r32(screen::ROWS.wrapping_add(y.wrapping_mul(4))))
        .wrapping_add(m.r32(screen::SCREEN));
    let table = m.r32(SHADES).wrapping_add(0x1400) & !0xFF;
    let mut rows = h;
    loop {
        let (mut p, mut n) = (row, w);
        loop {
            let v = m.r8(p);
            let s = m.r8(table | v as u32);
            m.w8(p, s);
            if m.faulted() {
                return;
            }
            p = p.wrapping_add(1);
            n = n.wrapping_sub(1);
            if n == 0 {
                break;
            }
        }
        row = row.wrapping_add(0x140);
        rows = rows.wrapping_sub(1);
        if rows == 0 {
            return;
        }
    }
}

/// 7CD98: with a text in the panel, its lines counted and the widest
/// measured (5A4A9, a signed word compare); the box (half that width
/// plus 5 to each side of 0A0h, the lines' 10 rows each and 10 more,
/// centred on row 64h) darkened (CD0F1); the lines drawn from (0A5h less
/// the half width, 64h less 5 a line) 10 rows apart (5A54A); then with
/// the panel shown as 1, the left button up and [196279] bit 0 set, the
/// shown state put back and the text dropped. None where the original
/// faults.
pub fn frame(m: &mut Machine) -> Option<()> {
    m.guard(frame_body).flatten()
}

fn frame_body(m: &mut Machine) -> Option<()> {
    let text = m.r32(TEXT);
    if text == 0 {
        return Some(());
    }
    let (mut n, mut widest, mut p) = (0u32, 0u32, text);
    loop {
        p = split_line(m, LINE, p);
        let w = talk::text_width(m, LINE);
        if m.faulted() {
            return None;
        }
        if (w as i16) > (widest as i16) {
            widest = w;
        }
        n = n.wrapping_add(1);
        let end = m.r8(p.wrapping_sub(1));
        if m.faulted() {
            return None;
        }
        if end == 0 {
            break;
        }
    }
    let half = ((widest as i16 as i32 + 10) / 2) as u32;
    let (hs, ns) = (half as i16 as i32, n as i16 as i32);
    shade(
        m,
        (0xA0 - hs) as u32,
        (100 - ns * 5 - 5) as u32,
        (hs * 2) as u32,
        (ns * 10 + 10) as u32,
    );
    if m.faulted() {
        return None;
    }
    let x = 0xA0u32.wrapping_sub(half).wrapping_add(5);
    let mut y = 100u32.wrapping_sub(n.wrapping_mul(5));
    let mut i = 0u32;
    p = text;
    while (i as i16) < (n as i16) {
        p = split_line(m, LINE, p);
        if m.faulted() {
            return None;
        }
        screen::text(m, x as i16 as i32, y as i16 as i32, LINE)?;
        if m.faulted() {
            return None;
        }
        i = i.wrapping_add(1);
        y = y.wrapping_add(10);
    }
    if m.r8(SHOWN) == 1 && m.r8(MOUSE) & 1 == 0 && m.r8(HELD) & 1 != 0 {
        m.w8(SHOWN, m.r8(SHOWN_BEFORE));
        m.w32(TEXT, 0);
    }
    Some(())
}
