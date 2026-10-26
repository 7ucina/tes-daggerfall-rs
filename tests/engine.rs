//! The Engine: a new game reaches Z.CFG's start (a dungeon, Privateer's
//! Hold in region 17 with the shipped Z.CFG) and runs turns of main's loop;
//! the same input gives the same state, turn for turn (replay).
mod common;

use daggerfall::engine::{Engine, Input, Options};

fn script(k: u32) -> Input {
    Input { keys: if k % 3 == 0 { vec![0x48] } else { vec![] }, left: k % 5 == 0, dx: (k as i32 % 7) - 3, ..Input::default() }
}

fn run(turns: u32) -> (Vec<u32>, Engine) {
    let img = common::image().unwrap();
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    let mut digests = vec![e.digest()];
    for k in 0..turns {
        e.turn(&script(k)).expect("turn");
        digests.push(e.digest());
    }
    (digests, e)
}

#[test]
fn new_game_reaches_the_start_and_replays() {
    if common::image().is_none() {
        return;
    }
    let (a, e) = run(12);
    let s = e.state();
    assert_eq!((s.region, s.area), (17, 3), "Z.CFG's start: region 17, a dungeon");
    assert!(s.health > 0 && s.health == s.health_max);
    assert_eq!(s.frame, 12);
    assert!(e.h.errors.is_empty(), "{:?}", e.h.errors);
    let (b, _) = run(12);
    assert_eq!(a, b, "same input, same state each turn");
}

/// A new game starts where the original's does: Privateer's Hold's kind-6
/// marker (x, z as the original's camera after main's new game under the
/// emulator, harness/scene.py: 3590654, 11189641; its height -5 there
/// differs - the floor height 2455D is not ported, the marker's is -25).
#[test]
fn new_game_starts_at_the_original_marker() {
    let Some(img) = common::image() else { return };
    let e = Engine::new_game(&img, &Options::default()).expect("new game");
    let s = e.state();
    assert_eq!((s.x, s.z), (3_590_654, 11_189_641), "start x, z");
}

/// Held forward (action 0 bound to W, scan 11h), the player walks: the
/// keys' direction, the speed and the steps (walk.rs), on the Engine's
/// flat-floor stand-in for collisions.
#[test]
fn holding_forward_walks() {
    let Some(img) = common::image() else { return };
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    e.bind(0, 0x11);
    let s0 = e.state();
    for _ in 0..30 {
        e.turn(&Input { keys: vec![0x11], ..Input::default() }).expect("turn");
    }
    let s1 = e.state();
    let moved = (s1.x - s0.x).abs() + (s1.z - s0.z).abs();
    assert!(moved > 0, "walked: {s0:?} -> {s1:?}");
    assert!(e.h.errors.is_empty(), "{:?}", e.h.errors);
    eprintln!("walked {moved} units: {s0:?} -> {s1:?}");
}

/// Held forward, the player walks into one of Privateer's Hold's walls
/// and stops there (collide.rs's 234EB with modeltest.rs's model tests):
/// the dungeon's own models, which the view (82DF6, view.rs) loads
/// through the model cache each frame.
#[test]
fn walking_into_a_wall_stops() {
    let Some(img) = common::image() else { return };
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    e.bind(0, 0x11);
    let s0 = e.state();
    let mut path = vec![(s0.x, s0.z)];
    for _ in 0..600 {
        e.turn(&Input { keys: vec![0x11], ..Input::default() }).expect("turn");
        let s = e.state();
        path.push((s.x, s.z));
    }
    let (x1, z1) = path[path.len() - 1];
    let moved = (x1 - s0.x).abs() + (z1 - s0.z).abs();
    eprintln!("path: {:?}", &path[..path.len().min(80)]);
    assert!(moved > 0, "walked: {path:?}");
    assert!(path[300..].iter().all(|&p| p == (x1, z1)), "stopped at a wall: {path:?}");
    assert!(e.h.errors.is_empty(), "{:?}", e.h.errors);
    eprintln!("stopped {moved} units on");
}
