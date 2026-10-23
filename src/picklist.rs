//! picklist.c: the game's scrolling pick lists (the spellbook, the
//! Mages Guild's spells, the item makers): setting one up (8CA9A), adding
//! an entry, sorted or not (8CCC8), the scroll bar's size (8CC33) and
//! freeing it (8CF0E). Drawing the list's two back pictures (8CA25,
//! XnGine 144E84) is a hook.
//!
//! A list record:
//!   +0   byte   1: the list is drawn (its pictures are allocated)
//!   +1..+4      bytes from the set-up's last stack arguments
//!   +5.. +23    words: the window, the scroll bar, sizes (+9 by +B the
//!               list picture, +21 by +23 the bar's)
//!   +25  word   entries; +27, +29 words cleared on set-up
//!   +2B  word   rows shown (+B / ([12DA44] + 1), the font's height)
//!   +2D  word   the scroll thumb's size
//!   +2F  dword  the entries: 2Ch bytes each (+0 word the caller's
//!               value, +2 word the order added, +4 the text, 28h bytes)
//!   +33, +37    the list's and the bar's pictures

use crate::cstring::{memmove_at, stricmp, strcpy_at};
use crate::heap::{alloc, release};
use crate::machine::Machine;
use crate::random::div0;

/// "picklist.c"; the freed-pointer mark.
const PICKLIST_C: u32 = 0x17_6E38;
const FREED: u32 = 0x9797_9797;
/// The flags whose bit 0 asks for sorted lists.
const FLAGS: u32 = 0x19_40D8;
const FONT_HEIGHT: u32 = 0x12_DA44;

pub trait PickHooks {
    /// 144E84: draw (x, y, w, h) of the picture `pic` (the last argument
    /// is 0).
    fn blit(&mut self, m: &mut Machine, x: u32, y: u32, w: u32, h: u32, pic: u32);
}

fn sx(v: u16) -> u32 {
    v as i16 as i32 as u32
}

/// 8CA9A: set up the list `list`: `regs` the words at +5, +7, +9 (EDX,
/// EBX, ECX), `words` the 13 at +B..+23 and `bytes` the four at +1..+4
/// (the stack's), `drawn` the byte at +0. The entries get 8980h bytes;
/// a drawn list also its two pictures (+9 x +B, +21 x +23 bytes), then
/// drawn (8CA25).
pub fn setup(m: &mut Machine, h: &mut impl PickHooks, list: u32, regs: [u32; 3], words: [u32; 13], bytes: [u8; 4], drawn: u8) {
    m.w8(list, drawn);
    for (k, &b) in bytes.iter().enumerate() {
        m.w8(list + 1 + k as u32, b);
    }
    for (k, &w) in regs.iter().enumerate() {
        m.w16(list + 5 + 2 * k as u32, w as u16);
    }
    for (k, &w) in words.iter().enumerate() {
        m.w16(list + 0xB + 2 * k as u32, w as u16);
    }
    m.w16(list + 0x25, 0);
    m.w16(list + 0x27, 0);
    m.w16(list + 0x29, 0);
    let rows = m.r16(list + 0x23).wrapping_sub(1);
    m.w16(list + 0x2D, rows);
    m.w16(list + 0x2B, 0);
    let items = alloc(m, 0x8980, PICKLIST_C, 0x28);
    m.w32(list + 0x2F, items);
    if m.r8(list) != 0 {
        let n = sx(m.r16(list + 0xB)).wrapping_mul(sx(m.r16(list + 9)));
        let p = alloc(m, n, PICKLIST_C, 0x2C);
        m.w32(list + 0x33, p);
        let n = sx(m.r16(list + 0x23)).wrapping_mul(sx(m.r16(list + 0x21)));
        let p = alloc(m, n, PICKLIST_C, 0x2D);
        m.w32(list + 0x37, p);
        draw(m, h, list);
    }
}

/// 8CA25: a drawn list's two pictures put on the screen.
pub fn draw(m: &mut Machine, h: &mut impl PickHooks, list: u32) {
    if m.r8(list) == 0 {
        return;
    }
    let w = |m: &Machine, at: u32| sx(m.r16(list + at));
    let (x, y, ww, hh, pic) = (w(m, 5), w(m, 7), w(m, 9), w(m, 0xB), m.r32(list + 0x33));
    h.blit(m, x, y, ww, hh, pic);
    let (x, y, ww, hh, pic) = (w(m, 0x1D), w(m, 0x1F), w(m, 0x21), w(m, 0x23), m.r32(list + 0x37));
    h.blit(m, x, y, ww, hh, pic);
}

/// 8CC33: the rows shown (the list's height over the font's, one more
/// than [12DA44]; a font of height -1 divides by zero: 0) and the scroll
/// thumb: the whole bar less one while the entries fit, else the bar
/// less two times the rows over the entries.
pub fn scroll(m: &mut Machine, list: u32) {
    let rows = div0(m.r16(list + 0xB) as i16 as i32, (m.r16(FONT_HEIGHT) as i16 as i32).wrapping_add(1));
    m.w16(list + 0x2B, rows as u16);
    let n = m.r16(list + 0x25);
    let thumb = if n == 0 || n <= m.r16(list + 0x2B) {
        m.r16(list + 0x23).wrapping_sub(1) as i32
    } else {
        let bar = (m.r16(list + 0x23) as i16 as i32).wrapping_sub(2);
        div0(bar.wrapping_mul(m.r16(list + 0x2B) as i32), n as i32)
    };
    m.w16(list + 0x2D, thumb as u16);
}

fn item(m: &Machine, list: u32, k: u32) -> u32 {
    m.r32(list + 0x2F).wrapping_add(k.wrapping_mul(0x2C))
}

/// 8CCC8: add `text` with the caller's `value` to `list`: at the end, or
/// (bit 0 of [1940D8]) before the first entry not below it (stricmp),
/// moving the rest down; the entry notes the order it came in. Then the
/// scroll bar (8CC33).
pub fn add(m: &mut Machine, list: u32, text: u32, value: u16) {
    let n = m.r16(list + 0x25) as u32;
    let at = if m.r8(FLAGS) & 1 == 0 {
        put(m, list, n, text, value, 0x5E);
        None
    } else if n == 0 {
        put(m, list, 0, text, value, 0x46);
        None
    } else {
        (0..n).find(|&k| (stricmp(m, item(m, list, k) + 4, text) as i32) >= 0)
    };
    match at {
        Some(k) => {
            let (dst, src) = (item(m, list, k + 1), item(m, list, k));
            let len = (m.r16(list + 0x25) as u32).wrapping_sub(k).wrapping_mul(0x2C);
            memmove_at(m, dst, src, len, PICKLIST_C, 0x50, 4);
            put(m, list, k, text, value, 0x51);
        }
        None if m.r8(FLAGS) & 1 != 0 && n != 0 => put(m, list, n, text, value, 0x57),
        None => {}
    }
    m.w16(list + 0x25, m.r16(list + 0x25).wrapping_add(1));
    scroll(m, list);
}

fn put(m: &mut Machine, list: u32, k: u32, text: u32, value: u16, line: u32) {
    let e = item(m, list, k);
    strcpy_at(m, e + 4, text, 0x28, PICKLIST_C, line);
    m.w16(item(m, list, k), value);
    let n = m.r16(list + 0x25);
    m.w16(item(m, list, k) + 2, n);
}

/// 8CF0E: free a list: a drawn list's pictures, then its entries (each
/// pointer not 0 or already freed released and marked 97979797h); the
/// list left undrawn and empty.
pub fn free(m: &mut Machine, list: u32) {
    if m.r8(list) != 0 {
        free_at(m, list + 0x33, 0x6E);
        free_at(m, list + 0x37, 0x6F);
    }
    free_at(m, list + 0x2F, 0x72);
    m.w8(list, 0);
    m.w16(list + 0x25, 0);
}

fn free_at(m: &mut Machine, at: u32, line: u32) {
    let p = m.r32(at);
    if p != 0 && p != FREED {
        release(m, p, PICKLIST_C, line);
        m.w32(at, FREED);
    }
}
