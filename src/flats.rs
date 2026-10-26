//! XnGine's second queue, the flats (12A814), which 12A870 walks after
//! the span loop: the view set-up 155415, the lights into view space
//! (136BD8), the queue's sort (poly.rs's 15810E) and the walk, each entry
//! to 154E20 (the flat drawer: a hook here, flatpoly.rs as render.rs
//! wires it) until one sets the carry.
//!
//! - **155415**: the camera's heading matrix ([C23B8], or none when the
//!   byte [154C60] is 64h) into 154C61, its rows scaled by the view's
//!   [CEA78] and [CEA80] (137725, in place), then again by [CEA99] and
//!   [CEA9D] (the high dwords) into 154C85 with the third row halved; the
//!   pitch [142930] into the immediate at 155367, and the matrix's x and y
//!   columns (13758A on 40000000h) into the immediates at 155110.. and
//!   15514C.. (y and z rounded to eighths).
//! - **136BD8**: min([13690D], 20h) light records (1Dh each from 136540),
//!   their positions less the camera's, times 256, through the view matrix
//!   136E00 (13749E). A negative count runs until the records run off
//!   memory.

use crate::machine::Machine;
use crate::objpass::heading_matrix;
use crate::poly;

/// What the flats' walk reaches outside the ported pieces.
pub trait FlatHooks {
    /// 154E20, one queued flat (EAX the entry, EDI its flat): true is the
    /// carry (stop the walk, the frame refused).
    fn flat(&mut self, m: &mut Machine, entry: u32, flat: u32) -> bool;
}

/// The queue: on while [ON] is nonzero, entries (key, flat) from QUEUE
/// to [END].
pub const ON: u32 = 0x15_4C48;
pub const END: u32 = 0x15_4C44;
pub const QUEUE: u32 = 0x15_3C44;
/// 155415's matrices: the heading's (scaled by the view) and the flats'.
pub const HEADING: u32 = 0x15_4C61;
pub const MATRIX: u32 = 0x15_4C85;
/// The byte that turns the camera's heading off (64h), and the heading.
const NO_HEADING: u32 = 0x15_4C60;
const CAMERA_HEADING: u32 = 0xC_23B8;
const CAMERA: u32 = 0xC_23C4;
const VIEW_MATRIX: u32 = 0x13_6E00;
const LIGHTS: u32 = 0x13_6540;
const LIGHT_COUNT: u32 = 0x13_690D;

fn imul(a: u32, b: u32) -> (u32, u32) {
    let p = (a as i32 as i64).wrapping_mul(b as i32 as i64) as u64;
    (p as u32, (p >> 32) as u32)
}

/// `shld edx, eax, n` over a product: its bits from 32 - n up.
fn shld(a: u32, b: u32, n: u32) -> u32 {
    let (lo, hi) = imul(a, b);
    (hi << n) | (lo >> (32 - n))
}

/// 137725: the 3x3 matrix at `src` into `dst`, its first row times
/// [CEA78] and its second times [CEA80] (`shrd` 14: the product over
/// 4000h), the third copied.
pub fn scale_view(m: &mut Machine, src: u32, dst: u32) {
    for (row, by) in [(0, 0xC_EA78), (1, 0xC_EA80)] {
        let s = m.r32(by);
        for k in 0..3 {
            let o = 4 * (3 * row + k);
            let (lo, hi) = imul(m.r32(src.wrapping_add(o)), s);
            m.w32(dst.wrapping_add(o), (lo >> 14) | (hi << 18));
        }
    }
    for o in [0x18, 0x1C, 0x20] {
        m.w32(dst.wrapping_add(o), m.r32(src.wrapping_add(o)));
    }
}

/// 13758A: (x, y, z) through the 4.28 matrix at `mat`, row by row (each
/// product's bits 28.. summed).
pub fn rotate(m: &Machine, x: u32, y: u32, z: u32, mat: u32) -> (u32, u32, u32) {
    let e = |i: u32| m.r32(mat.wrapping_add(4 * i));
    let r0 = shld(x, e(0), 4).wrapping_add(shld(y, e(1), 4)).wrapping_add(shld(z, e(2), 4));
    let r1 = shld(x, e(3), 4).wrapping_add(shld(y, e(4), 4)).wrapping_add(shld(z, e(5), 4));
    let r2 = shld(z, e(8), 4).wrapping_add(shld(x, e(6), 4)).wrapping_add(shld(y, e(7), 4));
    (r0, r1, r2)
}

/// 155415: the flats' view set-up (see the module doc).
pub fn view(m: &mut Machine) {
    let yaw = if m.r8(NO_HEADING) == 0x64 { 0 } else { m.r32(CAMERA_HEADING) };
    heading_matrix(m, yaw, 0, 0, HEADING);
    scale_view(m, HEADING, HEADING);
    for (row, by) in [(0, 0xC_EA99), (1, 0xC_EA9D)] {
        let s = m.r32(by);
        for k in 0..3 {
            let o = 4 * (3 * row + k);
            m.w32(MATRIX + o, imul(m.r32(HEADING + o), s).1);
        }
    }
    for o in [0x18, 0x1C, 0x20] {
        m.w32(MATRIX + o, ((m.r32(HEADING + o) as i32) >> 1) as u32);
    }
    m.w32(0x15_5367, m.r32(0x14_2930));
    let eighths = |v: u32| ((v.wrapping_add(4) as i32) >> 3) as u32;
    let (a, d, b) = rotate(m, 0x4000_0000, 0, 0, MATRIX);
    m.w32(0x15_5110, a);
    m.w32(0x15_5120, eighths(d));
    m.w32(0x15_512A, eighths(b));
    let (a, d, b) = rotate(m, 0, 0x4000_0000, 0, MATRIX);
    m.w32(0x15_514C, a);
    m.w32(0x15_5163, eighths(d));
    m.w32(0x15_516D, eighths(b));
}

/// 136BD8: the lights into view space (see the module doc). None where
/// the original faults.
pub fn lights(m: &mut Machine) -> Option<()> {
    let n = m.r32(LIGHT_COUNT);
    let mut n = if (n as i32) > 0x20 { 0x20 } else { n };
    let mut esi = LIGHTS;
    while n != 0 {
        let rel = |m: &Machine, k: u32| m.r32(esi.wrapping_add(4 * k)).wrapping_sub(m.r32(CAMERA + 4 * k)) << 8;
        let (x, y, z) = (rel(m, 0), rel(m, 1), rel(m, 2));
        let (x, y, z) = poly::transform(m, x, y, z, VIEW_MATRIX);
        m.w32(esi, x);
        m.w32(esi.wrapping_add(4), y);
        m.w32(esi.wrapping_add(8), z);
        if m.faulted() {
            return None;
        }
        esi = esi.wrapping_add(0x1D);
        n = n.wrapping_sub(1);
    }
    Some(())
}

/// 12A814: if the queue is on, set up the view and the lights, sort the
/// queue and pass each entry to 154E20 until one sets the carry. The
/// carry (true: the frame refused); None where the original faults.
pub fn queue(m: &mut Machine, h: &mut impl FlatHooks) -> Option<bool> {
    if m.r32(ON) == 0 {
        return Some(false);
    }
    view(m);
    lights(m)?;
    let last = m.r32(END).wrapping_sub(QUEUE).wrapping_sub(8);
    poly::sort(m, QUEUE, 0, last)?;
    let mut ecx = last >> 3;
    let mut eax = QUEUE;
    loop {
        let flat = m.r32(eax.wrapping_add(4));
        if m.faulted() {
            return None;
        }
        let stop = h.flat(m, eax, flat);
        if m.faulted() {
            return None;
        }
        if stop {
            return Some(true);
        }
        eax = eax.wrapping_add(8);
        ecx = ecx.wrapping_sub(1);
        if (ecx as i32) < 0 {
            return Some(false);
        }
    }
}
