//! XnGine's pick: what the last frame drew at a screen point (12A608),
//! with the queued flats' own pick (155508) - what engsupp.c's 13F4B
//! (pick.rs) asks of the 3D side.
//!
//! - **155508(x, y)**: the point into [120294]/[120298]; nothing (0)
//!   while [CEA98] is set or no flat is queued ([154C48]). Else the queue
//!   from its last entry back (153C3C + 8 x n: +4 the flat): each flat's
//!   picture header (135DE4 by its +0 word: file >> 7, record & 7Fh),
//!   its width and height (+4/+6) times its scale (+44h low word), and its
//!   corners by its kind (flatpoly::by_kind, the drawer's own routines).
//!   A flat whose corners are not all outside one plane ([158210] clear)
//!   and whose first corner's depth (EBP = [158EA8]) puts the point,
//!   unprojected ((x - [CEA30]) x depth / [CEA38], (y - [CEA34]) x depth /
//!   [CEA40]: 1202A0/1202A4), strictly inside the corners' x (158EA0,
//!   158EB0) and y (158EA4, 158EC4) is the one: its depth (+80h) >> 8 in
//!   1202A8, the flat back.
//! - **12A608(x, y)**: a point inside the view ([142940] <= x < [142948],
//!   [142944] <= y < [14294C], signed) is picked: the flats first
//!   (155508); [120290] 8000h; the row's span list (the S-buffer's heads
//!   F39F0 + 10h x y; the sentinel points to itself) walked for the span
//!   whose x range (+6 left, +4 right, words, signed) holds x: its surface
//!   (+0Ch) is the answer, and the point's depth 1 0000 0000h / ((x -
//!   left) x the surface's gradient (+5Ch) + the span's depth (+8))
//!   ([120290], unsigned, the divide-error handler's 0 for a quotient past
//!   32 bits) gives the point in the view (120288/12028C as 155508 does).
//!   A flat picked nearer ([1202A8] below [120290]) wins: its point and
//!   depth over the span's, the flat back. Nothing under the point: 0
//!   (or the flat).
//!
//!   A point outside the view takes the original past its own stack: the
//!   epilogue pops the flats' answer it never pushed and returns through
//!   the caller's frame. The port stops there (`bound_stop`), as the
//!   generator stops the original at 12A6C3 reached without the push.

use crate::flatpoly;
use crate::machine::Machine;
use crate::poly::{idiv64, udiv64};

/// The point picked (155508 keeps it for 12A608).
pub const X: u32 = 0x12_0294;
pub const Y: u32 = 0x12_0298;
/// The point in the view and its depth: the span's or the flat's.
pub const POINT: u32 = 0x12_0288;
pub const DEPTH: u32 = 0x12_0290;
/// The flat's point and depth (155508).
pub const FLAT_POINT: u32 = 0x12_02A0;
pub const FLAT_DEPTH: u32 = 0x12_02A8;
/// Set: no flats are picked.
pub const NO_FLATS: u32 = 0xC_EA98;
/// The flats queued this frame (flats.rs ON) and the queue's entries.
pub const QUEUED: u32 = 0x15_4C48;
pub const ENTRIES: u32 = 0x15_3C3C;
/// The corners' ring and the AND of their outcodes (poly.rs).
const RING: u32 = 0x15_8EA0;
const FLAGS: u32 = 0x15_8210;
/// The view's rectangle: left, top, right, bottom.
pub const VIEW: u32 = 0x14_2940;
/// The projection's centre and scales.
const CENTRE_X: u32 = 0xC_EA30;
const CENTRE_Y: u32 = 0xC_EA34;
const SCALE_X: u32 = 0xC_EA38;
const SCALE_Y: u32 = 0xC_EA40;
/// The S-buffer's row heads (render.rs HEADS + 10h).
const HEADS: u32 = 0xF_39F0;

/// How many spans of one row the port walks before giving up on a list
/// made into a cycle (the original goes round for ever); the generator
/// stops the original at the same visit of 12A661, counted per call.
pub const SPAN_LIMIT: u32 = 0x1_0000;

/// What the pick reaches outside: 135DE4(file, record), a picture's
/// header (picture.rs `header`, by address).
pub trait XnPickHooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

/// One-operand `imul` then `idiv` by `d`, under the divide-error handler.
fn muldiv(a: u32, b: u32, d: u32) -> u32 {
    let p = (a as i32 as i64).wrapping_mul(b as i32 as i64) as u64;
    idiv64((p >> 32) as u32, p as u32, d)
}

/// 155508(x, y): the queued flat at the point (see the module doc), 0 for
/// none. None where the original faults or runs off (a kind past the
/// routines' table).
pub fn flats(m: &mut Machine, h: &mut impl XnPickHooks, x: u32, y: u32) -> Option<u32> {
    m.w32(X, x);
    m.w32(Y, y);
    if m.r8(NO_FLATS) != 0 || m.r32(QUEUED) == 0 {
        return Some(0);
    }
    let mut n = m.r32(QUEUED);
    loop {
        let flat = m.r32(ENTRIES.wrapping_add(n.wrapping_mul(8)).wrapping_add(4));
        let w = m.r32(flat);
        if m.faulted() {
            return None;
        }
        let rec = h.call(m, 0x13_5DE4, &[w >> 7, w & 0x7F]);
        let scale = m.r32(flat.wrapping_add(0x44)) & 0xFFFF;
        let _ = m.r32(rec.wrapping_add(0xE));
        let edx = (m.r16(rec.wrapping_add(6)) as u32).wrapping_mul(scale);
        let kind = m.r32(flat.wrapping_add(0x14)) & 0x1F;
        let eax = (m.r16(rec.wrapping_add(4)) as u32).wrapping_mul(scale);
        if m.faulted() {
            return None;
        }
        flatpoly::by_kind(m, flat, kind, eax, edx)?;
        if m.r8(FLAGS) == 0 {
            let depth = m.r32(RING + 8);
            let px = muldiv(m.r32(X).wrapping_sub(m.r32(CENTRE_X)), depth, m.r32(SCALE_X));
            m.w32(FLAT_POINT, px);
            if px as i32 > m.r32(RING) as i32 && (px as i32) < m.r32(RING + 0x10) as i32 {
                let py = muldiv(m.r32(Y).wrapping_sub(m.r32(CENTRE_Y)), depth, m.r32(SCALE_Y));
                m.w32(FLAT_POINT + 4, py);
                if py as i32 > m.r32(RING + 4) as i32 && (py as i32) < m.r32(RING + 0x24) as i32 {
                    m.w32(FLAT_DEPTH, (depth.wrapping_add(0x80) as i32 >> 8) as u32);
                    return if m.faulted() { None } else { Some(flat) };
                }
            }
        }
        if m.faulted() {
            return None;
        }
        n = n.wrapping_sub(1);
        if n == 0 {
            return Some(0);
        }
    }
}

/// 12A608(x, y): the record drawn at the screen point (see the module
/// doc): a span's surface, a flat, or 0. None where the original faults
/// or runs off (a point outside the view, a span list going round).
pub fn pick(m: &mut Machine, h: &mut impl XnPickHooks, x: u32, y: u32) -> Option<u32> {
    m.guard(|m| {
        let v = |m: &Machine, i: u32| m.r32(VIEW + 4 * i) as i32;
        let inside = (x as i32) >= v(m, 0) && (x as i32) < v(m, 2) && (y as i32) >= v(m, 1) && (y as i32) < v(m, 3);
        if !inside {
            m.bound_stop();
            return 0;
        }
        let Some(flat) = flats(m, h, x, y) else { return 0 };
        m.w32(DEPTH, 0x8000);
        let row = m.r32(Y);
        let px = m.r32(X);
        let mut at = HEADS.wrapping_add(row.wrapping_mul(16));
        let mut ebx = 0;
        let mut spans = 0u32;
        loop {
            spans += 1;
            if spans > SPAN_LIMIT {
                m.bound_stop();
                return 0;
            }
            at = m.r32(at);
            if at == m.r32(at) || m.faulted() {
                break;
            }
            let x16 = px as u16 as i16;
            if x16 < m.r16(at + 6) as i16 || (m.r16(at + 4) as i16) < x16 {
                continue;
            }
            ebx = m.r32(at + 0xC);
            let eax = (px & 0xFFFF_0000) | (x16 as u16).wrapping_sub(m.r16(at + 6)) as u32;
            let d = eax.wrapping_mul(m.r32(ebx.wrapping_add(0x5C))).wrapping_add(m.r32(at + 8));
            let q = udiv64(1, 0, d);
            m.w32(DEPTH, q);
            let a = muldiv(m.r32(X).wrapping_sub(m.r32(CENTRE_X)), q, m.r32(SCALE_X));
            m.w32(POINT, a);
            let b = muldiv(m.r32(Y).wrapping_sub(m.r32(CENTRE_Y)), q, m.r32(SCALE_Y));
            m.w32(POINT + 4, b);
            break;
        }
        if flat != 0 && (m.r32(FLAT_DEPTH) as i32) < m.r32(DEPTH) as i32 {
            let (a, b, c) = (m.r32(FLAT_POINT), m.r32(FLAT_POINT + 4), m.r32(FLAT_DEPTH));
            m.w32(POINT, a);
            m.w32(POINT + 4, b);
            m.w32(DEPTH, c);
            return flat;
        }
        ebx
    })
}
