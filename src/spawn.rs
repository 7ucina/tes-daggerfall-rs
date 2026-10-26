//! The random encounters of passing time (tamriel.c): the per-minute roll
//! 26565 and its two spawns, 266C7 (a creature placed by 77960) and
//! 2675D (a creature 400h in front of the camera, on the ground). The
//! creature itself is 25BDD's (encounter.rs).

use crate::creature::create;
use crate::encounter::{self, AREA, CAMERA};
use crate::enter::WORLD;
use crate::guards::GuardHooks;
use crate::machine::Machine;
use crate::object::{create_child, delete_tree, new_id};
use crate::random::{rand, range, rem0};

/// Nonzero: no encounters (the roll returns at once).
pub const NO_ENCOUNTERS: u32 = 0x19_62A0;
/// Nonzero: the minutes' rolls are skipped (only a roll that is `now` runs).
pub const NO_ROLLS: u32 = 0x19_6294;
/// The reason time passes (10h: resting).
pub const REASON: u32 = 0x19_6274;
/// Set when an encounter was spawned.
pub const SPAWNED: u32 = 0x19_6299;
/// A dungeon rest's six creatures (a byte each).
pub const DUNGEON_KINDS: u32 = 0x19_51ED;

pub trait SpawnHooks: GuardHooks {
    /// 77960(creature, 180h, 300h): place the creature; 0 when there is
    /// no room.
    fn place_near(&mut self, m: &mut Machine, creature: u32) -> u32;
}

/// The world's new kind-12h creature of `kind` (8DCE3 under the world,
/// 293h bytes, +15h bit 0, a fresh id of the world's kind, 78566, +270h
/// set) - the start both spawns share.
fn made(m: &mut Machine, h: &mut impl SpawnHooks, kind: u32) -> Option<u32> {
    let g = create_child(m, m.r32(WORLD), 0, 0x293)?;
    m.w8(g, 0x12);
    m.w8(g + 0x15, m.r8(g + 0x15) | 1);
    let id = new_id(m, m.r32(m.r32(WORLD) + 0x1F) >> 16);
    m.w32(g + 0x1F, id);
    create(m, h, g, kind, 0)?;
    m.w8(g + 0x270, 1);
    Some(g)
}

/// 266C7(kind): a creature of `kind` (none for FFFFFFFFh) placed by
/// 77960(180h, 300h) - deleted again when there is no room, else
/// [196299] set.
pub fn spawn_placed(m: &mut Machine, h: &mut impl SpawnHooks, kind: u32) -> Option<()> {
    if kind == 0xFFFF_FFFF {
        return Some(());
    }
    let g = made(m, h, kind)?;
    if h.place_near(m, g) == 0 {
        delete_tree(m, g)?;
    } else {
        m.w8(SPAWNED, 1);
    }
    Some(())
}

/// 2675D(kind): a creature of `kind` (none for FFFFFFFFh) 400h out from
/// the camera at its heading (CE6E2), on the ground there (14B45B);
/// [196299] set.
pub fn spawn_ahead(m: &mut Machine, h: &mut impl SpawnHooks, kind: u32) -> Option<()> {
    if kind == 0xFFFF_FFFF {
        return Some(());
    }
    let g = made(m, h, kind)?;
    let cam = m.r32(CAMERA);
    let angle = m.r16(cam + 3) as i16 as i32 as u32;
    h.polar(m, angle, 0x400, g + 7, g + 0xF);
    let cam = m.r32(CAMERA);
    m.w32(g + 7, m.r32(g + 7).wrapping_add(m.r32(cam + 7)));
    let cam = m.r32(CAMERA);
    m.w32(g + 0xF, m.r32(g + 0xF).wrapping_add(m.r32(cam + 0xF)));
    let y = h.ground(m, m.r32(g + 7), m.r32(g + 0xF));
    m.w32(g + 0xB, y);
    m.w8(SPAWNED, 1);
    Some(())
}

/// The night's minutes of a day (the encounters' hours): before 6:00 or
/// after 18:00.
fn night(t: u32) -> bool {
    !(0x168..=0x438).contains(&t)
}

/// 26565(t, now): minute `t`'s encounter roll - unless encounters are off
/// ([1962A0]); a roll that isn't `now` runs only on the twelfth minutes
/// and not with [196294] set. Outdoors (area 1): inside the town's area
/// (8661C) only at night, 1 in 24 (always when `now`), a creature placed
/// by 77960; outside it 1 in 24 at night, 1 in 36 by day (always when
/// `now`), a creature 400h ahead. In a dungeon (area 3), only resting
/// ([196274] 10h), 1 in 36: one of the dungeon's six resting creatures.
pub fn roll(m: &mut Machine, h: &mut impl SpawnHooks, t: u32, now: u32) -> Option<()> {
    if m.r8(NO_ENCOUNTERS) != 0 {
        return Some(());
    }
    if now == 0 && (m.r8(NO_ROLLS) != 0 || t % 12 != 0) {
        return Some(());
    }
    match m.r8(AREA) {
        1 => {
            let t = t % 0x5A0;
            let cam = m.r32(CAMERA);
            let (x, z) = (m.r32(cam + 7), m.r32(cam + 0xF));
            if crate::arrive::in_area(m, x, z) {
                if now == 0 && !night(t) {
                    return Some(());
                }
                if now == 0 && range(m, 0, 0x17)? != 0 {
                    return Some(());
                }
                let kind = encounter::creature(m, 0)?;
                spawn_placed(m, h, kind)
            } else {
                if now == 0 && range(m, 0, if night(t) { 0x17 } else { 0x23 })? != 0 {
                    return Some(());
                }
                let kind = encounter::creature(m, 0)?;
                spawn_ahead(m, h, kind)
            }
        }
        3 => {
            if m.r8(REASON) != 0x10 || range(m, 0, 0x23)? != 0 {
                return Some(());
            }
            let r = rand(m) as i32;
            let kind = m.r8(DUNGEON_KINDS.wrapping_add(rem0(r, 6) as u32)) as u32;
            spawn_placed(m, h, kind)
        }
        _ => Some(()),
    }
}
