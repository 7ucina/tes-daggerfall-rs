//! The Engine opens the ported screens itself: action 24h's key opens
//! the character sheet (charsheet::open, its pictures loaded from
//! ARENA2), the game's frame draws it for real (charsheet::frame onto
//! XnGine's screen) and Escape (the key byte [142309] is
//! the scan table's entry 1) closes it; action 18h does the same for
//! the logbook.
mod common;

use daggerfall::engine::{Engine, Input, Options};

const MODE: u32 = 0x19_6274;
const SCREEN: u32 = 0x14_3550;

fn screen(e: &Engine) -> Vec<u8> {
    let at = e.m.r32(SCREEN) as usize;
    e.m.mem[at..at + 64000].to_vec()
}

/// Open the screen bound to `action`; its mode, the screen drawn, then
/// close it with another key.
fn open_and_close(e: &mut Engine, action: u32, mode: u8, close_key: u8) -> Vec<u8> {
    e.turn(&Input::default()).expect("a turn in the world");
    assert_eq!(e.m.r8(MODE), 0, "in the world");
    let press = e.input_for(&[action]);
    assert!(!press.keys.is_empty(), "action {action:x} is bound to a key");
    e.turn(&press).expect("the turn the key opens it");
    assert_eq!(e.m.r8(MODE), mode, "action {action:x} opens its screen");
    e.turn(&Input::default()).expect("a turn with the screen up");
    let shown = screen(e);
    e.turn(&Input { keys: vec![close_key], ..Input::default() }).expect("a key");
    e.turn(&Input::default()).expect("a turn after");
    assert_eq!(e.m.r8(MODE), 0, "Escape closes it");
    shown
}

#[test]
fn the_sheet_and_the_logbook_open_draw_and_close() {
    let Some(img) = common::image() else { return };
    let root = img.path.as_deref().and_then(daggerfall::dos::root_for).unwrap();
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    let shown = open_and_close(&mut e, 0x24, 3, 0x01);
    // INFO00I0.IMG shaded onto the screen (CB552): its bytes above 0Fh
    // drawn as they are, the texts over them; left of the doll's panel
    // (x 176 on: the doll 58E15 is still a default)
    let info = std::fs::read(root.join("DAGGER/ARENA2/INFO00I0.IMG")).expect("INFO00I0.IMG");
    let left = |i: &usize| i % 320 < 176;
    let same = (0..64000).filter(left).filter(|&i| info[i] > 0xF && info[i] == shown[i]).count();
    let drawn = (0..64000).filter(left).filter(|&i| info[i] > 0xF).count();
    assert!(same * 10 > drawn * 9, "the sheet's background is on the screen ({same} of {drawn})");
    let shown = open_and_close(&mut e, 0x18, 0xE, 0x01);
    // LGBK00I0.IMG copied whole (A1023) under the entries
    let back = std::fs::read(root.join("DAGGER/ARENA2/LGBK00I0.IMG")).expect("LGBK00I0.IMG");
    let same = back.iter().zip(&shown).filter(|(a, b)| a == b).count();
    assert!(same * 10 > 64000 * 9, "the logbook's background is on the screen ({same} of 64000)");
    let d = e.defaulted();
    assert_eq!(d.get(&0x3_B1F3), None, "the sheet is opened by the port");
    assert_eq!(d.get(&0x6_A683), None, "the logbook is opened by the port");
}

/// Fed, the sheet's and the logbook's close wait on Escape's release
/// (3B436, 6A852): the hook presents frames until the front end lets it
/// go, as the other screens' waits do, so a held Escape doesn't reach the
/// world after the screen.
#[test]
fn a_held_escape_is_let_go_under_a_feed() {
    let Some(img) = common::image() else { return };
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    for (action, mode) in [(0x24u32, 3u8), (0x18, 0xE)] {
        e.turn(&Input::default()).expect("a turn in the world");
        let press = e.input_for(&[action]);
        e.turn(&press).expect("the turn the key opens it");
        assert_eq!(e.m.r8(MODE), mode, "action {action:x} opens its screen");
        e.turn(&Input::default()).expect("a turn with the screen up");
        let asked = std::rc::Rc::new(std::cell::Cell::new(0u32));
        let a = asked.clone();
        e.h.feed = Some(Box::new(move |_| {
            a.set(a.get() + 1);
            let keys = if a.get() < 3 { vec![0x01] } else { vec![] };
            Input { keys, ..Input::default() }
        }));
        e.turn(&Input { keys: vec![0x01], ..Input::default() }).expect("Escape");
        e.h.feed = None;
        assert_eq!(asked.get(), 3, "action {action:x}: frames fed until Escape is let go");
        assert_eq!(e.m.r8(0x14_2309), 0, "Escape let go");
        e.turn(&Input::default()).expect("a turn after");
        assert_eq!(e.m.r8(MODE), 0, "Escape closes it");
    }
}
