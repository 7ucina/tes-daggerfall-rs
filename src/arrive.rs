//! Arriving in an area (maplogic.c): a town's area entered when the
//! player walks into its rectangle (86B0B) and a dungeon loaded (86794),
//! with the state they set up - the town's wandering people (people.c
//! 3FC4B, 4037E, 405EB, 8661C), quest objects' look (4CA9D/4C8EB), the
//! guild halls marked on the map (28D1A), the dungeon's sky colours
//! (engsupp.c 1478F), its tower door (461E9 with 461A3/46114), its
//! random-monster markers' creatures (263D0/2631D) and the marker
//! counts (objcode.c 9A663).
//!
//! The blocks are built by the port: a town's by townblock.rs (1EC32) and
//! a dungeon's one block at a time by dungeonblock.rs (35D6D, each block
//! record at 19676C), through `EnterHooks::town_blocks` and
//! `dungeon_block` (hooks whose callers stub the builders override them
//! to go by address). 25BDD (a random encounter's creature,
//! encounter.rs), C7FD9 (a
//! distance), CD33A (palette), 135E39 and the builders' own XnGine
//! callees, and everything else unported, go through `EnterHooks::call`.

use crate::archive::{self, ArchiveHooks};
use crate::area;
use crate::creature::CreatureHooks;
use crate::cstring::{memcpy_at, memset_at};
use crate::enter::{
    clear_people, delete_class, greets, leave, walk_all, EnterHooks, LOCATION, NESTED, OUTDOORS, PLAYER,
    PLAYER_ENTITY, WORLD,
};
use crate::guards::{step_aside, GuardHooks};
use crate::guild::membership;
use crate::itemgen::ItemHooks;
use crate::keep;
use crate::machine::Machine;
use crate::map::{self, CURRENT_LOCATION};
use crate::monster::MonsterHooks;
use crate::object;
use crate::qcom::QcomHooks;
use crate::random::{rand, range, rem0, srand};
use crate::dungeonblock::{self, DungeonHooks};
use crate::townblock::{self, TownHooks};

const MAPLOGIC_C: u32 = 0x17_6C94;
const ENGSUPP_C: u32 = 0x17_02D4;
/// The world's id as last entered from (876AD) and the count of entries.
const ENTRIES: u32 = 0x18_7F2C;
/// The player as saved on going down into a dungeon.
const SAVED_PLAYER: u32 = 0x19_5FB1;
/// The people the area has and is to have.
const PEOPLE_COUNT: u32 = 0x19_96F4;
const PEOPLE_WANTED: u32 = 0x19_96E8;
const PEOPLE_RANGE: u32 = 0x19_96F0;
const CREATURES: u32 = 0x19_5B14;
/// The dungeon's blocks (4 bytes each) and their count.
const DUNGEON_BLOCKS: u32 = 0x19_676C;
const BLOCK_COUNT: u32 = 0x19_6AB3;
const BLOCKS_BSA: u32 = 0x19_6AA0;
/// The tower's door found (461E9) and the nearest model (461A3).
const TOWER: u32 = 0x19_9720;
const NEAREST: u32 = 0x19_9714;
const NEAREST_DIST: u32 = 0x19_9718;
/// The climate kinds' sky colour bytes (by 1FFF1's terrain).
const SKY_KIND: u32 = 0x17_CA0A;
const SKY_BASE: u32 = 0x17_9954;
const SKY_SET: u32 = 0x17_995C;
const SKY: u32 = 0x17_9966;
/// The dungeon's two 100h-byte tables of creatures 263D0 rolls (25BDD).
const LIGHTS_LOW: u32 = 0x19_50EC;
const LIGHTS_HIGH: u32 = 0x19_51EC;
const SAY: u32 = 0x19_03A4;
const TEXT_WORK: u32 = 0x19_0FE4;

/// The ported callees' hooks, each passed on to `EnterHooks::call` by
/// address with the registers the original passes.
pub struct Calls<'a, H: EnterHooks>(pub &'a mut H);

impl<H: EnterHooks> TownHooks for Calls<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.call(m, addr, args)
    }
}

impl<H: EnterHooks> DungeonHooks for Calls<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.call(m, addr, args)
    }
}

/// 1EC32 run by the port (`EnterHooks::town_blocks`' default).
pub fn town_blocks(m: &mut Machine, h: &mut impl EnterHooks) -> Option<()> {
    townblock::blocks(m, &mut Calls(h))
}

/// 35D6D run by the port (`EnterHooks::dungeon_block`'s default).
pub fn dungeon_block(m: &mut Machine, h: &mut impl EnterHooks, rec: u32) -> Option<()> {
    dungeonblock::block(m, &mut Calls(h), rec)
}

impl<H: EnterHooks> ArchiveHooks for Calls<'_, H> {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.0.error(m, msg);
    }
}

impl<H: EnterHooks> ItemHooks for Calls<'_, H> {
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

impl<H: EnterHooks> MonsterHooks for Calls<'_, H> {
    fn outfitted(&mut self, m: &mut Machine, creature: u32) {
        self.0.call(m, 0x4_D195, &[creature]);
    }
}

impl<H: EnterHooks> CreatureHooks for Calls<'_, H> {
    fn texture(&mut self, m: &mut Machine, id: u32) -> u32 {
        self.0.call(m, 0x13_5D00, &[id, 5, 0])
    }
    fn texture_wait(&mut self, m: &mut Machine) {
        self.0.call(m, 0x13_5E39, &[]);
    }
    fn extra_pictures(&mut self, m: &mut Machine, id: u32) {
        self.0.call(m, 0xC_DC99, &[id]);
    }
    fn animation(&mut self, m: &mut Machine, creature: u32) {
        self.0.call(m, 0x6_2700, &[creature, 0, 0x30]);
    }
    fn treasure_extra(&mut self, m: &mut Machine, creature: u32) {
        self.0.call(m, 0x6_14FB, &[creature]);
    }
    fn place(&mut self, m: &mut Machine, creature: u32) -> u32 {
        self.0.call(m, 0x7_7960, &[creature, 0x60, 0x12C])
    }
}

impl<H: EnterHooks> GuardHooks for Calls<'_, H> {
    fn heading(&mut self, m: &mut Machine, x0: u32, z0: u32, x1: u32, z1: u32) -> u32 {
        self.0.call(m, 0xC_808D, &[x0, z0, x1, z1])
    }
    fn place_guard(&mut self, m: &mut Machine, guard: u32) -> u32 {
        self.0.call(m, 0x7_7960, &[guard, 0x200, 0x800])
    }
    fn dress(&mut self, m: &mut Machine, person: u32) {
        self.0.call(m, 0x4_10D7, &[person]);
    }
    fn polar(&mut self, m: &mut Machine, angle: u32, radius: u32, x: u32, z: u32) {
        self.0.call(m, 0xC_E6E2, &[angle, radius, x, z]);
    }
    fn ground(&mut self, m: &mut Machine, x: u32, z: u32) -> u32 {
        self.0.call(m, 0x14_B45B, &[x, z])
    }
    fn free_spot(&mut self, m: &mut Machine, person: u32, x: u32, z: u32) -> u32 {
        self.0.call(m, 0x4_083A, &[person, x, z])
    }
}

/// The quest relink's fatal box (50069) is the archive error's.
impl<H: EnterHooks> QcomHooks for Calls<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if addr == 0x5_0069 {
            self.0.error(m, args[0]);
            return 0;
        }
        self.0.call(m, addr, args)
    }
}

/// 8661C: is (x, z) strictly inside the current area (the world's corner
/// and the block's +20h/+21h sizes in 1000h steps)? Never outside an area.
pub fn in_area(m: &Machine, x: u32, z: u32) -> bool {
    let world = m.r32(WORLD);
    let block = m.r32(LOCATION);
    let (x, z) = (x as i32, z as i32);
    let (wx, wz) = (m.r32(world + 7) as i32, m.r32(world + 0xF) as i32);
    !(m.r16(world + 0x1B) == 0xFFFF
        || x <= wx
        || ((m.r8(block + 0x20) as u32) << 12).wrapping_add(wx as u32) as i32 <= x
        || z <= wz
        || ((m.r8(block + 0x21) as u32) << 12).wrapping_add(wz as u32) as i32 <= z)
}

/// 4037E: how many people a town should have about: none outside an
/// area, outside a town, in a town of kind 4, 7 or above 8, with the
/// character's +43h byte 9 or more, with creatures about, with the player
/// outside the town's rectangle (8661C) or the people flag [199808] clear;
/// else the block's width x height x 2, kept within 8..1Eh, halved where
/// the terrain kind's sky byte is above 2.
pub fn people_wanted(m: &mut Machine) -> u32 {
    let world = m.r32(WORLD);
    if m.r16(world + 0x1B) == 0xFFFF || m.r8(OUTDOORS) != 1 {
        return 0;
    }
    let block = m.r32(LOCATION);
    let kind = m.r8(block + 0x22);
    if kind == 4 || kind == 7 || kind > 8 || m.r8(m.r32(PLAYER) + 0x43) >= 9 || m.r32(CREATURES) != 0 {
        return 0;
    }
    let pe = m.r32(PLAYER_ENTITY);
    if !in_area(m, m.r32(pe + 7), m.r32(pe + 0xF)) || m.r32(0x19_9808) == 0 {
        return 0;
    }
    let block = m.r32(LOCATION);
    let n = (m.r8(block + 0x21) as u32).wrapping_mul(m.r8(block + 0x20) as u32).wrapping_mul(2).clamp(8, 0x1E);
    let t = map::climate_kind(m);
    if m.r8(0x19_5E2Au32.wrapping_add(t)) > 2 {
        ((n as i32) >> 1) as u32
    } else {
        n
    }
}

/// 3FC4B: the town's people made up to the number wanted (4037E): each a
/// 3-byte child of the world (8DCE3) stepping aside as a guard would
/// (401F1); [1996F0] the range they keep (405EB: 1 outside an area, else
/// C1Ch). None where a deletion in 401F1 faults.
pub fn people(m: &mut Machine, h: &mut impl EnterHooks) -> Option<()> {
    let n = people_wanted(m);
    m.w32(PEOPLE_WANTED, n);
    if m.r32(PEOPLE_COUNT) == 0 && m.r32(PEOPLE_WANTED) == 0 {
        return Some(());
    }
    people_range(m);
    let mut i = m.r32(PEOPLE_COUNT) as i32;
    while i < m.r32(PEOPLE_WANTED) as i32 {
        let p = object::create_child(m, m.r32(WORLD), 0, 3)?;
        step_aside(m, &mut Calls(h), p)?;
        i += 1;
    }
    Some(())
}

/// 405EB: the range the town's people keep [1996F0]: 1 outside an area
/// (the world's +1Bh word FFFFh), else C1Ch.
pub fn people_range(m: &mut Machine) {
    let r = if m.r16(m.r32(WORLD) + 0x1B) == 0xFFFF { 1 } else { 0xC1C };
    m.w32(PEOPLE_RANGE, r);
}

/// 4C8EB: a quest's person (kind 8 with a faction word at +47h) of a
/// faction whose top (up the +58h links of 192EE's record) is not a guild
/// (6Ch, 2Ah, 28h, 29h), itself of type 2, 0Ch or 4, not in a building of
/// kind 0Bh or 0Eh nor (outside a dungeon) of kind 1 or 10h on: flagged
/// (+49h bit 7) when rand() mod 100 is at most 50 (type 4) or 25.
fn quest_look(m: &mut Machine, o: u32) {
    if m.r8(o) != 8 {
        return;
    }
    let rec = crate::qinit::building_record(m, o);
    if rec != 0 && (m.r8(rec + 0x18) == 0xB || m.r8(rec + 0x18) == 0xE) {
        return;
    }
    if m.r8(OUTDOORS) != 3 && (rec == 0 || m.r8(rec + 0x18) >= 0x10 || m.r8(rec + 0x18) == 1) {
        return;
    }
    let w = o + 0x47;
    if m.r16(w) == 0 {
        return;
    }
    let f = crate::faction::find(m, m.r16(w) as i16 as u32);
    let mut top = f;
    while m.r32(top + 0x58) != 0 {
        if m.faulted() {
            return;
        }
        top = m.r32(top + 0x58);
    }
    if matches!(m.r16(top + 0x21), 0x6C | 0x2A | 0x28 | 0x29) {
        return;
    }
    let t = m.r8(f);
    if t != 2 && t != 0xC && t != 4 {
        return;
    }
    let limit = if t == 4 { 0x32 } else { 0x19 };
    let roll = rem0(rand(m) as i32, 100);
    if roll <= limit {
        m.w8(w + 2, m.r8(w + 2) | 0x80);
    }
}

/// 4CA9D: outside a dungeon, or in one whose world id is of class C36Bh,
/// C36Dh or C371h, each quest person's look rolled (4C8EB over the world,
/// post-order) from the seed clock / 5A0h (the day; the minute of the day
/// passed too, unused), the random seed put back after.
pub fn quest_looks(m: &mut Machine) {
    let saved = rand(m);
    let class = m.r32(m.r32(WORLD) + 0x1F) >> 16;
    if m.r8(OUTDOORS) != 3 || class == 0xC36B || class == 0xC36D || class == 0xC371 {
        srand(m, m.r32(keep::CLOCK) / 0x5A0);
        let world = m.r32(WORLD);
        object::post_order(m, world, &mut |m, o| {
            quest_look(m, o);
            0
        });
        srand(m, saved);
    }
}

/// 28D1A: the halls of the guilds the player belongs to (Mages 6Ch by
/// membership of 0, Fighters 2Ah of 3) marked on the map (287BD on the
/// building's object, 8E925 by its id, and record).
pub fn guild_marks(m: &mut Machine, h: &mut impl EnterHooks) {
    let mut fighters = 0xFFFF_FFFB_u32;
    let mut mages = 0xFFFF_FFFB_u32;
    if membership(m, 0) != 0 {
        mages = 0x6C;
    }
    if membership(m, 3) != 0 {
        fighters = 0x2A;
    }
    let block = m.r32(LOCATION);
    let mut rec = m.r32(block + 0x2B);
    let mut i = 0i32;
    while i < m.r16(m.r32(LOCATION) + 0x29) as i32 {
        let g = m.r16(rec + 0x12) as u32;
        if g == fighters || g == mages {
            let o = object::find_by_id(m, m.r32(WORLD), m.r32(rec + 0x14));
            h.call(m, 0x2_87BD, &[o, rec]);
        }
        rec = rec.wrapping_add(0x1A);
        i += 1;
    }
}

/// 86B0B: the player walked into town `id`'s rectangle (not the area
/// already entered): the old area's objects of the world's class gone
/// when outside any; the town read (1E3D3) and its object and block
/// copied over the world's and [195BDC]; the ground height under the
/// world's corner; the automap buffer (27947), the blocks (1EC32, None
/// where they end the game or fault), the
/// location marked seen (88213), people gridded (7E74E), the people
/// list emptied (4105A), quest looks rolled (4CA9D), shop keepers sent
/// home (86A71 over the world); a pending flag-8 entry (9A6D0). Unless
/// 876AD is re-entering: wandering people (3FC4B), quest objects relinked
/// (4C759), kept state back (7F8AE), guild halls marked (28D1A) and the
/// welcome - TEXT.RSC 208h + the location's +0Ch for kinds 4, 7, 0Ah and
/// 0Ch, else "You are entering %s" with [195BDC] (the block's name).
/// Then the counts and [19599C] = the clock + 578h..6A4h. None where a
/// deletion faults or the game ends.
pub fn enter_town(m: &mut Machine, h: &mut impl EnterHooks, id: u32) -> Option<()> {
    if m.r16(m.r32(WORLD) + 0x1B) as u32 == id {
        return Some(());
    }
    h.call(m, 0x6_9D36, &[]);
    walk_all(m);
    let world = m.r32(WORLD);
    if m.r16(world + 0x1B) == 0xFFFF {
        delete_class(m, m.r32(world + 0x3F), m.r32(world + 0x1F))?;
    }
    area::town(m, &mut Calls(h), area::CURRENT, id)?;
    memcpy_at(m, m.r32(WORLD), m.r32(area::CURRENT + 0xC), 0x37, MAPLOGIC_C, 0x16D, 4);
    memcpy_at(m, m.r32(LOCATION), m.r32(area::CURRENT + 0x10), 0x30, MAPLOGIC_C, 0x16E, 4);
    let world = m.r32(WORLD);
    let y = h.call(m, 0x14_B45B, &[m.r32(world + 7), m.r32(world + 0xF)]);
    m.w32(m.r32(WORLD) + 0xB, y);
    keep::automap_buffer(m);
    h.town_blocks(m)?;
    keep::mark_location(m, id, 1);
    keep::grid_people(m);
    h.call(m, 0x7_6CF7, &[]);
    clear_people(m)?;
    quest_looks(m);
    let world = m.r32(WORLD);
    object::post_order(m, world, &mut |m, o| {
        keep::send_home(m, o);
        0
    });
    if m.r32(ENTRIES) != 0 {
        let world = m.r32(WORLD);
        h.call(m, 0x9_A6D0, &[world, 8]);
        m.w32(ENTRIES, 0);
    }
    if m.r8(NESTED) == 0 {
        people(m, h)?;
        crate::quests::relink(m, &mut Calls(h))?;
        keep::restore(m)?;
        guild_marks(m, h);
        let loc = m.r32(CURRENT_LOCATION);
        if greets((m.r32(loc + 4) << 2) >> 0x1B) {
            h.call(m, 0x4_A6B5, &[m.r8(loc + 0xC) as u32 + 0x208, 0, 0]);
            h.call(m, 0x7_CBA1, &[TEXT_WORK]);
        } else {
            let at = m.r32(LOCATION);
            crate::disk::sprintf_at(m, MAPLOGIC_C, 0x191, SAY, 0x17_6CC9, &[at])?;
            h.call(m, 0x7_CBA1, &[SAY]);
        }
    }
    m.w32(0x19_5CB8, 0);
    m.w8(0x19_629B, 0);
    m.w32(0x19_5D48, 10000);
    m.w32(0x12_DE00, 10000);
    let r = range(m, 0x578, 0x6A4)?;
    m.w32(0x19_599C, m.r32(keep::CLOCK).wrapping_add(r as u32));
    walk_all(m);
    if m.faulted() { None } else { Some(()) }
}

/// 1478F: a dungeon's sky colours: unless the terrain kind's sky byte is
/// 1, seeded by the world's class, the five words at 179966 (first the
/// ten bytes at 17995C copied there) each the kind's base word plus a
/// roll 0..4 (2 counting as 4); the seed put back. (With a sky byte of 1
/// the seed is left as the world's class.)
pub fn sky_colours(m: &mut Machine) -> Option<()> {
    let saved = rand(m);
    srand(m, m.r32(m.r32(WORLD) + 0x1F) >> 16);
    let t = map::climate_kind(m);
    let k = m.r8(SKY_KIND.wrapping_add(t)) as u32;
    if k != 1 {
        memcpy_at(m, SKY, SKY_SET, 10, ENGSUPP_C, 0x117, 10);
        for i in 0..5u32 {
            let mut v = range(m, 0, 4)?;
            if v == 2 {
                v = 4;
            }
            let base = m.r16(SKY_BASE + k * 2);
            m.w16(SKY + i * 2, (v as u16).wrapping_add(base));
        }
        srand(m, saved);
    }
    Some(())
}

/// 461A3 (with its visit 46114): the nearest model (kind 20h) whose
/// height is strictly between -515h and -4AFh to the tower's spot (the
/// world's corner + 298h, 7F3h; C7FD9's distance, nearer than the last,
/// from 50000).
fn nearest_model(m: &mut Machine, h: &mut impl EnterHooks) -> u32 {
    m.w32(NEAREST_DIST, 50000);
    m.w32(NEAREST, 0);
    let world = m.r32(WORLD);
    object::post_order(m, world, &mut |m, o| {
        let y = m.r32(o + 0xB) as i32;
        if m.r8(o) == 0x20 && -0x515 < y && y < -0x4AF {
            let world = m.r32(WORLD);
            let d = h.call(
                m,
                0xC_7FD9,
                &[m.r32(o + 7), m.r32(o + 0xF), m.r32(world + 7).wrapping_add(0x298), m.r32(world + 0xF).wrapping_add(0x7F3)],
            );
            if (d as i32) < m.r32(NEAREST_DIST) as i32 {
                m.w32(NEAREST, o);
                m.w32(NEAREST_DIST, d);
            }
        }
        0
    });
    m.r32(NEAREST)
}

/// 461E9: for each of the dungeon's blocks of record 9 (bytes +0, +1
/// zero, word +2 & 3800h 800h, & 3FFh 9): the first marker of kind 8
/// (9A0A0) found again by its id (8E925), the model nearest the tower's
/// spot deleted (461A3, 8DA91) and a door made in its place: a 3Eh-byte
/// child of the marker's parent, kind 6, +1Dh 2BFh, +1Bh 0, a fresh id
/// of the world's class, at the world's corner + (298h, -501h, 7F3h).
/// None where a deletion faults.
pub fn tower_door(m: &mut Machine, h: &mut impl EnterHooks) -> Option<()> {
    let mut i = 0u32;
    while i < m.r8(BLOCK_COUNT) as u32 {
        let b = DUNGEON_BLOCKS + i * 4;
        let w = m.r16(b + 2);
        if m.r8(b) == 0 && m.r8(b + 1) == 0 && w & 0x3800 == 0x800 && w & 0x3FF == 9 {
            let world = m.r32(WORLD);
            let mk = crate::objcode::nth(m, world, 8, 0);
            // the grid read under the marker (9A915) faults off the grid
            if m.faulted() {
                return None;
            }
            m.w32(TOWER, mk);
            let world = m.r32(WORLD);
            let o = object::find_by_id(m, world, m.r32(m.r32(TOWER) + 0x1F));
            m.w32(TOWER, o);
            let model = nearest_model(m, h);
            if model != 0 {
                object::delete_tree(m, model)?;
            }
            let d = object::create_child(m, m.r32(m.r32(TOWER) + 0x43), 0, 0x3E)?;
            m.w8(d, 6);
            m.w16(d + 0x1D, 0x2BF);
            m.w16(d + 0x1B, 0);
            let id = object::new_id(m, m.r32(m.r32(WORLD) + 0x1F) >> 16);
            m.w32(d + 0x1F, id);
            let world = m.r32(WORLD);
            m.w32(d + 7, m.r32(world + 7).wrapping_add(0x298));
            m.w32(d + 0xB, m.r32(world + 0xB).wrapping_sub(0x501));
            m.w32(d + 0xF, m.r32(world + 0xF).wrapping_add(0x7F3));
        }
        i += 1;
    }
    Some(())
}

/// 263D0 (with its visit 2631D): the dungeon's random monsters: seeded
/// by the world's class, two 100h-byte tables of creatures drawn by 25BDD
/// (0: the dungeon's own table, then 1: table 13h); each random-monster
/// marker (kind 22h, record & 1Fh = 0Fh, file 638Fh) gets its creature
/// (+13h, which indexes the table) from the table its height picks
/// against its block's floor (+19h of the first kind-2Fh object up its
/// parents): above it the second; the seed put back. (The names
/// `lights`/`LIGHTS_*` are this module's first reading of it.)
pub fn lights(m: &mut Machine, h: &mut impl EnterHooks) {
    let saved = rand(m);
    srand(m, m.r32(m.r32(WORLD) + 0x1F) >> 16);
    for i in 0..0x100u32 {
        let v = h.call(m, 0x2_5BDD, &[0]);
        m.w8(LIGHTS_HIGH + i, v as u8);
    }
    for i in 0..0x100u32 {
        let v = h.call(m, 0x2_5BDD, &[1]);
        m.w8(LIGHTS_LOW + i, v as u8);
    }
    let world = m.r32(WORLD);
    object::post_order(m, world, &mut |m, o| {
        if m.r8(o) == 0x22 && m.r16(o + 0x1B) & 0x1F == 0xF {
            let mut b = o;
            while m.r8(b) != 0x2F {
                // no block up the parents: the original walks on at 0
                // for ever (the vectors keep lights inside blocks)
                if m.faulted() || b == 0 {
                    return 0;
                }
                b = m.r32(b + 0x43);
            }
            let table = if (m.r16(b + 0x19) as i16 as i32) < m.r32(o + 0xB) as i32 { LIGHTS_LOW } else { LIGHTS_HIGH };
            let v = m.r8(table + m.r16(o + 0x13) as u32);
            m.w16(o + 0x13, v as u16);
        }
        0
    });
    srand(m, saved);
}

/// 86794: load dungeon `n` of the region's list (-1: the one whose id is
/// the world's): the sounds off; outside any area, the world's class of
/// objects deleted; unless 876AD is re-entering, the player entity's +27h
/// set to its parent's id and the entity saved at 195FB1; the area left
/// (86D37); the dungeon read (1E1F1 / 1E0C6), its object and block over
/// the world's and [195BDC]; BLOCKS.BSA opened, each block built (35D6D,
/// None where one ends the game or faults;
/// 1967A1 set FEh for class C35Fh), the tower door (461E9), the archive
/// closed; links set up (64228), flats gridded (7E5C2), the sky colours
/// (1478F); in a dungeon now (1789FA 3); quest looks (4CA9D); the player
/// at the world's corner; the start marker (9A6D0 of 8; none is the fatal
/// "Invalid start marker."); the automap object (28EAA) and the start's
/// mark (28E24); the lights (263D0); HAZE.000 loaded into [195CF4] and
/// the palette (CD33A); quest objects relinked (4C759) unless re-entering;
/// the marks (28F56); the marker counts of kinds 9 and 10h (9A663); and
/// the say buffer emptied. None where a deletion faults or the game ends.
pub fn load_dungeon(m: &mut Machine, h: &mut impl EnterHooks, n: u32) -> Option<()> {
    h.call(m, 0x6_9D36, &[]);
    let world = m.r32(WORLD);
    if m.r16(world + 0x1B) == 0xFFFF {
        delete_class(m, m.r32(world + 0x3F), m.r32(world + 0x1F))?;
    }
    if m.r8(NESTED) == 0 {
        let pe = m.r32(PLAYER_ENTITY);
        m.w32(pe + 0x27, m.r32(m.r32(pe + 0x43) + 0x1F));
        memcpy_at(m, SAVED_PLAYER, m.r32(PLAYER_ENTITY), 0x37, MAPLOGIC_C, 0xEB, 4);
    }
    let world = m.r32(WORLD);
    let id = m.r32(world + 0x1F);
    leave(m, h, m.r16(world + 0x1B) as u32)?;
    if n == 0xFFFF_FFFF {
        area::dungeon_by_id(m, &mut Calls(h), area::CURRENT, id)?;
    } else {
        area::dungeon(m, &mut Calls(h), area::CURRENT, n)?;
    }
    memcpy_at(m, m.r32(WORLD), m.r32(area::CURRENT + 0xC), 0x37, MAPLOGIC_C, 0xF7, 4);
    memcpy_at(m, m.r32(LOCATION), m.r32(area::CURRENT + 0x10), 0x30, MAPLOGIC_C, 0xF8, 4);
    let bsa = archive::open(m, 0x17_6C9F, 0, false)?;
    m.w32(BLOCKS_BSA, bsa);
    if m.r32(m.r32(WORLD) + 0x1F) >> 16 == 0xC35F {
        m.w8(0x19_67A1, 0xFE);
    }
    let mut i = 0u32;
    while i < m.r8(BLOCK_COUNT) as u32 {
        h.dungeon_block(m, DUNGEON_BLOCKS + i * 4)?;
        i += 1;
    }
    tower_door(m, h)?;
    archive::close(m, m.r32(BLOCKS_BSA));
    crate::links::set_up(m, |m, msg| h.error(m, msg))?;
    keep::grid_flats(m);
    sky_colours(m)?;
    m.w8(0x19_628C, 0);
    m.w32(0x19_5CB8, 0);
    m.w8(OUTDOORS, 3);
    m.w32(0x12_DE00, 10000);
    quest_looks(m);
    let (world, pe) = (m.r32(WORLD), m.r32(PLAYER_ENTITY));
    for off in [7, 0xB, 0xF] {
        m.w32(pe + off, m.r32(world + off));
    }
    let w = m.r32(m.r32(WORLD) + 0x3F);
    if h.call(m, 0x9_A6D0, &[w, 8]) == 0 && m.fatal_box(|m| h.error(m, 0x17_6CAA)) {
        return None;
    }
    keep::find_automap(m)?;
    keep::mark_one(m, m.r32(0x19_5AF4));
    h.call(m, 0x7_6CF7, &[]);
    lights(m, h);
    m.w32(0x19_70C4, 0);
    crate::disk::load_file(m, &mut Calls(h), 0x17_6CC0, m.r32(0x19_5CF4))?;
    memset_at(m, m.r32(0x19_5C44), 0, 0x5D, MAPLOGIC_C, 0x122, 4);
    h.call(m, 0xC_D33A, &[m.r32(0x19_5C44), 1, 0x1F]);
    if m.r8(NESTED) == 0 {
        crate::quests::relink(m, &mut Calls(h))?;
    }
    keep::mark_seen(m)?;
    let world = m.r32(WORLD);
    let a = crate::objcode::count(m, world, 9);
    m.w32(0x19_50E4, a);
    let world = m.r32(WORLD);
    let b = crate::objcode::count(m, world, 0x10);
    m.w32(0x19_50E8, b);
    m.w32(0x13_6911, 0);
    h.call(m, 0x13_5E39, &[]);
    m.w8(SAY + 2, 0);
    m.w8(SAY + 1, 0);
    m.w8(SAY, 0);
    h.call(m, 0xC_D33A, &[SAY, 0xFF, 1]);
    if m.faulted() { None } else { Some(()) }
}
