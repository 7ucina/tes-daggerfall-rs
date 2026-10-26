//! The message box (text.c 3DCF4): a TEXT.RSC record laid out in a box of
//! tiles and drawn into a buffer of its own, the screen left as it was.
//!
//! First the record is measured (from its start until a line end meets
//! two NULs, or the measure stops early): characters add their width
//! (5A442), a NUL ends a line (the widest line kept in [199668], the
//! heights summed in [19966A] - and past A0h, with more text after the
//! NUL, the line's end noted in [199650] and the measure stops there),
//! F9h n makes font n current (the line as tall as its tallest font), FBh
//! n sets the line's width so far to n, F8h / FAh / FCh / FDh skip their
//! byte. Then the box: the measure plus 10 (and 14h more high when
//! [199664] bit 4 asks for buttons) rounded up to whole tiles ([199666] x
//! [199662] each, at least 2 x 2), centred on the screen. The screen is
//! saved (A00AF / A1023) and cleared (A0040), the tiles drawn by the
//! opaque copy 144F68 - or the transparent 144FB4 when [1940D5] bit 80h
//! asks (the bit cleared): corners, edges and middle are the nine pictures
//! [199658] + k x [199660]. Then the text again from the record's start, a
//! line at a time into [1903A4] and drawn with a shadow (5A577) at the
//! line's x - or centred on A0h (5A60C) after FDh, until FCh - the colours
//! [12B508] 91h and [12B504] 9Ch: FAh n draws what's gathered and makes n
//! the colour, FBh n draws and moves to the box's left + n, F9h n draws
//! and makes font n current, F8h notes where the line has got to in
//! [195F36] / [195F38] (the cursor of a typed answer); the text ends at two
//! NULs or at the line end past [199650]. Last the buttons (3F71B) and
//! [1940D6] bit 20h's routine (5F50B) through the hooks, the box read
//! back (144E84) into a new block whose address goes to `*out`, and the
//! screen put back.
//!
//! Positions and line heights are words: the original keeps them in
//! dwords whose high halves are whatever its `mov ax` left there, and only
//! ever reads their low halves (movsx).
use crate::machine::Machine;
use crate::{cstring, heap, screen, text};

pub const OVER: u32 = 0x19_9650;
pub const BOX_W: u32 = 0x19_9668;
pub const BOX_H: u32 = 0x19_966A;
pub const TILE_W: u32 = 0x19_9666;
pub const TILE_H: u32 = 0x19_9662;
pub const STRIDE: u32 = 0x19_9660;
pub const TILES: u32 = 0x19_9658;
pub const STYLE_FLAGS: u32 = 0x19_9664;
pub const LINE: u32 = 0x19_03A4;
pub const CURSOR: u32 = 0x19_5F36;
/// 3F630's tables: the two box styles' pictures (SPOP.RCI, MPOP.RCI) and
/// their tile sizes (a byte width and height each).
pub const STYLES: u32 = 0x19_9648;
pub const SIZES: u32 = 0x17_B630;
const FLAGS_D5: u32 = 0x19_40D5;
const FLAGS_D6: u32 = 0x19_40D6;
const TEXT_C: u32 = 0x17_0D55;
const FREED: u32 = 0x9797_9797;

pub trait BoxHooks {
    /// 3F71B (the buttons, at y) and 5F50B.
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

/// 3F630: box style `n` - its pictures and tile size.
pub fn style(m: &mut Machine, n: u32) {
    let n = n as i16 as i32 as u32;
    m.w32(TILES, m.r32(STYLES.wrapping_add(n.wrapping_mul(4))));
    let w = m.r8(SIZES.wrapping_add(n.wrapping_mul(2))) as u16;
    let h = m.r8(SIZES.wrapping_add(n.wrapping_mul(2)).wrapping_add(1)) as u16;
    m.w16(TILE_W, w);
    m.w16(TILE_H, h);
    m.w16(STRIDE, w.wrapping_mul(h));
}

fn s16(v: u32) -> i32 {
    v as i16 as i32
}

/// 5A60C: `s` centred on x with a shadow (one right and down in [12B504]
/// first).
fn centred_shadowed(m: &mut Machine, x: i32, y: i32, s: u32) -> Option<()> {
    let c = m.r8(screen::COLOUR);
    m.w8(screen::COLOUR, m.r8(screen::COLOUR2));
    let r = screen::text_centred(m, (x as i16).wrapping_add(1) as i32, (y as i16).wrapping_add(1) as i32, s);
    m.w8(screen::COLOUR, c);
    r?;
    screen::text_centred(m, x, y, s)
}

/// 3DCF4: the record at `rec` laid out and drawn into a new block, its
/// address to `*out`.
pub fn layout(m: &mut Machine, h: &mut impl BoxHooks, rec: u32, out: u32) -> Option<()> {
    m.guard(|m| layout_body(m, h, rec, out)).flatten()
}

fn layout_body(m: &mut Machine, h: &mut impl BoxHooks, rec: u32, out: u32) -> Option<()> {
    // the measure
    let mut p = rec;
    m.w32(OVER, 0);
    let mut done = false;
    screen::font_select(m, 4);
    let mut lineh = m.r16(screen::HEIGHT) as u32;
    m.w16(BOX_H, 0);
    m.w16(BOX_W, 0);
    let mut w: u32 = 0;
    loop {
        if m.faulted() {
            return None;
        }
        if !(m.r8(p) != 0 || m.r8(p.wrapping_sub(1)) != 0) || m.r32(OVER) != 0 {
            break;
        }
        let c = m.r8(p);
        p = p.wrapping_add(1);
        match c {
            0 => {
                if s16(w) > s16(m.r16(BOX_W) as u32) {
                    m.w16(BOX_W, w as u16);
                }
                m.w16(BOX_H, m.r16(BOX_H).wrapping_add(lineh as u16));
                lineh = m.r16(screen::HEIGHT) as u32;
                w = 0;
                if s16(m.r16(BOX_H) as u32) > 0xA0 && m.r8(p) != 0 {
                    m.w32(OVER, p);
                }
            }
            0xF8 | 0xFA | 0xFC | 0xFD => p = p.wrapping_add(1),
            0xF9 => {
                let n = m.r8(p) as u32;
                p = p.wrapping_add(1);
                screen::font_select(m, n);
                if s16(lineh) < s16(m.r16(screen::HEIGHT) as u32) {
                    lineh = m.r16(screen::HEIGHT) as u32;
                }
            }
            0xFB => {
                w = m.r8(p) as u32;
                p = p.wrapping_add(1);
            }
            _ => w = w.wrapping_add(text::char_width(m, c)),
        }
    }
    screen::font_select(m, 4);
    m.w16(BOX_H, m.r16(BOX_H).wrapping_add(10));
    m.w16(BOX_W, m.r16(BOX_W).wrapping_add(10));
    if m.r16(STYLE_FLAGS) & 4 != 0 {
        m.w16(BOX_H, m.r16(BOX_H).wrapping_add(0x14));
    }
    let colour = m.r8(screen::COLOUR);
    m.w8(screen::COLOUR2, 0x9C);
    m.w8(screen::COLOUR, 0x91);
    // the screen kept and cleared
    let saved = heap::alloc(m, 64000, TEXT_C, 0x161);
    cstring::memcpy_at(m, saved, m.r32(screen::SCREEN), 64000, TEXT_C, 0x162, 4);
    cstring::memset_at(m, m.r32(screen::SCREEN), 0, 64000, TEXT_C, 0x163, 4);
    if m.faulted() {
        return None;
    }
    // the box: whole tiles, centred
    let (tw, th) = (s16(m.r16(TILE_W) as u32), s16(m.r16(TILE_H) as u32));
    let w10 = s16(m.r16(BOX_W).wrapping_add(10) as u32);
    let mut cols = crate::random::div0(w10.wrapping_add(tw).wrapping_sub(1), tw) as i16 as i32;
    if cols < 2 {
        cols = 2;
    }
    let h10 = s16(m.r16(BOX_H).wrapping_add(10) as u32);
    let mut rows = crate::random::div0(h10.wrapping_add(th).wrapping_sub(1), th) as i16 as i32;
    if rows < 2 {
        rows = 2;
    }
    m.w16(BOX_W, (cols as u16).wrapping_mul(tw as u16));
    let bw = s16(m.r16(BOX_W) as u32);
    let x0 = 0xA0i32.wrapping_sub(bw >> 1);
    let tx = x0.wrapping_add(5).wrapping_add((bw.wrapping_sub(w10).wrapping_add(10)) >> 1);
    m.w16(BOX_H, (rows as u16).wrapping_mul(th as u16));
    let bh = s16(m.r16(BOX_H) as u32);
    let y0 = 0x64i32.wrapping_sub(bh >> 1);
    let ty = y0.wrapping_add(5).wrapping_add((bh.wrapping_sub(h10).wrapping_add(10)) >> 1);
    let transparent = m.r8(FLAGS_D5) & 0x80 != 0;
    if transparent {
        m.w8(FLAGS_D5, m.r8(FLAGS_D5) & 0x7F);
    }
    let (x0, y0) = (s16(x0 as u32), s16(y0 as u32));
    let base = m.r32(TILES);
    let stride = s16(m.r16(STRIDE) as u32) as u32;
    let tile = |m: &mut Machine, x: i32, y: i32, k: u32| -> Option<()> {
        let src = base.wrapping_add(stride.wrapping_mul(k));
        let r = if transparent {
            screen::picture(m, x, y, tw, th, src)
        } else {
            screen::blit(m, x, y, tw, th, src)
        };
        if m.faulted() {
            return None;
        }
        r
    };
    let right = (cols - 1).wrapping_mul(tw).wrapping_add(x0);
    for r in 0..rows {
        let y = r.wrapping_mul(th).wrapping_add(y0);
        let k = if r == 0 {
            tile(m, x0, y0, 0)?;
            tile(m, right, y0, 2)?;
            1
        } else if r == rows - 1 {
            let yl = (rows - 1).wrapping_mul(th).wrapping_add(y0);
            tile(m, x0, yl, 6)?;
            tile(m, right, yl, 8)?;
            7
        } else {
            tile(m, x0, y, 3)?;
            tile(m, right, y, 5)?;
            4
        };
        for c in 1..cols - 1 {
            tile(m, c.wrapping_mul(tw).wrapping_add(x0), y, k)?;
        }
    }
    // the text
    m.w8(screen::COLOUR, colour);
    lineh = m.r16(screen::HEIGHT) as u32;
    let mut idx: u32 = 0;
    m.w8(LINE, 0);
    let mut centred = false;
    let mut p = rec;
    let base_x = tx as u32;
    let (mut x, mut y) = (tx as u32, ty as u32);
    let draw = |m: &mut Machine, centred: bool, x: u32, y: u32| -> Option<()> {
        let r = if centred {
            centred_shadowed(m, 0xA0, s16(y), LINE)
        } else {
            screen::text_shadowed(m, s16(x), s16(y), LINE)
        };
        if m.faulted() {
            return None;
        }
        r
    };
    loop {
        if m.faulted() {
            return None;
        }
        if !(m.r8(p) != 0 || m.r8(p.wrapping_sub(1)) != 0) || done {
            break;
        }
        let c = m.r8(p);
        p = p.wrapping_add(1);
        match c {
            0xFA => {
                draw(m, centred, x, y)?;
                x = x.wrapping_add(crate::talk::text_width(m, LINE));
                m.w8(LINE, 0);
                idx = 0;
                m.w8(screen::COLOUR, m.r8(p));
                p = p.wrapping_add(1);
            }
            0xFB => {
                draw(m, centred, x, y)?;
                x = base_x.wrapping_add(m.r8(p) as u32);
                p = p.wrapping_add(1);
                m.w8(LINE, 0);
                idx = 0;
            }
            0xFC => {
                centred = false;
                p = p.wrapping_add(1);
            }
            0xFD => {
                centred = true;
                p = p.wrapping_add(1);
            }
            0xF8 => {
                let wv = crate::talk::text_width(m, LINE);
                m.w16(CURSOR, x.wrapping_add(wv) as u16);
                m.w16(CURSOR + 2, y as u16);
                p = p.wrapping_add(1);
            }
            0xF9 => {
                draw(m, centred, x, y)?;
                x = x.wrapping_add(crate::talk::text_width(m, LINE));
                m.w8(LINE, 0);
                idx = 0;
                let n = m.r8(p) as u32;
                p = p.wrapping_add(1);
                screen::font_select(m, n);
                if s16(lineh) < s16(m.r16(screen::HEIGHT) as u32) {
                    lineh = m.r16(screen::HEIGHT) as u32;
                }
            }
            0 => {
                draw(m, centred, x, y)?;
                y = y.wrapping_add(lineh);
                idx = 0;
                lineh = m.r16(screen::HEIGHT) as u32;
                x = base_x;
                m.w8(LINE, 0);
                let over = m.r32(OVER);
                if over != 0 && over <= p {
                    done = true;
                }
            }
            _ => {
                m.w8(LINE.wrapping_add(s16(idx) as u32), c);
                idx = idx.wrapping_add(1);
                m.w8(LINE.wrapping_add(s16(idx) as u32), 0);
            }
        }
    }
    if m.r16(STYLE_FLAGS) & 4 != 0 {
        h.call(m, 0x3_F71B, &[s16(y.wrapping_add(4)) as u32]);
    }
    if m.r8(FLAGS_D6) & 0x20 != 0 {
        m.w8(FLAGS_D6, m.r8(FLAGS_D6) & 0xDF);
        h.call(m, 0x5_F50B, &[]);
    }
    let size = s16(m.r16(BOX_H) as u32).wrapping_mul(s16(m.r16(BOX_W) as u32)) as u32;
    let block = heap::alloc(m, size, TEXT_C, 0x1FE);
    m.w32(out, block);
    let (bw, bh) = (s16(m.r16(BOX_W) as u32), s16(m.r16(BOX_H) as u32));
    let dst = m.r32(out);
    screen::read_back(m, x0, y0, bw, bh, dst, 0);
    if m.faulted() {
        return None;
    }
    if saved != 0 {
        cstring::memcpy_at(m, m.r32(screen::SCREEN), saved, 64000, TEXT_C, 0x203, 4);
        if saved != FREED {
            heap::release(m, saved, TEXT_C, 0x204);
        }
    }
    if m.faulted() {
        return None;
    }
    Some(())
}
