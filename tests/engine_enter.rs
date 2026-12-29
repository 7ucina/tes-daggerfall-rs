//! A line typed and Enter pressed as a hand does it, down for several
//! frames: the original spins on the key ([142324]) until the keyboard
//! interrupt lets it go; the Engine feeds frames until then (it once
//! stopped the game there). The rest screen's hours and loitering
//! (71B62, 71D59) and the travel map's find (9AF85, 9B0F6) played whole,
//! the tavern's days, a donation's and the tavern's escape (1F1AA, 70D66,
//! 1F107) by address.
mod common;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use daggerfall::engine::{Engine, Input, Options};

const MODE: u32 = 0x19_6274;
const CLOCK: u32 = 0x19_5BF4;

/// Frames of input, taken by the turns and the modal loops alike.
type Script = Rc<RefCell<VecDeque<Input>>>;

fn feed(e: &mut Engine) -> Script {
    let q: Script = Default::default();
    let (f, over) = (q.clone(), RefCell::new(0));
    e.h.feed = Some(Box::new(move |_| {
        f.borrow_mut().pop_front().unwrap_or_else(|| {
            // (the script out: a box still up is read with a key)
            let mut n = over.borrow_mut();
            *n += 1;
            assert!(*n < 3000, "a loop waits for ever");
            Input { keys: if *n % 40 >= 36 { vec![0x1C] } else { Vec::new() }, ..Input::default() }
        })
    }));
    e.h.feed_view = true;
    e.h.mouse_at_read = true;
    q
}

/// `i` held `n` frames, then `rest` with nothing held.
fn hold(q: &Script, i: Input, n: usize, rest: usize) {
    let at = i.at;
    q.borrow_mut().extend(std::iter::repeat_n(i, n));
    q.borrow_mut().extend(std::iter::repeat_n(Input { at, ..Input::default() }, rest));
}

fn key(q: &Script, code: u8, n: usize) {
    hold(q, Input { keys: vec![code], ..Input::default() }, n, 3);
}

fn click(q: &Script, x: i32, y: i32) {
    hold(q, Input { at: Some((x, y)), ..Input::default() }, 1, 0);
    hold(q, Input { left: true, at: Some((x, y)), ..Input::default() }, 3, 20);
}

/// Turns until the script is out, then `more` with nothing held.
fn play(e: &mut Engine, q: &Script, more: usize) {
    let mut left = more;
    while left > 0 {
        let next = q.borrow_mut().pop_front();
        let i = next.unwrap_or_else(|| {
            left -= 1;
            Input::default()
        });
        assert!(e.turn(&i).is_some(), "the game stopped: {:?}", e.h.errors);
    }
}

fn hours(at: (i32, i32)) {
    let Some(img) = common::image() else { return };
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    e.turn(&Input::default()).expect("a turn in the world");
    // no creature near to forbid it
    e.m.w32(0x19_5B14, 0);
    let q = feed(&mut e);
    let before = e.m.r32(CLOCK);
    key(&q, 0x13, 3);
    hold(&q, Input::default(), 0, 10);
    click(&q, at.0, at.1);
    key(&q, 3, 1);
    key(&q, 0x1C, 6);
    play(&mut e, &q, 400);
    let past = e.m.r32(CLOCK).wrapping_sub(before);
    assert!((0x78..0x96).contains(&past), "two hours passed: {past} minutes; typed {} mode {:x} {:?}", e.m.r32(0x19_5B8C), e.m.r8(MODE), e.h.messages);
}

#[test]
fn rest_for_a_while() {
    hours((110, 75));
}

#[test]
fn loiter_for_a_while() {
    hours((210, 75));
}

#[test]
fn a_place_found_by_name() {
    let Some(img) = common::image() else { return };
    let mut e = Engine::scene_at(&img, Some((0x11, 0xB3, b't'))).expect("outdoors");
    e.turn(&Input::default()).expect("a turn outdoors");
    let q = feed(&mut e);
    key(&q, 0x11, 3);
    hold(&q, Input::default(), 0, 10);
    click(&q, 70, 65);
    click(&q, 26, 180);
    for c in [0x20, 0x1E, 0x22, 0x22, 0x12, 0x13, 0x21, 0x1E, 0x26, 0x26] {
        key(&q, c, 2);
    }
    key(&q, 0x1C, 6);
    // asked whether to go there: yes
    hold(&q, Input::default(), 0, 60);
    key(&q, 0x15, 3);
    play(&mut e, &q, 30);
    assert_eq!(e.m.r8(MODE), 0x13, "the travel map is up");
    let at = e.m.r32(0x19_5DB0);
    let name: String = (0..32).map(|i| e.m.r8(at + i)).take_while(|&c| c != 0).map(char::from).collect();
    assert_eq!(name, "Daggerfall", "the place found");
    assert_eq!(e.m.r8(0x19_0CE5), 1, "the journey's dialog is up");
}

#[test]
fn the_other_spins_take_frames() {
    let Some(img) = common::image() else { return };
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    for (at, code) in [(0x1_F1AA, 0x1C), (0x7_0D66, 0x1C), (0x1_F107, 1u8)] {
        let q = feed(&mut e);
        let down = 0x14_2308 + code as u32;
        e.m.w8(down, 1);
        key(&q, code, 4);
        let mut h = std::mem::take(&mut e.h);
        h.answer(&mut e.m, at, &[]);
        e.h = h;
        assert_eq!(e.m.r8(down), 0, "{at:x}: let go");
        assert_eq!(q.borrow().len(), 2, "{at:x}: the frames until it was");
    }
}

/// The yes/no boxes the frame's routines and the conversation put up (the
/// guards' "Do you wish to surrender", message 0Fh; the language fee's,
/// 1C20h) are the kind that asks (5): Y answers them.
#[test]
fn the_frames_questions_take_an_answer() {
    use daggerfall::frame::ByCall;
    const ANSWER: u32 = 0x19_6271;
    let Some(img) = common::image() else { return };
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    for (id, talk) in [(0xF, false), (0x1C20, true)] {
        let q = feed(&mut e);
        hold(&q, Input::default(), 0, 5);
        key(&q, 0x15, 3);
        let id = daggerfall::damage::question(&mut e.m, id);
        let mut h = std::mem::take(&mut e.h);
        let mut by = ByCall::new(&mut h);
        if talk {
            daggerfall::talk::TalkHooks::question(&mut by, &mut e.m, id);
        } else {
            daggerfall::damage::DamageHooks::message_id(&mut by, &mut e.m, id, 5);
        }
        e.h = h;
        assert_eq!(e.m.r8(ANSWER), 1, "question {id:x}: yes");
    }
}

/// Enter on the save screen, held as a finger holds it, brings up the name's
/// box and no more: the box clears the keys (142790) and the keyboard says
/// nothing of the held key for half a second. (Each frame's input told of it
/// anew, it answered the box at once: a game saved with no name asked.) Then
/// the name typed, a held Backspace deleting one letter after another.
#[test]
fn a_held_enter_opens_the_name_box_and_no_more() {
    let Some(img) = common::image() else { return };
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    e.h.frame_counts = 2;
    e.keyboard();
    let q = feed(&mut e);
    for _ in 0..3 {
        e.turn(&Input::default()).expect("a turn");
    }
    // Enter down 300 ms: the box is up and waits
    key(&q, 0x1C, 22);
    // a, b, c, then Backspace down long enough for two (500 ms and a bit)
    for c in [0x1E, 0x30, 0x2E] {
        key(&q, c, 6);
    }
    key(&q, 0x0E, 40);
    key(&q, 0x20, 6);
    key(&q, 0x1C, 6);
    let mut h = std::mem::take(&mut e.h);
    h.answer(&mut e.m, 0x7_B222, &[1]);
    e.h = h;
    assert_eq!((e.m.exit_code, &e.h.errors), (None, &vec![]));
    let files = e.m.dos.written_files();
    let name = files.iter().find(|(k, _)| k.ends_with("SAVE0\\SAVENAME.TXT")).expect("a game saved").1;
    assert_eq!(name.split(|&b| b == 0).next().unwrap(), b"ad", "the name typed");
}
