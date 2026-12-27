//! The two ways to a class besides the list's standard ones, as a player
//! reaches them from the title menu (`Engine::restart` on a feed,
//! enginequiz.rs `Restart`): the ten questions (51026), their class
//! offered in its box and loaded from CLASSnn.CFG, and the list's Custom
//! (52DC3). Both were once left to the hooks' default answer, 0: a new
//! character of no class, its attributes near nothing. The CD's ARENA2
//! must be there. And the background's twelve questions (245EF), whose
//! words were once left undrawn on their screen.
mod common;

use daggerfall::engine::{Engine, Input, Options};
use daggerfall::intro::{CLASS, CLASS_PICKED};
use std::{cell::RefCell, rc::Rc};

fn cd() -> Option<std::path::PathBuf> {
    let d = daggerfall::exe::Image::path().parent()?.parent()?.join("arena2");
    d.join("CLASS00.CFG").exists().then_some(d)
}

fn press(k: u8) -> Vec<Input> {
    let mut v = vec![Input { keys: vec![k], at: Some((10, 10)), ..Input::default() }; 3];
    v.extend(vec![Input { at: Some((10, 10)), ..Input::default() }; 6]);
    v
}

fn click(x: i32, y: i32) -> Vec<Input> {
    let mut v = vec![Input { left: true, at: Some((x, y)), ..Input::default() }; 3];
    v.extend(vec![Input { at: Some((x, y)), ..Input::default() }; 8]);
    v
}

/// The title menu, High Rock and its box, female; then `more`, and `then`
/// over and over until `done` says so (at most `most` frames).
fn play(img: &daggerfall::exe::Image, more: Vec<Input>, then: Vec<Input>, most: usize, done: fn(&daggerfall::machine::Machine) -> bool) -> (Engine, bool) {
    let mut first: Vec<Input> = [press(0x1F), click(92, 60), click(128, 129), click(192, 104)].concat();
    first.extend(more);
    let ended = Rc::new(RefCell::new(false));
    let (end, mut n) = (ended.clone(), 0);
    let mut e = Engine::new_game(img, &Options::default()).unwrap_or_else(|x| panic!("{x}"));
    // (creation's stand-in character has a class: not the one chosen here)
    let class = e.m.r32(CLASS);
    for i in 0..0x4A {
        e.m.w8(class + i, 0);
    }
    e.m.w32(CLASS_PICKED, 0x7777);
    e.h.feed = Some(Box::new(move |m| {
        n += 1;
        if n > first.len() && done(m) {
            *end.borrow_mut() = true;
            m.bound_stop();
        }
        assert!(n < most, "never got there");
        first.get(n - 1).cloned().unwrap_or_else(|| then[(n - 1 - first.len()) % then.len()].clone())
    }));
    e.h.feed_view = true;
    e.h.mouse_at_read = true;
    let _ = e.restart();
    let ended = *ended.borrow();
    (e, ended)
}

#[test]
fn the_ten_questions_give_a_class() {
    let Some(img) = common::image() else { return };
    let Some(cd) = cd() else {
        eprintln!("no CD directory: skipped");
        return;
    };
    // a, a, a ... and, once offered, the box's yes
    let then = [press(0x1E), click(127, 125)].concat();
    let (e, ended) = play(&img, click(160, 150), then, 60_000, |m| m.r32(CLASS_PICKED) != 0x7777);
    assert!(ended, "{:?}", e.h.errors);
    let picked = e.m.r32(CLASS_PICKED);
    assert!(picked < 0x12, "class {picked:x}");
    let file = std::fs::read(cd.join(format!("CLASS{picked:02}.CFG"))).unwrap();
    let class = e.m.r32(CLASS);
    let got: Vec<u8> = (0..file.len() as u32).map(|i| e.m.r8(class + i)).collect();
    assert_eq!(got, file, "the class's own file");
}

#[test]
fn the_list_s_custom_opens_the_class_maker() {
    let Some(img) = common::image() else { return };
    if cd().is_none() {
        eprintln!("no CD directory: skipped");
        return;
    }
    // the list, down past the standard classes, enter
    let mut more = click(160, 85);
    for _ in 0..0x14 {
        more.extend(press(0x50));
    }
    more.extend(press(0x1C));
    let idle = vec![Input { at: Some((10, 10)), ..Input::default() }; 1];
    // the maker's eight attributes start at 50
    let (e, ended) = play(&img, more, idle, 3_000, |m| {
        m.r32(CLASS_PICKED) == 0x12 && (0..8).all(|i| m.r16(m.r32(CLASS) + 0x3A + 2 * i) == 50)
    });
    assert!(ended, "{:?}", e.h.errors);
}

/// A key held a quarter of a second answers one question: its film waits
/// for the key to be let go (CE92C).
#[test]
fn a_held_key_answers_one_question() {
    let Some(img) = common::image() else { return };
    if cd().is_none() {
        eprintln!("no CD directory: skipped");
        return;
    }
    let mut more = click(160, 150);
    more.extend(vec![Input { at: Some((10, 10)), ..Input::default() }; 20]);
    more.extend(vec![Input { keys: vec![0x1E], at: Some((10, 10)), ..Input::default() }; 14]);
    more.extend(vec![Input { at: Some((10, 10)), ..Input::default() }; 400]);
    let idle = vec![Input { at: Some((10, 10)), ..Input::default() }; 1];
    let (e, ended) = play(&img, more, idle, 3_000, |_| true);
    assert!(ended, "{:?}", e.h.errors);
    let answers: u32 = (0..3).map(|k| e.m.r8(0x19_9819 + k) as u32).sum();
    assert_eq!(answers, 1);
}

/// The background's questions are written on their screen and take a click
/// each: twelve, then the box of what they changed.
#[test]
fn the_background_questions_are_drawn_and_answered() {
    let Some(img) = common::image() else { return };
    if cd().is_none() {
        eprintln!("no CD directory: skipped");
        return;
    }
    // the list's class under the pointer, its box's yes, the questions
    let more = [click(160, 85), press(0x1C), click(127, 125), click(160, 150)].concat();
    let then = [vec![Input { at: Some((60, 86)), ..Input::default() }; 12], click(60, 86)].concat();
    let (e, ended) = play(&img, more, then, 6_000, |m| m.r32(0x19_0CAC) == 11);
    assert!(ended, "{:?}", e.h.errors);
    // the question's window (20h.., 1Ah..) holds the last question's text
    // in its colour, 91h
    let screen = e.m.r32(0x14_3550);
    let inked = (0x18..0x48u32).flat_map(|y| (0x20..0x120).map(move |x| y * 320 + x)).filter(|&o| e.m.r8(screen + o) == 0x91).count();
    assert!(inked > 60, "{inked} pixels of text");
}
