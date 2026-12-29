//! The fixes found by playing the DFQFIX quests (docs/fixes.md, 2026-12-29),
//! on the cases harness/confirm_fixes.py `map_mark` and `place_nowhere` run on
//! FALL.EXE.
use daggerfall::engine::{Engine, Options};
use daggerfall::fixes;
use daggerfall::frame::ByCall;
use daggerfall::{heap, qcom, qinit};
mod common;

const LOCATIONS: u32 = 0x19_6A9C;
const LOCATION_COUNT: u32 = 0x19_6A28;

/// confirm_fixes.py `map_mark`: "number 0: record 0 of 912, the region is
/// left | number 18f: a byte 7 past the table, leaving the region stops the
/// game (Fault)".
#[test]
fn a_person_is_no_place_on_the_map() {
    for (on, number) in [(false, 0), (true, 0), (false, 0x18F), (true, 0x18F)] {
        let Some(mut m) = common::RegionWorld::new(1).map(|w| w.pw.m) else { return };
        m.fixes = if on { 1 << fixes::QUEST_MAP_MARK.bit } else { 0 };
        let (table, count) = (m.r32(LOCATIONS), m.r32(LOCATION_COUNT));
        assert_eq!(count, 912);
        let (action, person) = (0x30_0000, 0x30_0100);
        m.w32(action + 0x20, person);
        m.w16(person + 0x1B, number);
        let end = table + 0x11 * count;
        let was = m.mem[table as usize..end as usize + 0x20].to_vec();
        qcom::location_known(&mut m, action);
        let now = &m.mem[table as usize..end as usize + 0x20];
        let changed: Vec<usize> = (0..was.len()).filter(|&i| was[i] != now[i]).collect();
        let freed = m.guard(|m| heap::release(m, table, 0, 0)).is_some();
        match (on, number) {
            (_, 0) => assert_eq!((changed, freed), (vec![7], true), "on {on}: a dungeon the region has"),
            (false, _) => assert_eq!((changed, freed), (vec![0x11 * 912 + 7], false), "off: past the table"),
            (true, _) => assert_eq!((changed, freed), (vec![], true), "on: nothing marked"),
        }
    }
}

/// confirm_fixes.py `place_nowhere`: "kind f: 1 towns drawn, found (1), +04
/// now f | kind 17: 300 towns drawn, still drawing, +04 now 17".
#[test]
fn a_building_no_town_has() {
    let Some(img) = common::image() else { return };
    for (on, kind) in [(false, 0xF), (true, 0xF), (false, 0x17), (true, 0x17)] {
        let fixes = if on { 1 << fixes::QUEST_NOWHERE.bit } else { 0 };
        let start = Options { fixes, region: Some(17), clock: Some(763_926), dungeon: Some(false), ..Options::default() };
        let mut e = Engine::new_game(&img, &start).expect("new game");
        let rec = 0x30_0000u32;
        for i in 0..0x100 {
            e.m.w8(rec + i, 0);
        }
        e.m.w32(daggerfall::quest::CURRENT, rec + 0x40);
        e.m.w16(rec + 2, 1); // in another town
        e.m.w16(rec + 4, kind);
        let placed = qinit::place(&mut e.m, &mut ByCall::new(&mut e.h), rec);
        let now = e.m.r16(rec + 4);
        match (on, kind) {
            (_, 0xF) => assert_eq!((placed, now), (Some(1), 0xF), "on {on}: a tavern"),
            (false, _) => assert_eq!((placed, now, e.m.bounded()), (None, 0x17, true), "off: drawn for ever"),
            (true, _) => assert_eq!((placed, now), (Some(1), 0xFFFA), "on: any building"),
        }
    }
}
