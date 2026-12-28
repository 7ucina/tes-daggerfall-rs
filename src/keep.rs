//! What an area keeps between visits and what entering a house sets up:
//! support.c's kept state (7FA4B on leaving, 7F8AE on coming back, with
//! their visits 7FCBF, 7FD7E, 7FDEA, 7FEB9, 7FF73, 7FFE7 and the
//! deferred deletions 7D723), automap.c's object of visited marks
//! (27515, 28F56 with its visit 28ED1, and the dungeon's load 28C72),
//! the area's sky values (88A68), and a house's front door (87281 with
//! 871FA: the door's lock 7E3CD, the closing time 4B4A2, the welcome box
//! 97C2E, the house's stock 14853/1490D/6103A and its lights 99D0D).
//!
//! Kept objects: those dropped in the area (kind 36h) go under the
//! holder [1959F8] and come back for 3F480h minutes (about 180 days);
//! those of a building with a lock that runs out later (kind 21h or
//! flagged +15h bit 2, renamed 3Ah) go under [1959F4] with, for each
//! such building record, a kind-40h copy of the record; the contents of
//! the player's own house (the area of [195BE0]+74h) or, outside a
//! town's own area, of [195BE0]+78h's go under [1959EC] or [1959F0].
//!
//! The callees outside these files go through `EnterHooks::call`: 7CBA1
//! and 3F09F (messages), 69D36 (sounds off), 76CF7, 9A6D0 (XnGine: the
//! flat of a kind), and the item makers' 60430, 6077F, 5F75B.

use crate::cstring::{memcpy_at, memset_at};
use crate::enter::{clear_people, may_enter, EnterHooks, LOCATION, OUTDOORS, PLAYER, PLAYER_ENTITY, PLAYER_OBJECT, WORLD};
use crate::heap::mc_site;
use crate::itemgen::{item_of_kind, random_item, ItemHooks};
use crate::machine::Machine;
use crate::map::climate_kind;
use crate::object;
use crate::qinit::building_record;
use crate::random::{rand, range};

pub const CLOCK: u32 = 0x19_5BF4;
/// The kept objects of buildings (and their records' copies).
pub const KEPT: u32 = 0x19_59F4;
/// The holder of the player's house's contents (word +1Bh 5).
pub const HOLD_HOUSE: u32 = 0x19_59EC;
/// The holder for [195BE0]+78h's area (word +1Bh 6).
pub const HOLD_OTHER: u32 = 0x19_59F0;
/// The objects dropped in areas.
pub const DROPPED: u32 = 0x19_59F8;
/// Where 7FCBF and 7FDEA move what they keep.
const TARGET: u32 = 0x19_5B50;
const DEFERRED_COUNT: u32 = 0x19_5D68;
const DEFERRED: u32 = 0x1A_51E8;
const SUPPORT_C: u32 = 0x17_6A10;
const AUTOMAP_C: u32 = 0x17_07AE;
const MAPLOGIC_C: u32 = 0x17_6C94;
/// The automap object of the area (its marks at +847h) and its found one.
pub const AUTOMAP: u32 = 0x19_6DA0;
const AUTOMAP_FOUND: u32 = 0x19_5AF4;
const AUTOMAP_DATA: u32 = 0x19_6DB4;
const COPY: u32 = 0x19_5C44;
const NAME: u32 = 0x19_03A4;
const FMT_AUTOMAP: u32 = 0x17_07E4;
/// The house's shelf object (its stock as children).
pub const SHELF: u32 = 0x19_6120;
/// 3F480h minutes: how long dropped things stay.
const DROP_LIFE: i32 = 0x3_F480;

/// The item makers' callees, through `call`.
struct Items<'a, H: EnterHooks>(&'a mut H);

impl<H: EnterHooks> ItemHooks for Items<'_, H> {
    fn magic_item(&mut self, m: &mut Machine, item: u32, arg: u32) {
        self.0.call(m, 0x6_0430, &[item, arg]);
    }
    fn artifact(&mut self, m: &mut Machine, item: u32, arg: u32) {
        self.0.call(m, 0x6_077F, &[item, arg]);
    }
    fn book(&mut self, m: &mut Machine, item: u32, kind: u32) {
        self.0.call(m, 0x5_F75B, &[item, kind]);
    }
}

/// A post-order walk (8E447) whose visit may fail: the visits after a
/// failure (or a fault) are skipped, and the walk answers None.
fn walk(m: &mut Machine, p: u32, f: &mut dyn FnMut(&mut Machine, u32) -> Option<()>) -> Option<()> {
    let mut ok = true;
    object::post_order_skip4(m, p, &mut |m, o| {
        if ok && !m.faulted() && f(m, o).is_none() {
            ok = false;
        }
        0
    });
    if ok && !m.faulted() {
        Some(())
    } else {
        None
    }
}

/// 7FF73: a dropped object (kind 36h) kept under [1959F8] with its
/// parent's id at +2Fh and a fresh id of class 100, while it is no older
/// than 3F480h minutes (+2Bh the time it was dropped); deleted otherwise.
fn keep_dropped(m: &mut Machine, o: u32) -> Option<()> {
    if m.r8(o) != 0x36 {
        return Some(());
    }
    if (m.r32(CLOCK).wrapping_sub(m.r32(o + 0x2B)) as i32) <= DROP_LIFE {
        m.w32(o + 0x2F, m.r32(m.r32(o + 0x43) + 0x1F));
        let id = object::new_id(m, 100);
        m.w32(o + 0x1F, id);
        object::move_to(m, m.r32(DROPPED), o);
    } else {
        object::delete_one(m, o)?;
    }
    Some(())
}

/// 7FCBF: an object of a building whose lock runs out later (record kind
/// 0Fh, flags +0Fh bit 1, +2 after the clock) - kind 21h, or flagged +15h
/// bit 2 - kept under [195B50] as kind 3Ah with the building's id (+2Fh)
/// and its lock's time (+2Bh), and a fresh id of class 100.
fn keep_locked(m: &mut Machine, o: u32) {
    if m.r8(o) != 0x21 && m.r16(o + 0x15) & 4 == 0 {
        return;
    }
    let rec = building_record(m, o);
    if m.r8(rec + 0x18) != 0xF || m.r8(rec + 0xF) & 2 == 0 || m.r32(CLOCK) >= m.r32(rec + 2) {
        return;
    }
    m.w32(o + 0x2F, m.r32(rec + 0x14));
    m.w32(o + 0x2B, m.r32(rec + 2));
    object::move_to(m, m.r32(TARGET), o);
    m.w8(o, 0x3A);
    let id = object::new_id(m, 100);
    m.w32(o + 0x1F, id);
}

/// 7FDEA: a house's item (kind 2, not inside a kind-21h one) or filled
/// kind-21h object kept under [195B50] with its building's id (+2Fh),
/// kind 21h becoming 3Ah, and a fresh id of class 100.
fn keep_house(m: &mut Machine, o: u32) {
    let k = m.r8(o);
    if !(k == 2 || k == 0x21) || (k == 0x21 && m.r32(o + 0x3F) == 0) || (k == 2 && m.r8(m.r32(o + 0x43)) == 0x21) {
        return;
    }
    let rec = building_record(m, o);
    m.w32(o + 0x2F, m.r32(rec + 0x14));
    object::move_to(m, m.r32(TARGET), o);
    if m.r8(o) == 0x21 {
        m.w8(o, 0x3A);
    }
    let id = object::new_id(m, 100);
    m.w32(o + 0x1F, id);
}

/// The house holder at `at` (word +1Bh `kind`; a new kind-34h child of
/// the player's object when there is none) emptied and filled (7FDEA)
/// from the area object with id `id`.
fn hold(m: &mut Machine, at: u32, kind: u16, id: u32) -> Option<()> {
    object::delete_children(m, m.r32(at))?;
    m.w32(TARGET, m.r32(at));
    if m.r32(TARGET) == 0 {
        let p = object::create_child(m, m.r32(PLAYER_OBJECT), 0, 0)?;
        m.w32(at, p);
        m.w32(TARGET, p);
        m.w8(p, 0x34);
        m.w16(p + 0x15, 3);
        m.w16(p + 0x1B, kind);
    }
    let o = object::find_by_id(m, m.r32(WORLD), id);
    walk(m, m.r32(o + 0x3F), &mut |m, o| {
        keep_house(m, o);
        Some(())
    })
}

/// 7D723: delete the objects listed for deletion ([195D68] of them at
/// 1A51E8h) and empty the list.
pub fn deferred(m: &mut Machine) -> Option<()> {
    let mut i = 0i32;
    while i < m.r32(DEFERRED_COUNT) as i32 {
        object::delete_tree(m, m.r32(DEFERRED.wrapping_add(4 * i as u32)))?;
        i += 1;
    }
    m.w32(DEFERRED_COUNT, 0);
    Some(())
}

/// 7FA4B: on leaving an area (not a dungeon): the dropped objects kept
/// (7FF73); with a building holder [1959F4], the locked buildings'
/// objects kept (7FCBF over the world and its siblings) and a kind-40h
/// copy (id word +1Bh the record's number, +2Bh its building's id, the
/// record at +47h) of each record of kind 0Fh whose lock (flags bit 1)
/// runs out later; then the player's house (the area [195BE0]+74h names)
/// held in [1959EC], or, in an area of class under 1000, [195BE0]+78h's
/// in [1959F0]; the deferred deletions done. None where the original
/// faults.
pub fn keep(m: &mut Machine) -> Option<()> {
    if m.r8(OUTDOORS) == 3 {
        return Some(());
    }
    m.w32(DEFERRED_COUNT, 0);
    let world = m.r32(WORLD);
    walk(m, m.r32(world + 0x3F), &mut keep_dropped)?;
    if m.r32(KEPT) != 0 {
        m.w32(TARGET, m.r32(KEPT));
        walk(m, m.r32(WORLD), &mut |m, o| {
            keep_locked(m, o);
            Some(())
        })?;
        let loc = m.r32(LOCATION);
        let mut rec = m.r32(loc + 0x2B);
        let mut i = 0i32;
        while i < m.r16(m.r32(LOCATION) + 0x29) as i32 {
            if m.r8(rec + 0x18) == 0xF && m.r8(rec + 0xF) & 2 != 0 && m.r32(CLOCK) < m.r32(rec + 2) {
                let p = object::create_child(m, m.r32(KEPT), 0, 0x1A)?;
                m.w8(p, 0x40);
                m.w16(p + 0x1B, i as u16);
                m.w32(p + 0x2B, m.r32(rec + 0x14));
                memcpy_at(m, p + 0x47, rec, 0x1A, SUPPORT_C, 0x570, 4);
            }
            if m.faulted() {
                return None;
            }
            rec = rec.wrapping_add(0x1A);
            i += 1;
        }
    }
    let pr = m.r32(PLAYER);
    let wid = |m: &Machine| m.r32(m.r32(WORLD) + 0x1F);
    if m.r32(pr + 0x74) == 0 || m.r32(pr + 0x74) >> 16 != wid(m) >> 16 {
        if m.r32(pr + 0x78) != 0 && wid(m) >> 16 < 1000 {
            hold(m, HOLD_OTHER, 6, wid(m))?;
        }
    } else {
        hold(m, HOLD_HOUSE, 5, m.r32(pr + 0x74))?;
    }
    deferred(m)
}

/// 7FFE7: a dropped object back under the area object it came from (if
/// it is there) while no older than 3F480h minutes; deleted otherwise.
fn restore_dropped(m: &mut Machine, o: u32) -> Option<()> {
    if m.r8(o) != 0x36 {
        return Some(());
    }
    if (m.r32(CLOCK).wrapping_sub(m.r32(o + 0x2B)) as i32) <= DROP_LIFE {
        let to = object::find_by_id(m, m.r32(WORLD), m.r32(o + 0x2F));
        if to != 0 {
            object::move_to(m, to, o);
        }
    } else {
        object::delete_one(m, o)?;
    }
    Some(())
}

/// 7FD7E: a kept building object (kind 3Ah) deleted once its lock has
/// run out, else back in its building (if there) as kind 21h.
fn restore_locked(m: &mut Machine, o: u32) -> Option<()> {
    if m.r8(o) != 0x3A {
        return Some(());
    }
    if m.r32(o + 0x2B) < m.r32(CLOCK) {
        object::delete_tree(m, o)?;
    } else {
        let to = object::find_by_id(m, m.r32(WORLD), m.r32(o + 0x2F));
        if to != 0 {
            object::move_to(m, to, o);
            m.w8(o, 0x21);
        }
    }
    Some(())
}

/// 7FEB9: a held house object (kind 2 not inside a kind-3Ah one, or a
/// filled kind 3Ah) back in its building (the world when it is not
/// there), as kind 21h - kind-2 items too.
fn restore_house(m: &mut Machine, o: u32) {
    let k = m.r8(o);
    if !(k == 2 || k == 0x3A) || (k == 0x3A && m.r32(o + 0x3F) == 0) || (k == 2 && m.r8(m.r32(o + 0x43)) == 0x3A) {
        return;
    }
    let to = object::find_by_id(m, m.r32(WORLD), m.r32(o + 0x2F));
    object::move_to(m, if to == 0 { m.r32(WORLD) } else { to }, o);
    m.w8(o, 0x21);
}

/// 7F8AE: on coming back to an area (not a dungeon): the dropped objects
/// back (7FFE7); the building records' copies (kind 40h) whose +2Bh is
/// before the clock deleted, the others whose building is in the world
/// copied back over their record; the buildings' kept objects back
/// (7FD7E); the house held back (7FEB9) by the same rule as 7FA4B;
/// [1A59D4] 10. None where the original faults.
pub fn restore(m: &mut Machine) -> Option<()> {
    if m.r8(OUTDOORS) == 3 {
        return Some(());
    }
    walk(m, m.r32(m.r32(DROPPED) + 0x3F), &mut restore_dropped)?;
    let kept = m.r32(KEPT);
    if kept != 0 && m.r32(kept + 0x3F) != 0 {
        let mut p = m.r32(kept + 0x3F);
        while p != 0 {
            let next = m.r32(p + 0x37);
            if m.r8(p) == 0x40 && m.r32(p + 0x2B) < m.r32(CLOCK) {
                object::delete_tree(m, p)?;
            } else if m.r8(p) == 0x40 && object::find_by_id(m, m.r32(WORLD), m.r32(p + 0x2B)) != 0 {
                let rec = m.r32(m.r32(LOCATION) + 0x2B).wrapping_add(m.r16(p + 0x1B) as u32 * 0x1A);
                memcpy_at(m, rec, p + 0x47, 0x1A, SUPPORT_C, 0x546, 4);
            }
            if m.faulted() {
                return None;
            }
            p = next;
        }
        walk(m, m.r32(m.r32(KEPT) + 0x3F), &mut restore_locked)?;
    }
    let pr = m.r32(PLAYER);
    let wid = m.r32(m.r32(WORLD) + 0x1F);
    if m.r32(HOLD_HOUSE) == 0 || m.r32(pr + 0x74) == 0 || m.r32(pr + 0x74) >> 16 != wid >> 16 {
        if m.r32(HOLD_OTHER) != 0 && m.r32(pr + 0x78) != 0 && wid >> 16 < 1000 {
            walk(m, m.r32(m.r32(HOLD_OTHER) + 0x3F), &mut |m, o| {
                restore_house(m, o);
                Some(())
            })?;
        }
    } else {
        walk(m, m.r32(m.r32(HOLD_HOUSE) + 0x3F), &mut |m, o| {
            restore_house(m, o);
            Some(())
        })?;
    }
    m.w32(0x1A_59D4, 10);
    Some(())
}

/// 27515: the automap object of the area: the kind-33h child of the
/// player's object of the world's class, else a new one (2800h bytes,
/// fresh id of the world's class, +2Bh the clock, word +1Bh the record
/// count's bytes of bits); [196DA0] it, [196DB4] its data (+47h). Both
/// 0 without a player's object.
pub fn automap_object(m: &mut Machine) -> Option<()> {
    m.w32(AUTOMAP, 0);
    m.w32(AUTOMAP_FOUND, 0);
    if m.r32(PLAYER_OBJECT) == 0 {
        return Some(());
    }
    let first = m.r32(m.r32(PLAYER_OBJECT) + 0x3F);
    object::post_order(m, first, &mut |m, o| {
        if m.r8(o) == 0x33 && m.r32(o + 0x1F) >> 16 == m.r32(m.r32(WORLD) + 0x1F) >> 16 {
            m.w32(AUTOMAP_FOUND, o);
        }
        0
    });
    if m.r32(AUTOMAP_FOUND) == 0 {
        let p = object::create_child(m, m.r32(PLAYER_OBJECT), 0, 0x2800)?;
        m.w8(p, 0x33);
        let id = object::new_id(m, m.r32(m.r32(WORLD) + 0x1F) >> 16);
        m.w32(p + 0x1F, id);
        m.w32(p + 0x2B, m.r32(CLOCK));
        m.w16(p + 0x1B, ((m.r16(m.r32(LOCATION) + 0x25) as u32 + 7) >> 3) as u16);
        m.w32(AUTOMAP_DATA, p + 0x47);
        m.w32(AUTOMAP, p);
    } else {
        m.w32(AUTOMAP_DATA, m.r32(AUTOMAP_FOUND) + 0x47);
        m.w32(AUTOMAP, m.r32(AUTOMAP_FOUND));
    }
    Some(())
}

/// 28F56 / 28ED1: the automap object found or made (27515) if there is
/// none, then (28ED1, the visit) each kind-6 or kind-22h object of the
/// world whose id's bit is set in the automap's marks (+847h) flagged +15h
/// bit 7.
pub fn mark_seen(m: &mut Machine) -> Option<()> {
    if m.r32(AUTOMAP) == 0 {
        automap_object(m)?;
    }
    let world = m.r32(WORLD);
    object::post_order(m, world, &mut |m, o| {
        let k = m.r8(o);
        if k == 6 || k == 0x22 {
            let id = m.r32(o + 0x1F);
            let at = ((id & 0xFFFF) >> 3).wrapping_add(m.r32(AUTOMAP)).wrapping_add(0x847);
            if m.r8(at) as u32 & (1 << (id & 7)) != 0 {
                m.w8(o + 0x15, m.r8(o + 0x15) | 0x80);
            }
        }
        0
    });
    if m.faulted() {
        None
    } else {
        Some(())
    }
}

/// 28C72 (in a dungeon): [195C44]'s 50000 bytes cleared, then the area's
/// automap file (the format at 1707E4 and the world's class, opened by
/// 6CD6E) read into it and the marks set (28F56). None where the
/// original faults.
pub fn load_automap(m: &mut Machine) -> Option<()> {
    if m.r8(OUTDOORS) != 3 {
        return Some(());
    }
    memset_at(m, m.r32(COPY), 0, 50000, AUTOMAP_C, 0x42A, 4);
    mc_site(m, AUTOMAP_C, 0x42B);
    let kind = m.r32(m.r32(WORLD) + 0x1F) >> 16;
    crate::printf::sprintf_args(m, NAME, FMT_AUTOMAP, &[kind])?;
    let fd = crate::disk::open(m, NAME)?;
    if fd != 0xFFFF_FFFF {
        crate::clib::read(m, fd, m.r32(COPY), 50000);
        crate::clib::close(m, fd);
        mark_seen(m)?;
    }
    Some(())
}

/// 88A68: the sky of the area's kind [1A94C8]: its haze byte (+2 of the
/// 83h-byte record at 1A94D4) held to 50, the record's 81h bytes from
/// +2 copied to XnGine's C2BB8, [1A94CC] the kind's colour (17CA0A) times
/// 100 plus 2, [1A94D0] the record's first word; both one more under a terrain
/// whose weather (195E2A, low 7 bits) is 5 or, in a month without leaves
/// (17A288), in terrains 1, 3, 5; else [1A94CC] two more under weather 4.
pub fn sky(m: &mut Machine) {
    let i = m.r32(0x1A_94C8);
    let rec = i.wrapping_mul(0x83).wrapping_add(0x1A_94D4);
    if m.r8(rec + 2) > 0x32 {
        m.w8(rec + 2, 0x32);
    }
    memcpy_at(m, 0xC_2BB8, rec + 2, 0x81, MAPLOGIC_C, 0x5AF, 4);
    m.w32(0x1A_94CC, (m.r8(i.wrapping_add(0x17_CA0A)) as u32 * 100).wrapping_add(2));
    m.w32(0x1A_94D0, m.r16(rec) as i16 as i32 as u32);
    let t = climate_kind(m);
    let month = m.r8(0x17_A288 + m.r32(CLOCK) % 0x7_E900 / 0xA8C0);
    if m.r8(0x19_5E2A + t) & 0x7F == 5 || (month == 0 && (t == 1 || t == 3 || t == 5)) {
        m.w32(0x1A_94CC, m.r32(0x1A_94CC).wrapping_add(1));
        m.w32(0x1A_94D0, m.r32(0x1A_94D0).wrapping_add(1));
    } else if m.r8(0x19_5E2A + climate_kind(m)) & 0x7F == 4 {
        m.w32(0x1A_94CC, m.r32(0x1A_94CC).wrapping_add(2));
    }
}

/// 7E3CD: building record `rec`'s door locked to level `level` until
/// `until` (+8, +0Fh low bits 1, +2) unless the record is of kind 0Fh; no
/// record: 7DF35 of the player's entity, for nothing.
pub fn lock_door(m: &mut Machine, rec: u32, level: u8, until: u32) {
    if rec == 0 {
        building_record(m, m.r32(PLAYER_ENTITY));
    } else if m.r8(rec + 0x18) != 0xF {
        m.w8(rec + 8, level);
        m.w8(rec + 0xF, (m.r8(rec + 0xF) & 0xF8) | 1);
        m.w32(rec + 2, until);
    }
}

/// 4B4A2: the minutes until building `rec`'s kind closes (its hours at
/// 17C5B8 + 2 x kind), 0 when it is closed now.
pub fn until_closing(m: &Machine, rec: u32) -> u32 {
    let day = m.r32(CLOCK) % 0x5A0;
    let hour = day / 0x3C;
    let k = m.r8(rec + 0x18) as u32;
    let (open, close) = (m.r8(0x17_C5B8 + 2 * k) as u32, m.r8(0x17_C5B9 + 2 * k) as u32);
    if hour < open || close <= hour {
        0
    } else {
        (close * 0x3C).wrapping_sub(day)
    }
}

/// 97C2E: the welcome box of a shop by its quality (+19h): text 10Eh
/// under 4, down to 10Ah from 12h ([12B508] 92h first).
fn welcome(m: &mut Machine, h: &mut impl EnterHooks, rec: u32) {
    m.w8(0x12_B508, 0x92);
    let q = m.r8(rec + 0x19);
    let text = match q {
        0..=3 => 0x10E,
        4..=7 => 0x10D,
        8..=0xD => 0x10C,
        0xE..=0x11 => 0x10B,
        _ => 0x10A,
    };
    h.call(m, 0x3_F09F, &[text, 1]);
}

/// 1490D: shelf kinds a house stocks under flat 19Ah: 3, 4, 7, 8, 32h,
/// 33h and 20h..26h.
pub fn stocked_kind(k: u32) -> bool {
    matches!(k, 3 | 4 | 7 | 8 | 0x32 | 0x33 | 0x20..=0x26)
}

/// 6103A: a shelf `index` of `kind` stocked under `shelf` for a building
/// of kind `building` (under 15h) and `quality`: one group from the
/// building's row of the kind's table (186639.., up to its first 0),
/// then items of it (kind-2 objects at the player's entity, word +17h
/// the shelf, fresh ids of the world's class) while a d100 stays at or
/// under a chance halving from 50: groups 6 and 0Ch clothes for the
/// player's sex (+40h bit 0), 4 a magic item on the shelf itself (60430),
/// 7 a book of kind (quality + 3) / 5, others any item of the group.
fn stock_shelf(
    m: &mut Machine,
    h: &mut impl EnterHooks,
    shelf: u32,
    kind: u32,
    quality: u32,
    building: u32,
    index: u32,
) -> Option<()> {
    if building >= 0x15 {
        return Some(());
    }
    let (n, row) = if kind < 2 {
        (3, 0x18_6639 + building * 3)
    } else if kind < 4 {
        (0xC, 0x18_6678 + building * 0xC)
    } else if kind < 0xB {
        (0xC, 0x18_6774 + building * 0xC)
    } else if kind < 0xF {
        (5, 0x18_6870 + building * 5)
    } else {
        (0xB, 0x18_68D9 + building * 0xB)
    };
    let mut c = 0;
    while c < n && m.r8(row + c) != 0 {
        c += 1;
    }
    let pick = range(m, 0, c as i32 - 1)? as u32;
    let mut chance = 100i32;
    loop {
        let p = object::create_child(m, shelf, 0, 0x6B)?;
        m.w8(p, 2);
        let pe = m.r32(PLAYER_ENTITY);
        for off in [7, 0xB, 0xF] {
            m.w32(p + off, m.r32(pe + off));
        }
        m.w16(p + 0x17, index as u16);
        let id = object::new_id(m, m.r32(m.r32(WORLD) + 0x1F) >> 16);
        m.w32(p + 0x1F, id);
        let g = m.r8(row.wrapping_add(pick)) as u32;
        let mut items = Items(h);
        match g {
            6 | 0xC => {
                let sex = if m.r16(m.r32(PLAYER) + 0x40) & 1 == 0 { 6 } else { 0xC };
                random_item(m, &mut items, sex, p + 0x47)?
            }
            4 => {
                items.0.call(m, 0x6_0430, &[shelf + 0x47, 0xFFFF_FFFF]);
            }
            7 => item_of_kind(m, &mut items, 7, (quality + 3) / 5, p + 0x47)?,
            _ => random_item(m, &mut items, g, p + 0x47)?,
        }
        if m.faulted() {
            return None;
        }
        chance >>= 1;
        if (rand(m) % 100) as i32 > chance {
            break;
        }
    }
    Some(())
}

/// 14853: the house's shelves stocked (6103A) from its block object `b`
/// (+47h the flats' count, +4Ch them, 42h bytes each): flats 1A2h, and
/// 19Ah of a stocked kind (1490D, byte +2), for the building `rec`.
fn stock(m: &mut Machine, h: &mut impl EnterHooks, b: u32, rec: u32) -> Option<()> {
    let n = m.r8(b.wrapping_add(0x47)) as u32;
    let mut e = m.r32(b.wrapping_add(0x4C));
    for i in 0..n {
        let w = m.r16(e);
        let k = m.r8(e.wrapping_add(2)) as u32;
        if w == 0x1A2 || (w == 0x19A && stocked_kind(k)) {
            let (q, b) = (m.r8(rec + 0x19) as u32, m.r8(rec + 0x18) as u32);
            stock_shelf(m, h, SHELF, k, q, b, i)?;
        }
        if m.faulted() {
            return None;
        }
        e = e.wrapping_add(0x42);
    }
    Some(())
}

/// 99D0D: [190BE4] whether it is day (minute of the day 169h..437h), and
/// each kind-22h object under `o` of flat 0Fh or 10h (word +1Bh's low 5
/// bits) flagged +16h bit 1.
fn lights(m: &mut Machine, o: u32) {
    let day = m.r32(CLOCK) % 0x5A0;
    m.w32(0x19_0BE4, (day > 0x168 && day < 0x438) as u32);
    let first = m.r32(o + 0x3F);
    object::post_order(m, first, &mut |m, o| {
        let f = m.r16(o + 0x1B) & 0x1F;
        if m.r8(o) == 0x22 && (f == 0xF || f == 0x10) {
            m.w8(o + 0x16, m.r8(o + 0x16) | 2);
        }
        0
    });
}

/// 871FA: the house of record `rec` (the area object with its id): the
/// shelf emptied and stocked (14853, from the house's first child), then,
/// when the house has a start flat (9A6D0 of kind 6), the player's
/// entity moved into it, its lights set (99D0D) and the area's people
/// cleared (4105A); else the "nothing of value" message.
fn house(m: &mut Machine, h: &mut impl EnterHooks, rec: u32) -> Option<()> {
    let o = object::find_by_id(m, m.r32(WORLD), m.r32(rec + 0x14));
    object::delete_children(m, SHELF)?;
    stock(m, h, m.r32(o.wrapping_add(0x3F)), rec)?;
    if o != 0 {
        if h.call(m, 0x9_A6D0, &[m.r32(o + 0x3F), 6]) == 0 {
            h.call(m, 0x7_CBA1, &[0x17_6CDD]);
        } else {
            object::move_to(m, o, m.r32(PLAYER_ENTITY));
            lights(m, o);
            clear_people(m)?;
        }
    }
    if m.faulted() {
        None
    } else {
        Some(())
    }
}

/// 87281: going in at a house's front door (`rec`, its building record;
/// none: "This house has nothing of value"). A d (rand) noted at 195F5E;
/// when the door lets the player in (86F50): [195A9C] the record,
/// [195D84] its kind's entry of 186503; the shelf emptied; the door
/// locked for good behind the player's own house, else until closing
/// (4B4A2, at level 5); the welcome box of a shop (kinds under 0Eh but 1
/// and 3); the house set up (871FA); sounds off (69D36), 76CF7; inside a
/// building (outdoors 2), [1940D5] bit 1, [195CB8] and [1A4A1D] cleared;
/// the doors locked by the hours (4B5CF) unless nested; a new building
/// ([1A4C94]) resets [1A4C8C]. None where the original faults.
pub fn front_door(m: &mut Machine, h: &mut impl EnterHooks, rec: u32) -> Option<()> {
    if rec == 0 {
        h.call(m, 0x7_CBA1, &[0x17_6CFE]);
        return Some(());
    }
    let d = rand(m);
    m.w16(0x19_5F5E, d as u16);
    if may_enter(m, h, rec)? == 0 {
        return Some(());
    }
    m.w32(0x19_5A9C, rec);
    m.w32(0x19_5D84, m.r32(0x18_6503 + m.r8(rec + 0x18) as u32 * 4));
    object::delete_children(m, SHELF)?;
    if m.r32(rec + 0x14) == m.r32(m.r32(PLAYER) + 0x74) {
        let until = m.r32(CLOCK).wrapping_add(10_000_000);
        lock_door(m, rec, 0xFF, until);
    } else {
        let t = until_closing(m, rec);
        let until = m.r32(CLOCK).wrapping_add(t);
        lock_door(m, rec, 5, until);
    }
    let k = m.r8(rec + 0x18);
    if k < 0xE && k != 1 && k != 3 {
        welcome(m, h, rec);
    }
    house(m, h, rec)?;
    h.call(m, 0x6_9D36, &[]);
    h.call(m, 0x7_6CF7, &[]);
    m.w8(OUTDOORS, 2);
    m.w8(0x19_40D5, m.r8(0x19_40D5) | 2);
    m.w32(0x19_5CB8, 0);
    m.w8(0x1A_4A1D, 0);
    if m.r8(crate::enter::NESTED) == 0 {
        crate::calendar::lock_shop(m)?;
    }
    if m.r32(rec + 0x14) != m.r32(0x1A_4C94) {
        m.w32(0x1A_4C8C, 0);
        m.w32(0x1A_4C94, m.r32(rec + 0x14));
    }
    Some(())
}

/// 7E5C2: the area's flats of kind 2Fh (the world's children) gridded
/// into the 400h-slot table at 1940E4 (cleared first) by their place
/// against the world's corner in 400h steps, the grid shifted
/// ([195CE0], [195CE4]) so the lowest sits at 0 (from at most 10000
/// below).
pub fn grid_flats(m: &mut Machine) {
    grid(m, 0x2F, 10, 0x351, true);
}

/// 7E74E: the same for kind 26h in 1000h steps, unshifted.
pub fn grid_people(m: &mut Machine) {
    grid(m, 0x26, 12, 0x370, false);
}

fn grid(m: &mut Machine, kind: u8, shift: u32, line: u32, shifted: bool) {
    const GRID: u32 = 0x19_40E4;
    let world = m.r32(WORLD);
    memset_at(m, GRID, 0, 0x1000, SUPPORT_C, line, 0x1000);
    let (mut dx, mut dz) = (0, 0);
    if shifted {
        let (mut lx, mut lz) = (10000i32, 10000i32);
        let mut o = m.r32(world + 0x3F);
        while o != 0 && !m.faulted() {
            if m.r8(o) == kind {
                let x = m.r32(o + 7).wrapping_sub(m.r32(world + 7)) as i32;
                if x < lx {
                    lx = x;
                }
                let z = m.r32(o + 0xF).wrapping_sub(m.r32(world + 0xF)) as i32;
                if z < lz {
                    lz = z;
                }
            }
            o = m.r32(o + 0x37);
        }
        dx = if lx < 0 { lx.wrapping_neg() } else { 0 };
        dz = if lz < 0 { lz.wrapping_neg() } else { 0 };
        m.w32(0x19_5CE0, dx as u32);
        m.w32(0x19_5CE4, dz as u32);
    }
    let step = 1i32 << shift;
    let mut o = m.r32(world + 0x3F);
    while o != 0 && !m.faulted() {
        if m.r8(o) == kind {
            let z = (m.r32(o + 0xF).wrapping_sub(m.r32(world + 0xF)) as i32).wrapping_add(dz);
            let x = (m.r32(o + 7).wrapping_sub(m.r32(world + 7)) as i32).wrapping_add(dx);
            let slot = (z / step).wrapping_shl(5).wrapping_add(x / step);
            m.w32(GRID.wrapping_add(slot.wrapping_shl(2) as u32), o);
        }
        o = m.r32(o + 0x37);
    }
}

/// 28E24: thing `o` (in a dungeon with an automap, not yet flagged +15h
/// bit 7) flagged and its id's bit set in the automap's marks.
pub fn mark_one(m: &mut Machine, o: u32) {
    if o == 0 || m.r8(OUTDOORS) != 3 || m.r32(AUTOMAP) == 0 || m.r16(o + 0x15) & 0x80 != 0 {
        return;
    }
    m.w8(o + 0x15, m.r8(o + 0x15) | 0x80);
    let id = m.r32(o + 0x1F);
    let at = ((id & 0xFFFF) >> 3).wrapping_add(m.r32(AUTOMAP)).wrapping_add(0x847);
    m.w8(at, m.r8(at) | (1u8 << (id & 7)));
}

/// 28EAA: the automap object found or made (27515) and kept.
pub fn find_automap(m: &mut Machine) -> Option<()> {
    automap_object(m)?;
    m.w32(AUTOMAP, m.r32(AUTOMAP_FOUND));
    Some(())
}

/// 27947: the automap's map buffer [196DA4] of 1000h bytes a block of
/// the location (+20h x +21h; its size at [196DA8]) from the heap,
/// cleared.
pub fn automap_buffer(m: &mut Machine) {
    let loc = m.r32(LOCATION);
    let n = (m.r8(loc + 0x20) as u32 * m.r8(loc + 0x21) as u32).wrapping_mul(0x1000);
    m.w32(0x19_6DA8, n);
    let p = crate::heap::alloc(m, n, AUTOMAP_C, 0x246);
    m.w32(0x19_6DA4, p);
    memset_at(m, p, 0, n, AUTOMAP_C, 0x247, 4);
}

/// 88213: location `i` of the region's table [196A9C] (11h bytes each)
/// marked visited: +7 bit 6 cleared, then +4 bit 30 from `seen`'s bit 0.
pub fn mark_location(m: &mut Machine, i: u32, seen: u32) {
    let rec = m.r32(0x19_6A9C).wrapping_add(i.wrapping_mul(0x11));
    m.w8(rec + 7, m.r8(rec + 7) & 0xBF);
    m.w32(rec + 4, m.r32(rec + 4) | (seen & 1) << 30);
}

/// 86A71: a shop keeper (kind 20h) of a building that is not of kind
/// 0Bh, 0Eh or 0Fh leaves 90 times in 100 (one d100); of those kinds
/// always: +17h and +18h cleared, +15h bit 6 set.
pub fn send_home(m: &mut Machine, o: u32) {
    if m.r8(o) != 0x20 {
        return;
    }
    let k = m.r8(building_record(m, o) + 0x18);
    if (k < 0xB || (k > 0xB && !(0xE..=0xF).contains(&k))) && rand(m) % 100 >= 0x5A {
        return;
    }
    m.w8(o + 0x17, 0);
    m.w8(o + 0x18, 0);
    m.w8(o + 0x15, m.r8(o + 0x15) | 0x40);
}

/// The town map's notes: the at%05d.atf file of the world root's id kind
/// (under the hard-disk root), held in the 50000-byte buffer [195C44]
/// while one is added. A clock dword, then per note its x and y words and
/// its name (NUL-terminated).
const FMT_NOTES: u32 = 0x17_07B8;
const NOTE_X: u32 = 0x19_0D68;
const NOTE_Y: u32 = 0x19_0D6A;
const NOTES_CHANGED: u32 = 0x19_0CE5;

struct NoteBox<'a, H: crate::text::TextHooks>(&'a mut H);

impl<H: crate::text::TextHooks> crate::archive::ArchiveHooks for NoteBox<'_, H> {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.0.error(m, msg);
    }
}

/// 281AF: the notes' length in [195C44] - 4 plus, per note until one
/// whose first byte is 0, 5 and its name's length.
pub fn notes_length(m: &Machine) -> u32 {
    let mut n = 0u32;
    let mut p = m.r32(COPY).wrapping_add(4);
    while m.r8(p) != 0 {
        let len = crate::cstring::strlen(m, p.wrapping_add(4));
        n = n.wrapping_add(5).wrapping_add(len);
        p = p.wrapping_add(len).wrapping_add(5);
    }
    n.wrapping_add(4)
}

/// 284DA: is there a note named `name` (stricmp) among those in [195C44]
/// - until one whose first word is 0 (281AF stops at a 0 byte: kept).
pub fn has_note(m: &Machine, name: u32) -> bool {
    let mut p = m.r32(COPY).wrapping_add(4);
    while m.r16(p) != 0 {
        if crate::cstring::stricmp(m, p.wrapping_add(4), name) == 0 {
            return true;
        }
        p = p.wrapping_add(crate::cstring::strlen(m, p.wrapping_add(4))).wrapping_add(5);
    }
    false
}

/// 2829B: a note named `name` at [190D68], [190D6A] appended after the
/// notes (281AF; checked strcpy, size 4 noted, automap.c 337h), and
/// [190CE5] set.
pub fn add_note(m: &mut Machine, name: u32) {
    m.w8(NOTES_CHANGED, 1);
    let at = notes_length(m);
    let buf = m.r32(COPY);
    m.w16(buf.wrapping_add(at), m.r16(NOTE_X));
    m.w16(buf.wrapping_add(at).wrapping_add(2), m.r16(NOTE_Y));
    crate::cstring::strcpy_at(m, buf.wrapping_add(at).wrapping_add(4), name, 4, AUTOMAP_C, 0x337);
}

/// 287BD (automap.c): building record `rec`'s name (8BD50) noted on the
/// town map at object `obj`'s place: [195C44]'s 50000 bytes cleared (its
/// buffer is 2804h: kept), the notes file named in 1903A4; when it exists
/// (6CE7E, under the hard-disk root) it is loaded (6CB53; 6D13E sends .atf
/// names to the hard-disk root too) and, if it already holds the name
/// (284DA), that is all. Its clock is set either way. The note
/// goes at x = (obj - world root)'s x >> 6 and y = the block's +21h times
/// 64, less its z >> 6, less 1 (2829B), and the notes are written back
/// (6CD10, 281AF bytes). The name may live in 1903A4 (a TEXT.RSC
/// record), where the file name overwrites it (kept). None where the
/// original faults or a load ends the game.
pub fn mark_place<H: crate::text::TextHooks>(m: &mut Machine, h: &mut H, obj: u32, rec: u32) -> Option<()> {
    let name = crate::names::building_name(m, h, rec)?;
    let buf = m.r32(COPY);
    memset_at(m, buf, 0, 50000, AUTOMAP_C, 0x3C3, 4);
    mc_site(m, AUTOMAP_C, 0x3C4);
    let kind = m.r32(m.r32(WORLD) + 0x1F) >> 16;
    crate::printf::sprintf_args(m, NAME, FMT_NOTES, &[kind])?;
    if crate::disk::exists_hd(m, NAME)? != 0 {
        crate::disk::load_file(m, &mut NoteBox(h), NAME, m.r32(COPY))?;
        let buf = m.r32(COPY);
        m.w32(buf, m.r32(CLOCK));
        memcpy_at(m, buf, buf, 50000, AUTOMAP_C, 0x3CA, 4);
        if has_note(m, name) {
            return Some(());
        }
    } else {
        let buf = m.r32(COPY);
        m.w32(buf, m.r32(CLOCK));
    }
    let root = m.r32(WORLD);
    let dx = (m.r32(obj.wrapping_add(7)).wrapping_sub(m.r32(root + 7)) as i32) >> 6;
    let dz = (m.r32(obj.wrapping_add(0xF)).wrapping_sub(m.r32(root + 0xF)) as i32) >> 6;
    let block = m.r8(m.r32(LOCATION) + 0x21) as i32;
    m.w16(NOTE_Y, (block * 0x40 - dz - 1) as u32 as u16);
    m.w16(NOTE_X, dx as u32 as u16);
    add_note(m, name);
    mc_site(m, AUTOMAP_C, 0x3DA);
    let kind = m.r32(m.r32(WORLD) + 0x1F) >> 16;
    crate::printf::sprintf_args(m, NAME, FMT_NOTES, &[kind])?;
    let n = notes_length(m);
    crate::disk::write_hd(m, NAME, m.r32(COPY), n)?;
    Some(())
}
