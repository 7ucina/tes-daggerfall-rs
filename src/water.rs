//! XnGine's water surface (12F59C..12FA00 and the unrolled pixel run at
//! 12F9E0): after the renderer, a dungeon's water level ([12DE00], 10000:
//! none) is drawn over what the S-buffer holds below it, each row's
//! pixels the screen's own a little further along (the ripple table at
//! 12DA18) through the shade table [13695D].
//!
//! **12F59C** (the horizon): the camera's heading ([C23BC] + 100h, to
//! quarters) picks a pair of points from 12F49A (16 bytes: x, z twice:
//! the water plane far off ahead, left and right); y is the level less
//! the camera's y ([C23C8]) << 8. Both go through the view matrix
//! (13749E, 136E24) into 12F47A/12F48A (x, y, z, the outcode at +0Ch,
//! with the near plane [CEA20] 401h meanwhile). Each in turn, the other
//! one first: clipped by the near plane and the y planes (158A90,
//! 158A04, 158978 with EBX the vertex, ESI the other, the new one at
//! [147954] copied back with its bit cleared), then the two swapped (the
//! three dwords and the outcode byte). Carry - nothing drawn - when
//! either's outcode still has a y plane (0Ch).
//!
//! **12F79C**: both z made 1/z (100h:0 / z, `div`: 0 under the game's
//! handler) and projected to rows ((y [CEA2C]) x 1/z, high dword, + 80h,
//! shifted right 8, + [CEA34]). The same row: nothing; else the rows ordered (the
//! 1/z swapped with them), kept to the view's [142944]..[14294C], and
//! more than two rows drawn: the 1/z stepped from the top point's
//! (unclamped) by the difference over the rows - patched into 12F976's
//! `add edx` - and each row (its number in [12DE10], counted on):
//! - the row's ripple: [12E938] += [12E618] (the step negated past +-4),
//!   [12DE14] = 12DA18 + 4 x (it + [12EC58]);
//! - the row's span list from F39F0 + 16 x row walked from x [CEA30] -
//!   [CEA28]: a span (+4 its end, +6 its start, +8 its 1/z, +0Ch its
//!   surface, the surface's slope at +60h) nearer than the water
//!   (the row's 1/z above the span's) is drawn up to where the surface
//!   meets it - when it slopes towards the water - and the water drawn
//!   to there ([12DE04], 12F9A0); a span behind the water has the water
//!   drawn to its start, and x moves to its end (or to where the sloping
//!   surface leaves the water). The list's end (a node that is its own
//!   next) draws to [CEA30] + [CEA28].
//!
//! **12F9A0** (x EBX to EBP on row EDI): the unrolled run at 12F9E0 (15h
//! bytes a pixel) cut short by a `ret` patched in at 12EF78's offset for
//! the count, and put back (8Bh) after: pixel k of the run takes the
//! screen's byte at row + ripple [[12DE14] + 4 (x + k) + 400h] + x + k
//! through the shade table (its low byte replaced) to row + x + k. Read
//! and written in order, so a ripple reaching a pixel already drawn reads
//! the water.
//!
//! A count whose offset isn't a pixel of the run (the table's 641
//! entries end there) runs into what follows the run: the port stops
//! (`bound_stop`); a span list walking round a cycle never ends: the
//! port stops at the node seen before (the generator stops the original
//! on revisiting 12F900 in a row).

use crate::machine::Machine;
use crate::poly;
use std::collections::HashSet;

/// The water's level (10000: none).
pub const LEVEL: u32 = 0x12_DE00;
/// The span routine called for each run of water ([12DE04]: 12F9A0).
pub const DRAWER: u32 = 0x12_DE04;
const DRAWER_SELF: u32 = 0x12_F9A0;
const ROW_NO: u32 = 0x12_DE10;
const RIPPLE_AT: u32 = 0x12_DE14;
const RIPPLE: u32 = 0x12_DA18;
const WAVE: u32 = 0x12_E938;
const WAVE_STEP: u32 = 0x12_E618;
const WAVE_BASE: u32 = 0x12_EC58;
const SHADE: u32 = 0x13_695D;
/// The run's offsets by count, and the run.
const RUN_AT: u32 = 0x12_EF78;
const RUN: u32 = 0x12_F9E0;
/// Pixels in the run (the table's entries are 15h x 0..=640).
const RUN_PIXELS: u32 = 641;
/// 12F976: the immediate of the rows' `add edx, imm32`.
pub const STEP: u32 = 0x12_F976;
/// The two points: x, y, z, the outcode at +0Ch.
const A: u32 = 0x12_F47A;
const B: u32 = 0x12_F48A;
const PAIRS: u32 = 0x12_F49A;
const HEADING: u32 = 0xC_23BC;
const CAMERA_Y: u32 = 0xC_23C8;
const VIEW: u32 = 0x13_6E24;
const NEAR: u32 = 0xC_EA20;
const FOCAL: u32 = 0xC_EA2C;
const CENTRE_X: u32 = 0xC_EA28;
const LEFT: u32 = 0xC_EA30;
const CENTRE_Y: u32 = 0xC_EA34;
const TOP: u32 = 0x14_2944;
const BOTTOM: u32 = 0x14_294C;
const PITCH: u32 = 0x14_2930;
const ROWS: u32 = 0x14_2950;
const SCREEN: u32 = 0x14_3550;
const HEADS: u32 = 0xF_39F0;
const SCRATCH: u32 = 0x14_7954;

/// 12F59C: the horizon's two points into view space and clipped; false
/// is the carry (nothing to draw).
fn horizon(m: &mut Machine) -> bool {
    let near = m.r32(NEAR);
    m.w32(NEAR, 0x401);
    let pair = PAIRS + ((m.r32(HEADING).wrapping_add(0x100) & 0x7FF) >> 9) * 16;
    let y = m.r32(LEVEL).wrapping_sub(m.r32(CAMERA_Y)) << 8;
    for (i, at) in [A, B].into_iter().enumerate() {
        let p = pair + 8 * i as u32;
        let (x, yv, z) = poly::transform(m, m.r32(p), y, m.r32(p + 4), VIEW);
        m.w32(at, x);
        m.w32(at + 4, yv);
        m.w32(at + 8, z);
        let c = poly::outcode(m, x, yv, z);
        m.w8(at + 0xC, c);
    }
    for _ in 0..2 {
        for plane in [0x10u8, 8, 4] {
            if m.r8(B + 0xC) & plane != 0 {
                let edi = m.r32(SCRATCH);
                poly::intersect(m, plane, B, A, edi);
                let from = m.r32(SCRATCH);
                for i in 0..4 {
                    let v = m.r32(from.wrapping_add(4 * i));
                    m.w32(B + 4 * i, v);
                }
                m.w8(B + 0xC, m.r8(B + 0xC) & !plane);
            }
        }
        for o in [0, 4, 8] {
            let (a, b) = (m.r32(A + o), m.r32(B + o));
            m.w32(A + o, b);
            m.w32(B + o, a);
        }
        let (a, b) = (m.r8(A + 0xC), m.r8(B + 0xC));
        m.w8(A + 0xC, b);
        m.w8(B + 0xC, a);
    }
    m.w32(NEAR, near);
    (m.r8(A + 0xC) | m.r8(B + 0xC)) & 0xC == 0
}

/// A point's screen row from its y and 1/z.
fn row(m: &Machine, y: u32, inv: u32) -> u32 {
    let p = (y.wrapping_mul(m.r32(FOCAL)) as i32 as i64).wrapping_mul(inv as i32 as i64);
    ((((p >> 32) as u32).wrapping_add(0x80) as i32 >> 8) as u32).wrapping_add(m.r32(CENTRE_Y))
}

/// 12F9A0 / 12F9E0: the water from x `from` to `to` on the row at `edi`
/// (its start less 100h); 12F9E0's unrolled run (15h bytes a pixel, cut by
/// the patched `ret`) is the loop below.
fn run(m: &mut Machine, edi: u32, from: u32, to: u32) {
    let count = to.wrapping_sub(from);
    if count as i32 <= 0 {
        return;
    }
    let off = (count & 0xFFFF_0000) | m.r16(RUN_AT.wrapping_add(count.wrapping_mul(2))) as u32;
    let ret = RUN.wrapping_add(off);
    m.w8(ret, 0xC3);
    if off % 0x15 != 0 || off / 0x15 > RUN_PIXELS {
        m.bound_stop();
        return;
    }
    let at = edi.wrapping_add(from);
    let shade = m.r32(SHADE) & !0xFF;
    let ripple = m.r32(RIPPLE_AT).wrapping_add(from.wrapping_mul(4));
    for k in 0..off / 0x15 {
        let d = m.r32(ripple.wrapping_add(0x400 + 4 * k));
        let c = m.r8(at.wrapping_add(d).wrapping_add(0x100 + k));
        let v = m.r8(shade | c as u32);
        m.w8(at.wrapping_add(0x100 + k), v);
    }
    m.w8(ret, 0x8B);
}

/// The high dword of `a` x `b`, signed.
fn high(a: u32, b: u32) -> u32 {
    ((a as i32 as i64).wrapping_mul(b as i32 as i64) >> 32) as u32
}

/// Low 16 bits of `x` replaced by `w` (`mov bx, word`).
fn low16(x: u32, w: u16) -> u32 {
    (x & 0xFFFF_0000) | w as u32
}

/// 12F79C: the water's surface over the frame.
pub fn surface(m: &mut Machine) {
    if !horizon(m) || m.stopped() {
        return;
    }
    let a = poly::udiv64(0x100, 0, m.r32(A + 8));
    m.w32(A + 8, a);
    let b = poly::udiv64(0x100, 0, m.r32(B + 8));
    m.w32(B + 8, b);
    let mut bottom = row(m, m.r32(B + 4), m.r32(B + 8));
    let mut top = row(m, m.r32(A + 4), m.r32(A + 8));
    if bottom == top {
        return;
    }
    if (bottom as i32) <= (top as i32) {
        std::mem::swap(&mut top, &mut bottom);
        let (a, b) = (m.r32(A + 8), m.r32(B + 8));
        m.w32(A + 8, b);
        m.w32(B + 8, a);
    }
    if top as i32 >= m.r32(BOTTOM) as i32 || bottom as i32 <= m.r32(TOP) as i32 {
        return;
    }
    if (top as i32) < m.r32(TOP) as i32 {
        top = m.r32(TOP);
    }
    if bottom as i32 > m.r32(BOTTOM) as i32 {
        bottom = m.r32(BOTTOM);
    }
    let rows = bottom.wrapping_sub(top);
    if rows as i32 <= 2 {
        return;
    }
    let diff = m.r32(B + 8).wrapping_sub(m.r32(A + 8));
    let step = poly::idiv64(((diff as i32) >> 31) as u32, diff, rows);
    m.w32(STEP, step);
    let mut depth = m.r32(A + 8);
    m.w32(ROW_NO, top);
    let mut edi = m.r32(ROWS.wrapping_add(top.wrapping_mul(4))).wrapping_add(m.r32(SCREEN)).wrapping_sub(0x100);
    let mut head = HEADS.wrapping_add(top.wrapping_mul(16));
    for _ in 0..rows {
        let r = m.r32(ROW_NO);
        m.w32(ROW_NO, r.wrapping_add(1));
        let (wave, wstep) = (WAVE.wrapping_add(r.wrapping_mul(4)), WAVE_STEP.wrapping_add(r.wrapping_mul(4)));
        let t = m.r32(wave).wrapping_add(m.r32(wstep));
        if t as i32 > 4 {
            m.w32(wstep, m.r32(wstep).wrapping_neg());
        }
        if (t as i32) < -4 {
            m.w32(wstep, m.r32(wstep).wrapping_neg());
        }
        m.w32(wave, t);
        let w = t.wrapping_add(m.r32(WAVE_BASE.wrapping_add(r.wrapping_mul(4))));
        m.w32(RIPPLE_AT, RIPPLE.wrapping_add(w.wrapping_mul(4)));
        if !walk(m, head, edi, depth) {
            return;
        }
        depth = depth.wrapping_add(m.r32(STEP));
        edi = edi.wrapping_add(m.r32(PITCH));
        head = head.wrapping_add(0x10);
        if m.stopped() {
            return;
        }
    }
}

/// One row's span list (12F8FA..12F96D); false when the port stops.
fn walk(m: &mut Machine, head: u32, edi: u32, depth: u32) -> bool {
    let mut x = m.r32(LEFT).wrapping_sub(m.r32(CENTRE_X));
    let mut seen = HashSet::new();
    let mut esi = head;
    loop {
        if !seen.insert(esi) {
            m.bound_stop();
            return false;
        }
        esi = m.r32(esi);
        if esi == m.r32(esi) || m.stopped() {
            break;
        }
        let slope = m.r32(m.r32(esi.wrapping_add(0xC)).wrapping_add(0x60));
        let key = m.r32(esi.wrapping_add(8));
        if depth as i32 > key as i32 {
            if slope as i32 <= 0 {
                continue;
            }
            let to = (m.r16(esi.wrapping_add(6)) as u32).wrapping_add(high(slope, depth.wrapping_sub(key)));
            if m.r16(esi.wrapping_add(4)) as i32 <= to as i32 {
                continue;
            }
            if !draw(m, edi, x, to) {
                return false;
            }
            x = low16(x, m.r16(esi.wrapping_add(4)));
        } else {
            let to = m.r16(esi.wrapping_add(6)) as u32;
            if !draw(m, edi, x, to) {
                return false;
            }
            if slope as i32 >= 0 {
                x = m.r16(esi.wrapping_add(4)) as u32;
                continue;
            }
            x = low16(x, m.r16(esi.wrapping_add(6))).wrapping_add(high(slope, depth.wrapping_sub(key)));
            if x as i32 <= m.r16(esi.wrapping_add(4)) as i32 {
                continue;
            }
            x = m.r16(esi.wrapping_add(4)) as u32;
        }
    }
    if m.stopped() {
        return false;
    }
    let to = m.r32(LEFT).wrapping_add(m.r32(CENTRE_X));
    draw(m, edi, x, to)
}

/// `call [12DE04]`: the run, unless the pointer is another routine (no
/// game sets it: the port stops).
fn draw(m: &mut Machine, edi: u32, from: u32, to: u32) -> bool {
    if m.r32(DRAWER) != DRAWER_SELF {
        m.bound_stop();
        return false;
    }
    run(m, edi, from, to);
    !m.stopped()
}
