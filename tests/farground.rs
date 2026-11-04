//! The distant ground (engine.rs `far_ground`, xnworld.rs `grow_block`):
//! a block of cells grown on a copy of the machine is the ground the game
//! grows itself when it loads them.
use daggerfall::engine::{Engine, Input, Options};

const HEIGHTS: u32 = 0xC_28BC;
const TILES: u32 = 0xC_28C0;
const SLOTS: u32 = 0xC_2893;

fn map(m: &daggerfall::machine::Machine, a: u32) -> Vec<u8> {
    let at = m.r32(a) as usize;
    m.mem[at..at + 0x1_0000].to_vec()
}

/// At starts whose loaded cells are one 2 x 2 block (as the distant blocks
/// are taken), the block grown again on a copy: the same heights to the
/// byte (the diagonals' bit aside on the map's last row, where C3FCB reads
/// on past it), and as many nature flats. (Not the same tile variants and
/// turns, nor the flats' places: the original draws those from its
/// generator as it stands, which hangs on the order the cells were loaded
/// in - C3D14 reads on into the next quarter - so the game's own differ
/// with the way the player came.)
#[test]
fn grown_as_the_game_grows() {
    let Some(img) = daggerfall::exe::Image::load(&daggerfall::exe::Image::path()).ok() else { return };
    let mut checked = 0;
    for (region, location) in [(0x11, 0xB3), (0x10, 0x5), (0x01, 0x9), (0x17, 0x20), (0x3C, 0x8), (0x05, 0x10)] {
        let opts = Options { region: Some(region), location: Some(location), dungeon: Some(false), ..Options::default() };
        let mut e = Engine::new_game(&img, &opts).unwrap();
        for _ in 0..5 {
            e.turn(&Input::default());
        }
        let m = &e.m;
        let cells: Vec<u32> = (0..4).map(|s| m.r32(SLOTS + 4 * s)).collect();
        let (col, row) = (cells.iter().map(|c| c % 1000).min().unwrap(), cells.iter().map(|c| c / 1000).min().unwrap());
        let block: Vec<u32> = (0..4).map(|k| (row + k / 2) * 1000 + col + k % 2).collect();
        let mut sorted = cells.clone();
        sorted.sort();
        if col % 2 != 0 || row % 2 != 0 || sorted != block {
            continue;
        }
        let mut copy = m.clone();
        daggerfall::engine::grow_far_block(&mut copy, (col, row));
        let (a, b) = (map(m, HEIGHTS), map(&copy, HEIGHTS));
        let d: Vec<usize> = (0..0x1_0000).filter(|&i| a[i] & 0x7F != b[i] & 0x7F).collect();
        let bit7: Vec<usize> = (0..0x1_0000).filter(|&i| a[i] != b[i]).collect();
        // (bit 7 on the map's last row: C3FCB reads on past the map there)
        assert!(bit7.iter().all(|i| i >> 8 == 0xFF), "region {region:#x} location {location:#x}: the diagonals' bit differs off the last row");
        assert!(d.is_empty(), "region {region:#x} location {location:#x}: {} heights differ", d.len());
        // the same ground file (its season the game's, not the cell header's)
        assert_eq!(copy.r16(0xC_287F), m.r16(0xC_287F), "region {region:#x} location {location:#x}: the ground file");
        // the nature flats as many (their places by chance, as the game's)
        let (a, b) = (map(m, TILES), map(&copy, TILES));
        let trees = |v: &[u8]| v.iter().filter(|&&t| (1..=0x21).contains(&(t >> 2))).count() as f64;
        let (ta, tb) = (trees(&a), trees(&b));
        println!("region {region:#x} location {location:#x}: block {col},{row}; nature flats {tb} (the game's {ta})");
        assert!((tb - ta).abs() <= 0.25 * ta.max(40.0), "region {region:#x} location {location:#x}: {tb} nature flats, the game {ta}");
        checked += 1;
    }
    assert!(checked > 0, "no start had its cells as one block");
}

/// A town's blocks' ground as the town reader takes it (read from a game
/// elsewhere, as a distant town is: the nearest town to the wilderness
/// road that reads), laid over the ground the game itself laid them on
/// (a game started in that town): nothing changes - the same tiles, at the
/// same places, by the same rules.
#[test]
fn town_streets_laid_as_the_game_lays_them() {
    let Some(img) = daggerfall::exe::Image::load(&daggerfall::exe::Image::path()).ok() else { return };
    let opts = Options { region: Some(0x11), location: Some(0xB3), dungeon: Some(false), ..Options::default() };
    let away = Engine::new_game(&img, &opts).unwrap();
    let m = &away.m;
    let (table, n) = (m.r32(daggerfall::map::LOCATIONS), m.r32(daggerfall::map::LOCATION_COUNT));
    let here = m.r32(table + 0xB3 * 0x11 + 4) & 0x1FF_FFFF;
    let mut near: Vec<(u32, u32)> = (0..n).map(|i| ((m.r32(table + i * 0x11 + 4) & 0x1FF_FFFF).abs_diff(here), i)).collect();
    near.sort();
    let Some((i, blocks)) = near.iter().skip(1).take(12).find_map(|&(_, i)| {
        let b = daggerfall::engine::town_ground(m, m.r32(table + i * 0x11) >> 20);
        (b.len() >= 4).then_some((i, b))
    }) else {
        panic!("no town near reads")
    };
    let mut e = Engine::new_game(&img, &Options { location: Some(i), ..opts.clone() }).unwrap();
    for _ in 0..5 {
        e.turn(&Input::default());
    }
    let g = daggerfall::scene::Ground::read(&e.m).unwrap();
    let laid = g.with_blocks(&blocks);
    let diff = |a: &[u8], b: &[u8]| a.iter().zip(b).filter(|(x, y)| x != y).count();
    assert_eq!(diff(&g.rotations, &laid.rotations), 0, "location {i:#x}: rotations");
    assert_eq!(diff(&g.tiles, &laid.tiles), 0, "location {i:#x}: tiles");
    // and laid over other ground they do change it (they are placed)
    let mut bare = g.clone();
    bare.rotations.iter_mut().for_each(|r| *r = 0);
    assert!(diff(&bare.rotations, &bare.with_blocks(&blocks).rotations) > 100, "location {i:#x}");
}
