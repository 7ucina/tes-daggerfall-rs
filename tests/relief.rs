//! The terrain mode (src/relief.rs): the Wrothgarian Mountains' ground
//! reshaped and walked on, the rest of the world the original's to the
//! byte.
use daggerfall::engine::{Engine, Input, Options};
use daggerfall::relief::{level, ORIGIN_Z};

fn engine(region: u8, location: u32, terrain: bool) -> Option<Engine> {
    let img = daggerfall::exe::Image::load(&daggerfall::exe::Image::path()).ok()?;
    let opts = Options { region: Some(region), location: Some(location), dungeon: Some(false), terrain, ..Options::default() };
    Some(Engine::new_game(&img, &opts).unwrap())
}

/// Walking south from the Wrothgarian start over the ranges: the player
/// keeps going, on the ground (within a unit of its level), through a
/// rise of tens of metres (a kilometre in).
#[test]
fn walks_over_the_ranges() {
    let Some(mut e) = engine(0x10, 0, true) else { return };
    let start = e.state();
    let (mut lo, mut hi) = (i32::MAX, i32::MIN);
    for t in 0..4000 {
        assert!(e.turn(&Input { keys: vec![0x50], ..Input::default() }).is_some(), "turn {t}: {:?}", e.h.errors);
        let s = e.state();
        if t % 50 == 0 {
            let l = level(s.x as f64, ORIGIN_Z - s.z as f64).expect("in the shaped region") as i32;
            assert!((s.y + l).abs() <= 2, "turn {t}: y {} over level {l}", s.y);
        }
        (lo, hi) = (lo.min(s.y), hi.max(s.y));
    }
    let s = e.state();
    assert!(start.z - s.z > 30_000, "walked {} units", start.z - s.z);
    assert!(hi - lo > 2000, "the ground rose only {} units", hi - lo);
}

/// A location's rectangle is level ground (at its middle's height).
#[test]
fn towns_stand_level() {
    let Some(e) = engine(0x10, 0, true) else { return };
    let m = &e.m;
    let rec = m.r32(daggerfall::map::LOCATIONS);
    let x = (m.r32(rec + 4) & 0x1FF_FFFF) as f64;
    let w = m.r32(rec + 8);
    let z = (w & 0xFF_FFFF) as f64;
    let (dx, dz) = (((w >> 24) & 0xF) as f64 * 4096.0, (w >> 28) as f64 * 4096.0);
    let samples: Vec<f64> = (0..=8)
        .flat_map(|i| (0..=8).map(move |j| (x + dx * i as f64 / 8.0, ORIGIN_Z - z - dz * j as f64 / 8.0)))
        .map(|(x, zz)| level(x, zz).unwrap())
        .collect();
    let (lo, hi) = samples.iter().fold((f64::MAX, f64::MIN), |(a, b), &v| (a.min(v), b.max(v)));
    assert!(hi - lo < 2.0, "the town's ground runs {lo}..{hi}");
}

/// Outside the shaped regions the terrain mode changes nothing: the same
/// turns with it off and on leave the same memory.
#[test]
fn elsewhere_untouched() {
    let (Some(mut off), Some(mut on)) = (engine(0x11, 0xB3, false), engine(0x11, 0xB3, true)) else { return };
    let keys = [0x48, 0x4B, 0x4B];
    for t in 0..300 {
        let inp = Input { keys: vec![keys[t % 3]], ..Input::default() };
        assert_eq!(off.turn(&inp).is_some(), on.turn(&inp).is_some(), "turn {t}");
        assert_eq!(off.state(), on.state(), "turn {t}");
        if let Some(i) = off.m.mem.iter().zip(on.m.mem.iter()).position(|(a, b)| a != b) {
            panic!("turn {t}: memory at {i:#X} differs");
        }
    }
}
