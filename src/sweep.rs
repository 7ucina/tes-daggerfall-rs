//! support.c's sweep of the objects about the player, once a frame
//! (7DC28), with what it does to each object (7D819) and the placing it
//! leads to in mplace.c, objlib.c and maplogic.c.
//!
//! 7DC28 clears the frame's lists - the creatures (190504, [195B14]),
//! the doors (199670, [1996F4]), the nearest thing for the compass
//! ([195A7C], [195B84] its distance), the nearest flat of the 0D2h file
//! ([1A3F1C], [1A3F18]), the hit queue and the deletion queue - and
//! walks: in a dungeon ([1789FA] 3) the four map cells about the camera
//! and the one beside them on each side it leans to (7E815); elsewhere
//! the 3 x 3 town cells about it (7EB0B) when it stands in the open (its
//! parent of kind 1), else its parent's children (8E357). Then each
//! top-level object under the world (but kind 26h; in a dungeon kind
//! 2Fh) with its open children (8E4A8). The cell walks go through the
//! walker in [195CD0] (8E357, or 8E4A8 for the town cells). Last the hit
//! queue is cast (7D7BA) and the queued deletions done (7D723).
//!
//! 7D819, by kind:
//! - 2 (an item): the compass's nearest (7DB77) in mode 0 of the
//!   player's +221h, when [1940D6] bit 10h is on, of items not lying
//!   inside the player.
//! - 9 (a spell) in flight (+15h bit 2000h): a frame of its flight
//!   (5C448); when that ends it the spell is queued for deletion.
//! - 12h (a creature): listed; out of reach (2586B) it turns back into
//!   its marker and leaves the list, else it is the compass's nearest in
//!   mode 1 by its +17h word (7DBDC).
//! - 21h (a flat): the compass's nearest in mode 2 of files 0D8h and
//!   6600h; of file 0D2h with a frame in the table at 187B3C, the
//!   nearest such flat (with the height).
//! - 22h (a marker), by its +1Bh word & 1Fh: 0Fh and 10h place a
//!   creature (2599F, seeding its +19h word first if 0); 13h a flat
//!   (85992); 14h a picture drawn by the marker's own seed (8591A).
//! - 35h (a door): listed.
//!
//! The line to the 3D world: 2455D (colstuff: the floor under an object,
//! a walk of the world with XnGine's collision visitor 21D97) and 2257C
//! (colstuff: moving with collisions) are hooks; so are 78566 (creature
//! creation, ported in creature.rs with hooks of its own) and 5C448 (a
//! missile's frame, missile.rs), reached by address. Everything else -
//! the lists, the distances (XnGine's C7FD9/C7FF4 arithmetic), the reach
//! tests, the markers turned into creatures or flats and back, the
//! pictures drawn - is here.
//!
//! Kept bugs: 2599F returns early (a fish kind out of the water) with the
//! random seed still its marker's; with [1789FA] neither 2 nor 3 a
//! flat's marker reads its picture from address 18h; 86093 draws until a
//! range holds the roll (forever with none: the port gives up as a hang).

use crate::ai::{Move, note};
use crate::attack::{across, with_height};
use crate::character::{add_skill_uses, memchr};
use crate::keep;
use crate::machine::Machine;
use crate::missile::{self, MissileHooks};
use crate::money::queue_delete;
use crate::object::{pre_order, pre_order_open};
use crate::qinit::building_record;
use crate::random::{div0, rand, range, srand};

pub const CAMERA: u32 = 0x19_5AA4;
pub const WORLD: u32 = 0x19_5AC4;
const PLAYER: u32 = 0x19_5BE0;
const PLAYER_OBJECT: u32 = 0x19_5AA0;
/// The area kind: 1 outdoors, 2 a building, 3 a dungeon.
const AREA: u32 = 0x17_89FA;
const FLAGS: u32 = 0x19_40D6;
/// The compass's nearest thing and its distance.
pub const NEAREST: u32 = 0x19_5A7C;
pub const NEAREST_AT: u32 = 0x19_5B84;
/// The creatures listed this frame.
pub const CREATURES: u32 = 0x19_0504;
pub const CREATURE_COUNT: u32 = 0x19_5B14;
/// The doors listed this frame.
pub const DOORS: u32 = 0x19_9670;
pub const DOOR_COUNT: u32 = 0x19_96F4;
/// The nearest flat of file 0D2h and its distance.
pub const FLAT: u32 = 0x1A_3F1C;
pub const FLAT_AT: u32 = 0x1A_3F18;
/// The building record the camera stands in (in a building).
pub const BUILDING: u32 = 0x19_5A9C;
/// The walker the cell walks use (8E357 or 8E4A8).
pub const WALKER: u32 = 0x19_5CD0;
/// The town's map cells (32 to a row) and the area's width/height.
pub const CELLS: u32 = 0x19_40E4;
pub const AREA_SIZE: u32 = 0x19_5BDC;
/// A dungeon's map offsets.
pub const DUNGEON_X: u32 = 0x19_5CE0;
pub const DUNGEON_Z: u32 = 0x19_5CE4;
/// Frames since the area was entered.
const FRAMES: u32 = 0x19_59AC;
const WATER: u32 = 0x12_DE00;
const SURFACE: u32 = 0x19_6277;
const FLOOR: u32 = 0x19_5C74;
const REPORT: u32 = 0x19_6D64;
const KINDS: u32 = 0x18_487E;
const MPLACE: u32 = 0x17_0788;
/// The deletion queue's count (7D6EA/7D723).
const DEFERRED_COUNT: u32 = 0x19_5D68;
const PRE_ORDER: u32 = 0x8_E357;
const PRE_ORDER_OPEN: u32 = 0x8_E4A8;
const VISIT: u32 = 0x7_D819;
/// 2455D's "no floor".
const NO_FLOOR: u32 = 100_000;
/// 86093's draws before the port calls it a hang (the original draws on).
const DRAWS: u32 = 100_000;

/// What the sweep reaches outside its rules.
pub trait SweepHooks {
    /// The callees reached by address: 2455D(obj) the floor under an
    /// object (100000: none), 78566(obj, kind) creating a creature,
    /// 5C448(spell, 0) a missile's frame (nonzero: over), 5ABE6(spell,
    /// target, 0) a queued hit cast.
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
    /// 2257C(obj, 0, &to, 0): move `obj` with collisions; it reports in
    /// [196D64] (bit 0: settled), [195C74] and [196277].
    fn collide(&mut self, m: &mut Machine, obj: u32, to: &Move);
    /// 78566(obj, kind): make the creature; None stops the sweep (the
    /// creature's fatal box or fault). By default `call`.
    fn create(&mut self, m: &mut Machine, obj: u32, kind: u32) -> Option<()> {
        self.call(m, 0x7_8566, &[obj, kind]);
        Some(())
    }
}

/// The hit queue's caster on a `SweepHooks`.
struct Hits<'a, H: SweepHooks>(&'a mut H);

impl<H: SweepHooks> MissileHooks for Hits<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.call(m, addr, args)
    }
}

fn pos(m: &Machine, o: u32) -> (u32, u32, u32) {
    (m.r32(o + 7), m.r32(o + 0xB), m.r32(o + 0xF))
}

/// 7DB77: `o` becomes the compass's nearest when nearer across than the
/// nearest so far and than 800h.
pub fn nearest(m: &mut Machine, o: u32) {
    let c = m.r32(CAMERA);
    let (cx, _, cz) = pos(m, c);
    let (x, _, z) = pos(m, o);
    let d = across(cx, cz, x, z) as i32;
    if d < m.r32(NEAREST_AT) as i32 && d < 0x800 {
        m.w32(NEAREST, o);
        m.w32(NEAREST_AT, d as u32);
    }
}

/// 7DBDC: the same for a creature at distance `d` (also kept in its +17h
/// word).
pub fn nearest_at(m: &mut Machine, o: u32, d: u32) {
    m.w16(o + 0x17, d as u16);
    if (d as i32) < m.r32(NEAREST_AT) as i32 && (d as i32) < 0x800 {
        m.w32(NEAREST, o);
        m.w32(NEAREST_AT, d);
    }
}

/// 26081: `o` is within reach of the camera: outdoors ([1789FA] 1) under
/// 1000h across; else by the height `dy` and the distance across `d`
/// against limits by its +17h word - loosely (`exact` 0: under 4, 180h
/// and 400h, else 300h each) or exactly (`exact` 1, by the word 0..6).
pub fn reach(m: &mut Machine, o: u32, exact: bool) -> bool {
    let c = m.r32(CAMERA);
    let dy = m.r32(o + 0xB).wrapping_sub(m.r32(c + 0xB)) as i32;
    let ady = dy.wrapping_abs();
    let (x, _, z) = pos(m, o);
    let (cx, _, cz) = pos(m, c);
    let d = across(x, z, cx, cz) as i32;
    if m.r8(AREA) == 1 && d < 0x1000 {
        return true;
    }
    let w = m.r16(o + 0x17);
    if !exact {
        return if w < 4 { ady <= 0x180 && d <= 0x400 } else { ady <= 0x300 && d <= 0x300 };
    }
    match w {
        0 => ady <= 0x80 && d <= 0x400,
        1 => ady <= 0x80 && d <= 0x180,
        2 => ady <= 0x80 && d <= 0x280,
        3 => ady <= 0x180 && d <= 0x300,
        4 => (-0x300..=0x80).contains(&dy) && d <= 0x300,
        5 => (-0x80..=0x300).contains(&dy) && d <= 0x300,
        6 => ady <= 0x100 && d <= 0x300,
        _ => false,
    }
}

/// 2586B: a creature `o` out of reach (26081 loosely) goes: one of kind
/// 92h is queued for deletion; any other turns back into its marker
/// (kind 22h, file 6390h - 638Fh with its +87h bit 40h - its kind in
/// +13h, its seed from +26Ch in +19h, no foe) with its children queued
/// for deletion, but those still in a container (+26h) and a kind-2
/// thing of group 12h kind 3. 1 when it went.
pub fn unplace(m: &mut Machine, o: u32) -> u32 {
    if reach(m, o, false) {
        return 0;
    }
    let b = o + 0x47;
    if m.r8(b + 0x1FA) == 0x92 {
        queue_delete(m, o);
        return 1;
    }
    m.w8(o, 0x22);
    m.w16(o + 0x1B, if m.r16(b + 0x40) & 0x40 != 0 { 0x638F } else { 0x6390 });
    m.w16(o + 0x13, m.r8(b + 0x1FA) as u16);
    m.w16(o + 0x19, m.r16(b + 0x225));
    m.w32(b + 0x70, 0);
    let mut c = m.r32(o + 0x3F);
    while c != 0 && !m.faulted() {
        let cb = c + 0x47;
        let keep_it = m.r8(c + 0x26) != 0 || (m.r8(c) == 2 && m.r16(cb + 0x22) == 0x12 && m.r16(cb + 0x20) == 3);
        if !keep_it {
            queue_delete(m, c);
        }
        c = m.r32(c + 0x37);
    }
    1
}

/// 8B29A: the value (+9Dh + i) of the first effect (group, kind) =
/// (`group`, `kind`) among the spells (kind 9) under `o`; 0 if none.
pub fn effect_value(m: &Machine, o: u32, group: u8, kind: u8) -> u32 {
    let mut s = m.r32(o + 0x3F);
    while s != 0 {
        if m.r8(s) == 9 {
            let b = s + 0x47;
            for i in 0..3 {
                if m.r8(b + 2 * i) == group && m.r8(b + 2 * i + 1) == kind {
                    return m.r8(b + 0x56 + i) as u32;
                }
            }
        }
        s = m.r32(s + 0x37);
    }
    0
}

/// 79913: a new creature notices the player (+88h bit 80h) when a roll
/// 1..200 is at most the chance: 10 (-25 with [1940D6] bit 40h) plus,
/// for a kind under 2Bh, the skill the table at 187A62 names (counted as
/// used, 3D01C), the player's effect (2Ch, FFh) and a fifth of its +2Ah;
/// for a class, a tenth of +A3h and a fifth of +2Ah.
pub fn notice(m: &mut Machine, o: u32) -> Option<()> {
    let p = m.r32(PLAYER);
    let mut chance: i32 = if m.r8(FLAGS) & 0x40 != 0 { -0x19 } else { 10 };
    let kind = m.r8(o + 0x8A) as u32;
    if kind >= 0x2B {
        let a = div0(m.r16(p + 0x2A) as i16 as i32, 5);
        let b = div0(m.r16(p + 0xA3) as i16 as i32, 10);
        chance = chance.wrapping_add(b.wrapping_add(a));
    } else {
        let skill = m.r8(0x18_7A62 + kind) as u32;
        if skill != 0 {
            let v = m.r16(skill.wrapping_mul(6).wrapping_add(p).wrapping_add(0x9D)) as i16 as i32;
            chance = chance.wrapping_add(v);
            add_skill_uses(m, skill as i32, 1);
        }
        chance = chance.wrapping_add(effect_value(m, m.r32(PLAYER_OBJECT), 0x2C, 0xFF) as i32);
        chance = chance.wrapping_add(div0(m.r16(m.r32(PLAYER) + 0x2A) as i16 as i32, 5));
    }
    if range(m, 1, 200)? <= chance {
        m.w8(o + 0x88, m.r8(o + 0x88) | 0x80);
    }
    Some(())
}

/// 2599F: a creature's marker `o` in reach (26081 exactly), not already
/// placed (+15h bit 200h) and with the area entered 5 frames ago, makes
/// its creature, drawn by the marker's seed (+19h; the seed restored to
/// rand()'s draw after): a 0Fh-file marker sets +87h bit 40h, others put
/// their +23h byte in [196293]. A creature kind (+13h, not a class) that
/// swims needs water above it (not 10000, and its top 14h over the
/// marker): else none (the seed is left the marker's). Placed: kind 12h,
/// +15h bit 0, made (78566), 5 higher, seed in +225h, no foe, maybe it
/// notices (79913); then let fall into place (2257C from its point, no
/// turn, [1940D7] |= A0h, [1940DB] bit 8 around it), the surface and the
/// floor kept, and still settling (+15h bit 10h) unless it settled. 1
/// when made.
pub fn place_creature(m: &mut Machine, h: &mut impl SweepHooks, o: u32) -> Option<u32> {
    let surface = m.r8(SURFACE);
    let floor = m.r32(FLOOR);
    if m.r16(o + 0x15) & 0x200 != 0 || !reach(m, o, true) || (m.r32(FRAMES) as i32) < 5 {
        return Some(0);
    }
    let seed = rand(m);
    srand(m, m.r16(o + 0x19) as u32);
    let b = o + 0x47;
    if (m.r16(o + 0x1B) & 0x1F).wrapping_sub(2) == 0xD {
        m.w8(b + 0x40, m.r8(b + 0x40) | 0x40);
    } else {
        m.w8(0x19_6293, m.r8(o + 0x23));
    }
    let kind = m.r16(o + 0x13) as u32;
    if kind & 0x80 == 0 && m.r16(KINDS.wrapping_add(kind * 0x1D)) & 0x40 != 0 {
        let water = m.r32(WATER);
        if water == 10000 || (water.wrapping_sub(0x14) as i32) > m.r32(o + 0xB) as i32 {
            return Some(0);
        }
    }
    m.w8(o, 0x12);
    m.w8(o + 0x15, m.r8(o + 0x15) | 1);
    h.create(m, o, kind)?;
    m.w32(o + 0xB, m.r32(o + 0xB).wrapping_sub(5));
    m.w8(b + 0x229, 1);
    m.w16(b + 0x225, m.r16(o + 0x19));
    m.w32(b + 0x70, 0);
    notice(m, o)?;
    m.w8(0x19_6293, 0);
    m.w8(0x19_40D7, m.r8(0x19_40D7) | 0x20);
    m.w8(0x19_40D7, m.r8(0x19_40D7) | 0x80);
    note(m, MPLACE, 0x77, 0x11, Some(o + 7));
    let (x, y, z) = pos(m, o);
    note(m, MPLACE, 0x78, 0x13, None);
    m.w8(0x19_40DB, m.r8(0x19_40DB) | 8);
    h.collide(m, o, &Move { to: [x, y, z], turn: [0; 3], table: 0x18_7B6E });
    m.w8(0x19_40DB, m.r8(0x19_40DB) & 0xF7);
    m.w8(SURFACE, surface);
    m.w32(FLOOR, floor);
    srand(m, seed);
    if m.r16(REPORT) & 1 == 0 {
        m.w8(o + 0x15, m.r8(o + 0x15) | 0x10);
    }
    Some(1)
}

/// 85992: a flat's marker `o` set on the floor (2455D) becomes its flat
/// (kind 21h): in a dungeon a picture of file 6Ch drawn from the 20 at
/// 187DAC (+19h 1); elsewhere the picture the table at 187DC0 gives the
/// building `building`'s kind (+18h).
pub fn place_flat(m: &mut Machine, h: &mut impl SweepHooks, o: u32, building: u32) {
    let y = h.call(m, 0x2_455D, &[o]);
    if y != NO_FLOOR {
        m.w32(o + 0xB, y);
    }
    m.w8(o, 0x21);
    if m.r8(AREA) != 3 {
        let k = m.r8(building.wrapping_add(0x18)) as u32;
        m.w16(o + 0x1B, m.r16(0x18_7DC0 + 2 * k));
    } else {
        let r = rand(m) % 0x14;
        m.w16(o + 0x1B, 0x6C00 | m.r8(0x18_7DAC + r) as u16);
        m.w16(o + 0x19, 1);
    }
}

/// 86093: a picture from the table at `t`: a roll 0..+2h until one of the
/// (low, high) ranges from +4h (to the first 0, 0; at most six) holds
/// it; the file (+0h) << 7 plus the roll. None where the original draws
/// on forever.
pub fn draw_picture(m: &mut Machine, t: u32) -> Option<u32> {
    for _ in 0..DRAWS {
        let roll = range(m, 0, m.r16(t + 2) as i16 as i32)?;
        let mut i = 2;
        while i < 0xE {
            let (lo, hi) = (m.r16(t + 2 * i), m.r16(t + 2 * i + 2));
            if lo == 0 && hi == 0 {
                break;
            }
            if lo as i16 as i32 <= roll && roll <= hi as i16 as i32 {
                return Some((m.r16(t) as u32).wrapping_shl(7).wrapping_add(roll as u32));
            }
            i += 2;
        }
        if m.faulted() {
            return None;
        }
    }
    // the original draws forever: a hang
    m.r8(crate::machine::MEM_TOP);
    None
}

/// 8591A: a picture marker `o` set on the floor (2455D) and drawn by its
/// own seed (+1Fh; the seed restored to rand()'s draw after): in a
/// dungeon from the table at 187EC8, elsewhere from one of the eight at
/// 187DE8 (86041). The building record's kind is read but not used.
pub fn place_picture(m: &mut Machine, h: &mut impl SweepHooks, o: u32) -> Option<()> {
    let seed = rand(m);
    srand(m, m.r32(o + 0x1F) & 0xFFFF);
    let y = h.call(m, 0x2_455D, &[o]);
    if y != NO_FLOOR {
        m.w32(o + 0xB, y);
    }
    m.r8(m.r32(BUILDING).wrapping_add(0x18));
    let t = if m.r8(AREA) == 3 { 0x18_7EC8 } else { 0x18_7DE8 + (range(m, 0, 7)? as u32).wrapping_mul(0x1C) };
    let v = draw_picture(m, t)?;
    m.w16(o + 0x1B, v as u16);
    srand(m, seed);
    Some(())
}

/// 7D819: what the sweep does to object `o` (see the module doc).
pub fn visit(m: &mut Machine, h: &mut impl SweepHooks, o: u32) -> Option<()> {
    let p = m.r32(PLAYER);
    let compass = |m: &Machine, mode: u8| m.r8(FLAGS) & 0x10 != 0 && m.r8(p + 0x221) == mode;
    match m.r8(o) {
        2 => {
            if compass(m, 0) && m.r16(o + 0x8A) != 0xFFFF && m.r32(m.r32(o + 0x43) + 0x43) != m.r32(PLAYER_OBJECT) {
                nearest(m, o);
            }
        }
        9 => {
            if m.r16(o + 0x15) & 0x2000 != 0 && h.call(m, 0x5_C448, &[o, 0]) != 0 {
                queue_delete(m, o);
            }
        }
        0x12 => {
            let n = m.r32(CREATURE_COUNT);
            m.w32(CREATURE_COUNT, n.wrapping_add(1));
            m.w32(CREATURES.wrapping_add(n.wrapping_mul(4)), o);
            if unplace(m, o) != 0 {
                m.w32(CREATURE_COUNT, m.r32(CREATURE_COUNT).wrapping_sub(1));
            } else if compass(m, 1) {
                let d = m.r16(o + 0x17) as u32;
                nearest_at(m, o, d);
            }
        }
        0x21 => {
            let w = m.r16(o + 0x1B);
            if compass(m, 2) && (w >> 7 == 0xD8 || w == 0x6600) {
                nearest(m, o);
            }
            let w = m.r16(o + 0x1B);
            if w >> 7 == 0xD2 && memchr(m, 0x18_7B3C, (w & 0x7F) as u8, 8) != 0 {
                let c = m.r32(CAMERA);
                let (cx, cy, cz) = pos(m, c);
                let (x, y, z) = pos(m, o);
                let d = with_height(cy.wrapping_sub(y), across(cx, cz, x, z)) as i32;
                if d < m.r32(FLAT_AT) as i32 {
                    m.w32(FLAT_AT, d as u32);
                    m.w32(FLAT, o);
                }
            }
        }
        0x22 => {
            let u = ((m.r16(o + 0x1B) & 0x1F) as u32).wrapping_sub(2);
            if u == 0xD || u == 0xE {
                if m.r16(o + 0x19) == 0 {
                    let r = rand(m);
                    m.w16(o + 0x19, r as u16);
                }
                place_creature(m, h, o)?;
            } else if u == 0x11 {
                let b = if m.r8(AREA) == 2 { building_record(m, m.r32(m.r32(CAMERA) + 0x43)) } else { 0 };
                place_flat(m, h, o, b);
            } else if u == 0x12 {
                if m.r8(AREA) == 3 {
                    place_picture(m, h, o)?;
                } else if m.r8(AREA) == 2 {
                    let k = m.r8(m.r32(BUILDING) + 0x18);
                    if (0x11..=0x14).contains(&k) {
                        place_picture(m, h, o)?;
                    }
                }
            }
        }
        0x35 => {
            let n = m.r32(DOOR_COUNT);
            m.w32(DOOR_COUNT, n.wrapping_add(1));
            m.w32(DOORS.wrapping_add(n.wrapping_mul(4)), o);
        }
        _ => {}
    }
    Some(())
}

/// The objects from `first` and their siblings (with their children) by
/// `walker` (8E357 or 8E4A8), each visited (7D819).
fn walk(m: &mut Machine, h: &mut impl SweepHooks, walker: u32, first: u32) {
    let mut f = |m: &mut Machine, o: u32| {
        visit(m, h, o);
        0
    };
    match walker {
        PRE_ORDER => pre_order(m, first, &mut f),
        PRE_ORDER_OPEN => pre_order_open(m, first, &mut f),
        a => {
            h.call(m, a, &[first, VISIT]);
        }
    }
}

/// A cell's objects by the walker in [195CD0].
fn cell(m: &mut Machine, h: &mut impl SweepHooks, at: u32) {
    let w = m.r32(WALKER);
    let first = m.r32(m.r32(at) + 0x3F);
    walk(m, h, w, first);
}

fn cell_at(i: u32) -> u32 {
    CELLS.wrapping_add(i.wrapping_mul(4))
}

/// 7EB0B: the town cells (4096 a side, from the world's corner) within
/// one of `o`'s, those on the map ([195BDC] +20h by +21h) and holding a
/// block. Nothing when the world has no map (+1Bh FFFFh).
pub fn town_cells(m: &mut Machine, h: &mut impl SweepHooks, o: u32) {
    town_cells_by(m, o, &mut |m, at| cell(m, h, at));
}

/// 7EB0B's walk with each cell slot `at` given to `f` (the walk through
/// [195CD0] the cell does is the caller's: the sweep's 7D819, the pick's
/// 8E55F search).
pub fn town_cells_by(m: &mut Machine, o: u32, f: &mut dyn FnMut(&mut Machine, u32)) {
    let w = m.r32(WORLD);
    if m.r16(w + 0x1B) == 0xFFFF {
        return;
    }
    let x = (m.r32(o + 7).wrapping_sub(m.r32(w + 7)) as i32 / 0x1000).wrapping_sub(1);
    let z = (m.r32(o + 0xF).wrapping_sub(m.r32(w + 0xF)) as i32 / 0x1000).wrapping_sub(1);
    let mut i = x;
    while x.wrapping_add(3) > i {
        let mut j = z;
        while z.wrapping_add(3) > j {
            let area = m.r32(AREA_SIZE);
            if i >= 0 && (m.r8(area + 0x20) as i32) > i && j >= 0 && (m.r8(area + 0x21) as i32) > j {
                let at = cell_at(((j as u32) << 5).wrapping_add(i as u32));
                if m.r32(at) != 0 {
                    f(m, at);
                }
            }
            j = j.wrapping_add(1);
        }
        i = i.wrapping_add(1);
    }
}

/// 7E815: a dungeon's cells (1024 a side, from the world's corner and
/// [195CE0]/[195CE4]): the 2 x 2 square holding `o`'s, then the two
/// beside it on the sides `o` leans to in its cell.
pub fn dungeon_cells(m: &mut Machine, h: &mut impl SweepHooks, o: u32) {
    dungeon_cells_by(m, o, &mut |m, at| cell(m, h, at));
}

/// 7E815's walk with each cell slot `at` given to `f` (see
/// `town_cells_by`).
pub fn dungeon_cells_by(m: &mut Machine, o: u32, f: &mut dyn FnMut(&mut Machine, u32)) {
    let w = m.r32(WORLD);
    let x = m.r32(o + 7).wrapping_sub(m.r32(w + 7)).wrapping_add(m.r32(DUNGEON_X)) as i32 / 0x400;
    let z = m.r32(o + 0xF).wrapping_sub(m.r32(w + 0xF)).wrapping_add(m.r32(DUNGEON_Z)) as i32 / 0x400;
    let (x, z) = (x as u32, z as u32);
    let idx = x.wrapping_add(z << 5);
    let base = ((z & !1) << 5).wrapping_add(x & !1);
    for k in [0, 1, 0x20, 0x21] {
        let at = cell_at(base.wrapping_add(k));
        if m.r32(at) != 0 {
            f(m, at);
        }
    }
    let i = idx as i32;
    let (a, b) = match (x & 1) + (z & 1) * 2 {
        0 => ((idx != 0, -1), (i > 0x1F, -0x20)),
        1 => ((idx & 0x1F < 0x1F, 1), (i > 0x1F, -0x20)),
        2 => ((idx & 0x1F != 0, -1), (i < 0x3E0, 0x20)),
        _ => ((idx & 0x1F < 0x1F, 1), (i < 0x3E0, 0x20)),
    };
    for (ok, k) in [a, b] {
        let at = cell_at(idx.wrapping_add(k as u32));
        if ok && m.r32(at) != 0 {
            f(m, at);
        }
    }
}

/// 7DC28: the sweep (see the module doc). None where the original
/// faults.
pub fn sweep(m: &mut Machine, h: &mut impl SweepHooks) -> Option<()> {
    m.guard(|m| sweep_(m, h))?
}

fn sweep_(m: &mut Machine, h: &mut impl SweepHooks) -> Option<()> {
    m.w32(FLAT, 0);
    m.w32(FLAT_AT, 0x800);
    if m.r8(AREA) == 2 {
        let b = building_record(m, m.r32(CAMERA));
        m.w32(BUILDING, b);
    }
    m.w32(DEFERRED_COUNT, 0);
    m.w32(missile::HIT_COUNT, 0);
    m.w32(NEAREST_AT, 100_000);
    m.w32(CREATURE_COUNT, 0);
    m.w32(DOOR_COUNT, 0);
    m.w32(NEAREST, 0);
    m.w32(WALKER, PRE_ORDER);
    let cam = m.r32(CAMERA);
    let (skip, open_always) = if m.r8(AREA) < 3 {
        let parent = m.r32(cam + 0x43);
        if m.r8(parent) == 1 {
            m.w32(WALKER, PRE_ORDER_OPEN);
            town_cells(m, h, cam);
        } else {
            let first = m.r32(m.r32(cam + 0x43) + 0x3F);
            walk(m, h, PRE_ORDER, first);
        }
        (0x26, false)
    } else {
        dungeon_cells(m, h, cam);
        (0x2F, true)
    };
    let mut c = m.r32(m.r32(WORLD) + 0x3F);
    while c != 0 && !m.faulted() {
        let next = m.r32(c + 0x37);
        if m.r8(c) != skip {
            let child = m.r32(c + 0x3F);
            if open_always || child != 0 {
                walk(m, h, PRE_ORDER_OPEN, child);
            }
            visit(m, h, c)?;
        }
        c = next;
    }
    if m.faulted() {
        return None;
    }
    m.w32(WALKER, PRE_ORDER_OPEN);
    missile::cast_queued(m, &mut Hits(h))?;
    keep::deferred(m)
}
