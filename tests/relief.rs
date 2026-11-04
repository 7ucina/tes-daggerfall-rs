//! The terrain mode (src/relief.rs): the regions' ground
//! reshaped and walked on; indoors the same game.
use daggerfall::engine::{Engine, Input, Options};
use daggerfall::relief::{rise, tile, ORIGIN_Z};

fn engine(region: u8, location: u32, terrain: bool) -> Option<Engine> {
    let img = daggerfall::exe::Image::load(&daggerfall::exe::Image::path()).ok()?;
    let opts = Options { region: Some(region), location: Some(location), dungeon: Some(false), terrain, ..Options::default() };
    Some(Engine::new_game(&img, &opts).unwrap())
}

/// Walking south from the Wrothgarian start over the ranges, the same
/// turns with the mode off and on: the same path, the ground the
/// original's plus the rise (within the tiles' straight lines), through
/// tens of metres of it.
#[test]
fn walks_over_the_ranges() {
    let (Some(mut off), Some(mut on)) = (engine(0x10, 0, false), engine(0x10, 0, true)) else { return };
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for t in 0..4000 {
        let inp = Input { keys: vec![0x50], ..Input::default() };
        assert!(off.turn(&inp).is_some() && on.turn(&inp).is_some(), "turn {t}: {:?} {:?}", off.h.errors, on.h.errors);
        let (a, b) = (off.state(), on.state());
        assert_eq!((a.x, a.z), (b.x, b.z), "turn {t}: the paths parted");
        let (x, zz) = (b.x as f64, ORIGIN_Z - b.z as f64);
        let r = rise(x, zz).expect("in the shaped region");
        // the rise as kept for the tile corners about the player, between them
        let (tx, tz) = ((x / 256.0).floor() as i64, (zz / 256.0).floor() as i64);
        let (fx, fz) = (x / 256.0 - tx as f64, zz / 256.0 - tz as f64);
        let c = |i, j| tile(tx + i, tz + j).unwrap() as f64;
        let kept = (c(0, 0) * (1.0 - fx) + c(1, 0) * fx) * (1.0 - fz) + (c(0, 1) * (1.0 - fx) + c(1, 1) * fx) * fz;
        // (within the tiles' triangles of it; and it within the sharpest
        // crests' bend of the rise itself)
        assert!((kept - r).abs() <= 80.0, "turn {t}: the rise kept {kept:.0}, the rise {r:.0}");
        assert!(((a.y - b.y) as f64 - kept).abs() <= 8.0, "turn {t}: {} over the original's {}, the rise kept {kept:.0}", -b.y, -a.y);
        (lo, hi) = (lo.min(r), hi.max(r));
    }
    assert!(on.state().z < 16_302_000, "walked to {}", on.state().z);
    assert!(hi - lo > 2000.0, "the rise ran only {lo:.0}..{hi:.0}");
}

/// Every location's rectangle is level - the rise the same all over it -
/// in the shaped regions (their first 40 locations each, as the game's own
/// tables give them).
#[test]
fn towns_stand_level() {
    for region in [0x10, 0x01, 0x3C, 0x1A] {
        let Some(e) = engine(region, 0, true) else { return };
        let m = &e.m;
        let (table, n) = (m.r32(daggerfall::map::LOCATIONS), m.r32(daggerfall::map::LOCATION_COUNT));
        for i in 0..n.min(40) {
            let rec = table + i * 0x11;
            let x = (m.r32(rec + 4) & 0x1FF_FFFF) as f64;
            let w = m.r32(rec + 8);
            let z = (w & 0xFF_FFFF) as f64;
            let (dx, dz) = (((w >> 24) & 0xF) as f64 * 4096.0, (w >> 28) as f64 * 4096.0);
            let samples: Vec<f64> = (0..=8)
                .flat_map(|i| (0..=8).map(move |j| (x + dx * i as f64 / 8.0, ORIGIN_Z - z - dz * j as f64 / 8.0)))
                .filter_map(|(x, zz)| rise(x, zz))
                .collect();
            let (lo, hi) = samples.iter().fold((f64::MAX, f64::MIN), |(a, b), &v| (a.min(v), b.max(v)));
            assert!(samples.is_empty() || hi - lo < 1.0, "region {region:#x} location {i:#x}: the rise runs {lo}..{hi}");
        }
    }
}

/// Indoors the terrain mode changes nothing the player meets: the same
/// turns in a dungeon with it off and on keep the same state (position,
/// health, clock). (Memory differs where the outdoor maps about the
/// entrance are kept: those are shaped.)
#[test]
fn indoors_untouched() {
    let Some(img) = daggerfall::exe::Image::load(&daggerfall::exe::Image::path()).ok() else { return };
    let mk = |terrain| Engine::new_game(&img, &Options { region: Some(0x11), location: Some(0xB3), dungeon: Some(true), terrain, ..Options::default() }).unwrap();
    let (mut off, mut on) = (mk(false), mk(true));
    let keys = [0x48, 0x4B, 0x48];
    for t in 0..300 {
        let inp = Input { keys: vec![keys[t % 3]], ..Input::default() };
        assert_eq!(off.turn(&inp).is_some(), on.turn(&inp).is_some(), "turn {t}");
        assert_eq!(off.state(), on.state(), "turn {t}");
    }
}

/// No steps anywhere: along lines across the whole map (through many
/// regions' borders and coasts), the rise from one tile corner to the next
/// changes by no more than a steep slope's.
#[test]
fn no_steps_at_borders() {
    if engine(0x10, 0, true).is_none() {
        return;
    }
    for row in [60.5, 150.25, 300.75, 390.5] {
        let zz = row * 32768.0;
        let mut last = None::<f64>;
        let mut steepest = 0f64;
        for i in 0..1000 * 128 {
            let x = i as f64 * 256.0;
            let r = rise(x, zz).unwrap_or(0.0);
            if let Some(l) = last {
                steepest = steepest.max((r - l).abs());
                assert!((r - l).abs() < 600.0, "row {row}: a step of {:.0} at x {x}", r - l);
            }
            last = Some(r);
        }
        println!("row {row}: steepest {steepest:.0} a tile");
    }
}
