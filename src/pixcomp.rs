//! XnGine's per-texture pixel routines: 15C274, called by the texture
//! loader (135FA5) for each texture it sets up, makes a routine that
//! draws 16 texels of that texture through a light, and the lit textured
//! drawer (156A80, rendertex.rs) calls it through the surface's +44h (the
//! texture record's +0Ah).
//!
//! The routine is a copy of the template at 15C300 (1A2h bytes: eight
//! 34h-byte entries of two pixels, then a `ret`) with every pixel's
//! coordinate mask and texture address patched in as immediates. Copies
//! go to a pool ([15C150], 300h slots); [15C158] counts them.
//!
//! A pixel (EAX = EBX the coordinate, ECX its step, ESI the light, EBP
//! the light's step per pair, EDI the destination less one): EAX byte-
//! swapped with its second byte replaced by EBX's (`bswap eax; mov ah,
//! bh`), masked, the texel read from the texture address plus that; the
//! light (a shade table's address) picks the colour - its low byte
//! replaced by the texel; EBX stepped. The first pixel of each pair takes
//! the light (EDX = ESI) and steps it; the second uses the same light.
//! The drawer stops a partial run by patching a `ret` (C3h) over the
//! first byte of the pixel after the last, so the port runs the routine
//! from memory: each pixel's immediates are read from its code, and a C3h
//! at a pixel's start ends the call.

use crate::machine::Machine;

/// The template.
pub const TEMPLATE: u32 = 0x15_C300;
/// A routine's size.
pub const SIZE: u32 = 0x1A2;
/// The pool's base, and the count of routines made.
pub const POOL: u32 = 0x15_C150;
pub const COUNT: u32 = 0x15_C158;
/// The frame-refused flag (set when the pool is full).
pub const REFUSE: u32 = 0x13_2F58;

/// Where pixel `k` (0..16) of a routine starts: two per 34h-byte entry,
/// the second 1Ch into it.
pub fn pixel_start(routine: u32, k: u32) -> u32 {
    routine.wrapping_add(0x34 * (k / 2)).wrapping_add(if k % 2 == 0 { 0 } else { 0x1C })
}

/// 15C274(EAX the texture's slot, EDX the coordinate mask): make the
/// texture's pixel routine; EAX its address, or 0 with the frame refused
/// when the pool is full (the count still goes up). The slot's +2 is the
/// texture record; the texture's bytes are at the record plus its +0Eh.
pub fn compile(m: &mut Machine, slot: u32, mask: u32) -> u32 {
    let n = m.r32(COUNT);
    let mut dst = n.wrapping_mul(SIZE);
    m.w32(COUNT, n.wrapping_add(1));
    if n.wrapping_add(1) >= 0x300 {
        m.w8(REFUSE, 1);
        return 0;
    }
    dst = dst.wrapping_add(m.r32(POOL));
    let rec = m.r32(slot.wrapping_add(2));
    let tex = rec.wrapping_add(m.r32(rec.wrapping_add(0xE)));
    for i in 0..8 {
        let b = TEMPLATE + 0x34 * i;
        m.w32(b + 0xF, tex);
        m.w32(b + 7, mask);
        m.w32(b + 0x29, tex);
        m.w32(b + 0x21, mask);
        if m.faulted() {
            return dst;
        }
    }
    for i in 0..SIZE {
        let v = m.r8(TEMPLATE + i);
        m.w8(dst.wrapping_add(i), v);
        if m.faulted() {
            break;
        }
    }
    dst
}

/// Run a pixel routine from memory: up to 16 pixels, ending at a `ret`
/// patched over a pixel's first byte. Arguments as the drawer passes them
/// (EBX the coordinate - EAX the same - ECX its step, ESI the light, EBP
/// the light's step per pair, EDI the destination less one).
pub fn run(m: &mut Machine, routine: u32, coord: u32, step: u32, light: u32, lstep: u32, dst: u32) {
    let mut st = Regs { eax: coord, ebx: coord, esi: light, edx: 0 };
    let mut k = 0;
    // the drawer's hot path: memory indexed directly while every access
    // lies inside it and nothing is latched; the first pixel that would
    // touch memory past the top (or any pixel once a fault is latched)
    // goes on through the checked accessors, which fault as the original
    if !m.faulted() && m.direct(dst.wrapping_add(1), 16) {
        let mem = &mut m.mem[..];
        while k < 16 {
            let at = pixel_start(routine, k) as usize;
            if at + 0x13 > mem.len() {
                break;
            }
            if mem[at] == 0xC3 {
                return;
            }
            let even = k % 2 == 0;
            let (mask_at, tex_at) = if even { (7, 0xF) } else { (5, 0xD) };
            let word = |o: usize| u32::from_le_bytes(mem[o..o + 4].try_into().unwrap());
            let (mask, tex) = (word(at + mask_at), word(at + tex_at));
            let eax = ((st.eax.swap_bytes() & 0xFFFF_00FF) | (st.ebx & 0xFF00)) & mask;
            let edx = if even { st.esi } else { st.edx };
            let Some(&texel) = mem.get(eax.wrapping_add(tex) as usize) else { break };
            let edx = (edx & 0xFFFF_FF00) | texel as u32;
            let Some(&colour) = mem.get(edx as usize) else { break };
            let to = dst.wrapping_add(k + 1) as usize;
            if to >= mem.len() {
                break;
            }
            mem[to] = colour;
            st.ebx = st.ebx.wrapping_add(step);
            st.eax = st.ebx;
            st.edx = (edx & 0xFFFF_FF00) | colour as u32;
            if even {
                st.esi = st.esi.wrapping_add(lstep);
            }
            k += 1;
        }
    }
    run_checked(m, routine, k, st, step, lstep, dst);
}

/// The routine's registers between pixels.
#[derive(Clone, Copy)]
struct Regs {
    eax: u32,
    ebx: u32,
    esi: u32,
    edx: u32,
}

/// `run` from pixel `k` on through the checked accessors.
fn run_checked(m: &mut Machine, routine: u32, k: u32, st: Regs, step: u32, lstep: u32, dst: u32) {
    let Regs { mut eax, mut ebx, mut esi, mut edx } = st;
    for k in k..16u32 {
        let at = pixel_start(routine, k);
        if m.r8(at) == 0xC3 {
            return;
        }
        let even = k % 2 == 0;
        let (mask_at, tex_at) = if even { (7, 0xF) } else { (5, 0xD) };
        let mask = m.r32(at.wrapping_add(mask_at));
        let tex = m.r32(at.wrapping_add(tex_at));
        if m.faulted() {
            return;
        }
        eax = (eax.swap_bytes() & 0xFFFF_00FF) | (ebx & 0xFF00);
        if even {
            edx = esi;
        }
        eax &= mask;
        ebx = ebx.wrapping_add(step);
        edx = (edx & 0xFFFF_FF00) | m.r8(eax.wrapping_add(tex)) as u32;
        if even {
            esi = esi.wrapping_add(lstep);
        }
        edx = (edx & 0xFFFF_FF00) | m.r8(edx) as u32;
        eax = ebx;
        if m.faulted() {
            return;
        }
        m.w8(dst.wrapping_add(k + 1), edx as u8);
        if m.faulted() {
            return;
        }
    }
}
