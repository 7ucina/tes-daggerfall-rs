//! XnGine's weapon-hand pictures (the weapon frame 72E85 reaches them by
//! address, attack.rs): CB473 the hand at rest, CB381 a swing's frame
//! picked from its record, CB39A a frame drawn. Every pixel goes through
//! the light table [195B80], 256-aligned: its high three bytes and the
//! picture's byte make the address.
//!
//! The record (CB473's): +0 x, +2 y, +4 width, +6 height (words), the
//! rows from +0Ch. A swing's record (CB381's): +0Ah the offset to its
//! first frame from +0Ch; each frame's +4Ah the offset to the next. A
//! frame (CB39A's): +0 width, +2 height, +6 x, +8 y (words), at +0Ch + 2n
//! the offset of direction n's rows: run-length coded, a byte below 80h
//! `n + 1` bytes as they come, 80h and up `(n & 7Fh) + 1` of the next
//! byte (0: none drawn), a row ending when its width is used up.
use crate::machine::Machine;

/// The screen's address.
const SCREEN: u32 = 0x14_3550;
/// The screen's row offsets, a dword each.
const ROWS: u32 = 0x14_2950;
/// The clip rectangle's top row.
const TOP: u32 = 0x14_2944;
/// The light table the hand is drawn with.
const LIGHT: u32 = 0x19_5B80;

fn row(m: &Machine, y: u32) -> u32 {
    m.r32(ROWS.wrapping_add(y.wrapping_mul(4)))
}

/// The light table's page, as the original holds it in EAX.
fn light(m: &Machine) -> u32 {
    m.r32(LIGHT) & 0xFFFF_FF00
}

/// CB473: the hand's record `pic` at rest, `off` rows down. Rows above the
/// clip's top are skipped from the source - but the screen row is then
/// looked up at the negative difference, as the original's does. A
/// picture byte of 0 is not drawn.
pub fn rest(m: &mut Machine, pic: u32, off: u32) -> Option<()> {
    m.guard(|m| {
        let mut rows = m.r16(pic.wrapping_add(6)) as u32;
        let mut src = pic.wrapping_add(0xC);
        let mut y = (m.r16(pic.wrapping_add(2)) as u32).wrapping_add(off);
        let top = m.r32(TOP);
        if (y as i32) < top as i32 {
            y = y.wrapping_sub(top);
            rows = rows.wrapping_add(y);
            src = src.wrapping_sub((m.r16(pic.wrapping_add(4)) as u32).wrapping_mul(y));
        }
        let mut dst = row(m, y).wrapping_add(m.r32(SCREEN)).wrapping_add(m.r16(pic) as u32);
        let w = m.r16(pic.wrapping_add(4)) as u32;
        let page = light(m);
        loop {
            let mut d = dst;
            let mut n = w;
            loop {
                let b = m.r8(src);
                if b != 0 {
                    let v = m.r8(page | b as u32);
                    m.w8(d, v);
                }
                src = src.wrapping_add(1);
                d = d.wrapping_add(1);
                n = n.wrapping_sub(1);
                if n == 0 || m.stopped() {
                    break;
                }
            }
            dst = dst.wrapping_add(0x140);
            rows = rows.wrapping_sub(1);
            if rows == 0 || m.stopped() {
                break;
            }
        }
    })
}

/// CB381: frame `n` of the swing's record `pic`.
pub fn frame(m: &mut Machine, pic: u32, n: u32) -> Option<u32> {
    m.guard(|m| {
        let mut at = pic.wrapping_add(m.r16(pic.wrapping_add(0xA)) as u32).wrapping_add(0xC);
        let mut n = n;
        while n != 0 && !m.stopped() {
            at = at.wrapping_add(m.r16(at.wrapping_add(0x4A)) as u32);
            n = n.wrapping_sub(1);
        }
        at
    })
}

/// CB39A: the frame at `at`, its direction `dir`'s rows, `off` rows down
/// (a negative row looked up at its negation, negated back). A literal
/// run is drawn when it starts at or past the screen's address, a
/// repeated one when it starts past it and isn't of 0.
pub fn draw(m: &mut Machine, at: u32, dir: u32, off: u32) -> Option<()> {
    m.guard(|m| {
        let y = (m.r16(at.wrapping_add(8)) as u32).wrapping_add(off);
        let r = if (y as i32) < 0 { row(m, y.wrapping_neg()).wrapping_neg() } else { row(m, y) };
        let mut dst = r.wrapping_add(m.r16(at.wrapping_add(6)) as u32).wrapping_add(m.r32(SCREEN));
        let mut src = at.wrapping_add(m.r16(at.wrapping_add(dir.wrapping_mul(2)).wrapping_add(0xC)) as u32);
        let mut rows = m.r16(at.wrapping_add(2)) as u32;
        loop {
            let mut d = dst;
            let mut w = m.r16(at) as u32;
            loop {
                let b = m.r8(src);
                src = src.wrapping_add(1);
                if b & 0x80 == 0 {
                    let n = b as u32 + 1;
                    w = w.wrapping_sub(n);
                    if d >= m.r32(SCREEN) {
                        let page = light(m);
                        for i in 0..n {
                            let v = m.r8(page | m.r8(src.wrapping_add(i)) as u32);
                            m.w8(d.wrapping_add(i), v);
                        }
                    }
                    d = d.wrapping_add(n);
                    src = src.wrapping_add(n);
                } else {
                    let n = (b & 0x7F) as u32 + 1;
                    w = w.wrapping_sub(n);
                    let c = m.r8(src);
                    src = src.wrapping_add(1);
                    if d > m.r32(SCREEN) && c != 0 {
                        let v = m.r8(light(m) | c as u32);
                        for i in 0..n {
                            m.w8(d.wrapping_add(i), v);
                        }
                    }
                    d = d.wrapping_add(n);
                }
                if w == 0 || m.stopped() {
                    break;
                }
            }
            dst = dst.wrapping_add(0x140);
            rows = rows.wrapping_sub(1);
            if rows == 0 || m.stopped() {
                break;
            }
        }
    })
}
