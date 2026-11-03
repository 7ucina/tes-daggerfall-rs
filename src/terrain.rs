//! XnGine's outdoor ground pass 13E600 (the frame calls it outdoors after
//! the location under the player is found, frame.rs's `camera`): the 32 x
//! 32 cells around the camera into the S-buffer, and the cells' flats into
//! the flats queue. Not the sky: nothing here reads sky art.
//!
//! - **137657** (with 1000000h, FF000000h, FF000000h): the view matrix
//!   136E00 (4.28) applied to each axis scaled: [136E48..] x, [136E54..] y,
//!   [136E60..] z (13758A, flats::rotate).
//! - **13E744**: the x and z axes times [138500] / 1000000h into 138520..
//!   (the texture steps), then each of the nine axis dwords rounded and
//!   shifted down 8 (`sar`).
//! - **13E84F**: the 128 height levels [C29B8..] less the eye's y
//!   ([C23C8], negated) along the y axis, rounded (`shrd` 8) into 137900
//!   (x), 137D00 (y), 138100 (z), each twice (the copies at +200h let a
//!   height byte above 7Fh index past the 128).
//! - **13E8C8**: the grid. The first corner is the camera's offset in its
//!   cell (the low bytes of [C23C4] and [C23CC]) 16 cells back, through
//!   the view matrix; the map index the camera's cell less 10h each way
//!   (x from [C23C4] >> 8, z from ([C23D4] - [C23CC]) >> 8). Per cell the
//!   corner less its height's level (the height map [C28BC]): kept when z
//!   is above -12C00h - x and y (138578, 13B578) and in view space (x times
//!   [CEA78], y times [CEA80], over 4000h) into CEAC0.., its outcode
//!   (poly::outcode's, with the height byte's bit 7 kept) and, inside, its
//!   projection into D1AC0..; the flags byte D4AC1 (the outcode, or the
//!   height | 10h for a corner behind), D4AC2 the rotation map [C28C4],
//!   D4AC0 the tile map [C28C0]. The corner positions run in the
//!   instructions' immediates (13E9B7.., stepped by the axes patched into
//!   13EAC8.. / 13EAF7..; the row's end 13EAE7, the grid's 13EB16).
//! - **13E69C** (with [C287D] above 1): each cell in view whose tile
//!   byte's top six bits are 1..21h becomes a flat (154DA5: a surface with the view-space
//!   position, the flat ([C287D] << 7 | tile) - 1, into the flats queue
//!   while it holds 200h).
//! - **13EFD7**: the texture origins (13F3C1), the ground's texture file
//!   [C287F] (135D00 with picture 0: the carry ends the pass, its carry
//!   skipping the lights), then each of 31 x 31 cells: with the height
//!   byte's bit 7 two triangles (corners 0, +180h, +18Ch and 0, +18Ch, +0Ch),
//!   else a quad (0, +180h, +18Ch, +0Ch), each unless all its corners are
//!   outside one plane. A surface gets the drawer [12A019] (patched into
//!   13F06A..), the texture steps and origin by the rotation byte's top
//!   two bits and the tile's bits 0-1 (the routine tables 138538/138558),
//!   the record (135D00 of the file and the rotation byte's low 6 bits),
//!   the plane (13EB21 / 13EC22: refused when it faces away), then spans:
//!   all corners inside through the walker (15B9A0, the static lists
//!   [1592A0]/[1592A4]), else clipped (1585C0: the clipper 158678 then the
//!   projection with 1585C0's own patched immediates). The texture origin
//!   [C28DC] steps down 3E00h a cell (back at the row's end), [C28E4] a row.
//! - **13E63C**: the scene's kind-8 lights (at most 20h of [13690D]) into
//!   view space in the list at [CEA68], closed with -1.
//!
//! Divisions follow the game's divide-error handler (0). Register-level
//! transliterations: each compare in its signed form, the jumps on an
//! `add`/`sub` read from the exact result.

use crate::flats::rotate;
use crate::machine::Machine;
use crate::poly::{self, idiv64, transform, udiv64};
use crate::spans;

/// The camera: x, y (the eye), z, and the map's z origin.
const CAM_X: u32 = 0xC_23C4;
const CAM_Y: u32 = 0xC_23C8;
const CAM_Z: u32 = 0xC_23CC;
const ORIGIN_Z: u32 = 0xC_23D4;
/// The maps (64 KB each, by z << 8 | x): heights, tiles, rotations.
pub const HEIGHTS: u32 = 0xC_28BC;
pub const TILES: u32 = 0xC_28C0;
pub const ROTATIONS: u32 = 0xC_28C4;
/// The 128 height levels.
pub const LEVELS: u32 = 0xC_29B8;
/// The flats' kind (above 1: the tiles' flats) and the texture file.
pub const FLAT_KIND: u32 = 0xC_287D;
pub const FILE: u32 = 0xC_287F;
/// The texture origins.
pub const TEX_U: u32 = 0xC_28DC;
pub const TEX_V: u32 = 0xC_28E4;
/// The view matrix and the scaled axes (nine dwords) 137657 makes.
const MATRIX: u32 = 0x13_6E00;
const AXES: u32 = 0x13_6E48;
const AXIS_ARGS: u32 = 0x13_6E84;
/// The texture scale and the six texture steps.
const SCALE: u32 = 0x13_8500;
const STEPS: u32 = 0x13_8520;
/// The height levels along the y axis (x, y, z; 200h bytes each, twice).
const LEVEL_X: u32 = 0x13_7900;
const LEVEL_Y: u32 = 0x13_7D00;
const LEVEL_Z: u32 = 0x13_8100;
/// Per corner (12 bytes, by cell offset): x and y before the view's
/// scale; then poly's arrays (view space, projection, flags).
const GRID_X: u32 = 0x13_8578;
const GRID_Y: u32 = 0x13_B578;
const VIEW: u32 = poly::VIEW;
const PROJ: u32 = poly::PROJ;
const TILE: u32 = 0xD_4AC0;
const FLAGS: u32 = 0xD_4AC1;
const ROT: u32 = 0xD_4AC2;
/// The plane's edge vectors (13EB21 keeps them here).
const EDGE: u32 = 0x12_028C;
/// The flats queue's end and count.
const FLAT_END: u32 = 0x15_4C44;
const FLAT_COUNT: u32 = 0x15_4C48;
/// The scene's lights (1Dh bytes each) and their count.
const LIGHTS: u32 = 0x13_6540;
const LIGHT_COUNT: u32 = 0x13_690D;
const LIGHT_LIST: u32 = 0xC_EA68;
/// The ground's first drawer.
const DRAWER: u32 = 0x12_A019;
/// The walker's static lists for three and four corners.
const LIST3: u32 = 0x15_92A0;
const LIST4: u32 = 0x15_92A4;

/// The patched immediates (see the module doc).
pub mod imm {
    pub const ROW_X: u32 = 0x13_E98A;
    pub const ROW_Y: u32 = 0x13_E994;
    pub const ROW_Z: u32 = 0x13_E99E;
    pub const X: u32 = 0x13_E9B7;
    pub const Y: u32 = 0x13_E9BE;
    pub const Z: u32 = 0x13_E9C3;
    pub const STEP_X: u32 = 0x13_EAC8;
    pub const STEP_Y: u32 = 0x13_EAD2;
    pub const STEP_Z: u32 = 0x13_EADC;
    pub const ROW_END: u32 = 0x13_EAE7;
    pub const ROW_STEP_X: u32 = 0x13_EAF7;
    pub const ROW_STEP_Y: u32 = 0x13_EB01;
    pub const ROW_STEP_Z: u32 = 0x13_EB0B;
    pub const GRID_END: u32 = 0x13_EB16;
    /// 13E8C8's projection: x scale, x centre, y scale, y centre (the
    /// view's set-up patches them).
    pub const P_XS: u32 = 0x13_EA75;
    pub const P_XC: u32 = 0x13_EA7D;
    pub const P_YS: u32 = 0x13_EA8D;
    pub const P_YC: u32 = 0x13_EA95;
    /// 1585C0's.
    pub const C_XS: u32 = 0x15_8608;
    pub const C_XC: u32 = 0x15_8610;
    pub const C_YS: u32 = 0x15_861E;
    pub const C_YC: u32 = 0x15_8626;
    /// 13EFD7's drawers (first triangle, second, quad) and files.
    pub const DRAWER_A: u32 = 0x13_F06A;
    pub const DRAWER_B: u32 = 0x13_F0E3;
    pub const DRAWER_Q: u32 = 0x13_F182;
    pub const FILE_A: u32 = 0x13_F0A2;
    pub const FILE_B: u32 = 0x13_F11B;
    pub const FILE_Q: u32 = 0x13_F1BA;
}

/// What the pass can't do itself.
pub trait TerrainHooks {
    /// 135D00: the picture record of texture file `file`, picture `index`
    /// (EBX -1): EAX and the carry.
    fn picture(&mut self, m: &mut Machine, file: u32, index: u32) -> (u32, bool);
}

/// One-operand `imul`: EDX:EAX = a x b, signed.
fn imul(a: u32, b: u32) -> (u32, u32) {
    let p = (a as i32 as i64).wrapping_mul(b as i32 as i64) as u64;
    (p as u32, (p >> 32) as u32)
}

fn hi(a: u32, b: u32) -> u32 {
    imul(a, b).1
}

fn gt(a: u32, b: u32) -> bool {
    (a as i32) > (b as i32)
}

fn lt(a: u32, b: u32) -> bool {
    (a as i32) < (b as i32)
}

/// The map index of the grid's first cell: the camera's cell less 10h in
/// x and z (each a byte).
fn first_cell(m: &Machine) -> u32 {
    let ah = ((m.r32(ORIGIN_Z).wrapping_sub(m.r32(CAM_Z)) >> 8) as u8).wrapping_sub(0x10);
    let bl = ((m.r32(CAM_X) as i32 >> 8) as u8).wrapping_sub(0x10);
    (ah as u32) << 8 | bl as u32
}

/// The next cell along x (the low byte wraps on its own).
fn next_x(idx: u32) -> u32 {
    (idx & 0xFF00) | (idx.wrapping_add(1) & 0xFF)
}

/// The next row: z on one, x back 20h (each a byte).
fn next_row(idx: u32) -> u32 {
    (idx.wrapping_add(0x100) & 0xFF00) | (idx.wrapping_sub(0x20) & 0xFF)
}

/// 137657 (EAX 1000000h, EDX = EBX = FF000000h, ECX 136E00).
fn axes(m: &mut Machine) {
    m.w32(AXIS_ARGS, 0x100_0000);
    m.w32(AXIS_ARGS + 4, 0xFF00_0000);
    m.w32(AXIS_ARGS + 8, 0xFF00_0000);
    for k in 0..3u32 {
        let mut v = [0u32; 3];
        v[k as usize] = m.r32(AXIS_ARGS + 4 * k);
        let (a, d, b) = rotate(m, v[0], v[1], v[2], MATRIX);
        let at = AXES + 12 * k;
        m.w32(at, a);
        m.w32(at + 4, d);
        m.w32(at + 8, b);
    }
}

/// 13E744: the texture steps, then the axes rounded down 8 bits.
fn steps(m: &mut Machine) {
    for (k, src) in [0u32, 4, 8, 0x18, 0x1C, 0x20].into_iter().enumerate() {
        let (lo, hi) = imul(m.r32(AXES + src), m.r32(SCALE));
        m.w32(STEPS + 4 * k as u32, idiv64(hi, lo, 0x100_0000));
    }
    for k in 0..9u32 {
        let a = AXES + 4 * k;
        let v = m.r32(a).wrapping_add(0x80);
        m.w32(a, (v as i32 >> 8) as u32);
    }
}

/// 13E84F: the height levels along the y axis.
fn levels(m: &mut Machine) {
    for i in 0..0x80u32 {
        let v = along_y(m, m.r32(LEVELS + 4 * i));
        for (k, (a, b)) in [(LEVEL_X, LEVEL_X + 0x200), (LEVEL_Y, LEVEL_Y + 0x200), (LEVEL_Z, LEVEL_Z + 0x200)].into_iter().enumerate() {
            m.w32(a + 4 * i, v[k]);
            m.w32(b + 4 * i, v[k]);
        }
    }
}

/// A level less the eye's y along the y axis, rounded (13E84F's x, y, z).
fn along_y(m: &Machine, level: u32) -> [u32; 3] {
    let h = level.wrapping_neg().wrapping_sub(m.r32(CAM_Y));
    std::array::from_fn(|k| {
        let (lo, hi) = imul(m.r32(AXES + 0xC + 4 * k as u32), h);
        let (lo, c) = lo.overflowing_add(0x80);
        let hi = hi.wrapping_add(c as u32);
        (lo >> 8) | (hi << 24)
    })
}

/// 13E8C8: the grid's corners. None where the original faults.
fn grid(m: &mut Machine) -> Option<()> {
    let x = ((m.r32(CAM_X) & 0xFF).wrapping_neg().wrapping_sub(0x1000)) << 8;
    let z = ((m.r32(CAM_Z).wrapping_neg() & 0xFF).wrapping_add(0x1000)) << 8;
    let (a, d, b) = rotate(m, x, 0, z, MATRIX);
    m.w32(imm::ROW_X, a);
    m.w32(imm::ROW_Y, d);
    m.w32(imm::ROW_Z, b);
    m.w32(imm::STEP_X, m.r32(AXES));
    m.w32(imm::STEP_Y, m.r32(AXES + 4));
    m.w32(imm::STEP_Z, m.r32(AXES + 8));
    m.w32(imm::ROW_STEP_X, m.r32(AXES + 0x18));
    m.w32(imm::ROW_STEP_Y, m.r32(AXES + 0x1C));
    m.w32(imm::ROW_STEP_Z, m.r32(AXES + 0x20));
    let mut idx = first_cell(m);
    let mut edi = 0u32;
    m.w32(imm::GRID_END, 0x3000);
    loop {
        // 13E984
        m.w32(imm::X, m.r32(imm::ROW_X));
        m.w32(imm::Y, m.r32(imm::ROW_Y));
        m.w32(imm::Z, m.r32(imm::ROW_Z));
        m.w32(imm::ROW_END, edi.wrapping_add(0x180));
        loop {
            // 13E9AD
            if m.faulted() {
                return None;
            }
            let h = m.r8(idx.wrapping_add(m.r32(HEIGHTS))) as u32;
            // (the terrain mode's level where it shapes: relief.rs)
            let l = match crate::relief::at_index(m, idx & 0xFFFF) {
                Some(l) => along_y(m, l as u32),
                None => [m.r32(h * 4 + LEVEL_X), m.r32(h * 4 + LEVEL_Y), m.r32(h * 4 + LEVEL_Z)],
            };
            let x = m.r32(imm::X).wrapping_sub(l[0]);
            let y = m.r32(imm::Y).wrapping_sub(l[1]);
            let z = m.r32(imm::Z).wrapping_sub(l[2]);
            let mut cl = h | 0x10;
            if gt(z, 0xFFFE_D400) {
                m.w32(edi.wrapping_add(GRID_X), x);
                m.w32(edi.wrapping_add(GRID_Y), y);
                let (lo, hi_) = imul(x, m.r32(0xC_EA78));
                let vx = (lo >> 14) | (hi_ << 18);
                m.w32(edi.wrapping_add(VIEW), vx);
                let (lo, hi_) = imul(y, m.r32(0xC_EA80));
                let vy = (hi_ << 18) | (lo >> 14);
                m.w32(edi.wrapping_add(VIEW + 4), vy);
                m.w32(edi.wrapping_add(VIEW + 8), z);
                cl &= 0x80;
                if lt(z, m.r32(poly::NEAR)) {
                    cl |= 0x10;
                }
                if gt(z, m.r32(poly::FAR)) {
                    cl |= 0x20;
                }
                if gt(vx, z) {
                    cl |= 2;
                }
                if gt(vy, z) {
                    cl |= 4;
                }
                let nz = z.wrapping_neg();
                if lt(vx, nz) {
                    cl |= 1;
                }
                if lt(vy, nz) {
                    cl |= 8;
                }
                if cl & 0x7F == 0 {
                    let w = udiv64(0x100, 0, z);
                    m.w32(edi.wrapping_add(PROJ + 8), w);
                    let px = hi(vx.wrapping_mul(m.r32(imm::P_XS)), w).wrapping_add(m.r32(imm::P_XC)) >> 3;
                    m.w32(edi.wrapping_add(PROJ), px);
                    let py = hi(vy.wrapping_mul(m.r32(imm::P_YS)), w).wrapping_add(m.r32(imm::P_YC)) >> 8;
                    m.w32(edi.wrapping_add(PROJ + 4), py);
                }
            }
            // 13EAA2
            let ch = m.r8(m.r32(ROTATIONS).wrapping_add(idx)) as u32;
            m.w16(edi.wrapping_add(FLAGS), (ch << 8 | (cl & 0xFF)) as u16);
            let t = m.r8(m.r32(TILES).wrapping_add(idx));
            m.w8(edi.wrapping_add(TILE), t);
            for (a, s) in [(imm::X, imm::STEP_X), (imm::Y, imm::STEP_Y), (imm::Z, imm::STEP_Z)] {
                let v = m.r32(a).wrapping_add(m.r32(s));
                m.w32(a, v);
            }
            edi = edi.wrapping_add(0xC);
            idx = next_x(idx);
            if edi == m.r32(imm::ROW_END) {
                break;
            }
        }
        for (a, s) in [(imm::ROW_X, imm::ROW_STEP_X), (imm::ROW_Y, imm::ROW_STEP_Y), (imm::ROW_Z, imm::ROW_STEP_Z)] {
            let v = m.r32(a).wrapping_add(m.r32(s));
            m.w32(a, v);
        }
        idx = next_row(idx);
        if m.faulted() {
            return None;
        }
        if edi == m.r32(imm::GRID_END) {
            return Some(());
        }
    }
}

/// 154DA5: a flat at view-space (x, y, z), `id` its flat, into a new
/// surface and the flats queue (keyed by -z) while the count is at most
/// 200h.
fn flat(m: &mut Machine, x: u32, y: u32, z: u32, id: u32) {
    let n = m.r32(FLAT_COUNT).wrapping_add(1);
    m.w32(FLAT_COUNT, n);
    if gt(n, 0x200) {
        return;
    }
    let edi = m.r32(poly::SURFACE);
    m.w32(poly::SURFACE, edi.wrapping_add(0x64));
    m.w32(edi, id);
    m.w32(edi.wrapping_add(0x4C), 0);
    m.w32(edi.wrapping_add(0x14), 4);
    m.w32(edi.wrapping_add(0x50), x);
    m.w32(edi.wrapping_add(0x54), y);
    m.w32(edi.wrapping_add(0x58), z);
    m.w32(edi.wrapping_add(4), 0);
    m.w32(edi.wrapping_add(0x44), 0x100);
    let esi = m.r32(FLAT_END);
    m.w32(FLAT_END, esi.wrapping_add(8));
    m.w32(esi.wrapping_add(4), edi);
    m.w32(esi, z.wrapping_neg());
}

/// 13E69C: the tiles' flats. None where the original faults.
fn flats(m: &mut Machine) -> Option<()> {
    if m.r16(FLAT_KIND) <= 1 {
        return Some(());
    }
    let mut idx = first_cell(m);
    let mut edi = 0u32;
    for _ in 0..0x20 {
        for _ in 0..0x20 {
            if m.faulted() {
                return None;
            }
            let t = (m.r8(idx.wrapping_add(m.r32(TILES))) >> 2) as u32;
            if t != 0 && t <= 0x21 && m.r8(edi + FLAGS) & 0x10 == 0 && m.r8(edi + FLAGS) & 0x20 == 0 {
                let id = (t | (m.r16(FLAT_KIND) as u32) << 7).wrapping_sub(1);
                let (x, y, z) = (m.r32(edi + VIEW), m.r32(edi + VIEW + 4), m.r32(edi + VIEW + 8));
                flat(m, x, y, z, id);
            }
            idx = next_x(idx);
            edi += 0xC;
        }
        idx = (idx.wrapping_add(0x100) & 0xFF00) | (idx.wrapping_sub(0x20) & 0xFF);
    }
    Some(())
}

/// 13F3C1: the texture origins [C28DC]/[C28E4] from the camera's offset
/// in its cell, then the steps divided by [CEA38] / [CEA40] << 11 (z's
/// rounded down 11 bits).
fn origins(m: &mut Machine) {
    let x = ((m.r32(CAM_X) & 0xFF).wrapping_neg().wrapping_sub(0x1000)) << 18;
    let z = ((m.r32(CAM_Z).wrapping_neg() & 0xFF).wrapping_add(0x1000)) << 18;
    let (a, d, b) = rotate(m, x, 0, z, MATRIX);
    for (dst, src) in [(TEX_U, STEPS), (TEX_V, STEPS + 0xC)] {
        let p = |k: u32, v: u32| (m.r32(src + 4 * k) as i32 as i64).wrapping_mul(v as i32 as i64);
        let s = p(0, a).wrapping_add(p(1, d)).wrapping_add(p(2, b));
        let hi_ = ((s as u64) >> 32) as u32;
        m.w32(dst, ((hi_.wrapping_neg() as i32 >> 8) as u32).wrapping_add(0x100));
    }
    for (by, regs) in [(0xC_EA38, [STEPS, STEPS + 0xC]), (0xC_EA40, [STEPS + 4, STEPS + 0x10])] {
        let d = m.r32(by) << 11;
        for a in regs {
            let v = m.r32(a);
            m.w32(a, idiv64((v as i32 >> 31) as u32, v, d));
        }
    }
    for a in [STEPS + 8, STEPS + 0x14] {
        let v = m.r32(a).wrapping_add(0x400);
        m.w32(a, (v as i32 >> 11) as u32);
    }
}

/// One of the texture routines of 138538/138558 on the surface at `edi`.
/// None for an address that isn't one of them (not modelled).
fn orient(m: &mut Machine, routine: u32, edi: u32) -> Option<()> {
    // (the steps, their place, the origin, negated, the origin's word)
    let (src, at, origin, neg, word) = match routine {
        0x13_F4CC => (STEPS, 0x24, TEX_U, false, false),
        0x13_F4F4 => (STEPS + 0xC, 0x24, TEX_V, false, false),
        0x13_F51C => (STEPS, 0x24, TEX_U, true, false),
        0x13_F550 => (STEPS + 0xC, 0x24, TEX_V, true, false),
        0x13_F584 => (STEPS + 0xC, 0x30, TEX_V, false, true),
        0x13_F5AC => (STEPS, 0x30, TEX_U, false, true),
        0x13_F5D4 => (STEPS + 0xC, 0x30, TEX_V, true, true),
        0x13_F608 => (STEPS, 0x30, TEX_U, true, true),
        _ => {
            m.bound_stop();
            return None;
        }
    };
    for k in 0..3u32 {
        let v = m.r32(src + 4 * k);
        m.w32(edi.wrapping_add(at + 4 * k), if neg { v.wrapping_neg() } else { v });
    }
    let o = m.r32(origin);
    let o = if neg { o.wrapping_neg().wrapping_add(0x4000) } else { o };
    if word {
        m.w16(edi.wrapping_add(0x1A), o as u16);
    } else {
        m.w32(edi.wrapping_add(0x18), o);
    }
    Some(())
}

/// The surface at [CEA64] for the cell at `esi`: its drawer, texture
/// steps and origin, and picture record.
fn surface(m: &mut Machine, h: &mut impl TerrainHooks, esi: u32, drawer: u32, file: u32) -> Option<u32> {
    let edi = m.r32(poly::SURFACE);
    m.w32(edi.wrapping_add(0x3C), m.r32(drawer));
    let dl = m.r8(esi + ROT);
    let bl = m.r8(esi + TILE) as u32;
    let eax = ((dl >> 3) & 0xF8) as u32;
    let r = m.r32(0x13_8538 + eax + (bl & 1) * 4);
    orient(m, r, edi)?;
    let bl = m.r8(esi + TILE) as u32;
    let r = m.r32(0x13_8558 + eax + (bl & 2) * 2);
    orient(m, r, edi)?;
    if m.faulted() {
        return None;
    }
    let (rec, _) = h.picture(m, m.r32(file), (dl & 0x3F) as u32);
    m.w32(edi.wrapping_add(0x40), rec);
    Some(edi)
}

/// 13EB21 (`a` 180h, `b` 18Ch, `c` 180h) and 13EC22 (0Ch, 0Ch, 18Ch): the
/// plane of corners 0, a and b - c into the surface (+50h..+58h), and
/// unless it faces away (true: the carry) the depth gradient (+5Ch and
/// [15B980]), the light list (+14h) and +4 = 1.
fn plane(m: &mut Machine, esi: u32, edi: u32, a: u32, b: u32, c: u32) -> bool {
    let v = |m: &Machine, k: u32, o: u32| m.r32(esi + o + [GRID_X, GRID_Y, VIEW + 8][k as usize]);
    let ebp = v(m, 0, a).wrapping_sub(v(m, 0, 0)) << 4;
    let edx = v(m, 1, a).wrapping_sub(v(m, 1, 0)) << 4;
    let ecx = v(m, 2, a).wrapping_sub(v(m, 2, 0)) << 4;
    m.w32(EDGE, edx);
    m.w32(EDGE + 4, ecx);
    let eax = v(m, 0, b).wrapping_sub(v(m, 0, c)) << 4;
    let edx = v(m, 1, b).wrapping_sub(v(m, 1, c)) << 4;
    let ebx = v(m, 2, b).wrapping_sub(v(m, 2, c)) << 4;
    m.w32(EDGE + 8, eax);
    m.w32(EDGE + 0xC, edx);
    m.w32(EDGE + 0x10, ebx);
    let nc = hi(eax, ecx).wrapping_sub(hi(ebp, ebx));
    let nb = hi(ebp, m.r32(EDGE + 0xC)).wrapping_sub(hi(m.r32(EDGE), m.r32(EDGE + 8)));
    let na = hi(m.r32(EDGE), m.r32(EDGE + 0x10)).wrapping_sub(hi(m.r32(EDGE + 4), m.r32(EDGE + 0xC)));
    m.w32(edi.wrapping_add(0x54), nc);
    m.w32(edi.wrapping_add(0x58), nb);
    m.w32(edi.wrapping_add(0x50), na);
    let num = na.wrapping_mul(4);
    let s = nb.wrapping_mul(v(m, 2, 0)).wrapping_add(na.wrapping_mul(v(m, 0, 0)));
    let t = nc.wrapping_mul(v(m, 1, 0));
    if s as i32 as i64 + t as i32 as i64 >= 0 {
        return true;
    }
    let (lo, hi_) = imul(num, m.r32(0xC_EA3C));
    let q = idiv64(hi_, lo, s.wrapping_add(t));
    m.w32(edi.wrapping_add(0x5C), q);
    let list = m.r32(LIGHT_LIST);
    m.w32(spans::GRAD, q);
    m.w32(edi.wrapping_add(0x14), list);
    m.w32(edi.wrapping_add(4), 1);
    false
}

/// The polygon of the corners at `offs` from `esi`, all inside: their
/// projections into the ring and through the walker from the topmost
/// (13ED23, 13EDCD, 13F2B7).
fn projected(m: &mut Machine, esi: u32, offs: &[u32], list: u32) -> Option<()> {
    m.w8(spans::EDGES, offs.len() as u8);
    let mut top = 0;
    let mut ebp = 0;
    for (i, o) in offs.iter().enumerate() {
        let p = esi + o + PROJ;
        let r = spans::RING + 0x10 * i as u32;
        m.w32(r, m.r32(p));
        let y = m.r32(p + 4);
        m.w32(r + 4, y);
        m.w32(r + 8, m.r32(p + 8));
        if i == 0 {
            top = y;
        } else if !gt(y, top) {
            top = y;
            ebp = 4 * i as u32;
        }
    }
    let list = ebp.wrapping_add(m.r32(list));
    if m.faulted() {
        return None;
    }
    spans::walk(m, top, list)
}

/// 1585C0: the ring's `bytes` of corners clipped (158678), projected with
/// 1585C0's immediates and walked from the topmost.
fn clipped(m: &mut Machine, bytes: u32) -> Option<()> {
    m.w32(poly::SRC, spans::RING);
    m.w32(poly::DST, spans::RING + 0x200);
    m.w32(poly::END, spans::RING + bytes);
    if !poly::clip(m)? {
        return Some(());
    }
    let mut esi = m.r32(poly::SRC);
    let mut top = 0x7FFF_FFFFu32;
    let (mut ecx, mut ebp) = (0u32, 0u32);
    loop {
        let w = udiv64(0x100, 0, m.r32(esi.wrapping_add(8)));
        m.w32(esi.wrapping_add(8), w);
        let x = hi(m.r32(esi).wrapping_mul(m.r32(imm::C_XS)), w).wrapping_add(m.r32(imm::C_XC)) >> 3;
        m.w32(esi, x);
        let y = hi(m.r32(esi.wrapping_add(4)).wrapping_mul(m.r32(imm::C_YS)), w).wrapping_add(m.r32(imm::C_YC)) >> 8;
        m.w32(esi.wrapping_add(4), y);
        esi = esi.wrapping_add(0x10);
        if !gt(y, top) {
            top = y;
            ebp = ecx;
        }
        ecx = ecx.wrapping_add(1);
        if m.faulted() {
            return None;
        }
        if esi == m.r32(poly::END) {
            break;
        }
    }
    m.w8(spans::EDGES, ecx as u8);
    let at = ecx.wrapping_mul(4);
    let mut list = (ebp << 2).wrapping_add(m.r32(at.wrapping_add(spans::LISTS)));
    if m.r32(poly::SRC) != spans::RING {
        list = list.wrapping_sub(m.r32(at.wrapping_add(spans::LISTS))).wrapping_add(m.r32(at.wrapping_add(poly::LISTS2)));
    }
    if m.faulted() {
        return None;
    }
    spans::walk(m, top, list)
}

/// 13ED23 / 13EE77 / 13EDCD / 13EF27: the polygon of the corners at `offs`
/// (0 first) from `esi` on the surface at `edi` (13ED23/13EE77 the first
/// triangle unclipped/clipped, 13EDCD/13EF27 the second; the quad inline in
/// 13EFD7): its plane (corners b, c as `plane` takes them), then
/// spans - projected when no corner is outside (`bx` the outcodes' AND
/// and OR), else clipped - and the surface taken.
fn polygon(m: &mut Machine, esi: u32, edi: u32, offs: &[u32], abc: (u32, u32, u32), bx: u16) -> Option<()> {
    let clip = bx >> 8 != 0;
    if clip {
        m.w16(poly::FLAGS, bx);
    }
    if plane(m, esi, edi, abc.0, abc.1, abc.2) {
        return Some(());
    }
    if clip {
        for (i, o) in offs.iter().enumerate() {
            let r = spans::RING + 0x10 * i as u32;
            m.w32(r, m.r32(esi + o + VIEW));
            m.w32(r + 4, m.r32(esi + o + VIEW + 4));
            m.w32(r + 8, m.r32(esi + o + VIEW + 8));
            m.w8(r + 0xC, m.r8(esi + o + FLAGS));
        }
        clipped(m, 0x10 * offs.len() as u32)?;
    } else {
        projected(m, esi, offs, if offs.len() == 3 { LIST3 } else { LIST4 })?;
    }
    let s = m.r32(poly::SURFACE);
    m.w32(poly::SURFACE, s.wrapping_add(0x64));
    Some(())
}

/// 13EFD7: the cells' polygons. Some(true): the texture file's record
/// failed (the carry). None where the original faults.
fn cells(m: &mut Machine, h: &mut impl TerrainHooks) -> Option<bool> {
    origins(m);
    let file = m.r16(FILE) as u32;
    m.w32(imm::FILE_A, file);
    m.w32(imm::FILE_B, file);
    m.w32(imm::FILE_Q, file);
    if m.faulted() {
        return None;
    }
    if h.picture(m, file, 0).1 {
        return Some(true);
    }
    let d = m.r32(DRAWER);
    m.w32(imm::DRAWER_A, d);
    m.w32(imm::DRAWER_B, d);
    m.w32(imm::DRAWER_Q, d);
    let mut esi = 0u32;
    for _ in 0..0x1F {
        let u = m.r32(TEX_U);
        for _ in 0..0x1F {
            if m.faulted() {
                return None;
            }
            let f = m.r8(esi + FLAGS);
            let mut lo = f & 0x7F;
            let mut hi_ = f & 0x7F;
            let fold = |lo: &mut u8, hi_: &mut u8, c: u8| {
                *lo &= c;
                *hi_ |= c;
            };
            if f & 0x80 != 0 {
                fold(&mut lo, &mut hi_, m.r8(esi + 0x18C + FLAGS));
                let (mut l1, mut h1) = (lo, hi_);
                fold(&mut l1, &mut h1, m.r8(esi + 0x180 + FLAGS));
                if l1 & 0x7F == 0 {
                    let edi = surface(m, h, esi, imm::DRAWER_A, imm::FILE_A)?;
                    let bx = ((h1 & 0x7F) as u16) << 8 | l1 as u16;
                    polygon(m, esi, edi, &[0, 0x180, 0x18C], (0x180, 0x18C, 0x180), bx)?;
                }
                let (mut l2, mut h2) = (lo, hi_);
                fold(&mut l2, &mut h2, m.r8(esi + 0xC + FLAGS));
                if l2 & 0x7F == 0 {
                    let edi = surface(m, h, esi, imm::DRAWER_B, imm::FILE_B)?;
                    let bx = ((h2 & 0x7F) as u16) << 8 | l2 as u16;
                    polygon(m, esi, edi, &[0, 0x18C, 0xC], (0xC, 0xC, 0x18C), bx)?;
                }
            } else {
                for o in [0x180, 0x18C, 0xC] {
                    fold(&mut lo, &mut hi_, m.r8(esi + o + FLAGS));
                }
                if lo & 0x7F == 0 {
                    let edi = surface(m, h, esi, imm::DRAWER_Q, imm::FILE_Q)?;
                    let bx = ((hi_ & 0x7F) as u16) << 8 | lo as u16;
                    polygon(m, esi, edi, &[0, 0x180, 0x18C, 0xC], (0x180, 0x18C, 0x180), bx)?;
                }
            }
            esi += 0xC;
            m.w32(TEX_U, m.r32(TEX_U).wrapping_sub(0x3E00));
        }
        m.w32(TEX_U, u);
        esi += 0xC;
        m.w32(TEX_V, m.r32(TEX_V).wrapping_sub(0x3E00));
    }
    Some(false)
}

/// 13E63C: the kind-8 lights into view space in the list at [CEA68]
/// (+0 the light, +4.. its position, +10h its strength negated), then -1.
/// None where the original faults.
fn lights(m: &mut Machine) -> Option<()> {
    let mut n = m.r32(LIGHT_COUNT);
    let mut edi = m.r32(LIGHT_LIST);
    if n != 0 {
        if gt(n, 0x20) {
            n = 0x20;
        }
        let mut esi = LIGHTS;
        loop {
            if m.faulted() {
                return None;
            }
            if m.r32(esi.wrapping_add(0x18)) == 8 {
                let (x, y, z) = (m.r32(esi), m.r32(esi.wrapping_add(4)), m.r32(esi.wrapping_add(8)));
                let (x, y, z) = transform(m, x, y, z, MATRIX);
                m.w32(edi.wrapping_add(4), x);
                m.w32(edi.wrapping_add(8), y);
                m.w32(edi.wrapping_add(0xC), z);
                m.w32(edi, esi);
                m.w32(edi.wrapping_add(0x10), m.r32(esi.wrapping_add(0xC)).wrapping_neg());
                edi = edi.wrapping_add(0x18);
            }
            esi = esi.wrapping_add(0x1D);
            n = n.wrapping_sub(1);
            if n == 0 {
                break;
            }
        }
    }
    m.w32(edi, 0xFFFF_FFFF);
    m.w32(LIGHT_LIST, edi.wrapping_add(4));
    if m.faulted() {
        return None;
    }
    Some(())
}

/// 13E600: the ground pass (see the module doc). None where the original
/// faults.
pub fn pass(m: &mut Machine, h: &mut impl TerrainHooks) -> Option<()> {
    axes(m);
    steps(m);
    levels(m);
    grid(m)?;
    flats(m)?;
    if !cells(m, h)? {
        lights(m)?;
    }
    if m.faulted() {
        return None;
    }
    Some(())
}
