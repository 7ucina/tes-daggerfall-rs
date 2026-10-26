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
use crate::random::rand;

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

const TRAIL_AT: u32 = 0x1A_4FB8;
const TRAIL_STEPS: u32 = 0x1A_4FCC;
const TRAIL2_AT: u32 = 0x1A_4FC8;
const TRAIL2_STEPS: u32 = 0x1A_4FD4;
/// Where the last footstep was (x, z).
const STEP_X: u32 = 0x1A_4FBC;
const STEP_Z: u32 = 0x1A_4FC4;
const WALKING: u32 = 0x19_6277;
const FEET: u32 = 0x19_40D7;
const SWIMMING: u32 = 0x19_627D;
const SWIM_KIND: u32 = 0x19_627C;
const LEVITATING: u32 = 0x19_62A0;
const FLOOR_AT: u32 = 0x12_DE00;
const BLOCK: u32 = 0x19_5AB4;
const PLAYER: u32 = 0x19_5BE0;
/// The footsteps' samples, by ground (two feet each).
const STEP_SAMPLES: u32 = 0x18_7670;

/// 76DB9: the camera's place into the trail at its index (mod 32), and
/// into the second trail as well while walking ([196277]).
pub fn trail_step(m: &mut Machine) {
    for (table, at, steps, on) in [(TRAIL, TRAIL_AT, TRAIL_STEPS, true), (TRAIL2, TRAIL2_AT, TRAIL2_STEPS, false)] {
        if !on && m.r8(WALKING) == 0 {
            return;
        }
        for k in 0..3 {
            let v = m.r32(m.r32(CAMERA) + 7 + 4 * k);
            m.w32(table.wrapping_add(m.r32(at).wrapping_mul(0xC)).wrapping_add(4 * k), v);
        }
        m.w32(at, crate::random::rem0(m.r32(at).wrapping_add(1) as i32, 0x20) as u32);
        m.w32(steps, m.r32(steps).wrapping_add(1));
    }
}

/// 76B50: a footstep each 100 units (C7FD9) the walking camera goes: the
/// trail step (76DB9), and unless the player is a ghost of bit 600h (the
/// record's +40h word), the ground's sound (187670, the feet alternating
/// on [1940D7] bit 40h) at the camera (69938): outdoors 4, or 6 in a
/// climate of class 5; in a building 2; in a dungeon the block's floor
/// kind (+4 of [195AB4], 0..4) doubled, 8 above the floor, 10 swimming
/// unless in water of kind 1 (there no step at all); 10 levitating.
/// `stale`: the kind for an area byte other than 1..3, which the
/// original leaves its stack word.
pub fn footstep(m: &mut Machine, h: &mut impl AmbientHooks, stale: u32) {
    let cam = m.r32(CAMERA);
    let d = crate::attack::across(m.r32(STEP_X), m.r32(STEP_Z), m.r32(cam + 7), m.r32(cam + 0xF)) as i32;
    if d <= 100 || m.r8(WALKING) == 0 {
        return;
    }
    m.w32(STEP_X, m.r32(m.r32(CAMERA) + 7));
    m.w32(STEP_Z, m.r32(m.r32(CAMERA) + 0xF));
    let mut kind = stale;
    match m.r8(AREA) {
        1 => {
            let class = crate::encounter::climate_class(m);
            kind = if m.r8(CLIMATES.wrapping_add(class)) & 0x7F == 5 { 6 } else { 4 };
        }
        2 => kind = 2,
        3 => {
            let mut k = m.r8(m.r32(BLOCK) + 4) as i8 as i32;
            if !(0..=4).contains(&k) {
                k = 0;
            }
            kind = (k << 1) as u32;
            let floor = m.r32(FLOOR_AT);
            if floor != 10000 && (m.r32(m.r32(CAMERA) + 0xB) as i32) > floor as i32 && m.r8(SWIMMING) == 0 {
                kind = 8;
            }
            if m.r8(SWIMMING) != 0 {
                if m.r8(SWIM_KIND) == 1 {
                    return;
                }
                kind = 10;
            }
        }
        _ => {}
    }
    if m.r8(LEVITATING) != 0 {
        kind = 10;
    }
    trail_step(m);
    if m.r16(m.r32(PLAYER) + 0x40) & 0x600 == 0 {
        if m.r8(FEET) & 0x40 != 0 {
            kind = kind.wrapping_add(1);
        }
        m.w8(FEET, m.r8(FEET) ^ 0x40);
        if m.faulted() {
            return;
        }
        let sample = m.r8(STEP_SAMPLES.wrapping_add(kind)) as u32;
        let cam = m.r32(CAMERA);
        h.call(m, 0x6_9938, &[sample, cam, 100]);
    }
}

/// The day flag (by day outdoors) and the building record.
const DAY: u32 = 0x19_9808;
const BUILDING: u32 = 0x19_5A9C;

/// 78235, every frame: the area's chance sounds at the camera (69938, at
/// volume 100), each on its own rand() below a bound:
/// - outdoors (area 1): inside the area's rectangle (8661C) of a town of
///   kind 0Ch, 10h then 17Fh (each 30 in 32768); by day ([199808]) where
///   the climate's sky kind (195E2A by 1FFF1's class) isn't 3, 4, 5 or of
///   bit 80h, 12Ch or 12Dh (30, the pick a second rand's low bit); with
///   the player's +40h bits 600h, 16Fh (80);
/// - in a dungeon (area 3) with water ([12DE00] not 2710h), 12Eh at the
///   camera's x and z and the water's level (699D8, 50);
/// - in a building (area 2) of kind 5 (+18h of [195A9C]), 178h (100);
/// - then anywhere, the player's +43h byte above 8: 276Ah (50).
pub fn chances(m: &mut Machine, h: &mut impl AmbientHooks) {
    match m.r8(AREA) {
        1 => {
            let cam = m.r32(CAMERA);
            let inside = crate::arrive::in_area(m, m.r32(cam + 7), m.r32(cam + 0xF));
            for sample in [0x10, 0x17F] {
                if inside && m.r8(m.r32(crate::enter::LOCATION) + 0x22) == 0xC && rand(m) < 0x1E {
                    let cam = m.r32(CAMERA);
                    if m.faulted() {
                        return;
                    }
                    h.call(m, 0x6_9938, &[sample, cam, 100]);
                }
            }
            let class = crate::encounter::climate_class(m);
            let k = m.r8(CLIMATES.wrapping_add(class));
            let clouded = k == 4 || k == 5 || k == 3 || k & 0x80 != 0;
            if m.r32(DAY) != 0 && !clouded && rand(m) < 0x1E {
                let cam = m.r32(CAMERA);
                let sample = (rand(m) & 1) + 0x12C;
                if m.faulted() {
                    return;
                }
                h.call(m, 0x6_9938, &[sample, cam, 100]);
            }
            if m.r16(m.r32(PLAYER) + 0x40) & 0x600 != 0 && rand(m) < 0x50 {
                let cam = m.r32(CAMERA);
                if m.faulted() {
                    return;
                }
                h.call(m, 0x6_9938, &[0x16F, cam, 100]);
            }
        }
        3 => {
            if m.r32(FLOOR_AT) != 10000 && rand(m) < 0x32 {
                let cam = m.r32(CAMERA);
                let (x, z) = (m.r32(cam + 7), m.r32(cam + 0xF));
                let level = m.r32(FLOOR_AT);
                if m.faulted() {
                    return;
                }
                h.call(m, 0x6_99D8, &[0x12E, x, level, z, 100]);
            }
        }
        2 => {
            if m.r8(m.r32(BUILDING) + 0x18) == 5 && rand(m) < 0x64 {
                let cam = m.r32(CAMERA);
                if m.faulted() {
                    return;
                }
                h.call(m, 0x6_9938, &[0x178, cam, 100]);
            }
        }
        _ => {}
    }
    if m.r8(m.r32(PLAYER) + 0x43) > 8 && rand(m) < 0x32 {
        let cam = m.r32(CAMERA);
        if m.faulted() {
            return;
        }
        h.call(m, 0x6_9938, &[0x276A, cam, 100]);
    }
}
