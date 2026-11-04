//! XnGine's outdoor world maps: the four 128 x 128 quarters about the
//! camera of the world file (WOODS.WLD, opened by XnGine's init C310F,
//! xninit.rs), read cell by cell as the camera moves, into the four
//! 256 x 256 maps the ground pass (13E600, terrain.rs) draws from: the
//! heights [C28BC], the tiles [C28C0], the tile kinds [C28C4] and the
//! fourth [C28C8] (heights' overflow).
//!
//! - **C2D8F**: the world cell (x >> 15, ([C23D4] - z) >> 15 into
//!   [C23E0]/[C23E4]) - EDI; **C2DB8**: the camera's place in its cell
//!   ([C23D8]/[C23DC], 0..7Fh) and the quarter slot it is in (ESI: 0, 4,
//!   8, 0Ch) - [C28F4]. C2D81 is C2D8F's EDI in EAX (the cell as a
//!   location id).
//! - **C2FF5** (the camera set): the camera's quarter and the three beside
//!   it loaded (C3301, C343E, C355D each); then C3EFE and C3FCB.
//! - **C2E05** (each outdoor frame): twice over, a quarter loaded beside
//!   the camera's on each side it nears (within [C28AB] or past [C28AF]
//!   of its cell) unless that slot already holds that cell; C3EFE and
//!   C3FCB when any was.
//! - **C3301**: the cell's offset from the table window ([C27F5], [C2342]
//!   bytes from table index [C234E], re-read when the cell is outside
//!   it), its 16h-byte header to C2879, then 19h bytes (a fractal cell:
//!   [C2882] & 1Fh = 0) or 10000h (the four quarters as they are) into
//!   [147954]; the noise [C28A3] = [C2882] >> 5, [C28A7] its half.
//! - **C343E**: a fractal cell's 5 x 5 seeds (+80h) into the 256-wide
//!   scratch at [147954] + 100h (C2968/C2918 the places); else the
//!   quarter cleared and the four maps' quarters copied in.
//! - **C355D** (a fractal cell): diamond-square from step 20h down, each
//!   midpoint the mean of two (or of two means) plus noise from 153990
//!   while [C28A3]; the result split into heights (bit 7 into the fourth
//!   map); then C3B87.
//! - **C3B87**: the tile kinds by height band (the climate [C2881]'s four
//!   bands at C23E9, a random step down), then C3C3C (the kinds' blends
//!   by the tables at C2362/C2352), C3D14 (steep cells to kind 3); C3E69
//!   and C3DA8 are bare `ret`s.
//! - **C3A60** (quarter EAX): each tile's top six bits by chance from the
//!   table at C2BB8 for its height.
//! - **C3EFE**: each map cell's tile (and its rotation) from its kind and
//!   its three neighbours' by the tables at 153A00/153B00.
//! - **C3FCB**: a height's bit 7 set where its square's diagonals differ
//!   (by the levels at C29B8).
//!
//! The original's register use leaks between cells in C3C3C (the shifted
//! table index's bits 8 and 9 reach the next cell's lookup) and C3EFE;
//! the port keeps EAX as the original does.

use crate::machine::Machine;
use crate::xninit::{self, XnHooks};

const CAM_X: u32 = 0xC_23C4;
const CAM_Z: u32 = 0xC_23CC;
const ORIGIN_Z: u32 = 0xC_23D4;
const IN_X: u32 = 0xC_23D8;
const IN_Z: u32 = 0xC_23DC;
const CELL_X: u32 = 0xC_23E0;
const CELL_Z: u32 = 0xC_23E4;
const LOADED: u32 = 0xC_23E8;
const BANDS: u32 = 0xC_23E9;
const WIDTH: u32 = 0xC_27ED;
const HEIGHT: u32 = 0xC_27F1;
const TABLE: u32 = 0xC_27F5;
const FILE: u32 = 0xC_233A;
const WINDOW: u32 = 0xC_2342;
const WINDOW_N: u32 = 0xC_234A;
const WINDOW_AT: u32 = 0xC_234E;
const HEADER: u32 = 0xC_2879;
const CLIMATE: u32 = 0xC_2881;
const KIND: u32 = 0xC_2882;
const SLOTS: u32 = 0xC_2893;
const NOISE: u32 = 0xC_28A3;
const NOISE_HALF: u32 = 0xC_28A7;
const NEAR: u32 = 0xC_28AB;
const FAR: u32 = 0xC_28AF;
const PASS: u32 = 0xC_28B3;
/// The four maps: heights, tiles, kinds, the fourth.
const HEIGHTS: u32 = 0xC_28BC;
const TILES: u32 = 0xC_28C0;
const KINDS: u32 = 0xC_28C4;
const FOURTH: u32 = 0xC_28C8;
const STEP: u32 = 0xC_28D4;
const COUNT: u32 = 0xC_28D8;
const AX: u32 = 0xC_28DC;
const BX_: u32 = 0xC_28E0;
const AZ: u32 = 0xC_28E4;
const BZ: u32 = 0xC_28E8;
const SLOT: u32 = 0xC_28F4;
const SLOT_X: u32 = 0xC_28F8;
const SLOT_Z: u32 = 0xC_2908;
/// The scratch the cell is read and grown in.
const SCRATCH: u32 = 0x14_7954;

/// The original's walk when a C3EFE cell keeps rewriting itself (FEh).
pub const REPEAT_LIMIT: u32 = 0x1_0000;

fn s8(v: u8) -> i8 {
    v as i8
}

/// C2D8F: the world cell of (x, z) (see the module doc).
pub fn cell(m: &mut Machine, x: u32, z: u32) -> u32 {
    let row = m.r32(ORIGIN_Z).wrapping_sub(z) >> 15;
    m.w32(CELL_Z, row);
    let col = x >> 15;
    m.w32(CELL_X, col);
    row.wrapping_mul(m.r32(WIDTH)).wrapping_add(col)
}

/// C2DB8: the place in the cell and the quarter slot (see the module doc).
pub fn place(m: &mut Machine, x: u32, z: u32) -> u32 {
    let z = m.r32(ORIGIN_Z).wrapping_sub(z) & 0xFFFF;
    let x = x & 0xFFFF;
    m.w32(IN_X, (x >> 8) & 0x7F);
    m.w32(IN_Z, (z >> 8) & 0x7F);
    let slot = ((z >> 15) << 3).wrapping_add((x >> 15) << 2);
    m.w32(SLOT, slot);
    slot
}

/// A quarter's byte offset in the maps.
fn quarter(m: &Machine, slot: u32) -> u32 {
    (m.r32(SLOT_Z + slot) << 8).wrapping_add(m.r32(SLOT_X + slot))
}

/// The three steps that load `cell` into `slot`.
fn load(h: &mut impl XnHooks, m: &mut Machine, slot: u32, cell: u32) {
    m.w32(SLOTS.wrapping_add(slot), cell);
    m.w32(SLOT, slot);
    read_cell(h, m, cell);
    seeds(m);
    grow(m);
}

/// C2FF5: the camera's quarters (see the module doc).
pub fn set_camera(h: &mut impl XnHooks, m: &mut Machine) {
    let (x, z) = (m.r32(CAM_X), m.r32(CAM_Z));
    let edi = cell(m, x, z);
    let esi = place(m, x, z);
    load(h, m, esi, edi);
    load(h, m, esi ^ 4, edi ^ 1);
    let d = |m: &Machine, s: u32| if s & 8 == 0 { m.r32(WIDTH).wrapping_neg() } else { m.r32(WIDTH) };
    let s3 = esi ^ 8;
    let e3 = edi.wrapping_add(d(m, s3));
    load(h, m, s3, e3);
    let s4 = esi ^ 0xC;
    let e4 = edi.wrapping_add(d(m, s4)) ^ 1;
    load(h, m, s4, e4);
    tiles(m);
    diagonals(m);
}

/// The 2 x 2 world cells from (col, row) (both even, as the maps place
/// them: a cell's quarter is its tile x and flipped z & 80h) loaded as
/// C2FF5 loads the camera's - read, grown, kinded - then their tiles and
/// diagonals (C3EFE, C3FCB): for a copy of the machine (the modern
/// renderer's distant ground; never the game's own). Quarter k (0..3:
/// x, then z) is the slot 4k; its nature flats are `tile_quarter(k)`'s.
pub fn grow_block(h: &mut impl XnHooks, m: &mut Machine, col: u32, row: u32) {
    let width = m.r32(WIDTH);
    for k in 0..4u32 {
        let (dc, dr) = (k & 1, k >> 1);
        let slot = 4 * k;
        m.w32(SLOT_X + slot, dc * 0x80);
        m.w32(SLOT_Z + slot, dr * 0x80);
        load(h, m, slot, (row + dr) * width + col + dc);
    }
    tiles(m);
    diagonals(m);
}

/// C2E05: the quarters the moving camera nears (see the module doc).
pub fn scroll(h: &mut impl XnHooks, m: &mut Machine) {
    m.w8(LOADED, 0);
    m.w8(PASS, 0);
    let (x, z) = (m.r32(CAM_X), m.r32(CAM_Z));
    let mut esi = place(m, x, z);
    let mut edi = cell(m, x, z);
    loop {
        let f = |m: &Machine| m.r8(LOADED);
        let near = |m: &Machine, a: u32| (m.r32(a) as i32) <= (m.r32(NEAR) as i32);
        let far = |m: &Machine, a: u32| (m.r32(a) as i32) >= (m.r32(FAR) as i32);
        // each: the condition to try, the edge test, the new cell and slot
        if f(m) & 3 == 0 && near(m, IN_X) && m.r32(CELL_X) != 0 {
            let c = edi.wrapping_sub(1);
            try_load(h, m, &mut esi, &mut edi, c, 4, 1);
        }
        if f(m) & 3 == 0 && far(m, IN_X) && m.r32(CELL_X) != m.r32(WIDTH).wrapping_sub(1) {
            let c = edi.wrapping_add(1);
            try_load(h, m, &mut esi, &mut edi, c, 4, 2);
        }
        if f(m) & 0xC == 0 && near(m, IN_Z) && m.r32(CELL_Z) != 0 {
            let c = edi.wrapping_sub(m.r32(WIDTH));
            try_load(h, m, &mut esi, &mut edi, c, 8, 4);
        }
        if f(m) & 0xC == 0 && far(m, IN_Z) && m.r32(CELL_Z) != m.r32(HEIGHT).wrapping_sub(1) {
            let c = edi.wrapping_add(m.r32(WIDTH));
            try_load(h, m, &mut esi, &mut edi, c, 8, 8);
        }
        m.w8(PASS, m.r8(PASS).wrapping_add(1));
        if m.r8(PASS) == 2 {
            break;
        }
    }
    if m.r8(LOADED) != 0 {
        tiles(m);
        diagonals(m);
    }
}

/// C2EE1/C2F21/C2F66/C2FAB's common part: `cell` into the slot beside
/// (ESI ^ `flip`) unless it holds it already; then ESI and EDI are those.
fn try_load(h: &mut impl XnHooks, m: &mut Machine, esi: &mut u32, edi: &mut u32, cell: u32, flip: u32, bit: u8) {
    let slot = *esi ^ flip;
    if m.r32(SLOTS.wrapping_add(slot)) == cell {
        return;
    }
    *edi = cell;
    *esi = slot;
    load(h, m, slot, cell);
    m.w8(LOADED, m.r8(LOADED) | bit);
}

/// C3301: the cell's header and data (see the module doc).
fn read_cell(h: &mut impl XnHooks, m: &mut Machine, cell: u32) {
    let f = m.r32(FILE);
    let at = m.r32(WINDOW_AT);
    let end = m.r32(WINDOW_N).wrapping_add(at);
    if (cell as i32) < (at as i32) || (cell as i32) >= (end as i32) {
        let last = (m.r32(0xC_27E9) >> 2).wrapping_sub(1).wrapping_sub(m.r32(WINDOW_N));
        let mut first = cell.wrapping_sub(m.r32(WINDOW) >> 3);
        if (first as i32) < 0 {
            first = 0;
        } else if (first as i32) > (last as i32) {
            first = last;
        }
        m.w32(WINDOW_AT, first);
        let off = first.wrapping_mul(4).wrapping_add(0x90);
        xninit::seek(h, m, f, 0, off >> 16, off & 0xFFFF);
        let (to, n) = (m.r32(TABLE), m.r32(WINDOW));
        xninit::read(h, m, f, to, n);
    }
    let i = cell.wrapping_sub(m.r32(WINDOW_AT));
    let off = m.r32(m.r32(TABLE).wrapping_add(i.wrapping_mul(4)));
    xninit::seek(h, m, f, 0, off >> 16, off & 0xFFFF);
    xninit::read(h, m, f, HEADER, 0x16);
    let n = if m.r8(KIND) & 0x1F != 0 { 0x1_0000 } else { 0x19 };
    let to = m.r32(SCRATCH);
    xninit::read(h, m, f, to, n);
    let noise = (m.r8(KIND) >> 5) as u32;
    m.w32(NOISE, noise);
    m.w32(NOISE_HALF, noise >> 1);
}

/// C343E: a fractal cell's seeds, or a whole cell's quarters copied (see
/// the module doc).
fn seeds(m: &mut Machine) {
    let base = m.r32(SCRATCH);
    if m.r8(KIND) & 0x1F == 0 {
        for i in 0..0x2040u32 {
            m.w32(base.wrapping_add(0x100).wrapping_add(4 * i), 0);
        }
        let mut src = base;
        for row in 0..5u32 {
            for col in 0..5u32 {
                let v = m.r8(src).wrapping_add(0x80);
                src = src.wrapping_add(1);
                let at = (m.r32(0xC_2968 + 4 * row) << 8)
                    .wrapping_add(m.r32(0xC_2918 + 4 * col))
                    .wrapping_add(m.r32(SCRATCH));
                m.w8(at.wrapping_add(0x100), v);
            }
        }
        return;
    }
    let q = quarter(m, m.r32(SLOT));
    let dst = q.wrapping_add(m.r32(HEIGHTS));
    for r in 0..0x80u32 {
        for c in 0..0x80u32 {
            m.w8(dst.wrapping_add(r * 0x100 + c), 0);
        }
    }
    let mut src = m.r32(SCRATCH);
    for k in 0..4u32 {
        let dst = quarter(m, m.r32(SLOT)).wrapping_add(m.r32(HEIGHTS + 4 * k));
        for r in 0..0x80u32 {
            for c in 0..0x80u32 {
                m.w8(dst.wrapping_add(r * 0x100 + c), m.r8(src));
                src = src.wrapping_add(1);
            }
        }
    }
}

/// The scratch's byte at (x, z) (256 wide, from +100h).
fn at(m: &Machine, x: u32, z: u32) -> u32 {
    (z << 8).wrapping_add(x).wrapping_add(m.r32(SCRATCH)).wrapping_add(0x100)
}

/// C355D's noise: 153990's low 3 bits halved until within [C28A3], less
/// [C28A7], added to `v`, clamped to 0..FFh.
fn noisy(m: &mut Machine, v: u32) -> u32 {
    if m.r32(NOISE) == 0 {
        return v;
    }
    let mut r = xninit::rng(m) & 7;
    while (r as i32) > (m.r32(NOISE) as i32) {
        r >>= 1;
    }
    let mut v = v.wrapping_add(r.wrapping_sub(m.r32(NOISE_HALF)));
    if (v as i32) < 0 {
        v = 0;
    }
    if v > 0xFF {
        v = 0xFF;
    }
    v
}

/// The mean of the scratch at (AX, AZ) and (BX, BZ).
fn mean(m: &Machine) -> u32 {
    let a = m.r8(at(m, m.r32(AX), m.r32(AZ))) as u32;
    let b = m.r8(at(m, m.r32(BX_), m.r32(BZ))) as u32;
    (b + a) >> 1
}

/// Store at the midpoint of (AX, AZ) and (BX, BZ).
fn put_mid(m: &mut Machine, v: u32) {
    let x = m.r32(BX_).wrapping_add(m.r32(AX)) >> 1;
    let z = m.r32(BZ).wrapping_add(m.r32(AZ)) >> 1;
    let a = (z << 8).wrapping_add(m.r32(SCRATCH)).wrapping_add(x).wrapping_add(0x100);
    m.w8(a, v as u8);
}

fn add(m: &mut Machine, a: u32, d: u32) {
    m.w32(a, m.r32(a).wrapping_add(d));
}

/// C355D: the fractal cell grown (see the module doc).
fn grow(m: &mut Machine) {
    if m.r8(KIND) & 0x1F != 0 {
        return;
    }
    m.w32(0x15_3800, m.r32(HEADER));
    m.w32(STEP, 0x20);
    m.w32(COUNT, 4);
    loop {
        m.w32(AZ, m.r32(SLOT_Z));
        let mut rows = m.r32(COUNT);
        loop {
            let mut cols = m.r32(COUNT);
            m.w32(AX, m.r32(SLOT_X));
            loop {
                let (sx, sz) = (m.r32(AX), m.r32(AZ));
                let step = m.r32(STEP);
                // the top edge
                m.w32(BX_, sx.wrapping_add(step));
                m.w32(BZ, sz);
                let v = mean(m);
                let v = noisy(m, v);
                put_mid(m, v);
                // the left edge
                add(m, AZ, step);
                add(m, BZ, step);
                let v = mean(m);
                let v = noisy(m, v);
                put_mid(m, v);
                // the centre: the two diagonals' means' mean
                let step = m.r32(STEP);
                m.w32(AZ, m.r32(AZ).wrapping_sub(step));
                let d1 = mean(m);
                m.w32(BZ, m.r32(BZ).wrapping_sub(step));
                add(m, AZ, step);
                let d2 = mean(m);
                let v = (d2 + d1) >> 1;
                let v = noisy(m, v);
                put_mid(m, v);
                // the bottom edge
                m.w32(BX_, m.r32(AX));
                m.w32(BZ, m.r32(AZ));
                m.w32(AZ, m.r32(AZ).wrapping_sub(step));
                let v = mean(m);
                let v = noisy(m, v);
                put_mid(m, v);
                // the right edge
                add(m, AX, step);
                add(m, BX_, step);
                let v = mean(m);
                let v = noisy(m, v);
                put_mid(m, v);
                m.w32(AZ, sz);
                m.w32(AX, sx);
                add(m, AX, m.r32(STEP));
                cols = cols.wrapping_sub(1);
                if cols == 0 {
                    break;
                }
            }
            add(m, AZ, m.r32(STEP));
            rows = rows.wrapping_sub(1);
            if rows == 0 {
                break;
            }
        }
        m.w32(COUNT, m.r32(COUNT) << 1);
        m.w32(STEP, m.r32(STEP) >> 1);
        if m.r32(STEP) == 1 {
            break;
        }
    }
    let mut src = m.r32(SCRATCH).wrapping_add(0x100);
    let q = quarter(m, m.r32(SLOT));
    let mut hi = q.wrapping_add(m.r32(HEIGHTS));
    let mut ov = q.wrapping_add(m.r32(FOURTH));
    // (the terrain mode's rises made ahead about the cell: relief.rs)
    if m.terrain {
        let (cell, width) = (m.r32(SLOTS.wrapping_add(m.r32(SLOT))), m.r32(WIDTH).max(1));
        crate::relief::prefetch((cell % width) as i64, (cell / width) as i64);
    }
    for _ in 0..0x80 {
        for _ in 0..0x80 {
            let v = m.r8(src);
            src = src.wrapping_add(1);
            if v >= 0x80 {
                m.w8(ov, 0);
                m.w8(hi, v - 0x80);
            } else {
                m.w8(ov, v);
                m.w8(hi, 0);
            }
            ov = ov.wrapping_add(1);
            hi = hi.wrapping_add(1);
        }
        src = src.wrapping_add(0x80);
        hi = hi.wrapping_add(0x80);
        ov = ov.wrapping_add(0x80);
    }
    kinds(m);
}

/// C3B87: the tile kinds by height (see the module doc).
fn kinds(m: &mut Machine) {
    let q = quarter(m, m.r32(SLOT));
    let mut dst = q.wrapping_add(m.r32(KINDS));
    let mut hp = q.wrapping_add(m.r32(HEIGHTS));
    let mut eax = 0u32;
    for _ in 0..0x80 {
        for _ in 0..0x80 {
            let al = m.r8(hp) & 0x7F;
            let c = (m.r8(CLIMATE) as u32) << 2;
            let mut i = 0u32;
            while s8(al) > s8(m.r8(BANDS + c + i)) {
                i += 1;
                if i == 3 {
                    break;
                }
            }
            let bl = m.r8(BANDS + c + i);
            let dl = bl.wrapping_sub(al);
            let mut k = i as i32;
            if i != 0 {
                let span = bl.wrapping_sub(m.r8(BANDS + c + i - 1)) as u32;
                let mut r = xninit::rng(m) & 0x7F;
                while (r as i32) > (span as i32) {
                    r >>= 1;
                }
                if s8(r as u8) <= s8(dl) {
                    k -= 1;
                }
            }
            if k < 0 {
                k = 0;
            }
            eax = k as u32;
            m.w8(dst, eax as u8);
            dst = dst.wrapping_add(1);
            hp = hp.wrapping_add(1);
        }
        dst = dst.wrapping_add(0x80);
        hp = hp.wrapping_add(0x80);
    }
    blends(m, eax);
    steep(m);
}

/// C3C3C: the kinds' blends (see the module doc). `eax` is the register
/// as C3B87 leaves it.
fn blends(m: &mut Machine, mut eax: u32) {
    let q = quarter(m, m.r32(SLOT));
    let kinds = q.wrapping_add(m.r32(KINDS));
    let hts = q.wrapping_add(m.r32(HEIGHTS));
    let mut ebx = 0u32;
    for _ in 0..0x80 {
        ebx &= !0xFF;
        for _ in 0..0x80 {
            let k = m.r8(kinds.wrapping_add(ebx)) & 0x3F;
            eax = (eax & !0xFF) | k as u32;
            let v = m.r8(0xC_2362u32.wrapping_add(eax));
            eax = (eax & !0xFF) | v as u32;
            if s8(v) >= 0 {
                if v == 0 {
                    let c = (m.r8(CLIMATE) as u32) << 2;
                    let band = m.r8(BANDS + c);
                    m.w8(hts.wrapping_add(c), band);
                    let (bh, bl) = ((ebx >> 8) as u8, ebx as u8);
                    for dz in [0xFFu8, 0, 1] {
                        for dx in [0xFFu8, 0, 1] {
                            let e = (ebx & !0xFFFF)
                                | ((bh.wrapping_add(dz) as u32) << 8)
                                | bl.wrapping_add(dx) as u32;
                            m.w8(hts.wrapping_add(e), band);
                        }
                    }
                }
                let (bh, bl) = ((ebx >> 8) as u8, ebx as u8);
                let near = |m: &Machine, dz: u8, dx: u8| {
                    let e = (ebx & !0xFFFF) | ((bh.wrapping_add(dz) as u32) << 8) | bl.wrapping_add(dx) as u32;
                    m.r8(kinds.wrapping_add(e))
                };
                let l = near(m, 0, 0xFF);
                eax = l as u32;
                if l == near(m, 0, 1) && l == near(m, 0xFF, 0) && l == near(m, 1, 0) {
                    eax <<= 2;
                    let lo = (eax as u8).wrapping_add(m.r8(kinds.wrapping_add(ebx)));
                    eax = (eax & !0xFF) | lo as u32;
                    let v = m.r8(0xC_2352u32.wrapping_add(eax));
                    eax = (eax & !0xFF) | v as u32;
                    m.w8(kinds.wrapping_add(ebx), v);
                }
            }
            ebx = (ebx & !0xFF) | ((ebx as u8).wrapping_add(1) as u32);
        }
        ebx = (ebx & !0xFF00) | (((ebx >> 8) as u8).wrapping_add(1) as u32) << 8;
    }
}

/// C3D14: steep cells' kinds to 3 (but kinds 0 and 2Eh), by chance.
fn steep(m: &mut Machine) {
    let q = quarter(m, m.r32(SLOT));
    let kinds = q.wrapping_add(m.r32(KINDS));
    let hts = q.wrapping_add(m.r32(HEIGHTS));
    for bh in 0..0x80u32 {
        for bl in 0..0x80u32 {
            let e = (bh << 8) | bl;
            let a = m.r8(hts.wrapping_add(e));
            let b = m.r8(hts.wrapping_add(e).wrapping_add(1));
            let mut d = m.r8(hts.wrapping_add(e).wrapping_add(0x100)).wrapping_sub(a);
            let mut x = a.wrapping_sub(b);
            if s8(d) < 0 {
                d = d.wrapping_neg();
            }
            if s8(x) < 0 {
                x = x.wrapping_neg();
            }
            let mut v = x;
            if s8(v) < 2 {
                v = d;
                if s8(v) < 2 {
                    continue;
                }
            }
            let edx = (v as u32) << 2;
            let r = xninit::rng(m) & 0xF;
            if (r.wrapping_sub(edx) as i32) < 0 {
                let k = m.r8(kinds.wrapping_add(e));
                if k != 0 && k != 0x2E {
                    m.w8(kinds.wrapping_add(e), 3);
                }
            }
        }
    }
}

/// C3A60: quarter `n`'s tiles (see the module doc).
pub fn tile_quarter(m: &mut Machine, n: u32) {
    let mut edi = quarter(m, n.wrapping_mul(4));
    let tiles = m.r32(TILES);
    for _ in 0..0x80 {
        for _ in 0..0x80 {
            let t = tiles.wrapping_add(edi);
            m.w8(t, m.r8(t) & 3);
            let chance = |m: &mut Machine| {
                let mut r = xninit::rng(m) & 0x7F;
                while r > 0x64 {
                    r >>= 1;
                }
                r as u8
            };
            let r = chance(m);
            if s8(r) < s8(m.r8(0xC_2BB8)) {
                let r = chance(m);
                let bl = m.r8(m.r32(HEIGHTS).wrapping_add(edi)) & 0x7F;
                let c = (m.r8(CLIMATE) as u32) * 4;
                if s8(bl) > s8(m.r8(BANDS + c)) && s8(bl) < s8(m.r8(0xC_23EC + c)) {
                    let mut e = ((bl & 0xE0) as u32).wrapping_add(0xC_2BB8);
                    for k in 1..0x21u32 {
                        let p = m.r8(e + 1);
                        if p != 0xFF && s8(r) < s8(p) {
                            m.w8(t, m.r8(t) | (k * 4) as u8);
                            break;
                        }
                        e += 1;
                    }
                }
            }
            edi = edi.wrapping_add(1);
        }
        edi = edi.wrapping_add(0x80);
    }
}

/// C3EFE: the tiles from the kinds (see the module doc).
pub fn tiles(m: &mut Machine) {
    let (kinds, tiles) = (m.r32(KINDS), m.r32(TILES));
    let blend = |m: &Machine, a: u32| m.r8(0xC_2362 + (m.r8(a) & 0x3F) as u32);
    let mut repeats = 0u32;
    let mut bh = 0u32;
    while bh != 0xFF {
        let mut bl = 0u32;
        while bl != 0xFF {
            let e = (bh << 8) | bl;
            let k = kinds.wrapping_add(e);
            let t = tiles.wrapping_add(e);
            m.w8(t, m.r8(t) & 0xFC);
            let a = blend(m, k);
            let mut again = false;
            if s8(a) >= 0 {
                let mut eax = (a as u32) << 4;
                let d1 = blend(m, k.wrapping_add(0x100));
                if d1 != 0xFF {
                    eax = eax.wrapping_add(d1.wrapping_shl(2) as u32);
                    let d2 = blend(m, k.wrapping_add(1));
                    if d2 != 0xFF {
                        eax = eax.wrapping_add(d2 as u32);
                        let d3 = blend(m, k.wrapping_add(0x101));
                        if d3 != 0xFF {
                            eax = eax.wrapping_add((d3 as u32) << 6);
                            let cl = m.r8(0x15_3A00u32.wrapping_add(eax));
                            if cl == 0xFE {
                                m.w8(k.wrapping_add(0x101), m.r8(k.wrapping_add(1)));
                                again = true;
                            } else if cl != 0xFF {
                                m.w8(k, cl);
                                m.w8(t, m.r8(0x15_3B00u32.wrapping_add(eax)));
                            }
                        }
                    }
                }
            }
            if again {
                repeats += 1;
                if repeats > REPEAT_LIMIT {
                    m.bound_stop();
                    return;
                }
                continue;
            }
            bl += 1;
        }
        bh += 1;
    }
}

/// C3FCB: heights' bit 7 where the square's diagonals differ.
pub fn diagonals(m: &mut Machine) {
    // (the terrain mode's levels where it shapes: relief.rs)
    let base = m.r32(HEIGHTS);
    let relief = crate::relief::map_levels(m);
    // (past the map's last row the original reads on into what follows)
    let lvl = |m: &Machine, a: u32| match relief.as_ref().and_then(|r| r.get(a.wrapping_sub(base) as usize)) {
        Some(&l) => l as i32 as u32,
        None => m.r32(0xC_29B8 + ((m.r8(a) & 0x7F) as u32) * 4),
    };
    let mut row = m.r32(HEIGHTS);
    for _ in 0..0x100 {
        let mut p = row;
        for _ in 0..0x100 {
            let a = lvl(m, p).wrapping_sub(lvl(m, p + 1));
            let b = lvl(m, p + 0x100).wrapping_sub(lvl(m, p + 0x101));
            let mut set = a != b;
            if !set {
                let a = lvl(m, p).wrapping_sub(lvl(m, p + 0x100));
                let b = lvl(m, p + 1).wrapping_sub(lvl(m, p + 0x101));
                set = a != b;
            }
            if set {
                m.w8(p, m.r8(p) | 0x80);
            }
            p = p.wrapping_add(1);
        }
        row = row.wrapping_add(0x100);
    }
}
