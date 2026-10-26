//! The view's far plane and its fog, set each frame by 50C23 (main's
//! frame calls it before the sky): XnGine's far plane [CEA24] (8.8) from
//! the detail setting (the settings word's high byte), the fog's colour
//! table [14CC0C] and where the fog starts (14D23C, which patches the
//! fog's immediates into XnGine's span code), and the colour the view is
//! cleared to [196283]:
//! - outdoors (kind 1) by night: 600h a step, the night table [195D20],
//!   fog from 200h short of the far plane, clear 0;
//! - outdoors by day in fog or overcast (weather kind 3, or 80h): 300h a
//!   step, [195D18] + 3F00h, fog from 8, clear 77h;
//! - outdoors by day otherwise: C00h a step, the sky's ground picture
//!   [195CF4] + 3F00h, fog from 200h short, clear 0;
//! - elsewhere, with the block's fog height [12DE00] 2710h (none) or the
//!   camera at most 4Ch above it: 600h a step, the night table, fog from
//!   200h short, clear DFh; else 300h, the ground picture's, fog from 4,
//!   clear 6Bh.
//!
//! harness/gen_sky.py runs it before the sky in each case (the frame's
//! order) and tests/sky.rs compares what it sets.
use crate::machine::Machine;

/// The far plane (8.8).
pub const FAR: u32 = 0xC_EA24;
/// The fog: its colour table, where it starts, its step, 1/far.
const TABLE: u32 = 0x14_CC0C;
const START: u32 = 0x14_CC10;
const STEP: u32 = 0x14_CC14;
const PER_FAR: u32 = 0x14_CC18;
/// The span code's fog routine (150040 with fog, 14D300 a bare `ret`).
const ROUTINE: u32 = 0xC_EA58;
/// The colour the view is cleared to.
const CLEAR: u32 = 0x19_6283;
const MINUTES: u32 = 0x19_5BF4;
const DAY: u32 = 0x19_9808;
const AREA: u32 = 0x17_89FA;
const SETTINGS: u32 = 0x19_5BF8;
const WEATHERS: u32 = 0x19_5E2A;
const NIGHT_TABLE: u32 = 0x19_5D20;
const GREY_TABLE: u32 = 0x19_5D18;
const GROUND: u32 = 0x19_5CF4;
const BLOCK_FOG: u32 = 0x12_DE00;
const CAMERA: u32 = 0x19_5AA4;

/// The far plane for a step of `step`: (the detail + 81h) x step.
fn far(m: &mut Machine, step: u32) {
    let detail = (m.r16(m.r32(SETTINGS)) as u32) >> 8;
    m.w32(FAR, detail.wrapping_add(0x81).wrapping_mul(step));
}

/// 200h short of the far plane (8.8's whole part, signed).
fn short(m: &Machine) -> u32 {
    ((m.r32(FAR) as i32 >> 8) as u32).wrapping_sub(0x200)
}

/// 50C23 (see the module doc).
pub fn fog(m: &mut Machine) {
    let minute = m.r32(MINUTES) % 0x5A0;
    let day = (minute > 0x168 && minute < 0x438) as u32;
    m.w32(DAY, day);
    let (clear, start) = if m.r8(AREA) == 1 {
        if day == 0 {
            far(m, 0x600);
            m.w32(TABLE, m.r32(NIGHT_TABLE));
            (0, short(m))
        } else {
            let class = crate::encounter::climate_class(m);
            let w = m.r8(WEATHERS.wrapping_add(class));
            if w & 0x7F == 3 || w & 0x80 != 0 {
                far(m, 0x300);
                m.w32(TABLE, m.r32(GREY_TABLE).wrapping_add(0x3F00));
                (0x77, 8)
            } else {
                far(m, 0xC00);
                m.w32(TABLE, m.r32(GROUND).wrapping_add(0x3F00));
                (0, short(m))
            }
        }
    } else {
        let height = m.r32(BLOCK_FOG);
        let above = m.r32(m.r32(CAMERA).wrapping_add(0xB)).wrapping_sub(0x4C);
        if height == 0x2710 || (above as i32) <= (height as i32) {
            far(m, 0x600);
            m.w32(TABLE, m.r32(NIGHT_TABLE));
            (0xDF, short(m))
        } else {
            far(m, 0x300);
            m.w32(TABLE, m.r32(GROUND).wrapping_add(0x3F00));
            (0x6B, 4)
        }
    };
    table(m, start);
    m.w8(CLEAR, clear);
}

/// `n / d` (unsigned, 64 by 32) under the divide-error handler: 0 where
/// the quotient doesn't fit or `d` is 0.
fn udiv(n: u64, d: u32) -> u32 {
    if d == 0 || n / d as u64 > u32::MAX as u64 {
        return 0;
    }
    (n / d as u64) as u32
}

/// 14D23C: the fog from `start` (FFFFFFFFh: none) to the far plane: its
/// start, the table's step 3F00h over the distance, 1/start and 1/far,
/// patched into the span code's fog routine (150040), which becomes the
/// span code's [CEA58]. With no distance (start at or past the far
/// plane, signed) the fog is off: [CEA58] the bare `ret` 14D300 and the
/// start the far plane.
fn table(m: &mut Machine, start: u32) {
    if start != 0xFFFF_FFFF {
        m.w32(START, start);
        let whole = m.r32(FAR) >> 8;
        let span = whole.wrapping_sub(start);
        if (whole as i32) > (start as i32) {
            let t = m.r32(TABLE);
            m.w32(0x15_00DF, t);
            m.w32(0x15_011C, t);
            let step = udiv(0x3F00, span);
            for a in [0x15_009B, 0x15_00BC, 0x15_0103, STEP] {
                m.w32(a, step);
            }
            let inv = udiv(1 << 32, start);
            for a in [0x15_0056, 0x15_0071, 0x15_00FA] {
                m.w32(a, inv);
            }
            let at = start.wrapping_mul(step);
            m.w32(0x15_00D7, at);
            m.w32(0x15_010A, at);
            m.w32(PER_FAR, udiv(1 << 40, m.r32(FAR)));
            m.w32(ROUTINE, 0x15_0040);
            return;
        }
    }
    m.w32(ROUTINE, 0x14_D300);
    m.w32(START, m.r32(FAR));
}
