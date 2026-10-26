//! The Engine's creation through intro.c's whole new game (intro.rs,
//! enginequiz.rs `Intro`): the main menu's start key, a province clicked
//! on the map and taken in its box, the sex asked, the class by the
//! questionnaire, the background's choice, generate.c's screens; then the
//! game starts. The CD's ARENA2 must be there (the menu's and the map's
//! pictures are only on the CD).
mod common;

use daggerfall::engine::{Creation, Engine, IntroScript, Options};

const OK: [(u8, u16, u16); 3] = [(0, 280, 180), (1, 280, 180), (0, 280, 180)];

/// generate.c's guided run (as engine_generate.rs).
fn screens() -> Vec<(u8, u16, u16)> {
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

/// A point of province `p` on tamriel2.img (its pixel p).
fn province(p: u8) -> Option<(u16, u16)> {
    let dir = daggerfall::exe::Image::path().parent()?.join("ARENA2");
    let map = std::fs::read(dir.join("TAMRIEL2.IMG")).ok()?;
    let i = map.iter().take(64000).position(|&b| b == p)?;
    Some(((i % 320) as u16, (i / 320) as u16))
}

fn cd_there() -> bool {
    let cd = daggerfall::exe::Image::path().parent().and_then(|p| p.parent()).map(|p| p.join("arena2"));
    cd.is_some_and(|d| d.join("PICK03I0.IMG").exists())
}

/// The start key, province `p` clicked and taken, the sex box's answer
/// `sex`, the questionnaire's button, the background answered at random.
fn script(p: u8, sex: u8) -> IntroScript {
    let (x, y) = province(p).unwrap();
    let idle = (0u8, 5u16, 5u16);
    let mut mouse = vec![(0, 10, 10)];
    mouse.extend([(1, x, y), (0, x, y), idle, idle]);
    mouse.extend([idle; 3]);
    // the questionnaire's button, then the background's first (answered at random)
    mouse.extend([(1, 160, 140), (0, 160, 140), idle, idle, (1, 160, 80), (0, 160, 80), idle]);
    IntroScript { mouse, keys: vec![b's'], boxes: vec![1, sex] }
}

fn start(img: &daggerfall::exe::Image, s: IntroScript) -> Result<Engine, String> {
    let c = Creation { class: 0, answers: None, quiz: Some(vec![1; 10]), screens: Some(screens()), intro: Some(s) };
    let opts = Options { creation: Some(c), name: "Ysolde".into(), ..Options::default() };
    Engine::new_game(img, &opts)
}

#[test]
fn the_intro_makes_the_character() {
    let Some(img) = common::image() else { return };
    if !cd_there() {
        eprintln!("no CD directory: skipped");
        return;
    }
    let e = start(&img, script(6, 2)).unwrap_or_else(|x| panic!("{x}"));
    let p = e.m.r32(daggerfall::enter::PLAYER);
    let name: Vec<u8> = (0..6).map(|i| e.m.r8(p + i)).collect();
    assert_eq!(&name, b"Ysolde");
    assert_eq!(e.m.r8(p + 0x43), 5, "the province clicked: its pixel less one");
    assert_eq!(e.m.r8(p + 0x40) & 1, 1, "the second button: female");
    assert_eq!(e.m.r32(daggerfall::intro::CLASS_PICKED) as i32 >= 0, true, "a class from the questionnaire");
    assert_eq!(e.m.r16(daggerfall::generate::POINTS), 0, "generate.c's screens done");
    assert!(e.h.errors.is_empty(), "{:?}", e.h.errors);
    // the same script, the same character; another province, another race
    let f = start(&img, script(6, 2)).unwrap();
    assert_eq!(e.m.mem[p as usize..p as usize + 0x230], f.m.mem[p as usize..p as usize + 0x230]);
    let g = start(&img, script(2, 1)).unwrap();
    assert_eq!(g.m.r8(g.m.r32(daggerfall::enter::PLAYER) + 0x43), 1);
    assert_eq!(g.m.r8(g.m.r32(daggerfall::enter::PLAYER) + 0x40) & 1, 0, "the first button: male");
}

#[test]
fn a_script_that_runs_out_stops_creation() {
    let Some(img) = common::image() else { return };
    if !cd_there() {
        return;
    }
    let mut s = script(6, 2);
    s.mouse.truncate(3);
    assert!(start(&img, s).is_err());
}
