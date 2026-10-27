//! XnGine's span renderer: the back end every 3D view is drawn through
//! (12A4F0, 12A98B, 12A870 and the span drawers it calls).
//!
//! The view is an S-buffer. The polygon pass (the edge walker 15B9A0 and
//! its span insert 158D04, not ported yet) turns each polygon into spans
//! on the screen rows it covers; a row's spans form a list from its head
//! at F39F0 + row x 10h (span +0 next, +4 end x, +6 start x, +0Ch surface),
//! sorted by x, disjoint, ending at the sentinel span F39E0 (whose next is
//! itself). A surface (64h bytes, from the pool at [CEA64]) names the
//! routine that draws its spans at +3Ch; the sentinel's surface names
//! 12A949, which ends the row.
//!
//! 12A870 draws a frame: objects queued at 13F784 are inserted first
//! (12A7D0, poly.rs's queue walk over objpass.rs's 140284, with the
//! picture lookup 135D00 behind `RenderHooks::picture`), the gaps between spans are
//! filled with [12B504] (12A98B, unless mode bit 1), then each row from
//! [142944] to 2 x [CEA34] - [142944] has its spans drawn left to right by
//! their surfaces' drawers, [CEA58] called after each; then the second
//! queue, the flats (12A814, flats.rs; its drawer 154E20 flatpoly.rs). The original patches its own code as it goes -
//! the row loop's bound (12A963) and step (12A950), and per row the value
//! from 1218C0 into six drawers' immediates - and reads them back from
//! there; the port does the same through memory, so the patched bytes are
//! state like any other.
//!
//! Drawers ported: 155820 (a solid surface's first span: its colour index
//! through the shade table at [+14h] and the colour-dword table 149980,
//! stored at +40h as a dword, and the surface switched to 155800), 155800
//! (a solid run), 12A860 (the span's two ends in [12B508]) and the row's
//! end 12A949; the textured drawers rendertex.rs ports run for real; any
//! other drawer goes to `RenderHooks::call` - but a drawer of 0 (a span
//! whose surface is 0, from a row head the reset never set) the original
//! calls into low memory, whence it never returns (it runs on into the
//! code object's `int3` loop at 10000h): the port stops there
//! (`Machine::bound_stop`), as gen_poly's frames stop the original.

use crate::machine::Machine;
use crate::flatpoly::{self, FlatPolyHooks};
use crate::flats::{self, FlatHooks};
use crate::poly::{self, PolyHooks};

/// What the renderer reaches outside the ported pieces.
pub trait RenderHooks {
    /// The routine at `addr`: the profiling marker 6A319(code), an
    /// unported drawer or post-span routine (EAX surface, then ESI span,
    /// EDI destination, EBP count, EBX start - [12A931]), or an unported
    /// flat span drawer (ESI flat, EDI destination, EBP count, EBX start,
    /// ECX depth).
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
    /// 135D00 for the queued objects' polygons (`frame` FFFFFFFFh) and
    /// flats (their +4Ch): the picture record of texture file `file`,
    /// picture `index`; None is the carry.
    fn picture(&mut self, m: &mut Machine, file: u32, index: u32, frame: u32) -> Option<u32>;
}

/// The two queues' hooks: 12A7D0's objects through 140284, 12A814's
/// flats through 154E20.
struct Queues<'a, H>(&'a mut H);

impl<H: RenderHooks> PolyHooks for Queues<'_, H> {
    fn picture(&mut self, m: &mut Machine, file: u32, index: u32) -> Option<u32> {
        self.0.picture(m, file, index, 0xFFFF_FFFF)
    }
    fn object(&mut self, m: &mut Machine, _: u32, object: u32) -> bool {
        // a fault is seen by the walk
        crate::objpass::object(m, self, object).unwrap_or(true)
    }
}

impl<H: RenderHooks> FlatHooks for Queues<'_, H> {
    fn flat(&mut self, m: &mut Machine, _: u32, flat: u32) -> bool {
        // a fault is seen by the walk
        flatpoly::flat(m, self, flat).unwrap_or(true)
    }
}

impl<H: RenderHooks> FlatPolyHooks for Queues<'_, H> {
    fn picture(&mut self, m: &mut Machine, file: u32, index: u32, frame: u32) -> Option<u32> {
        self.0.picture(m, file, index, frame)
    }
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) {
        self.0.call(m, addr, args);
    }
}

/// The sentinel span every row list ends at.
pub const SENTINEL: u32 = 0xF_39E0;
/// Row heads: row r's list starts at the dword at HEADS + r x 10h.
pub const HEADS: u32 = 0xF_39F0;
/// The pools: spans (10h each), surfaces (64h), and the vertex pool.
pub const SPANS: u32 = 0xC_EA70;
pub const SURFACES: u32 = 0xC_EA64;
pub const VERTICES: u32 = 0xC_EA68;
/// 12A870's mode (bit 1: leave the background unfilled).
pub const MODE: u32 = 0xC_EA5C;
/// The row counter, relative to the centre row [CEA34].
pub const ROW: u32 = 0xC_EA6C;
pub const CENTRE: u32 = 0xC_EA34;
/// The routine called after each span ([CEA58]; its default 14D300 is a
/// bare `ret`: `POST_NONE`).
pub const POST: u32 = 0xC_EA58;
/// The view: pitch, row-head count, top row, width, bottom row (fill),
/// row offset table, screen base.
pub const PITCH: u32 = 0x14_2930;
pub const HEAD_ROWS: u32 = 0x14_2934;
pub const TOP: u32 = 0x14_2944;
pub const WIDTH: u32 = 0x14_2948;
pub const BOTTOM: u32 = 0x14_294C;
pub const ROWS: u32 = 0x14_2950;
pub const SCREEN: u32 = 0x14_3550;
/// The background colour and the span-ends colour.
pub const BACKGROUND: u32 = 0x12_B504;
pub const OUTLINE: u32 = 0x12_B508;
/// Set: the frame is refused before anything is drawn.
pub const REFUSE: u32 = 0x13_2F58;
/// The colour-dword table (colour index -> four copies, as the solid
/// drawer stores them) and the per-row table patched into the drawers.
pub const COLOURS: u32 = 0x14_9980;
pub const PER_ROW: u32 = 0x12_18C0;
/// Code bytes the renderer patches: 12A92F's subtrahend (read only here),
/// 12A94E's row step, 12A95D's loop bound, and the six per-row drawer
/// immediates.
pub const SUB_X: u32 = 0x12_A931;
pub const STEP: u32 = 0x12_A950;
pub const BOUND: u32 = 0x12_A963;
pub const ROW_PATCHES: [u32; 6] = [0x15_5944, 0x15_599B, 0x15_5A4B, 0x15_6AC9, 0x15_6BAE, 0x15_6C59];

const END_ROW: u32 = 0x12_A949;
const SOLID: u32 = 0x15_5800;
const SOLID_FIRST: u32 = 0x15_5820;
const ENDS: u32 = 0x12_A860;
/// 14D300: a bare `ret` (the span loop's after-span routine when no fog
/// pass is set: nothing is done).
const POST_NONE: u32 = 0x14_D300;
const MARKER: u32 = 0x6_A319;

/// 12A4F0: a new frame's empty S-buffer - the pools back to their
/// starts, the sentinel span (start x [142948], end one past it) on a new
/// surface whose drawer ends the row, every one of [142934] row heads
/// (from row 0) at the sentinel, the queues and counters cleared, and
/// the light figures patched into 15BC61/155636 ([136911] low byte
/// cleared, clamped to 0..3F00h, plus [136915]) and 15BBB9 (12h for a
/// 140h pitch, else 19h).
pub fn reset_spans(m: &mut Machine) {
    m.w32(SPANS, 0xD_7AC0);
    m.w32(SURFACES, 0xD_B320);
    m.w32(VERTICES, 0x11_6C80);
    m.w32(0x13_F780, 0x13_F784);
    m.w32(0x15_4C44, 0x15_3C44);
    let s = m.r32(SURFACES);
    m.w32(SURFACES, s.wrapping_add(0x64));
    m.w32(s.wrapping_add(0x3C), END_ROW);
    m.w32(SENTINEL, SENTINEL);
    let w = m.r32(WIDTH) as u16;
    m.w16(SENTINEL + 6, w);
    m.w16(SENTINEL + 4, w.wrapping_add(1));
    m.w32(SENTINEL + 0xC, s);
    let mut at = HEADS;
    let mut n = m.r32(HEAD_ROWS);
    loop {
        m.w32(at, SENTINEL);
        if m.faulted() {
            return;
        }
        at = at.wrapping_add(0x10);
        n = n.wrapping_sub(1);
        if n == 0 {
            break;
        }
    }
    m.w32(0xC_EA60, at);
    for a in [0x13_690D, 0x13_F76C, 0x13_F770, 0x15_4C48, 0x15_4C4C, 0xC_EA4C, 0xC_EA54] {
        m.w32(a, 0);
    }
    m.w32(0x13_6909, m.r32(0x14_7954));
    let mut v = (m.r32(0x13_6911) & 0xFFFF_FF00) as i32;
    v = v.clamp(0, 0x3F00);
    let v = (v as u32).wrapping_add(m.r32(0x13_6915));
    m.w32(0x15_BC61, v);
    m.w32(0x15_5636, v);
    m.w8(0x15_BBB9, if m.r32(PITCH) == 0x140 { 0x12 } else { 0x19 });
}

/// `n` bytes of `v` from `at` (rep stosb).
fn stosb(m: &mut Machine, at: u32, n: u32, v: u8) -> u32 {
    let mut a = at;
    for _ in 0..n {
        m.w8(a, v);
        if m.faulted() {
            return a;
        }
        a = a.wrapping_add(1);
    }
    a
}

/// `n` words of `v` from `at` (rep stosw).
fn stosw(m: &mut Machine, at: u32, n: u32, v: u16) -> u32 {
    let mut a = at;
    for _ in 0..n {
        m.w16(a, v);
        if m.faulted() {
            return a;
        }
        a = a.wrapping_add(2);
    }
    a
}

/// `n` dwords of `v` from `at` (rep stosd).
fn stosd(m: &mut Machine, at: u32, n: u32, v: u32) -> u32 {
    let mut a = at;
    for _ in 0..n {
        m.w32(a, v);
        if m.faulted() {
            return a;
        }
        a = a.wrapping_add(4);
    }
    a
}

/// 12A98B: unless mode bit 1, fill each row from [142944] to [14294C]
/// between its spans (from x 0 to the first span's start, each span's
/// end to the next's start, the last up to the sentinel's start - the
/// width) with [12B504]: words, then the odd byte. The first row's
/// address is the row table's; each next is the pitch further on.
pub fn fill_gaps(m: &mut Machine) {
    if m.r32(MODE) & 2 != 0 {
        return;
    }
    let top = m.r32(TOP);
    let mut rows = m.r32(BOTTOM).wrapping_sub(top);
    let mut head = top.wrapping_mul(16).wrapping_add(HEADS);
    let mut row = m.r32(top.wrapping_mul(4).wrapping_add(ROWS)).wrapping_add(m.r32(SCREEN));
    let c = m.r8(BACKGROUND);
    let w = u16::from_le_bytes([c, c]);
    loop {
        let mut sp = m.r32(head);
        let mut prev = 0u32;
        loop {
            let start = m.r16(sp.wrapping_add(6)) as u32;
            if m.faulted() {
                return;
            }
            let n = start.wrapping_sub(prev);
            let at = stosw(m, row.wrapping_add(prev), n >> 1, w);
            if m.faulted() {
                return;
            }
            stosb(m, at, n & 1, c);
            let next = m.r32(sp);
            if m.faulted() {
                return;
            }
            if next == sp {
                break;
            }
            prev = m.r16(sp.wrapping_add(4)) as u32;
            sp = next;
        }
        head = head.wrapping_add(0x10);
        row = row.wrapping_add(m.r32(PITCH));
        rows = rows.wrapping_sub(1);
        if rows == 0 {
            return;
        }
    }
}

/// 155820: a solid surface's first span. Its colour index (the byte at
/// +40h) through its shade table ([+14h], the index replacing the low
/// byte) and the colour-dword table gives the dword it keeps at +40h from
/// now on, its drawer becoming 155800; the span is then drawn as 155800
/// draws it.
fn solid_first(m: &mut Machine, surf: u32, dst: u32, count: u32) {
    let table = m.r32(surf.wrapping_add(0x14));
    m.w32(surf.wrapping_add(0x3C), SOLID);
    let index = m.r8(surf.wrapping_add(0x40));
    let shade = m.r8((table & 0xFFFF_FF00) | index as u32) as u32;
    let colour = m.r32(shade * 4 + COLOURS);
    m.w32(surf.wrapping_add(0x40), colour);
    if m.faulted() {
        return;
    }
    run(m, dst.wrapping_add(1), count, colour);
}

/// 155800: the span in the surface's colour dword - the odd bytes first,
/// then dwords.
fn solid(m: &mut Machine, surf: u32, dst: u32, count: u32) {
    let colour = m.r32(surf.wrapping_add(0x40));
    if m.faulted() {
        return;
    }
    run(m, dst.wrapping_add(1), count, colour);
}

fn run(m: &mut Machine, at: u32, count: u32, colour: u32) {
    let at = stosb(m, at, count & 3, colour as u8);
    if m.faulted() {
        return;
    }
    stosd(m, at, count >> 2, colour);
}

/// One span through `drawer` (its surface's +3Ch) as the span loop calls
/// it (EAX surface, ESI span, EDI destination, EBP count, EBX start x);
/// false for the row's end marker. A set-up drawer (rendertex.rs
/// `setup_drawer`) does its work, then - as its `jmp` does - the span
/// goes to the drawer it put in +3Ch. The ported textured drawers run in
/// rendertex.rs; any other goes to the hook.
#[allow(clippy::too_many_arguments)]
pub fn span(m: &mut Machine, h: &mut impl RenderHooks, mut drawer: u32, surf: u32, sp: u32, dst: u32, count: u32,
            x: u32) -> bool {
    loop {
        match drawer {
            END_ROW => return false,
            // into low memory, never to return (see the module doc)
            0 => m.bound_stop(),
            SOLID_FIRST => solid_first(m, surf, dst, count),
            SOLID => solid(m, surf, dst, count),
            ENDS => {
                let c = m.r8(OUTLINE);
                m.w8(dst.wrapping_add(1), c);
                m.w8(dst.wrapping_add(count).wrapping_add(1), c);
            }
            other => {
                if crate::rendertex::setup_drawer(m, other, surf) {
                    if m.faulted() {
                        return true;
                    }
                    drawer = m.r32(surf.wrapping_add(0x3C));
                    continue;
                }
                if !crate::rendertex::draw_span(m, other, surf, sp, dst, count, x) {
                    h.call(m, other, &[surf, sp, dst, count, x]);
                }
            }
        }
        return true;
    }
}

/// 12A870(mode): draw the frame from the S-buffer; EAX 0, or 1 with the
/// frame refused ([132F58] set, or a queue's carry). None where the
/// original faults.
pub fn draw(m: &mut Machine, h: &mut impl RenderHooks, mode: u32) -> Option<u32> {
    m.w32(MODE, mode);
    if m.r8(REFUSE) != 0 {
        return Some(1);
    }
    if poly::queue_carry(m, &mut Queues(h))? {
        return Some(1);
    }
    h.call(m, MARKER, &[0x206]);
    fill_gaps(m);
    if m.faulted() {
        return None;
    }
    h.call(m, MARKER, &[0x207]);
    let top = m.r32(TOP);
    let k = top.wrapping_sub(m.r32(CENTRE));
    m.w32(ROW, k);
    m.w32(BOUND, k.wrapping_neg());
    let mut row = m
        .r32(top.wrapping_mul(4).wrapping_add(ROWS))
        .wrapping_add(m.r32(SCREEN))
        .wrapping_sub(1);
    m.w32(STEP, m.r32(PITCH));
    let mut head = (top << 4).wrapping_add(HEADS);
    loop {
        let k = m.r32(ROW);
        let v = m.r32(k.wrapping_mul(4).wrapping_add(PER_ROW));
        // 12A8F7 reads the row's first span before 12A8F9.. patch the
        // drawers: a fault there leaves them unpatched
        let mut sp = m.r32(head);
        if m.faulted() {
            return None;
        }
        for a in ROW_PATCHES {
            m.w32(a, v);
        }
        loop {
            let next = m.r32(sp);
            let start = m.r16(sp.wrapping_add(6)) as u32;
            let end = m.r16(sp.wrapping_add(4)) as u32;
            let surf = m.r32(sp.wrapping_add(0xC));
            let dst = row.wrapping_add(start);
            let count = end.wrapping_sub(start);
            let x = start.wrapping_sub(m.r32(SUB_X));
            let drawer = m.r32(surf.wrapping_add(0x3C));
            if m.faulted() {
                return None;
            }
            if !span(m, h, drawer, surf, sp, dst, count, x) {
                break;
            }
            if m.faulted() {
                return None;
            }
            let post = m.r32(POST);
            if post == crate::xnfog::FOG_SPAN {
                crate::xnfog::span(m, sp, dst, count, surf);
                if m.faulted() {
                    return None;
                }
            } else if post != POST_NONE {
                h.call(m, post, &[surf]);
            }
            sp = next;
        }
        row = row.wrapping_add(m.r32(STEP));
        head = head.wrapping_add(0x10);
        let k = m.r32(ROW).wrapping_add(1);
        m.w32(ROW, k);
        if k == m.r32(BOUND) {
            break;
        }
    }
    h.call(m, MARKER, &[0x208]);
    if flats::queue(m, &mut Queues(h))? {
        return Some(1);
    }
    if m.faulted() {
        return None;
    }
    Some(0)
}
