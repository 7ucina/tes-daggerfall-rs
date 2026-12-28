//! The Engine's creation through intro.c's whole new game on a front
//! end's feed (`Engine::new_game_fed`, enginequiz.rs `Intro` fed): the
//! frames the game window's window would give - the title menu's S, High Rock
//! and its box, female, the class list's Spellsword and its box, the
//! background's fast start, the name typed, the face, the points, the
//! reflexes, the summary, the movies escaped, the opening boxes - recorded
//! from `daggerfall --play` (DV_SEQ) in tests/turns.rs's `feed seq` form.
//! Fed, generate.c's screens take the name from the text field and run
//! the frame's input and the boxes' frames for real, as main's restart
//! does (`Restart`): the name kept, the game's mode back to 0 so the
//! player walks. The CD's ARENA2 must be there.
mod common;

use daggerfall::engine::{Creation, Engine, Input, IntroScript, Options};

/// The frames, each `keys/B@X,Y*N` (hex scan codes or '-'; buttons B at
/// X, Y; N frames).
const SEQ: [&str; 20] = [
    "-*3;1f*3;-*8;-/1@92,60*3;-/0@92,60*3;-*5;-/1@128,129*3;-/0@128,129*3;-*5;-/1@192,104*3;",
    "-/0@192,104*3;-*5;-/1@160,90*3;-/0@160,90*3;-*5;-/1@105,74*3;-/0@105,74*3;-*5;1c*3;-*8;",
    "-/1@128,125*3;-/0@128,125*3;-*8;-/1@160,85*3;-/0@160,85*3;-*8;-/1@160,100*3;",
    "-/0@160,100*3;-*8;2a;2a,26;2a;-;15;-;13;-;1e;-*3;1c*3;-*11;-/1@282,182*3;-/0@282,182*3;",
    "-*8;-/1@24,24*3;-/0@24,24*3;-*3;-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;",
    "-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;",
    "-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;",
    "-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;",
    "-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;",
    "-/1@282,182*3;-/0@282,182*3;-*10;-/1@120,35*3;-/0@120,35*3;-*4;-/1@234,35*3;",
    "-/0@234,35*3;-*4;-/1@234,35*3;-/0@234,35*3;-*4;-/1@234,35*3;-/0@234,35*3;-*4;",
    "-/1@234,35*3;-/0@234,35*3;-*4;-/1@234,35*3;-/0@234,35*3;-*4;-/1@234,35*3;-/0@234,35*3;",
    "-*4;-/1@120,83*3;-/0@120,83*3;-*4;-/1@234,84*3;-/0@234,84*3;-*4;-/1@234,84*3;",
    "-/0@234,84*3;-*4;-/1@234,84*3;-/0@234,84*3;-*4;-/1@234,84*3;-/0@234,84*3;-*4;",
    "-/1@234,84*3;-/0@234,84*3;-*4;-/1@234,84*3;-/0@234,84*3;-*4;-/1@120,132*3;-/0@120,132*3;",
    "-*4;-/1@234,133*3;-/0@234,133*3;-*4;-/1@234,133*3;-/0@234,133*3;-*4;-/1@234,133*3;",
    "-/0@234,133*3;-*4;-/1@234,133*3;-/0@234,133*3;-*4;-/1@234,133*3;-/0@234,133*3;-*4;",
    "-/1@234,133*3;-/0@234,133*3;-*4;-/1@282,182*3;-/0@282,182*3;-*10;-/1@282,182*3;",
    "-/0@282,182*3;-*20;-/1@282,182*3;-/0@282,182*3;-*20;1*3;-*13;1*3;-*13;1*3;-*13;1*3;-*13;",
    "-/1@160,100*3;-/0@160,100*3;-*10;-/1@190,118*3;-/0@190,118*3;-*10",
];

fn frames() -> Vec<Input> {
    let mut out = Vec::new();
    for t in SEQ.concat().split(';') {
        let (t, n) = t.split_once('*').unwrap_or((t, "1"));
        let (k, mouse) = t.split_once('/').unwrap_or((t, ""));
        let keys = if k == "-" { Vec::new() } else { k.split(',').map(|c| common::hex(c) as u8).collect() };
        let mut inp = Input { keys, ..Input::default() };
        if let Some((b, xy)) = mouse.split_once('@') {
            let b: u8 = b.parse().unwrap();
            let (x, y) = xy.split_once(',').unwrap();
            inp.left = b & 1 != 0;
            inp.right = b & 2 != 0;
            inp.at = Some((x.parse().unwrap(), y.parse().unwrap()));
        }
        for _ in 0..n.parse::<usize>().unwrap() {
            out.push(inp.clone());
        }
    }
    out
}

fn cd_there() -> bool {
    let cd = daggerfall::exe::Image::path().parent().and_then(|p| p.parent()).map(|p| p.join("arena2"));
    cd.is_some_and(|d| d.join("PICK03I0.IMG").exists())
}

#[test]
fn fed_creation_keeps_the_name_and_lets_the_player_walk() {
    creation_to_the_world(false);
}

/// The same frames through the front end's own start: nothing entered
/// (`Options::title`), then main's restart into the title menu.
#[test]
fn creation_from_the_title_start_lets_the_player_walk() {
    creation_to_the_world(true);
}

fn creation_to_the_world(title: bool) {
    use std::{cell::RefCell, rc::Rc};
    let Some(img) = common::image() else { return };
    if !cd_there() {
        eprintln!("no CD directory: skipped");
        return;
    }
    // one queue for the fed frames and the turns, as the window's input
    let queue = Rc::new(RefCell::new(std::collections::VecDeque::from(frames())));
    let (q, mut over) = (queue.clone(), 0);
    let feed: daggerfall::engine::Feed = Box::new(move |_| {
        q.borrow_mut().pop_front().unwrap_or_else(|| {
            over += 1;
            assert!(over < 500, "a screen still waits after the recorded frames");
            Input::default()
        })
    });
    let c = Creation { class: 0, answers: None, quiz: Some(Vec::new()), screens: Some(Vec::new()), intro: Some(IntroScript::default()) };
    let mut e = if title {
        let opts = Options { title, ..Options::default() };
        let mut e = Engine::new_game(&img, &opts).unwrap_or_else(|x| panic!("{x}"));
        e.h.feed = Some(feed);
        e
    } else {
        let opts = Options { creation: Some(c), ..Options::default() };
        Engine::new_game_fed(&img, &opts, feed).unwrap_or_else(|x| panic!("{x}"))
    };
    e.h.feed_view = true;
    e.h.mouse_at_read = true;
    if title {
        e.restart().unwrap_or_else(|| panic!("{:?}", e.h.errors));
    }
    let p = e.m.r32(daggerfall::enter::PLAYER);
    let name: Vec<u8> = (0..5).map(|i| e.m.r8(p + i)).collect();
    assert_eq!(&name, b"Lyra\0", "the name typed");
    assert_eq!(e.m.r8(p + 0x40) & 1, 1, "female");
    loop {
        let Some(inp) = queue.borrow_mut().pop_front() else { break };
        assert!(e.turn(&inp).is_some(), "{:?}", e.h.errors);
    }
    assert_eq!(e.m.r8(daggerfall::generate::MODE), 0, "the game's mode back to 0");
    let before = e.state();
    for _ in 0..30 {
        assert!(e.turn(&Input { keys: vec![0x48], ..Input::default() }).is_some(), "{:?}", e.h.errors);
    }
    let after = e.state();
    assert!((before.x, before.z) != (after.x, after.z), "walked: {before:?} -> {after:?}");
}
