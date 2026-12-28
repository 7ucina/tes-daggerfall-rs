//! The modal screens on a front end's input (`Defaults::feed`): a click in
//! a screen whose loop polls the mouse itself (12B136 after noting the
//! held buttons, [196279]) is seen as the press it is - the load screen,
//! the options' controls, the transport menu, the bank's yes/no - and
//! escape closes the inventory window (92C39's spin fed until let go).
//! And the start at the title menu (`Options::title`): nothing entered
//! before the first game.

mod common;

use daggerfall::engine::{Engine, Input, Options};

fn new_game() -> Option<Engine> {
    let img = common::image()?;
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    e.turn(&Input::default()).expect("a turn in the world");
    // as the window sets them
    e.h.feed_view = true;
    e.h.mouse_at_read = true;
    Some(e)
}

fn answer(e: &mut Engine, addr: u32, args: &[u32]) -> u32 {
    let mut h = std::mem::take(&mut e.h);
    let r = h.answer(&mut e.m, addr, args);
    e.h = h;
    r
}

/// The screen of `addr` run with a click at each of `at` in turn (held
/// three frames, six apart): its answer and the frames it took. A screen
/// that never closes fails.
fn clicked(e: &mut Engine, addr: u32, args: &[u32], at: &[(i32, i32)]) -> (u32, usize) {
    let frames = std::rc::Rc::new(std::cell::Cell::new(0usize));
    let (f, at) = (frames.clone(), at.to_vec());
    e.h.feed = Some(Box::new(move |_| {
        let n = f.get();
        f.set(n + 1);
        assert!(n < 200, "{addr:x}: the clicks were not seen");
        let k = (n / 9).min(at.len() - 1);
        Input { left: n / 9 < at.len() && n % 9 >= 6, at: Some(at[k]), ..Input::default() }
    }));
    let r = answer(e, addr, args);
    e.h.feed = None;
    (r, frames.get())
}

#[test]
fn the_load_screen_takes_clicks() {
    let Some(mut e) = new_game() else { return };
    let before = e.state();
    e.save(1, "one").expect("save");
    let clock = daggerfall::calendar::CLOCK;
    e.m.w32(clock, before.clock + 999);
    // slot 1's picture, then the load button
    clicked(&mut e, 0x7_B222, &[0], &[(80, 90), (160, 10)]);
    assert!(e.h.errors.is_empty(), "{:?}", e.h.errors);
    assert_eq!(e.state().clock, before.clock, "slot 1 loaded");
    // the cancel button: back with nothing loaded
    e.m.w32(clock, before.clock + 999);
    clicked(&mut e, 0x7_B222, &[0], &[(160, 160)]);
    assert_eq!(e.state().clock, before.clock + 999, "nothing loaded");
}

#[test]
fn the_controls_screen_takes_clicks() {
    let Some(mut e) = new_game() else { return };
    clicked(&mut e, 0x4_3CD6, &[], &[(280, 195)]);
    assert!(e.h.errors.is_empty(), "{:?}", e.h.errors);
}

#[test]
fn the_transport_menu_takes_clicks() {
    let Some(mut e) = new_game() else { return };
    e.m.w8(0x17_89FA, 1); // outdoors, as the menu asks
    clicked(&mut e, 0x9_8651, &[], &[(160, 96)]);
    assert!(e.h.errors.is_empty(), "{:?}", e.h.errors);
}

/// The bank's question: a click on each of its buttons, where the box has
/// laid them out ([195F38] their top; two of them at 70h and B0h).
#[test]
fn the_banks_question_takes_clicks() {
    let Some(mut e) = new_game() else { return };
    assert_eq!(answer(&mut e, 0x6_B376, &[1]), 1, "the bank open");
    for (x, want) in [(0x80, 1), (0xC0, 0)] {
        let mut n = 0;
        e.h.feed = Some(Box::new(move |m| {
            n += 1;
            assert!(n < 200, "the click at {x} was not seen");
            let y = m.r16(daggerfall::msgbox::BUTTON_Y) as i32 + 8;
            Input { left: (6..9).contains(&n), at: Some((x, y)), ..Input::default() }
        }));
        let got = answer(&mut e, 0x6_C9E2, &[0x42D]);
        assert_eq!(got, want, "the button at {x}");
        assert!(e.h.errors.is_empty(), "{:?}", e.h.errors);
    }
}

#[test]
fn escape_closes_the_inventory() {
    let Some(mut e) = new_game() else { return };
    let frames = std::rc::Rc::new(std::cell::Cell::new(0usize));
    let f = frames.clone();
    // escape still down for three frames, then let go
    e.h.feed = Some(Box::new(move |_| {
        let n = f.get();
        f.set(n + 1);
        assert!(n < 200, "the window still waits on escape");
        Input { keys: if n < 3 { vec![1] } else { Vec::new() }, ..Input::default() }
    }));
    let mode = 0x19_6274;
    let open = Input { keys: vec![0x40], ..Input::default() };
    e.turn(&open).expect("a turn");
    for _ in 0..4 {
        e.turn(&Input::default()).expect("a turn");
    }
    assert_ne!(e.m.r8(mode), 0, "the inventory open");
    let mut turns = 0;
    while e.m.r8(mode) != 0 {
        turns += 1;
        assert!(turns < 10, "escape does not close the inventory");
        e.turn(&Input { keys: vec![1], ..Input::default() }).expect("a turn");
    }
    assert_eq!(frames.get(), 4, "the frames until escape is let go");
}

#[test]
fn the_title_start_enters_nothing() {
    let Some(mut e) = new_game() else { return };
    let before = e.state();
    e.save(0, "zero").expect("save");
    let files = e.save_files(0);
    let img = common::image().expect("the image");
    let mut t = Engine::new_game(&img, &Options { title: true, ..Options::default() }).expect("title start");
    // XnGine's terrain quarters and tree densities as the program holds
    // them, as the original's are at its title menu
    for k in 0..4 {
        assert_eq!(t.m.r32(0xC_2893 + 4 * k), 0xFFFF_FFFF, "quarter {k}");
    }
    let table: Vec<u8> = (0..8).map(|k| t.m.r8(0xC_2BB8 + k)).collect();
    assert_eq!(table, [0x32, 5, 0xF, 0x14, 0x1E, 0x28, 0x2D, 0x32]);
    t.put_save_files(0, &files).expect("the files put");
    assert!(t.has_save(0), "slot 0 there");
    t.load_started(0).expect("load");
    let after = t.state();
    assert_eq!((after.x, after.y, after.z, after.region, after.area), (before.x, before.y, before.z, before.region, before.area));
    for _ in 0..5 {
        t.turn(&Input::default()).expect("a turn");
    }
}

/// A swing of the weapon by the mouse (72AC7): its button held and the
/// mouse flicked across, at the window's pace (2 counts a frame): the
/// swing starts, whether the flick comes in one frame or over a BIOS
/// tick's four; a slow drag, or the flick without the button, does not.
#[test]
fn a_flick_of_the_mouse_swings_the_weapon() {
    const FRAMES_LEFT: u32 = 0x1A_4A70;
    for (what, right, step, frames, want) in [
        ("a flick in a frame", true, (50, 0), 1, true),
        ("a flick over four frames", true, (13, 0), 4, true),
        ("down, two units a row", true, (0, 24), 1, true),
        ("a slow drag", true, (3, 0), 30, false),
        ("no button", false, (50, 0), 1, false),
    ] {
        let Some(mut e) = new_game() else { return };
        e.h.frame_counts = 2;
        // the weapon drawn (its key), the button down
        e.turn(&Input { keys: vec![0x1E], at: Some((160, 90)), ..Input::default() }).expect("a turn");
        let mut go = |right, (dx, dy)| {
            e.turn(&Input { right, dx, dy, at: Some((160, 90)), ..Input::default() }).expect("a turn");
            e.m.r32(FRAMES_LEFT) != 0
        };
        for _ in 0..12 {
            go(false, (0, 0));
        }
        for _ in 0..3 {
            assert!(!go(right, (0, 0)), "{what}: a swing before the flick");
        }
        let mut swung = false;
        for _ in 0..frames {
            swung |= go(right, step);
        }
        for _ in 0..3 {
            swung |= go(right, (0, 0));
        }
        assert_eq!(swung, want, "{what}");
    }
}
