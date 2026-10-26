//! The ambient sounds and the camera's trail (sound.c, and 76CF7):
//! - 69B7F, every frame: outdoors the rain (sample 181h, while the
//!   climate's class is 4) and the birds (177h, by day: [196280] clear and
//!   the class below 2) loop on the camera, and the dungeon's loop is let
//!   go; elsewhere those two stop, and the dungeon's own loop (F2h, from
//!   [1A3F1C]) starts while [1A3F18] is below 300 and channel 3's handle
//!   is free, or its position follows [1A3F1C] while it plays (or it stops
//!   past 300);
//! - 69A62(sample, obj): a looping sound on channel 3 (85A51 the sample,
//!   68F5E at priority -1), -1 with sound off;
//! - 69D36: those three loops stopped, then 69DAA: every channel's SOS
//!   handle let go (A2460 asked, A2687 when it isn't done) and marked free
//!   (12345678h), and [1A5AD0] -1;
//! - 76CF7: the trail of 32 points behind the camera (the two tables at
//!   1A4CA0 and 1A4E20, 0Ch each) all set to where the camera is.
use crate::machine::Machine;

/// What these ask by address: 85A51 (a sample's address), 68F5E (play,
/// sound.rs), 696A3 (stop a channel, sound.rs), A2460 / A2687 (SOS).
pub trait AmbientHooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

const SOUND_ON: u32 = 0x1A_3F5D;
const SAMPLE_LEN: u32 = 0x19_5CB4;
const DIGI: u32 = 0x18_DD60;
/// Channel 0's SOS handle (10Ch apart); 12345678h: free.
const HANDLES: u32 = 0x1A_3BD8;
const FREE: u32 = 0x1234_5678;
const LAST: u32 = 0x1A_5AD0;
/// The loops' channels: the dungeon's, the birds', the rain's.
pub const DUNGEON_LOOP: u32 = 0x1A_3F28;
pub const BIRDS: u32 = 0x1A_3F24;
pub const RAIN: u32 = 0x1A_3F20;
const DUNGEON_AT: u32 = 0x1A_3F1C;
const DUNGEON_NEAR: u32 = 0x1A_3F18;
const DUNGEON_POS: u32 = 0x1A_3F08;
/// Channel 3's handle.
const CHANNEL3: u32 = 0x1A_3EFC;
const AREA: u32 = 0x17_89FA;
const CLIMATES: u32 = 0x19_5E2A;
const TOWN_DAY: u32 = 0x19_6280;
const CAMERA: u32 = 0x19_5AA4;
const TRAIL: u32 = 0x1A_4CA0;
const TRAIL2: u32 = 0x1A_4E20;

/// 69A62(sample, obj): a looping sound coming from `obj`.
pub fn play_loop(m: &mut Machine, h: &mut impl AmbientHooks, sample: u32, obj: u32) -> u32 {
    if m.r8(SOUND_ON) == 0 {
        return 0xFFFF_FFFF;
    }
    let s = h.call(m, 0x8_5A51, &[sample]);
    let len = m.r32(SAMPLE_LEN);
    h.call(m, 0x6_8F5E, &[s, len, obj, 0xFFFF_FFFF])
}

fn stop(m: &mut Machine, h: &mut impl AmbientHooks, at: u32) {
    if m.r32(at) != 0 {
        let ch = m.r32(at);
        h.call(m, 0x6_96A3, &[ch]);
        m.w32(at, 0);
    }
}

/// 69B7F: the ambient loops for this frame.
pub fn frame(m: &mut Machine, h: &mut impl AmbientHooks) {
    if m.r8(AREA) == 1 {
        stop(m, h, DUNGEON_LOOP);
        let class = crate::encounter::climate_class(m);
        if m.r8(CLIMATES + class) & 0x7F == 4 {
            if m.r32(RAIN) == 0 {
                let cam = m.r32(CAMERA);
                let c = play_loop(m, h, 0x181, cam);
                m.w32(RAIN, c);
            }
        } else {
            stop(m, h, RAIN);
        }
        if m.r8(TOWN_DAY) == 0 && m.r8(CLIMATES + crate::encounter::climate_class(m)) < 2 {
            if m.r32(BIRDS) == 0 {
                let cam = m.r32(CAMERA);
                let c = play_loop(m, h, 0x177, cam);
                m.w32(BIRDS, c);
            }
        } else {
            stop(m, h, BIRDS);
        }
    } else {
        stop(m, h, RAIN);
        stop(m, h, BIRDS);
        if (m.r32(DUNGEON_NEAR) as i32) < 300 && m.r32(DUNGEON_LOOP) == 0 && m.r32(CHANNEL3) == FREE {
            let at = m.r32(DUNGEON_AT);
            let c = play_loop(m, h, 0xF2, at);
            m.w32(DUNGEON_LOOP, c);
        } else if m.r32(DUNGEON_LOOP) == 0 || (m.r32(DUNGEON_NEAR) as i32) < 300 {
            m.w32(DUNGEON_POS, m.r32(DUNGEON_AT));
        } else {
            stop(m, h, DUNGEON_LOOP);
        }
    }
}

/// 69D36: the loops stopped and every channel let go (69DAA).
pub fn all_off(m: &mut Machine, h: &mut impl AmbientHooks) {
    stop(m, h, DUNGEON_LOOP);
    stop(m, h, BIRDS);
    stop(m, h, RAIN);
    release(m, h);
}

/// 69DAA: every channel's SOS handle let go and marked free.
pub fn release(m: &mut Machine, h: &mut impl AmbientHooks) {
    for i in 0..4 {
        let at = HANDLES + i * 0x10C;
        if m.r32(at) != FREE {
            let (digi, hd) = (m.r32(DIGI), m.r32(at));
            if h.call(m, 0xA_2460, &[digi, hd]) as u16 == 0 {
                let (digi, hd) = (m.r32(DIGI), m.r32(at));
                h.call(m, 0xA_2687, &[digi, hd]);
            }
            m.w32(at, FREE);
        }
    }
    m.w32(LAST, 0xFFFF_FFFF);
}

/// 76CF7: the camera's trail all at the camera.
pub fn trail(m: &mut Machine) {
    for a in [0x1A_4FC8, 0x1A_4FD4, 0x1A_4FB8, 0x1A_4FCC] {
        m.w32(a, 0);
    }
    for i in 0..0x20 {
        for k in 0..3 {
            let v = m.r32(m.r32(CAMERA) + 7 + 4 * k);
            m.w32(TRAIL2 + 0xC * i + 4 * k, v);
            m.w32(TRAIL + 0xC * i + 4 * k, m.r32(TRAIL2 + 0xC * i + 4 * k));
        }
    }
}
