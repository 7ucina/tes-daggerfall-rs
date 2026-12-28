//! The Engine's drawing reached by address, routed to its ports (as
//! enginemove.rs routes movement): XnGine's picture copies 144ED8, 144F68
//! and 144FB4 (screen.rs), the font 12DB50, the message lines 7CBA1 and
//! 7CC66 (msgline.rs), the weapon hand's pictures CB473, CB381 and
//! CB39A (xnhand.rs). Before these the Engine's turns drew no HUD, no
//! messages and none of the screens' pictures reached by address
//! (tests/turns.rs against the original's whole turns).
//!
//! The palette's way to the VGA DAC is kept too (`Defaults::dac`, the
//! 768 6-bit values last sent), for the front end to show the screen in:
//! 12D851 (the palette at EAX to the DAC after the retrace, its address
//! kept at [12B500]), CD367 (an 8-bit palette shifted to 6 bits in place,
//! then 12D851: the travel map's FMAP_PAL.COL) and 4FF2E (the game's
//! palette [1997F4], [1940D7] bit 0 set), and CD33A (some entries of an
//! 8-bit palette: the sky's).
use crate::machine::Machine;

/// [12B500]: the palette 12D851 last sent.
const SENT: u32 = 0x12_B500;
/// The game's palette.
const GAME_PALETTE: u32 = 0x19_97F4;

/// 12D851: the 768 bytes at `p` to the DAC (`dac`, each value's low six
/// bits as the DAC keeps them), `p` kept at [12B500].
pub fn to_dac(m: &mut Machine, dac: &mut Vec<u8>, p: u32) {
    m.w32(SENT, p);
    dac.clear();
    dac.extend((0..768).map(|i| m.r8(p.wrapping_add(i)) & 0x3F));
}

/// 4FF2E: the game's palette ([1997F4]) to the DAC (12D851, `send`), then
/// [1940D7] bit 0 set.
pub fn palette_back(m: &mut Machine, send: &mut dyn FnMut(&mut Machine, u32)) {
    let p = m.r32(GAME_PALETTE);
    send(m, p);
    m.w8(0x19_40D7, m.r8(0x19_40D7) | 1);
}

/// 4FF11: main's palette step, which only calls 4FF2E (`palette_back`);
/// the Engine answers it as 4FF2E (enginestart.rs).
pub fn palette_step(m: &mut Machine, send: &mut dyn FnMut(&mut Machine, u32)) {
    palette_back(m, send);
}

/// CD367: the 8-bit palette at `p` (300h bytes) shifted to six bits in
/// place; the routine then jumps to 12D851 with `p` (`to_dac`, which
/// `answer` runs after it).
pub fn quarter(m: &mut Machine, p: u32) {
    for i in 0..0x300 {
        m.w8(p.wrapping_add(i), m.r8(p.wrapping_add(i)) >> 2);
    }
}

/// 12D8BD: the palette faded from [12B500]'s to `p`'s over `steps`
/// (EDX) retraces: each of the 768 values kept as 16.16 at 12BB78 with
/// its step (the difference over `steps`, `idiv`) at 12C778; each step
/// the 256 entries sent (the values' bits 16..23) then stepped; then
/// 12D851(p). The retrace waits are the hardware's (the harness's IN
/// alternates them); only the last palette sent stays on the DAC. A
/// `steps` of 0 does nothing.
pub fn fade(m: &mut Machine, dac: &mut Vec<u8>, p: u32, steps: u32) {
    if steps == 0 {
        return;
    }
    let cur = m.r32(SENT);
    for i in 0..0x300u32 {
        let to = (m.r8(p.wrapping_add(i)) as i32) << 16;
        let from = (m.r8(cur.wrapping_add(i)) as i32) << 16;
        m.w32(0x12_BB78 + 4 * i, from as u32);
        m.w32(0x12_C778 + 4 * i, to.wrapping_sub(from).wrapping_div(steps as i32) as u32);
    }
    let mut left = steps;
    loop {
        for i in 0..0x300u32 {
            let v = m.r32(0x12_BB78 + 4 * i).wrapping_add(m.r32(0x12_C778 + 4 * i));
            m.w32(0x12_BB78 + 4 * i, v);
        }
        left = left.wrapping_sub(1);
        if left == 0 {
            break;
        }
    }
    to_dac(m, dac, p);
}

/// CD33A: `n` (a word) entries from index `at` of the palette at `p`,
/// each value shifted right 2. (A count of 0 would `loop` round the 32
/// bits until the reads fault; no caller passes one.)
pub fn set_dac(m: &mut Machine, dac: &mut Vec<u8>, p: u32, at: u32, n: u32) {
    if dac.len() < 768 {
        dac.resize(768, 0);
    }
    let mut i = at & 0xFF;
    let mut src = p;
    for _ in 0..n & 0xFFFF {
        for k in 0..3 {
            dac[(i * 3 + k) as usize] = m.r8(src) >> 2;
            src = src.wrapping_add(1);
        }
        i = (i + 1) & 0xFF;
    }
}

/// The routed answer for `addr`, or None to leave it to the defaults.
pub fn answer(m: &mut Machine, dac: &mut Vec<u8>, addr: u32, args: &[u32]) -> Option<u32> {
    let a = |i: usize| args.get(i).copied().unwrap_or(0) as i32;
    match addr {
        0x14_4ED8 => {
            let _ = crate::screen::blit_stride(m, a(0), a(1), a(2), a(3), a(4) as u32, a(5));
            Some(0)
        }
        0x14_4F68 => {
            let _ = crate::screen::blit(m, a(0), a(1), a(2), a(3), a(4) as u32);
            Some(0)
        }
        0x14_4FB4 => {
            let _ = crate::screen::picture(m, a(0), a(1), a(2), a(3), a(4) as u32);
            Some(0)
        }
        // 144E84: the screen read back into a buffer (the arrow's 10x10
        // save under it at 1A5A68, a box's background)
        0x14_4E84 => {
            let _ = crate::screen::read_back(m, a(0), a(1), a(2), a(3), a(4) as u32, a(5));
            Some(0)
        }
        // CE31C: a block copied to the screen (the trade window's paper
        // doll, 922F6's draw); the caller that leaves out its stack
        // argument, the source's stride, is the spellmaker (37014 pushes
        // its icons' 28h)
        0xC_E31C if args.len() >= 4 => {
            let stride = if args.len() >= 5 { a(4) as u32 } else { 0x28 };
            let _ = crate::image::copy_block(m, a(0) as u32, a(1) as u32, a(2) as u32, a(3) as u32, stride);
            Some(0)
        }
        // 80637: the arrow's save put back where it was
        0x8_0637 => {
            crate::walk::arrow_off(m);
            Some(0)
        }
        // the weapon hand's pictures (xnhand.rs): CB473 at rest, CB381 a
        // swing's frame, CB39A a frame drawn (the riding picture's too)
        0xC_B473 => {
            let _ = crate::xnhand::rest(m, a(0) as u32, a(1) as u32);
            Some(a(0) as u32)
        }
        0xC_B381 => Some(crate::xnhand::frame(m, a(0) as u32, a(1) as u32).unwrap_or(0)),
        0xC_B39A => {
            let _ = crate::xnhand::draw(m, a(0) as u32, a(1) as u32, a(2) as u32);
            Some(0)
        }
        0x12_DB50 => {
            crate::screen::font_select(m, a(0) as u32);
            Some(0)
        }
        0x7_CBA1 => Some(crate::msgline::line(m, a(0) as u32)),
        0x7_CC66 => {
            let _ = crate::msgline::draw(m);
            Some(0)
        }
        // 12D8BD: a fade to the palette at EAX (EAX kept)
        0x12_D8BD => {
            fade(m, dac, a(0) as u32, a(1) as u32);
            Some(a(0) as u32)
        }
        // 12D851 leaves EAX's low byte the last index sent (FFh)
        0x12_D851 => {
            to_dac(m, dac, a(0) as u32);
            Some(a(0) as u32 | 0xFF)
        }
        0xC_D367 => {
            let p = a(0) as u32;
            quarter(m, p);
            to_dac(m, dac, p);
            Some(p | 0xFF)
        }
        // CD33A: EBX entries from index EDX (low byte) of the 8-bit
        // palette at EAX, each shifted to six bits (the sky's colours)
        0xC_D33A => {
            set_dac(m, dac, a(0) as u32, a(1) as u32, a(2) as u32);
            Some(0)
        }
        0x4_FF2E => {
            palette_back(m, &mut |m, p| to_dac(m, dac, p));
            Some(0)
        }
        _ => None,
    }
}
