//! The Engine's saves (7A638 / 7A983): a game saved after some turns loads
//! back to the same place, health, time, region and area, in the same
//! engine and in a fresh one given only the files; loading is
//! deterministic (two fresh engines loading the same files save the same
//! bytes); and saves don't grow after the first load.
//!
//! Not a byte-for-byte fixed point: each load rebuilds the area (new
//! object ids, the seed and tick count moved), all of which are saved.

mod common;

use daggerfall::engine::{Engine, Input, Options, State};

fn turns(e: &mut Engine, n: usize) {
    for _ in 0..n {
        e.turn(&Input::default()).expect("turn");
    }
}

/// What a load must give back (the frame counter isn't saved).
fn kept(s: &State) -> (i32, i32, i32, u16, u16, u32, u8, u8) {
    (s.x, s.y, s.z, s.health, s.health_max, s.clock, s.region, s.area)
}

fn sizes(files: &[(String, Vec<u8>)]) -> Vec<(String, usize)> {
    files.iter().map(|(n, b)| (n.clone(), b.len())).collect()
}

#[test]
fn save_and_load() {
    let Some(img) = common::image() else { return };
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    turns(&mut e, 8);
    let before = e.state();
    e.save(0, "engine test").expect("save");
    let files = e.save_files(0);
    let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
    for want in ["SAVETREE.DAT", "SAVEVARS.DAT", "SAVENAME.TXT", "IMAGE.RAW", "RUMOR.DAT"] {
        assert!(names.contains(&want), "{want} missing from {names:?}");
    }

    // in the same engine
    e.load(0).expect("load");
    assert_eq!(kept(&e.state()), kept(&before), "after loading");
    assert!(e.h.errors.is_empty(), "{:?}", e.h.errors);
    turns(&mut e, 4);

    // in fresh engines, from the files alone; the same files load to the
    // same game (their next saves are byte-identical)
    let mut saved = Vec::new();
    for _ in 0..2 {
        let mut f = Engine::new_game(&img, &Options::default()).expect("new game");
        f.put_save_files(0, &files).expect("files");
        f.load(0).expect("load in a fresh engine");
        assert_eq!(kept(&f.state()), kept(&before), "a fresh engine");
        f.save(1, "engine test").expect("save from a fresh engine");
        saved.push(f.save_files(1));
    }
    assert!(saved[0] == saved[1], "two fresh engines loading the same save differ");

    // no growth after the first load: the same files and sizes round
    // after round
    let mut g = Engine::new_game(&img, &Options::default()).expect("new game");
    g.put_save_files(0, &saved[0]).expect("files");
    let mut last = sizes(&saved[0]);
    for slot in 1..3 {
        g.load(slot - 1).expect("load");
        g.save(slot, "engine test").expect("save");
        let now = sizes(&g.save_files(slot));
        assert_eq!(now, last, "round {slot}");
        last = now;
    }
}
