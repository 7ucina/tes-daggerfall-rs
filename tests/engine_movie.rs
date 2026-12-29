//! The Engine plays a daedra's movie (51DCF, pflc.rs) when the front end
//! feeds the frames inside a turn: the movie's frames reach the screen,
//! its palette the DAC, and a click past its text ends it. Without a feed
//! it stays a default (the movie skipped).
mod common;

use std::cell::RefCell;
use std::rc::Rc;

use daggerfall::engine::{Engine, Input, Options};

const SCREEN: u32 = 0x14_3550;

#[test]
fn a_movie_plays_under_a_feed_until_clicked() {
    let Some(img) = common::image() else { return };
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    e.turn(&Input::default()).expect("a turn in the world");
    let name = 0x3F_2000;
    for (i, b) in b"AZURA.FLC\0".iter().enumerate() {
        e.m.w8(name + i as u32, *b);
    }
    // the daedra's faction, which the summoning (202C5) sets for the text's
    // %dae: without it the text is the fatal box, and the game over
    let azura = (1..=0x10).find_map(|d| {
        let f = daggerfall::faction::find(&e.m, d);
        (f != 0 && (0..5).map(|i| e.m.r8(f + 3 + i)).eq(*b"Azura")).then_some(f)
    });
    let azura = azura.expect("Azura's faction");
    e.m.w32(0x19_671C, azura);
    // no feed: a default
    let (m, h) = (&mut e.m, &mut e.h);
    assert_eq!(h.answer(m, 0x5_1DCF, &[name, 0x1E2, 0]), 0);
    assert_eq!(e.defaulted().get(&0x5_1DCF), Some(&1), "without a feed the movie is skipped");
    let shown: Rc<RefCell<Vec<Vec<u8>>>> = Rc::default();
    let seen = shown.clone();
    e.h.feed = Some(Box::new(move |m| {
        let at = m.r32(SCREEN) as usize;
        let mut f = seen.borrow_mut();
        f.push(m.mem[at..at + 64000].to_vec());
        // the button pressed every 40th read: the text moves on, then
        // (past its end, not skippable) the movie ends
        Input { left: f.len() % 40 == 0, ..Input::default() }
    }));
    let (m, h) = (&mut e.m, &mut e.h);
    let got = h.answer(m, 0x5_1DCF, &[name, 0x1E2, 0]);
    assert_eq!(got, 0, "a click past the text ends it");
    assert_eq!((e.m.exit_code, &e.h.errors), (None, &vec![]), "the game goes on");
    let f = shown.borrow();
    assert_eq!(f.len(), 40, "the movie ran until the first click (its text fits one page)");
    let distinct = {
        let mut v: Vec<&Vec<u8>> = f.iter().collect();
        v.dedup();
        v.len()
    };
    assert!(distinct > 3, "its frames changed the screen ({distinct} distinct)");
    assert!(e.h.dac.len() >= 0x300 && e.h.dac.iter().any(|&c| c != 0), "its palette was sent");
    assert_eq!(e.defaulted().get(&0x5_1DCF), Some(&1), "the fed play was no default");
}
