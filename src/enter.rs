//! Entering and leaving areas (maplogic.c): leaving the current area
//! (86D37) and the region's (86314), moving the player into a location
//! (876AD, with 866B4's re-placing), and the door check of a building
//! (86F50, its lock 135E6).
//!
//! The outdoors byte [1789FA]: 0 none (wilderness), 1 a town, 2 inside a
//! building, 3 a dungeon. The world object [195AC4] keeps the location
//! the player is in at +1Bh (FFFFh: none) and its object id at +1Fh.

use crate::area;
use crate::calendar::building_open;
use crate::character::add_skill_uses;
use crate::cstring::{memcpy_at, memset_at};
use crate::guild::membership;
use crate::heap::release;
use crate::machine::Machine;
use crate::map::{self, RegionHooks, FREED, LOCATIONS, REGION};
use crate::object;
use crate::random::{range, rem0};
use crate::save::save_automap;

pub const WORLD: u32 = 0x19_5AC4;
pub const PLAYER_ENTITY: u32 = 0x19_5AA4;
/// The player's object (its children: what the player carries).
pub const PLAYER_OBJECT: u32 = 0x19_5AA0;
/// The player's character record.
pub const PLAYER: u32 = 0x19_5BE0;
/// The location's map record (30h bytes: +29h word records, +2Bh them).
pub const LOCATION: u32 = 0x19_5BDC;
pub const OUTDOORS: u32 = 0x17_89FA;
/// How deep in buildings 876AD's re-entry runs (doors open while set).
pub const NESTED: u32 = 0x19_6289;
const CREATURES: u32 = 0x19_5B14;
/// The id class 8EAF1 deletes (a global in the original).
const CLASS: u32 = 0x1A_9B10;
/// The location id last found under the player (C2D81).
const SPOT: u32 = 0x1A_94C4;
/// XnGine's camera position (x, y, z).
const CAMERA: u32 = 0xC_23C4;
const PEOPLE: u32 = 0x19_9670;
const PEOPLE_COUNT: u32 = 0x19_96F4;
const AUTOMAP_SHOWN: u32 = 0x19_6DA8;
const AUTOMAP_BUF: u32 = 0x19_6DA4;
const LAST_ID: u32 = 0x18_7F28;
const ENTRIES: u32 = 0x18_7F2C;
const SAVED_PLAYER: u32 = 0x19_5FB1;
const MAPLOGIC_C: u32 = 0x17_6C94;
const PEOPLE_C: u32 = 0x17_0DC0;
const AUTOMAP_C: u32 = 0x17_07AE;
const LOCK_FAILS: u32 = 0x18_3294;
const LOCK_OPENS: u32 = 0x18_3298;

/// What entering and leaving reach that is not ported.
pub trait EnterHooks: RegionHooks {
    /// An unported callee `addr` with its arguments: C2FF5 (XnGine
    /// camera), 69D36 (sounds off), 86794 (load a dungeon), 88732, C2D81
    /// (XnGine: the location id at x, z), 86B0B, 7CBA1 (a message),
    /// 3F09F (a message), 69938 (a sound), 70370, 41347 (seen), 40C87
    /// (guards), 342E3 (a quest's building); and keep.rs's 76CF7, 9A6D0
    /// (XnGine: a flat of a kind) and the item makers 60430, 6077F, 5F75B.
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

/// 8EB52: walk the world and the quest-map root (8E357) visiting nothing.
pub fn walk_all(m: &mut Machine) {
    let world = m.r32(WORLD);
    object::pre_order(m, world, &mut |_, _| 0);
    let maps = m.r32(map::QUEST_ROOT);
    object::pre_order(m, maps, &mut |_, _| 0);
}

/// 8EAF1 (with its visit 8EAA7): delete, from `p` and its siblings
/// (post-order, 8E3A7), the objects whose id is of `id`'s class (high
/// word), cutting their partner's back link first. None where a deletion
/// faults.
pub fn delete_class(m: &mut Machine, p: u32, id: u32) -> Option<()> {
    m.w32(CLASS, id & 0xFFFF_0000);
    let mut ok = true;
    object::post_order(m, p, &mut |m, o| {
        if m.r32(o + 0x1F) & 0xFFFF_0000 == m.r32(CLASS) {
            let partner = m.r32(o + 0x33);
            if partner != 0 {
                m.w32(partner + 0x33, 0);
            }
            ok &= object::delete_one(m, o).is_some();
        }
        0
    });
    if ok && !m.faulted() { Some(()) } else { None }
}

/// 92280: an item (kind 2) whose id is not of class 100 (carried) gets a
/// fresh one of it (8EB88).
fn renumber(m: &mut Machine, o: u32) -> u32 {
    if m.r8(o) == 2 && m.r32(o + 0x1F) >> 16 != 100 {
        let id = object::new_id(m, 100);
        m.w32(o + 0x1F, id);
    }
    0
}

/// 4105A: delete the people of the area (their trees) and empty the list.
/// None where a deletion faults.
pub fn clear_people(m: &mut Machine) -> Option<()> {
    let mut i = 0i32;
    while i < m.r32(PEOPLE_COUNT) as i32 {
        let p = m.r32(PEOPLE.wrapping_add((i as u32).wrapping_mul(4)));
        if p != 0 {
            object::delete_tree(m, p)?;
        }
        i += 1;
    }
    m.w32(PEOPLE_COUNT, 0);
    memset_at(m, PEOPLE, 0, 0x78, PEOPLE_C, 0x22A, 0x78);
    Some(())
}

/// 279B9: let go of the automap's buffer.
pub fn free_automap(m: &mut Machine) {
    m.w32(AUTOMAP_SHOWN, 0);
    let p = m.r32(AUTOMAP_BUF);
    if p != 0 && p != FREED {
        release(m, p, AUTOMAP_C, 0x256);
        m.w32(AUTOMAP_BUF, FREED);
    }
}

/// 64301: forget the dungeon's three running counts.
pub fn clear_dungeon_counts(m: &mut Machine) {
    m.w32(0x1A_3A78, 0);
    m.w32(0x19_5C70, 0);
    m.w32(0x19_5CB8, m.r32(0x19_5C70));
}

/// 86D37: leave the area the player is in (`here`, the world's +1Bh;
/// FFFFh: none): the player back under the world, the items carried
/// renumbered (92280), the area's people and its class's objects deleted,
/// the area freed, the automap saved and freed; out of a dungeon, back to
/// the town state (the player as saved on entering when this is the area
/// entered from, else a count). None where a deletion faults.
pub fn leave(m: &mut Machine, h: &mut impl EnterHooks, here: u32) -> Option<()> {
    if here & 0xFFFF == 0xFFFF {
        return Some(());
    }
    walk_all(m);
    crate::keep::keep(m)?;
    let world = m.r32(WORLD);
    let link = m.r32(world + 0x33);
    if link != 0 {
        m.w32(link + 0x33, 0);
        m.w32(m.r32(WORLD) + 0x33, 0);
    }
    object::move_to(m, m.r32(WORLD), m.r32(PLAYER_ENTITY));
    let carried = m.r32(m.r32(PLAYER_OBJECT) + 0x3F);
    object::post_order(m, carried, &mut renumber);
    clear_people(m)?;
    m.w32(CREATURES, 0);
    memset_at(m, 0x19_0504, 0, 0x200, MAPLOGIC_C, 0x1C2, 0x200);
    let world = m.r32(WORLD);
    delete_class(m, m.r32(world + 0x3F), m.r32(world + 0x1F))?;
    let world = m.r32(WORLD);
    let id = m.r32(world + 0x1F);
    m.w16(world + 0x1B, 0xFFFF);
    m.w32(world + 0x1F, 0xFFFF_0001);
    m.w8(0x1A_949D, 1);
    m.w32(ENTRIES, 0);
    area::free(m, area::CURRENT);
    memset_at(m, area::CURRENT, 0, 0x14, MAPLOGIC_C, 0x1CD, 4);
    memset_at(m, m.r32(LOCATION), 0, 0x30, MAPLOGIC_C, 0x1CE, 4);
    save_automap(m)?;
    free_automap(m);
    if m.r8(OUTDOORS) == 3 {
        m.w8(OUTDOORS, 1);
        m.w32(0x12_DE00, 10000);
        m.w32(SPOT, 0xFFFF_FFFF);
        clear_dungeon_counts(m);
        h.call(m, 0xC_2FF5, &[]);
        memset_at(m, 0x1A_94B0, 0, 0x10, MAPLOGIC_C, 0x1DD, 0x10);
        memset_at(m, 0x1A_94A0, 0, 0x10, MAPLOGIC_C, 0x1DE, 0x10);
        let pe = m.r32(PLAYER_ENTITY);
        m.w16(m.r32(0x19_5A98) + 3, m.r16(pe + 3));
        if id.wrapping_sub(0x10000) == m.r32(LAST_ID) {
            memcpy_at(m, m.r32(PLAYER_ENTITY), SAVED_PLAYER, 0x37, MAPLOGIC_C, 0x1E3, 4);
        } else {
            m.w32(ENTRIES, m.r32(ENTRIES).wrapping_add(1));
        }
        m.w32(0x19_5DB8, 5);
    }
    m.w32(LAST_ID, id);
    walk_all(m);
    h.call(m, 0x6_9D36, &[]);
    if m.faulted() { None } else { Some(()) }
}

/// 86314: leave the region's area: the automap saved, the area left
/// (86D37) and the location table freed.
pub fn leave_region(m: &mut Machine, h: &mut impl EnterHooks) -> Option<()> {
    save_automap(m)?;
    let here = m.r16(m.r32(WORLD) + 0x1B) as u32;
    leave(m, h, here)?;
    let t = m.r32(LOCATIONS);
    if t != 0 && t != FREED {
        release(m, t, MAPLOGIC_C, 0x40);
    }
    m.w32(LOCATIONS, 0);
    m.w32(map::LOCATION_COUNT, 0);
    m.w32(map::CURRENT_LOCATION, 0);
    Some(())
}

/// 866B4: outdoors (a town or the wilderness), find the location under
/// the player (XnGine C2D81); a new one leaves the old area, changes
/// region if walked into another (1FF92), notes the climate (2001F) and
/// looks the location up; then, inside its rectangle, its blocks
/// (86B0B), else the area is left.
pub fn reposition(m: &mut Machine, h: &mut impl EnterHooks) -> Option<()> {
    if m.r8(OUTDOORS) > 2 {
        return Some(());
    }
    h.call(m, 0x8_8732, &[]);
    let pe = m.r32(PLAYER_ENTITY);
    let (x, z) = (m.r32(pe + 7), m.r32(pe + 0xF));
    let id = h.call(m, 0xC_2D81, &[x, z]);
    if id != m.r32(SPOT) {
        m.w32(SPOT, id);
        let here = m.r16(m.r32(WORLD) + 0x1B) as u32;
        leave(m, h, here)?;
        map::check_region(m, h);
        map::terrain_here(m);
        m.w32(0x1A_94C8, (m.r8(map::CLIMATE_NOW) as u32).wrapping_sub(0xE0));
        let rec = map::find_location(m, m.r32(SPOT));
        m.w32(map::CURRENT_LOCATION, rec);
        crate::keep::sky(m);
    }
    if m.r32(map::CURRENT_LOCATION) != 0 {
        let pe = m.r32(PLAYER_ENTITY);
        if map::in_location(m, m.r32(pe + 7), m.r32(pe + 0xF)) == 0 {
            let here = m.r16(m.r32(WORLD) + 0x1B) as u32;
            leave(m, h, here)?;
        } else {
            let at = m.r32(m.r32(map::CURRENT_LOCATION)) >> 0x14;
            h.call(m, 0x8_6B0B, &[at]);
        }
    }
    Some(())
}

/// Put the player at location `loc`'s corner (876AD's town and building
/// branches): the camera (C23C4..), the two 10h-byte records cleared,
/// 866B4.
fn place(m: &mut Machine, h: &mut impl EnterHooks, loc: u32, line: u32) -> Option<()> {
    let rec = m.r32(LOCATIONS).wrapping_add(loc.wrapping_mul(0x11));
    let pe = m.r32(PLAYER_ENTITY);
    m.w32(pe + 7, m.r32(rec + 4) & 0x1FF_FFFF);
    m.w32(CAMERA, m.r32(pe + 7));
    let rec = m.r32(LOCATIONS).wrapping_add(loc.wrapping_mul(0x11));
    let pe = m.r32(PLAYER_ENTITY);
    m.w32(pe + 0xF, m.r32(rec + 8) & 0xFF_FFFF);
    m.w32(CAMERA + 8, m.r32(pe + 0xF));
    h.call(m, 0xC_2FF5, &[]);
    memset_at(m, 0x1A_94B0, 0, 0x10, MAPLOGIC_C, line, 0x10);
    memset_at(m, 0x1A_94A0, 0, 0x10, MAPLOGIC_C, line + 1, 0x10);
    reposition(m, h)
}

/// 876AD: put the player in `region`, outdoors state `outdoors`, location
/// `loc` (in a building, at its record `door`). Already there: the
/// building's front door again (87281), or the world's flag 8 (9A6D0).
/// Else the area is left, the region changed if need be (1FF3F), and the
/// player placed: in a town at the location's corner, the ground height
/// under it (XnGine 14B45B); in a building likewise, then through its
/// door (87281, nested); in a dungeon, 86794 and 28C72.
pub fn relocate(m: &mut Machine, h: &mut impl EnterHooks, region: u32, outdoors: u32, loc: u32, door: u32) -> Option<()> {
    let world = m.r32(WORLD);
    if m.r8(REGION) as u32 == region && m.r8(OUTDOORS) as u32 == outdoors && m.r16(world + 0x1B) as u32 == loc {
        if m.r8(OUTDOORS) == 2 {
            let rec = m.r32(m.r32(LOCATION) + 0x2B).wrapping_add(door.wrapping_mul(0x1A));
            crate::keep::front_door(m, h, rec)?;
        } else {
            h.call(m, 0x9_A6D0, &[world, 8]);
        }
        return Some(());
    }
    let here = m.r16(world + 0x1B) as u32;
    leave(m, h, here)?;
    m.w8(OUTDOORS, outdoors as u8);
    if m.r8(REGION) as u32 != region {
        map::change_region(m, h, region & 0xFF);
    }
    match m.r8(OUTDOORS) {
        1 => {
            place(m, h, loc, 0x30F)?;
            let (world, pe) = (m.r32(WORLD), m.r32(PLAYER_ENTITY));
            m.w32(pe + 7, m.r32(world + 7));
            m.w32(pe + 0xF, m.r32(world + 0xF));
            if m.r8(m.r32(LOCATION) + 0x22) == 0 {
                let w = m.r32(m.r32(WORLD) + 0x3F);
                h.call(m, 0x9_A6D0, &[w, 8]);
            }
            let pe = m.r32(PLAYER_ENTITY);
            let y = h.call(m, 0x14_B45B, &[m.r32(pe + 7), m.r32(pe + 0xF)]);
            m.w32(CAMERA + 4, y);
            m.w32(m.r32(PLAYER_ENTITY) + 0xB, y);
        }
        2 => {
            place(m, h, loc, 0x323)?;
            m.w8(NESTED, m.r8(NESTED).wrapping_add(1));
            let rec = m.r32(m.r32(LOCATION) + 0x2B).wrapping_add(door.wrapping_mul(0x1A));
            crate::keep::front_door(m, h, rec)?;
            m.w8(NESTED, m.r8(NESTED).wrapping_sub(1));
        }
        3 => {
            h.call(m, 0x8_6794, &[loc]);
            crate::keep::load_automap(m)?;
        }
        _ => {}
    }
    m.w8(0x19_40D5, m.r8(0x19_40D5) | 2);
    Some(())
}

/// 135E6: pick the lock of building `rec` (door object `door`) of lock
/// level `level`: none below the record's byte +8 of 10 (open). The same
/// Lockpicking as at the door's last failure (its word +19h) fails at
/// once, a level from 20 too (a message); else a use of Lockpicking
/// (skill 0Dh) and a roll 0..100 against the skill (or, after the open
/// spell, its strength, the spell spent) less 5 a level, kept within
/// 5..95: above it fails (the skill noted on the door, unless by the
/// spell); else a message, a sound and 70370(5, 1).
pub fn pick_lock(m: &mut Machine, h: &mut impl EnterHooks, rec: u32, level: i32, door: u32) -> Option<u32> {
    if m.r8(rec + 8) >= 10 {
        return Some(1);
    }
    let p = m.r32(PLAYER);
    if m.r16(door + 0x19) as i32 == m.r16(p + 0xEB) as i16 as i32 {
        return Some(0);
    }
    if level >= 0x14 {
        h.call(m, 0x7_CBA1, &[m.r32(LOCK_FAILS)]);
        return Some(0);
    }
    add_skill_uses(m, 0xD, 1);
    let p = m.r32(PLAYER);
    let mut v = if m.r8(p + 0x89) & 0x40 != 0 {
        let v = m.r8(p + 0x21E) as i32;
        m.w8(p + 0x89, m.r8(p + 0x89) & 0xBF);
        v
    } else {
        m.r16(p + 0xEB) as i16 as i32
    };
    v = v.wrapping_sub(level.wrapping_mul(5)).clamp(5, 0x5F);
    if range(m, 0, 100)? > v {
        let p = m.r32(PLAYER);
        if m.r8(p + 0x89) & 0x40 == 0 {
            m.w16(door + 0x19, m.r16(p + 0xEB));
        }
        h.call(m, 0x7_CBA1, &[m.r32(LOCK_FAILS)]);
        return Some(0);
    }
    h.call(m, 0x7_CBA1, &[m.r32(LOCK_OPENS)]);
    h.call(m, 0x6_9938, &[0x3C, m.r32(PLAYER_ENTITY), 0x6E]);
    h.call(m, 0x7_0370, &[5, 1]);
    Some(1)
}

/// 86F50: may the player go through the door of building `rec`? Always
/// while 876AD re-enters (nested), at the player's own house (+14h the
/// house id at the character's +74h), a building of kind 18h, an open
/// one of kind under 11h (4B28C); never a shut one of those kinds marked
/// locked (+0Fh bit 10h); any other so marked opens; a quest's building
/// (342E3) when [1962A3] is set; after the open spell (spent); a guild
/// hall (+12h 6Ch, 2Ah) to a member (702A0 of 0, 3); a holiday building
/// (11h..14h) when [196280] is set and its number ends in 00..49 (a
/// message). Else, breaking in ([196276] = 2), the lock picked (135E6,
/// level the record's +0 word mod 10 + 3) lets in, and the guards come
/// (40C87) when seen (41347) or the roll 1..300 is under 100 less the
/// character's +FDh word; otherwise the lock is judged (138E4) and the
/// door stays shut.
pub fn may_enter(m: &mut Machine, h: &mut impl EnterHooks, rec: u32) -> Option<u32> {
    if m.r8(NESTED) != 0 {
        return Some(1);
    }
    if m.r32(rec + 0x14) == m.r32(m.r32(PLAYER) + 0x74) {
        return Some(1);
    }
    if m.r8(rec + 0x18) == 0x18 {
        return Some(1);
    }
    if m.r8(rec + 0x18) < 0x11 && building_open(m, rec)? != 0 {
        return Some(1);
    }
    if m.r8(rec + 0x18) < 0x11 && m.r8(rec + 0xF) & 0x10 != 0 {
        return Some(0);
    }
    if m.r8(rec + 0xF) & 0x10 != 0 {
        return Some(1);
    }
    if h.call(m, 0x3_42E3, &[rec]) != 0 && m.r8(0x19_62A3) != 0 {
        return Some(1);
    }
    let p = m.r32(PLAYER);
    if m.r8(p + 0x89) & 0x40 != 0 {
        m.w8(p + 0x89, m.r8(p + 0x89) & 0xBF);
        return Some(1);
    }
    if m.r16(rec + 0x12) == 0x6C && membership(m, 0) != 0 {
        return Some(1);
    }
    if m.r16(rec + 0x12) == 0x2A && membership(m, 3) != 0 {
        return Some(1);
    }
    let kind = m.r8(rec + 0x18);
    if (0x11..=0x14).contains(&kind) && m.r8(0x19_6280) != 0 && (m.r32(rec + 0x14) & 0xFFFF) % 100 < 0x32 {
        h.call(m, 0x3_F09F, &[0x100, 1]);
        return Some(1);
    }
    if m.r8(0x19_6276) == 2 {
        let level = rem0(m.r16(rec) as i32, 10) + 3;
        let door = object::find_by_id(m, m.r32(WORLD), m.r32(rec + 0x14));
        if pick_lock(m, h, rec, level, door)? != 0 {
            let caught = h.call(m, 0x4_1347, &[]) != 0 || {
                let skill = m.r16(m.r32(PLAYER) + 0xFD) as i16 as i32;
                range(m, 1, 300)? < 100 - skill
            };
            if caught {
                m.w8(0x19_627E, 1);
                h.call(m, 0x4_0C87, &[1]);
            }
            return Some(1);
        }
    }
    let level = rem0(m.r16(rec) as i32, 10) + 3;
    h.call(m, 0x1_38E4, &[level as u32]);
    Some(0)
}
