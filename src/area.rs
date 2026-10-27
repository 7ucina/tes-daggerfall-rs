//! A location's area (maploads.c, maplogic.c): the record of one town or
//! dungeon read from MAPS.BSA into a 14h-byte area, and the choice of
//! which location to read.
//!
//! An area (the current one at 196A88; others where quests put them):
//!   +0   dword  the location's number in its list
//!   +4   dword  its building count
//!   +8   dword  the buildings (6 bytes each), on the heap
//!   +0Ch dword  the location's 77h-byte object, on the heap
//!   +10h dword  that object + 47h: its block, whose word +29h counts the
//!               1Ah-byte records the dword +2Bh points to (on the heap)
//! A town comes from the region's MAPPITEM.nnn (a dword offset per
//! location, then the records), a dungeon from MAPDITEM.nnn (a count,
//! then 8-byte entries: offset from the end of the list, dungeon id). Read
//! into the current area, a town also fills 19688C (19Ch bytes) and a
//! dungeon 196AB0 (10) and 19676C (80h), and the block's +25h/+27h are set.

use crate::archive::{self, ArchiveHooks};
use crate::clib::{lseek, read};
use crate::cstring::memset_at;
use crate::disk;
use crate::heap::{alloc, release};
use crate::machine::Machine;
use crate::map::{DUNGEON_COUNTS, DUNGEON_TOTAL, FREED, LOCATIONS, LOCATION_COUNT, MAPS_BSA, REGION};
use crate::random::{rand, rem0};

/// The current location's area.
pub const CURRENT: u32 = 0x19_6A88;
/// What a town's record adds to the current area, and a dungeon's.
pub const TOWN_EXTRA: u32 = 0x19_688C;
pub const DUNGEON_HEAD: u32 = 0x19_6AB0;
pub const DUNGEON_BLOCKS: u32 = 0x19_676C;
/// The world object (its word +1Bh: the location the player is in).
pub const WORLD: u32 = 0x19_5AC4;
/// Building flag kinds of the 17 location choices 87F76 rolls.
const KIND_TABLE: u32 = 0x18_7EE4;
const NAME_BUF: u32 = 0x19_03A4;
const WORK: u32 = 0x19_5C44;
const MAPLOADS_C: u32 = 0x17_04CC;
const MAPLOGIC_C: u32 = 0x17_6C94;
const FMT_DUNGEONS: u32 = 0x17_0500;
const FMT_TOWNS: u32 = 0x17_0522;
const BAD_DUNGEON: u32 = 0x17_050E;
/// The original's stack locals the file is read into.
const LOCAL: u32 = disk::SCRATCH + 0x6400;

/// 1DFCD: read an area's record from `file` (positioned at it): the
/// building count and buildings, the object, and the block's records.
pub fn read_area(m: &mut Machine, area: u32, file: u32) {
    read(m, file, area + 4, 4);
    let n = m.r32(area + 4).wrapping_mul(6);
    let b = alloc(m, n, MAPLOADS_C, 0xDB);
    m.w32(area + 8, b);
    let n = m.r32(area + 4).wrapping_mul(6);
    read(m, file, m.r32(area + 8), n);
    let o = alloc(m, 0x77, MAPLOADS_C, 0xDF);
    m.w32(area + 0xC, o);
    m.w32(area + 0x10, m.r32(area + 0xC).wrapping_add(0x47));
    read(m, file, m.r32(area + 0xC), 0x77);
    let block = m.r32(area + 0x10);
    if m.r16(block + 0x29) != 0 {
        let p = alloc(m, m.r16(block + 0x29) as u32 * 0x1A, MAPLOADS_C, 0xE7);
        m.w32(block + 0x2B, p);
        let block = m.r32(area + 0x10);
        read(m, file, m.r32(block + 0x2B), m.r16(block + 0x29) as u32 * 0x1A);
    }
}

/// MAPS.BSA's handle and the file offset of the region's record named
/// by `fmt`.
fn record(m: &mut Machine, h: &mut impl ArchiveHooks, line: u32, fmt: u32) -> Option<(u32, u32)> {
    let region = m.r8(REGION) as u32;
    disk::sprintf_at(m, MAPLOADS_C, line, NAME_BUF, fmt, &[region])?;
    let bsa = m.r32(MAPS_BSA);
    let i = archive::find(m, h, bsa, NAME_BUF, 0xD)?;
    Some((bsa, archive::offset(m, bsa, i)))
}

/// The current area's extra dungeon reads (1E0C6, 1E1F1).
fn dungeon_tail(m: &mut Machine, area: u32, bsa: u32) {
    if area == CURRENT {
        let block = m.r32(area + 0x10);
        m.w16(block + 0x25, 2);
        m.w16(block + 0x27, 0xFA00);
        read(m, bsa, DUNGEON_HEAD, 10);
        read(m, bsa, DUNGEON_BLOCKS, 0x80);
    }
}

/// 1E0C6: read dungeon `n` of the region's MAPDITEM list into `area`.
pub fn dungeon(m: &mut Machine, h: &mut impl ArchiveHooks, area: u32, n: u32) -> Option<()> {
    let work = m.r32(WORK);
    let (bsa, base) = record(m, h, 0xF8, FMT_DUNGEONS)?;
    lseek(m, bsa, base, 0);
    read(m, bsa, LOCAL, 4);
    let count = m.r32(LOCAL);
    read(m, bsa, work, count << 3);
    let at = m.r32(work.wrapping_add(n << 3));
    lseek(m, bsa, at, 1);
    m.w32(area, n);
    read_area(m, area, bsa);
    dungeon_tail(m, area, bsa);
    Some(())
}

/// 1E1F1: read the dungeon whose id is `id` into `area`. An id not in
/// the list is the fatal error box (when it returns, the entry past the
/// list is read).
pub fn dungeon_by_id(m: &mut Machine, h: &mut impl ArchiveHooks, area: u32, id: u32) -> Option<()> {
    let mut e = m.r32(WORK);
    let (bsa, base) = record(m, h, 0x11F, FMT_DUNGEONS)?;
    lseek(m, bsa, base, 0);
    read(m, bsa, LOCAL, 4);
    let count = m.r32(LOCAL) as i32;
    read(m, bsa, e, (count as u32) << 3);
    let mut i = 0;
    while i < count && m.r32(e + 4) != id {
        i += 1;
        e = e.wrapping_add(8);
    }
    if i == count && m.fatal_box(|m| h.error(m, BAD_DUNGEON)) {
        return None;
    }
    lseek(m, bsa, m.r32(e), 1);
    m.w32(area, i as u32);
    read_area(m, area, bsa);
    dungeon_tail(m, area, bsa);
    Some(())
}

/// 1E34D: read into `area` the `n`th location of dungeon kind `kind`;
/// it is looked up in MAPDITEM by its rank among that kind (not by its
/// place in the list), and with fewer than `n` + 1 the first is read.
pub fn dungeon_of_kind(m: &mut Machine, h: &mut impl ArchiveHooks, area: u32, kind: u32, n: u32) -> Option<()> {
    let mut rec = m.r32(LOCATIONS);
    let mut left = n as i32;
    let mut found = 0u32;
    let mut i = 0i32;
    while i < m.r32(LOCATION_COUNT) as i32 {
        if m.faulted() {
            return None;
        }
        if m.r8(rec + 0xC) as u32 == kind {
            left = left.wrapping_sub(1);
            if left == -1 {
                return dungeon(m, h, area, found);
            }
            found += 1;
        }
        i += 1;
        rec = rec.wrapping_add(0x11);
    }
    dungeon(m, h, area, 0)
}

/// 1E3D3: read town `n` of the region's MAPPITEM into `area`.
pub fn town(m: &mut Machine, h: &mut impl ArchiveHooks, area: u32, n: u32) -> Option<()> {
    let (bsa, base) = record(m, h, 0x169, FMT_TOWNS)?;
    lseek(m, bsa, (n << 2).wrapping_add(base), 0);
    read(m, bsa, LOCAL, 4);
    let off = m.r32(LOCAL);
    let at = off.wrapping_add(m.r32(LOCATION_COUNT) << 2).wrapping_add(base);
    lseek(m, bsa, at, 0);
    m.w32(area, n);
    read_area(m, area, bsa);
    if area == CURRENT {
        let block = m.r32(area + 0x10);
        m.w16(block + 0x25, 2);
        m.w16(block + 0x27, 0xFA00);
        read(m, bsa, TOWN_EXTRA, 0x19C);
        read(m, bsa, LOCAL + 4, 4);
    }
    Some(())
}

/// 880F8 (maplogic.c): the location a map item reveals, read into `area`
/// (cleared first): the r-th (r rolled below their number) of the
/// region's locations whose +7 byte has neither 40h nor 80h - the count
/// down stops on the first entry it leaves at 0, flagged or not, so a
/// roll of 0 takes the first entry when it is flagged and nothing
/// otherwise. With none unflagged, the roll is made but 1E3D3 reads
/// location number [196A28] (the loop's end).
pub fn map_location(m: &mut Machine, h: &mut impl ArchiveHooks, area: u32) -> Option<()> {
    const MAPLOGIC_C: u32 = 0x17_6C94;
    let flagged = |m: &Machine, rec: u32| m.r8(rec + 7) & 0xC0 != 0;
    memset_at(m, area, 0, 0x14, MAPLOGIC_C, 0x454, 4);
    let count = m.r32(LOCATION_COUNT) as i32;
    let mut free = 0;
    let mut rec = m.r32(LOCATIONS);
    for _ in 0..count.max(0) {
        if !flagged(m, rec) {
            free += 1;
        }
        rec = rec.wrapping_add(0x11);
    }
    if free == 0 {
        rem0(rand(m) as i32, count);
        return town(m, h, area, count.max(0) as u32);
    }
    let mut left = rem0(rand(m) as i32, free);
    let mut rec = m.r32(LOCATIONS);
    for i in 0..count {
        if !flagged(m, rec) {
            left -= 1;
        }
        if left == 0 {
            return town(m, h, area, i as u32);
        }
        rec = rec.wrapping_add(0x11);
    }
    Some(())
}

/// 1E502: read into `area` the `n`th location of kind `kind` (the type
/// in bits 25..29 of +4); with fewer, nothing is read.
pub fn town_of_kind(m: &mut Machine, h: &mut impl ArchiveHooks, area: u32, kind: u32, n: u32) -> Option<()> {
    let mut rec = m.r32(LOCATIONS);
    let mut left = n;
    let mut i = 0i32;
    while i < m.r32(LOCATION_COUNT) as i32 {
        if m.faulted() {
            return None;
        }
        if (m.r32(rec + 4) << 2) >> 27 == kind {
            if left == 0 {
                return town(m, h, area, i as u32);
            }
            left = left.wrapping_sub(1);
        }
        i += 1;
        rec = rec.wrapping_add(0x11);
    }
    Some(())
}

/// 86397: let go of an area: its block's records, its object and its
/// buildings (each marked freed), then clear it.
pub fn free(m: &mut Machine, area: u32) {
    let block = m.r32(area + 0x10);
    if block != 0 {
        let p = m.r32(block + 0x2B);
        if p != 0 && p != FREED {
            release(m, p, MAPLOGIC_C, 0x53);
            m.w32(m.r32(area + 0x10) + 0x2B, FREED);
        }
    }
    for (at, line) in [(0xC, 0x56), (8, 0x59)] {
        let p = m.r32(area + at);
        if p != 0 && p != FREED {
            release(m, p, MAPLOGIC_C, line);
            m.w32(area + at, FREED);
        }
    }
    memset_at(m, area, 0, 0x14, MAPLOGIC_C, 0x5B, 4);
}

/// 8795D: does a location's flag dword (its +0Dh) offer `kind` (with
/// kinds 0Dh and 0Eh, the sub-kind `sub`; -1 any)?
pub fn offers(m: &Machine, flags: u32, kind: u32, sub: i32) -> u32 {
    let bit = |at: u32, n: u32| (m.r8(flags + at) as u32 >> n) & 1;
    match kind {
        0 => bit(1, 0),
        1 => bit(3, 0),
        3 => bit(1, 1),
        5 => bit(1, 3),
        6 => bit(1, 4),
        7 => bit(1, 5),
        8 => bit(1, 6),
        0xA => bit(1, 7),
        0xB => bit(2, 0),
        0xC => bit(2, 6),
        0xF => bit(2, 7),
        0x19..=0x23 => bit(2, 1),
        0x24 => bit(2, 2),
        0x25 => bit(2, 3),
        0x26 => bit(2, 4),
        0x27 => bit(2, 5),
        0xD | 0xE => match sub {
            -1 => (m.r8(flags) != 0) as u32,
            0..=7 => bit(0, sub as u32),
            0x15 => bit(0, 1),
            0x16 => bit(0, 7),
            0x18 => bit(0, 5),
            0x1A => bit(0, 0),
            0x1B => bit(0, 3),
            0x1D => bit(0, 2),
            0x21 => bit(0, 6),
            0x23 => bit(0, 4),
            _ => 0,
        },
        _ => 0,
    }
}

/// 87D71: read into `area` (cleared first) a random town offering
/// `kind` (8795D); with none, only 86397.
pub fn town_offering(m: &mut Machine, h: &mut impl ArchiveHooks, area: u32, kind: u32, sub: i32) -> Option<()> {
    memset_at(m, area, 0, 0x14, MAPLOGIC_C, 0x3B8, 4);
    let count = |m: &Machine| m.r32(LOCATION_COUNT) as i32;
    let mut rec = m.r32(LOCATIONS);
    let mut n = 0i32;
    let mut i = 0;
    while i < count(m) {
        if m.faulted() {
            return None;
        }
        n = n.wrapping_add(offers(m, rec + 0xD, kind, sub) as i32);
        i += 1;
        rec = rec.wrapping_add(0x11);
    }
    if n == 0 {
        free(m, area);
        return Some(());
    }
    let mut rec = m.r32(LOCATIONS);
    let mut k = rem0(rand(m) as i32, n) + 1;
    let mut i = 0;
    while i < count(m) {
        if m.faulted() {
            return None;
        }
        k -= offers(m, rec + 0xD, kind, sub) as i32;
        if k == 0 {
            return town(m, h, area, i as u32);
        }
        i += 1;
        rec = rec.wrapping_add(0x11);
    }
    Some(())
}

/// A location entry's type (dword +04 bits 25..29) is under 3.
fn small_location(m: &Machine, e: u32) -> bool {
    (m.r32(e + 4) & 0x3FFF_FFFF) >> 25 < 3
}

/// Draws of 87E68 in one run before the port gives up (an endless
/// place pick in the original).
pub const DRAW_LIMIT: u32 = 300;

/// 87E68: read into `area` (cleared first) a random location whose type
/// is under 3 (`pick(Some(i))`: 1E3D3); with none, only `pick(None)`
/// (86397). qinit passes its hooks; `town_random` the real routines.
pub fn random_with(m: &mut Machine, area: u32, mut pick: impl FnMut(&mut Machine, Option<u32>) -> Option<()>) -> Option<()> {
    // a place fitting no location draws for ever in the original; the
    // port gives up at the run's DRAW_LIMIT+1-th draw, where the
    // generators stop the original too (harness/bound.py count)
    if m.count_bound(0x8_7E68, DRAW_LIMIT) {
        return None;
    }
    memset_at(m, area, 0, 0x14, MAPLOGIC_C, 0x3DF, 4);
    let list = m.r32(LOCATIONS);
    let count = m.r32(LOCATION_COUNT) as i32;
    let mut n = 0;
    for i in 0..count.max(0) {
        if m.faulted() {
            return None;
        }
        if small_location(m, list.wrapping_add(0x11 * i as u32)) {
            n += 1;
        }
    }
    if n == 0 {
        return pick(m, None);
    }
    let mut k = rem0(rand(m) as i32, n) + 1;
    for i in 0..count {
        if m.faulted() {
            return None;
        }
        if small_location(m, list.wrapping_add(0x11 * i as u32)) {
            k -= 1;
        }
        if k == 0 {
            return pick(m, Some(i as u32));
        }
    }
    Some(())
}

/// 87E68 with the real 1E3D3 and 86397.
pub fn town_random(m: &mut Machine, h: &mut impl ArchiveHooks, area: u32) -> Option<()> {
    random_with(m, area, |m, i| match i {
        Some(i) => town(m, h, area, i),
        None => {
            free(m, area);
            Some(())
        }
    })
}

/// 87F76: read into `area` (cleared first) the location `retry` = 0: the
/// one the player is in; else a fresh pick until one is read (`retry` =
/// 1: until it is not the player's) - `mode` 0: a town (`kind` -1 or 1:
/// rolled; past 10h: any small one, 87E68; else the town offering the
/// kind table's entry, which `kind` keeps for the next try), `mode` 1: a
/// dungeon of kind `kind` (-1 or none of it: any dungeon).
pub fn load(m: &mut Machine, h: &mut impl ArchiveHooks, area: u32, mode: u32, mut kind: i32, retry: u32) -> Option<()> {
    memset_at(m, area, 0, 0x14, MAPLOGIC_C, 0x415, 4);
    if retry == 0 {
        let here = m.r16(m.r32(WORLD) + 0x1B) as u32;
        return town(m, h, area, here);
    }
    let mut done = 0u32;
    while done == 0 {
        free(m, area);
        if mode == 0 {
            while kind == -1 || kind == 1 {
                kind = rand(m) as i32 % 0x15;
            }
            if kind > 0x10 {
                town_random(m, h, area)?;
            } else {
                kind = m.r32(KIND_TABLE.wrapping_add((kind as u32).wrapping_mul(4))) as i32;
                town_offering(m, h, area, kind as u32, -1)?;
            }
        } else if mode == 1 {
            let at = DUNGEON_COUNTS.wrapping_add((kind as u32).wrapping_mul(4));
            if kind != -1 && m.r32(at) != 0 {
                let n = rem0(rand(m) as i32, m.r32(at) as i32);
                dungeon_of_kind(m, h, area, kind as u32, n as u32)?;
            } else {
                let n = rem0(rand(m) as i32, m.r32(DUNGEON_TOTAL) as i32);
                dungeon(m, h, area, n as u32)?;
            }
        }
        if m.faulted() {
            return None;
        }
        if retry == 1 {
            let mine = m.r16(m.r32(area + 0xC) + 0x1B);
            done = (mine != m.r16(m.r32(WORLD) + 0x1B)) as u32;
        } else {
            done = done.wrapping_add(1);
        }
    }
    Some(())
}
