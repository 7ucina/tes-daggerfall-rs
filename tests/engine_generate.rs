//! The Engine's creation through generate.c's screens (generate.rs,
//! enginequiz.rs): a scripted run through the name, face, roll, skills,
//! reflexes and summary - the name typed, the face and reflexes picked,
//! every bonus point spent, the attributes' maxima made, the level sum
//! counted; a script that runs out stops creation.
mod common;

use daggerfall::engine::{Creation, Engine, Options};

const OK: [(u8, u16, u16); 3] = [(0, 280, 180), (1, 280, 180), (0, 280, 180)];

/// The guided run harness/gen_generate.py drives the original through:
/// OK on the face (after the next face, button 22h), each attribute
/// selected and raised twice, six points to each skill group, the third
/// reflex, OK on the summary.
fn script() -> Vec<(u8, u16, u16)> {
    let mut s = vec![(0, 10, 10), (0, 100, 100), (1, 300, 73), (0, 300, 73)];
    s.extend(OK);
    for k in 0..8u16 {
        s.extend([(1, 20, 30 + 22 * k), (0, 20, 30 + 22 * k)]);
        for _ in 0..2 {
            s.extend([(1, 50, 24 + 22 * k), (0, 50, 24 + 22 * k)]);
        }
    }
    s.extend(OK);
    for y in [35u16, 84, 133] {
        for _ in 0..7 {
            s.extend([(1, 234, y), (0, 234, y)]);
        }
    }
    s.extend(OK);
    s.extend([(1, 150, 170), (0, 150, 170)]);
    s.extend(OK);
    s.extend(OK);
    s
}

fn start(img: &daggerfall::exe::Image, s: Vec<(u8, u16, u16)>) -> Result<Engine, String> {
    let c = Creation { class: 3, answers: Some(vec![0; 12]), quiz: None, screens: Some(s), intro: None };
    let opts = Options { creation: Some(c), name: "Ysolde".into(), ..Options::default() };
    Engine::new_game(img, &opts)
}

#[test]
fn the_screens_make_the_character() {
    let Some(img) = common::image() else { return };
    let e = start(&img, script()).unwrap_or_else(|x| panic!("{x}"));
    let p = e.m.r32(daggerfall::enter::PLAYER);
    let name: Vec<u8> = (0..6).map(|i| e.m.r8(p + i)).collect();
    assert_eq!(&name, b"Ysolde");
    assert_eq!(e.m.r8(p + 6), 0);
    assert_eq!(e.m.r8(p + 0x80), 1, "the next face");
    assert_eq!(e.m.r8(p + 0x82), 2, "the third reflex");
    assert_eq!(e.m.r16(daggerfall::generate::POINTS), 0, "every attribute point spent");
    for g in 0..3 {
        assert_eq!(e.m.r16(daggerfall::generate::SKILL_POINTS + 2 * g), 0, "group {g}'s skill points spent");
    }
    for i in 0..8 {
        assert_eq!(e.m.r16(p + 0x30 + 2 * i), e.m.r16(p + 0x20 + 2 * i), "attribute {i}'s maximum");
    }
    assert_eq!(e.m.r32(p + 0x58), daggerfall::character::level_skill_sum(&e.m) as u32, "the level sum");
    assert_eq!(e.m.r8(daggerfall::generate::MODE), 0, "the screens closed");
    assert!(e.h.errors.is_empty(), "{:?}", e.h.errors);
    // the same script, the same character
    let f = start(&img, script()).unwrap();
    assert_eq!(e.m.mem[p as usize..p as usize + 0x230], f.m.mem[p as usize..p as usize + 0x230]);
}

#[test]
fn a_script_that_runs_out_stops_creation() {
    let Some(img) = common::image() else { return };
    let mut s = script();
    s.truncate(20);
    assert!(start(&img, s).is_err());
}
