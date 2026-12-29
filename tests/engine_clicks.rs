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
    // the button let go (else a second click on load at once, of slot 0
    // where the install has one), then the cancel button: back with
    // nothing loaded
    e.turn(&Input::default()).expect("a turn");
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

/// At the title menu no frame has run, so the frame's step [195AB0] is 0
/// (as read in the original's RAM): the walk (81425) each box of a
/// character's making ends with leaves the player where they are, not
/// falling, however many boxes there are.
#[test]
fn making_a_character_is_no_fall() {
    let Some(img) = common::image() else { return };
    let mut t = Engine::new_game(&img, &Options { title: true, ..Options::default() }).expect("title start");
    assert_eq!(t.m.r32(0x19_5AB0), 0, "the frame's step");
    assert_eq!((t.m.r8(0x19_6272), t.m.r8(0x19_6277)), (0, 0), "no screen up, not on the ground");
    for _ in 0..40 {
        t.h.answer(&mut t.m, 0x8_1425, &[]);
    }
    assert_eq!(t.m.r32(0x19_5AB8), 0, "the fall's speed");
}

/// The mouse goes no farther than the original's driver lets it (310, 194):
/// a click in the view at the window's right edge picks a point still on
/// the screen, and the turn runs to its end.
#[test]
fn a_click_at_the_edge_stays_on_the_screen() {
    let Some(mut e) = new_game() else { return };
    for (at, want) in [((319, 70), (310, 70)), ((314, 199), (310, 194)), ((-3, -1), (0, 0)), ((200, 70), (200, 70))] {
        for right in [true, true, false] {
            e.turn(&Input { right, at: Some(at), ..Input::default() }).expect("a turn");
            assert!(!e.m.bounded(), "the turn cut short, clicked at {at:?}");
        }
        assert_eq!((e.m.r16(0x12_AC04), e.m.r16(0x12_AC06)), want, "the cursor for {at:?}");
    }
}

/// The transport box (98651) shows its frames with CDD81(0), which wipes
/// the screen after each: behind the box all is black from its second
/// frame on, and the moving cursor leaves no arrows (as in the original).
#[test]
fn the_transport_box_leaves_no_arrows() {
    use std::{cell::RefCell, rc::Rc};
    let Some(img) = common::image() else { return };
    let opts = Options { region: Some(0x11), location: Some(0x1F), dungeon: Some(false), ..Options::default() };
    let mut e = Engine::new_game(&img, &opts).expect("a new game");
    for _ in 0..3 {
        e.turn(&Input::default()).expect("a turn");
    }
    let spots = [(60, 40), (260, 40), (40, 100), (280, 150)];
    let seen = Rc::new(RefCell::new(Vec::new()));
    let kept = seen.clone();
    e.h.feed = Some(Box::new(move |m| {
        // what is drawn outside the box (95, 46)-(225, 107)
        let screen = m.r32(daggerfall::screen::SCREEN);
        let outside = |i: &u32| !((90..230).contains(&(i % 320)) && (40..112).contains(&(i / 320)));
        kept.borrow_mut().push((0..64000).filter(outside).filter(|i| m.r8(screen + i) != 0).count());
        let n = kept.borrow().len();
        // then its Exit
        match spots.get(n - 1) {
            Some(&at) => Input { at: Some(at), ..Input::default() },
            None => Input { at: Some((160, 96)), left: n % 4 < 2, ..Input::default() },
        }
    }));
    e.turn(&Input { keys: vec![0x14], ..Input::default() }).expect("the box closed");
    let seen = seen.borrow();
    assert!(seen.len() > spots.len(), "the box's frames: {seen:?}");
    assert!(seen[0] > 10_000, "the first frame over the view: {seen:?}");
    assert!(seen[1..=spots.len()].iter().all(|&n| n > 0 && n <= 100), "one arrow on black: {seen:?}");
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
