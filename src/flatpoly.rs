//! XnGine's flat drawer 154E20: one queued flat (a billboard) from its
//! picture to the screen, drawn straight against the S-buffer the span
//! loop has just drawn (flats.rs walks the queue; flatdraw.rs has the
//! span drawers).
//!
//! - **154E20** (EDI the flat): the picture (135D00, a hook: file +0 >> 7,
//!   record +0 & 7Fh, frame +4Ch; the carry is the frame refused), then
//!   +4Ch the shade table by the record's +0Ah (136921..), +40h the
//!   texels, +44h's low word advanced by the frame's +18h, [154C5C] and
//!   [154C54] its height and width, and the corners by the flat's kind
//!   (+14h & 1Fh, the table 153C00): kinds 0-1 154EDC (a flat facing the
//!   eye), 4-7 154FD8 (upright), 2-3 and 8-16 a bare `ret` (the ring and
//!   its outcodes left as they were: kept). The table ends there: kinds
//!   17-31 take the dwords of the flats queue from 153C44 (keys and flat
//!   pointers, or 0) for a routine, and the original runs off into data -
//!   the port stops at the call (`Machine::bound_stop`), as the generators
//!   do, whenever the dword is none of the five routines. Unless all four
//!   corners are outside one plane (the AND [158210]) the first corner,
//!   each coordinate `sar` 3, goes to 120288.., [154C4C] counts the flat,
//!   the flat goes into the immediate at 15526F, +3Ch takes the set-up
//!   drawer 155610 and 158360 draws it.
//! - **154EDC / 154FD8**: half the width (and for 154EDC half the
//!   height) into [154C50]/[154C58]; corner (-w, -h) and (w, -h) through
//!   the heading's x and y columns (1553D8: x, y times 16, the high
//!   dwords of the products with 154C61.. summed) plus the position
//!   +50h.., the other two the first two negated (154FD8: only x, at the
//!   position's height) - the ring 158EA0 in the order 0, 1, 3, 2, each
//!   with its outcode (15830C) folded into [158210]/[158211].
//! - **158360**: clipped if any corner is outside (poly.rs's 158678),
//!   projected through its own immediates (1583AF..), the topmost vertex
//!   found (from row 7FFFh, the first of equal rows), and walked from it
//!   through the static lists 159294/1592FC by 1552A0. A ring whose rows
//!   are all 7FFFh or more takes EBP as the corners or the clipper left it
//!   (kept).
//! - **1552A0**: 15B9A0's edge walk (spans.rs) with its own immediates
//!   (1552E0, 15539D the list pointers, 155373/155379 the x steps, 15537F
//!   the depth step), the destination row's start less one (142950.. +
//!   [143550]) in 155275, after 1550E0 has set up the flat's texture gradients
//!   (+8.., +24h..; the immediates 1550ED.. from the view's set-up) and
//!   two per-row adds (15534F/155353, 155359/15535D: the gradients' row
//!   steps). Per row the span from the right edge to the left one, less
//!   one pixel, goes to 155200.
//! - **155200**: the row's spans in order: the flat's span is drawn
//!   (15526C: `call [esi+3Ch]` at 15527B, flatdraw.rs, any other drawer
//!   to the hook) in the pieces where it is nearer than the spans it
//!   overlaps (a compare at each end, by the span's depth and its
//!   surface's gradient +5Ch). A span list made into a cycle, or a span
//!   past the sentinel's x, takes the original round for ever: the port
//!   stops after ROW_LIMIT visits of 155200 in one call, as the generator
//!   does.
//!
//! The routines keep their per-flat values in their own instructions'
//! immediates, so here as there they are memory. Divisions follow the
//! game's divide-error handler (EAX = EDX = 0).

use crate::flatdraw;
use crate::machine::Machine;
use crate::poly::{self, udiv64};
use crate::render::HEADS;

/// What the flat drawer reaches outside the ported pieces.
pub trait FlatPolyHooks {
    /// 135D00: the picture record of file `file`, record `index`, frame
    /// `frame`; None is the carry (the frame refused).
    fn picture(&mut self, m: &mut Machine, file: u32, index: u32, frame: u32) -> Option<u32>;
    /// A span drawer flatdraw.rs doesn't have: ESI the flat, EDI the
    /// destination, EBP the count, EBX the start x, ECX the depth.
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]);
}

/// The kinds' routines (153C00 + 4 x kind): the corners, facing and
/// upright, and three bare `ret`s.
const KINDS: u32 = 0x15_3C00;
const FACING: u32 = 0x15_4EDC;
const UPRIGHT: u32 = 0x15_4FD8;
const RETS: [u32; 3] = [0x15_4FD4, 0x15_50BC, 0x15_50C0];
/// The ring of corners and the clipper's globals.
const RING: u32 = poly::RING;
const SRC: u32 = poly::SRC;
const DST: u32 = poly::DST;
const END: u32 = poly::END;
const FLAGS: u32 = poly::FLAGS;
/// 154E20's globals: the flats drawn, half the width and the height, the
/// width and the height, the shade tables by the record's +0Ah.
const COUNT: u32 = 0x15_4C4C;
const HALF_W: u32 = 0x15_4C50;
const WIDTH: u32 = 0x15_4C54;
const HALF_H: u32 = 0x15_4C58;
const HEIGHT: u32 = 0x15_4C5C;
const SHADES: u32 = 0x13_6921;
/// The first corner (>> 3) for the gradients.
const CORNER: u32 = 0x12_0288;
/// The heading's x and y columns (flats.rs HEADING).
const HEADING: u32 = crate::flats::HEADING;
/// The patched immediates: the flat (15526F), the destination row
/// (155275), the projection's (1583AF..), the gradients' (1550ED..), the
/// per-row adds' targets and steps, the edge walk's list pointers and
/// steps, the row step (155367: the pitch).
const FLAT: u32 = 0x15_526F;
const ROW_DST: u32 = 0x15_5275;
const PROJ: [u32; 4] = [0x15_83AF, 0x15_83B7, 0x15_83C5, 0x15_83CD];
const GRAD_X: u32 = 0x15_50ED;
const GRAD_Y: u32 = 0x15_50F7;
const ADD_A: u32 = 0x15_534F;
const STEP_A: u32 = 0x15_5353;
const ADD_B: u32 = 0x15_5359;
const STEP_B: u32 = 0x15_535D;
const PITCH: u32 = 0x15_5367;
const LEFT: u32 = 0x15_52E0;
const RIGHT: u32 = 0x15_539D;
const LEFT_STEP: u32 = 0x15_5373;
const RIGHT_STEP: u32 = 0x15_5379;
const DEPTH_STEP: u32 = 0x15_537F;
/// The screen's row offsets and base, the centre row.
const ROWS: u32 = 0x14_2950;
const SCREEN: u32 = 0x14_3550;
const CENTRE: u32 = 0xC_EA34;
const LISTS2: u32 = poly::LISTS2;

/// 155200's visits in one call before the port gives up on a row list it
/// would go round for ever (harness/gen_flatpoly.py stops the original at
/// the same visit).
pub const ROW_LIMIT: u32 = 0x1_0000;

fn hi(a: u32, b: u32) -> u32 {
    ((a as i32 as i64).wrapping_mul(b as i32 as i64) >> 32) as u32
}

fn sar(a: u32, n: u32) -> u32 {
    ((a as i32) >> n) as u32
}

fn lt(a: u32, b: u32) -> bool {
    (a as i32) < (b as i32)
}

fn lt16(a: u32, b: u32) -> bool {
    (a as u16 as i16) < (b as u16 as i16)
}

fn le16(a: u32, b: u32) -> bool {
    (a as u16 as i16) <= (b as u16 as i16)
}

/// 154E20: the flat at `flat` (see the module doc). Some(true) is the
/// carry; None where the original faults or runs off (a kind past the
/// table, an endless row list).
pub fn flat(m: &mut Machine, h: &mut impl FlatPolyHooks, flat: u32) -> Option<bool> {
    let f = |o: u32| flat.wrapping_add(o);
    let w = m.r32(flat);
    let frame = m.r32(f(0x4C));
    if m.faulted() {
        return None;
    }
    let Some(rec) = h.picture(m, w >> 7, w & 0x7F, frame) else {
        return Some(true);
    };
    if m.faulted() {
        return None;
    }
    let k = m.r16(rec.wrapping_add(0xA)) as u32;
    let s = m.r32(k.wrapping_mul(4).wrapping_add(SHADES));
    m.w32(f(0x4C), s);
    let pic = m.r32(rec.wrapping_add(0xC));
    let mut ebp = m.r32(f(0x44));
    let esi = m.r32(pic.wrapping_add(0xE));
    ebp = (ebp as u16).wrapping_add(m.r16(pic.wrapping_add(0x18))) as u32;
    let esi = esi.wrapping_add(pic);
    if m.faulted() {
        return None;
    }
    m.w32(f(0x40), esi);
    m.w16(f(0x44), ebp as u16);
    let edx = m.r16(pic.wrapping_add(6)) as u32;
    if m.faulted() {
        return None;
    }
    m.w32(HEIGHT, edx);
    let edx = edx.wrapping_mul(ebp);
    let kind = m.r32(f(0x14)) & 0x1F;
    let eax = m.r16(pic.wrapping_add(4)) as u32;
    if m.faulted() {
        return None;
    }
    m.w32(WIDTH, eax);
    let eax = eax.wrapping_mul(ebp);
    // EBP as the corners leave it (158360 may walk from it)
    if let Some(e) = by_kind(m, flat, kind, eax, edx)? {
        ebp = e;
    }
    if m.r8(FLAGS) != 0 {
        return Some(false);
    }
    for k in 0..3 {
        let v = sar(m.r32(RING + 4 * k), 3);
        m.w32(CORNER + 4 * k, v);
    }
    m.w32(COUNT, m.r32(COUNT).wrapping_add(1));
    m.w32(FLAT, flat);
    m.w32(f(0x3C), flatdraw::SETUP);
    project(m, h, RING, ebp)?;
    Some(false)
}

/// The call by kind (`call [153C00 + 4 x kind]`, EAX the scaled width,
/// EDX the scaled height): the corners into the ring for 154EDC and
/// 154FD8 (Some(EBP as they leave it)), nothing for the bare `ret`s
/// (Some(None)); None where the table's dword is none of the five
/// routines (the original runs off: `bound_stop`) or a corner faults.
/// 154E20 and the flats' pick 155508 (xnpick.rs) both call it.
pub fn by_kind(m: &mut Machine, flat: u32, kind: u32, eax: u32, edx: u32) -> Option<Option<u32>> {
    match m.r32(KINDS.wrapping_add(kind * 4)) {
        FACING => corners(m, flat, eax >> 1, edx >> 1, false).map(Some),
        UPRIGHT => corners(m, flat, eax >> 1, edx, true).map(Some),
        r if RETS.contains(&r) => Some(None),
        _ => {
            m.bound_stop();
            None
        }
    }
}

/// 1553D8: (x, y) times 16 through the heading's x and y columns.
fn rotate(m: &Machine, x: u32, y: u32) -> (u32, u32, u32) {
    let (x, y) = (x << 4, y << 4);
    let e = |o: u32| m.r32(HEADING + o);
    let r0 = hi(x, e(0)).wrapping_add(hi(y, e(4)));
    let r1 = hi(x, e(0xC)).wrapping_add(hi(y, e(0x10)));
    let r2 = hi(y, e(0x1C));
    (r0, r1, r2)
}

/// One corner at `at`: (x, y, z) plus the flat's position, its outcode
/// (15830C) after it and folded into [158210]/[158211].
fn corner(m: &mut Machine, flat: u32, at: u32, x: u32, y: u32, z: u32, upright: bool) {
    let p = |m: &Machine, o: u32| m.r32(flat.wrapping_add(o));
    let x = x.wrapping_add(p(m, 0x50));
    let (y, z) = if upright { (p(m, 0x54), p(m, 0x58)) } else { (y.wrapping_add(p(m, 0x54)), z.wrapping_add(p(m, 0x58))) };
    m.w32(at, x);
    m.w32(at + 4, y);
    m.w32(at + 8, z);
    let c = poly::outcode(m, x, y, z);
    m.w8(at + 0xC, c);
    m.w8(FLAGS, m.r8(FLAGS) & c);
    m.w8(FLAGS + 1, m.r8(FLAGS + 1) | c);
}

/// 154EDC (facing) / 154FD8 (upright): the four corners into the ring
/// from the half width and height. Returns EBP as they leave it.
fn corners(m: &mut Machine, flat: u32, w: u32, h: u32, upright: bool) -> Option<u32> {
    m.w32(HALF_W, w);
    m.w32(HALF_H, h);
    m.w16(FLAGS, 0xFF);
    let (w, h) = (m.r32(HALF_W), m.r32(HALF_H));
    let a = rotate(m, w.wrapping_neg(), h.wrapping_neg());
    corner(m, flat, RING, a.0, a.1, a.2, false);
    let (w, h) = (m.r32(HALF_W), m.r32(HALF_H));
    let b = rotate(m, w, h.wrapping_neg());
    corner(m, flat, RING + 0x10, b.0, b.1, b.2, false);
    let neg = |v: (u32, u32, u32)| (v.0.wrapping_neg(), v.1.wrapping_neg(), v.2.wrapping_neg());
    let (b, a) = (neg(b), neg(a));
    corner(m, flat, RING + 0x30, b.0, b.1, b.2, upright);
    corner(m, flat, RING + 0x20, a.0, a.1, a.2, upright);
    if m.faulted() {
        return None;
    }
    Some(h.wrapping_neg() << 4)
}

/// 158360: the ring from `esi` (four corners) clipped, projected and
/// walked (see the module doc). None where the original faults.
fn project(m: &mut Machine, h: &mut impl FlatPolyHooks, mut esi: u32, mut ebp: u32) -> Option<()> {
    m.w32(SRC, esi);
    m.w32(END, esi.wrapping_add(0x40));
    if m.r8(FLAGS + 1) != 0 {
        m.w32(DST, esi.wrapping_add(0x200));
        let (inside, e) = poly::clip_ebp(m, ebp)?;
        ebp = e;
        if !inside {
            return Some(());
        }
        esi = m.r32(SRC);
    }
    let mut edi = 0x7FFFu32;
    let mut ecx = 0u32;
    loop {
        let z = m.r32(esi.wrapping_add(8));
        if m.faulted() {
            return None;
        }
        let w = udiv64(0x100, 0, z);
        m.w32(esi.wrapping_add(8), w);
        let x = m.r32(esi).wrapping_mul(m.r32(PROJ[0]));
        let x = hi(x, w).wrapping_add(m.r32(PROJ[1])) >> 3;
        m.w32(esi, x);
        let y = m.r32(esi.wrapping_add(4)).wrapping_mul(m.r32(PROJ[2]));
        let y = hi(y, w).wrapping_add(m.r32(PROJ[3])) >> 8;
        m.w32(esi.wrapping_add(4), y);
        if lt(y, edi) {
            edi = y;
            ebp = ecx;
        }
        esi = esi.wrapping_add(0x10);
        ecx = ecx.wrapping_add(1);
        if m.faulted() {
            return None;
        }
        if esi == m.r32(END) {
            break;
        }
    }
    ebp <<= 2;
    m.w8(crate::spans::EDGES, ecx as u8);
    let at = ecx.wrapping_mul(4);
    ebp = ebp.wrapping_add(m.r32(at.wrapping_add(crate::spans::LISTS)));
    if m.r32(SRC) != RING {
        ebp = ebp.wrapping_sub(m.r32(at.wrapping_add(crate::spans::LISTS)));
        ebp = ebp.wrapping_add(m.r32(at.wrapping_add(LISTS2)));
    }
    if m.faulted() {
        return None;
    }
    walk(m, h, edi, ebp)
}

/// 1550E0: the flat's texture gradients (the flat at [15526F]) and the
/// two per-row adds, from the top row `top`.
fn gradients(m: &mut Machine, top: u32) {
    let s = m.r32(FLAT);
    let f = |o: u32| s.wrapping_add(o);
    let mut esi = m.r32(CORNER).wrapping_mul(m.r32(GRAD_X));
    let mut ebp = m.r32(CORNER + 4).wrapping_mul(m.r32(GRAD_Y));
    let ecx = udiv64(2, 0, m.r32(f(0x44)) & 0xFFFF);
    let imm = |m: &Machine, a: u32| hi(m.r32(a), ecx);
    let v = imm(m, 0x15_5110);
    m.w32(f(8), v);
    m.w32(f(0x24), sar(v, 3));
    let v = imm(m, 0x15_5120);
    m.w32(f(0x28), v);
    let v = imm(m, 0x15_512A);
    m.w32(f(0x2C), v);
    let ebx = m.r32(CORNER + 8);
    let eax = esi.wrapping_mul(m.r32(f(0x24)));
    let edx = ebp.wrapping_mul(m.r32(f(0x28)));
    let ebx = ebx.wrapping_mul(m.r32(f(0x2C))).wrapping_add(eax).wrapping_add(edx);
    let edx = imm(m, 0x15_514C);
    m.w32(f(0xC), edx);
    m.w32(f(0x18), sar(ebx, 1));
    m.w32(f(0x30), sar(edx, 3));
    let v = imm(m, 0x15_5163);
    m.w32(f(0x34), v);
    let v = imm(m, 0x15_516D);
    m.w32(f(0x38), v);
    esi = esi.wrapping_mul(m.r32(f(0x30)));
    ebp = ebp.wrapping_mul(m.r32(f(0x34)));
    esi = esi.wrapping_add(ebp);
    ebp = m.r32(CORNER + 8).wrapping_mul(m.r32(f(0x38)));
    esi = esi.wrapping_add(ebp);
    m.w32(f(0x1C), esi);
    let edx = m.r32(f(0x28));
    m.w32(STEP_A, edx);
    let ebx = top.wrapping_sub(m.r32(CENTRE));
    m.w32(f(0x2C), m.r32(f(0x2C)).wrapping_add(edx.wrapping_mul(ebx)));
    m.w32(ADD_A, f(0x2C));
    let edx = m.r32(f(0x34)).wrapping_sub(8);
    m.w32(STEP_B, edx);
    m.w32(f(0x38), m.r32(f(0x38)).wrapping_add(edx.wrapping_mul(ebx)));
    m.w32(ADD_B, f(0x38));
    if m.r32(f(0x14)) & 0x20 != 0 {
        m.w32(f(8), m.r32(f(8)).wrapping_neg());
        m.w32(f(0x24), m.r32(f(0x24)).wrapping_neg());
        let edx = m.r32(WIDTH);
        m.w32(f(0x18), m.r32(f(0x18)).wrapping_neg());
        m.w32(f(0x18), m.r32(f(0x18)).wrapping_sub(edx << 23));
    }
}

/// 1552A0: walk the projected ring from row `top`, the top vertex's list
/// entry at `list`. None where the original faults or runs off.
fn walk(m: &mut Machine, h: &mut impl FlatPolyHooks, top: u32, list: u32) -> Option<()> {
    #[derive(Clone, Copy)]
    enum L {
        NextLeft,
        Row,
        Check,
        NextRight,
    }
    m.w32(LEFT, list);
    m.w32(RIGHT, list);
    gradients(m, top);
    if m.faulted() {
        return None;
    }
    let edx = m.r32(top.wrapping_mul(4).wrapping_add(ROWS)).wrapping_sub(1).wrapping_add(m.r32(SCREEN));
    m.w32(ROW_DST, edx);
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
                // 1552D3
                let c = m.r8(crate::spans::EDGES).wrapping_sub(1);
                m.w8(crate::spans::EDGES, c);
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
                let n = edi & 0xFFFF;
                let mut edx = m.r32(next);
                let mut eax = m.r32(next.wrapping_add(8));
                ecx = m.r32(this.wrapping_add(8));
                ebp = m.r32(this);
                eax = eax.wrapping_sub(ecx);
                edx = edx.wrapping_sub(ebp);
                edx = edx.wrapping_mul(m.r32(n.wrapping_mul(4).wrapping_add(crate::spans::RECIP16)));
                ebp <<= 16;
                m.w32(LEFT_STEP, edx);
                let r = m.r32(n.wrapping_mul(4).wrapping_add(crate::spans::RECIP32));
                m.w32(DEPTH_STEP, hi(eax, r));
                l = L::Check;
            }
            L::Row => {
                // 155334
                let x0 = ebx >> 21;
                let x1 = (ebp >> 21).wrapping_sub(1);
                if x1 as i32 > x0 as i32 {
                    row(m, h, esi, x0, x1, ecx);
                    if m.faulted() {
                        return None;
                    }
                }
                esi = esi.wrapping_add(0x10);
                for (at, step) in [(ADD_A, STEP_A), (ADD_B, STEP_B), (ROW_DST, PITCH)] {
                    let a = if at == ROW_DST { at } else { m.r32(at) };
                    let v = m.r32(a).wrapping_add(m.r32(step));
                    m.w32(a, v);
                }
                edi = edi.wrapping_sub(0x10001);
                ebp = ebp.wrapping_add(m.r32(LEFT_STEP));
                ebx = ebx.wrapping_add(m.r32(RIGHT_STEP));
                ecx = ecx.wrapping_add(m.r32(DEPTH_STEP));
                l = if edi & 0xFFFF == 0 { L::NextLeft } else { L::Check };
            }
            L::Check => {
                // 15538C
                l = if edi & 0xFFFF_0000 != 0 { L::Row } else { L::NextRight };
            }
            L::NextRight => {
                // 155394
                let c = m.r8(crate::spans::EDGES).wrapping_sub(1);
                m.w8(crate::spans::EDGES, c);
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
                let step = dx.wrapping_mul(m.r32(n.wrapping_mul(4).wrapping_add(crate::spans::RECIP16)));
                m.w32(RIGHT_STEP, step);
                ebx = m.r32(this) << 16;
                edi |= n << 16;
                l = L::Row;
            }
        }
    }
}

/// 15526C: the flat's span from x `ebx` to `ebp` at depth `ecx` through
/// its drawer (`call [esi+3Ch]` at 15527B).
fn draw(m: &mut Machine, h: &mut impl FlatPolyHooks, ebx: u32, ebp: u32, ecx: u32) {
    let s = m.r32(FLAT);
    let dst = ebx.wrapping_add(m.r32(ROW_DST));
    let count = ebp.wrapping_sub(ebx);
    let drawer = m.r32(s.wrapping_add(0x3C));
    if m.faulted() {
        return;
    }
    if !flatdraw::span(m, drawer, s, dst, count, ebx, ecx) {
        h.call(m, drawer, &[s, dst, count, ebx, ecx]);
    }
}

/// 155200: the flat's span x `ebx`..`ebp` at depth `ecx` against the
/// spans of the row whose head is at `head`, drawn where it is nearer.
fn row(m: &mut Machine, h: &mut impl FlatPolyHooks, head: u32, mut ebx: u32, mut ebp: u32, ecx: u32) {
    let mut esi = head;
    let mut visits = 0u32;
    loop {
        // 155200
        visits += 1;
        if visits > ROW_LIMIT {
            m.bound_stop();
            return;
        }
        esi = m.r32(esi);
        let end = m.r16(esi.wrapping_add(4)) as u32;
        if m.faulted() {
            return;
        }
        if le16(end, ebx) {
            continue;
        }
        let start = m.r16(esi.wrapping_add(6)) as u32;
        if le16(ebp, start) {
            return draw(m, h, ebx, ebp, ecx);
        }
        let surf = m.r32(esi.wrapping_add(0xC));
        let depth = m.r32(esi.wrapping_add(8));
        if lt16(ebp, end) {
            // 155259: the flat ends inside the span
            let edx = start.wrapping_sub(ebx);
            let near = if edx == 0 {
                ecx as i32 > depth as i32
            } else if (edx as i32) < 0 {
                let d = edx.wrapping_neg().wrapping_mul(m.r32(surf.wrapping_add(0x5C))).wrapping_add(depth);
                if m.faulted() {
                    return;
                }
                lt(d, ecx)
            } else {
                if ecx as i32 <= depth as i32 {
                    ebp = (ebp & 0xFFFF_0000) | start;
                }
                true
            };
            if near {
                draw(m, h, ebx, ebp, ecx);
            }
            return;
        }
        let edx = start.wrapping_sub(ebx);
        if edx == 0 {
            // 155237
            if lt(depth, ecx) {
                continue;
            }
        } else if (edx as i32) > 0 {
            // 15523E: the flat starts first
            if ecx as i32 > depth as i32 {
                continue;
            }
            draw(m, h, ebx, (ebp & 0xFFFF_0000) | start, ecx);
            if m.faulted() {
                return;
            }
            ebx = m.r16(esi.wrapping_add(4)) as u32;
            if m.faulted() {
                return;
            }
            if lt(ebx, ebp) {
                continue;
            }
            return;
        } else {
            let d = edx.wrapping_neg().wrapping_mul(m.r32(surf.wrapping_add(0x5C))).wrapping_add(depth);
            if m.faulted() {
                return;
            }
            if lt(d, ecx) {
                continue;
            }
        }
        // 15522E: the span is nearer; on from its end
        ebx = (ebx & 0xFFFF_0000) | m.r16(esi.wrapping_add(4)) as u32;
        if lt(ebx, ebp) {
            continue;
        }
        return;
    }
}
