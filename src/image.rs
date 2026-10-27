//! XnGine's picture drawing beyond the screen's plain copies (screen.rs):
//! the scaled sprite C0700, the mirrored RLE frame CDB7A, the block copy
//! CE31C - and the game's fit-into-a-box 7D19B.
//!
//! The game's image files need no decoder of their own: IMG, CIF and RCI
//! files are read whole by 6CB53 (disk::load_file) and used in place - an
//! IMG is a 12-byte header (x, y, width, height words, then two more) and
//! its pixels, or a bare 64000-byte screen; a CIF/RCI is such records one
//! after the other (each record's +0Ah word its pixels' size). Only the
//! casting pictures (FIRE/FRST/MJIC/POIS/SHOK00C6.CIF) are run-length
//! coded: CDB7A draws them. Pictures in the texture archives (135D00's
//! records) may be row-coded: C0700 unpacks them (C0A36, C8017) into the
//! work buffer [195C44] (rows 100h apart) before it scales them.
//!
//! C0700 compiles a row: C094A writes x86 code into the buffer at
//! [147954] (for each source column `mov al,[esi+column]; or al,al; je;
//! cmp al,FFh; je; [xlat]; mov [edi+x],al / mov ah,al; mov [edi+x],ax...`)
//! and the row loop calls it once for each screen row, the source row in
//! ESI, the screen row in EDI and the shade table [195B80] in EBX. The
//! code is written to memory as the original writes it and run from
//! memory by an interpreter of exactly those instruction forms. Each
//! column's two `je` skip to the column's end with an 8-bit displacement:
//! a column whose code is longer (a source column scaled to more than
//! about 34 screen pixels) gets a displacement of 80h or more - a jump
//! backwards into the code: not modelled (None, a 'garbage' line). So is a
//! division the divide-error handler steps over: C0700's divisions are
//! 16-bit (66h-prefixed), and the handler, counting the bytes from the
//! ModR/M byte, resumes inside the instruction.

use crate::machine::Machine;
use crate::random::div0;

/// The screen and its rows (screen.rs), the clip rectangle's words.
const SCREEN: u32 = crate::screen::SCREEN;
const ROWS: u32 = crate::screen::ROWS;
const CLIP: u32 = crate::screen::CLIP;
/// C0700's code buffer (a pointer) and the work buffer (unpacked rows).
pub const CODE: u32 = 0x14_7954;
pub const WORK: u32 = 0x19_5C44;
/// The shade table the compiled code's `xlat` reads (a pointer).
pub const SHADE: u32 = 0x19_5B80;

/// C0700's state, in its own code object.
const FLAGS: u32 = 0xC_0600;
const X: u32 = 0xC_0602;
const Y: u32 = 0xC_0604;
const SW: u32 = 0xC_0606;
const SH: u32 = 0xC_0608;
const W: u32 = 0xC_060A;
const H: u32 = 0xC_060C;
const DATA: u32 = 0xC_060E;
const HI: u32 = 0xC_0612;
const VI: u32 = 0xC_0613;
const HF: u32 = 0xC_0614;
const VF: u32 = 0xC_0616;
const CUT_X: u32 = 0xC_0618;
const CUT_Y: u32 = 0xC_061A;
const OFF: u32 = 0xC_061C;
/// The row loop's patched immediates: the screen's end, the source
/// stride, the vertical step.
const END_AT: u32 = 0xC_08AD;
const STRIDE_AT: u32 = 0xC_08B9;
const STEP_AT: u32 = 0xC_08BE;

/// Segments CDB7A and C8017 decode in one call before the port gives up
/// (a row whose count misses 0 runs on through memory; harness/bound.py
/// count stops the original at the same visit).
pub const SEGMENTS: u32 = 100_000;
/// Instructions one run of the compiled row may take (it has no loops of
/// its own; only a `je` backwards could make one - not modelled).
const STEPS: u32 = 200_000;

/// 16-bit `idiv` of DX:AX by `d`: None where it faults (zero, or a
/// quotient past 16 bits) - the handler then resumes inside C0700's
/// prefixed instruction (garbage).
fn idiv16(n: i32, d: u16) -> Option<(u16, u16)> {
    let d = d as i16 as i32;
    if d == 0 {
        return None;
    }
    let q = n / d;
    if !(-0x8000..0x8000).contains(&q) {
        return None;
    }
    Some((q as u16, (n % d) as u16))
}

/// `a - b <= 0` as `jle` after a 16-bit `sub` reads it.
fn le16(a: u16, b: u16) -> bool {
    (a as i16) <= (b as i16)
}

/// The outcome of C0700: drawn (or left early), or garbage (the original
/// runs into code it never meant to - not modelled).
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Sprite {
    Done,
    Garbage,
}

/// C0700: draw the `sw` x `sh` picture at `data` (rows 100h apart; with
/// `flags` bit 8 row-coded, unpacked first) scaled to `w` x `h` at (x, y),
/// clipped; bytes 0 and FFh are clear, flags bit 8000h sends the rest
/// through the shade table. `h`'s high half is ECX's, which the compiled
/// code's `loop` counts with (only CX is cleared). None where the
/// original faults; Some(Garbage) where it runs into garbage.
#[allow(clippy::too_many_arguments)]
pub fn sprite(m: &mut Machine, x: u32, y: u32, w: u32, h: u32, sw: u32, sh: u32, flags: u32, data: u32) -> Option<Sprite> {
    m.guard(|m| sprite_body(m, x, y, w, h, sw, sh, flags, data)).flatten()
}

#[allow(clippy::too_many_arguments)]
fn sprite_body(m: &mut Machine, x: u32, y: u32, w: u32, h: u32, sw: u32, sh: u32, flags: u32, data: u32) -> Option<Sprite> {
    if (w as i16) <= 2 {
        return Some(Sprite::Done);
    }
    m.w16(X, x as u16);
    m.w16(Y, y as u16);
    m.w16(W, w as u16);
    m.w16(H, h as u16);
    m.w16(SW, sw as u16);
    m.w16(SH, sh as u16);
    m.w16(FLAGS, flags as u16);
    m.w32(DATA, data);
    if m.r16(FLAGS) & 8 != 0 {
        unpack(m)?;
        let wb = m.r32(WORK);
        m.w32(DATA, wb);
    }
    let Some((q, _)) = idiv16((w as u16 as i32) << 8, m.r16(SW)) else { return Some(Sprite::Garbage) };
    m.w8(HI, (q >> 8) as u8);
    m.w16(HF, q & 0xFF);
    let hh = m.r16(H);
    if (hh as i16) <= 2 {
        return Some(Sprite::Done);
    }
    let Some((q, _)) = idiv16((hh as i32) << 8, m.r16(SH)) else { return Some(Sprite::Garbage) };
    m.w8(VI, (q >> 8) as u8);
    m.w16(VF, q & 0xFF);
    m.w32(STRIDE_AT, 0x100);
    if !cut(m) {
        return Some(Sprite::Done);
    }
    let vstep = (m.r16(VF) & 0xFF) | ((m.r8(VI) as u16) << 8);
    let Some((q, _)) = idiv16((m.r16(CUT_Y) as i32) << 8, vstep) else { return Some(Sprite::Garbage) };
    let old = m.r16(SH);
    m.w16(SH, old.wrapping_sub(q));
    if le16(old, q) {
        return Some(Sprite::Done);
    }
    m.w16(OFF, (q as i16 as i32).wrapping_mul(m.r16(SW) as i16 as i32) as u16);
    let hstep = (m.r16(HF) & 0xFF) | ((m.r8(HI) as u16) << 8);
    let Some((q, _)) = idiv16((m.r16(CUT_X) as i32) << 8, hstep) else { return Some(Sprite::Garbage) };
    let old = m.r16(SW);
    m.w16(SW, old.wrapping_sub(q));
    if le16(old, q) {
        return Some(Sprite::Done);
    }
    m.w16(OFF, m.r16(OFF).wrapping_add(q));
    let y1 = m.r32(CLIP + 0xC);
    let end = m.r32(ROWS.wrapping_add(y1.wrapping_mul(4))).wrapping_add(m.r32(SCREEN));
    m.w32(END_AT, end);
    let mut edi = m.r32(ROWS.wrapping_add((m.r16(Y) as u32) * 4)).wrapping_add(m.r32(SCREEN));
    let mut esi = m.r32(DATA);
    if m.faulted() {
        return None;
    }
    if !compile(m, h)? {
        return Some(Sprite::Garbage);
    }
    // the row loop
    let mut bp = m.r16(SH);
    let vi = m.r8(VI);
    m.w8(STEP_AT, vi);
    let dx = m.r16(VF);
    let mut bx = ((vi as u16) << 8) | (dx & 0xFF);
    loop {
        let mut cx = bx >> 8;
        while cx != 0 {
            let table = m.r32(SHADE);
            match run(m, esi, edi, table) {
                None => return None,
                Some(false) => return Some(Sprite::Garbage),
                Some(true) => {}
            }
            edi = edi.wrapping_add(0x140);
            if edi >= m.r32(END_AT) {
                return Some(Sprite::Done);
            }
            cx -= 1;
        }
        esi = esi.wrapping_add(m.r32(STRIDE_AT));
        bx = (((m.r8(STEP_AT) as u16) << 8) | (bx & 0xFF)).wrapping_add(dx);
        bp = bp.wrapping_sub(1);
        if bp == 0 {
            return Some(Sprite::Done);
        }
        if m.faulted() {
            return None;
        }
    }
}

/// C08CC: clip the corner to the rectangle, noting what is cut off on the
/// left and top ([C0618], [C061A]); false (carry) when the corner is past
/// the right or bottom edge.
fn cut(m: &mut Machine) -> bool {
    m.w16(CUT_X, 0);
    m.w16(CUT_Y, 0);
    let x = m.r16(X);
    if (x as i16) >= (m.r16(CLIP + 8) as i16) {
        return false;
    }
    let x0 = m.r16(CLIP);
    if (x as i16) < (x0 as i16) {
        m.w16(CUT_X, x.wrapping_sub(x0).wrapping_neg());
        m.w16(X, x0);
    }
    let y = m.r16(Y);
    if (y as i16) >= (m.r16(CLIP + 0xC) as i16) {
        return false;
    }
    let y0 = m.r16(CLIP + 4);
    if (y as i16) < (y0 as i16) {
        m.w16(CUT_Y, y.wrapping_sub(y0).wrapping_neg());
        m.w16(Y, y0);
    }
    true
}

/// C094A: write the row's code into [147954]. `ecx` is ECX on entry (the
/// height argument: its high half survives `xor cx,cx`). Some(false) when
/// a column's `je` gets a displacement of 80h or more (garbage); None
/// where writing the code faults.
fn compile(m: &mut Machine, ecx: u32) -> Option<bool> {
    let mut edi = m.r32(CODE);
    let mut bp = m.r16(SW);
    let dx = m.r16(HF);
    let mut bx = ((m.r8(HI) as u16) << 8) | (dx & 0xFF);
    let mut esi = m.r16(X) as u32;
    let mut ecx = ecx;
    let shade = m.r16(FLAGS) & 0x8000 != 0;
    let x1 = m.r16(CLIP + 8);
    let mut wild = false;
    loop {
        ecx = (ecx & 0xFFFF_0000) | (bx >> 8) as u32;
        if ecx & 0xFF != 0 {
            m.w16(edi, 0x868A);
            m.w32(edi + 2, m.r16(OFF) as u32);
            m.w16(edi + 6, 0xC00A);
            m.w8(edi + 8, 0x74);
            edi = edi.wrapping_add(0xA);
            let j1 = edi;
            m.w8(edi, 0x3C);
            m.w8(edi.wrapping_add(1), 0xFF);
            m.w8(edi.wrapping_add(2), 0x74);
            edi = edi.wrapping_add(4);
            let j2 = edi;
            let mut stores = true;
            let ax = (esi as u16).wrapping_add(ecx as u16);
            if (ax as i16) > (x1 as i16) {
                bp = 1;
                let over = ax.wrapping_sub(x1);
                let cx = ecx as u16;
                ecx = (ecx & 0xFFFF_0000) | cx.wrapping_sub(over) as u32;
                stores = !le16(cx, over);
            }
            if stores {
                if shade {
                    m.w8(edi, 0xD7);
                    edi = edi.wrapping_add(1);
                }
                let carry = ecx & 1 != 0;
                ecx = (ecx & 0xFFFF_FF00) | ((ecx & 0xFF) >> 1);
                let mut pairs = true;
                if carry {
                    m.w16(edi, 0x8788);
                    m.w32(edi.wrapping_add(2), esi);
                    esi = esi.wrapping_add(1);
                    edi = edi.wrapping_add(6);
                    pairs = ecx & 0xFFFF != 0;
                }
                if pairs {
                    m.w16(edi, 0xE08A);
                    edi = edi.wrapping_add(2);
                    loop {
                        m.w16(edi, 0x8966);
                        m.w8(edi.wrapping_add(2), 0x87);
                        m.w32(edi.wrapping_add(3), esi);
                        esi = esi.wrapping_add(2);
                        edi = edi.wrapping_add(7);
                        ecx = ecx.wrapping_sub(1);
                        if ecx == 0 {
                            break;
                        }
                        if m.faulted() {
                            return None;
                        }
                    }
                }
            }
            let d2 = edi.wrapping_sub(j2);
            m.w8(j2.wrapping_sub(1), d2 as u8);
            let d1 = edi.wrapping_sub(j1);
            m.w8(j1.wrapping_sub(1), d1 as u8);
            // a skip of 80h or more doesn't fit the je's byte (d1 is the
            // longer of the two)
            wild |= d1 > 0x7F;
        }
        m.w16(OFF, m.r16(OFF).wrapping_add(1));
        bx = (((m.r8(HI) as u16) << 8) | (bx & 0xFF)).wrapping_add(dx);
        bp = bp.wrapping_sub(1);
        if m.faulted() {
            return None;
        }
        if bp == 0 {
            break;
        }
    }
    m.w8(edi, 0xC3);
    if m.faulted() {
        return None;
    }
    Some(!wild)
}

/// Run the compiled row from [147954] with ESI `src`, EDI `dst`, EBX
/// `table`. Some(false) for an instruction outside the forms C094A writes
/// (garbage); None where it faults.
fn run(m: &mut Machine, src: u32, dst: u32, table: u32) -> Option<bool> {
    let mut ip = m.r32(CODE);
    let (mut al, mut ah, mut zf) = (0u8, 0u8, false);
    for _ in 0..STEPS {
        let op = m.r8(ip);
        match op {
            0x8A if m.r8(ip.wrapping_add(1)) == 0x86 => {
                al = m.r8(src.wrapping_add(m.r32(ip.wrapping_add(2))));
                ip = ip.wrapping_add(6);
            }
            0x8A if m.r8(ip.wrapping_add(1)) == 0xE0 => {
                ah = al;
                ip = ip.wrapping_add(2);
            }
            0x0A if m.r8(ip.wrapping_add(1)) == 0xC0 => {
                zf = al == 0;
                ip = ip.wrapping_add(2);
            }
            0x3C if m.r8(ip.wrapping_add(1)) == 0xFF => {
                zf = al == 0xFF;
                ip = ip.wrapping_add(2);
            }
            0x74 => {
                let d = m.r8(ip.wrapping_add(1)) as i8 as i32 as u32;
                ip = ip.wrapping_add(2);
                if zf {
                    ip = ip.wrapping_add(d);
                }
            }
            0xD7 => {
                al = m.r8(table.wrapping_add(al as u32));
                ip = ip.wrapping_add(1);
            }
            0x88 if m.r8(ip.wrapping_add(1)) == 0x87 => {
                m.w8(dst.wrapping_add(m.r32(ip.wrapping_add(2))), al);
                ip = ip.wrapping_add(6);
            }
            0x66 if m.r8(ip.wrapping_add(1)) == 0x89 && m.r8(ip.wrapping_add(2)) == 0x87 => {
                let at = dst.wrapping_add(m.r32(ip.wrapping_add(3)));
                m.w16(at, ((ah as u16) << 8) | al as u16);
                ip = ip.wrapping_add(7);
            }
            0xC3 => return Some(true),
            _ => return if m.faulted() { None } else { Some(false) },
        }
        if m.faulted() {
            return None;
        }
    }
    Some(false)
}

/// C0A36: unpack the picture's `sh` rows into the work buffer, 100h
/// apart: each row's dword from the row table at [C060E] - with bit 31
/// set a coded row (C8017) at the offset, else `sw` plain bytes - the
/// offsets counted from 1Ch before the table. A height of 0 counts 2^32
/// rows (ECX).
/// C0A36 as CD291 calls it (the state at [C0606] / [C0608] / [C060E] set).
pub fn unpack_rows(m: &mut Machine) -> Option<()> {
    unpack(m)
}

fn unpack(m: &mut Machine) -> Option<()> {
    let mut ecx = m.r16(SH) as u32;
    let mut edi = m.r32(WORK);
    let mut esi = m.r32(DATA);
    loop {
        let eax = m.r32(esi);
        esi = esi.wrapping_add(4);
        let base = m.r32(DATA).wrapping_sub(0x1C);
        if eax & 0x8000_0000 != 0 {
            coded_row(m, (eax & 0x7FFF_FFFF).wrapping_add(base), edi)?;
        } else {
            let n = m.r16(SW) as u32;
            movs(m, edi, eax.wrapping_add(base), n);
        }
        edi = edi.wrapping_add(0x100);
        if m.faulted() {
            return None;
        }
        ecx = ecx.wrapping_sub(1);
        if ecx == 0 {
            return Some(());
        }
    }
}

/// `rep movsd` then `rep movsb` of `n` bytes, forwards, a dword at a time
/// (an overlapping copy repeats dwords, not bytes).
fn movs(m: &mut Machine, dst: u32, src: u32, n: u32) {
    let (mut d, mut s) = (dst, src);
    for _ in 0..n >> 2 {
        let v = m.r32(s);
        m.w32(d, v);
        d = d.wrapping_add(4);
        s = s.wrapping_add(4);
        if m.faulted() {
            return;
        }
    }
    for _ in 0..n & 3 {
        let v = m.r8(s);
        m.w8(d, v);
        d = d.wrapping_add(1);
        s = s.wrapping_add(1);
    }
}

/// C8017: one coded row from `src` to `dst`: its length word, then counts
/// (negative: the next byte repeated, positive: that many bytes copied)
/// until the length is used up exactly (16-bit; a row whose counts miss 0
/// runs on: bounded, SEGMENTS).
pub(crate) fn coded_row(m: &mut Machine, src: u32, dst: u32) -> Option<()> {
    let (mut s, mut d) = (src, dst);
    let mut left = m.r16(s);
    s = s.wrapping_add(2);
    if left == 0 {
        return Some(());
    }
    loop {
        if m.count_bound(0xC_8029, SEGMENTS) {
            return None;
        }
        let ax = m.r16(s);
        s = s.wrapping_add(2);
        if (ax as i16) < 0 {
            let n = ax.wrapping_neg();
            left = left.wrapping_sub(n);
            let b = m.r8(s);
            s = s.wrapping_add(1);
            for _ in 0..n {
                m.w8(d, b);
                d = d.wrapping_add(1);
                if m.faulted() {
                    return None;
                }
            }
        } else {
            left = left.wrapping_sub(ax);
            for _ in 0..ax {
                let b = m.r8(s);
                m.w8(d, b);
                s = s.wrapping_add(1);
                d = d.wrapping_add(1);
                if m.faulted() {
                    return None;
                }
            }
        }
        if m.faulted() {
            return None;
        }
        if left == 0 {
            return Some(());
        }
    }
}

/// CDB7A: draw frame `frame` of the coded CIF at `pic` (records of a 0Ch
/// header - x, y, width, height words, +0Ah the size - and the data),
/// moved down `dy` rows, and its mirror image about the screen's middle
/// (column 319 - x): each row's bytes are counts - under 80h a run of
/// that many plus one bytes copied, 0 left clear; from 80h the next byte
/// repeated (count & 7Fh) + 1 times, 0 a gap - until the row's width is
/// used up exactly. Kept: a copy whose end is at or above the screen's
/// start is skipped without moving the mirror's pointer (a run's is
/// tested before it moves and moves both); a row that misses its width
/// runs on (bounded, SEGMENTS); a height of 0 counts 2^32 rows.
pub fn cif_mirror(m: &mut Machine, pic: u32, frame: u32, dy: u32) -> Option<()> {
    m.guard(|m| cif_mirror_body(m, pic, frame, dy)).flatten()
}

fn cif_mirror_body(m: &mut Machine, pic: u32, frame: u32, dy: u32) -> Option<()> {
    let mut p = pic;
    let mut n = frame;
    while n != 0 {
        p = p.wrapping_add(m.r16(p.wrapping_add(0xA)) as u32).wrapping_add(0xC);
        n = n.wrapping_sub(1);
        if m.faulted() {
            return None;
        }
    }
    let mut esi = p.wrapping_add(0xC);
    let y = m.r16(p.wrapping_add(2)) as u32;
    let w = m.r16(p.wrapping_add(4)) as u32;
    let mut rows = m.r16(p.wrapping_add(6)) as u32;
    let x = m.r16(p) as u32;
    let ebp = 0x13Fu32.wrapping_sub(x).wrapping_sub(x);
    let at = dy.wrapping_add(y);
    let mut edi = if (at as i32) < 0 {
        m.r32(ROWS.wrapping_add(at.wrapping_neg().wrapping_mul(4))).wrapping_neg()
    } else {
        m.r32(ROWS.wrapping_add(at.wrapping_mul(4)))
    };
    edi = edi.wrapping_add(x).wrapping_add(m.r32(SCREEN));
    loop {
        let row = edi;
        let mut e = edi;
        let mut edx = e.wrapping_add(ebp);
        let mut left = w;
        // the counts are ECX: CL the count, CH cleared, the high half the
        // row counter's (nonzero only once a height of 0 has wrapped)
        let hi = rows & 0xFFFF_0000;
        loop {
            if m.count_bound(0xC_DBD8, SEGMENTS) {
                return None;
            }
            let b = m.r8(esi);
            esi = esi.wrapping_add(1);
            if b < 0x80 {
                let al = b.wrapping_add(1) as u32;
                let n = hi | al;
                left = left.wrapping_sub(al);
                esi = esi.wrapping_add(n);
                e = e.wrapping_add(n);
                if e > m.r32(SCREEN) {
                    esi = esi.wrapping_sub(n);
                    e = e.wrapping_sub(n);
                    let mut k = n;
                    loop {
                        let v = m.r8(esi);
                        esi = esi.wrapping_add(1);
                        if v != 0 {
                            m.w8(e, v);
                            m.w8(edx, v);
                        }
                        e = e.wrapping_add(1);
                        edx = edx.wrapping_sub(1);
                        k = k.wrapping_sub(1);
                        if k == 0 || m.faulted() {
                            break;
                        }
                    }
                }
            } else {
                let al = ((b & 0x7F) + 1) as u32;
                let n = hi | al;
                left = left.wrapping_sub(al);
                let v = m.r8(esi);
                esi = esi.wrapping_add(1);
                if v == 0 || e <= m.r32(SCREEN) {
                    e = e.wrapping_add(n);
                    edx = edx.wrapping_sub(n);
                } else {
                    for _ in 0..n {
                        m.w8(e, v);
                        e = e.wrapping_add(1);
                        if m.faulted() {
                            return None;
                        }
                    }
                    for _ in 0..n {
                        m.w8(edx, v);
                        edx = edx.wrapping_sub(1);
                        if m.faulted() {
                            return None;
                        }
                    }
                }
            }
            if m.faulted() {
                return None;
            }
            if left == 0 {
                break;
            }
        }
        edi = row.wrapping_add(0x140);
        rows = rows.wrapping_sub(1);
        if rows == 0 {
            return Some(());
        }
    }
}

/// CE31C: copy `w` x `h` bytes from `src` (rows `stride` apart) to `dst`
/// (rows 140h apart). A width or height of 0 counts 2^32 (its one caller,
/// 92ED8, passes constants).
pub fn copy_block(m: &mut Machine, src: u32, dst: u32, w: u32, h: u32, stride: u32) -> Option<()> {
    m.guard(|m| {
        let (mut s, mut d, mut rows) = (src, dst, h);
        loop {
            let (mut a, mut b, mut n) = (s, d, w);
            loop {
                let v = m.r8(a);
                m.w8(b, v);
                a = a.wrapping_add(1);
                b = b.wrapping_add(1);
                n = n.wrapping_sub(1);
                if n == 0 || m.faulted() {
                    break;
                }
            }
            if m.faulted() {
                return None;
            }
            d = d.wrapping_add(0x140);
            s = s.wrapping_add(stride);
            rows = rows.wrapping_sub(1);
            if rows == 0 {
                return Some(());
            }
        }
    })
    .flatten()
}

/// 7D19B: fit a `*wp` x `*hp` picture into `bw` x `bh`: if either side is
/// too big, both shrink by the smaller of the two ratios (8.8, the
/// divide-error handler's 0 for a zero side); words.
pub fn fit(m: &mut Machine, wp: u32, hp: u32, bw: u32, bh: u32) {
    let (w, h) = fit_size(m.r16(wp), m.r16(hp), bw, bh);
    m.w16(wp, w);
    m.w16(hp, h);
}

/// 7D19B on values: the words a `w` x `h` picture becomes in `bw` x `bh`.
pub fn fit_size(w: u16, h: u16, bw: u32, bh: u32) -> (u16, u16) {
    let (bw, bh) = (bw as i16 as i32, bh as i16 as i32);
    let (wi, hi) = (w as i16 as i32, h as i16 as i32);
    if wi <= bw && hi <= bh {
        return (w, h);
    }
    let a = div0(bw << 8, wi);
    let b = div0(bh << 8, hi);
    if (b as i16) < (a as i16) {
        ((wi.wrapping_mul(b as i16 as i32) >> 8) as u16, bh as u16)
    } else {
        (bw as u16, (hi.wrapping_mul(a as i16 as i32) >> 8) as u16)
    }
}
