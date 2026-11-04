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
