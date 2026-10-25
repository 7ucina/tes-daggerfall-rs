//! Walking (intrface.c): the speed and steering for the frame (81EF4 and
//! the direction handlers CAE00 dispatches to, 80727..80A22), a step along
//! the heading (820AF), up or down (8227A), gravity (80CF9), the view's
//! lean (80EA4, 80F2F) and the hooves (82376), against the original
//! (harness/gen_walk.py). Moving with collisions (234EB, collision.c) is
//! 3D work: a hook, like the sounds and the click 80A72.

use crate::machine::Machine;
use crate::motion::{STEP, WALKING};

/// What walking reaches by address: 234EB (the camera moved with
/// collisions), the sounds (69938 play, 69AB8 a looping sound, 696A3 stop,
/// 696F9 still playing), 80A72 (a click at the cursor).
pub trait WalkHooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

/// The camera (the player's moving object).
const CAMERA: u32 = 0x19_5AA4;
/// The player's block.
const PLAYER: u32 = 0x19_5BE0;
/// The vehicle (the view's turns: +1 pitch, +3 heading, +5 roll).
const VEHICLE: u32 = 0x19_5A98;
/// The move asked of 234EB: x, y, z, the headings, then the shape.
pub const MOVE: u32 = 0x18_7C86;
/// The step's 1/32 remainders (x, z).
const REM_X: u32 = 0x1A_5A64;
const REM_Z: u32 = 0x1A_5A60;
/// The heading's offset for a sidestep (0, 200h, 400h, -200h).
pub const SIDE: u32 = 0x1A_5B08;
/// The collision state (bit 2 a step, bit 3 off the map, ...).
pub const STATE: u32 = 0x19_6D64;
/// The speed this frame and the frame's (195F4E, frame.rs player_frame).
pub const SPEED: u32 = 0x17_8A01;
pub const FRAME_SPEED: u32 = 0x19_5F4E;
/// The fall's speed (ai.rs's FALL).
const FALL: u32 = 0x19_5AB8;
/// The turn this frame.
pub const TURN: u32 = 0x1A_5AF4;
/// The direction the keys ask (-1: none).
pub const DIRECTION: u32 = 0x1A_5B32;
/// XnGine's mouse buttons.
const BUTTONS: u32 = 0x12_AC00;

/// The shape 234EB moves the camera as: standing 187B6Eh, crouched
/// ([1940DB] bit 2) 187C12h, riding (+40h bits 600h) 187C3Ch, climbing
/// ([1940DB] bit 20h) 187BB8h.
fn shape(m: &mut Machine) {
    let s = if m.r8(0x19_40DB) & 4 != 0 { 0x18_7C12 } else { 0x18_7B6E };
    m.w32(MOVE + 0x18, s);
    let p = m.r32(PLAYER);
    let s = if m.r16(p + 0x40) & 0x600 != 0 { 0x18_7C3C } else { m.r32(MOVE + 0x18) };
    m.w32(MOVE + 0x18, s);
    if m.r8(0x19_40DB) & 0x20 != 0 {
        m.w32(MOVE + 0x18, 0x18_7BB8);
    }
}

fn headings(m: &mut Machine) {
    for (k, off) in [(0xC, 1), (0x10, 3), (0x14, 5)] {
        let c = m.r32(CAMERA);
        let v = m.r16(c + off) as i16 as u32;
        m.w32(MOVE + k, v);
    }
}

/// Signed division by 2^n toward zero (the 'sar/shl/sbb/sar' idiom).
fn sdiv(v: u32, n: u32) -> u32 {
    let v = v as i32;
    (if v < 0 { v.wrapping_add((1 << n) - 1) } else { v } >> n) as u32
}

/// 820AF: one step of `d` along the camera's heading plus [SIDE]: the
/// polar point (CE6E2) in 1/32 units, remainders carried; off the map (x
/// outside 4000h..1F3C000h, z outside 4000h..F9C000h) [STATE] gets bit 3
/// and that (as a word) is the result; else the shape, [STATE] bit 2 for
/// a step (cleared for none), and 234EB moves the camera: its result.
pub fn step(m: &mut Machine, h: &mut impl WalkHooks, d: u32) -> u32 {
    let c = m.r32(CAMERA);
    let a = (m.r16(c + 3) as i16 as u32).wrapping_add(m.r32(SIDE)) & 0x7FF;
    let (px, pz) = crate::ai::polar(m, a, d << 5);
    let x = px.wrapping_add(m.r32(c + 7) << 5).wrapping_add(m.r32(REM_X));
    let z = pz.wrapping_add(m.r32(c + 0xF) << 5).wrapping_add(m.r32(REM_Z));
    m.w32(REM_X, x & 0x1F);
    m.w32(REM_Z, z & 0x1F);
    m.w32(MOVE, sdiv(x, 5));
    let y = m.r32(c + 0xB);
    m.w32(MOVE + 4, y);
    m.w32(MOVE + 8, sdiv(z, 5));
    headings(m);
    let (mx, mz) = (m.r32(MOVE) as i32, m.r32(MOVE + 8) as i32);
    if !(0x4000..=0x1F3_C000).contains(&mx) || !(0x4000..=0xF9_C000).contains(&mz) {
        m.w8(STATE, m.r8(STATE) | 8);
        return m.r16(STATE) as i16 as u32;
    }
    shape(m);
    if d != 0 {
        m.w8(STATE, m.r8(STATE) | 4);
    } else {
        m.w8(STATE, m.r8(STATE) & 0xFB);
    }
    let cam = m.r32(CAMERA);
    h.call(m, 0x2_34EB, &[cam, 0, MOVE, 1])
}

/// 8227A: the camera moved up or down by `dy` (no step: [STATE] bit 2
/// cleared) through 234EB.
pub fn rise(m: &mut Machine, h: &mut impl WalkHooks, dy: u32) -> u32 {
    let c = m.r32(CAMERA);
    let (x, y, z) = (m.r32(c + 7), m.r32(c + 0xB), m.r32(c + 0xF));
    m.w32(MOVE, x);
    m.w32(MOVE + 4, y.wrapping_add(dy));
    m.w32(MOVE + 8, z);
    headings(m);
    shape(m);
    m.w8(STATE, m.r8(STATE) & 0xFB);
    let cam = m.r32(CAMERA);
    h.call(m, 0x2_34EB, &[cam, 0, MOVE, 1])
}

/// The water's level (10000: none).
const WATER: u32 = 0x12_DE00;
/// The floor under the camera.
const FLOOR: u32 = 0x19_5C74;
/// Swimming.
const SWIMMING: u32 = 0x19_627D;

/// 80CF9: gravity on `obj` (the camera) for `body` (a block). The player
/// in water deeper than 32h ([WATER] not 10000, the object 32h below its
/// level): swimming ([SWIMMING] 1, the splash 69938(56h, obj, 100) as it
/// starts), no fall. Else not swimming; levitating (+89h bit 3) nothing
/// more; the player climbing ([1940DB] bit 20h) no fall; else +8Ah bit 40h
/// starts a fall of 3C00h, and while 50h above the floor or not rising the
/// fall's speed grows by step x 18800h / 1000 and the object drops by
/// speed x step / 1000 / 256 (toward zero); landed and rising, speed 0.
pub fn gravity(m: &mut Machine, h: &mut impl WalkHooks, obj: u32, body: u32) {
    let water = m.r32(WATER);
    if water != 10000 && body == m.r32(PLAYER) && (m.r32(obj + 0xB).wrapping_sub(0x32) as i32) > water as i32 {
        if m.r8(SWIMMING) == 0 {
            h.call(m, 0x6_9938, &[0x56, obj, 100]);
        }
        m.w8(SWIMMING, 1);
        m.w32(FALL, 0);
        return;
    }
    m.w8(SWIMMING, 0);
    if m.r8(body + 0x89) & 8 != 0 {
        return;
    }
    if body == m.r32(PLAYER) && m.r8(0x19_40DB) & 0x20 != 0 {
        m.w32(FALL, 0);
        return;
    }
    if m.r8(body + 0x8A) & 0x40 != 0 {
        m.w32(FALL, 0x3C00);
    }
    if (m.r32(obj + 0xB).wrapping_sub(0x50) as i32) <= m.r32(FLOOR) as i32 && (m.r32(FALL) as i32) < 0 {
        m.w32(FALL, 0);
        return;
    }
    let t = m.r32(STEP);
    let g = (t.wrapping_mul(0x1_8800) as i32) / 1000;
    m.w32(FALL, m.r32(FALL).wrapping_add(g as u32));
    let d = (m.r32(FALL).wrapping_mul(t) as i32) / 1000;
    let y = m.r32(obj + 0xB).wrapping_add(sdiv(d as u32, 8));
    m.w32(obj + 0xB, y);
}

/// 80EA4: lean the view by `turn`: unless [1A5B34], a turn left (below 0)
/// rolls the vehicle's +5 down by 8 (11 bits: the high byte & 7) to no
/// lower than turn + 7FFh; a turn right up by 8 to no higher than turn.
pub fn lean(m: &mut Machine, turn: u32) {
    if m.r8(0x1A_5B34) != 0 {
        return;
    }
    let v = m.r32(VEHICLE);
    let t = turn as i32;
    if t < 0 {
        m.w16(v + 5, m.r16(v + 5).wrapping_sub(8));
        m.w8(v + 6, m.r8(v + 6) & 7);
        if (m.r16(v + 5) as i16 as i32) < t.wrapping_add(0x7FF) {
            m.w16(v + 5, t.wrapping_add(0x7FF) as u16);
        }
    } else {
        m.w16(v + 5, m.r16(v + 5).wrapping_add(8));
        if m.r16(v + 5) as i16 as i32 > t {
            m.w16(v + 5, t as u16);
        }
    }
}

/// 80F2F: the view levels out: a roll below 400h comes down by 8 (to no
/// lower than 0), one from 400h goes up by 8 (past 7FFh: 0).
pub fn level(m: &mut Machine) {
    let v = m.r32(VEHICLE);
    let r = m.r16(v + 5);
    if r == 0 {
        return;
    }
    if (r as i16 as i32) < 0x400 {
        m.w16(v + 5, r.wrapping_sub(8));
        if (m.r16(v + 5) as i16) < 0 {
            m.w16(v + 5, 0);
        }
    } else {
        m.w16(v + 5, r.wrapping_add(8));
        if m.r16(v + 5) as i16 as i32 > 0x7FF {
            m.w16(v + 5, 0);
        }
    }
}

/// The riding sound's handle (-1: none) and the sound it plays.
const RIDE_SOUND: u32 = 0x1A_5AD0;
const RIDE_KIND: u32 = 0x1A_5ADC;

/// 82376: riding (+40h bits 600h), the hooves: standing still (`speed`
/// 0) the sound stops once done (696F9, 696A3); moving, sound 16Eh above
/// three quarters of the frame's speed, else 16Dh, a cart's (bit 400h)
/// 174h, started (69AB8(kind, camera, 100)) or restarted for a new kind.
pub fn ride_sound(m: &mut Machine, h: &mut impl WalkHooks, speed: u32) {
    let p = m.r32(PLAYER);
    if m.r16(p + 0x40) & 0x600 == 0 {
        return;
    }
    let fs = m.r16(FRAME_SPEED) as i16 as i32;
    let mut kind = if fs - (fs >> 2) < speed as i32 { 0x16E } else { 0x16D };
    if m.r16(p + 0x40) & 0x400 != 0 {
        kind = 0x174;
    }
    if speed == 0 {
        let s = m.r32(RIDE_SOUND);
        if s != 0xFFFF_FFFF && h.call(m, 0x6_96F9, &[s]) == 0 {
            h.call(m, 0x6_96A3, &[s]);
            m.w32(RIDE_SOUND, 0xFFFF_FFFF);
        }
        return;
    }
    let cam = m.r32(CAMERA);
    if m.r32(RIDE_SOUND) == 0xFFFF_FFFF {
        let s = h.call(m, 0x6_9AB8, &[kind, cam, 100]);
        m.w32(RIDE_SOUND, s);
    } else if kind != m.r32(RIDE_KIND) {
        let s = m.r32(RIDE_SOUND);
        h.call(m, 0x6_96A3, &[s]);
        let s = h.call(m, 0x6_9AB8, &[kind, cam, 100]);
        m.w32(RIDE_SOUND, s);
    }
    m.w32(RIDE_KIND, kind);
}

/// The steering factors (words, x 1/256) and the turn's scale.
const F_DOWN: u32 = 0x1A_5B24;
const F_RIGHT: u32 = 0x1A_5B26;
const F_LEFT: u32 = 0x1A_5B2C;
const F_UP: u32 = 0x1A_5B2E;
const SCALE: u32 = 0x1A_5AFC;
/// XnGine's view lean the steering sets (C5400).
const VIEW_LEAN: u32 = 0xC_5400;

fn scaled(m: &Machine, v: u32, f: u32) -> u32 {
    sdiv((m.r16(f) as i16 as u32).wrapping_mul(v), 8)
}

fn turning(m: &Machine, f: u32) -> u32 {
    let a = ((m.r16(f) as i16 as u32) << 6).wrapping_mul(m.r32(SCALE));
    let a = m.r32(STEP).wrapping_mul(a);
    sdiv(((a as i32) / 1000) as u32, 8)
}

/// CAE00 (XnGine's jump table at CAF00, into 80727..80A22): what
/// direction `dir` does to the turn [TURN], the speed [SPEED], the
/// sidestep [SIDE] and the view's lean [C5400]: 0 forward turning left
/// (speed x up / 256, turn -(left)), 1 forward (speed x up / DCh, no
/// turn), 2 forward turning right, 3 turning left, 4 standing (with the
/// left button a click: 80A72(0)), 5 turning right, 6 back-left (speed x
/// left, side -200h), 7 back (speed x down, side 400h), 8 back-right
/// (speed x right, side 200h). The table's later entries jump elsewhere
/// (not modelled): None.
pub fn steer(m: &mut Machine, h: &mut impl WalkHooks, dir: u32) -> Option<()> {
    let speed = m.r16(SPEED) as i16 as u32;
    match dir {
        0 => {
            m.w32(VIEW_LEAN, 8);
            m.w32(TURN, turning(m, F_LEFT).wrapping_neg());
            m.w16(SPEED, scaled(m, speed, F_UP) as u16);
        }
        1 => {
            m.w32(TURN, 0);
            let v = (m.r16(F_UP) as i16 as i32).wrapping_mul(speed as i32) / 0xDC;
            m.w16(SPEED, v as u16);
        }
        2 => {
            m.w32(VIEW_LEAN, 0xFFFF_FFF8);
            m.w32(TURN, turning(m, F_RIGHT));
            m.w16(SPEED, scaled(m, speed, F_UP) as u16);
        }
        3 => {
            m.w32(VIEW_LEAN, 8);
            m.w32(TURN, turning(m, F_LEFT).wrapping_neg());
            m.w16(SPEED, 0);
        }
        4 => {
            m.w16(SPEED, 0);
            m.w32(SIDE, 0);
            m.w32(TURN, 0);
            if m.r8(BUTTONS) & 1 != 0 {
                h.call(m, 0x8_0A72, &[0]);
            }
        }
        5 => {
            m.w32(VIEW_LEAN, 0xFFFF_FFF8);
            m.w32(TURN, turning(m, F_RIGHT));
            m.w16(SPEED, 0);
        }
        6 => {
            m.w32(VIEW_LEAN, 4);
            m.w16(SPEED, scaled(m, speed, F_LEFT) as u16);
            m.w32(SIDE, 0xFFFF_FE00);
        }
        7 => {
            m.w32(SIDE, 0x400);
            m.w16(SPEED, scaled(m, speed, F_DOWN) as u16);
        }
        8 => {
            m.w32(VIEW_LEAN, 0xFFFF_FFFC);
            m.w32(SIDE, 0x200);
            m.w16(SPEED, scaled(m, speed, F_RIGHT) as u16);
        }
        _ => return None,
    }
    Some(())
}

/// The cursor and the steering region's size.
const CURSOR_X: u32 = 0x12_AC04;
const CURSOR_Y: u32 = 0x12_AC06;
const REGION_W: u32 = 0x1A_5B28;
const REGION_H: u32 = 0x1A_5B2A;
/// The ticks when the keys' turning began, and its longest.
const TURN_START: u32 = 0x1A_5AE8;
const TURN_MAX: u32 = 0x17_88CF;

/// 81EF4: the speed for the frame from the steering. With the left button
/// held and no key direction ([DIRECTION] -1): the turn's scale is the
/// longest, and the factors come from where the cursor stands in its
/// region (corner `rx`, `ry`): right and down (cursor - corner) x 256 /
/// size, left and up (size - that) x 256 / size; with a key direction the
/// scale is the ticks since the turn began, at most the longest. Then no
/// sidestep, [SPEED] the frame's speed, and unless levitating (+89h bit
/// 0) the direction `dir` steers (CAE00) with the button (not in the
/// mouse-look mode [195E7A] 1) or a key direction; else no speed, turn or
/// sidestep. [WALKING]: the speed above 2.
pub fn speed(m: &mut Machine, h: &mut impl WalkHooks, dir: u32, rx: u32, ry: u32) -> Option<()> {
    let keys = m.r16(DIRECTION) as i16 as i32;
    if m.r8(BUTTONS) & 1 != 0 || keys != -1 {
        if keys == -1 {
            m.w32(SCALE, m.r32(TURN_MAX));
            let cx = (m.r16(CURSOR_X) as i16 as u32).wrapping_sub(rx);
            let cy = (m.r16(CURSOR_Y) as i16 as u32).wrapping_sub(ry);
            let w = m.r16(REGION_W) as i16 as i32;
            let hh = m.r16(REGION_H) as i16 as i32;
            let div = |a: u32, b: i32| crate::random::div0((a << 8) as i32, b) as u16;
            m.w16(F_RIGHT, div(cx, w));
            m.w16(F_DOWN, div(cy, hh));
            m.w16(F_LEFT, div((w as u32).wrapping_sub(cx), w));
            m.w16(F_UP, div((hh as u32).wrapping_sub(cy), hh));
        } else {
            let t = m.r32(0x46C).wrapping_sub(m.r32(TURN_START));
            m.w32(SCALE, t);
            if t as i32 > m.r32(TURN_MAX) as i32 {
                m.w32(SCALE, m.r32(TURN_MAX));
            }
        }
    }
    m.w32(SIDE, 0);
    m.w16(SPEED, m.r16(FRAME_SPEED));
    let p = m.r32(PLAYER);
    let go = m.r8(p + 0x89) & 1 == 0
        && ((m.r8(0x19_5E7A) != 1 && m.r8(BUTTONS) & 1 != 0) || m.r16(DIRECTION) as i16 != -1);
    if go {
        steer(m, h, dir)?;
    } else {
        m.w16(SPEED, 0);
        m.w32(TURN, 0);
        m.w32(SIDE, 0);
    }
    m.w8(WALKING, (m.r16(SPEED) as i16 > 2) as u8);
    Some(())
}
