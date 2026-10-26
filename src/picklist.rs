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
use crate::screen;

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

/// The input 8CFE6 reads: the buttons held and let go, the mouse, the
/// keys up, down and enter, the BIOS tick and the tick of the last arrow
/// step.
const HELD: u32 = 0x12_AC00;
const LET_GO: u32 = 0x12_AC02;
const MOUSE_X: u32 = 0x12_AC04;
const MOUSE_Y: u32 = 0x12_AC06;
const KEY_UP: u32 = 0x14_2350;
const KEY_DOWN: u32 = 0x14_2358;
const KEY_ENTER: u32 = 0x14_2324;
const TICKS: u32 = 0x46C;
const LAST_STEP: u32 = 0x1A_9AB4;
/// 7D53F's: the book's flags (bit 0 escape leaves), the escape key.
const BOOK_FLAGS: u32 = 0x19_40D4;
const KEY_ESCAPE: u32 = 0x14_2309;
/// Set while an entry is edited: the selected one gets its shadow too.
const EDITING: u32 = 0x1A_9AF3;
/// 8D497's line buffer ([ebp-88h], 50h bytes).
const LINE: u32 = crate::disk::SCRATCH + 0x9000;

fn word(m: &Machine, list: u32, at: u32) -> u32 {
    sx(m.r16(list + at))
}

/// The thumb's offset down the bar: the first entry shown's share of it.
fn thumb(m: &Machine, list: u32) -> u32 {
    let n = m.r16(list + 0x25) as i32;
    if n == 0 {
        return 0;
    }
    let p = (m.r16(list + 0x27) as i32).wrapping_mul(word(m, list, 0x23) as i32);
    (p / n) as u32
}

/// 8D45A: cut `s` from its end until it is no wider than `w` (5A4A9); an
/// empty string wider (a width below 0) has its byte before cut for
/// ever: stopped.
pub fn fit(m: &mut Machine, s: u32, w: u32) -> Option<()> {
    while crate::talk::text_width(m, s) as i32 > w as u16 as i16 as i32 {
        let n = crate::cstring::strlen(m, s);
        if n == 0 {
            m.w8(s.wrapping_sub(1), 0);
            m.bound_stop();
            return None;
        }
        m.w8(s.wrapping_add(n).wrapping_sub(1), 0);
        if m.faulted() {
            return None;
        }
    }
    Some(())
}

/// 8D497: draw the list: a drawn list's two pictures (144ED8), the thumb
/// filled in [+4] (unless the bar's x is 0) with a bevel (7Bh left and
/// bottom, 70h right and top: CE4FA), then the entries from the first
/// shown while their rows fit the height less the font's: each copied
/// (A0AD9, 50h), cut to the width (8D45A) and drawn at +1, +row in [+1]
/// ([+2] for an entry with bit 0, [+3] the selected one); a shadow one
/// right and down before it in 9Ch, or 0 for the selected entry while
/// [1A9AF3] is set (none otherwise). The colour put back. (A text of 50h
/// bytes or more - one run on into the next entry - overwrites 8D497's
/// locals past its stack buffer in the original: not modelled.)
pub fn draw_list(m: &mut Machine, list: u32) -> Option<()> {
    let colour = m.r8(screen::COLOUR);
    let r = draw_list_body(m, list);
    m.w8(screen::COLOUR, colour);
    r
}

fn draw_list_body(m: &mut Machine, list: u32) -> Option<()> {
    let height = m.r8(FONT_HEIGHT) as u32;
    let off = thumb(m, list);
    let w = |m: &Machine, at: u32| word(m, list, at) as i32;
    if m.r8(list) != 0 {
        let pic = m.r32(list + 0x33);
        screen::blit_stride(m, w(m, 5), w(m, 7), w(m, 9), w(m, 0xB), pic, 0)?;
        let pic = m.r32(list + 0x37);
        screen::blit_stride(m, w(m, 0x1D), w(m, 0x1F), w(m, 0x21), w(m, 0x23), pic, 0)?;
    }
    m.w8(screen::COLOUR, m.r8(list + 4));
    let bx = m.r16(list + 0x1D).wrapping_add(2) as i16 as i32;
    let by = (m.r16(list + 0x1F) as u32).wrapping_add(1).wrapping_add(off) as u16 as i16 as i32;
    let bw = m.r16(list + 0x21).wrapping_sub(4) as i16 as i32;
    let bh = m.r16(list + 0x2D).wrapping_sub(1) as i16 as i32;
    if m.r16(list + 0x1D) != 0 {
        screen::fill(m, bx, by, bw as u32, bh as u32)?;
    }
    let (right, bottom) = (bx.wrapping_add(bw).wrapping_sub(1), by.wrapping_add(bh).wrapping_sub(1));
    m.w8(screen::COLOUR, 0x7B);
    screen::line(m, bx, by, bx, bottom)?;
    screen::line(m, bx, bottom, right, bottom)?;
    m.w8(screen::COLOUR, 0x70);
    screen::line(m, right, by, right, bottom.wrapping_sub(1))?;
    screen::line(m, bx.wrapping_add(1), by, right, by)?;
    let mut k = m.r16(list + 0x27) as u32;
    let mut row = 1u32;
    loop {
        let kk = k as u16 as i16 as i32;
        if kk >= m.r16(list + 0x25) as i32 {
            break;
        }
        if row as u16 as i16 as i32 >= (w(m, 0xB)).wrapping_sub(height as i32) {
            break;
        }
        let entry = m.r32(list + 0x2F).wrapping_add((kk as u32).wrapping_mul(0x2C));
        strcpy_at(m, LINE, entry.wrapping_add(4), 0x50, PICKLIST_C, 0xEC);
        fit(m, LINE, w(m, 9) as u32)?;
        let selected = kk == m.r16(list + 0x29) as i32;
        let (x, y) = (w(m, 5), w(m, 7).wrapping_add(row as u16 as i16 as i32));
        if !selected || m.r8(EDITING) != 0 {
            m.w8(screen::COLOUR, if selected { 0 } else { 0x9C });
            screen::text(m, x.wrapping_add(2) as i16 as i32, y.wrapping_add(1) as i16 as i32, LINE)?;
        }
        let flagged = m.r16(entry) & 1 != 0;
        m.w8(screen::COLOUR, m.r8(list + if flagged { 2 } else { 1 }));
        if selected {
            m.w8(screen::COLOUR, m.r8(list + 3));
        }
        screen::text(m, x.wrapping_add(1) as i16 as i32, y as i16 as i32, LINE)?;
        k = k.wrapping_add(1);
        row = row.wrapping_add(height + 1);
    }
    Some(())
}

/// 8CFE6: the list's input; nothing held or keyed: -1. Enter, or the
/// mouse on the list (the row under it from the first shown, the font's
/// height plus one a row): an entry there selected, and with enter or a
/// button let go (and not bit 80h) its order (+2) plus one returned; else
/// -5. The arrows (key or mouse, the rectangles' right and bottom edges
/// counted) step at most every four ticks: down -3, up -2 (the first
/// shown kept in sight); the bar: the first shown (and selected) set from
/// the mouse's height, -4 if that moved it. Only the low word of what it
/// returns counts (the order's high word is the entries' address's).
pub fn input(m: &mut Machine, list: u32) -> Option<u32> {
    if m.r8(HELD) == 0 && m.r8(KEY_UP) == 0 && m.r8(KEY_DOWN) == 0 && m.r8(KEY_ENTER) == 0 {
        return Some(u32::MAX);
    }
    let w = |m: &Machine, at: u32| word(m, list, at);
    let u = |m: &Machine, at: u32| m.r16(list + at) as i32;
    let add = |m: &Machine, a: u32, b: u32| m.r16(list + a).wrapping_add(m.r16(list + b));
    let (mx, my) = (sx(m.r16(MOUSE_X)), sx(m.r16(MOUSE_Y)));
    let keyed = m.r8(KEY_ENTER) != 0;
    if keyed
        || crate::rest::in_rect(mx, my, w(m, 5), w(m, 7), sx(add(m, 5, 9).wrapping_sub(1)), sx(add(m, 7, 0xB).wrapping_sub(1)))
    {
        let sel = if keyed {
            m.r16(list + 0x29) as u32
        } else {
            let d = (sx(m.r16(FONT_HEIGHT)) as i32).wrapping_add(1);
            let q = div0((my as i32).wrapping_sub(w(m, 7) as i32), d);
            (q as u32).wrapping_add(u(m, 0x27) as u32)
        };
        if (sel as u16 as i16 as i32) >= u(m, 0x25) {
            return Some(-5i32 as u32);
        }
        m.w16(list + 0x29, sel as u16);
        let entry = item(m, list, u(m, 0x29) as u32);
        if (keyed || m.r8(LET_GO) != 0) && m.r16(entry) & 0x80 == 0 {
            return Some((entry & 0xFFFF_0000 | m.r16(entry + 2) as u32).wrapping_add(1));
        }
        return Some(-5i32 as u32);
    }
    let ready = |m: &mut Machine| {
        if m.r32(TICKS).wrapping_sub(m.r32(LAST_STEP)) > 3 {
            m.w32(LAST_STEP, m.r32(TICKS));
            true
        } else {
            false
        }
    };
    if (m.r8(KEY_DOWN) != 0 || crate::rest::in_rect(mx, my, w(m, 0x15), w(m, 0x17), sx(add(m, 0x15, 0x19)), sx(add(m, 0x17, 0x1B))))
        && ready(m)
        && u(m, 0x29) < u(m, 0x25) - 1
    {
        m.w16(list + 0x29, m.r16(list + 0x29).wrapping_add(1));
        if u(m, 0x25) > u(m, 0x2B) && u(m, 0x29) >= u(m, 0x27) + u(m, 0x2B) && u(m, 0x27) < u(m, 0x25) - u(m, 0x2B) {
            m.w16(list + 0x27, m.r16(list + 0x27).wrapping_add(1));
        }
        return Some(-3i32 as u32);
    }
    if (m.r8(KEY_UP) != 0 || crate::rest::in_rect(mx, my, w(m, 0xD), w(m, 0xF), sx(add(m, 0xD, 0x11)), sx(add(m, 0xF, 0x13))))
        && ready(m)
        && u(m, 0x29) != 0
    {
        m.w16(list + 0x29, m.r16(list + 0x29).wrapping_sub(1));
        if u(m, 0x25) > u(m, 0x2B) && u(m, 0x29) < u(m, 0x27) && u(m, 0x27) != 0 {
            m.w16(list + 0x27, m.r16(list + 0x27).wrapping_sub(1));
        }
        return Some(-2i32 as u32);
    }
    if crate::rest::in_rect(mx, my, w(m, 0x1D), w(m, 0x1F), sx(add(m, 0x1D, 0x21)), sx(add(m, 0x1F, 0x23).wrapping_sub(1)))
        && u(m, 0x25) > u(m, 0x2B)
    {
        let p = (my as i32).wrapping_sub(w(m, 0x1F) as i32).wrapping_mul(u(m, 0x25));
        let mut t = div0(p, w(m, 0x23) as i32) as u32;
        let most = u(m, 0x25) - u(m, 0x2B);
        if (t as u16 as i16 as i32) >= most {
            t = most as u32;
        }
        if (t as u16 as i16 as i32) != u(m, 0x27) {
            m.w16(list + 0x29, t as u16);
            m.w16(list + 0x27, t as u16);
            return Some(-4i32 as u32);
        }
    }
    Some(u32::MAX)
}

/// 7D53F: run the list once: escape or the right button (bit 1 of
/// [12AC00]) with bit 0 of [1940D4] leaves (-2), an entry chosen (8CFE6's
/// answer less one, as a word) is returned; either clears bit 2 of
/// [1940D4] and frees the list (8CF0E). Else the list is drawn (8D497):
/// -1. None where the original faults.
pub fn run(m: &mut Machine, list: u32) -> Option<u32> {
    if m.r8(BOOK_FLAGS) & 1 != 0 && (m.r8(KEY_ESCAPE) != 0 || m.r8(HELD) & 2 != 0) {
        m.w8(BOOK_FLAGS, m.r8(BOOK_FLAGS) & 0xFB);
        free(m, list);
        return Some(-2i32 as u32);
    }
    let r = input(m, list)?.wrapping_sub(1) as u16 as i16 as i32;
    if r > -1 {
        m.w8(BOOK_FLAGS, m.r8(BOOK_FLAGS) & 0xFB);
        free(m, list);
        return Some(r as u32);
    }
    draw_list(m, list)?;
    Some(u32::MAX)
}
