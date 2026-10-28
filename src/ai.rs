//! The creatures' minds (monster.c 61CBC..63FCF, with equip.c's 615E0 and
//! the falling and settling of damage.c 2F824 and mplace.c 2682B): each
//! frame 61E9B lists the creatures with the player last, lets each pick
//! a foe (61CBC), make a noise (6310D), decide (615E0: turn, close in,
//! cast at it, shoot, or strike), then lets them all fall (63B47).
//!
//! A creature object's block (object +47h) keeps its flags at +40h
//! (80h the foe in sight, 100h hostile, 8 alerted, 4000h fleeing, 8000h
//! held, 20h knocked back; +41h bit 0 casting, 40h fleeing, 8 falling),
//! its kind +43h (12h and up: the kind table at 18487Eh, 1Dh bytes each,
//! whose first word are its moving flags: 1 flies, 20h ranged, 40h
//! swims), its foe +70h (an object), its reload +74h (ms), the fall speed
//! +4Ch, the floor +58h, spell points +8Dh, the alert count +1FDh, its
//! side +229h, the knock back +6Ch (heading) and +6Eh (force), and the
//! wall-follow state +21Dh..+220h. The object itself has the animation
//! state +2D5h (FFh: none pending), its view +2D6h and +2D2h bit 7
//! (shown from behind), and +2D1h bit 0 (strike now) and bit 1 (shoot).
//!
//! The 3D engine is a hook: the heading between two points (XnGine
//! C808D), moving an object through the world with its collisions
//! (2257C: it reports in [196D64], [195AB8], [195C74]), the line of sight
//! (23C72) and the block under a point (9A915); so are the sounds
//! (69938), the swing (733AD), loosing an arrow (73DF9), sending a spell
//! (5B107) and damage (2E914), all ported elsewhere with hook sets of
//! their own. XnGine's polar point CE6E2 is ported here (its sine and
//! cosine tables are in the image). 622EB and 6243B, a wandering walk,
//! have no caller.

use crate::attack::{across, turn, with_height};
use crate::character::{add_skill_uses, memchr};
use crate::cstring::memcpy_at;
use crate::heap::{mc_call, mc_enter, mc_leave};
use crate::machine::Machine;
use crate::object::{count_kind, create_child, delete_tree, move_to, new_id, search};
use crate::random::{div0, rand, range, rem0};
use crate::spell::spell_cost;

pub const CREATURES: u32 = 0x19_0504;
pub const CREATURE_COUNT: u32 = 0x19_5B14;
/// 61E9B's lists of the creatures' objects and blocks.
pub const OBJECTS: u32 = 0x19_552C;
pub const BLOCKS: u32 = 0x19_532C;
pub const PLAYER: u32 = 0x19_5BE0;
pub const PLAYER_OBJECT: u32 = 0x19_5AA0;
pub const CAMERA: u32 = 0x19_5AA4;
/// The frame's length (ms).
pub const FRAME: u32 = 0x19_5AB0;
/// The moving flags of the kind deciding (from the kind table).
pub const MOVING: u32 = 0x19_5DAC;
const KINDS: u32 = 0x18_487E;
/// One animation state set per frame (62700).
pub const ACTED: u32 = 0x19_9D74;
/// Whose turn it is to look (61E9B moves it on).
pub const LOOKING: u32 = 0x19_5CB0;
/// The fall speed, the floor and 2257C's report.
pub const FALL: u32 = 0x19_5AB8;
pub const FLOOR: u32 = 0x19_5C74;
pub const REPORT: u32 = 0x19_6D64;
const SURFACE: u32 = 0x19_6277;
/// The point the collision works from.
const FROM: u32 = 0x19_6D54;
/// The water's level (10000: none).
pub const WATER: u32 = 0x12_DE00;
/// The creatures move at all.
pub const AWAKE: u32 = 0x18_7CA8;
const FILE: u32 = 0x17_5934;
const MPLACE: u32 = 0x17_0788;

/// What the creatures reach outside their rules.
pub trait AiHooks {
    /// C808D (XnGine): the heading (0..7FFh) from (x0, z0) to (x1, z1).
    fn heading(&mut self, m: &mut Machine, x0: u32, z0: u32, x1: u32, z1: u32) -> u32;
    /// 2257C(obj, 0, &to, flag): move `obj` towards `to` through the
    /// world; it reports in [196D64] (1 settled, 2 struck, 10h on the
    /// ground), [195AB8], [195C74] and [196277].
    fn collide(&mut self, m: &mut Machine, obj: u32, to: &Move, flag: u32);
    /// 23C72(a, b): `a` sees `b`.
    fn sight(&mut self, m: &mut Machine, a: u32, b: u32) -> u32;
    /// 69938(id, obj, volume): a sound.
    fn sound(&mut self, m: &mut Machine, id: u32, obj: u32, volume: u32);
    /// 9A915(x, z): the block (an object) under the point.
    fn block_at(&mut self, m: &mut Machine, x: u32, z: u32) -> u32;
    /// The ported callees with hook sets of their own: 733AD swing(obj),
    /// 73DF9 a creature's arrow(obj, foe), 5B107 send(spell, caster,
    /// foe), 2E914 damage(obj, amount, 0).
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
    /// The dword 63512 finds in its heading slot (ebp-0Ch), used when
    /// the wall-follow direction is none of 2, 4 and 8: left by whatever
    /// ran there before (asked at each call).
    fn stale(&mut self, m: &mut Machine) -> u32;
}

/// The move 2257C is handed: the point, the headings (the object's
/// words +1/+3/+5, sign-extended) and a table.
#[derive(Clone, Copy, Debug)]
pub struct Move {
    pub to: [u32; 3],
    pub turn: [u32; 3],
    pub table: u32,
}

fn heads(m: &Machine, obj: u32) -> [u32; 3] {
    [1, 3, 5].map(|k| m.r16(obj + k) as i16 as i32 as u32)
}

/// A1023 or A0040 on a local: the checker's note and nesting only (the
/// copy lands on the stack). Reads `src` as the copy would.
pub(crate) fn note(m: &mut Machine, file: u32, line: u32, op: u8, src: Option<u32>) {
    mc_call(m, 4, line, file);
    mc_enter(m, op);
    if let Some(s) = src {
        for k in 0..0xC {
            m.r8(s + k);
        }
    }
    mc_leave(m);
}

/// The fall speed in world units (/256, toward 0).
fn fall_units(v: u32) -> u32 {
    ((v as i32) / 256) as u32
}

fn abs(v: u32) -> i32 {
    (v as i32).wrapping_abs()
}

/// CE6E2 (XnGine): the point `radius` along `angle` (& 7FFh): the
/// table products >> 28, the sine's (x) and the cosine's (z).
pub fn polar(m: &Machine, angle: u32, radius: u32) -> (u32, u32) {
    let a = angle & 0x7FF;
    let f = |t: u32| ((m.r32(t + 4 * a) as i32 as i64 * radius as i32 as i64) >> 28) as u32;
    (f(0x15_0200), f(0x15_0A00))
}

/// 9DEAC abs, on a difference of heights.
fn height_gap(m: &Machine, a: u32, b: u32) -> i32 {
    abs(m.r32(a + 0xB).wrapping_sub(m.r32(b + 0xB)))
}

/// 62700: set creature `obj`'s animation state `act` (0 stand, 8
/// strike, 10h knocked back, 18h, 20h cast, 30h walk, 38h/39h/3Bh the
/// fleeing kinds), facing it by its heading against the camera's (C808D
/// from it to the camera). Kind 1Dh goes to 62855. Others above 3Bh take
/// only 0, 3Ch and 8. Only the first creature a frame ([199D74]) whose
/// state is free (FFh) gets it: 1.
pub fn act(m: &mut Machine, h: &mut impl AiHooks, obj: u32, act: u32) -> u32 {
    let kind = m.r8(obj + 0x8A) as u32;
    if kind == 0x1D {
        return act_1d(m, h, obj, act);
    }
    if kind >= 0x3C && act != 0 && act != 0x3C && act != 8 {
        return 0;
    }
    let view = view(m, h, obj, m.r16(obj + 3) as i16 as i32 as u32);
    m.w8(obj + 0x2D6, view as u8);
    if m.r8(obj + 0x2D5) != 0xFF || m.r32(ACTED) != 0 {
        return 0;
    }
    m.w32(ACTED, 1);
    m.w8(obj + 0x23F, act as u8);
    m.w8(obj + 0x2D5, act as u8);
    1
}

/// The view of `obj` from the camera (eighths; past 4 the table at
/// 17B62F mirrors it, and +2D2h bit 7 says so).
fn view(m: &mut Machine, h: &mut impl AiHooks, obj: u32, facing: u32) -> u32 {
    let cam = m.r32(CAMERA);
    let to = h.heading(m, m.r32(obj + 7), m.r32(obj + 0xF), m.r32(cam + 7), m.r32(cam + 0xF));
    let v = ((facing.wrapping_add(0x80) & 0x7FF).wrapping_sub(to) & 0x7FF) as i32 >> 8;
    view_bits(m, obj, v)
}

fn view_bits(m: &mut Machine, obj: u32, v: i32) -> u32 {
    if v > 4 {
        m.w8(obj + 0x2D2, m.r8(obj + 0x2D2) | 0x80);
        m.r8(0x17_B62F + v as u32) as u32
    } else {
        m.w8(obj + 0x2D2, m.r8(obj + 0x2D2) & 0x7F);
        v as u32
    }
}

/// 62855: 62700 for kind 1Dh: none while its state is 39h; fleeing
/// (+87h bit 4000h) it faces the camera and 8/20h become 38h, 0 becomes
/// 3Bh; the view is set and the state taken unless it is 8 or 20h.
fn act_1d(m: &mut Machine, h: &mut impl AiHooks, obj: u32, mut act: u32) -> u32 {
    if m.r8(obj + 0x2D5) == 0x39 {
        return 0;
    }
    m.w8(obj + 0x23F, act as u8);
    let cam = m.r32(CAMERA);
    let to = h.heading(m, m.r32(obj + 7), m.r32(obj + 0xF), m.r32(cam + 7), m.r32(cam + 0xF));
    let mut v = (m.r16(obj + 3) as i16 as i32 as u32).wrapping_add(0x80) & 0x7FF;
    v = v.wrapping_sub(to) & 0x7FF;
    if m.r16(obj + 0x87) & 0x4000 != 0 {
        if act == 8 || act == 0x20 {
            act = 0x38;
        } else if act == 0 {
            act = 0x3B;
        }
        v = 0;
    }
    let v = view_bits(m, obj, v as i32 >> 8);
    let s = m.r8(obj + 0x2D5);
    if s == 8 || s == 0x20 {
        return 0;
    }
    m.w8(obj + 0x2D6, v as u8);
    m.w8(obj + 0x2D5, act as u8);
    1
}

/// 62229: turn `obj` towards `heading`: by 40h a frame (the shorter
/// way) while it is more than 3Fh off (1), else onto it (0).
pub fn face(m: &mut Machine, obj: u32, heading: u32) -> u32 {
    let mut side = 0;
    let d = turn(m.r16(obj + 3) as i16 as i32 as u32, heading, &mut side);
    if d as i32 > 0x3F {
        m.w16(obj + 3, m.r16(obj + 3).wrapping_add((side << 6) as u16));
        1
    } else {
        m.w16(obj + 3, heading as u16);
        0
    }
}

/// 6310D: a creature near the camera (C7FD9 under 400h) now and then
/// (rand under C4h) makes its noise: the shade's (+1FAh 92h) 2CC5h, or
/// for kinds under 2Bh 633BC's.
pub fn noise(m: &mut Machine, h: &mut impl AiHooks, obj: u32, block: u32) {
    if (rand(m) as i32) >= 0xC4 {
        return;
    }
    let cam = m.r32(CAMERA);
    let d = across(m.r32(obj + 7), m.r32(obj + 0xF), m.r32(cam + 7), m.r32(cam + 0xF));
    if (d as i32) >= 0x400 {
        return;
    }
    if m.r8(block + 0x1FA) == 0x92 {
        h.sound(m, 0x2CC5, obj, 100);
    } else if m.r8(block + 0x43) < 0x2B {
        cry(m, h, obj, d);
    }
}

/// 633BC: the kind's sounds are 10000 + 10 x +241h: the calm one when
/// not hostile (+87h & 180h), the angry one (+1, or +2 a quarter of the
/// time when within 80h; rand under 32000 otherwise).
fn cry(m: &mut Machine, h: &mut impl AiHooks, obj: u32, d: u32) {
    let base = m.r8(obj + 0x241) as u32 * 10;
    let id = if m.r16(obj + 0x87) & 0x180 == 0 {
        base + 10000
    } else if (d as i32) < 0x80 {
        if rand(m) & 3 == 0 { base + 0x2711 } else { base + 0x2712 }
    } else if (rand(m) as i32) < 32000 {
        base + 0x2711
    } else {
        base + 10000
    };
    h.sound(m, id, obj, 100);
}

/// 6328F: does a creature of `kind` hear the player at `dist` (EDX the
/// creature's flag 100h, ECX its flag 8)? Not past 400h. Once a stealth
/// tick ([195BF4], kept at the player's +20Dh): an alerted one when the
/// player moves fast ([195F4E]/2 under [187CA4]) does; one tick in two
/// (bit 0) a quiet player keeps `hostile`; otherwise Stealth is used and
/// it hears unless a 1..100 roll is at most 2 x (Stealth x dist / 1024).
pub fn hears(m: &mut Machine, _kind: u32, hostile: u32, dist: u32, alerted: u32) -> Option<u32> {
    if dist as i32 > 0x400 {
        return Some(0);
    }
    let p = m.r32(PLAYER);
    let tick = m.r32(0x19_5BF4);
    if tick == m.r32(p + 0x20D) {
        return Some(hostile);
    }
    let pace = m.r16(0x19_5F4E) as i16 as i32 >> 1;
    let limit = m.r32(0x18_7CA4) as i32;
    if alerted != 0 && pace < limit {
        return Some(1);
    }
    if pace >= limit && tick & 1 != 0 {
        return Some(hostile);
    }
    add_skill_uses(m, 0x10, 1);
    let p = m.r32(PLAYER);
    m.w32(p + 0x20D, m.r32(0x19_5BF4));
    let stealth = m.r16(m.r32(PLAYER) + 0xFD) as i16 as i32;
    let odds = stealth.wrapping_mul(dist as i32) / 1024 * 2;
    Some((range(m, 1, 100)? > odds) as u32)
}

/// 631DD / 631AA: will a creature of `kind` take on the player? Always (1)
/// without the player's +89h bits 3004h; with bit 4 when the kind is one
/// of the 14 at 187FB8 (631AA: memchr's address, or 0); otherwise those
/// (1), or a 1..100 roll of at most 4 (8 with +8Ah bit 20h).
pub fn takes_on(m: &mut Machine, kind: u32) -> Option<u32> {
    let p = m.r32(PLAYER);
    let listed = |m: &Machine| memchr(m, 0x18_7FB8, kind as u8, 0xE);
    if m.r16(p + 0x89) & 0x3004 == 0 {
        return Some(1);
    }
    if m.r8(p + 0x89) & 4 != 0 {
        return Some(listed(m));
    }
    let n = if m.r8(p + 0x8A) & 0x20 == 0 { 4 } else { 8 };
    if listed(m) != 0 {
        return Some(1);
    }
    Some((range(m, 1, 100)? <= n) as u32)
}

/// 6299F: the first child of `obj`'s spellbook (its first kind-16h
/// child), or 0.
fn spellbook(m: &mut Machine, obj: u32) -> u32 {
    let mut c = m.r32(obj + 0x3F);
    while c != 0 {
        if m.faulted() {
            return 0;
        }
        if m.r8(c) == 0x16 {
            return m.r32(c + 0x3F);
        }
        c = m.r32(c + 0x37);
    }
    0
}

/// 5C9BF: does the player carry a spell (kind 9) whose +90h is `id`?
fn player_has(m: &mut Machine, id: u8) -> u32 {
    let mut c = m.r32(m.r32(PLAYER_OBJECT) + 0x3F);
    while c != 0 {
        if m.faulted() {
            return 0;
        }
        if m.r8(c) == 9 && m.r8(c + 0x90) == id {
            return 1;
        }
        c = m.r32(c + 0x37);
    }
    0
}

/// 629F8 / 62B0A: creature `index` picks (629F8, `aimed` set: spells sent
/// at a foe, target kinds 2 and 4; 62B0A: 0 and 1, on itself or by
/// touch) one of
/// its spells of those kinds at random ([195AD8]) - one the player is
/// not under (5C9BF): 1. None with +D1h bit 0 (silenced).
pub fn pick_spell(m: &mut Machine, index: u32, aimed: bool) -> Option<u32> {
    let obj = m.r32(CREATURES + 4 * index);
    if m.r8(obj + 0xD1) & 1 != 0 {
        return Some(0);
    }
    let mut n: u32 = 0;
    let mut s = spellbook(m, obj);
    while s != 0 {
        if m.faulted() {
            return Some(0);
        }
        let t = m.r8(s + 0x4E);
        if (aimed && (t == 2 || t == 4)) || (!aimed && (t == 0 || t == 1)) {
            m.w32(0x19_0DE4 + 4 * n, s);
            n += 1;
        }
        s = m.r32(s + 0x37);
    }
    if n == 0 {
        return Some(0);
    }
    let k = range(m, 0, n as i32 - 1)?;
    let sp = m.r32(0x19_0DE4u32.wrapping_add(4 * k as u32));
    m.w32(0x19_5AD8, sp);
    Some((player_has(m, m.r8(sp + 0x90)) == 0) as u32)
}

/// 62C15 / 62CB6: (alike, no callers) a random spell (8EA20) of creature
/// `index` that the player is not under.
pub fn any_spell(m: &mut Machine, index: u32) -> u32 {
    let obj = m.r32(CREATURES + 4 * index);
    if m.r8(obj + 0xD1) & 1 != 0 {
        return 0;
    }
    let sp = random_child(m, obj, 9);
    m.w32(0x19_5AD8, sp);
    if player_has(m, m.r8(sp + 0x90)) != 0 {
        return 0;
    }
    (m.r32(0x19_5AD8) != 0) as u32
}

/// 8EA20 / 8E9C0: a random one (rand % their count) of `obj`'s descendants of
/// `kind`, counted (8E7E0) and walked (8E55F) from its first child; 0
/// if none.
pub fn random_child(m: &mut Machine, obj: u32, kind: u8) -> u32 {
    let first = m.r32(obj + 0x3F);
    let n = count_kind(m, first, kind as i8 as i16 as u16);
    m.w32(0x19_0BE4, n);
    if n == 0 {
        m.w32(0x19_0BE4, 0);
        return 0;
    }
    m.w32(0x19_5AF4, 0);
    let r = rem0(rand(m) as i32, n as i32);
    m.w32(0x19_0BE4, r as u32);
    m.w8(0x19_0CE4, kind);
    // 8E9C0
    search(m, first, &mut |m, o| {
        if m.r8(o) as i32 != m.r8(0x19_0CE4) as i8 as i32 {
            return 0;
        }
        if m.r32(0x19_0BE4) == 0 {
            m.w32(0x19_5AF4, o);
            1
        } else {
            m.w32(0x19_0BE4, m.r32(0x19_0BE4).wrapping_sub(1));
            0
        }
    });
    m.r32(0x19_5AF4)
}

/// 62D57: creature `obj` casts one of its spells (8EA20) at `foe`: not
/// silenced, not one the player is under; a copy (kind 9, 59h, a fresh
/// id) goes under its parent and is sent (5B107); the cost (3A0C0) comes
/// off its spell points (not below 0), and a foe with +D1h bit 4 (spell
/// absorption) takes them all on a 1..100 roll under half its +22h: 1.
pub fn cast(m: &mut Machine, h: &mut impl AiHooks, obj: u32, foe: u32) -> Option<u32> {
    let b = obj + 0x47;
    if m.r8(b + 0x8A) & 1 != 0 {
        return Some(0);
    }
    let sp = random_child(m, obj, 9);
    m.w32(0x19_5AD8, sp);
    if sp == 0 {
        return Some(0);
    }
    if player_has(m, m.r8(sp + 0x90)) != 0 {
        return Some(0);
    }
    let c = create_child(m, m.r32(obj + 0x43), 0, 0x59)?;
    m.w8(c, 9);
    let id = new_id(m, 100);
    m.w32(c + 0x1F, id);
    let from = m.r32(0x19_5AD8) + 0x47;
    memcpy_at(m, c + 0x47, from, 0x59, FILE, 0x2F6, 4);
    h.call(m, 0x5_B107, &[c, obj, foe]);
    let cost = spell_cost(m, c + 0x47, b)?;
    m.w16(b + 0x8D, m.r16(b + 0x8D).wrapping_sub(cost as u16));
    if (m.r16(b + 0x8D) as i16) < 0 {
        m.w16(b + 0x8D, 0);
    } else if m.r8(foe + 0xD1) & 4 != 0 {
        let half = m.r16(b + 0x22) as i16 as i32 / 2;
        if range(m, 1, 100)? < half {
            m.w16(b + 0x8D, 0);
        }
    }
    Some(1)
}

/// 62EBE: a creature looses an arrow at its foe (the bow's sound 6,
/// then 73DF9).
pub fn shoot(m: &mut Machine, h: &mut impl AiHooks, obj: u32, foe: u32) {
    h.sound(m, 6, obj, 100);
    h.call(m, 0x7_3DF9, &[obj, foe]);
}

/// 6379A: the eighth (0..7) of the compass `foe` lies in from `obj`.
pub fn octant(m: &Machine, obj: u32, foe: u32) -> u32 {
    let below = if (m.r32(foe + 0xF) as i32) < (m.r32(obj + 0xF) as i32) { 2 } else { 0 };
    let dx = abs(m.r32(foe + 7).wrapping_sub(m.r32(obj + 7)));
    let dz = abs(m.r32(foe + 0xF).wrapping_sub(m.r32(obj + 0xF)));
    let v = (dz < dx) as u32 + below;
    if (m.r32(foe + 7) as i32) < (m.r32(obj + 7) as i32) { 7u32.wrapping_sub(v) } else { v }
}

/// The checked copies of the point 2257C starts from, around a move.
struct Saved {
    fall: u32,
    floor: u32,
}

/// 2257C's set-up as 63846/63FCF do it: [196D64] |= 4, the fall speed
/// from +4Ch, [1940D7] |= 80h, the from-point (the object's, its height
/// less the fall) with the checked copies at `line` and `line + 7`.
fn move_with(m: &mut Machine, h: &mut impl AiHooks, obj: u32, to: [u32; 3], line: u32) -> Saved {
    let b = obj + 0x47;
    let turn = heads(m, obj);
    let surface = m.r8(SURFACE);
    let fall = m.r32(FALL);
    let floor = m.r32(FLOOR);
    m.w8(REPORT, m.r8(REPORT) | 4);
    m.w32(FALL, m.r32(b + 0x4C));
    m.w8(0x19_40D7, m.r8(0x19_40D7) | 0x80);
    note(m, FILE, line, 0x11, Some(FROM));
    let from = [m.r32(FROM), m.r32(FROM + 4), m.r32(FROM + 8)];
    m.w32(FROM, m.r32(obj + 7));
    m.w32(FROM + 4, m.r32(obj + 0xB).wrapping_sub(fall_units(m.r32(FALL))));
    m.w32(FROM + 8, m.r32(obj + 0xF));
    h.collide(m, obj, &Move { to, turn, table: 0x18_7B44 }, 0);
    m.w8(SURFACE, surface);
    mc_call(m, 4, line + 7, FILE);
    mc_enter(m, 0x11);
    for (k, v) in from.into_iter().enumerate() {
        m.w32(FROM + 4 * k as u32, v);
    }
    mc_leave(m);
    Saved { fall, floor }
}

/// After a step: the fall speed back to +4Ch, the globals restored; an
/// object `far` from the camera's height is dropped ([1940DA] |= 80h,
/// 8DA91); it moved more than 2 (C7FD9) from `start`.
fn step_end(m: &mut Machine, obj: u32, s: &Saved, far: i32, start: (u32, u32)) -> Option<u32> {
    m.w32(obj + 0x47 + 0x4C, m.r32(FALL));
    m.w32(FALL, s.fall);
    m.w32(FLOOR, s.floor);
    if height_gap(m, obj, m.r32(CAMERA)) > far {
        m.w8(0x19_40DA, m.r8(0x19_40DA) | 0x80);
        delete_tree(m, obj)?;
    }
    let d = across(m.r32(obj + 7), m.r32(obj + 0xF), start.0, start.1);
    Some((d as i32 > 2) as u32)
}

/// 63846: creature `obj` steps along `heading` towards `foe` at its speed
/// ([195AB0] x (+2Ch - 32h + [187CA9]) / 1000; on the ground, by the
/// polar point CE6E2), climbing or sinking by that much when it flies
/// and is more than 10 off the foe's height less 2Dh (a swimmer stays
/// under the water's level + 28h); it lands when 2257C reports the
/// ground and it does not fly. 1 when it got anywhere (63846's test).
pub fn step(m: &mut Machine, h: &mut impl AiHooks, obj: u32, foe: u32, heading: u32) -> Option<u32> {
    let b = obj + 0x47;
    note(m, FILE, 0x42E, 0x11, Some(obj + 7));
    let start = (m.r32(obj + 7), m.r32(obj + 0xF));
    let pace = (m.r16(b + 0x2C) as i16 as i32 - 0x32).wrapping_add(m.r32(0x18_7CA9) as i32);
    let speed = div0((m.r32(FRAME) as i32).wrapping_mul(pace), 1000);
    let (mut ox, oz) = if m.r32(b + 0x4C) != 0 { (0, 0) } else { polar(m, heading, speed as u32) };
    let x = m.r32(obj + 7).wrapping_add(ox);
    let mut y = m.r32(obj + 0xB);
    let z = m.r32(obj + 0xF).wrapping_add(oz);
    if m.r32(MOVING) & 1 != 0 {
        let d = y.wrapping_sub(m.r32(foe + 0xB).wrapping_sub(0x2D)) as i32;
        if d.wrapping_abs() > 10 {
            ox = y;
            y = if d < 0 { y.wrapping_add(speed as u32) } else { y.wrapping_sub(speed as u32) };
        }
        let water = m.r32(WATER);
        if water != 10000 && m.r32(MOVING) & 0x40 != 0 && (water.wrapping_add(0x28) as i32) > y as i32 {
            // the slot also held the polar x when the height did not change
            y = ox;
        }
    }
    let s = move_with(m, h, obj, [x, y, z], 0x45A);
    if b != m.r32(PLAYER) {
        m.w32(b + 0x58, m.r32(FLOOR));
    }
    if m.r16(REPORT) & 0x10 != 0 && m.r32(MOVING) & 1 == 0 {
        m.w32(FALL, 1);
    }
    step_end(m, obj, &s, 4000, start)
}

/// 63FCF: creature `obj` slides to (x, z) at its own height; it lands
/// when 2257C reports the ground. 1 when it moved more than 2.
pub fn slide(m: &mut Machine, h: &mut impl AiHooks, obj: u32, x: u32, z: u32) -> Option<u32> {
    note(m, FILE, 0x4F7, 0x11, Some(obj + 7));
    let start = (m.r32(obj + 7), m.r32(obj + 0xF));
    let y = m.r32(obj + 0xB);
    let s = move_with(m, h, obj, [x, y, z], 0x50D);
    if m.r16(REPORT) & 0x10 != 0 {
        m.w32(FALL, 1);
    }
    step_end(m, obj, &s, 3000, start)
}

/// 63ED8: square `obj` up to its 40h grid along the axis of the side it
/// meets (0 and 2: x, else z) and slide (63FCF): under 8 snaps back (and
/// clears +264h bit 0), up to 1Fh back by 8, up to 38h on by 8, past
/// that on to the next line (bit 0 cleared). 0 when already on a line.
pub fn square_up(m: &mut Machine, h: &mut impl AiHooks, obj: u32, side: u32) -> Option<u32> {
    let along_x = side == 0 || side == 2;
    let (a, other) = if along_x { (obj + 7, obj + 0xF) } else { (obj + 0xF, obj + 7) };
    let v = m.r32(a);
    let u = v & 0x3F;
    if u == 0 {
        return Some(0);
    }
    let off = if u < 8 {
        m.w8(obj + 0x264, m.r8(obj + 0x264) & 0xFE);
        0
    } else if u < 0x20 {
        u - 8
    } else if u < 0x39 {
        u + 8
    } else {
        m.w8(obj + 0x264, m.r8(obj + 0x264) & 0xFE);
        0x40
    };
    let to = off.wrapping_add(v & 0xFFFF_FFC0);
    let o = m.r32(other);
    if along_x { slide(m, h, obj, to, o) } else { slide(m, h, obj, o, to) }
}

/// 63512: creature `obj` (block `b`) closes on `foe` along `heading`,
/// `off` being how far that is from its facing. Aware of it (+40h & 180h)
/// and not following a wall (+21Dh bit 0): it steps (63846), turning
/// first when 20h or more off; a step that got nowhere on the ground
/// seven times running sets +21Dh bit 0, one that got somewhere clears
/// +21Dh. Otherwise (a hostile one lets the wall go once +21Fh has run
/// out) it heads along the
/// direction in +21Eh (2, 4, 8: the compass heading of the foe's eighth
/// 6379A, a quarter or three quarters on), squaring up (63ED8) or
/// turning first; then it steps that way unless that way is already
/// marked blocked in +21Dh (a failed step marks it), when it tries the
/// next direction (+21Eh doubles; past 8 back to 2 and the wall is let
/// go, as it is when the foe is in sight). The direction's heading comes
/// from a stale stack slot for any other +21Eh.
pub fn chase(m: &mut Machine, h: &mut impl AiHooks, obj: u32, b: u32, foe: u32, heading: u32, off: u32) -> Option<()> {
    let off = off as i32;
    let stale = h.stale(m);
    if m.r16(b + 0x40) & 0x180 != 0 && m.r8(b + 0x21D) & 1 == 0 {
        m.w8(b + 0x21F, 0xC);
        if off >= 0x20 {
            face(m, obj, heading);
        } else if step(m, h, obj, foe, m.r16(obj + 3) as i16 as i32 as u32)? == 0 {
            if m.r32(b + 0x4C) == 0 {
                m.w8(b + 0x220, m.r8(b + 0x220).wrapping_add(1));
                if m.r8(b + 0x220) > 6 {
                    m.w8(b + 0x21D, m.r8(b + 0x21D) | 1);
                    m.w8(b + 0x220, 0);
                }
            }
        } else {
            m.w8(b + 0x21D, 0);
        }
        return Some(());
    }
    if m.r16(b + 0x40) & 0x100 != 0 && m.r8(b + 0x21F) == 0 {
        m.w8(b + 0x21D, m.r8(b + 0x21D) & 0xFE);
    }
    let e = octant(m, obj, foe);
    let dir = m.r8(b + 0x21E);
    let base = m.r32(0x18_6A14 + 4 * e);
    let way = match dir {
        2 => base,
        4 => base.wrapping_add(0x400) & 0x7FF,
        8 => base.wrapping_add(0x600) & 0x7FF,
        _ => stale,
    };
    if m.r8(b + 0x21D) & 1 == 0 {
        return Some(());
    }
    if off <= 0x100 {
        let q = (heading as i32).wrapping_add(0x100) / 0x200;
        if square_up(m, h, obj, q as u32)? != 0 {
            return Some(());
        }
    }
    if face(m, obj, way) != 0 {
        return Some(());
    }
    if m.r8(b + 0x21F) != 0 {
        m.w8(b + 0x21F, m.r8(b + 0x21F).wrapping_sub(1));
    }
    if m.r8(b + 0x21D) & m.r8(b + 0x21E) == 0 {
        if step(m, h, obj, foe, m.r16(obj + 3) as i16 as i32 as u32)? == 0 {
            m.w8(b + 0x21D, m.r8(b + 0x21D) | m.r8(b + 0x21E));
        }
    } else {
        m.w8(b + 0x21E, m.r8(b + 0x21E) << 1);
        if m.r8(b + 0x21E) & 0x10 != 0 {
            m.w8(b + 0x21E, 2);
            m.w8(b + 0x21D, m.r8(b + 0x21D) & 0xFE);
        }
        if m.r16(b + 0x40) & 0x80 != 0 {
            m.w8(b + 0x21F, 0);
            m.w8(b + 0x21D, m.r8(b + 0x21D) & 0xFE);
        }
    }
    Some(())
}

/// 615E0: creature `obj` (block `b`, `index` in the list) decides what to
/// do about its foe `foe` this frame.
///
/// The reload (+74h) runs down by the frame (wrapping past 100000 to 0);
/// in a dungeon it moves to the block under it (9A915, 8DD46); [195DAC]
/// takes its kind's moving flags; +4 keeps its low bits; it may make a
/// noise (6310D). A hurt 1Dh-kind (+7Ch under +7Eh, not fleeing) flees
/// (+41h |= 40h, state 39h). Otherwise, facing the foe (C808D), it walks
/// when paralysed (+89h bit 0) or busy (+24h set, [195C78] clear).
/// Held (+40h bit 8000h) it turns or walks. Else the creature whose turn
/// it is ([195CB0]) looks (23C72: +40h bit 80h). The player as foe and
/// no alert running: one far off its facing (over 200h) that does not
/// hear (6328F) or will not take the player on (631DD) walks; the others
/// turn hostile (+40h |= 108h, alert 200). Hostile and in sight between
/// 4x (5Ah for the player, else 3Ch) and 800h: a ranged kind turns,
/// readies (rand under 1000: 18h unless it is so already) or walks; the
/// others cast an aimed spell 1 time in 28h (629F8, 62D57: 20h) when
/// facing and beyond 100h, else close in (63512). Hostile out of reach
/// it closes in; near and in sight it turns, casts a touch spell (62B0A,
/// 62D57) when loaded, strikes (8: then reloads 1500..3000 less 50 per
/// player +81h over 10 plus 450 per +82h over 2; past 100000 it is
/// 1500) on a roll under +2Ch/8 + 6 of +2Ch, else walks (3Bh fleeing).
/// The alert counts down; a dropped creature clears [1940DA] bit 7; a
/// shot pending (+2D1h bit 1) is loosed (62EBE).
pub fn decide(m: &mut Machine, h: &mut impl AiHooks, b: u32, obj: u32, foe: u32, index: u32) -> Option<()> {
    m.w32(b + 0x74, m.r32(b + 0x74).wrapping_sub(m.r32(FRAME)));
    if m.r32(b + 0x74) > 100_000 {
        m.w32(b + 0x74, 0);
    }
    if m.r8(0x17_89FA) == 3 {
        let at = h.block_at(m, m.r32(obj + 7), m.r32(obj + 0xF));
        if m.r32(obj + 0x43) != at {
            move_to(m, at, obj);
        }
    }
    m.w32(ACTED, 0);
    let flags = m.r16(KINDS + m.r8(b + 0x43) as u32 * 0x1D) as u32;
    m.w32(MOVING, flags);
    m.w8(obj + 4, m.r8(obj + 4) & 7);
    noise(m, h, obj, b);
    if m.r16(b + 0x40) & 0x4000 == 0 && m.r8(b + 0x43) == 0x1D && (m.r16(b + 0x7C) as i16) < (m.r16(b + 0x7E) as i16) {
        m.w8(b + 0x41, m.r8(b + 0x41) | 0x40);
        act(m, h, obj, 0x39);
        return Some(());
    }
    let to = h.heading(m, m.r32(obj + 7), m.r32(obj + 0xF), m.r32(foe + 7), m.r32(foe + 0xF));
    if m.r8(b + 0x89) & 1 != 0 {
        act(m, h, obj, 0x30);
        return Some(());
    }
    let reach: i32 = if foe == m.r32(PLAYER_OBJECT) { 0x5A } else { 0x3C };
    if index == m.r32(LOOKING) {
        if h.sight(m, obj, foe) != 0 {
            m.w8(b + 0x40, m.r8(b + 0x40) | 0x80);
        } else {
            m.w8(b + 0x40, m.r8(b + 0x40) & 0x7F);
        }
    }
    let mut side = 0;
    let off = turn(m.r16(obj + 3) as i16 as i32 as u32, to, &mut side) as i32;
    let across_ = across(m.r32(obj + 7), m.r32(obj + 0xF), m.r32(foe + 7), m.r32(foe + 0xF));
    let d = with_height(m.r32(obj + 0xB).wrapping_sub(m.r32(foe + 0xB)), across_) as i32;
    if m.r16(obj + 0x24) != 0 && m.r32(0x19_5C78) == 0 {
        act(m, h, obj, 0x30);
        return Some(());
    }
    if m.r16(b + 0x40) & 0x8000 != 0 {
        if off >= 0x80 {
            act(m, h, obj, 0);
            face(m, obj, to);
        } else {
            act(m, h, obj, 0x30);
        }
        return Some(());
    }
    let pending = obj + 0x2C1;
    m.w8(b + 0x41, m.r8(b + 0x41) & 0xFE);
    let mut alerted = true;
    if foe == m.r32(PLAYER_OBJECT) && m.r32(b + 0x1FD) == 0 {
        let f = m.r16(b + 0x40) as u32;
        let ignores = (off > 0x200 && hears(m, m.r8(b + 0x43) as u32, f & 0x100, d as u32, f & 8)? == 0)
            || takes_on(m, m.r8(b + 0x43) as u32)? == 0;
        if ignores {
            act(m, h, obj, 0x30);
            alerted = false;
        }
    }
    if alerted {
        m.w16(b + 0x40, m.r16(b + 0x40) | 0x108);
        if m.r32(b + 0x1FD) == 0 {
            m.w32(b + 0x1FD, 200);
        }
        let f = m.r16(b + 0x40);
        if reach * 4 < d && d < 0x800 && f & 0x80 != 0 {
            if m.r16(KINDS + m.r8(b + 0x43) as u32 * 0x1D) & 0x20 != 0 {
                if off >= 0x80 {
                    face(m, obj, to);
                    act(m, h, obj, 0);
                } else if (rand(m) as i32) < 1000 && m.r8(b + 0x1F8) != 0x18 {
                    act(m, h, obj, 0x18);
                } else if m.r8(pending + 0x14) != 0x18 || m.r8(pending + 0x17) == 0x18 {
                    act(m, h, obj, 0x30);
                }
                if m.r32(b + 0x1FD) != 0 {
                    m.w32(b + 0x1FD, m.r32(b + 0x1FD).wrapping_sub(1));
                }
            } else if d > 0x100 && m.r16(b + 0x8D) != 0 && pick_spell(m, index, true)? != 0 {
                if off >= 0x80 {
                    face(m, obj, to);
                    act(m, h, obj, 0);
                } else if rem0(rand(m) as i32, 0x28) == 0 && cast(m, h, obj, foe)? != 0 {
                    act(m, h, obj, 0x20);
                }
            } else {
                chase(m, h, obj, obj + 0x47, foe, to, off as u32)?;
                act(m, h, obj, 0);
            }
        } else if f & 0x100 != 0 && d > reach {
            chase(m, h, obj, obj + 0x47, foe, to, off as u32)?;
            act(m, h, obj, 0);
        } else if f & 0x80 != 0 {
            if off >= 0x80 {
                face(m, obj, to);
                act(m, h, obj, 0);
            } else {
                // 61AF4 tests the state for 8 and then for 38h: never both
                let s = m.r8(pending + 0x14);
                let _ = s == 8 && s == 0x38;
                let touched = m.r16(b + 0x8D) != 0
                    && m.r32(b + 0x74) == 0
                    && pick_spell(m, index, false)? != 0
                    && cast(m, h, obj, foe)? != 0;
                if touched {
                    act(m, h, obj, 0x20);
                } else {
                    let speed = m.r16(b + 0x2C) as i16 as i32;
                    let roll = rem0(rand(m) as i32, speed);
                    if roll < (speed >> 3) + 6 && m.r32(b + 0x74) == 0 {
                        if act(m, h, obj, 8) != 0 {
                            let wait = range(m, 0x5DC, 3000)?;
                            m.w32(b + 0x74, wait as u32);
                            let p = m.r32(PLAYER);
                            let k = (m.r8(p + 0x81) as i32 - 10).wrapping_mul(0x32);
                            m.w32(b + 0x74, m.r32(b + 0x74).wrapping_sub(k as u32));
                            // the creature's own +82h, never set (moninit
                            // 78566): 0, the fastest; fixed, the player's
                            // reflexes there
                            let reflexes = if m.fix(&crate::fixes::REFLEXES_IGNORED) { p + 0x82 } else { b + 0x82 };
                            let k = (m.r8(reflexes) as i32 - 2).wrapping_mul(0x1C2);
                            m.w32(b + 0x74, m.r32(b + 0x74).wrapping_add(k as u32));
                            if m.r32(b + 0x74) > 100_000 {
                                m.w32(b + 0x74, 0x5DC);
                            }
                        }
                    } else if m.r16(b + 0x40) & 0x4000 == 0 {
                        act(m, h, obj, 0x30);
                    } else {
                        act(m, h, obj, 0x3B);
                    }
                }
            }
        }
    }
    if m.r32(b + 0x1FD) != 0 {
        m.w32(b + 0x1FD, m.r32(b + 0x1FD).wrapping_sub(1));
    }
    if m.r8(0x19_40DA) & 0x80 != 0 {
        m.w8(0x19_40DA, m.r8(0x19_40DA) & 0x7F);
    } else if m.r16(pending + 0x10) & 2 != 0 {
        m.w8(pending + 0x10, m.r8(pending + 0x10) & 0xFD);
        shoot(m, h, obj, foe);
    }
    Some(())
}

/// 61CBC: creature `obj` (block `b`, `index`) weighs the others not of
/// its side: each gets +1F9h = 5 when it has no foe, + 14h in sight
/// (23C72), + 1Eh less a 80h of distance (not below 0); the heaviest
/// (the first of equals) is its foe's index. -1 (none) when even that
/// is under 8 and `b` keeps away (+40h bit 2); 0 when all weigh 0.
pub fn choose_foe(m: &mut Machine, h: &mut impl AiHooks, obj: u32, b: u32, index: u32) -> i32 {
    let mut best: u8 = 0;
    let mut who: i32 = 0;
    let mut i: u32 = 0;
    while (i as i32) < m.r32(CREATURE_COUNT) as i32 {
        let ob = m.r32(BLOCKS + 4 * i);
        if index != i && m.r8(b + 0x229) != m.r8(ob + 0x229) {
            m.w8(ob + 0x1F9, 0);
            if m.r32(ob + 0x70) == 0 {
                m.w8(ob + 0x1F9, m.r8(ob + 0x1F9).wrapping_add(5));
            }
            let other = m.r32(OBJECTS + 4 * i);
            if h.sight(m, obj, other) != 0 {
                m.w8(ob + 0x1F9, m.r8(ob + 0x1F9).wrapping_add(0x14));
            }
            let a = across(m.r32(obj + 7), m.r32(obj + 0xF), m.r32(other + 7), m.r32(other + 0xF));
            let d = with_height(m.r32(obj + 0xB).wrapping_sub(m.r32(other + 0xB)), a) as i32;
            let w = (0x1E - d / 0x80).max(0);
            m.w8(ob + 0x1F9, m.r8(ob + 0x1F9).wrapping_add(w as u8));
            if best < m.r8(ob + 0x1F9) {
                best = m.r8(ob + 0x1F9);
                who = i as i32;
            }
        }
        i += 1;
    }
    if best < 8 && m.r16(b + 0x40) & 2 != 0 {
        -1
    } else if best == 0 {
        0
    } else {
        who
    }
}

/// 2F824: creature `obj` (block `b`) knocked back (+40h bit 20h): the
/// force +6Eh (at most 28h) moves it up to 19h along +6Ch (2257C with
/// flag 1); against something (bit 2) it is hurt by half the force
/// (2E914) and stops, else the force drops by 5 and it stops under 6
/// (+40h loses 20h, +41h gains 8). Still knocked back, +1F8h = 10h.
pub fn knock_back(m: &mut Machine, h: &mut impl AiHooks, obj: u32, b: u32) {
    let surface = m.r8(SURFACE);
    let floor = m.r32(FLOOR);
    if m.r16(b + 0x6E) as i16 > 0x28 {
        m.w16(b + 0x6E, 0x28);
    }
    let force = (m.r16(b + 0x6E) as i16 as i32).min(0x19);
    let (dx, dz) = polar(m, m.r16(b + 0x6C) as i16 as i32 as u32, force as u32);
    let to = [m.r32(obj + 7).wrapping_add(dx), m.r32(obj + 0xB), m.r32(obj + 0xF).wrapping_add(dz)];
    let turn = heads(m, obj);
    m.w8(REPORT, m.r8(REPORT) | 4);
    h.collide(m, obj, &Move { to, turn, table: 0x18_7B44 }, 1);
    m.w8(SURFACE, surface);
    m.w32(FLOOR, floor);
    if m.r16(REPORT) & 2 == 0 {
        m.w16(b + 0x6E, m.r16(b + 0x6E).wrapping_sub(5));
        if (m.r16(b + 0x6E) as i16) < 6 {
            m.w8(b + 0x40, m.r8(b + 0x40) & 0xDF);
            m.w8(b + 0x41, m.r8(b + 0x41) | 8);
        }
    } else {
        m.w8(b + 0x40, m.r8(b + 0x40) & 0xDF);
        m.w8(b + 0x41, m.r8(b + 0x41) | 8);
        h.call(m, 0x2_E914, &[obj, (m.r16(b + 0x6E) as i16 as i32 >> 1) as u32, 0]);
    }
    if m.r16(b + 0x40) & 0x20 != 0 {
        m.w8(b + 0x1F8, 0x10);
    }
}

/// 80CF9: gravity on `obj` (block `b`). The player in the water (its
/// height - 32h above [12DE00]) floats: the splash 56h once ([19627D]),
/// no fall. Otherwise ([19627D] cleared) nothing with +89h bit 8
/// (levitating), none for the player with [1940DB] bit 20h; a flier
/// (+8Ah bit 40h) falls at 3C00h; above the floor + 50h or still rising
/// the fall speeds up by [195AB0] x 18800h / 1000 and the object drops
/// by speed x frame / 1000 / 256; else it stops.
pub fn gravity(m: &mut Machine, h: &mut impl AiHooks, obj: u32, b: u32) {
    let water = m.r32(WATER);
    if water != 10000 && b == m.r32(PLAYER) && (m.r32(obj + 0xB).wrapping_sub(0x32) as i32) > water as i32 {
        if m.r8(0x19_627D) == 0 {
            h.sound(m, 0x56, obj, 100);
        }
        m.w8(0x19_627D, 1);
        m.w32(FALL, 0);
        return;
    }
    m.w8(0x19_627D, 0);
    if m.r8(b + 0x89) & 8 != 0 {
        return;
    }
    if b == m.r32(PLAYER) && m.r8(0x19_40DB) & 0x20 != 0 {
        m.w32(FALL, 0);
        return;
    }
    if m.r8(b + 0x8A) & 0x40 != 0 {
        m.w32(FALL, 0x3C00);
    }
    let above = (m.r32(obj + 0xB).wrapping_sub(0x50) as i32) > m.r32(FLOOR) as i32;
    if !above && (m.r32(FALL) as i32) < 0 {
        m.w32(FALL, 0);
        return;
    }
    let frame = m.r32(FRAME) as i32;
    let fall = (m.r32(FALL) as i32).wrapping_add(frame.wrapping_mul(0x18800) / 1000);
    m.w32(FALL, fall as u32);
    let v = fall.wrapping_mul(frame) / 1000;
    m.w32(obj + 0xB, m.r32(obj + 0xB).wrapping_add((v / 256) as u32));
}

/// 63B47: every creature falling or not on the ground (+40h & 820h, or a
/// fall speed +4Ch) moves by its fall (2257C from its point, down by the
/// fall / 256); on the ground (10h) gravity (80CF9) works on it, else it
/// stops (+41h loses 8). One that stopped from a fall over 5 x 28h x 256
/// takes ((fall / 256 / 28h) - 5)^2 / 3 damage (2E914).
pub fn fall_all(m: &mut Machine, h: &mut impl AiHooks) -> Option<()> {
    let fall0 = m.r32(FALL);
    let surface = m.r8(SURFACE);
    let floor = m.r32(FLOOR);
    note(m, FILE, 0x47B, 0x11, Some(FROM));
    let saved = [m.r32(FROM), m.r32(FROM + 4), m.r32(FROM + 8)];
    let mut i: u32 = 0;
    while (i as i32) < m.r32(CREATURE_COUNT) as i32 {
        let obj = m.r32(CREATURES + 4 * i);
        let b = obj + 0x47;
        if m.r16(b + 0x40) & 0x820 == 0 && m.r32(b + 0x4C) == 0 {
            i += 1;
            continue;
        }
        let was = m.r32(b + 0x4C);
        m.w32(FALL, was);
        memcpy_at(m, FROM, obj + 7, 0xC, FILE, 0x487, 4);
        let to = [m.r32(obj + 7), m.r32(obj + 0xB).wrapping_add(fall_units(m.r32(FALL))), m.r32(obj + 0xF)];
        let turn = heads(m, obj);
        m.w8(REPORT, m.r8(REPORT) & 0xFB);
        h.collide(m, obj, &Move { to, turn, table: 0x18_7B44 }, 0);
        if m.r16(REPORT) & 0x10 != 0 {
            gravity(m, h, obj, b);
        } else {
            m.w32(FALL, 0);
            m.w8(b + 0x41, m.r8(b + 0x41) & 0xF7);
        }
        if m.r32(FALL) == 0 && was != 0 {
            let k = (was as i32 / 256) / 0x28 - 5;
            if k > 0 {
                h.call(m, 0x2_E914, &[obj, (k * k / 3) as u32, 0]);
            }
        }
        m.w32(b + 0x4C, m.r32(FALL));
        if m.faulted() {
            return None;
        }
        i += 1;
    }
    m.w32(FLOOR, floor);
    m.w8(SURFACE, surface);
    m.w32(FALL, fall0);
    mc_call(m, 4, 0x4B1, FILE);
    mc_enter(m, 0x11);
    for (k, v) in saved.into_iter().enumerate() {
        m.w32(FROM + 4 * k as u32, v);
    }
    mc_leave(m);
    Some(())
}

/// 2682B (mplace.c): a thing still settling (+15h bit 10h) is let fall
/// into place (2257C from its point with no turn, [1940D7] |= A0h,
/// [1940DB] bit 8 around it); settled (1) it stops settling.
pub fn settle(m: &mut Machine, h: &mut impl AiHooks, obj: u32) {
    let surface = m.r8(SURFACE);
    let floor = m.r32(FLOOR);
    if m.r16(obj + 0x15) & 0x10 == 0 {
        return;
    }
    m.w8(0x19_40D7, m.r8(0x19_40D7) | 0xA0);
    note(m, MPLACE, 0x1DD, 0x11, Some(obj + 7));
    let to = [m.r32(obj + 7), m.r32(obj + 0xB), m.r32(obj + 0xF)];
    note(m, MPLACE, 0x1DE, 0x13, None);
    m.w8(0x19_40DB, m.r8(0x19_40DB) | 8);
    h.collide(m, obj, &Move { to, turn: [0; 3], table: 0x18_7B6E }, 0);
    m.w8(0x19_40DB, m.r8(0x19_40DB) & 0xF7);
    m.w8(SURFACE, surface);
    m.w32(FLOOR, floor);
    if m.r16(REPORT) & 1 != 0 {
        m.w8(obj + 0x15, m.r8(obj + 0x15) & 0xEF);
    }
}

/// 61E9B: the creatures' frame (when [187CA8] is set and there are
/// any). A lone creature with +87h bit 2 is dropped. Otherwise the
/// player object (facing as the camera) joins the end of the list; the
/// others settle (2682B); each lists its object (19552C) and block
/// (19532C). Each but the player, without a foe or now and then (the
/// BIOS ticks % 200 under 4) or whose foe is of kind 2Ch or 22h, chooses
/// (61CBC): -1 marks it to be dropped, else it and its choice take each
/// other as foes. The player leaves the list, the looking turn moves on
/// ([195CB0] + 1 modulo the count), and each creature (kind 12h) makes
/// its noise (6310D) and is knocked back (2F824, state 10h) or decides
/// (615E0, with a foe) and strikes when bidden (+2D1h bit 0: 733AD).
/// Then all fall (63B47) and the marked one is dropped (8DA91).
pub fn frame(m: &mut Machine, h: &mut impl AiHooks) -> Option<()> {
    let mut drop: i32 = -1;
    if m.r8(AWAKE) == 0 || m.r32(CREATURE_COUNT) == 0 {
        return Some(());
    }
    if m.r32(CREATURE_COUNT) == 1 && m.r16(m.r32(CREATURES) + 0x87) & 2 != 0 {
        delete_tree(m, m.r32(CREATURES))?;
        return Some(());
    }
    let player = m.r32(PLAYER_OBJECT);
    let cam = m.r32(CAMERA);
    m.w16(player + 3, m.r16(cam + 3));
    m.w16(m.r32(PLAYER_OBJECT) + 1, m.r16(m.r32(CAMERA) + 1));
    let n = m.r32(CREATURE_COUNT);
    m.w32(CREATURE_COUNT, n.wrapping_add(1));
    m.w32(CREATURES.wrapping_add(4 * n), m.r32(PLAYER_OBJECT));
    let mut i: u32 = 0;
    while (i as i32) < m.r32(CREATURE_COUNT) as i32 {
        if m.r32(CREATURE_COUNT).wrapping_sub(1) != i {
            let c = m.r32(CREATURES + 4 * i);
            settle(m, h, c);
        }
        let c = m.r32(CREATURES + 4 * i);
        m.w32(OBJECTS + 4 * i, c);
        m.w32(BLOCKS + 4 * i, c.wrapping_add(0x47));
        if m.faulted() {
            return None;
        }
        i += 1;
    }
    let mut i: u32 = 0;
    while (i as i32) < m.r32(CREATURE_COUNT) as i32 - 1 {
        let b = m.r32(BLOCKS + 4 * i);
        let foe = m.r32(b + 0x70);
        let look = foe == 0 || m.r32(0x46C) % 200 < 4 || m.r8(foe) == 0x2C || m.r8(foe) == 0x22;
        if look {
            let o = m.r32(OBJECTS + 4 * i);
            let k = choose_foe(m, h, o, b, i);
            if k == -1 {
                drop = i as i32;
            } else {
                let k = k as u32;
                m.w32(m.r32(BLOCKS + 4 * i) + 0x70, m.r32(OBJECTS.wrapping_add(4 * k)));
                m.w32(m.r32(BLOCKS.wrapping_add(4 * k)) + 0x70, m.r32(OBJECTS + 4 * i));
            }
        }
        if m.faulted() {
            return None;
        }
        i += 1;
    }
    m.w32(CREATURE_COUNT, m.r32(CREATURE_COUNT).wrapping_sub(1));
    let next = rem0(m.r32(LOOKING).wrapping_add(1) as i32, m.r32(CREATURE_COUNT) as i32);
    m.w32(LOOKING, next as u32);
    let mut i: u32 = 0;
    while (i as i32) < m.r32(CREATURE_COUNT) as i32 {
        let o = m.r32(OBJECTS + 4 * i);
        if m.r8(o) == 0x12 {
            let b = m.r32(BLOCKS + 4 * i);
            noise(m, h, o, b);
            let b = m.r32(BLOCKS + 4 * i);
            if m.r16(b + 0x40) & 0x20 != 0 {
                let o = m.r32(OBJECTS + 4 * i);
                knock_back(m, h, o, b);
                let o = m.r32(OBJECTS + 4 * i);
                act(m, h, o, 0x10);
            } else {
                if m.r32(b + 0x70) != 0 {
                    let o = m.r32(OBJECTS + 4 * i);
                    decide(m, h, b, o, m.r32(b + 0x70), i)?;
                }
                let p = m.r32(OBJECTS + 4 * i) + 0x2C1;
                if m.r16(p + 0x10) & 1 != 0 {
                    m.w8(p + 0x10, m.r8(p + 0x10) & 0xFE);
                    h.call(m, 0x7_33AD, &[m.r32(CREATURES + 4 * i)]);
                }
            }
        }
        if m.faulted() {
            return None;
        }
        i += 1;
    }
    fall_all(m, h)?;
    if drop != -1 {
        delete_tree(m, m.r32(OBJECTS.wrapping_add(4 * drop as u32)))?;
    }
    Some(())
}
