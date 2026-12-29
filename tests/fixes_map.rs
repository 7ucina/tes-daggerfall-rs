//! Round play test 2026-12-28: IndoorMapModels on the case the original
//! gets wrong. Inside a building the map's walk (83EDF) meets the town's
//! buildings (kind 2Bh) and takes their numbers for models of their own;
//! near some of them that is a model the archive hasn't, and the game ends
//! with "Code: ... not found in arch3d.bsa" (seen so in FALL.EXE).
mod common;

use daggerfall::engine::{Engine, Input, Options};
use daggerfall::exe::Image;
use daggerfall::{fixes, keep, object};

const AREA: u32 = 0x17_89FA;

/// The palace of the town `TOWN` of the Daggerfall region, gone into and
/// its map opened (M), Escape some frames later: did the game go on, and
/// the errors.
fn open_map(img: &Image, town: u32, on: bool) -> Option<(bool, Vec<String>)> {
    let fixes = if on { 1 << fixes::INDOOR_MAP_MODELS.bit } else { 0 };
    let start = Options { region: Some(17), location: Some(town), dungeon: Some(false), clock: Some(763_926), fixes, ..Options::default() };
    let mut e = Engine::new_game(img, &start).ok()?;
    e.turn(&Input::default())?;
    let block = e.m.r32(object::WORLD_BLOCK);
    let (n, at) = (e.m.r16(block + 0x29) as u32, e.m.r32(block + 0x2B));
    let palace = (0..n).map(|k| at + 0x1A * k).find(|r| e.m.r8(r + 0x18) == 0x10)?;
    let mut h = std::mem::take(&mut e.h);
    let went = e.m.guard(|m| keep::front_door(m, &mut h, palace)).flatten();
    e.h = h;
    went?;
    e.turn(&Input::default())?;
    if e.m.r8(AREA) != 2 {
        return None;
    }
    e.h.errors.clear();
    e.h.feed_view = true;
    e.h.mouse_at_read = true;
    let mut n = 0;
    e.h.feed = Some(Box::new(move |_| {
        n += 1;
        Input { keys: if n % 8 == 0 { vec![1] } else { vec![] }, ..Input::default() }
    }));
    let on = e.turn(&Input { keys: vec![0x32], ..Input::default() }).is_some();
    Some((on, e.h.errors.clone()))
}

#[test]
fn indoor_map_models_both_sides() {
    let Some(img) = common::image() else { return };
    let (went_on, errors) = open_map(&img, 1231, false).expect("inside the palace");
    assert!(!went_on, "the original ends here");
    assert!(errors[0].contains("not found in arch3d.bsa"), "{errors:?}");
    let (went_on, errors) = open_map(&img, 1231, true).expect("inside the palace");
    assert!(went_on && errors.is_empty(), "{errors:?}");
}

/// The title's Load Saved Game, left by Escape (the byte Cancel sets 0, as
/// after a death) or by loading the slot chosen, an empty one. Does it go
/// back to the title - where Exit is then pressed - or on into a game?
fn leave_load_screen(img: &Image, on: bool, escape: bool) -> bool {
    let fixes = if on { 1 << fixes::LOAD_SCREEN_BACK.bit } else { 0 };
    let mut e = Engine::new_game(img, &Options { fixes, ..Options::default() }).expect("new game");
    let mut n = 0;
    e.h.feed = Some(Box::new(move |_| {
        n += 1;
        assert!(n < 400, "a menu waits for ever");
        match n {
            20..=22 => Input { at: Some((145, 52)), left: true, ..Input::default() },
            40 if escape => Input { at: Some((145, 100)), keys: vec![1], ..Input::default() },
            40..=41 if !escape => Input { at: Some((160, 11)), left: true, ..Input::default() },
            80..=82 => Input { at: Some((145, 152)), left: true, ..Input::default() },
            _ => Input { at: Some((145, 100)), ..Input::default() },
        }
    }));
    e.m.w8(daggerfall::intro::LOAD_BACK, 0);
    let mut h = std::mem::take(&mut e.h);
    let _ = e.m.guard(|m| daggerfall::intro::new_game(m, &mut daggerfall::enginequiz::Restart(&mut h)));
    e.m.exit_code == Some(0)
}

#[test]
fn load_screen_back_both_sides() {
    let Some(img) = common::image() else { return };
    for escape in [true, false] {
        assert!(!leave_load_screen(&img, false, escape), "the original goes on into a game (escape {escape})");
        assert!(leave_load_screen(&img, true, escape), "back at the title, Exit ends it (escape {escape})");
    }
}
