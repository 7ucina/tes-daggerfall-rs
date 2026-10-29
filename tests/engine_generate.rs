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

/// The scan codes that type "Ysolde" and Enter, a key a frame: the left
/// shift held over the Y, each key let go before the next.
fn typed() -> Vec<Vec<u8>> {
    let mut t = vec![vec![0x2A], vec![0x2A, 0x15], vec![]];
    for k in [0x1Fu8, 0x18, 0x26, 0x20, 0x12] {
        t.extend([vec![k], vec![]]);
    }
    t.push(vec![0x1C]);
    t
}

/// The pointer as XnGine has it when a frame is fed: shown ([147964] bit
/// 0), moved to ([12AC04/06]), and whether its picture (12AD10, 0
/// transparent, the clipped size at 12AF14/16) is on the screen where it
/// was drawn ([12AF1C/20]).
fn pointer(m: &daggerfall::machine::Machine) -> (bool, (u16, u16), bool) {
    use daggerfall::screen::{ROWS, SCREEN};
    let (x, y) = (m.r32(0x12_AF1C), m.r32(0x12_AF20));
    let (w, h) = (m.r16(0x12_AF14) as u32, m.r16(0x12_AF16) as u32);
    let drawn = (0..h).all(|j| {
        (0..w).all(|i| {
            let c = m.r8(0x12_AD10 + j * w + i);
            let at = m.r32(ROWS + 4 * (y + j)).wrapping_add(m.r32(SCREEN)).wrapping_add(x + i);
            c == 0 || m.r8(at) == c
        })
    });
    (m.r16(0x14_7964) & 1 != 0, (m.r16(0x12_AC04), m.r16(0x12_AC06)), drawn)
}

/// Fed (as the game window's window feeds them), generate.c's screens take
/// the name typed into the text field for real (8C566, 8C5C9) and move,
/// hide and show the pointer for real (12B2D3, 12B2EB, 12B3ED): after the
/// first frame, each frame finds the pointer shown, at the last frame's
/// mouse and drawn there.
#[test]
fn fed_screens_type_the_name_and_draw_the_pointer() {
    use daggerfall::engine::Input;
    use std::{cell::RefCell, rc::Rc};
    let Some(img) = common::image() else { return };
    let mut frames: Vec<Input> =
        typed().into_iter().map(|keys| Input { keys, at: Some((10, 10)), ..Input::default() }).collect();
    // the script's frames, each let-go held six frames more: a fed frame
    // is a BIOS tick, and a held arrow steps once six have passed (91817)
    for (b, x, y) in script().into_iter().skip(1) {
        let f = Input { left: b & 1 != 0, at: Some((x as i32, y as i32)), ..Input::default() };
        let n = if b == 0 { 7 } else { 1 };
        frames.extend(std::iter::repeat_n(f, n));
    }
    let frames_len = frames.len();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let (log, mut next, mut before) = (seen.clone(), frames.clone().into_iter(), 0);
    let feed: daggerfall::engine::Feed = Box::new(move |m| {
        // the background's box before the screens: clicked away
        if m.r8(daggerfall::generate::MODE) == 0 && log.borrow().is_empty() {
            before += 1;
            assert!(before < 50, "a box before the screens stays open");
            return Input { left: before % 2 == 1, at: Some((160, 100)), ..Input::default() };
        }
        log.borrow_mut().push(pointer(m));
        // the screens end on the script's last OK; the rest of the start
        // takes a few frames more at most
        assert!(log.borrow().len() < frames_len + 50, "the screens went on past the script");
        next.next().unwrap_or_default()
    });
    let c = Creation { class: 3, answers: None, quiz: None, screens: Some(Vec::new()), intro: None };
    let opts = Options { creation: Some(c), ..Options::default() };
    let e = Engine::new_game_fed(&img, &opts, feed).unwrap_or_else(|x| panic!("{x}"));
    let p = e.m.r32(daggerfall::enter::PLAYER);
    let name: Vec<u8> = (0..7).map(|i| e.m.r8(p + i)).collect();
    assert_eq!(&name, b"Ysolde\0", "the name typed");
    assert_eq!(e.m.r8(daggerfall::generate::MODE), 0, "the screens closed");
    assert_eq!(e.m.r8(p + 0x80), 1, "the next face");
    assert_eq!(e.m.r8(p + 0x82), 2, "the third reflex");
    assert_eq!(e.m.r16(daggerfall::generate::POINTS), 0, "every attribute point spent");
    // the last OK's click ends the screens: its let-go's frames go unread
    let seen = seen.borrow();
    assert!(seen.len() + 7 >= frames.len(), "{} frames of {}", seen.len(), frames.len());
    for (i, &(shown, at, drawn)) in seen.iter().enumerate().take(frames.len()).skip(1) {
        let (x, y) = frames[i - 1].at.unwrap();
        assert_eq!((shown, at, drawn), (true, (x as u16, y as u16), true), "frame {i}");
    }
}

/// generate.c's screens entered with the pointer shown, as intro.c's
/// class screens leave it: the name's field hides it (12B2EB) before its
/// first frame - the screen under it put back - and each frame after
/// shows it at the mouse again. The feed ends the screens once it runs
/// out.
#[test]
fn the_name_field_hides_a_shown_pointer() {
    use daggerfall::engine::Input;
    use std::{cell::RefCell, panic, rc::Rc};
    let Some(img) = common::image() else { return };
    let mut e = Engine::new_game(&img, &Options::default()).unwrap_or_else(|x| panic!("{x}"));
    let mut frames: Vec<Input> =
        typed().into_iter().map(|keys| Input { keys, at: Some((10, 10)), ..Input::default() }).collect();
    frames.extend([(100, 100), (40, 150)].map(|at| Input { at: Some(at), ..Input::default() }));
    let seen = Rc::new(RefCell::new(Vec::new()));
    let (log, mut next) = (seen.clone(), frames.clone().into_iter());
    e.h.feed = Some(Box::new(move |m| {
        log.borrow_mut().push(pointer(m));
        next.next().unwrap_or_else(|| panic::panic_any("fed out"))
    }));
    e.m.w16(0x12_AC04, 160);
    e.m.w16(0x12_AC06, 100);
    daggerfall::xninit::show_pointer(&mut e.m).expect("the pointer shown");
    assert_eq!(pointer(&e.m), (true, (160, 100), true));
    let ran = panic::catch_unwind(panic::AssertUnwindSafe(|| {
        daggerfall::enginequiz::generate(&mut e.m, &mut e.h, &[], "")
    }));
    assert_eq!(ran.err().and_then(|p| p.downcast_ref::<&str>().copied()), Some("fed out"));
    let p = e.m.r32(daggerfall::enter::PLAYER);
    let name: Vec<u8> = (0..7).map(|i| e.m.r8(p + i)).collect();
    assert_eq!(&name, b"Ysolde\0", "the name typed");
    let seen = seen.borrow();
    assert_eq!(seen.len(), frames.len() + 1);
    assert!(!seen[0].0, "the name's field hid the pointer before its first frame");
    for (i, &(shown, at, drawn)) in seen.iter().enumerate().skip(1) {
        let (x, y) = frames[i - 1].at.unwrap();
        assert_eq!((shown, at, drawn), (true, (x as u16, y as u16), true), "frame {i}");
    }
}
