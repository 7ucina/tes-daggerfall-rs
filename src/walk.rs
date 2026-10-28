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
    /// 81343(x, y): the steering region under the cursor - its direction
    /// (0..8) and its corner (x, y). Default: the port, [`region`].
    fn region(&mut self, m: &mut Machine, x: u32, y: u32) -> (u32, u32, u32) {
        region(m, x, y)
    }
    /// 804C8(dir): the cursor for a steering region. Default: the port,
    /// [`cursor`].
    fn cursor(&mut self, m: &mut Machine, dir: u32)
    where
        Self: Sized,
    {
        cursor(m, self, dir)
    }
    /// 80A72(kind): a click in the view (0 the button, 1 the key's), its
    /// pick's buffer at `buf` (where the caller's stack puts 80A72's
    /// local). Default: the port, [`click`].
    fn click(&mut self, m: &mut Machine, kind: u32, buf: u32)
    where
        Self: Sized,
    {
        click(m, self, kind, buf)
    }
}

/// The steering regions' edges (rows at [1A5B1C]/[1A5B1E], columns at
/// [1A5B20]/[1A5B22]) and the outer corners ([142940] x, [142944] y).
const ROWS: u32 = 0x1A_5B1C;
const COLS: u32 = 0x1A_5B20;

/// 81343(x, y): the steering region under the cursor: the row 0/3/6 by y
/// against [1A5B1C] and [1A5B1E] (signed words), the column +0/+1/+2 by x
/// against [1A5B20] and [1A5B22]; each axis's corner the region's start (the
/// first row's and column's from [142944]/[142940]). Returns (region,
/// corner x, corner y).
pub fn region(m: &Machine, x: u32, y: u32) -> (u32, u32, u32) {
    let w = |a: u32| m.r16(a) as i16 as i32;
    let (x, y) = (x as i32, y as i32);
    let (mut d, ry) = if w(ROWS) > y {
        (0, w(0x14_2944))
    } else if w(ROWS + 2) > y {
        (3, w(ROWS))
    } else {
        (6, w(ROWS + 2))
    };
    let rx = if w(COLS) > x {
        w(0x14_2940)
    } else if w(COLS + 2) > x {
        d += 1;
        w(COLS)
    } else {
        d += 2;
        w(COLS + 2)
    };
    (d, rx as u32, ry as u32)
}

/// 8036E: the steering regions from the view's size ([1789FD] width,
/// [1789FF] height, signed words) and its corner ([142940] x, [142944] y):
/// a third of each ([1A5B28]/[1A5B2A]), the row edges at a third and two
/// thirds down ([1A5B1C]/[1A5B1E]) and the column edges across
/// ([1A5B20]/[1A5B22]) - signed divisions, words stored.
pub fn set_regions(m: &mut Machine) {
    let w = |m: &Machine, a: u32| m.r16(a) as i16 as i32;
    let (vw, vh) = (w(m, 0x17_89FD) / 3, w(m, 0x17_89FF) / 3);
    let (cx, cy) = (w(m, 0x14_2940), w(m, 0x14_2944));
    m.w16(0x1A_5B28, vw as u16);
    m.w16(0x1A_5B2A, vh as u16);
    m.w16(ROWS, vh.wrapping_add(cy) as u16);
    m.w16(ROWS + 2, (vh * 2).wrapping_add(cy) as u16);
    m.w16(COLS, vw.wrapping_add(cx) as u16);
    m.w16(COLS + 2, cx.wrapping_add(vw * 2) as u16);
}

/// The cursor's position (XnGine's, signed words).
const CURSOR_XY: u32 = 0x12_AC04;

/// 80637: the arrow taken off: its 10x10 save (1A5A68) drawn back where it
/// was ([1A5B14], [1A5ACC]) by the transparent copy 144FB4.
pub fn arrow_off(m: &mut Machine) {
    let (x, y) = (m.r32(0x1A_5B14) as i32, m.r32(0x1A_5ACC) as i32);
    let _ = crate::screen::picture(m, x, y, 0xA, 0xA, 0x1A_5A68);
}

/// 8059B: the arrow: XnGine saves what's under it (144E84, the 10x10 save
/// at 1A5A68), the position kept ([1A5B14], [1A5ACC]), the arrow drawn
/// (144FB4 with the picture at [195BE4]), the mouse's motion read
/// (12B47E into [195F64]/[195F66]) and dropped.
pub fn arrow(m: &mut Machine, h: &mut impl WalkHooks) {
    let (x, y) = (m.r16(CURSOR_XY) as i16 as u32, m.r16(CURSOR_XY + 2) as i16 as u32);
    h.call(m, 0x14_4E84, &[x, y, 0xA, 0xA, 0x1A_5A68, 0]);
    m.w32(0x1A_5B14, m.r16(CURSOR_XY) as i16 as u32);
    m.w32(0x1A_5ACC, m.r16(CURSOR_XY + 2) as i16 as u32);
    let (x, y) = (m.r16(CURSOR_XY) as i16 as u32, m.r16(CURSOR_XY + 2) as i16 as u32);
    let pic = m.r32(0x19_5BE4);
    h.call(m, 0x14_4FB4, &[x, y, 0xA, 0xA, pic]);
    h.call(m, 0x12_B47E, &[0x19_5F64, 0x19_5F66]);
    m.w16(0x19_5F66, 0);
    m.w16(0x19_5F64, m.r16(0x19_5F66));
}

/// 804C8(dir): the cursor for a steering region. Nothing while [1940D5]
/// bit 2; the arrow (8059B) with a screen up ([196272]) or [1940D4] bit 2;
/// in mouse-look ([195E7A] 1) nothing, or the arrow with [195E7F]; else
/// the region's picture: the list at [1A5B18] walked `dir` (its low word)
/// records on (each +0Ah's size plus a 0Ch header), drawn at the cursor
/// (144FB4 with its +4/+6 size and its data at +0Ch).
pub fn cursor(m: &mut Machine, h: &mut impl WalkHooks, dir: u32) {
    if m.r8(0x19_40D5) & 4 != 0 {
        return;
    }
    if m.r8(0x19_6272) != 0 || m.r8(0x19_40D4) & 4 != 0 {
        return arrow(m, h);
    }
    if m.r8(0x19_5E7A) == 1 {
        if m.r8(0x19_5E7F) != 0 {
            arrow(m, h);
        }
        return;
    }
    let mut p = m.r32(0x1A_5B18);
    let mut c = dir;
    loop {
        c = c.wrapping_sub(1);
        if c as u16 == 0xFFFF {
            break;
        }
        p = p.wrapping_add(m.r16(p + 0xA) as u32).wrapping_add(0xC);
        if m.faulted() {
            return;
        }
    }
    let (w, ht) = (m.r16(p + 4) as u32, m.r16(p + 6) as u32);
    let (x, y) = (m.r16(CURSOR_XY) as i16 as u32, m.r16(CURSOR_XY + 2) as i16 as u32);
    h.call(m, 0x14_4FB4, &[x, y, w, ht, p.wrapping_add(0xC)]);
}

/// The pick's 12h-byte result: 80A72's local, where the original's stack
/// has it with main's loop entered at ESP 3EFC00 (as the harness's whole
/// turns run it: the pick's [196484] and 74024's [195AE0] keep its
/// address) and 80A72 called by the walk's frame (81425) itself. 13F4B
/// fills it: +0 bit 0 a hit, +4 what was hit.
pub const CLICK_BUF: u32 = 0x3E_FB50;
/// The same local with 80A72 called from the middle region's handler
/// (808DD, the left button held there): a frame deeper.
pub const REGION_CLICK_BUF: u32 = 0x3E_FB0C;

/// 80A72(kind): a click in the view, when clicks are on ([187CA8]). The
/// button's (0): the pick (13F4B) at the cursor in mouse-look with
/// [195E7F], else 6 right and down of it (the arrow's point). The key's
/// (1): the cursor moved to the view's centre (XnGine's [CEA30]/[CEA34])
/// and the pick there. A hit (+0 bit 0): 74024 on what was hit (+4);
/// else a held spell ([195B40]) let go (5BCDE) and cleared. `buf` is the
/// pick's buffer, 80A72's local where its caller puts it ([`CLICK_BUF`]
/// or [`REGION_CLICK_BUF`]). The pick is a hook here (`call(0x13F4B, [x,
/// y, buf])`, filling `buf`); so are 74024 (`[+4, buf]`: the object, then
/// the pick) and 5BCDE.
pub fn click(m: &mut Machine, h: &mut impl WalkHooks, kind: u32, buf: u32) {
    if m.r8(0x18_7CA8) == 0 {
        return;
    }
    let (x, y) = if kind == 0 {
        let (x, y) = (m.r16(CURSOR_XY) as i16 as i32, m.r16(CURSOR_XY + 2) as i16 as i32);
        if m.r8(0x19_5E7A) == 1 && m.r8(0x19_5E7F) != 0 {
            (x, y)
        } else {
            (x.wrapping_add(6), y.wrapping_add(6))
        }
    } else {
        m.w16(CURSOR_XY, m.r16(0xC_EA30));
        m.w16(CURSOR_XY + 2, m.r16(0xC_EA34));
        (m.r16(0xC_EA30) as i16 as i32, m.r16(0xC_EA34) as i16 as i32)
    };
    h.call(m, 0x1_3F4B, &[x as u32, y as u32, buf]);
    if m.r32(buf) & 1 != 0 {
        let what = m.r32(buf + 4);
        h.call(m, 0x7_4024, &[what, buf]);
    } else if m.r32(0x19_5B40) != 0 {
        let held = m.r32(0x19_5B40);
        h.call(m, 0x5_BCDE, &[held]);
        m.w32(0x19_5B40, 0);
    }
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

/// CAE00 / 80A22 (XnGine's jump table at CAF00, into 80727..80A22; 80A22
/// is direction 8): what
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
                h.click(m, 0, REGION_CLICK_BUF);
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

/// 80B58: the direction the movement keys ask (the steering factors all
/// FFh first): back-left 6 (action 3, or 2 with 0Ah), back-right 8 (5, or
/// 4 with 0Ah), forward-right 2 (0 and 4), forward-left 0 (0 and 2),
/// forward 1 (0), back 7 (1), turning right 5 (4 without 0Ah), turning
/// left 3 (2 without 0Ah); none: -1.
pub fn key_direction(m: &mut Machine) -> u32 {
    for f in [F_UP, F_LEFT, F_DOWN, F_RIGHT] {
        m.w16(f, 0xFF);
    }
    let d = |m: &mut Machine, a: u32| crate::input::down(m, a) != 0;
    if d(m, 3) || (d(m, 2) && d(m, 0xA)) {
        6
    } else if d(m, 5) || (d(m, 4) && d(m, 0xA)) {
        8
    } else if d(m, 0) && d(m, 4) {
        2
    } else if d(m, 0) && d(m, 2) {
        0
    } else if d(m, 0) {
        1
    } else if d(m, 1) {
        7
    } else if d(m, 4) && !d(m, 0xA) {
        5
    } else if d(m, 2) && !d(m, 0xA) {
        3
    } else {
        0xFFFF_FFFF
    }
}

/// The buttons as the last frame left them.
const LAST_BUTTONS: u32 = 0x19_6279;

/// 812A0: the frame's input for walking: the buttons noted ([196279]),
/// XnGine's mouse and keyboard polled (12B136, 7EED8, 152D00, hooks), the
/// keys' direction (80B58) into [DIRECTION]; the turn's timer starts
/// again ([TURN_START] = the ticks) unless the direction turns (0, 2, 3,
/// 5).
pub fn frame_keys(m: &mut Machine, h: &mut impl WalkHooks) {
    m.w8(LAST_BUTTONS, m.r8(BUTTONS));
    for a in [0x12_B136, 0x7_EED8, 0x15_2D00] {
        h.call(m, a, &[]);
    }
    let dir = key_direction(m);
    m.w16(DIRECTION, dir as u16);
    let d = m.r16(DIRECTION) as i16;
    if !matches!(d, 0 | 2 | 3 | 5) {
        let t = m.r32(0x46C);
        m.w32(TURN_START, t);
    }
}

/// The mouse's motion this frame (words).
const MOUSE_X: u32 = 0x19_5F64;
const MOUSE_Y: u32 = 0x19_5F66;
/// The view's free turns (pitch, heading) in the free-look mode.
const LOOK_PITCH: u32 = 0x19_59B8;
const LOOK_HEADING: u32 = 0x19_59BC;

/// 81096: the mouse turns. Not with a screen up ([196274]) or [1940D4]
/// bits 24h. In the mouse-look mode ([195E7A] 1; not [195E7F], action 21h
/// not held) XnGine's mouse is read (7EED8) and, riding, swimming,
/// climbing or levitating, the camera's pitch (+1, by y; up-down swapped
/// by [195E7B] bit 7) and heading (+3, by x) turn - the view leaning
/// [C5400] -8 past x 2, 8 below -2, the pitch kept to -100h..100h - and
/// the vehicle takes both. Else, with free-look ([1940DA] bit 40h), the
/// view's turns move by the mouse (pitch -100h..100h, heading
/// -200h..200h).
pub fn mouse_turn(m: &mut Machine, h: &mut impl WalkHooks) {
    if m.r8(0x19_6274) != 0 || m.r8(0x19_40D4) & 0x24 != 0 {
        return;
    }
    if m.r8(0x19_5E7A) == 1 {
        if m.r8(0x19_5E7F) != 0 || crate::input::down(m, 0x21) != 0 {
            return;
        }
        h.call(m, 0x7_EED8, &[]);
        if m.r8(0x19_6274) != 0 {
            return;
        }
        let p = m.r32(PLAYER);
        let moving = m.r8(0x19_6277) != 0
            || m.r8(SWIMMING) != 0
            || m.r8(0x19_40DB) & 0x20 != 0
            || m.r8(p + 0x89) & 8 != 0;
        if !moving {
            return;
        }
        let x = m.r16(MOUSE_X);
        let mut y = m.r16(MOUSE_Y);
        if m.r8(0x19_5E7B) & 0x80 != 0 {
            y = y.wrapping_neg();
        }
        let c = m.r32(CAMERA);
        m.w16(c + 1, m.r16(c + 1).wrapping_add(y));
        let c = m.r32(CAMERA);
        m.w16(c + 3, m.r16(c + 3).wrapping_add(x));
        if x as i16 > 2 {
            m.w32(VIEW_LEAN, 0xFFFF_FFF8);
        } else if (x as i16) < -2 {
            m.w32(VIEW_LEAN, 8);
        }
        let c = m.r32(CAMERA);
        if (m.r16(c + 1) as i16) < -0x100 {
            m.w16(c + 1, 0xFF00);
        } else if m.r16(c + 1) as i16 > 0x100 {
            m.w16(c + 1, 0x100);
        }
        let (v, c) = (m.r32(VEHICLE), m.r32(CAMERA));
        m.w16(v + 1, m.r16(c + 1));
        let (v, c) = (m.r32(VEHICLE), m.r32(CAMERA));
        m.w16(v + 3, m.r16(c + 3));
        return;
    }
    if m.r8(0x19_40DA) & 0x40 == 0 {
        return;
    }
    let pitch = (m.r32(LOOK_PITCH) as i32).wrapping_add(m.r16(MOUSE_Y) as i16 as i32);
    m.w32(LOOK_PITCH, pitch.clamp(-0x100, 0x100) as u32);
    let heading = (m.r32(LOOK_HEADING) as i32).wrapping_add(m.r16(MOUSE_X) as i16 as i32);
    m.w32(LOOK_HEADING, heading.clamp(-0x200, 0x200) as u32);
}

/// Frames still to wait before walking again.
const WAIT: u32 = 0x19_5DB8;
/// The speed carried between frames.
pub const CARRY: u32 = 0x18_7CA4;
/// The ticks and the game minute climbing was last looked at.
const CLIMB_TICKS: u32 = 0x1A_5AE4;

/// 82609: a wall of texture word `w` can be climbed - none (0) or
/// one of FBh..108h (signed compares).
pub fn climbable(w: u32) -> bool {
    let w = w as i32;
    w == 0 || (w > 0xFA && w < 0x109)
}
const CLIMB_MINUTE: u32 = 0x1A_5B00;
/// Fell off a wall while climbing.
const SLIPPED: u32 = 0x1A_5B30;
/// A jump this frame.
const JUMPED: u32 = 0x19_5F44;
/// On the ground (the last move stopped on a floor).
const GROUNDED: u32 = 0x19_6277;
/// The game's minutes.
const MINUTES: u32 = 0x19_5BF4;
/// The floor and wall objects a move met (234EB leaves them).
const FLOOR_OBJ: u32 = 0x19_5CB8;
const WALL_OBJ: u32 = 0x19_5C70;

/// 824C1: climbing tried to end: a step of 400h along the camera's
/// heading turned by [1A5B08] (CE6E2) in 32ths, the carried fractions
/// (1A5A64 x, 1A5A60 z) added and kept, the move 187C86 (x and z the
/// whole units, toward zero; y the camera's less 20h; its three angles)
/// with the climbing (187BB8), crouching (187C12) or standing (187B6E)
/// box; [196D64] bit 2 set, climbing ([1940DB] bit 5) cleared, and the
/// move made (234EB(camera, 0, 187C86, 1)): its answer.
pub fn climb_end(m: &mut Machine, h: &mut impl WalkHooks) -> u32 {
    const MOVE: u32 = 0x18_7C86;
    let c = m.r32(CAMERA);
    let angle = (m.r16(c + 3) as i16 as u32).wrapping_add(m.r32(0x1A_5B08)) & 0x7FF;
    let (dx, dz) = crate::ai::polar(m, angle, 0x400);
    let x = dx.wrapping_add(m.r32(c + 7) << 5).wrapping_add(m.r32(0x1A_5A64));
    let z = dz.wrapping_add(m.r32(c + 0xF) << 5).wrapping_add(m.r32(0x1A_5A60));
    m.w32(0x1A_5A64, x & 0x1F);
    m.w32(0x1A_5A60, z & 0x1F);
    m.w32(MOVE, (x as i32 / 32) as u32);
    m.w32(MOVE + 4, m.r32(c + 0xB).wrapping_sub(0x20));
    m.w32(MOVE + 8, (z as i32 / 32) as u32);
    for k in 0..3 {
        m.w32(MOVE + 0xC + 4 * k, m.r16(c + 1 + 2 * k) as i16 as u32);
    }
    let boxed = if m.r8(0x19_40DB) & 4 == 0 { 0x18_7B6E } else { 0x18_7C12 };
    m.w32(MOVE + 0x18, boxed);
    if m.r8(0x19_40DB) & 0x20 != 0 {
        m.w32(MOVE + 0x18, 0x18_7BB8);
    }
    m.w8(STATE, m.r8(STATE) | 4);
    m.w8(0x19_40DB, m.r8(0x19_40DB) & 0xDF);
    h.call(m, 0x2_34EB, &[c, 0, MOVE, 1])
}

/// 81425: the player walks for a frame (main's loop runs it before the
/// input). A wait ([195DB8]) counts down instead. Else: the turn's
/// longest from [195E7B], the mouse turns (81096) and the keys (812A0),
/// not walking ([19628E] 0); 5DA1D (a screen's own loop), a screen up
/// ([196272]), action 16h held or free-look with the button stop it. The
/// steering region (81343, a hook) and its cursor (804C8); the keys'
/// direction wins. Airborne (not on the ground, swimming or climbing) the
/// carried speed goes on, no turn; else the speed (81EF4). The camera
/// moved by something else ([1940D5] bit 1) ends the frame. The turn (a
/// quarter into the lean, onto the vehicle's and the camera's heading) or
/// levelling out; the steps (10 a step, 5 crouched; halved with action
/// 17h in mouse-look), each stopping at a collision, the met floor's (bit
/// 0, not bit 4) or wall's (bit 1) links started (64589); a moving floor
/// (657B2) a step of 0. Climbing (a wall met, 82609 and C7FD9 allowing:
/// after 14 ticks the "Climbing mode" message and the skill practised,
/// rising by a third of the speed, each game minute practised again and
/// two rolls to slip off by the skill), else climbing ends (824C1) and
/// its clocks restart. The jump (buttons 1+2 pressed anew or action 8, on
/// the ground: the skill, the force by the boots, the fatigue 7242F(-11)),
/// swimming up and down (actions 6/7) and sinking when heavy, gravity
/// (80CF9) when airborne, in water or off the ground, and the rise
/// (8227A); the fall's damage when it ends ((fall / 256 / 40 - 7)² / 2,
/// 2E914, and a thud), the met objects' names kept (A1023), the clicks
/// (80A72), the hooves (82376) and in water a splash (rand() < 100).
pub fn frame(m: &mut Machine, h: &mut impl WalkHooks) -> Option<()> {
    if m.r32(WAIT) != 0 {
        m.w32(WAIT, m.r32(WAIT).wrapping_sub(1));
        return Some(());
    }
    m.w8(0x19_40D7, m.r8(0x19_40D7) & 0xDF);
    m.w32(TURN_MAX, (m.r8(0x19_5E7B) as u32 & 0x7F) * 2 + 4);
    mouse_turn(m, h);
    frame_keys(m, h);
    m.w8(WALKING, 0);
    if h.call(m, 0x5_DA1D, &[]) != 0 {
        return Some(());
    }
    let (cx, cy) = (m.r16(CURSOR_X) as i16 as u32, m.r16(CURSOR_Y) as i16 as u32);
    let (mut dir, rx, ry) = h.region(m, cx, cy);
    h.cursor(m, dir as u16 as i16 as u32);
    if m.r8(0x19_6272) != 0 {
        return Some(());
    }
    if crate::input::down(m, 0x16) != 0 || (m.r8(0x19_40DA) & 0x40 != 0 && m.r8(BUTTONS) & 1 != 0) {
        return Some(());
    }
    m.w32(0x19_5CD4, 0);
    m.w32(0x19_5CD8, 0);
    let c = m.r32(CAMERA);
    let (x0, z0) = (m.r32(c + 7), m.r32(c + 0xF));
    let fall0 = m.r32(FALL);
    if m.r16(DIRECTION) as i16 != -1 {
        dir = m.r16(DIRECTION) as i16 as u32;
    }
    let p = m.r32(PLAYER);
    if m.r8(p + 0x89) & 8 != 0 {
        m.w8(GROUNDED, 1);
    }
    let airborne = |m: &Machine| m.r8(GROUNDED) == 0 && m.r8(SWIMMING) == 0 && m.r8(0x19_40DB) & 0x20 == 0;
    let up = airborne(m);
    let mut left;
    if up {
        m.w32(TURN, 0);
        left = m.r32(CARRY) as i32;
    } else {
        speed(m, h, dir, rx, ry)?;
        left = m.r16(SPEED) as i16 as i32;
        m.w32(CARRY, left as u32);
    }
    if m.r8(0x19_40D5) & 2 != 0 {
        m.w8(0x19_40D5, m.r8(0x19_40D5) & 0xFD);
        return Some(());
    }
    if m.r32(TURN) != 0 {
        lean(m, sdiv(m.r32(TURN), 2));
        let v = m.r32(VEHICLE);
        m.w16(v + 3, m.r16(v + 3).wrapping_add(m.r16(TURN)));
        let (v, c) = (m.r32(VEHICLE), m.r32(CAMERA));
        m.w16(c + 3, m.r16(v + 3));
        m.w32(TURN, 0);
    } else {
        level(m);
    }
    let each = if m.r8(0x19_40DB) & 4 != 0 { 5 } else { 10 };
    let mut met = 0;
    if !up && m.r8(0x19_5E7A) == 1 && crate::input::down(m, 0x17) != 0 {
        m.w32(CARRY, ((m.r32(CARRY) as i32 >> 1) - 1) as u32);
        left >>= 1;
    }
    while met == 0 && left > 0 {
        let d = if left < each {
            let d = left;
            left = 0;
            d
        } else {
            left -= each;
            each
        };
        met = step(m, h, d as u32);
        let st = m.r16(STATE);
        if st & 0x10 == 0 && st & 1 != 0 {
            let o = m.r32(FLOOR_OBJ);
            h.call(m, 0x6_4589, &[o, 1]);
        }
        if m.r16(STATE) & 2 != 0 {
            let o = m.r32(WALL_OBJ);
            h.call(m, 0x6_4589, &[o, 3]);
        }
    }
    if left == 0 && m.r32(FLOOR_OBJ) != 0 {
        let o = m.r32(FLOOR_OBJ);
        if h.call(m, 0x6_57B2, &[o]) != 0 {
            step(m, h, 0);
        }
    }
    let mut dy: u32 = 0;
    let climbable = m.r16(STATE) & 2 != 0
        && m.r16(SLIPPED) == 0
        && {
            let w = m.r16(0x19_5F5A) as u32;
            h.call(m, 0x8_2609, &[w]) != 0
        }
        && {
            let c = m.r32(CAMERA);
            let (x, z) = (m.r32(c + 7), m.r32(c + 0xF));
            (h.call(m, 0xC_7FD9, &[x, z, x0, z0]) as i32) < 5
        }
        && m.r8(p + 0x89) & 8 == 0
        && m.r16(p + 0x40) & 0x600 == 0;
    if climbable {
        if m.r32(0x46C).wrapping_sub(m.r32(CLIMB_TICKS)) > 0xE {
            if m.r8(0x19_40DB) & 0x20 == 0 {
                let msg = m.r32(0x18_45C8);
                h.call(m, 0x7_CBA1, &[msg]);
                h.call(m, 0x3_D01C, &[0x12, 1]);
            }
            m.w8(0x19_40DB, m.r8(0x19_40DB) | 0x20);
            dy = ((m.r16(SPEED) as i16 as i32).wrapping_neg() / 3) as u32;
            if m.r32(MINUTES).wrapping_sub(m.r32(CLIMB_MINUTE)) > 1 {
                h.call(m, 0x3_D01C, &[0x12, 1]);
                m.w32(CLIMB_MINUTE, m.r32(MINUTES));
                let mut skill = m.r16(p + 0x109) as i16 as i32;
                if m.r8(p + 0x43) == 6 {
                    skill += 0x1E;
                }
                if m.r8(p + 0x8B) & 2 == 0
                    && crate::random::range(m, 1, 100)? > 0x5F
                    && crate::random::range(m, 1, 100)? > skill
                {
                    m.w8(0x19_40DB, m.r8(0x19_40DB) & 0xDF);
                    m.w16(SLIPPED, 1);
                }
            }
        }
    } else {
        if m.r8(0x19_40DB) & 0x20 != 0
            && m.r16(SLIPPED) == 0
            && m.r16(STATE) & 2 == 0
            && h.call(m, 0x8_24C1, &[]) == 0
        {
            m.w8(0x19_40DB, m.r8(0x19_40DB) & 0xDF);
        }
        m.w32(CLIMB_TICKS, m.r32(0x46C));
        m.w32(CLIMB_MINUTE, m.r32(MINUTES));
    }
    if m.r8(0x19_40DB) & 0x20 != 0 || m.r8(p + 0x89) & 8 != 0 {
        m.w32(FALL, 0);
    }
    let c = m.r32(CAMERA);
    if (m.r32(c + 0xB).wrapping_sub(0x32) as i32) <= m.r32(WATER) as i32 {
        m.w8(SWIMMING, 0);
    }
    m.w16(JUMPED, 0);
    let jump_keys = (m.r8(BUTTONS) & 3 == 3 && m.r8(LAST_BUTTONS) & 3 == 1) || crate::input::down(m, 8) != 0;
    if jump_keys && m.r8(GROUNDED) != 0 && m.r8(p + 0x89) & 1 == 0 && m.r16(p + 0x40) & 0x600 == 0 {
        h.call(m, 0x3_D01C, &[3, 1]);
        let base = m.r32(0x19_5A8C);
        let mut force = if m.r8(p + 0x8B) & 1 != 0 { base.wrapping_mul(2) } else { base };
        if m.r16(m.r32(0x19_5BEC) + 4) & 2 != 0 {
            force = base.wrapping_add((base as i32 >> 1) as u32);
        }
        dy = 0xFFFF_FFFF;
        m.w32(FALL, m.r32(FALL).wrapping_add(force));
        m.w16(JUMPED, 1);
        h.call(m, 0x7_242F, &[0xFFFF_FFF5]);
        m.w8(GROUNDED, 0);
        m.w8(0x19_6296, 1);
    }
    let lev_swim = |m: &Machine| m.r8(p + 0x89) & 8 != 0 || m.r8(SWIMMING) != 0;
    let c = m.r32(CAMERA);
    if crate::input::down(m, 6) != 0 && lev_swim(m) && (m.r32(c + 0xB).wrapping_sub(0x64) as i32) > m.r32(FLOOR) as i32 {
        let c = m.r32(CAMERA);
        let held = m.r8(0x17_89FA) == 1 && (m.r32(0x19_6D60).wrapping_sub(0x400) as i32) > m.r32(c + 0xB) as i32;
        if !held {
            let t = m.r32(STEP);
            dy = dy.wrapping_add((t.wrapping_mul(0xFFFF_FFB0) as i32 / 1000) as u32);
        }
    } else if crate::input::down(m, 7) != 0 && lev_swim(m) {
        let t = m.r32(STEP);
        dy = dy.wrapping_add((t.wrapping_mul(0x50) as i32 / 1000) as u32);
    }
    if m.r8(SWIMMING) != 0 {
        let o = m.r32(0x19_5AA0);
        if h.call(m, 0x4_A3EC, &[o]) as i32 > 0xFA && crate::input::down(m, 7) == 0 && m.r32(p + 0x89) & 0x10_0008 == 0 {
            let t = m.r32(STEP);
            dy = dy.wrapping_add((t.wrapping_mul(0x50) as i32 / 1000) as u32);
        }
    }
    let c = m.r32(CAMERA);
    let mut y0 = m.r32(c + 0xB);
    let up = airborne(m);
    let water = m.r32(WATER);
    let falls = m.r16(STATE) & 0x10 != 0
        || up
        || (water != 10000 && (m.r32(c + 0xB).wrapping_sub(0x32) as i32) > water as i32);
    if falls {
        let c = m.r32(CAMERA);
        y0 = m.r32(c + 0xB);
        let body = m.r32(PLAYER);
        gravity(m, h, c, body);
        let c = m.r32(CAMERA);
        dy = dy.wrapping_add(m.r32(c + 0xB).wrapping_sub(y0));
        m.w32(c + 0xB, y0);
    } else {
        m.w16(SLIPPED, 0);
        m.w32(FALL, 0);
    }
    rise(m, h, dy);
    if m.r8(GROUNDED) != 0 {
        m.w32(FALL, 0);
    }
    let c = m.r32(CAMERA);
    if (m.r32(FALL) as i32) < 0 && m.r16(JUMPED) != 0 && (m.r32(c + 0xB).wrapping_sub(0x63) as i32) < m.r32(FLOOR) as i32 {
        let c = m.r32(CAMERA);
        m.w32(c + 0xB, y0);
    }
    if m.r32(0x19_5CD8) != 0 {
        m.w16(SLIPPED, 0);
        if m.r8(GROUNDED) != 0 {
            m.w32(FALL, 0);
        }
        let src = m.r32(0x19_5CD8);
        crate::cstring::memcpy_at(m, 0x19_5E30, src, 0x1E, 0x17_6A7C, 0x2B7, 4);
        m.w32(0x19_5CD8, 0x19_5E30);
    }
    if m.r32(0x19_5CD4) != 0 {
        let src = m.r32(0x19_5CD4);
        crate::cstring::memcpy_at(m, 0x19_5E4E, src, 0x1E, 0x17_6A7C, 0x2BD, 4);
        m.w32(0x19_5CD4, 0x19_5E4E);
    }
    if m.r32(FALL) == 0 && fall0 != 0 {
        let v = (sdiv(fall0, 8) as i32) / 0x28 - 7;
        if v > 0 {
            let v = v.wrapping_mul(v);
            let v = (v - (v >> 31)) >> 1;
            let o = m.r32(0x19_5AA0);
            h.call(m, 0x2_E914, &[o, v as u32, 0]);
            let sound = if m.r8(0x17_89FA) == 3 { 0x167 } else { 0x168 };
            let o = m.r32(0x19_5AA0);
            h.call(m, 0x6_9938, &[sound, o, 100]);
        }
    }
    if m.r8(0x19_5E7A) == 1 && m.r8(0x19_6272) == 0 {
        if m.r8(0x19_5E7F) != 0 && m.r8(BUTTONS) & 1 != 0 && m.r8(LAST_BUTTONS) & 1 == 0 {
            h.click(m, 0, CLICK_BUF);
        }
        if crate::input::pressed(m, 0x12) != 0 {
            h.click(m, 1, CLICK_BUF);
        }
    } else if m.r8(0x19_6272) == 0 && m.r8(BUTTONS) & 2 != 0 && m.r8(0x19_40D6) & 0x40 == 0 {
        h.click(m, 0, CLICK_BUF);
    }
    let carry = m.r32(CARRY);
    ride_sound(m, h, carry);
    let water = m.r32(WATER);
    let c = m.r32(CAMERA);
    if water != 10000 && (m.r32(c + 0xB).wrapping_sub(0x4C) as i32) > water as i32 && crate::random::rand(m) < 100 {
        let c = m.r32(CAMERA);
        h.call(m, 0x6_9938, &[0x180, c, 100]);
    }
    Some(())
}
