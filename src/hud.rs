//! icons.c: the view's frame of pictures drawn each frame (5CE17) - the
//! view's own picture copied onto the screen (through the checked copy,
//! so the memory checker's last-call record says icons.c line 7Ch), the
//! weapon hand, the hand icon (5DB02: low health, a spell on the player,
//! the two hand states), the compass with its two animated needles
//! (5D151: 7ED48, 7EDD3 the spinning one on the BIOS clock, 7ED6C the one
//! pointing at the target or wandering) and the three bars - health,
//! fatigue, spell points - whose heights the original works out with
//! integer divisions (a zero maximum divides through the divide-error
//! handler: no bar). In the wide view only the bars are drawn, 28h to the
//! left. The pictures themselves are XnGine's (`HudHooks`).

use crate::cstring::memcpy_at;
use crate::machine::Machine;
use crate::random::{div0, rand, rem0, udiv0};

/// XnGine's drawing and its heading. The drawing defaults to the ported
/// copies into the screen buffer (src/screen.rs); a fault inside one stays
/// latched (`Machine::stopped`), as the original stops there.
pub trait HudHooks {
    /// 144ED8: copy the `w` x `h` block at `src` to (x, y), the source's
    /// rows `flag` bytes apart past the width.
    #[allow(clippy::too_many_arguments)]
    fn blit(&mut self, m: &mut Machine, x: u32, y: u32, w: u32, h: u32, src: u32, flag: u32) {
        let _ = crate::screen::blit_stride(m, x as i32, y as i32, w as i32, h as i32, src, flag as i32);
    }
    /// 144F68: draw the `w` x `h` picture at `src` at (x, y).
    fn bar(&mut self, m: &mut Machine, x: u32, y: u32, w: u32, h: u32, src: u32) {
        let _ = crate::screen::blit(m, x as i32, y as i32, w as i32, h as i32, src);
    }
    /// 144FB4: draw the `w` x `h` picture at `src` at (x, y), with
    /// transparency.
    fn picture(&mut self, m: &mut Machine, x: u32, y: u32, w: u32, h: u32, src: u32) {
        let _ = crate::screen::picture(m, x as i32, y as i32, w as i32, h as i32, src);
    }
    /// C808D: the heading (0..7FFh) from (x0, z0) to (x1, z1).
    fn heading(&mut self, m: &mut Machine, x0: u32, z0: u32, x1: u32, z1: u32) -> u32;
}

const PLAYER: u32 = 0x19_5BE0;
const CAMERA: u32 = 0x19_5AA4;
/// The object the second needle points at, or 0.
const TARGET: u32 = 0x19_5A7C;
/// The address of the view's flags word (bit 0: the wide view).
const VIEW_FLAGS: u32 = 0x19_5BF8;
/// The view's picture: +2 its row, +0Ah its size, +0Ch its bytes.
const VIEW: u32 = 0x19_5B68;
/// The screen rows' offsets (a dword per row) and the screen.
const ROWS: u32 = 0x14_2950;
const SCREEN: u32 = 0x14_3550;
const ICONS_C: u32 = 0x17_5898;
/// The weapon hand: the pictures, the hand drawn (a byte), the offsets.
const HANDS: u32 = 0x19_5B6C;
const HAND: u32 = 0x19_6276;
const HAND_AT: u32 = 0x18_5CDC;
/// The hand icons: records of a 0Ch-byte header (+0Ah the picture's size)
/// and the picture.
const HAND_ICONS: u32 = 0x19_5D74;
const FACE: u32 = 0x19_5B78;
const SPELLS_UP: u32 = 0x19_9D71;
const HAND_STATE: u32 = 0x19_6290;
const BARS: [u32; 3] = [0x19_5C7C, 0x19_5C80, 0x19_5C84];
const FREE_POINTS: u32 = 0x19_59FC;
/// The compass: its rose, the two needles, the case.
const ROSE: u32 = 0x19_0904;
const SPINNER: u32 = 0x19_0908;
const POINTER: u32 = 0x19_090C;
const CASE: u32 = 0x19_0910;
const NEEDLES: u32 = 0x19_40D6;
const HEADING_OBJ: u32 = 0x19_5A98;
/// The spinning needle's frame and the clock it last turned at.
const SPIN: u32 = 0x19_0C74;
const SPIN_AT: u32 = 0x19_0C7C;
const TICKS: u32 = 0x46C;

fn sx(v: u16) -> u32 {
    v as i16 as i32 as u32
}

/// Watcom's signed division by 256 (towards zero).
fn by256(v: i32) -> i32 {
    v.wrapping_add(if v < 0 { 0xFF } else { 0 }) >> 8
}

/// A bar of height `v` (0..20h) at x.
fn bar(m: &mut Machine, h: &mut impl HudHooks, x: u32, v: u32, pic: u32) {
    if v != 0 {
        let src = m.r32(pic).wrapping_add(0xC).wrapping_add(0x20u32.wrapping_sub(v).wrapping_mul(4));
        h.bar(m, x, 0x20u32.wrapping_sub(v).wrapping_add(0xA1), 4, v, src);
    }
}

/// 5CE17: the view's pictures, once a frame. None where it faults.
pub fn draw(m: &mut Machine, h: &mut impl HudHooks) -> Option<()> {
    let r = m.guard(|m| draw_(m, h));
    // a fault inside a drawing hook (its own guard) stopped the original
    // there: nothing of the caller runs on
    if m.stopped() { None } else { r }
}

fn draw_(m: &mut Machine, h: &mut impl HudHooks) {
    let off = if m.r16(m.r32(VIEW_FLAGS)) & 1 == 0 {
        let view = m.r32(VIEW);
        let dst = m.r32(ROWS.wrapping_add((m.r16(view.wrapping_add(2)) as u32) << 2)).wrapping_add(m.r32(SCREEN));
        let n = m.r16(view.wrapping_add(0xA)) as u32;
        memcpy_at(m, dst, view.wrapping_add(0xC), n, ICONS_C, 0x7C, 4);
        let hand = m.r32(HANDS).wrapping_add(m.r32(HAND_AT.wrapping_add((m.r8(HAND) as u32) << 2)));
        h.blit(m, 0x83, 0x9A, 0x2F, 0x16, hand, 0);
        let k = hand_icon(m);
        if k != -1 {
            let mut p = m.r32(HAND_ICONS);
            for _ in 0..k {
                p = p.wrapping_add(m.r16(p.wrapping_add(0xA)) as u32).wrapping_add(0xC);
            }
            let (x, y, w, ht) = (m.r16(p), m.r16(p.wrapping_add(2)), m.r16(p.wrapping_add(4)), m.r16(p.wrapping_add(6)));
            h.bar(m, x as u32, y as u32, w as u32, ht as u32, p.wrapping_add(0xC));
        }
        let face = m.r32(FACE);
        let (w, ht) = (m.r16(face.wrapping_add(4)) as u32, m.r16(face.wrapping_add(6)) as u32);
        h.picture(m, 0x17u32.wrapping_sub(w >> 1), 0xB0u32.wrapping_sub(ht >> 1), w, ht, face.wrapping_add(0xC));
        compass(m, h);
        0u32
    } else {
        0xFFFF_FFD8
    };
    let block = m.r32(PLAYER);
    let health = m.r16(block.wrapping_add(0x7C)) as i16 as i32;
    if health > 0 {
        let max = m.r16(block.wrapping_add(0x7E)) as i16 as i32;
        let v = by256(div0(health << 8, max).wrapping_shl(5));
        bar(m, h, off.wrapping_add(0x31), v as u32, BARS[0]);
    }
    let block = m.r32(PLAYER);
    let fatigue = m.r16(block.wrapping_add(0x9B)) as u32;
    if fatigue != 0 {
        let d = (m.r16(block.wrapping_add(0x28)) as i16 as i32)
            .wrapping_add(m.r16(block.wrapping_add(0x20)) as i16 as i32)
            .wrapping_shl(6);
        let v = udiv0(fatigue << 8, d as u32).wrapping_shl(5) >> 8;
        bar(m, h, off.wrapping_add(0x39), v, BARS[1]);
    }
    let block = m.r32(PLAYER);
    let points = (m.r16(block.wrapping_add(0x8D)) as i16 as i32).wrapping_add(m.r32(FREE_POINTS) as i32);
    if points > 0 {
        let max = m.r16(block.wrapping_add(0x8F)) as i16 as i32;
        let v = by256(div0(points.wrapping_shl(8), max).wrapping_shl(5));
        bar(m, h, off.wrapping_add(0x41), v as u32, BARS[2]);
    }
}

/// 5DB02: the hand icon: 2 when health is under a tenth of its maximum,
/// else 0 while a spell is on the player ([199D71]), else 3 or 1 by the
/// hand's state bits 0 and 1; -1 for none.
pub fn hand_icon(m: &Machine) -> i32 {
    let block = m.r32(PLAYER);
    let max = m.r16(block.wrapping_add(0x7E)) as i16 as i32;
    if (m.r16(block.wrapping_add(0x7C)) as i16 as i32) < max / 10 {
        2
    } else if m.r8(SPELLS_UP) != 0 {
        0
    } else if m.r8(HAND_STATE) & 1 != 0 {
        3
    } else if m.r8(HAND_STATE) & 2 != 0 {
        1
    } else {
        -1
    }
}

/// A compass picture `p` (header of signed words x, y, w, h; frames of
/// w x h bytes from +0Ah), frame `n`.
fn needle(m: &mut Machine, h: &mut impl HudHooks, p: u32, n: u32) {
    let (w, ht) = (sx(m.r16(p.wrapping_add(4))), sx(m.r16(p.wrapping_add(6))));
    let src = p.wrapping_add(0xA).wrapping_add(w.wrapping_mul(ht).wrapping_mul(n));
    let (x, y) = (sx(m.r16(p)), sx(m.r16(p.wrapping_add(2))));
    h.picture(m, x, y, w, ht, src);
}

/// 5D151: the compass: the rose turned to the heading's 32nd (7ED48),
/// the spinning needle (when [1940D6] bit 3) and the pointing one (bit
/// 4), then the case.
pub fn compass(m: &mut Machine, h: &mut impl HudHooks) {
    let heading = m.r16(m.r32(HEADING_OBJ).wrapping_add(3)) & 0x7FF;
    let p = m.r32(ROSE);
    needle(m, h, p, (heading >> 6) as u32);
    if m.r8(NEEDLES) & 8 != 0 {
        let n = spinner(m);
        let p = m.r32(SPINNER);
        needle(m, h, p, n);
    }
    if m.r8(NEEDLES) & 0x10 != 0 {
        let n = pointer(m, h);
        let p = m.r32(POINTER);
        needle(m, h, p, n);
    }
    let p = m.r32(CASE);
    let (x, y, w, ht) = (m.r16(p), m.r16(p.wrapping_add(2)), m.r16(p.wrapping_add(4)), m.r16(p.wrapping_add(6)));
    h.picture(m, x as u32, y as u32, w as u32, ht as u32, p.wrapping_add(0xC));
}

/// 7EDD3: the spinning needle's frame, a step on (of 32) once more than
/// 26h ticks of the BIOS clock have passed since the last.
pub fn spinner(m: &mut Machine) -> u32 {
    if m.r32(TICKS).wrapping_sub(m.r32(SPIN_AT)) > 0x26 {
        let n = rem0((m.r32(SPIN) as i32).wrapping_add(1), 0x20);
        m.w32(SPIN, n as u32);
        m.w32(SPIN_AT, m.r32(TICKS));
    }
    m.r32(SPIN)
}

/// 7ED6C: the pointing needle's frame: the heading from the camera to
/// the target over 40h, or with no target a random one of 32.
pub fn pointer(m: &mut Machine, h: &mut impl HudHooks) -> u32 {
    let target = m.r32(TARGET);
    if target != 0 {
        let cam = m.r32(CAMERA);
        let (x0, z0) = (m.r32(cam.wrapping_add(7)), m.r32(cam.wrapping_add(0xF)));
        let (x1, z1) = (m.r32(target.wrapping_add(7)), m.r32(target.wrapping_add(0xF)));
        ((h.heading(m, x0, z0, x1, z1) as i32) >> 6) as u32
    } else {
        rem0(rand(m) as i32, 0x20) as u32
    }
}
