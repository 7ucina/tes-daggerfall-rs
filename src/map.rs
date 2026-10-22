//! The world map (region.c, maploads.c, maplogic.c): which region and
//! climate lie under a world position, the region's location table read
//! from MAPS.BSA, and the bookkeeping around entering a region.
//!
//! World positions are the object coordinates (+7 x, +0Fh z): a map pixel
//! is 8000h units, the 1000 x 500 pixel map with z growing north.
//!
//! POLITIC.PAK and CLIMATE.PAK (loaded by 1FE74 onto the heap, pointers at
//! 196B00/196B04) share one run-length form: a dword offset per map row
//! (row 0 first, from the start of the file), each row a run of 3-byte
//! entries (signed word length, byte value) covering the row from x = 0.
//! POLITIC gives the region (value 40h = sea, region 1Fh; else & 7Fh),
//! CLIMATE the climate number, whose terrain kind is the byte at 179D74 +
//! climate (climate DFh is replaced by E4h, kind 3, and flags 196285).

use crate::archive::ArchiveHooks;
use crate::disk;
use crate::heap::release;
use crate::machine::Machine;
use crate::object;

pub const POLITIC: u32 = 0x19_6B00;
pub const CLIMATE: u32 = 0x19_6B04;
/// REGFLAT.BIN, loaded into this buffer.
pub const REGFLAT: u32 = 0x1A_94D4;
/// The climate number last looked up, and whether it was DFh.
pub const CLIMATE_NOW: u32 = 0x19_627B;
pub const CLIMATE_DF: u32 = 0x19_6285;
/// Terrain kind per climate number.
const KINDS: u32 = 0x17_9D74;
/// The current region and the one before, and the current region's
/// 50h-byte record (from the table at 18F044).
pub const REGION: u32 = 0x19_6268;
pub const REGION_PREV: u32 = 0x19_6269;
pub const REGION_RECORD: u32 = 0x19_5B30;
pub const REGIONS: u32 = 0x18_F044;
/// The player's object (position at +7 x, +0Fh z), the quest-map root.
pub const PLAYER_OBJ: u32 = 0x19_5AA4;
pub const QUEST_ROOT: u32 = 0x19_59A8;
pub const CLOCK: u32 = 0x19_5BF4;
/// Freed pointers are marked so.
pub const FREED: u32 = 0x9797_9797;

const NAME_POLITIC: u32 = 0x17_05D4;
const NAME_CLIMATE: u32 = 0x17_05E0;
const NAME_REGFLAT: u32 = 0x17_05EC;
const REGION_C: u32 = 0x17_05F8;

/// Routines outside region.c that entering a region reaches.
pub trait RegionHooks: ArchiveHooks {
    /// 86314 (maplogic.c): leave the region's area (frees its tables).
    fn leave_area(&mut self, m: &mut Machine);
    /// 1DF7F (maploads.c, through 1DD39): load region `region`'s tables.
    fn load_region(&mut self, m: &mut Machine, region: u32);
}

/// 1FE74: load POLITIC.PAK and CLIMATE.PAK onto the heap and REGFLAT.BIN
/// into its buffer. None where a load faults.
pub fn load_tables(m: &mut Machine, h: &mut impl ArchiveHooks) -> Option<()> {
    let p = disk::load_file(m, h, NAME_POLITIC, 0)?;
    m.w32(POLITIC, p);
    let c = disk::load_file(m, h, NAME_CLIMATE, 0)?;
    m.w32(CLIMATE, c);
    disk::load_file(m, h, NAME_REGFLAT, REGFLAT)?;
    Some(())
}

/// 1FEBD: free the two tables.
pub fn free_tables(m: &mut Machine) {
    for (at, line) in [(POLITIC, 0x21), (CLIMATE, 0x22)] {
        let p = m.r32(at);
        if p != 0 && p != FREED {
            release(m, p, REGION_C, line);
            m.w32(at, FREED);
        }
    }
}

/// 201B8: the value at column `x` of row `row` of a run-length table.
pub fn run_value(m: &Machine, x: i32, row: i32, table: u32) -> u8 {
    let mut p = table.wrapping_add(m.r32(table.wrapping_add((row as u32).wrapping_mul(4))));
    let mut left = x.wrapping_sub(m.r16(p) as i16 as i32);
    while left > 0 {
        p = p.wrapping_add(3);
        left = left.wrapping_sub(m.r16(p) as i16 as i32);
    }
    m.r8(p.wrapping_add(2))
}

/// The map pixel of a world position: column (x >> 15) + 2, row 499 -
/// (z >> 15) kept within 1..499.
fn pixel(x: u32, z: u32) -> (i32, i32) {
    let col = ((x as i32) >> 15).wrapping_add(2);
    let row = 499i32.wrapping_sub((z as i32) >> 15).clamp(1, 499);
    (col, row)
}

/// 20089: the region at a world position (sea counts as region 1Fh).
pub fn region_at(m: &Machine, x: u32, z: u32) -> u32 {
    let (col, row) = pixel(x, z);
    let v = run_value(m, col, row, m.r32(POLITIC));
    if v == 0x40 { 0x1F } else { (v & 0x7F) as u32 }
}

/// 2010F (and 20057): the terrain kind at a world position; notes the
/// climate number in 19627B.
pub fn terrain_at(m: &mut Machine, x: u32, z: u32) -> u32 {
    let (col, row) = pixel(x, z);
    let table = m.r32(CLIMATE);
    let mut c = run_value(m, col, row, table);
    let kind = if c == 0xDF {
        c = 0xE4;
        m.w8(CLIMATE_DF, 1);
        3
    } else {
        m.w8(CLIMATE_DF, 0);
        m.r8(KINDS + c as u32)
    };
    m.w8(CLIMATE_NOW, c);
    kind as u32
}

/// 2001F: the terrain kind under the player.
pub fn terrain_here(m: &mut Machine) -> u32 {
    let p = m.r32(PLAYER_OBJ);
    let (x, z) = (m.r32(p + 7), m.r32(p + 0xF));
    terrain_at(m, x, z)
}

/// 1FFF1: the terrain kind of the climate last looked up.
pub fn climate_kind(m: &Machine) -> u32 {
    m.r8(KINDS + m.r8(CLIMATE_NOW) as u32) as u32
}

/// 1FF3F: make `region` the current region (its record, the previous
/// region noted), leave the old area and load the region's tables.
pub fn change_region(m: &mut Machine, h: &mut impl RegionHooks, region: u32) {
    let r = region as u8;
    m.w8(REGION, r);
    m.w32(REGION_RECORD, REGIONS + r as u32 * 0x50);
    m.w8(REGION_PREV, r);
    h.leave_area(m);
    h.load_region(m, r as u32);
}

/// 1FF92: change region if the player has walked into another; 1 if so.
pub fn check_region(m: &mut Machine, h: &mut impl RegionHooks) -> u32 {
    let p = m.r32(PLAYER_OBJ);
    let (x, z) = (m.r32(p + 7), m.r32(p + 0xF));
    let r = region_at(m, x, z) as u8;
    if r == m.r8(REGION) {
        return 0;
    }
    change_region(m, h, r as u32);
    1
}

/// The record pointer 1FD7C walks (a global in the original).
const RECORDS: u32 = 0x19_6ABC;

/// 1FD7C: a quest-map object of kind 39h whose timed records (word count
/// at +17h, 1Ah-byte records from +47h, due time at +2) have all fallen
/// due, or one of kind 3Ah due (dword at +2Bh), is deleted.
fn expire_one(m: &mut Machine, o: u32) -> Option<()> {
    let clock = m.r32(CLOCK);
    match m.r8(o) {
        0x39 => {
            m.w32(RECORDS, o + 0x47);
            let n = m.r16(o + 0x17) as u32;
            let mut left = n;
            for _ in 0..n {
                if m.r32(m.r32(RECORDS) + 2) <= clock {
                    left = left.wrapping_sub(1);
                }
                m.w32(RECORDS, m.r32(RECORDS).wrapping_add(0x1A));
            }
            if left == 0 {
                object::delete_tree(m, o)?;
            }
        }
        0x3A => {
            if m.r32(o + 0x2B) <= clock {
                object::delete_tree(m, o)?;
            }
        }
        _ => {}
    }
    Some(())
}

/// 1FE4D: delete the expired timed objects under the quest-map root.
/// None where a deletion faults.
pub fn expire_quest_objects(m: &mut Machine) -> Option<()> {
    let root = m.r32(QUEST_ROOT);
    let mut faulted = false;
    object::post_order(m, root, &mut |m, o| {
        if expire_one(m, o).is_none() {
            faulted = true;
        }
        0
    });
    if faulted { None } else { Some(()) }
}

/// Travel's hooks with the real terrain lookups (20057 and 2001F); the
/// other hooks go to `H`.
pub struct RealTerrain<H>(pub H);

impl<H: crate::travel::TravelHooks> crate::travel::TravelHooks for RealTerrain<H> {
    fn terrain(&mut self, m: &mut Machine, x: u32, z: u32) -> u32 {
        terrain_at(m, x, z)
    }
    fn terrain_here(&mut self, m: &mut Machine) {
        terrain_here(m);
    }
    fn pass_time(&mut self, m: &mut Machine, minutes: u32) {
        self.0.pass_time(m, minutes)
    }
    fn find_item(&mut self, m: &mut Machine, kind: u32) -> u32 {
        self.0.find_item(m, kind)
    }
    fn membership(&mut self, m: &mut Machine, kind: u32) -> u32 {
        self.0.membership(m, kind)
    }
}
