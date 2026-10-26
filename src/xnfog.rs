//! XnGine's fog pass 150040: the routine the span loop calls through
//! [CEA58] after each span once 50C23 (fog.rs) turns the fog on. It runs
//! on the span loop's registers as 12A93C..12A940 leave them: ESI the
//! span, EDI where it was drawn (the row plus its start x), EBP its count,
//! EBX its surface.
//!
//! From the span's depth (+8) and the surface's depth step (+60h, per
//! pixel +5Ch) it works out the fog's run over the span - where it starts
//! (pixels before the fog's start depth skipped, or the run cut short
//! where the depth passes it) and the fog's index at each end, as
//! reciprocals of the depths clamped to [14CC18] - then runs that many
//! entries of the unrolled loop 14D320, each pixel looked up through the
//! fog's colour page (the index's high bytes, the pixel the low one):
//! `ret` (C3h) is patched over the entry past the last (its offset from
//! the table 14CC1C by the count), the loop called, the entry's first
//! byte (8Bh) put back. A surface of no depth step fogs the whole span at
//! one level, unless its depth is already past the start.
//!
//! The fog's distances are immediates 50C23 patches into this routine
//! (150056, 150071, 15009B, 1500BC, 1500D7, 1500DF, 1500FA, 150103,
//! 15010A, 15011C - and the `sub edi` at 150048): read from there, as the
//! original reads them. The unrolled loop is read as code: each entry
//! `mov eax,ecx; mov al,[edi+d]; add ecx,edx; mov al,[eax];
//! mov [edi+d'],al`, its two displacements from its bytes; anything else
//! where an entry should be (the count off the table's end) is beyond the
//! port (`Machine::bound_stop`). A divide the game's handler resumes (a
//! zero or overflowing `div`) gives 0, as `random::div0` documents.

use crate::machine::Machine;

/// The routine, as [CEA58] names it.
pub const FOG_SPAN: u32 = 0x15_0040;
/// The least depth the reciprocals take.
const NEAR: u32 = 0x14_CC18;
/// Reciprocals by count (dword), and the loop's entry offsets (word).
const RECIP: u32 = 0x14_8980;
const OFFSETS: u32 = 0x14_CC1C;
/// The unrolled loop and its entries' length.
const LOOP: u32 = 0x14_D320;
const ENTRY: u32 = 0x12;

/// `xor eax,eax; mov edx,hi; div d`: the quotient, 0 where the handler
/// resumes the fault.
fn div(hi: u32, d: u32) -> u32 {
    if d == 0 {
        return 0;
    }
    u32::try_from(((hi as u64) << 32) / d as u64).unwrap_or(0)
}

/// The high dword of a signed 32x32 multiply.
fn imul_hi(a: u32, b: u32) -> u32 {
    ((a as i32 as i64 * b as i32 as i64) >> 32) as u32
}

/// `jle` after an add or sub: the result zero or its sign against the
/// overflow.
fn le(r: i32, overflow: bool) -> bool {
    r == 0 || (r < 0) != overflow
}

/// 150040 on the span `sp` drawn at `dst` (`count` pixels) of surface
/// `surf`.
pub fn span(m: &mut Machine, sp: u32, dst: u32, count: u32, surf: u32) {
    let mut ecx = m.r32(sp.wrapping_add(8));
    let eax = m.r32(surf.wrapping_add(0x60));
    let edi = dst.wrapping_sub(m.r32(0x15_0048));
    let mut ebp = count;
    if m.faulted() {
        return;
    }
    if eax == 0 {
        // 1500F8: one level over the whole span, unless already past
        if ecx as i32 >= m.r32(0x15_00FA) as i32 {
            return;
        }
        let q = div(m.r32(0x15_0103), ecx);
        let level = q.wrapping_sub(m.r32(0x15_010A)).wrapping_neg();
        let off = m.r16(ebp.wrapping_mul(2).wrapping_add(OFFSETS)) as u32;
        let ecx = level.wrapping_add(m.r32(0x15_011C));
        if !m.faulted() {
            run(m, off, ecx, 0, edi);
        }
        return;
    }
    let mut edi = edi;
    let (r, of) = (ecx as i32).overflowing_sub(m.r32(0x15_0056) as i32);
    if le(r, of) {
        // 150077: nearer than the start: the run cut where the depth
        // passes it
        let edx = r as u32;
        ecx = m.r32(sp.wrapping_add(8));
        if eax as i32 > 0 {
            let edx = imul_hi(eax, edx).wrapping_neg();
            if ebp as i32 > edx as i32 {
                ebp = edx;
            }
        }
    } else {
        // past the start: the pixels before it skipped
        if eax as i32 >= 0 {
            return;
        }
        let edx = imul_hi(eax, r as u32);
        let (s, of) = (ebp as i32).overflowing_add(edx as i32);
        ebp = s as u32;
        if le(s, of) {
            return;
        }
        edi = edi.wrapping_sub(edx);
        ecx = m.r32(0x15_0071);
    }
    // 15008A: the two ends' reciprocals
    let near = m.r32(NEAR);
    if (ecx as i32) < near as i32 {
        ecx = near;
    }
    let first = div(m.r32(0x15_009B), ecx);
    let mut ebx = m.r32(surf.wrapping_add(0x5C)).wrapping_mul(ebp).wrapping_add(ecx);
    let near = m.r32(NEAR);
    if (ebx as i32) < near as i32 {
        ebx = near;
    }
    let last = div(m.r32(0x15_00BC), ebx);
    let step = imul_hi(last.wrapping_sub(first), m.r32(ebp.wrapping_mul(4).wrapping_add(RECIP))).wrapping_neg();
    let off = m.r16(ebp.wrapping_mul(2).wrapping_add(OFFSETS)) as u32;
    let ecx = first.wrapping_sub(m.r32(0x15_00D7)).wrapping_neg().wrapping_add(m.r32(0x15_00DF));
    if !m.faulted() {
        run(m, off, ecx, step, edi);
    }
}

/// 14D320 with `ret` patched at `off`: each entry a pixel through the fog
/// page (ECX the index, EDX its step, EDI the base); the 8Bh put back
/// after (not where the loop faults).
fn run(m: &mut Machine, off: u32, mut ecx: u32, edx: u32, edi: u32) {
    let at = LOOP.wrapping_add(off);
    m.w8(at, 0xC3);
    if m.faulted() {
        return;
    }
    let mut p = LOOP;
    while m.r8(p) != 0xC3 {
        let entry = m.r16(p) == 0xC18B
            && m.r16(p + 2) == 0x878A
            && m.r16(p + 8) == 0xCA03
            && m.r16(p + 0xA) == 0x008A
            && m.r16(p + 0xC) == 0x8788;
        if !entry {
            m.bound_stop();
            return;
        }
        let px = m.r8(edi.wrapping_add(m.r32(p + 4)));
        let eax = (ecx & !0xFF) | px as u32;
        ecx = ecx.wrapping_add(edx);
        let v = m.r8(eax);
        m.w8(edi.wrapping_add(m.r32(p + 0xE)), v);
        if m.faulted() {
            return;
        }
        p += ENTRY;
    }
    m.w8(at, 0x8B);
}
