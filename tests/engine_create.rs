//! The Engine's scripted character creation (engine::Creation): the
//! standard class's CLASSnn.CFG becomes the class record and the
//! attributes, the questionnaire (245EF) writes BIO.DAT, the game starts
//! as before; the same script gives the same game, different answers a
//! different one.
mod common;

use daggerfall::engine::{Creation, Engine, Options};

fn start(img: &daggerfall::exe::Image, class: u8, answers: Option<Vec<u16>>) -> Engine {
    let opts = Options { creation: Some(Creation { class, answers, quiz: None, screens: None, intro: None }), ..Options::default() };
    Engine::new_game(img, &opts).unwrap_or_else(|e| panic!("class {class}: {e}"))
}

#[test]
fn creation() {
    let Some(img) = common::image() else { return };
    let root = img.path.as_deref().and_then(daggerfall::dos::root_for).unwrap();
    for class in [0u8, 5, 9, 17] {
        let e = start(&img, class, None);
        let file = std::fs::read(root.join(format!("DAGGER/ARENA2/CLASS{class:02}.CFG"))).expect("class file");
        let rec = e.m.r32(daggerfall::newgame::CLASS);
        let got: Vec<u8> = (0..file.len() as u32).map(|i| e.m.r8(rec + i)).collect();
        assert_eq!(got, file, "class {class}: the class record is CLASS{class:02}.CFG");
        let p = e.m.r32(daggerfall::enter::PLAYER);
        for i in 0..8 {
            assert_eq!(e.m.r16(p + 0x20 + 2 * i), e.m.r16(rec + 0x3A + 2 * i), "class {class} attribute {i}");
        }
        assert!(e.m.dos.written_files().iter().any(|(k, _)| k.ends_with("BIO.DAT")), "class {class}: BIO.DAT");
        assert!(e.h.errors.is_empty(), "class {class}: {:?}", e.h.errors);
        let s = e.state();
        assert_eq!((s.region, s.area), (17, 3), "class {class}: the start is unchanged");
        assert!(s.health > 0 && s.health == s.health_max);
    }
    // scripted answers: deterministic, and they matter
    let a = start(&img, 3, Some(vec![0; 12]));
    let b = start(&img, 3, Some(vec![0; 12]));
    assert_eq!(a.digest(), b.digest(), "the same script, the same game");
    let c = start(&img, 3, Some(vec![2; 12]));
    assert_ne!(a.digest(), c.digest(), "other answers, another game");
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

/// Fed (as dagger-view's window feeds them), custom.c's screens (52DC3)
/// take the class's name typed into the text field for real (8C566,
/// 8C5C9: the name button 53B22 clicked, "Mage" and Enter typed a key a
/// frame) and move, hide and show the pointer for real (12B2D3, 12B2EB,
/// 12B3ED): each frame after the first finds the pointer shown, at the
/// last mouse fed and drawn there. The screens wait for ever; the feed
/// ends them once it runs out.
#[test]
fn fed_custom_class_types_the_name_and_draws_the_pointer() {
    use daggerfall::customclass::{CLASS, MAIN_BUTTONS};
    use daggerfall::engine::Input;
    use std::{cell::RefCell, panic, rc::Rc};
    let Some(img) = common::image() else { return };
    let mut e = Engine::new_game(&img, &Options::default()).unwrap_or_else(|x| panic!("{x}"));
    // the main page's name button (its handler 53B22), clicked at its middle
    let b = (0..0x1C).map(|i| MAIN_BUTTONS + 0xC * i).find(|&b| e.m.r32(b + 8) == 0x5_3B22).expect("the name button");
    let mid = |a: u32, c: u32| (e.m.r16(a) as i16 as i32 + e.m.r16(c) as i16 as i32) / 2;
    let name_at = (mid(b, b + 4), mid(b + 2, b + 6));
    let mut frames = vec![
        Input { at: Some((150, 100)), ..Input::default() },
        Input { at: Some((160, 110)), ..Input::default() },
        Input { left: true, at: Some(name_at), ..Input::default() },
    ];
    let mut typed = vec![vec![0x2A], vec![0x2A, 0x32], vec![]];
    for k in [0x1Eu8, 0x22, 0x12] {
        typed.extend([vec![k], vec![]]);
    }
    typed.push(vec![0x1C]);
    frames.extend(typed.into_iter().map(|keys| Input { keys, at: Some(name_at), ..Input::default() }));
    frames.extend([(200, 150), (100, 60), (20, 20)].map(|at| Input { at: Some(at), ..Input::default() }));
    // the help button (53DA9): its pop-up menu's loop (53DA9's choose)
    // moves the pointer each frame itself
    let b = (0..0x1C).map(|i| MAIN_BUTTONS + 0xC * i).find(|&b| e.m.r32(b + 8) == 0x5_3DA9).expect("the help button");
    let help_at = (mid(b, b + 4), mid(b + 2, b + 6));
    frames.push(Input { left: true, at: Some(help_at), ..Input::default() });
    frames.extend([(150, 20), (5, 190), (300, 100)].map(|at| Input { at: Some(at), ..Input::default() }));
    let seen = Rc::new(RefCell::new(Vec::new()));
    let (log, mut next) = (seen.clone(), frames.clone().into_iter());
    e.h.feed = Some(Box::new(move |m| {
        log.borrow_mut().push(pointer(m));
        next.next().unwrap_or_else(|| panic::panic_any("fed out"))
    }));
    let ran = panic::catch_unwind(panic::AssertUnwindSafe(|| {
        daggerfall::enginequiz::custom_class(&mut e.m, &mut e.h, &[], "")
    }));
    assert_eq!(ran.err().and_then(|p| p.downcast_ref::<&str>().copied()), Some("fed out"));
    let class = e.m.r32(CLASS);
    let name: Vec<u8> = (0..5).map(|i| e.m.r8(class + 0x1C + i)).collect();
    assert_eq!(&name, b"Mage\0", "the class's name typed");
    let seen = seen.borrow();
    assert_eq!(seen.len(), frames.len() + 1);
    for (i, &(shown, at, drawn)) in seen.iter().enumerate().skip(1) {
        let (x, y) = frames[i - 1].at.unwrap();
        assert_eq!((shown, at, drawn), (true, (x as u16, y as u16), true), "frame {i}");
    }
}
