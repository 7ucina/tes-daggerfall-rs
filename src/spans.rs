//! XnGine's polygon-to-spans step: the edge walker 15B9A0 and the S-buffer
//! insert 158D04 (src/render.rs has the rest of the span back end).
//!
//! A polygon reaches the walker as a list of vertex pointers (16-byte
//! vertices: +0 x in 1/32 pixel, +4 row, +8 depth) with EBP pointing at the
//! top vertex's entry and [15B984] the number of edges. The left edge is
//! walked forward through the list, the right edge backward; per row the
//! span between them (x >> 5 of each edge's 16.16 position, so bits 21 up)
//! goes into the row's list through 158D04 with the depth at its start.
//! The walker keeps its edges' steps in its own instructions' immediates
//! (15B9C4 and 15BA68 the two list pointers, 15BA3C/15BA42 the x steps,
//! 15BA48 the depth step), so they are memory here as there.
//!
//! The insert walks the row's spans (span +0 next, +4 end x, +6 start x,
//! +8 depth at the start, +0Ch surface; a surface's depth gradient per
//! pixel at +5Ch, the new polygon's in [15B980]) and, against each span
//! the new one overlaps, keeps whichever is nearer: the old span trimmed
//! at either end, the new one cut where the old one is nearer, or the old
//! one split around a nearer new one (two pool spans). New spans come from
//! the pool at [CEA60] (the reset puts it after the row heads) and take
//! the surface at [CEA64] - the polygon's, allocated after the walk.
//! Spans past the row's width would meet the sentinel (start x = the width)
//! and go round it for ever: the clipper keeps them inside. A row above
//! the heads (a negative row) takes the sentinel itself for its head; an
//! insert there rewrites the sentinel's next and the lists become cycles
//! the original goes round for ever: the port stops after 100000h visits
//! (`Machine::bound_stop`; such lines compare the result only).
//!
//! Both are register-level transliterations: each label of the original
//! is a state, each compare its signed or 16-bit form, so the trims and
//! splits come out in the original's order and arithmetic.

use crate::machine::Machine;
use crate::render::HEADS;

/// The reciprocal tables the walker steps with: 0FFFFh / n (x steps,
/// 16-bit) and 0FFFFFFFFh / n (the depth step's 32-bit multiplier), n
/// from 0 (as 1) to 3FEh, the last entry 0 - as XnGine's init 4FDB8
/// builds them.
pub const RECIP16: u32 = 0x14_7980;
pub const RECIP32: u32 = 0x14_8980;
/// The new polygon's depth gradient and the edges left to walk (a byte).
pub const GRAD: u32 = 0x15_B980;
pub const EDGES: u32 = 0x15_B984;
/// The span pool's next free span and the surface new spans take.
pub const POOL: u32 = 0xC_EA60;
pub const SURFACE: u32 = 0xC_EA64;
/// The walker's patched immediates: the left and right list pointers,
/// the left and right x steps, the depth step.
pub const LEFT: u32 = 0x15_B9C4;
pub const RIGHT: u32 = 0x15_BA68;
pub const LEFT_STEP: u32 = 0x15_BA3C;
pub const RIGHT_STEP: u32 = 0x15_BA42;
pub const DEPTH_STEP: u32 = 0x15_BA48;

/// 158420's projected vertices (x at +0, row at +4, depth at +8 from
/// each vertex's offset), the ring it copies a polygon's into (16 bytes
/// each), and the static table of vertex-pointer lists by vertex count
/// (each the ring's pointers three times round).
pub const PROJECTED: u32 = 0xD_1AC0;
pub const RING: u32 = 0x15_8EA0;
pub const LISTS: u32 = 0x15_9294;

/// Write the two reciprocal tables (part of 4FDB8, XnGine's init).
pub fn reciprocals(m: &mut Machine) {
    for i in 0..0x400u32 {
        let (a, b) = if i == 0x3FF { (0, 0) } else { (0xFFFF / i.max(1), 0xFFFF_FFFF / i.max(1)) };
        m.w32(RECIP16 + 4 * i, a);
        m.w32(RECIP32 + 4 * i, b);
    }
}

/// 158420 for a polygon whose vertices are already projected (EBX's
/// high byte 0; the other branch projects and clips them, 158678, not
/// ported): the polygon record at `poly` (byte +0 the vertex count, then
/// from +8 one vertex offset every 8 bytes) is copied into the ring, the
/// topmost vertex found (the last of equal rows), [15B984] set to the
/// count and the walker run from it. EAX: the pool's start before less
/// after (minus 10h a span). None where the original faults.
pub fn polygon(m: &mut Machine, poly: u32) -> Option<u32> {
    let n = m.r8(poly) as u32;
    let mut esi = poly.wrapping_add(8);
    m.w8(EDGES, n as u8);
    let copy = |m: &mut Machine, v: u32, at: u32| -> u32 {
        let x = m.r32(v.wrapping_add(PROJECTED));
        m.w32(at, x);
        let z = m.r32(v.wrapping_add(PROJECTED + 8));
        m.w32(at.wrapping_add(8), z);
        let y = m.r32(v.wrapping_add(PROJECTED + 4));
        m.w32(at.wrapping_add(4), y);
        y
    };
    let v = m.r32(esi);
    let mut eax = copy(m, v, RING);
    let mut at = RING;
    let mut ecx = n.wrapping_add(0x3FF);
    let mut edx: u32 = 0;
    loop {
        if m.faulted() {
            return None;
        }
        esi = esi.wrapping_add(8);
        at = at.wrapping_add(0x10);
        let v = m.r32(esi);
        let y = copy(m, v, at);
        if y as i32 <= eax as i32 {
            eax = y;
            edx = (edx & !0xFF) | ((ecx >> 8) & 0xFF);
        }
        let ch = ((ecx >> 8) as u8).wrapping_add(4) as u32;
        let cl = (ecx as u8).wrapping_sub(1) as u32;
        ecx = (ecx & 0xFFFF_0000) | (ch << 8) | cl;
        if cl == 0 {
            break;
        }
    }
    ecx >>= 10;
    let list = edx.wrapping_add(m.r32(ecx.wrapping_mul(4).wrapping_add(LISTS)));
    let old = m.r32(POOL);
    if m.faulted() {
        return None;
    }
    walk(m, eax, list)?;
    Some(old.wrapping_sub(m.r32(POOL)))
}

fn lt(a: u32, b: u32) -> bool {
    (a as i32) < (b as i32)
}

fn le16(a: u32, b: u32) -> bool {
    (a as u16 as i16) <= (b as u16 as i16)
}

/// 15B9A0: walk the polygon whose top vertex's list entry is at `list`
/// from row `top`. None where the original faults.
pub fn walk(m: &mut Machine, top: u32, list: u32) -> Option<()> {
    #[derive(Clone, Copy)]
    enum L {
        NextLeft,
        Row,
        Check,
        NextRight,
    }
    m.w32(LEFT, list);
    m.w32(RIGHT, list);
    let mut esi = top.wrapping_add(top).wrapping_mul(8).wrapping_add(HEADS);
    let mut edi: u32 = 0;
    let (mut ebp, mut ebx, mut ecx) = (0u32, 0u32, 0u32);
    let mut l = L::NextLeft;
    loop {
        if m.faulted() {
            return None;
        }
        match l {
            L::NextLeft => {
                // 15B9B7
                let c = m.r8(EDGES).wrapping_sub(1);
                m.w8(EDGES, c);
                if c & 0x80 != 0 {
                    return Some(());
                }
                let p = m.r32(LEFT);
                m.w32(LEFT, p.wrapping_add(4));
                let next = m.r32(p.wrapping_add(4));
                let this = m.r32(p);
                let y1 = m.r16(next.wrapping_add(4)) as u32;
                let y0 = m.r16(this.wrapping_add(4)) as u32;
                edi = (edi & 0xFFFF_0000) | (y1.wrapping_sub(y0) & 0xFFFF);
                if m.faulted() {
                    return None;
                }
                if le16(y1, y0) {
                    continue;
                }
                let saved = edi;
                let mut edx = m.r32(next);
                let mut eax = m.r32(next.wrapping_add(8));
                let n = edi & 0xFFFF;
                ecx = m.r32(this.wrapping_add(8));
                ebp = m.r32(this);
                eax = eax.wrapping_sub(ecx);
                edx = edx.wrapping_sub(ebp);
                edx = edx.wrapping_mul(m.r32(n.wrapping_mul(4).wrapping_add(RECIP16)));
                ebp <<= 16;
                m.w32(LEFT_STEP, edx);
                let r = m.r32(n.wrapping_mul(4).wrapping_add(RECIP32));
                let p = (eax as i32 as i64).wrapping_mul(r as i32 as i64);
                m.w32(DEPTH_STEP, (p >> 32) as u32);
                edi = saved;
                l = L::Check;
            }
            L::Row => {
                // 15BA18
                let (x1, x0) = (ebx >> 21, ebp >> 21);
                if !(x1 as i32 <= x0 as i32) {
                    insert(m, esi, x0, x1, ecx);
                    if m.faulted() {
                        return None;
                    }
                }
                esi = esi.wrapping_add(0x10);
                edi = edi.wrapping_sub(0x10001);
                ebp = ebp.wrapping_add(m.r32(LEFT_STEP));
                ebx = ebx.wrapping_add(m.r32(RIGHT_STEP));
                ecx = ecx.wrapping_add(m.r32(DEPTH_STEP));
                l = if edi & 0xFFFF == 0 { L::NextLeft } else { L::Check };
            }
            L::Check => {
                // 15BA55
                l = if edi & 0xFFFF_0000 != 0 { L::Row } else { L::NextRight };
            }
            L::NextRight => {
                // 15BA5F
                let c = m.r8(EDGES).wrapping_sub(1);
                m.w8(EDGES, c);
                if c & 0x80 != 0 {
                    return Some(());
                }
                let p = m.r32(RIGHT);
                m.w32(RIGHT, p.wrapping_sub(4));
                let next = m.r32(p.wrapping_sub(4));
                let this = m.r32(p);
                let y1 = m.r32(next.wrapping_add(4));
                let y0 = m.r32(this.wrapping_add(4));
                if m.faulted() {
                    return None;
                }
                if !lt(y0, y1) {
                    continue;
                }
                let n = y1.wrapping_sub(y0);
                let dx = m.r32(next).wrapping_sub(m.r32(this));
                let step = dx.wrapping_mul(m.r32(n.wrapping_mul(4).wrapping_add(RECIP16)));
                m.w32(RIGHT_STEP, step);
                ebx = m.r32(this) << 16;
                edi |= n << 16;
                l = L::Row;
            }
        }
    }
}

/// 158D04: the span start..end (x, as EBP/EBX) at depth `ecx` into the
/// row whose head is at `head`.
fn insert(m: &mut Machine, head: u32, start: u32, end: u32, depth: u32) {
    #[derive(Clone, Copy)]
    enum L {
        Trim,
        Next,
        Skip,
        Ahead,
        Equal,
        Behind,
        CutEnd,
        Insert,
        Same,
        Split,
        Within,
        Cut,
    }
    let (mut esi, mut ebp, mut ebx, mut ecx) = (head, start, end, depth);
    let (mut edi, mut eax, mut edx) = (0u32, 0u32, 0u32);
    let mut l = L::Next;
    let mut visits = 0u32;
    loop {
        if m.faulted() {
            return;
        }
        // a row list made into a cycle (a row above the heads takes the
        // sentinel for its head and an insert rewrites the sentinel's
        // next): the original goes round for ever - a modelled stop, the
        // line compares the result only
        visits += 1;
        if visits > 0x10_0000 {
            m.bound_stop();
            return;
        }
        match l {
            L::Trim => {
                // 158D00: the old span ends where the new one starts
                m.w16(esi.wrapping_add(4), ebp as u16);
                l = L::Next;
            }
            L::Next => {
                edi = esi;
                l = L::Skip;
            }
            L::Skip => {
                // 158D06
                esi = m.r32(esi);
                edx = m.r32(esi.wrapping_add(4));
                if m.faulted() {
                    return;
                }
                if le16(edx, ebp) {
                    l = L::Next;
                    continue;
                }
                edx >>= 16;
                if ebx as i32 <= edx as i32 {
                    l = L::Insert;
                    continue;
                }
                eax = m.r32(esi.wrapping_add(0xC));
                if (ebx as u16 as i16) < (m.r16(esi.wrapping_add(4)) as i16) {
                    l = L::Within;
                    continue;
                }
                let a = edx;
                edx = edx.wrapping_sub(ebp);
                if a == ebp {
                    l = L::Equal;
                    continue;
                }
                if !lt(a, ebp) {
                    l = L::Behind;
                    continue;
                }
                // 158D2E: the old span starts first
                edx = edx.wrapping_neg().wrapping_mul(m.r32(eax.wrapping_add(0x5C))).wrapping_add(m.r32(esi.wrapping_add(8)));
                let a = edx;
                edx = edx.wrapping_sub(ecx);
                if lt(a, ecx) {
                    l = L::Trim;
                    continue;
                }
                l = L::Ahead;
            }
            L::Ahead => {
                // 158D3B: the old span is nearer here; the new one goes on
                // from its end, or is wholly hidden
                eax = (eax & 0xFFFF_0000) | m.r16(esi.wrapping_add(4)) as u32;
                if le16(ebx, eax) {
                    return;
                }
                eax &= 0xFFFF;
                eax = eax.wrapping_sub(ebp);
                ebp = ebp.wrapping_add(eax);
                eax = eax.wrapping_mul(m.r32(GRAD));
                ecx = ecx.wrapping_add(eax);
                l = L::Next;
            }
            L::Equal => {
                // 158D5C: both start at the same x
                let s = m.r32(esi.wrapping_add(8));
                if lt(s, ecx) {
                    l = L::Skip;
                } else if s != ecx {
                    l = L::Ahead;
                } else {
                    let a = m.r32(eax.wrapping_add(0x5C));
                    let g = m.r32(GRAD);
                    edx = a.wrapping_sub(g);
                    l = if a as i32 <= g as i32 { L::Skip } else { L::Ahead };
                }
            }
            L::Behind => {
                // 158D70: the new span starts first
                edx = edx.wrapping_mul(m.r32(GRAD)).wrapping_add(ecx);
                let s = m.r32(esi.wrapping_add(8));
                let a = edx;
                edx = edx.wrapping_sub(s);
                if !lt(a, s) {
                    l = L::Skip;
                    continue;
                }
                l = L::CutEnd;
            }
            L::CutEnd => {
                // 158D7E: the new span's part before the old one, then on
                // from the old one's end
                eax = m.r32(POOL);
                edx = m.r32(SURFACE);
                m.w32(POOL, eax.wrapping_add(0x10));
                m.w32(eax.wrapping_add(0xC), edx);
                m.w16(eax.wrapping_add(6), ebp as u16);
                edx = (edx & 0xFFFF_0000) | m.r16(esi.wrapping_add(6)) as u32;
                m.w32(eax.wrapping_add(8), ecx);
                m.w16(eax.wrapping_add(4), edx as u16);
                m.w32(edi, eax);
                edx = m.r16(esi.wrapping_add(4)) as u32;
                m.w32(eax, esi);
                if ebx as i32 <= edx as i32 {
                    return;
                }
                edx = edx.wrapping_sub(ebp);
                ebp = ebp.wrapping_add(edx);
                edx = edx.wrapping_mul(m.r32(GRAD));
                ecx = ecx.wrapping_add(edx);
                l = L::Next;
            }
            L::Insert => {
                // 158DC4: the new span before the old one
                eax = m.r32(POOL);
                m.w32(POOL, eax.wrapping_add(0x10));
                ebp <<= 16;
                m.w32(edi, eax);
                m.w32(eax, esi);
                ebp |= ebx;
                edi = m.r32(SURFACE);
                m.w32(eax.wrapping_add(4), ebp);
                m.w32(eax.wrapping_add(8), ecx);
                m.w32(eax.wrapping_add(0xC), edi);
                return;
            }
            L::Same => {
                // 158DEC: the new span within the old, both starting at once
                let s = m.r32(esi.wrapping_add(8));
                if lt(ecx, s) {
                    return;
                }
                if ecx != s {
                    l = L::Cut;
                    continue;
                }
                let g = m.r32(GRAD);
                let a = m.r32(eax.wrapping_add(0x5C));
                edx = g.wrapping_sub(a);
                if g as i32 > a as i32 {
                    l = L::Cut;
                    continue;
                }
                return;
            }
            L::Split => {
                // 158E04: the new span inside the old one
                edx = edx
                    .wrapping_neg()
                    .wrapping_mul(m.r32(eax.wrapping_add(0x5C)))
                    .wrapping_add(m.r32(esi.wrapping_add(8)));
                let a = edx;
                if !lt(a, ecx) {
                    return;
                }
                // 158E11: the old span's copy after the new one
                let mut d = m.r32(POOL);
                m.w32(POOL, d.wrapping_add(0x20));
                m.w32(d.wrapping_add(0x18), ecx);
                for _ in 0..4 {
                    let v = m.r32(esi);
                    if m.faulted() {
                        return;
                    }
                    m.w32(d, v);
                    if m.faulted() {
                        return;
                    }
                    esi = esi.wrapping_add(4);
                    d = d.wrapping_add(4);
                }
                edx = m.r32(SURFACE);
                m.w16(d.wrapping_add(6), ebp as u16);
                m.w16(d.wrapping_add(4), ebx as u16);
                m.w32(d.wrapping_add(0xC), edx);
                m.w16(esi.wrapping_sub(0xC), ebp as u16);
                m.w32(esi.wrapping_sub(0x10), d);
                edx = d.wrapping_sub(0x10);
                m.w16(d.wrapping_sub(0xA), ebx as u16);
                m.w32(d, edx);
                let bx = (ebx as u16).wrapping_sub(m.r16(esi.wrapping_sub(0xA)));
                ebx = (ebx & 0xFFFF_0000) | bx as u32;
                ebx = ebx.wrapping_mul(m.r32(eax.wrapping_add(0x5C)));
                let at = d.wrapping_sub(8);
                let v = m.r32(at).wrapping_add(ebx);
                m.w32(at, v);
                return;
            }
            L::Within => {
                // 158E58: the new span ends inside the old one
                let a = edx;
                edx = edx.wrapping_sub(ebp);
                if a == ebp {
                    l = L::Same;
                    continue;
                }
                if lt(a, ebp) {
                    l = L::Split;
                    continue;
                }
                edx = edx.wrapping_mul(m.r32(GRAD)).wrapping_add(ecx);
                let s = m.r32(esi.wrapping_add(8));
                let a = edx;
                edx = edx.wrapping_sub(s);
                if lt(a, s) {
                    ebx = (ebx & 0xFFFF_0000) | m.r16(esi.wrapping_add(6)) as u32;
                    l = L::Insert;
                    continue;
                }
                l = L::Cut;
            }
            L::Cut => {
                // 158E70: the old span starts where the new one ends
                edx = m.r16(esi.wrapping_add(6)) as u32;
                m.w16(esi.wrapping_add(6), ebx as u16);
                edx = edx.wrapping_sub(ebx);
                edx = edx.wrapping_mul(m.r32(eax.wrapping_add(0x5C)));
                let v = m.r32(esi.wrapping_add(8)).wrapping_sub(edx);
                m.w32(esi.wrapping_add(8), v);
                l = L::Insert;
            }
        }
    }
}
