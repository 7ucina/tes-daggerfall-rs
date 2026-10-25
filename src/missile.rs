//! Spells in the world (runspell.c 5BCDE..5CB47, damage.c 2F490, the hit
//! queue 7D774/7D7BA): a missile spell's launch, its flight a frame at a
//! time, an area spell going off, the spell named on its object when it
//! hits, the player's casting picture, and the flash a creature casts.
//!
//! A spell object (kind 9) carries its record from +47h: the element at
//! +4Dh, the target kind at +4Eh (2 and 4 missiles), the record's id at
//! +90h; +2Fh its caster, +8Fh its strength (FAh and up: the largest
//! burst). Launched, it moves under the world ([195AC4]) with a fresh
//! kind-7 child (the picture: +1Bh 30h, +17h 40h), its headings +1/+3,
//! its position +7/+0Bh/+0Fh, its direction at +76h (C2000), its flight
//! word +17h from the element's table at 185C16 (bit 0: over) and +1Dh
//! the picture's frame (8000h when it bursts; 8FFFh when done). A hit
//! names the object's record from the spellbook table at [195B04] (80h
//! records of 59h bytes; the name at +2Fh, the id at +49h) - into +76h,
//! over the direction - and queues the spell against a creature (kind
//! 12h) at 1A4FE8 ([195D5C] pairs), which 7D7BA casts (5ABE6).
//!
//! The 3D engine is hooked: the direction and its steps (C2000, C2043),
//! the way blocked (23EC2) and moving with collisions (219B8), both of
//! which leave what they met in [195C48]; the line of sight (23C72);
//! the sounds (69938, 64589), knock-back (2F72F), a picture's record
//! (135DE4), showing an object (7E31C) and drawing (CDB7A). The heading
//! between two points is XnGine's C808D (text.rs) and the point along
//! two headings CE70D, ported here.

use crate::attack::{across, nearest, with_height};
use crate::cstring::{memset_at, strcpy_at};
use crate::machine::Machine;
use crate::object::{create_child, find_item, move_to, new_id, post_order};
use crate::printf::SCRATCH_VA;
use crate::text::heading;

pub const PLAYER_OBJECT: u32 = 0x19_5AA0;
pub const CAMERA: u32 = 0x19_5AA4;
pub const WORLD: u32 = 0x19_5AC4;
/// What the way-blocked test or a collision met last.
pub const MET: u32 = 0x19_5C48;
/// The creatures about, and how many.
pub const CREATURES: u32 = 0x19_0504;
pub const CREATURE_COUNT: u32 = 0x19_5B14;
/// The distance 73F5D found last.
pub const NEAREST: u32 = 0x19_5B84;
/// The frame's length (ms): a missile flies 400 per second.
pub const FRAME_MS: u32 = 0x19_5AB0;
/// The hits to cast: (spell, target) dwords from 1A4FE8, [195D5C] pairs.
pub const HITS: u32 = 0x1A_4FE8;
pub const HIT_COUNT: u32 = 0x19_5D5C;
/// The spellbook's records (80h of 59h bytes).
pub const BOOK: u32 = 0x19_5B04;
/// The record 5CA28 looks for.
pub const WANTED: u32 = 0x19_9D64;
/// The casting picture: element << 4 | frame, negative when none.
pub const PICTURE: u32 = 0x17_89F8;
/// Flight word by element, burst and launch sounds by element.
const FLIGHT: u32 = 0x18_5C16;
const LAUNCH_SOUND: u32 = 0x18_5C20;
const BURST_SOUND: u32 = 0x18_5C2A;
const FILE: u32 = 0x17_57F4;

/// The 3D engine and the routines a missile reaches that are not ported.
pub trait MissileHooks {
    /// An unported callee `addr` with its register arguments; a buffer
    /// passed by address is given as its values: 69938(sound, obj, 6Eh),
    /// 64589(obj, 6), 23C72(a, b) line of sight, 23EC2(obj, x, y, z)
    /// the way to the point blocked (what met in [195C48]), 219B8(obj, x,
    /// y, z, h1, h3, h5) moving with collisions (flags: 2 and 8 a hit;
    /// [195C48]), C2000(from, x, y, z, out) the direction, 2F72F(obj,
    /// force, heading, reach) when `knock_back` is overridden, 135DE4(file, frame) a picture's record,
    /// 7E31C(obj), CDB7A(picture, frame, y), 5ABE6(spell, target, 0);
    /// C2043 for the default `step`.
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
    /// C2043(dir, len, &p): the step `len` along the direction at `dir`
    /// added to p (None: too long, nothing added). By default `call`
    /// (0xC2043, dir, len, at) adds it to zeros at [`STEP_AT`] and
    /// answers nonzero.
    fn step(&mut self, m: &mut Machine, dir: u32, len: u32) -> Option<[u32; 3]> {
        for k in [0, 4, 8] {
            m.w32(STEP_AT + k, 0);
        }
        if self.call(m, 0xC_2043, &[dir, len, STEP_AT]) == 0 {
            return None;
        }
        Some([0, 4, 8].map(|k| m.r32(STEP_AT + k)))
    }
    /// 2F72F(obj, force, heading, size): the knock-back, run for real
    /// (damage::knock_back) by default.
    fn knock_back(&mut self, m: &mut Machine, obj: u32, force: u32, heading: u32, size: u32) {
        crate::damage::knock_back(m, obj, force as i32, heading, size as i32);
    }
}

/// Where `MissileHooks::step` has C2043 put its step (the port's stand-in
/// for the caller's stack).
pub const STEP_AT: u32 = SCRATCH_VA + 0x20;

/// CE70D (XnGine): add to the point at `out` the step `len` along the
/// headings: x and z by `h3` (the table products >> 28, 150200h's and
/// 150A00h's), y by `h1` (150200h's).
pub fn ahead(m: &mut Machine, h1: u32, h3: u32, len: u32, out: u32) {
    let f = |m: &Machine, t: u32, a: u32| ((m.r32(t + 4 * (a & 0x7FF)) as i32 as i64 * len as i32 as i64) >> 28) as u32;
    let z = f(m, 0x15_0A00, h3);
    m.w32(out + 8, m.r32(out + 8).wrapping_add(z));
    let x = f(m, 0x15_0200, h3);
    m.w32(out, m.r32(out).wrapping_add(x));
    let y = f(m, 0x15_0200, h1);
    m.w32(out + 4, m.r32(out + 4).wrapping_add(y));
}

fn pos(m: &Machine, o: u32) -> [u32; 3] {
    [m.r32(o + 7), m.r32(o + 0xB), m.r32(o + 0xF)]
}

/// The distance from the camera ([195AA4]) to `o` as C7FD9/C7FF4 give it.
fn from_camera(m: &Machine, o: u32) -> i32 {
    let c = m.r32(CAMERA);
    with_height(m.r32(c + 0xB).wrapping_sub(m.r32(o + 0xB)), across(m.r32(c + 7), m.r32(c + 0xF), m.r32(o + 7), m.r32(o + 0xF))) as i32
}

/// The halfway point (each sum halved toward zero).
fn halfway(a: [u32; 3], b: [u32; 3]) -> [u32; 3] {
    [0, 1, 2].map(|i| ((a[i].wrapping_add(b[i]) as i32) / 2) as u32)
}

fn sound(m: &mut Machine, h: &mut impl MissileHooks, table: u32, element: u32, spell: u32) {
    let id = m.r16(table + 2 * element) as i16 as i32 as u32;
    h.call(m, 0x6_9938, &[id, spell, 0x6E]);
}

/// The spell bursts: flight bit 0 set, the picture's frame 8000h, its
/// child's word +17h shifted up by 2.
fn burst(m: &mut Machine, spell: u32) {
    m.w8(spell + 0x17, m.r8(spell + 0x17) | 1);
    m.w16(spell + 0x1D, 0x8000);
    let c = m.r32(spell + 0x3F);
    m.w16(c + 0x17, m.r16(c + 0x17) << 2);
}

/// The launch common to 5C1CA and 5BCDE: under the world, the kind-7
/// picture child, the position `from` 32h higher.
fn start(m: &mut Machine, spell: u32, from: [u32; 3]) -> Option<u32> {
    let w = m.r32(WORLD);
    move_to(m, w, spell);
    let c = create_child(m, spell, 0, 0)?;
    m.w8(c, 7);
    m.w16(c + 0x1B, 0x30);
    m.w16(c + 0x17, 0x40);
    m.w32(spell + 7, from[0]);
    m.w32(c + 7, m.r32(spell + 7));
    m.w32(spell + 0xB, from[1].wrapping_sub(0x32));
    m.w32(c + 0xB, m.r32(spell + 0xB));
    m.w32(spell + 0xF, from[2]);
    m.w32(c + 0xF, m.r32(spell + 0xF));
    m.w16(c + 1, 0);
    Some(c)
}

fn copy_pos(m: &mut Machine, spell: u32, c: u32) {
    for k in [7, 0xB, 0xF] {
        m.w32(c + k, m.r32(spell + k));
    }
}

/// The flight word from the element's table, +16h bit 20h, frame 0.
fn flying(m: &mut Machine, spell: u32) {
    let e = m.r8(spell + 0x4D) as u32;
    m.w16(spell + 0x17, m.r16(FLIGHT + 2 * e));
    m.w8(spell + 0x16, m.r8(spell + 0x16) | 0x20);
    m.w16(spell + 0x1D, 0);
}

/// 5C1CA: `caster` launches missile `spell` at `target`: started from
/// the caster's position, headed (C808D: height then across, from the
/// caster to the target) and moved 6Eh ahead along them (CE70D), aimed
/// at the target's point 32h up (C2000), flying. Something in the way
/// from the caster halfway to it (23EC2) bursts it at once on what met
/// ([195C48]); otherwise it takes its first step (5C448) with the
/// element's launch sound.
pub fn launch(m: &mut Machine, h: &mut impl MissileHooks, spell: u32, caster: u32, target: u32) -> Option<()> {
    m.guard(|m| launch_(m, h, spell, caster, target))?
}

fn launch_(m: &mut Machine, h: &mut impl MissileHooks, spell: u32, caster: u32, target: u32) -> Option<()> {
    let c = start(m, spell, pos(m, caster))?;
    let h1 = heading(m, m.r32(caster + 0xB), m.r32(caster + 0xF), m.r32(target + 0xB), m.r32(target + 0xF))?;
    m.w16(spell + 1, h1 as u16);
    m.w16(c + 3, 0);
    let h3 = heading(m, m.r32(caster + 7), m.r32(caster + 0xF), m.r32(target + 7), m.r32(target + 0xF))?;
    m.w16(spell + 3, h3 as u16);
    m.w16(spell + 5, 0);
    m.w16(c + 5, m.r16(spell + 5));
    ahead(m, m.r16(spell + 1) as i16 as i32 as u32, m.r16(spell + 3) as i16 as i32 as u32, 0x6E, spell + 7);
    copy_pos(m, spell, c);
    m.w32(target + 0xB, m.r32(target + 0xB).wrapping_sub(0x32));
    let to = pos(m, target);
    h.call(m, 0xC_2000, &[spell + 7, to[0], to[1], to[2], spell + 0x76]);
    m.w32(target + 0xB, m.r32(target + 0xB).wrapping_add(0x32));
    flying(m, spell);
    let mid = halfway(pos(m, caster), pos(m, spell));
    if h.call(m, 0x2_3EC2, &[caster, mid[0], mid[1], mid[2]]) != 0 {
        sound(m, h, BURST_SOUND, m.r8(spell + 0x4D) as u32, spell);
        burst(m, spell);
        let met = m.r32(MET);
        hit(m, h, spell, met)?;
    } else {
        fly_(m, h, spell)?;
        sound(m, h, LAUNCH_SOUND, m.r8(spell + 0x4D) as u32, spell);
    }
    Some(())
}

/// The casting picture for a missile's element (target kinds 2 and 4).
fn missile_picture(m: &mut Machine, spell: u32) {
    let t = m.r8(spell + 0x4E);
    if t == 2 || t == 4 {
        cast_picture(m, m.r8(spell + 0x4D) as u32);
    }
}

/// 5BCDE: the player's held missile `spell` let go at the cursor: from
/// the camera, headed by the view ([195A98]'s headings) turned by the
/// cursor's offset from the screen's middle (12AC06/12AC04 against
/// XnGine's CEA34/CEA30: x 96h/100 and y A0h/100 of it, plus [1959B8]
/// and [1959BC]; on the other view, flag [153408], x 133h/100h, y twice,
/// plus [15340D] and [153411]), aimed at the point 400h ahead along
/// them, set off one 6Eh step along that (C2043), flying. In the way
/// from the camera halfway to it (23EC2): it bursts at once on what met.
/// Otherwise it takes its first step (5C448), and unless the camera
/// sees it 28h higher (23C72) bursts; seen, a second step and the launch
/// sound. A missile (target kinds 2, 4) shows the casting picture.
pub fn let_go(m: &mut Machine, h: &mut impl MissileHooks, spell: u32) -> Option<()> {
    m.guard(|m| let_go_(m, h, spell))?
}

fn let_go_(m: &mut Machine, h: &mut impl MissileHooks, spell: u32) -> Option<()> {
    let cam = m.r32(CAMERA);
    let c = start(m, spell, pos(m, cam))?;
    m.w16(c + 3, 0);
    let view = m.r32(0x19_5A98);
    let mx = (m.r16(0x12_AC06) as i16 as i32).wrapping_add(6).wrapping_sub(m.r16(0xC_EA34) as i16 as i32);
    if m.r8(0x15_3408) != 0 {
        let x = (mx.wrapping_mul(0x133) >> 8)
            .wrapping_add(m.r16(view + 1) as i16 as i32)
            .wrapping_add(m.r32(0x15_340D) as i32);
        m.w16(spell + 1, (x & 0x7FF) as u16);
        let y = m
            .r16(0x12_AC04)
            .wrapping_add(6)
            .wrapping_sub(m.r16(0xC_EA30))
            .wrapping_mul(2)
            .wrapping_add(m.r16(view + 3))
            .wrapping_add(m.r16(0x15_3411));
        m.w16(spell + 3, y & 0x7FF);
    } else {
        let x = (mx.wrapping_mul(0x96) / 100)
            .wrapping_add(m.r16(view + 1) as i16 as i32)
            .wrapping_add(m.r32(0x19_59B8) as i32);
        m.w16(spell + 1, (x & 0x7FF) as u16);
        let my = (m.r16(0x12_AC04) as i16 as i32).wrapping_add(6).wrapping_sub(m.r16(0xC_EA30) as i16 as i32);
        let y = (my.wrapping_mul(0xA0) / 100)
            .wrapping_add(m.r16(view + 3) as i16 as i32)
            .wrapping_add(m.r32(0x19_59BC) as i32);
        m.w16(spell + 3, (y & 0x7FF) as u16);
    }
    m.w16(spell + 5, 0);
    m.w16(c + 5, m.r16(spell + 5));
    memset_at(m, SCRATCH_VA, 0, 0xC, FILE, 0x2C7, 4);
    ahead(m, m.r16(spell + 1) as i16 as i32 as u32, m.r16(spell + 3) as i16 as i32 as u32, 0x400, SCRATCH_VA);
    let to = [0, 4, 8].map(|k| m.r32(SCRATCH_VA + k).wrapping_add(m.r32(spell + 7 + k)));
    memset_at(m, SCRATCH_VA, 0, 0xC, FILE, 0x2CD, 4);
    h.call(m, 0xC_2000, &[spell + 7, to[0], to[1], to[2], spell + 0x76]);
    let d = h.step(m, spell + 0x76, 0x6E).unwrap_or([0; 3]);
    for (i, k) in [7, 0xB, 0xF].into_iter().enumerate() {
        m.w32(spell + k, m.r32(spell + k).wrapping_add(d[i]));
    }
    copy_pos(m, spell, c);
    flying(m, spell);
    let cam = m.r32(CAMERA);
    let mid = halfway(pos(m, cam), pos(m, spell));
    let element = m.r8(spell + 0x4D) as u32;
    if h.call(m, 0x2_3EC2, &[cam, mid[0], mid[1], mid[2]]) != 0 {
        sound(m, h, BURST_SOUND, element, spell);
        burst(m, spell);
        let met = m.r32(MET);
        hit(m, h, spell, met)?;
        missile_picture(m, spell);
        return Some(());
    }
    fly_(m, h, spell)?;
    missile_picture(m, spell);
    m.w32(spell + 0xB, m.r32(spell + 0xB).wrapping_add(0x28));
    let cam = m.r32(CAMERA);
    let seen = h.call(m, 0x2_3C72, &[cam, spell]);
    m.w32(spell + 0xB, m.r32(spell + 0xB).wrapping_sub(0x28));
    let element = m.r8(spell + 0x4D) as u32;
    if seen == 0 {
        sound(m, h, BURST_SOUND, element, spell);
        burst(m, spell);
        missile_picture(m, spell);
    } else {
        fly_(m, h, spell)?;
        missile_picture(m, spell);
        let element = m.r8(spell + 0x4D) as u32;
        sound(m, h, LAUNCH_SOUND, element, spell);
    }
    Some(())
}

/// 5C448: a frame of missile `spell`'s flight. Already over (flight bit
/// 0): done (1) once its frame word is 8FFFh. Past 800h from the camera:
/// over (the flight word counts up, not its bit set). Otherwise it steps
/// [195AB0] * 400 / 1000 along its direction (C2043) and moves there
/// with collisions (219B8, [196D64] |= 4): a hit (flags 2 or 8) plays
/// what met's sound and bursts it, naming and queueing the spell on what
/// met when that was flag 8 and the target kind 2. Then the nearest
/// creature (73F5D) within 78h takes it: burst, its sound, the hit.
pub fn fly(m: &mut Machine, h: &mut impl MissileHooks, spell: u32) -> Option<u32> {
    m.guard(|m| fly_(m, h, spell))?
}

fn fly_(m: &mut Machine, h: &mut impl MissileHooks, spell: u32) -> Option<u32> {
    if m.r16(spell + 0x17) & 1 != 0 {
        return Some((m.r16(spell + 0x1D) == 0x8FFF) as u32);
    }
    if from_camera(m, spell) > 0x800 {
        m.w16(spell + 0x17, m.r16(spell + 0x17).wrapping_add(1));
        m.w16(spell + 0x1D, 0x8000);
        let c = m.r32(spell + 0x3F);
        m.w16(c + 0x17, m.r16(c + 0x17) << 2);
        return Some(0);
    }
    let mut p = pos(m, spell);
    let len = (m.r32(FRAME_MS).wrapping_mul(400) as i32 / 1000) as u32;
    if let Some(d) = h.step(m, spell + 0x76, len) {
        for i in 0..3 {
            p[i] = p[i].wrapping_add(d[i]);
        }
    }
    let a = [m.r16(spell + 1) as i16 as i32 as u32, m.r16(spell + 3) as i16 as i32 as u32, 0];
    m.w8(0x19_6D64, m.r8(0x19_6D64) | 4);
    let f = h.call(m, 0x2_19B8, &[spell, p[0], p[1], p[2], a[0], a[1], a[2]]);
    if f & 0xA != 0 {
        let met = m.r32(MET);
        h.call(m, 0x6_4589, &[met, 6]);
        sound(m, h, BURST_SOUND, m.r8(spell + 0x4D) as u32, spell);
        burst(m, spell);
        if f & 8 != 0 && m.r8(spell + 0x4E) == 2 {
            let met = m.r32(MET);
            hit(m, h, spell, met)?;
        }
    }
    let n = nearest(m, m.r32(spell + 7), m.r32(spell + 0xB), m.r32(spell + 0xF));
    if n == 0 || m.r32(NEAREST) as i32 > 0x78 {
        return Some(0);
    }
    h.call(m, 0x6_4589, &[n, 6]);
    sound(m, h, BURST_SOUND, m.r8(spell + 0x4D) as u32, spell);
    burst(m, spell);
    hit(m, h, spell, n)?;
    Some(0)
}

/// 5C6A2: area spell `spell` goes off where it is (not for target kind
/// 2): its reach three times (the record's strength [+8Fh] FAh and up:
/// A8h; else its caster's level byte +C8h * 4 + 40h). Each creature
/// about nearer than that and in sight of it (23C72) is knocked back
/// (2F72F: force reach * 1Eh, from the spell's heading to it) and hit;
/// the camera nearer than that: the spell named and queued on the
/// player ([195AA0]).
pub fn area(m: &mut Machine, h: &mut impl MissileHooks, spell: u32) -> Option<()> {
    m.guard(|m| area_(m, h, spell))?
}

fn area_(m: &mut Machine, h: &mut impl MissileHooks, spell: u32) -> Option<()> {
    if m.r8(spell + 0x4E) == 2 {
        return Some(());
    }
    let r = if m.r8(spell + 0x8F) >= 0xFA {
        0xA8
    } else {
        (m.r8(m.r32(spell + 0x2F) + 0xC8) as u32) * 4 + 0x40
    };
    let reach = (r * 3) as i32;
    let mut i = 0i32;
    while i < m.r32(CREATURE_COUNT) as i32 {
        if m.faulted() {
            return None;
        }
        let c = m.r32(CREATURES.wrapping_add(4 * i as u32));
        let d = with_height(
            m.r32(spell + 0xB).wrapping_sub(m.r32(c + 0xB)),
            across(m.r32(spell + 7), m.r32(spell + 0xF), m.r32(c + 7), m.r32(c + 0xF)),
        ) as i32;
        if d < reach && h.call(m, 0x2_3C72, &[spell, c]) != 0 {
            let c = m.r32(CREATURES.wrapping_add(4 * i as u32));
            let hd = heading(m, m.r32(spell + 7), m.r32(spell + 0xF), m.r32(c + 7), m.r32(c + 0xF))?;
            let c = m.r32(CREATURES.wrapping_add(4 * i as u32));
            h.knock_back(m, c, (reach as u32).wrapping_mul(0x1E), hd, reach as u32);
            if m.faulted() {
                return None; // the original stopped inside 2F72F
            }
            let c = m.r32(CREATURES.wrapping_add(4 * i as u32));
            hit(m, h, spell, c)?;
        }
        i += 1;
    }
    if from_camera(m, spell) < reach {
        name(m, spell + 0x47)?;
        let p = m.r32(PLAYER_OBJECT);
        queue(m, spell, p);
    }
    Some(())
}

/// 5C856: `spell` hits `obj`: named (5CA87), and queued against it when
/// it is a creature (kind 12h).
pub fn hit(m: &mut Machine, h: &mut impl MissileHooks, spell: u32, obj: u32) -> Option<()> {
    let _ = h;
    name(m, spell + 0x47)?;
    if m.r8(obj) == 0x12 {
        queue(m, spell, obj);
    }
    Some(())
}

/// 5C897: the casting picture for `element` starts, unless one is
/// running ([1789F8] not negative).
pub fn cast_picture(m: &mut Machine, element: u32) {
    if (m.r16(PICTURE) as i16) < 0 {
        m.w16(PICTURE, (element << 4) as u16);
    }
}

/// 5C8CA: a frame of the casting picture: the element's picture
/// ([195CBC] table) drawn (CDB7A) at its frame, lowered by the status
/// bar's height ([195B68] +6) unless the bar is off ([[195BF8]] bit 0);
/// frame 6 is drawn as frame 0 and ends it (FFFFh).
pub fn picture_frame(m: &mut Machine, h: &mut impl MissileHooks) {
    let w = m.r16(PICTURE) as i16;
    if w < 0 {
        return;
    }
    let y = if m.r16(m.r32(0x19_5BF8)) & 1 != 0 { 0 } else { (m.r16(m.r32(0x19_5B68) + 6) as u32).wrapping_neg() };
    let pic = m.r32(0x19_5CBC + 4 * ((w as i32 >> 4) as u32));
    if w & 0xF == 6 {
        h.call(m, 0xC_DB7A, &[pic, 0, y]);
        m.w16(PICTURE, 0xFFFF);
    } else {
        h.call(m, 0xC_DB7A, &[pic, (w & 0xF) as u32, y]);
        m.w16(PICTURE, m.r16(PICTURE).wrapping_add(1));
    }
}

/// 5CA87: name the record at `rec` (its id at +49h) from the spellbook
/// table: the first record in use (+2Fh) with that id, among the first
/// 80h, gives its name (checked strcpy, 19h). Past 80h - a record not in
/// use keeps the search going, so with none in use it runs on - the
/// player's spellbook item (8E6C5: group 1Bh) is walked (8E3F7) for a
/// spell (kind 9) whose +90h is the id (5CA28), the last such naming it.
pub fn name(m: &mut Machine, rec: u32) -> Option<()> {
    let mut i = 0i32;
    loop {
        if m.faulted() {
            return None;
        }
        let e = m.r32(BOOK).wrapping_add((i as u32).wrapping_mul(0x59));
        if m.r8(e + 0x2F) != 0 && (m.r8(e + 0x49) == m.r8(rec + 0x49) || i >= 0x80) {
            break;
        }
        i += 1;
    }
    if i < 0x80 {
        let e = m.r32(BOOK).wrapping_add((i as u32).wrapping_mul(0x59));
        strcpy_at(m, rec + 0x2F, e + 0x2F, 0x19, FILE, 0x3CE);
    } else {
        let first = m.r32(m.r32(PLAYER_OBJECT) + 0x3F);
        let book = find_item(m, first, 0x1B, 0);
        m.w32(WANTED, rec);
        let kids = m.r32(book + 0x3F);
        post_order(m, kids, &mut |m, o| {
            named(m, o);
            0
        });
    }
    if m.faulted() { None } else { Some(()) }
}

/// 5CA28: a spell (kind 9) whose +90h is the wanted record's id names it
/// (its +76h, checked strcpy 19h).
fn named(m: &mut Machine, o: u32) {
    let w = m.r32(WANTED);
    if m.r8(o) == 9 && m.r8(w + 0x49) == m.r8(o + 0x90) {
        strcpy_at(m, w + 0x2F, o + 0x76, 0x19, FILE, 0x3BE);
    }
}

/// 7D774: queue `spell` to be cast on `target`.
pub fn queue(m: &mut Machine, spell: u32, target: u32) {
    let n = m.r32(HIT_COUNT);
    m.w32(HITS.wrapping_add(n.wrapping_mul(8)), spell);
    m.w32(HIT_COUNT, n.wrapping_add(1));
    m.w32(HITS.wrapping_add(n.wrapping_mul(8)).wrapping_add(4), target);
}

/// 7D7BA: cast the queued hits (5ABE6), the count read afresh each
/// time, then none queued.
pub fn cast_queued(m: &mut Machine, h: &mut impl MissileHooks) -> Option<()> {
    m.guard(|m| {
        let mut i = 0i32;
        while i < m.r32(HIT_COUNT) as i32 {
            if m.faulted() {
                return None;
            }
            let at = HITS.wrapping_add((i as u32).wrapping_mul(8));
            let (s, t) = (m.r32(at), m.r32(at + 4));
            h.call(m, 0x5_ABE6, &[s, t, 0]);
            i += 1;
        }
        m.w32(HIT_COUNT, 0);
        Some(())
    })?
}

/// 2F490: a flash (kind 2Ah, a fresh id of the world's kind) beside
/// `obj` under its parent: at its position, as high as the middle of
/// its picture (135DE4 by its +1Bh word: file >> 7, frame & 7Fh; record
/// +6 the height) - 10 lower for a creature of kinds 0, 1 or 3 - its
/// picture `frame` in the region's set ([195DA0] << 7), or `alt` for a
/// creature of a kind without blood (184FD7) unless `alt` is -1 or the
/// block's +1FAh is 80h or more; set 10 toward the camera (C808D,
/// CE70D) and shown (7E31C).
pub fn flash(m: &mut Machine, h: &mut impl MissileHooks, obj: u32, frame: u32, alt: u32) -> Option<()> {
    m.guard(|m| flash_(m, h, obj, frame, alt))?
}

fn flash_(m: &mut Machine, h: &mut impl MissileHooks, obj: u32, frame: u32, alt: u32) -> Option<()> {
    let f = create_child(m, m.r32(obj + 0x43), 0, 0)?;
    let id = new_id(m, m.r32(m.r32(WORLD) + 0x1F) >> 16);
    m.w32(f + 0x1F, id);
    m.w8(f, 0x2A);
    m.w32(f + 7, m.r32(obj + 7));
    let w = m.r16(obj + 0x1B) as u32;
    let pic = h.call(m, 0x13_5DE4, &[w >> 7, w & 0x7F]);
    m.w32(f + 0xB, m.r32(obj + 0xB).wrapping_sub(m.r16(pic + 6) as u32 >> 1));
    if m.r8(obj) == 0x12 {
        let k = m.r8(obj + 0x8A);
        if k == 1 || k == 0 || k == 3 {
            m.w32(f + 0xB, m.r32(f + 0xB).wrapping_add(10));
        }
    }
    m.w32(f + 0xF, m.r32(obj + 0xF));
    let set = (m.r16(0x19_5DA0) as u32) << 7;
    m.w16(f + 0x1B, frame.wrapping_add(set) as u16);
    if alt != 0xFFFF_FFFF && m.r8(obj + 0x47 + 0x1FA) < 0x80 && m.r8(0x18_4FD7 + m.r8(obj + 0x47 + 0x43) as u32) == 0 {
        m.w16(f + 0x1B, alt.wrapping_add(set) as u16);
    }
    let cam = m.r32(CAMERA);
    let hd = heading(m, m.r32(obj + 7), m.r32(obj + 0xF), m.r32(cam + 7), m.r32(cam + 0xF))?;
    ahead(m, 0, hd, 10, f + 7);
    h.call(m, 0x7_E31C, &[f]);
    Some(())
}
