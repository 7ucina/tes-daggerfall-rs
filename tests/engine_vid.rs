//! The Engine plays the intro (3A325, vid.rs) through the front end's
//! feed: ANIM0001.VID found in the CD's ARENA2, its frames reach the
//! screen and its palette the DAC, and a click skips it; C1500 by address
//! plays a movie to its end under a feed. Without the CD's ARENA2 beside
//! the game's directory the test skips.
mod common;

use std::cell::RefCell;
use std::rc::Rc;

use daggerfall::engine::{Engine, Input, Options};

const SCREEN: u32 = 0x14_3550;

fn has_cd() -> bool {
    let exe = daggerfall::exe::Image::path();
    let Some(root) = exe.parent().and_then(|p| p.parent()) else { return false };
    std::fs::read_dir(root).map_or(false, |d| {
        d.flatten().any(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case("ARENA2") && e.path().is_dir())
    })
}

#[test]
fn the_intro_plays_under_a_feed_until_clicked() {
    let Some(img) = common::image() else { return };
    if !has_cd() {
        eprintln!("skipping: no ARENA2 (the CD's movies)");
        return;
    }
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    // no feed: nothing played
    e.intro().expect("no intro without a feed");
    let shown: Rc<RefCell<Vec<u32>>> = Rc::default();
    let seen = shown.clone();
    e.h.feed = Some(Box::new(move |m| {
        let at = m.r32(SCREEN) as usize;
        let mut f = seen.borrow_mut();
        f.push(common::fnv(&m.mem[at..at + 64000]));
        // clicked on the 120th frame shown
        Input { left: f.len() == 120, ..Input::default() }
    }));
    e.intro().expect("the intro");
    let f = shown.borrow();
    assert!((120..125).contains(&f.len()), "the click on the 120th frame ends it: {}", f.len());
    let distinct: std::collections::BTreeSet<_> = f.iter().collect();
    assert!(distinct.len() > 10, "the movie's frames reach the screen: {} distinct", distinct.len());
    assert!(e.h.dac.iter().any(|&v| v != 0), "its palette reaches the DAC");
    assert_eq!(e.m.r8(daggerfall::vid::DONE), 1, "the movie closed");
}

#[test]
fn a_movie_by_address_plays_to_its_end() {
    let Some(img) = common::image() else { return };
    if !has_cd() {
        eprintln!("skipping: no ARENA2 (the CD's movies)");
        return;
    }
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    let name = 0x3F_2000;
    for (i, b) in b"ANIM0011.VID\0".iter().enumerate() {
        e.m.w8(name + i as u32, *b);
    }
    let frames: Rc<RefCell<u32>> = Rc::default();
    let n = frames.clone();
    e.h.feed = Some(Box::new(move |_| {
        *n.borrow_mut() += 1;
        Input::default()
    }));
    let (m, h) = (&mut e.m, &mut e.h);
    // not skippable: ANIM0011's 35 frames, their delays counted down a
    // tick a frame shown
    assert_eq!(h.answer(m, 0xC_1500, &[name, 0, 0, 0]), 1, "played");
    assert_eq!(e.m.r16(0xC_1441), 35, "every frame drawn");
    assert!(*frames.borrow() > 35, "a frame fed each screen shown: {}", frames.borrow());
}
