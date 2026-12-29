//! XnGine's 2D drawing onto the screen buffer (hand-written assembly at
//! 144D00..14781C): the clip 144E00, the colour fill 144D00, the opaque
//! copies 144F7C (from a picture: 144F68, and its record form 144F38),
//! 144EF0 (with a source stride: 144ED8), the read-back 144E9C (screen to
//! a buffer: 144E84) and the transparent copy 144FC8 (144FB4, record form
//! 144F58), whose inner loop is the unrolled 14501C: sixteen bytes of code
//! per pixel, a byte 0 left out; the row's width is made the loop's end by
//! writing a `ret` (C3h) over that pixel's first byte and putting the two
//! bytes back after the picture.
//!
//! The screen: [143550] the buffer, 142950 the rows' offsets (a dword a
//! row), [142930] the pitch, and the clip rectangle [142940] x0, [142944]
//! y0, [142948] x1, [14294C] y1 (exclusive). Coordinates are signed.
//!
//! A dword store that runs over the top of the address space writes its
//! bytes below the top before it faults (the emulator's store does so; on
//! the machine the game ran on no page ends there - see HARNESS.md).
//!
//! The unrolled loop holds 640 pixels: a row wider (only with a clip
//! rectangle wider than 640) would write its `ret` into the routine after
//! the block and run on into it - not modelled (None).

use crate::machine::{MEM_TOP, Machine};

pub const SCREEN: u32 = 0x14_3550;
pub const ROWS: u32 = 0x14_2950;
pub const PITCH: u32 = 0x14_2930;
pub const CLIP: u32 = 0x14_2940;
/// The fill colour (a byte).
pub const COLOUR: u32 = 0x12_B508;
/// The unrolled transparent loop's pixels.
pub const UNROLLED: i32 = 0x280;

/// A rectangle after the clip: the screen position, the size, the source
/// (or, for the read-back, the destination) and the extra source stride.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clipped {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub src: u32,
    pub skip: i32,
}

/// `a + b <= 0` as `jle` after `add` reads it (the true sum's sign).
fn le0(a: i32, b: i32) -> bool {
    (a as i64) + (b as i64) <= 0
}

/// 144E00: clip (x, y, w, h) to the rectangle, moving the source and the
/// stride for what is cut off on the left and top; None (carry set) when
/// nothing is left.
pub fn clip(m: &Machine, x: i32, y: i32, w: i32, h: i32, src: u32, skip: i32) -> Option<Clipped> {
    let x0 = m.r32(CLIP) as i32;
    let y0 = m.r32(CLIP + 4) as i32;
    let x1 = m.r32(CLIP + 8) as i32;
    let y1 = m.r32(CLIP + 0xC) as i32;
    let (mut x, mut y, mut w, mut h, mut src, mut skip) = (x, y, w, h, src, skip);
    if w <= 0 || h <= 0 || x >= x1 || y >= y1 {
        return None;
    }
    if y < y0 {
        let d = y.wrapping_sub(y0);
        if le0(h, d) {
            return None;
        }
        h = h.wrapping_add(d);
        src = src.wrapping_sub(d.wrapping_mul(w.wrapping_add(skip)) as u32);
        y = y0;
    }
    if x < x0 {
        let d = x.wrapping_sub(x0);
        if le0(w, d) {
            return None;
        }
        w = w.wrapping_add(d);
        skip = skip.wrapping_sub(d);
        src = src.wrapping_sub(d as u32);
        x = x0;
    }
    // the bottom and the right: `add` wraps, then `sub ...; jle` reads
    // the true difference
    let e = y.wrapping_add(h);
    if (e as i64) - (y1 as i64) > 0 {
        let e = e.wrapping_sub(y1);
        if (h as i64) - (e as i64) <= 0 {
            return None;
        }
        h = h.wrapping_sub(e);
    }
    let e = x.wrapping_add(w);
    if (e as i64) - (x1 as i64) > 0 {
        let e = e.wrapping_sub(x1);
        w = w.wrapping_sub(e);
        skip = skip.wrapping_add(e);
    }
    Some(Clipped { x, y, w, h, src, skip })
}

/// The screen address of (x, y).
fn at(m: &Machine, x: i32, y: i32) -> u32 {
    m.r32(ROWS.wrapping_add((y as u32).wrapping_mul(4))).wrapping_add(m.r32(SCREEN)).wrapping_add(x as u32)
}

/// One row as `rep movsb` (w & 3) then `rep movsd` (w >> 2) does it.
fn copy_row(m: &mut Machine, dst: u32, src: u32, w: u32) {
    let b = w & 3;
    for i in 0..b {
        let v = m.r8(src.wrapping_add(i));
        m.w8(dst.wrapping_add(i), v);
    }
    for i in 0..w >> 2 {
        let o = b + 4 * i;
        let v = m.r32(src.wrapping_add(o));
        w32_split(m, dst.wrapping_add(o), v);
    }
}

/// A dword store that runs over the top of the address space: the bytes
/// below the top are written before the fault (as the emulator's store
/// does), then the access past it faults.
fn w32_split(m: &mut Machine, a: u32, v: u32) {
    if (a as u64) + 4 > MEM_TOP as u64 && (a as u64) < MEM_TOP as u64 {
        for (i, b) in v.to_le_bytes().into_iter().enumerate() {
            m.w8(a.wrapping_add(i as u32), b);
        }
    } else {
        m.w32(a, v);
    }
}

/// 144D00: fill w x h at (x, y) with the colour [12B508], unclipped. A
/// height of 0 counts its rows down from 0: 2^32 of them.
pub fn fill(m: &mut Machine, x: i32, y: i32, w: u32, h: u32) -> Option<()> {
    m.guard(|m| fill_body(m, x, y, w, h)).flatten()
}

fn fill_body(m: &mut Machine, x: i32, y: i32, w: u32, h: u32) -> Option<()> {
    let c = m.r8(COLOUR) as u32 * 0x0101_0101;
    let mut row = at(m, x, y);
    let pitch = m.r32(PITCH);
    let mut left = h;
    loop {
        let b = w & 3;
        for i in 0..b {
            m.w8(row.wrapping_add(i), c as u8);
        }
        for i in 0..w >> 2 {
            m.w32(row.wrapping_add(b + 4 * i), c);
            if m.faulted() {
                // a row as wide as memory stops at its first fault
                return None;
            }
        }
        if m.faulted() {
            return None;
        }
        if w == 0 && h == 0 {
            // 2^32 empty rows: the original spins on
            m.bound_stop();
            return None;
        }
        row = row.wrapping_add(pitch);
        left = left.wrapping_sub(1);
        if left == 0 {
            return Some(());
        }
    }
}

/// The opaque copy's body (144EF0/144F7C after the clip).
fn opaque(m: &mut Machine, c: Clipped) {
    let mut dst = at(m, c.x, c.y);
    let pitch = m.r32(PITCH);
    let gap = pitch.wrapping_sub(c.w as u32);
    let mut src = c.src;
    for _ in 0..c.h as u32 {
        copy_row(m, dst, src, c.w as u32);
        if m.faulted() {
            return;
        }
        dst = dst.wrapping_add(c.w as u32).wrapping_add(gap);
        src = src.wrapping_add(c.w as u32).wrapping_add(c.skip as u32);
    }
}

/// 144F68 / 144F7C: copy the w x h picture at `src` to (x, y), clipped.
pub fn blit(m: &mut Machine, x: i32, y: i32, w: i32, h: i32, src: u32) -> Option<()> {
    m.guard(|m| {
        if let Some(c) = clip(m, x, y, w, h, src, 0) {
            opaque(m, c);
        }
    })
}

/// 144ED8 / 144EF0: as `blit`, the source's rows `skip` bytes apart past
/// the width.
pub fn blit_stride(m: &mut Machine, x: i32, y: i32, w: i32, h: i32, src: u32, skip: i32) -> Option<()> {
    m.guard(|m| {
        if let Some(c) = clip(m, x, y, w, h, src, skip) {
            opaque(m, c);
        }
    })
}

/// 144F28 / 144F38: `blit` of a picture record (+4 width, +6 height, the
/// bytes from +0Ch).
pub fn blit_record(m: &mut Machine, x: i32, y: i32, rec: u32) -> Option<()> {
    m.guard(|m| {
        let w = m.r16(rec.wrapping_add(4)) as i32;
        let h = m.r16(rec.wrapping_add(6)) as i32;
        if let Some(c) = clip(m, x, y, w, h, rec.wrapping_add(0xC), 0) {
            opaque(m, c);
        }
    })
}

/// 144E84 / 144E9C: copy the screen's w x h at (x, y) into `dst`, its rows
/// `skip` bytes apart past the width (clipped as a source would be).
pub fn read_back(m: &mut Machine, x: i32, y: i32, w: i32, h: i32, dst: u32, skip: i32) -> Option<()> {
    m.guard(|m| {
        let Some(c) = clip(m, x, y, w, h, dst, skip) else { return };
        let mut src = at(m, c.x, c.y);
        let pitch = m.r32(PITCH);
        let mut dst = c.src;
        for _ in 0..c.h as u32 {
            copy_row(m, dst, src, c.w as u32);
            if m.faulted() {
                return;
            }
            src = src.wrapping_add(pitch);
            dst = dst.wrapping_add(c.w as u32).wrapping_add(c.skip as u32);
        }
    })
}

/// 14501C: the transparent copy's body (144FC8 after the clip; the
/// unrolled run of sixteen bytes a pixel, cut by the patched `ret`): byte 0
/// is left out.
fn transparent(m: &mut Machine, c: Clipped) -> Option<()> {
    if c.w > UNROLLED {
        // the `ret` would land past the unrolled block
        return None;
    }
    let mut dst = at(m, c.x, c.y);
    let pitch = m.r32(PITCH);
    let mut src = c.src;
    let stride = c.skip.wrapping_add(c.w) as u32;
    for _ in 0..c.h as u32 {
        for i in 0..c.w as u32 {
            let v = m.r8(src.wrapping_add(i));
            if v != 0 {
                m.w8(dst.wrapping_add(i), v);
            }
            if m.faulted() {
                return Some(());
            }
        }
        src = src.wrapping_add(stride);
        dst = dst.wrapping_add(pitch);
    }
    Some(())
}

/// 144FB4 / 144FC8: draw the w x h picture at `src` at (x, y), clipped,
/// its 0 bytes transparent.
pub fn picture(m: &mut Machine, x: i32, y: i32, w: i32, h: i32, src: u32) -> Option<()> {
    m.guard(|m| match clip(m, x, y, w, h, src, 0) {
        Some(c) => transparent(m, c),
        None => Some(()),
    })
    .flatten()
}

/// 144F48 / 144F58: `picture` of a picture record.
pub fn picture_record(m: &mut Machine, x: i32, y: i32, rec: u32) -> Option<()> {
    m.guard(|m| {
        let w = m.r16(rec.wrapping_add(4)) as i32;
        let h = m.r16(rec.wrapping_add(6)) as i32;
        match clip(m, x, y, w, h, rec.wrapping_add(0xC), 0) {
            Some(c) => transparent(m, c),
            None => Some(()),
        }
    })
    .flatten()
}

/// The current font (12DB50 makes one current): the FNT file's bytes -
/// +0 the space's width, +2 the height, then from +4 a 4-byte entry per
/// character from 21h (+0 the glyph's offset from the file's start, +2 its
/// width); each glyph is a 16-bit word a row, its top bit the leftmost
/// pixel.
pub const FONT: u32 = 0x12_DA74;
pub const SPACE: u32 = 0x12_DA40;
pub const HEIGHT: u32 = 0x12_DA44;
/// The gap after each character and between lines (12DB00 makes both 1).
pub const SPACING: u32 = 0x12_DA48;
pub const LINE_GAP: u32 = 0x12_DA4C;
/// The loaded fonts' addresses (12DB28 fills one a font), the current one.
pub const FONTS: u32 = 0x12_DA54;
pub const CURRENT: u32 = 0x12_DA50;
/// Glyph rows a call may draw before the port gives up (only a height of 0
/// gets there: 80 shadowed characters of a 40-row font are 6400).
pub const ROW_LIMIT: u32 = 20_000;
/// 12DC44's shift count and row step, kept in its own instructions.
const SHIFT_AT: u32 = 0x12_DD02;
const STEP_AT: u32 = 0x12_DD10;
/// The text's start x and y (12DBCC; a carriage return goes back to x).
const START: u32 = 0x12_DA38;
/// The second colour (the shadows' and the text boxes').
pub const COLOUR2: u32 = 0x12_B504;

/// 12DB00: no fonts loaded, the spacing and the line gap 1.
pub fn font_reset(m: &mut Machine) {
    for i in 0..8 {
        m.w32(FONTS + 4 * i, 0);
    }
    m.w32(SPACING, 1);
    m.w32(LINE_GAP, 1);
}

/// 12DB50: make font `n` current. False when it isn't loaded: the original
/// then shuts the screen down, prints a message and exits to DOS (not
/// modelled).
pub fn font_select(m: &mut Machine, n: u32) -> bool {
    let f = m.r32(FONTS.wrapping_add(n.wrapping_mul(4)));
    if f == 0 {
        return false;
    }
    m.w32(CURRENT, n);
    m.w32(FONT, f);
    m.w32(SPACE, m.r16(f) as u32);
    m.w32(HEIGHT, m.r16(f.wrapping_add(2)) as u32);
    true
}

/// 12DC44: glyph `bits` (`w` wide, [12DA44] rows of a word) at (x, y),
/// clipped, set bits in [12B508]. `eax` is the register as the caller left
/// it (its high half reaches the pixels when the shift below is under 16).
/// A left clip sets the shift to 16 plus the width LEFT after the clip, not
/// the width clipped, by adding 16 to the width's low byte - which widens
/// the glyph by 16 as well (kept bugs); the CPU masks the shift to 5 bits;
/// the pixel count is the width's low byte.
fn glyph(m: &mut Machine, x: i32, y: i32, bits: u32, w: i32, eax: u32) {
    let x0 = m.r32(CLIP) as i32;
    let y0 = m.r32(CLIP + 4) as i32;
    let x1 = m.r32(CLIP + 8) as i32;
    let y1 = m.r32(CLIP + 0xC) as i32;
    if x >= x1 || y >= y1 {
        return;
    }
    let (mut x, mut y, mut w, mut bits, mut eax) = (x, y, w, bits, eax);
    let mut rows = m.r32(HEIGHT) as i32;
    if y < y0 {
        let a = y0.wrapping_sub(y);
        if (rows as i64) - (a as i64) <= 0 {
            return;
        }
        rows = rows.wrapping_sub(a);
        bits = bits.wrapping_add(a.wrapping_add(a) as u32);
        y = y0;
    }
    let e = y.wrapping_add(rows);
    if (e as i64) - (y1 as i64) > 0 {
        let c = e.wrapping_sub(y1);
        if (rows as i64) - (c as i64) <= 0 {
            return;
        }
        rows = rows.wrapping_sub(c);
    }
    // the shift and the row step are written into the routine's own code
    let mut shift = 0x10u8;
    m.w8(SHIFT_AT, shift);
    if x < x0 {
        let a = x0.wrapping_sub(x);
        if (w as i64) - (a as i64) <= 0 {
            return;
        }
        w = w.wrapping_sub(a);
        // `add bl, 10h` makes the shift - and widens the glyph itself by
        // 16 in its low byte (a kept bug: 16 more pixels of shifted bits)
        shift = (w as u8).wrapping_add(0x10);
        w = (w & !0xFF) | shift as i32;
        m.w8(SHIFT_AT, shift);
        x = x0;
        eax = x as u32;
    }
    let e = x.wrapping_add(w);
    if (e as i64) - (x1 as i64) > 0 {
        let c = e.wrapping_sub(x1);
        if (w as i64) - (c as i64) <= 0 {
            return;
        }
        w = w.wrapping_sub(c);
    }
    let mut at = at(m, x, y);
    let step = m.r32(PITCH).wrapping_sub(w as u32);
    m.w32(STEP_AT, step);
    let colour = m.r8(COLOUR);
    let n = w as u8;
    // a height of 0 counts its rows down from 0: 2^32 of them, walking down
    // the screen and the bits on past the font until a write or a read
    // faults; bounded at ROW_LIMIT rows a call (harness/bound.py `count`,
    // restarted at each call, stops the original at the same row). A call,
    // not a run: a long text paged through a box draws more rows than that
    // in one run
    let mut left = rows as u32;
    let mut drawn = 0u32;
    loop {
        drawn += 1;
        if drawn > ROW_LIMIT {
            m.bound_stop();
            return;
        }
        eax = (eax & 0xFFFF_0000) | m.r16(bits) as u32;
        bits = bits.wrapping_add(2);
        eax = eax.wrapping_shl((shift & 31) as u32);
        let mut cl = n;
        loop {
            let top = eax & 0x8000_0000 != 0;
            eax = eax.wrapping_add(eax);
            if top {
                m.w8(at, colour);
            }
            at = at.wrapping_add(1);
            cl = cl.wrapping_sub(1);
            if cl == 0 {
                break;
            }
        }
        if m.faulted() {
            return;
        }
        at = at.wrapping_add(step);
        left = left.wrapping_sub(1);
        if left == 0 {
            return;
        }
    }
}

/// 12DBCC: `s` at (x, y) in the current font and [12B508]: 21h..7Fh drawn
/// (a signed byte compare leaves 80h up out with the controls), a space
/// [12DA40], a carriage return back to x, a line feed down the height and
/// the line gap; each glyph's width plus [12DA48] apart.
pub fn text(m: &mut Machine, x: i32, y: i32, s: u32) -> Option<()> {
    m.guard(|m| text_body(m, x, y, s))
}

fn text_body(m: &mut Machine, x: i32, y: i32, s: u32) {
    m.w32(START, x as u32);
    m.w32(START + 4, y as u32);
    let (mut eax, mut edx, mut p) = (x as u32, y as u32, s);
    loop {
        let c = m.r8(p);
        if c == 0 || m.faulted() {
            return;
        }
        p = p.wrapping_add(1);
        if (c as i8) >= 0x21 {
            let font = m.r32(FONT);
            let entry = ((c - 0x21) as u32).wrapping_mul(4).wrapping_add(font);
            let bits = (m.r16(entry.wrapping_add(4)) as u32).wrapping_add(font);
            let w = m.r16(entry.wrapping_add(6)) as u32;
            glyph(m, eax as i32, edx as i32, bits, w as i32, eax);
            eax = eax.wrapping_add(w).wrapping_add(m.r32(SPACING));
        } else if c == 0x20 {
            eax = eax.wrapping_add(m.r32(SPACE));
        } else if c == 0xD {
            eax = m.r32(START);
        } else if c == 0xA {
            edx = edx.wrapping_add(m.r32(HEIGHT)).wrapping_add(m.r32(LINE_GAP));
        }
    }
}

/// 12DBA0: the character `c` at (x, y) (nothing below 21h).
pub fn character(m: &mut Machine, x: i32, y: i32, c: u32) -> Option<()> {
    m.guard(|m| {
        let i = c.wrapping_sub(0x21);
        if (i as i32) < 0 {
            return;
        }
        let font = m.r32(FONT);
        let entry = i.wrapping_mul(4).wrapping_add(font);
        let bits = (m.r16(entry.wrapping_add(4)) as u32).wrapping_add(font);
        let w = m.r16(entry.wrapping_add(6)) as i32;
        glyph(m, x, y, bits, w, x as u32);
    })
}

/// 5A577: `s` with a shadow: first one pixel right and down in the second
/// colour [12B504], then in [12B508].
pub fn text_shadowed(m: &mut Machine, x: i32, y: i32, s: u32) -> Option<()> {
    let c = m.r8(COLOUR);
    m.w8(COLOUR, m.r8(COLOUR2));
    let a = text(m, (x as i16).wrapping_add(1) as i32, (y as i16).wrapping_add(1) as i32, s);
    m.w8(COLOUR, c);
    a?;
    text(m, x, y, s)
}

/// 5A5D2: `s` centred on x (half its width, 5A4A9, to the left).
pub fn text_centred(m: &mut Machine, x: i32, y: i32, s: u32) -> Option<()> {
    let w = crate::talk::text_width(m, s) as i32;
    text(m, (x as i16).wrapping_sub((w >> 1) as i16) as i32, y as i16 as i32, s)
}

/// 7CA1F: `s` with a shadow in the colours `fg` and `shadow`, the colours
/// put back after.
pub fn text_in(m: &mut Machine, s: u32, x: i32, y: i32, fg: u8, shadow: u8) -> Option<()> {
    let (c, c2) = (m.r8(COLOUR), m.r8(COLOUR2));
    m.w8(COLOUR2, shadow);
    m.w8(COLOUR, fg);
    let r = text_shadowed(m, x as i16 as i32, y as i16 as i32, s);
    m.w8(COLOUR, c);
    m.w8(COLOUR2, c2);
    r
}

/// The video driver's offset into its routine table (0 until a driver is
/// chosen: its routines at 143569 + this).
pub const DRIVER: u32 = 0x14_2923;
/// The fill colours, a dword a colour index (the colour four times over
/// once the palette is set up).
pub const FILLS: u32 = 0x14_9980;

/// 143914 (the driver's routine at [14356D + driver]; driver 0's is
/// 143924): fill the clip rectangle's rows - whole rows, the pitch's width,
/// from [142944]'s row to [14294C]'s - with the dword [149980 + colour x
/// 4], (rows[y1] - rows[y0]) / 4 of them. None for another driver (not
/// modelled).
pub fn clear(m: &mut Machine, colour: u32) -> Option<()> {
    if m.r32(DRIVER) != 0 {
        return None;
    }
    m.guard(|m| {
        let v = m.r32(FILLS.wrapping_add((colour & 0xFF) * 4));
        let top = m.r32(ROWS.wrapping_add(m.r32(CLIP + 4).wrapping_mul(4)));
        let bottom = m.r32(ROWS.wrapping_add(m.r32(CLIP + 0xC).wrapping_mul(4)));
        let at = top.wrapping_add(m.r32(SCREEN));
        let n = bottom.wrapping_sub(top) >> 2;
        for i in 0..n {
            w32_split(m, at.wrapping_add(i.wrapping_mul(4)), v);
            if m.faulted() {
                return;
            }
        }
    })
}

/// What CDD81 leaves of the screen it has shown, by its argument (in EAX
/// down to 14395C): kept with 1 (144BFC, a plain copy to the display);
/// with 0 the copy (143B80) wipes the rows it takes with the second
/// colour, so the loop's next frame starts from an empty screen. One row
/// more where the clip rectangle does not reach the screen's bottom.
pub fn after_shown(m: &mut Machine, keep: u32) {
    if keep != 0 {
        return;
    }
    let bottom = m.r32(CLIP + 0xC);
    if bottom != 0xC8 {
        m.w32(CLIP + 0xC, bottom.wrapping_add(1));
    }
    let colour = m.r8(COLOUR2) as u32;
    let _ = clear(m, colour);
    m.w32(CLIP + 0xC, bottom);
}

/// 7CA85: `s` centred on x with a shadow (5A60C: first one right and down
/// in the second colour, then in the first), the colours `fg` and
/// `shadow` meanwhile, put back after.
pub fn text_centred_in(m: &mut Machine, s: u32, x: i32, y: i32, fg: u8, shadow: u8) -> Option<()> {
    let (c, c2) = (m.r8(COLOUR), m.r8(COLOUR2));
    m.w8(COLOUR2, shadow);
    m.w8(COLOUR, fg);
    let (x, y) = (x as i16 as i32, y as i16 as i32);
    let first = m.r8(COLOUR);
    m.w8(COLOUR, m.r8(COLOUR2));
    let r = text_centred(m, x.wrapping_add(1), y.wrapping_add(1), s);
    m.w8(COLOUR, first);
    let r = r.and_then(|_| text_centred(m, x, y, s));
    m.w8(COLOUR, c);
    m.w8(COLOUR2, c2);
    r
}

/// CE4FA's variables, in its code segment: the two steps, the loop it
/// jumps to, the end points.
pub const LINE_VARS: u32 = 0xC_DE33;

/// CE4FA: a line from (x0, y0) to (x1, y1) in [12B508], both ends drawn,
/// unclipped, the rows 140h apart whatever the pitch: one going straight
/// down from its upper end, one across from its left end with `rep
/// stosb`, others by Bresenham (the end points swapped to run left to
/// right; a step down or up each time the error is not negative). The
/// end points (swapped) are kept at CDE3F..CDE4B, a sloped line's
/// steps and loop at CDE33..CDE3B.
pub fn line(m: &mut Machine, x0: i32, y0: i32, x1: i32, y1: i32) -> Option<()> {
    m.guard(|m| line_body(m, x0 as u32, y0 as u32, x1 as u32, y1 as u32))
}

fn line_body(m: &mut Machine, x0: u32, y0: u32, x1: u32, y1: u32) {
    let (mut x0, mut y0, mut x1, mut y1) = (x0, y0, x1, y1);
    let ends = |m: &mut Machine, v: [u32; 4]| {
        for (i, v) in v.iter().enumerate() {
            m.w32(LINE_VARS + 0xC + 4 * i as u32, *v);
        }
    };
    ends(m, [x0, y0, x1, y1]);
    let colour = m.r8(COLOUR);
    let mut dx = x1.wrapping_sub(x0);
    if dx == 0 {
        let (mut y, mut n) = (y0, y1.wrapping_sub(y0));
        if (n as i32) < 0 {
            n = n.wrapping_neg();
            y = y1;
        }
        let mut edi = at(m, x0 as i32, y as i32);
        for _ in 0..=n {
            m.w8(edi, colour);
            if m.faulted() {
                return;
            }
            edi = edi.wrapping_add(0x140);
        }
        return;
    }
    if (dx as i32) < 0 {
        dx = dx.wrapping_neg();
        (x0, x1) = (x1, x0);
        (y0, y1) = (y1, y0);
        ends(m, [x0, y0, x1, y1]);
    }
    let mut dy = y1.wrapping_sub(y0);
    if dy == 0 {
        let edi = at(m, x0 as i32, y0 as i32);
        for i in 0..=dx {
            m.w8(edi.wrapping_add(i), colour);
            if m.faulted() {
                return;
            }
        }
        return;
    }
    let mut step = 0x140u32;
    if (dy as i32) < 0 {
        dy = dy.wrapping_neg();
        step = step.wrapping_neg();
    }
    let steep = (dy as i32) > (dx as i32);
    let (major, minor) = if steep { (dy, dx) } else { (dx, dy) };
    m.w32(LINE_VARS + 8, if steep { 0xC_E63F } else { 0xC_E61E });
    let up = minor.wrapping_mul(2);
    let across = up.wrapping_sub(major).wrapping_sub(major);
    m.w32(LINE_VARS, up);
    m.w32(LINE_VARS + 4, across);
    let mut err = up.wrapping_sub(major);
    let mut edi = at(m, x0 as i32, y0 as i32);
    for _ in 0..=major {
        m.w8(edi, colour);
        if m.faulted() {
            return;
        }
        edi = edi.wrapping_add(1);
        if steep {
            edi = edi.wrapping_add(step);
        }
        if (err as i32) < 0 {
            err = err.wrapping_add(up);
            if steep {
                edi = edi.wrapping_sub(1);
            }
        } else {
            err = err.wrapping_add(across);
            if !steep {
                edi = edi.wrapping_add(step);
            }
        }
    }
}
