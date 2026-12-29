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
use crate::{cstring, heap, input, screen, text};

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

// The modal box (text.c 3EC2A, 3F25E, 3F358, 3F557): the box above drawn
// over a copy of the screen, frame after frame, until it is answered.

/// [196270]: the open box's kind (0: none; 1 a notice, 2 a typed answer,
/// 4 one closed from outside, 5 buttons).
pub const KIND: u32 = 0x19_6270;
/// [196271]: the button chosen (kind 5).
pub const ANSWER: u32 = 0x19_6271;
/// [196272] / [196274]: the screen shown and the game's mode (8 while a
/// box is up), pushed on the mode stack (7D0DA) and popped (7D12D).
pub const SHOWN: u32 = 0x19_6272;
pub const MODE: u32 = 0x19_6274;
/// [19626F]: the mode on top of the stack (FFh with none).
pub const PREV_MODE: u32 = 0x19_626F;
/// The mode stack: a word depth and (shown, mode) byte pairs.
pub const DEPTH: u32 = 0x1A_5A52;
pub const STACK: u32 = 0x1A_53E8;
/// [196279]: the mouse buttons held from before the box (a click counts
/// once they are let go).
pub const HELD: u32 = 0x19_6279;
/// [12AC00]: the mouse's buttons; [12AC04] / [12AC06] its x and y.
pub const MOUSE: u32 = 0x12_AC00;
/// [19965C]: the screen as it was, put back every frame.
pub const SAVED: u32 = 0x19_965C;
/// [199654]: the drawn box (3DCF4's block).
pub const BLOCK: u32 = 0x19_9654;
/// [19966C]: 8C5C9's answer (kind 2).
pub const TYPED: u32 = 0x19_966C;
/// [195F2E]: frames left before a notice closes itself (0: none).
pub const COUNTDOWN: u32 = 0x19_5F2E;
/// [195F34]: with [1940D5] bit 40h the box's bottom (else it is centred).
pub const BOTTOM: u32 = 0x19_5F34;
/// [195F38]: the buttons' y.
pub const BUTTON_Y: u32 = 0x19_5F38;
/// The buttons: their count is how many of [19608F], [196090], [196091]
/// are set before the first clear one; each names its picture (1-based,
/// 200h bytes of BUTTONS.RCI at [195B90]); [196033..196035] their keys.
const BUTTON_PICS: u32 = 0x19_608F;
const BUTTON_KEYS: u32 = 0x19_6033;
const BUTTON_ART: u32 = 0x19_5B90;
const FLAGS_D4: u32 = 0x19_40D4;
const WIDTH: u32 = 0x17_8A08;
const TICKS: u32 = 0x46C;
const CLOSED_AT: u32 = 0x19_5C40;
const SOUND_SOURCE: u32 = 0x19_5AA4;

/// What the modal box reaches outside text.c, by address: 12B136 (the
/// mouse read), 4FF57 (0), 81425, CDD81 (1), 6987B, 8C5C9 (its answer
/// returned), 69938 (sound, source, volume) and 5F50B.
pub trait ModalHooks: text::TextHooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

/// 3DCF4's hooks while the box is opened: the buttons drawn for real.
struct Opening<'a, H>(&'a mut H);

impl<H: ModalHooks> BoxHooks for Opening<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if addr == 0x3_F71B {
            buttons(m, args[0]);
            return 0;
        }
        ModalHooks::call(self.0, m, addr, args)
    }
}

/// 7D0DA: the screen shown and the mode pushed; the mode noted in
/// [19626F].
pub fn push_mode(m: &mut Machine) {
    let i = s16(m.r16(DEPTH) as u32) as u32;
    m.w8(STACK.wrapping_add(i.wrapping_mul(2)), m.r8(SHOWN));
    m.w16(DEPTH, m.r16(DEPTH).wrapping_add(1));
    m.w8(STACK.wrapping_add(1).wrapping_add(i.wrapping_mul(2)), m.r8(MODE));
    m.w8(PREV_MODE, m.r8(MODE));
}

/// 7D12D: the screen shown and the mode popped; [19626F] the mode now on
/// top (FFh with none).
pub fn pop_mode(m: &mut Machine) {
    m.w16(DEPTH, m.r16(DEPTH).wrapping_sub(1));
    let at = STACK.wrapping_add((s16(m.r16(DEPTH) as u32) as u32).wrapping_mul(2));
    m.w8(SHOWN, m.r8(at));
    m.w8(MODE, m.r8(at.wrapping_add(1)));
    let top = if m.r16(DEPTH) == 0 { 0xFF } else { m.r8(at.wrapping_add(1)) };
    m.w8(PREV_MODE, top);
}

/// How many buttons: one per picture set before the first clear one.
fn button_count(m: &Machine) -> u32 {
    if m.r8(BUTTON_PICS + 1) == 0 {
        1
    } else if m.r8(BUTTON_PICS + 2) == 0 {
        2
    } else {
        3
    }
}

/// The buttons' left edges (each 20h wide, 10h high).
fn button_xs(n: u32) -> &'static [i32] {
    match n {
        1 => &[0x90],
        2 => &[0x70, 0xB0],
        _ => &[0x60, 0x90, 0xC0],
    }
}

/// 3F71B: the buttons drawn at `y` (a word; with [1940D5] bit 40h the y
/// kept is moved as the box is: by its bottom [195F34] less its height,
/// less where a centred box would be), the y kept in [195F38].
pub fn buttons(m: &mut Machine, y: u32) -> Option<()> {
    let y = s16(y);
    let mut at = y as u16;
    if m.r8(FLAGS_D5) & 0x40 != 0 {
        let bh = s16(m.r16(BOX_H) as u32);
        let d = s16(m.r16(BOTTOM) as u32).wrapping_sub(bh).wrapping_sub(0x64i32.wrapping_sub(bh >> 1));
        at = y.wrapping_add(d) as u16;
    }
    m.w16(BUTTON_Y, at);
    let n = button_count(m);
    for (k, &x) in button_xs(n).iter().enumerate() {
        let pic = (m.r8(BUTTON_PICS + k as u32) as u32).wrapping_sub(1) << 9;
        let src = pic.wrapping_add(m.r32(BUTTON_ART));
        screen::blit(m, x, y, 0x20, 0x10, src)?;
        if m.faulted() {
            return None;
        }
    }
    Some(())
}

/// 3F89F: the button (1-based) whose key is down, or else, with a button
/// of the mouse down and none held from before, the one under (x, y)
/// (strictly inside); 0 for none.
pub fn hit(m: &Machine, x: u32, y: u32) -> u32 {
    let (x, y) = (s16(x), s16(y));
    let n = button_count(m);
    for k in 0..n {
        let key = m.r8(BUTTON_KEYS + k) as u32;
        if key != 0 && m.r8(input::KEYS + key) != 0 {
            return k + 1;
        }
    }
    if m.r8(MOUSE) == 0 || m.r8(HELD) != 0 {
        return 0;
    }
    let top = m.r16(BUTTON_Y) as i32;
    for (k, &left) in button_xs(n).iter().enumerate() {
        if x > left && y > top && x < left + 0x20 && y < top + 0x10 {
            return k as u32 + 1;
        }
    }
    0
}

/// 3F557: the box closed (if there is one): [1940D5]'s bits 1, 40h and
/// 20h cleared, its block freed, the kind cleared and the mode popped,
/// then the mouse read until its buttons are let go.
pub fn close(m: &mut Machine, h: &mut impl ModalHooks) {
    if m.r32(BLOCK) == 0 {
        return;
    }
    m.w8(FLAGS_D5, m.r8(FLAGS_D5) & 0x9E);
    let b = m.r32(BLOCK);
    if b != 0 && b != FREED {
        heap::release(m, b, TEXT_C, 0x3B6);
    }
    m.w32(BLOCK, 0);
    m.w8(KIND, 0);
    pop_mode(m);
    while m.r8(MOUSE) != 0 {
        h.call(m, 0x12_B136, &[]);
    }
    m.w8(HELD, 0);
    m.w8(MOUSE, 0);
}

/// 3F358: a frame of the box (while the mode is 8, or kind 4 at any time):
/// the block drawn transparent, centred (or on its bottom with [1940D5]
/// bit 40h), the colour 92h; then by kind what closes it:
/// - 1: the countdown running out, [1940D5] bit 1 with no left or right
///   button, enter (7D068), or a click once nothing is held - in that
///   order, each tried only while the earlier did not close it; the mouse
///   is read until let go;
/// - 2: 8C5C9's answer (in [19966C]) nonzero;
/// - 4: [1940D5] bit 20h;
/// - 5: escape with [1940D4] bit 1, or a button (3F89F): sound CBh and the
///   button to [196271].
pub fn frame(m: &mut Machine, h: &mut impl ModalHooks) -> Option<()> {
    if m.r8(KIND) != 4 && m.r8(MODE) != 8 {
        return Some(());
    }
    m.w8(screen::COLOUR, 0x92);
    let (bw, bh) = (s16(m.r16(BOX_W) as u32), s16(m.r16(BOX_H) as u32));
    let y = if m.r8(FLAGS_D5) & 0x40 != 0 {
        s16(m.r16(BOTTOM) as u32).wrapping_sub(bh)
    } else {
        0x64i32.wrapping_sub(bh >> 1)
    };
    screen::picture(m, 0xA0i32.wrapping_sub(bw >> 1), y, bw, bh, m.r32(BLOCK))?;
    if m.faulted() {
        return None;
    }
    match m.r8(KIND) {
        1 => {
            let mut done = false;
            if m.r16(COUNTDOWN) != 0 {
                m.w16(COUNTDOWN, m.r16(COUNTDOWN).wrapping_sub(1));
                done = m.r16(COUNTDOWN) == 0;
            }
            done = done || (m.r8(FLAGS_D5) & 1 != 0 && m.r8(MOUSE) & 3 == 0);
            done = done || input::key_pressed(m, 0x1C) != 0;
            done = done || (m.r8(MOUSE) != 0 && m.r8(HELD) == 0);
            if done {
                m.w8(HELD, 0);
                close(m, h);
                while m.r8(MOUSE) != 0 {
                    h.call(m, 0x12_B136, &[]);
                }
            }
        }
        2 => {
            let typed = h.call(m, 0x8_C5C9, &[]) as u8;
            m.w8(TYPED, typed);
            if m.r8(TYPED) != 0 {
                close(m, h);
            }
        }
        4 => {
            if m.r8(FLAGS_D5) & 0x20 != 0 {
                close(m, h);
            }
        }
        5 => {
            if m.r8(FLAGS_D4) & 1 != 0 && m.r8(input::KEYS + 1) != 0 {
                close(m, h);
            } else {
                let k = hit(m, m.r16(MOUSE + 4) as u32, m.r16(MOUSE + 6) as u32);
                if k as u16 != 0 {
                    let source = m.r32(SOUND_SOURCE);
                    h.call(m, 0x6_9938, &[0xCB, source, 0x6E]);
                    m.w8(ANSWER, k as u8);
                    close(m, h);
                }
            }
        }
        _ => {}
    }
    Some(())
}

/// 3F25E: the box's loop: with the buttons taken as held, while the mode
/// is 8 the screen is put back from [19965C], 4FF57 (0) runs with scan
/// codes 1Dh, 2Dh and 2Ah all down, then the box's frame (3F358), 81425, CDD81
/// (1) and, every sixteenth frame of [1959AC], 6987B. Then the BIOS ticks
/// go to [195C40], the saved screen is freed, and the mouse is read until
/// let go.
pub fn run(m: &mut Machine, h: &mut impl ModalHooks) -> Option<()> {
    m.w8(HELD, 1);
    m.w8(MOUSE, 1);
    while m.r8(MODE) == 8 {
        cstring::memcpy_at(m, m.r32(screen::SCREEN), m.r32(SAVED), 64000, TEXT_C, 0x372, 4);
        if m.faulted() {
            return None;
        }
        if m.r8(input::KEYS + 0x1D) != 0 && m.r8(input::KEYS + 0x2D) != 0 && m.r8(input::KEYS + 0x2A) != 0 {
            h.call(m, 0x4_FF57, &[0]);
        }
        frame(m, h)?;
        if m.faulted() {
            return None;
        }
        h.call(m, 0x8_1425, &[]);
        h.call(m, 0xC_DD81, &[1]);
        if m.r8(0x19_59AC) & 0xF == 0 {
            h.call(m, 0x6_987B, &[]);
        }
    }
    m.w32(CLOSED_AT, m.r32(TICKS));
    let s = m.r32(SAVED);
    if s != 0 && s != FREED {
        heap::release(m, s, TEXT_C, 0x37D);
        m.w32(SAVED, FREED);
    }
    while m.r8(MOUSE) != 0 {
        h.call(m, 0x12_B136, &[]);
    }
    Some(())
}

/// 3EC2A: the message box of `text`, kind `kind` (a word; see [196270]),
/// unless one is open: the screen saved into a new block ([19965C]), font
/// 4, the text copied and laid out by 3D9B1 (flags 8002h, or 8006h for
/// kind 5, which also clears [196271]; the width [178A08]; work blocks of
/// 2000h, or twice the text from 1000h on) and drawn by 3DCF4 into
/// [199654], the layout freed; then the kind set, the mode pushed and made
/// 8 (shown 1), the buttons held noted, the mouse read and the loop run.
/// None where the original faults or the expander meets an unported code.
pub fn open(m: &mut Machine, h: &mut impl ModalHooks, text: u32, kind: u32) -> Option<()> {
    m.guard(|m| open_body(m, h, text, kind)).flatten()
}

fn open_body(m: &mut Machine, h: &mut impl ModalHooks, src: u32, kind: u32) -> Option<()> {
    if m.r8(KIND) != 0 {
        return Some(());
    }
    let saved = heap::alloc(m, 64000, TEXT_C, 0x2B9);
    m.w32(SAVED, saved);
    cstring::memcpy_at(m, m.r32(SAVED), m.r32(screen::SCREEN), 64000, TEXT_C, 0x2BA, 4);
    if m.faulted() {
        return None;
    }
    screen::font_select(m, 4);
    let n = cstring::strlen(m, src);
    if m.faulted() {
        return None;
    }
    let buf = heap::alloc(m, n.wrapping_add(0x10), TEXT_C, 0x2BE);
    let work = if (n as i32) < 0x1000 { 0x2000 } else { n.wrapping_add(n) };
    let w1 = heap::alloc(m, work, TEXT_C, 0x2BF);
    let w2 = heap::alloc(m, work, TEXT_C, 0x2C0);
    cstring::strcpy_at(m, buf, src, 4, TEXT_C, 0x2C1);
    if m.faulted() {
        return None;
    }
    let flags = if s16(kind) == 5 {
        m.w8(ANSWER, 0);
        4
    } else {
        0
    };
    let width = s16(m.r16(WIDTH) as u32) as u32;
    let rec = text::format_record(m, h, (flags | 0x8002) & 0xFFFF, width, buf, w1, w2)?;
    layout_body(m, &mut Opening(h), rec, BLOCK)?;
    if rec != 0 && rec != FREED {
        heap::release(m, rec, TEXT_C, 0x2CD);
    }
    m.w8(KIND, kind as u8);
    push_mode(m);
    m.w8(MODE, 8);
    m.w8(SHOWN, 1);
    m.w8(HELD, m.r8(MOUSE));
    h.call(m, 0x12_B136, &[]);
    run(m, h)
}

/// The screen kept while a long box is shown a page at a time (3E942).
const SCRATCH: u32 = 0x14_7954;
/// 3EAB4's quest file name and path, the quest noted.
const QRC_NAME: u32 = text::WORK;
const QRC_PATH: u32 = 0x19_03A4;
const FMT_NUMBER: u32 = 0x17_0DA2;
const FMT_QRC: u32 = 0x17_0DA7;
const MESSAGE_QUEST: u32 = 0x19_9764;
/// 3EEE0's quest record (3Ch bytes, its name at +6), a stack local whose
/// address 3EAB4 notes in [199764]: here where it lands when 3EEE0 is
/// called from the top of the stack (3F0000h, [ebp-58h]).
const NAMED: u32 = crate::disk::SCRATCH + 0xFFA0;

/// The box's work block freed (unless 0 or freed already).
fn free_record(m: &mut Machine, rec: u32, line: u32) {
    if rec != 0 && rec != FREED {
        heap::release(m, rec, TEXT_C, line);
    }
}

/// 3E942: a box whose text ran past it ([199650] the rest) shown a page at
/// a time: the screen kept at [147954], the box opened as kind 1 (the mode
/// pushed and made 8, shown 1, the mouse read until let go, nothing held),
/// and while the mode is 8 the kept screen put back, 425F2, the box's
/// frame, 81425 and CDD81 (0); then the next page laid out (3DCF4 from
/// [199650], colour 92h) into `out` and the mouse read until let go. The
/// last page the same, the screen not kept again.
fn pages(m: &mut Machine, h: &mut impl ModalHooks, out: u32) -> Option<()> {
    while m.r32(OVER) != 0 {
        cstring::memcpy_at(m, m.r32(SCRATCH), m.r32(screen::SCREEN), 64000, TEXT_C, 0x25F, 4);
        if m.faulted() {
            return None;
        }
        page(m, h, 0x26A, true)?;
        if m.r32(OVER) != 0 {
            m.w8(screen::COLOUR, 0x92);
            layout_body(m, &mut Opening(h), m.r32(OVER), out)?;
            while m.r8(MOUSE) != 0 {
                h.call(m, 0x12_B136, &[]);
            }
            m.w8(HELD, 0);
        }
    }
    page(m, h, 0x281, false)
}

/// A page's loop (3E942): the box up as kind 1 over the kept screen (put
/// back with the checked copy's `line`), until the mode is no longer 8.
/// `wait`: the mouse read until let go first.
fn page(m: &mut Machine, h: &mut impl ModalHooks, line: u32, wait: bool) -> Option<()> {
    m.w8(KIND, 1);
    push_mode(m);
    m.w8(MODE, 8);
    m.w8(SHOWN, 1);
    if wait {
        while m.r8(MOUSE) != 0 {
            h.call(m, 0x12_B136, &[]);
        }
    }
    m.w8(HELD, 0);
    m.w8(MOUSE, 0);
    while m.r8(MODE) == 8 {
        cstring::memcpy_at(m, m.r32(screen::SCREEN), m.r32(SCRATCH), 64000, TEXT_C, line, 4);
        if m.faulted() {
            return None;
        }
        h.call(m, 0x4_25F2, &[]);
        frame(m, h)?;
        if m.faulted() {
            return None;
        }
        h.call(m, 0x8_1425, &[]);
        h.call(m, 0xC_DD81, &[0]);
    }
    Some(())
}

/// 3E8A8: TEXT.RSC's record `id` (3D412 on [195D6C], flags `flags` |
/// 8002h, the width [178A08]) laid out and drawn into `out` (3DCF4, even
/// with no record); a box too long for one is shown a page at a time
/// (3E942). Whether it fitted; the record freed.
fn record_box(m: &mut Machine, h: &mut impl ModalHooks, id: u32, out: u32, flags: u32) -> Option<bool> {
    let width = s16(m.r16(WIDTH) as u32) as u32;
    let rec = text::load_record(m, h, s16(id) as u32, s16(flags | 0x8002) as u32, width)?;
    layout_body(m, &mut Opening(h), rec, out)?;
    let fitted = m.r32(OVER) == 0;
    if !fitted {
        pages(m, h, out)?;
    }
    free_record(m, rec, 0x257);
    Some(fitted)
}

/// 3EAB4: quest `quest`'s message `id` (noted in [199764]): the file
/// "<name>.qrc" - "%08d" of the quest's number (+4, a signed word) or,
/// numberless, its eight characters at +6 - opened (6CD6E) into [195D6C]
/// for 3D412 (flags `flags` | 8002h, the width [178A08]); no record gives
/// 0 at once (the file left open, [195D6C] not put back). Else as 3E8A8,
/// the file closed, the record freed and [195D6C] put back (a signed
/// word). A file that doesn't open leaves the original reading stale
/// stack words: not modelled (a stop; in a game played, no box: five of the
/// game's quests have no text file, A0C00Y04 and R0C40Y23 among those offered).
fn file_box(m: &mut Machine, h: &mut impl ModalHooks, quest: u32, id: u32, out: u32, flags: u32) -> Option<u32> {
    let saved = m.r16(text::RSC_HANDLE) as u32;
    m.w32(MESSAGE_QUEST, quest);
    if m.r16(quest.wrapping_add(4)) != 0 {
        heap::mc_site(m, TEXT_C, 0x291);
        crate::printf::sprintf_args(m, QRC_NAME, FMT_NUMBER, &[s16(m.r16(quest.wrapping_add(4)) as u32) as u32])?;
    } else {
        cstring::memcpy_at(m, QRC_NAME, quest.wrapping_add(6), 8, TEXT_C, 0x293, 0x800);
    }
    m.w8(QRC_NAME + 8, 0);
    heap::mc_site(m, TEXT_C, 0x296);
    crate::printf::sprintf_args(m, QRC_PATH, FMT_QRC, &[QRC_NAME])?;
    let fd = crate::disk::open(m, QRC_PATH)?;
    m.w32(text::RSC_HANDLE, fd);
    if fd as i32 <= 0 {
        // in a game played: the handle put back (3EC11) and no box
        if m.playing {
            m.w32(text::RSC_HANDLE, s16(saved) as u32);
            return Some(0);
        }
        m.bound_stop();
        return None;
    }
    let width = s16(m.r16(WIDTH) as u32) as u32;
    let rec = text::load_record(m, h, s16(id) as u32, s16(flags | 0x8002) as u32, width)?;
    if rec == 0 {
        return Some(0);
    }
    layout_body(m, &mut Opening(h), rec, out)?;
    let fitted = m.r32(OVER) == 0;
    if !fitted {
        pages(m, h, out)?;
    }
    let fd = m.r32(text::RSC_HANDLE);
    crate::clib::close(m, fd);
    free_record(m, rec, 0x2AD);
    m.w32(text::RSC_HANDLE, s16(saved) as u32);
    Some(fitted as u32)
}

/// The openers' end: a box that fitted (or was paged through) left up as
/// kind `kind`, the mode pushed and made 8 (shown 1), the buttons held
/// noted, the mouse read and the loop run (3F25E).
fn shown(m: &mut Machine, h: &mut impl ModalHooks, kind: u32) -> Option<()> {
    m.w8(KIND, kind as u8);
    push_mode(m);
    m.w8(MODE, 8);
    m.w8(SHOWN, 1);
    m.w8(HELD, m.r8(MOUSE));
    h.call(m, 0x12_B136, &[]);
    run(m, h)
}

/// The screen saved into a new block ([19965C], the checked copy's
/// lines).
fn save_screen(m: &mut Machine, line: u32) -> Option<()> {
    let saved = heap::alloc(m, 64000, TEXT_C, line);
    m.w32(SAVED, saved);
    cstring::memcpy_at(m, m.r32(SAVED), m.r32(screen::SCREEN), 64000, TEXT_C, line + 1, 4);
    if m.faulted() { None } else { Some(()) }
}

/// The flags for kind `kind`: 4 for buttons (kind 5, which also clears
/// the answer [196271]).
fn kind_flags(m: &mut Machine, kind: u32) -> u32 {
    if s16(kind) == 5 {
        m.w8(ANSWER, 0);
        4
    } else {
        0
    }
}

/// 3F181: as 3F09F, but the box is only put up (the mode pushed and made
/// 8, the buttons held noted, the mouse read): its loop (3F25E) is left to
/// the caller's frames. None where the original faults.
pub fn put_up_record(m: &mut Machine, h: &mut impl ModalHooks, id: u32, kind: u32) -> Option<()> {
    m.guard(|m| {
        if m.r8(KIND) != 0 {
            return Some(());
        }
        h.call(m, 0x8_0637, &[]);
        save_screen(m, 0x356)?;
        screen::font_select(m, 4);
        let flags = kind_flags(m, kind);
        if record_box(m, h, id, BLOCK, flags)? {
            m.w8(KIND, kind as u8);
            push_mode(m);
            m.w8(MODE, 8);
            m.w8(SHOWN, 1);
            m.w8(HELD, m.r8(MOUSE));
            h.call(m, 0x12_B136, &[]);
        }
        Some(())
    })
    .flatten()
}

/// 3F09F: the message box of TEXT.RSC's record `id`, kind `kind` (a word),
/// unless one is open: 80637, the screen saved, the record's box (3E8A8)
/// into [199654]; one that fitted (a long one was paged through and is
/// not left up) is shown and run. None where the original faults.
pub fn open_record(m: &mut Machine, h: &mut impl ModalHooks, id: u32, kind: u32) -> Option<()> {
    m.guard(|m| {
        if m.r8(KIND) != 0 {
            return Some(());
        }
        h.call(m, 0x8_0637, &[]);
        save_screen(m, 0x338)?;
        screen::font_select(m, 4);
        let flags = kind_flags(m, kind);
        if record_box(m, h, id, BLOCK, flags)? {
            shown(m, h, kind)?;
        }
        Some(())
    })
    .flatten()
}

/// 3EDF4: the message box of quest `quest`'s message `id` (3EAB4), kind
/// `kind`, unless one is open (as 3F09F, without 80637). None where the
/// original faults.
pub fn open_quest(m: &mut Machine, h: &mut impl ModalHooks, quest: u32, id: u32, kind: u32) -> Option<()> {
    m.guard(|m| {
        if m.r8(KIND) != 0 {
            return Some(());
        }
        m.w32(MESSAGE_QUEST, quest);
        save_screen(m, 0x2DF)?;
        screen::font_select(m, 4);
        let flags = kind_flags(m, kind);
        if file_box(m, h, quest, id, BLOCK, flags)? != 0 {
            shown(m, h, kind)?;
        }
        Some(())
    })
    .flatten()
}

/// 3EEE0: as 3EDF4 for the quest file `name`: a blank quest record (3Ch
/// bytes, checked memset) with the name copied to +6 (checked strcpy, 9).
/// None where the original faults.
pub fn open_named(m: &mut Machine, h: &mut impl ModalHooks, name: u32, id: u32, kind: u32) -> Option<()> {
    m.guard(|m| {
        if m.r8(KIND) != 0 {
            return Some(());
        }
        save_screen(m, 0x2FD)?;
        cstring::memset_at(m, NAMED, 0, 0x3C, TEXT_C, 0x300, 4);
        cstring::strcpy_at(m, NAMED + 6, name, 9, TEXT_C, 0x301);
        if m.faulted() {
            return None;
        }
        screen::font_select(m, 4);
        let flags = kind_flags(m, kind);
        if file_box(m, h, NAMED, id, BLOCK, flags)? != 0 {
            shown(m, h, kind)?;
        }
        Some(())
    })
    .flatten()
}
