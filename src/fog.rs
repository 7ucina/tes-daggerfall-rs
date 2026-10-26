//! The light of the hour: 50C23 (every frame, from 1025B) sets the view's
//! far distance [CEA24], the fog's shade table [14CC0C] and where the fog
//! starts (XnGine's 14D23C), and the background colour [196283] that
//! main's loop copies into [12B504] for the next frame's fill.
//!
//! Day is minutes 169h..437h of the day ([195BF4] mod 5A0h), [199808] 1.
//! The distance scales with the detail setting (the high byte of the word
//! at [195BF8]):
//! - outdoors ([1789FA] = 1) by night: (detail + 81h) * 600h, the table
//!   [195D20], fog from 200h short of the far end, background 0;
//! - outdoors by day: in a climate whose class (1FFF1) is 3 or has bit
//!   80h, (detail + 81h) * 300h with [195D18] + 3F00h, fog from 8,
//!   background 77h; elsewhere (detail + 81h) * C00h with [195CF4] +
//!   3F00h, fog from 200h short, background 0;
//! - inside, with the camera's [195AA4] +0Bh less 4Ch past the floor
//!   [12DE00] (10000: none), signed: (detail + 81h) * 300h with
//!   [195CF4] + 3F00h, fog from 4, background 6Bh; otherwise (detail +
//!   81h) * 600h, [195D20], fog from 200h short, background DFh.
//!
//! 14D23C(start) patches the fog's span code: from `start` to the far end
//! the shade steps 3F00h / (far - start); its reciprocal 1_0000_0000h /
//! start and the start's shade into the drawers (150056.., 15009B..),
//! with [CEA58] the fog's pass 150040. No fog (start FFFFFFFFh, or no
//! room before the far end) leaves [CEA58] the empty 14D300 and the fog
//! starting at the far end.
use crate::machine::Machine;

/// The view's far distance (8 fraction bits); its 16 low bits are patched
/// code bytes too.
pub const FAR: u32 = 0xC_EA24;
/// What the renderer calls after the spans: the fog's pass or nothing.
pub const POST: u32 = 0xC_EA58;
pub const FOG: u32 = 0x14_CC0C;
pub const FOG_START: u32 = 0x14_CC10;
pub const FOG_STEP: u32 = 0x14_CC14;
pub const FOG_FAR: u32 = 0x14_CC18;
/// The background colour main's loop copies into [12B504].
pub const BACKGROUND: u32 = 0x19_6283;
/// 1 by day (minutes 169h..437h).
pub const DAY: u32 = 0x19_9808;
const MINUTES: u32 = 0x19_5BF4;
const SETTINGS: u32 = 0x19_5BF8;
const AREA: u32 = 0x17_89FA;
const FLOOR: u32 = 0x12_DE00;
const CAMERA: u32 = 0x19_5AA4;
const DAY_TABLE: u32 = 0x19_5D20;
const DIM_TABLE: u32 = 0x19_5CF4;
const NIGHT_TABLE: u32 = 0x19_5D18;
const CLIMATES: u32 = 0x19_5E2A;
const FOG_PASS: u32 = 0x15_0040;
const NO_FOG: u32 = 0x14_D300;

/// x86 `div r/m32` of EDX:EAX; a zero divisor or a quotient past 32 bits
/// raises #DE, which XnGine's handler skips with EAX = EDX = 0.
fn udiv(hi: u32, lo: u32, d: u32) -> u32 {
    let n = ((hi as u64) << 32) | lo as u64;
    match n.checked_div(d as u64) {
        Some(q) if q <= u32::MAX as u64 => q as u32,
        _ => 0,
    }
}

/// 14D23C(start): the fog from `start` (FFFFFFFFh: none).
pub fn fog(m: &mut Machine, start: u32) {
    if start != 0xFFFF_FFFF {
        m.w32(FOG_START, start);
        let room = (m.r32(FAR) >> 8) as i32;
        if room > start as i32 {
            let span = room.wrapping_sub(start as i32) as u32;
            let table = m.r32(FOG);
            m.w32(0x15_00DF, table);
            m.w32(0x15_011C, table);
            let step = udiv(0, 0x3F00, span);
            for a in [0x15_009B, 0x15_00BC, 0x15_0103, FOG_STEP] {
                m.w32(a, step);
            }
            let inv = udiv(1, 0, start);
            for a in [0x15_0056, 0x15_0071, 0x15_00FA] {
                m.w32(a, inv);
            }
            let shade = start.wrapping_mul(step);
            m.w32(0x15_00D7, shade);
            m.w32(0x15_010A, shade);
            let far = udiv(0x100, 0, m.r32(FAR));
            m.w32(FOG_FAR, far);
            m.w32(POST, FOG_PASS);
            return;
        }
    }
    m.w32(POST, NO_FOG);
    m.w32(FOG_START, m.r32(FAR));
}

/// 50C23: the far distance, the fog and the background for the hour.
pub fn light(m: &mut Machine) {
    let minute = m.r32(MINUTES) % 0x5A0;
    let day = (minute as i32 > 0x168 && (minute as i32) < 0x438) as u32;
    m.w32(DAY, day);
    let detail = (m.r16(m.r32(SETTINGS)) as u32 >> 8) + 0x81;
    // (far scale, table, fog start: None for 200h short, background)
    let (scale, table, start, bg) = if m.r8(AREA) == 1 {
        if m.r32(DAY) == 0 {
            (0x600, m.r32(DAY_TABLE), None, 0)
        } else {
            let c = m.r8(CLIMATES + crate::encounter::climate_class(m));
            if c & 0x7F == 3 || c & 0x80 != 0 {
                (0x300, m.r32(NIGHT_TABLE).wrapping_add(0x3F00), Some(8), 0x77)
            } else {
                (0xC00, m.r32(DIM_TABLE).wrapping_add(0x3F00), None, 0)
            }
        }
    } else {
        let floor = m.r32(FLOOR);
        if floor != 10000 && m.r32(m.r32(CAMERA) + 0xB).wrapping_sub(0x4C) as i32 > m.r32(FLOOR) as i32 {
            (0x300, m.r32(DIM_TABLE).wrapping_add(0x3F00), Some(4), 0x6B)
        } else {
            (0x600, m.r32(DAY_TABLE), None, 0xDF)
        }
    };
    m.w32(FAR, detail.wrapping_mul(scale));
    m.w32(FOG, table);
    let start = start.unwrap_or_else(|| (m.r32(FAR) as i32 >> 8).wrapping_sub(0x200) as u32);
    fog(m, start);
    m.w8(BACKGROUND, bg);
}

/// What 3478D asks by address: 9A915(x, z), the dungeon block under a
/// point, and 8DD46(parent, p), moving `p` under `parent`.
pub trait LightHooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

const LIGHT: u32 = 0x13_6911;
const SKY_ON: u32 = 0x18_7CA8;
const LIGHT_RATE: u32 = 0x19_5AB0;
const BLOCK_KIND: u32 = 0x19_62A1;

/// 3478D, all but the open air's sky: with [187CA8] clear nothing; in a
/// dungeon ([1789FA] 3) the camera moves under the block it stands in
/// (9A915, 8DD46 when its parent isn't that block), the light [136911]
/// goes towards the block's +17h word (by [195AB0] / 400h of the way,
/// rounded towards 0; straight to it once the high parts match), and the
/// block's floor (+19h, signed) and kind (+13h) go to [12DE00] and
/// [1962A1]; inside a building ([1789FA] 2) the light follows the hour:
/// by night 18h, by day a ramp from 0 over the first 2Dh minutes after
/// 168h up to 3Fh and down over the last 2Dh, halved, in 100h's, at
/// least A00h. Anywhere else (the open air: the sky and the sun) it isn't
/// ported and answers false, having done nothing.
pub fn inside_light(m: &mut Machine, h: &mut impl LightHooks) -> bool {
    if m.r8(SKY_ON) == 0 {
        return true;
    }
    match m.r8(AREA) {
        3 => {
            let cam = m.r32(CAMERA);
            let (x, z) = (m.r32(cam + 7), m.r32(cam + 0xF));
            if m.faulted() {
                return true;
            }
            let block = h.call(m, 0x9_A915, &[x, z]);
            let parent = m.r32(m.r32(CAMERA) + 0x43);
            if m.faulted() {
                return true;
            }
            if parent != block {
                let cam = m.r32(CAMERA);
                h.call(m, 0x8_DD46, &[block, cam]);
            }
            let target = (m.r16(block + 0x17) as u32) << 8;
            let cur = m.r32(LIGHT);
            if target as i32 >> 8 == cur as i32 >> 8 {
                m.w32(LIGHT, (m.r16(block + 0x17) as u32) << 8);
            } else {
                let d = target.wrapping_sub(cur).wrapping_mul(m.r32(LIGHT_RATE)) as i32 / 0x400;
                m.w32(LIGHT, m.r32(LIGHT).wrapping_add(d as u32));
            }
            m.w32(FLOOR, m.r16(block + 0x19) as i16 as i32 as u32);
            m.w8(BLOCK_KIND, m.r8(block + 0x13));
            true
        }
        2 => {
            let minute = m.r32(MINUTES) % 0x5A0;
            let day = (minute as i32 > 0x168 && (minute as i32) < 0x438) as u32;
            m.w32(DAY, day);
            let v: i32 = if m.r32(DAY) == 0 {
                0x18
            } else {
                let t = minute as i32 - 0x168;
                if t < 0x2D {
                    t * 0x3F / 0x2D
                } else if t > 0x2A3 {
                    0x3F - (t - 0x2A3) * 0x3F / 0x2D
                } else {
                    0x3F
                }
            };
            m.w32(LIGHT, ((v >> 1) << 8) as u32);
            if (m.r32(LIGHT) as i32) < 0xA00 {
                m.w32(LIGHT, 0xA00);
            }
            true
        }
        _ => false,
    }
}
