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

/// The transparent copy's body (144FC8 after the clip): byte 0 is left out.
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
