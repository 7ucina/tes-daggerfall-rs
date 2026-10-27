//! XnGine's lines (153204 and the routines it runs): a line from the
//! pen [142928], [14292C] to a point, clipped to the clip rectangle
//! [142940] (left, top, right, bottom) and drawn in [12B508]; the point
//! becomes the pen. Axis-parallel lines have their own fills; a slanted
//! one steps 16.16 along its longer axis with the reciprocal table
//! 147980 (FFFFh / n). The far end is never drawn.
use crate::machine::Machine;
use crate::screen::{CLIP, COLOUR, PITCH, ROWS, SCREEN};
use crate::spans::RECIP16;

/// The pen (dwords; the travel map writes their low words alone).
pub const PEN_X: u32 = 0x14_2928;
pub const PEN_Y: u32 = 0x14_292C;
/// 1532D4's two deltas, kept in XnGine's code segment.
pub const DELTAS: u32 = 0x15_3000;

fn left(m: &Machine) -> i32 {
    m.r32(CLIP) as i32
}
fn top(m: &Machine) -> i32 {
    m.r32(CLIP + 4) as i32
}
fn right(m: &Machine) -> i32 {
    m.r32(CLIP + 8) as i32
}
fn bottom(m: &Machine) -> i32 {
    m.r32(CLIP + 0xC) as i32
}

/// `a * b / c` as IMUL then IDIV, under the divide-error handler (a
/// quotient past 32 bits gives 0).
fn muldiv(a: i32, b: i32, c: i32) -> i32 {
    let p = a as i64 * b as i64;
    crate::poly::idiv64((p >> 32) as u32, p as u32, c as u32) as i32
}

/// 1532D4: the line from (x0, y0) to (x1, y1) clipped: the far point
/// becomes the pen and the deltas are noted first. Ends swapped so x
/// runs up, cut at the left edge and short of the right one (right - 1),
/// then swapped so y runs up, cut at the top and the bottom. None when
/// nothing is left.
fn clip(m: &mut Machine, x0: i32, y0: i32, x1: i32, y1: i32) -> Option<(i32, i32, i32, i32)> {
    m.w32(PEN_X, x1 as u32);
    m.w32(PEN_Y, y1 as u32);
    let dx = x1.wrapping_sub(x0);
    let dy = y1.wrapping_sub(y0);
    m.w32(DELTAS, dx as u32);
    m.w32(DELTAS + 4, dy as u32);
    let (mut x0, mut y0, mut x1, mut y1) = (x0, y0, x1, y1);
    if x0 > x1 {
        (x0, x1, y0, y1) = (x1, x0, y1, y0);
    }
    if x0 >= right(m) || x1 < left(m) {
        return None;
    }
    if dx != 0 {
        if x0 < left(m) {
            let q = muldiv(x0.wrapping_sub(left(m)), dy, dx);
            y0 = y0.wrapping_sub(q);
            x0 = left(m);
        }
        if x1 > right(m) {
            let q = muldiv(x1.wrapping_sub(right(m)), dy, dx);
            y1 = y1.wrapping_sub(q);
            x1 = right(m).wrapping_sub(1);
        }
    }
    if y0 > y1 {
        (x0, x1, y0, y1) = (x1, x0, y1, y0);
    }
    if y0 >= bottom(m) || y1 <= top(m) {
        return None;
    }
    if dy != 0 {
        if y0 < top(m) {
            let q = muldiv(y0.wrapping_sub(top(m)), dx, dy);
            x0 = x0.wrapping_sub(q);
            y0 = top(m);
        }
        if y1 > bottom(m) {
            let q = muldiv(y1.wrapping_sub(bottom(m)), dx, dy);
            x1 = x1.wrapping_sub(q);
            y1 = bottom(m);
        }
    }
    Some((x0, y0, x1, y1))
}

fn row(m: &Machine, y: i32) -> u32 {
    m.r32(ROWS.wrapping_add((y as u32).wrapping_mul(4))).wrapping_add(m.r32(SCREEN))
}

/// 153188: the column x from y0 to y1 (either way round), cut to the
/// clip rectangle; y1 itself not drawn.
fn column(m: &mut Machine, x: i32, y0: i32, y1: i32) {
    if x < left(m) || x >= right(m) {
        return;
    }
    let (mut y0, mut y1) = if y0 > y1 { (y1, y0) } else { (y0, y1) };
    if y0 > bottom(m) || y1 < top(m) {
        return;
    }
    if y0 < top(m) {
        y0 = top(m);
    }
    if y1 > bottom(m) {
        y1 = bottom(m);
    }
    let n = y1.wrapping_sub(y0);
    if n <= 0 {
        return;
    }
    let mut at = row(m, y0);
    let (pitch, c) = (m.r32(PITCH), m.r8(COLOUR));
    for _ in 0..n {
        if m.stopped() {
            return;
        }
        m.w8(at.wrapping_add(x as u32), c);
        at = at.wrapping_add(pitch);
    }
}

/// 15310C: the row y from x0 to x1 (either way round), cut to the clip
/// rectangle; x1 itself not drawn.
fn span(m: &mut Machine, y: i32, x0: i32, x1: i32) {
    if y < top(m) || y >= bottom(m) {
        return;
    }
    let (mut x0, mut x1) = if x0 > x1 { (x1, x0) } else { (x0, x1) };
    if x1 <= left(m) || x0 >= right(m) {
        return;
    }
    if x0 < left(m) {
        x0 = left(m);
    }
    if x1 > right(m) {
        x1 = right(m);
    }
    let n = x1.wrapping_sub(x0);
    if n <= 0 {
        return;
    }
    let at = row(m, y).wrapping_add(x0 as u32);
    let c = m.r8(COLOUR);
    for i in 0..n as u32 {
        if m.stopped() {
            return;
        }
        m.w8(at.wrapping_add(i), c);
    }
}

/// 153210: the clipped line drawn: a column or a row when one delta is
/// 0, else stepped along the longer axis from its lower end (the sign of
/// |dx| - |dy| decides), the other coordinate 16.16 by the delta times
/// FFFFh / n.
fn draw(m: &mut Machine, x0: i32, y0: i32, x1: i32, y1: i32) {
    let adx = x1.wrapping_sub(x0);
    if adx == 0 {
        return column(m, x0, y0, y1);
    }
    let ady = y1.wrapping_sub(y0);
    if ady == 0 {
        return span(m, y0, x0, x1);
    }
    let c = m.r8(COLOUR);
    if adx.wrapping_abs().wrapping_sub(ady.wrapping_abs()) >= 0 {
        let (x0, y0, x1, y1) = if x0 > x1 { (x1, y1, x0, y0) } else { (x0, y0, x1, y1) };
        let n = x1.wrapping_sub(x0) as u32;
        let step = (y1.wrapping_sub(y0) as u32).wrapping_mul(m.r32(RECIP16.wrapping_add(n.wrapping_mul(4))));
        let mut at = (x0 as u32).wrapping_add(m.r32(SCREEN));
        let mut f = (y0 as u32) << 16;
        for _ in 0..n {
            if m.stopped() {
                return;
            }
            let r = m.r32(ROWS.wrapping_add((f >> 16) * 4));
            f = f.wrapping_add(step);
            m.w8(r.wrapping_add(at), c);
            at = at.wrapping_add(1);
        }
    } else {
        let (x0, y0, x1, y1) = if y0 > y1 { (x1, y1, x0, y0) } else { (x0, y0, x1, y1) };
        let n = y1.wrapping_sub(y0) as u32;
        let mut at = m.r32(ROWS.wrapping_add((y0 as u32).wrapping_mul(4))).wrapping_add(m.r32(SCREEN));
        let mut f = (x0 as u32) << 16;
        let step = (x1.wrapping_sub(x0) as u32).wrapping_mul(m.r32(RECIP16.wrapping_add(n.wrapping_mul(4))));
        let pitch = m.r32(PITCH);
        for _ in 0..n {
            if m.stopped() {
                return;
            }
            let x = f >> 16;
            f = f.wrapping_add(step);
            m.w8(at.wrapping_add(x), c);
            at = at.wrapping_add(pitch);
        }
    }
}

/// 1531F0 / 153204: a line from (x0, y0) to (x1, y1) (the far point the
/// pen); 153204 is the same without saving ESI, EDI, EBP.
/// None at a fault.
pub fn line(m: &mut Machine, x0: i32, y0: i32, x1: i32, y1: i32) -> Option<()> {
    if let Some((x0, y0, x1, y1)) = clip(m, x0, y0, x1, y1) {
        m.guard(|m| draw(m, x0, y0, x1, y1))?;
    }
    if m.stopped() { None } else { Some(()) }
}

/// 1532B4: a line from the pen to (x, y), which becomes the pen. None
/// at a fault (a row or a pixel past the top of memory).
pub fn line_to(m: &mut Machine, x: i32, y: i32) -> Option<()> {
    let (x0, y0) = (m.r32(PEN_X) as i32, m.r32(PEN_Y) as i32);
    if let Some((x0, y0, x1, y1)) = clip(m, x0, y0, x, y) {
        m.guard(|m| draw(m, x0, y0, x1, y1))?;
    }
    if m.stopped() { None } else { Some(()) }
}
