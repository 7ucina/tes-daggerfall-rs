//! Routines the Engine answers with their ports when the game reaches
//! them by address (src/engine.rs `Defaults::answer`): minutes passing
//! 4AB2F (time.rs), the chosen item used 94FA8 (invuse.rs), and the
//! spellmaker's spin on its closing key 37740 (the key let go).
mod common;

use daggerfall::engine::{Engine, Input, Options};

fn new_game() -> Option<Engine> {
    let img = common::image()?;
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    e.turn(&Input::default()).expect("a turn in the world");
    Some(e)
}

fn answer(e: &mut Engine, addr: u32, args: &[u32]) -> u32 {
    let mut h = std::mem::take(&mut e.h);
    let r = h.answer(&mut e.m, addr, args);
    e.h = h;
    r
}

/// 4AB2F(minutes): the game's clock (minutes) moves on by them.
#[test]
fn minutes_pass() {
    let Some(mut e) = new_game() else { return };
    let before = e.m.r32(daggerfall::calendar::CLOCK);
    answer(&mut e, 0x4_AB2F, &[90]);
    assert_eq!(e.m.r32(daggerfall::calendar::CLOCK), before + 90);
    assert_eq!(e.defaulted().get(&0x4_AB2F), None, "4AB2F runs for real");
}

/// 94FA8: the chosen item ([1AA55C]) used: it is marked used (+47h+2Bh
/// bit 1) before anything else is tried.
#[test]
fn the_chosen_item_is_used() {
    let Some(mut e) = new_game() else { return };
    let player = e.m.r32(0x19_5AA0);
    let item = daggerfall::object::create_child(&mut e.m, player, 0, 0x70).expect("an item");
    e.m.w8(item, 2);
    e.m.w32(daggerfall::invuse::SELECTED, item);
    answer(&mut e, 0x9_4FA8, &[]);
    assert_eq!(e.m.r8(item + 0x47 + 0x2B) & 2, 2, "the item is marked used");
    assert_eq!(e.defaulted().get(&0x9_4FA8), None, "94FA8 runs for real");
}

/// 37740: the spellmaker spins there until its closing key is up; with no
/// feed the Engine lets it go at once.
#[test]
fn the_spellmakers_key_is_let_go() {
    let Some(mut e) = new_game() else { return };
    e.m.w8(daggerfall::input::KEYS + 1, 1);
    answer(&mut e, 0x3_7740, &[]);
    assert_eq!(e.m.r8(daggerfall::input::KEYS + 1), 0);
}

/// The frame's screens that draw with the Engine's own drawing and take
/// its input (`FrameHooks::screen` true): the spellbook, options, the item
/// maker, the magic-item list, click.c's three and their pick popup, the
/// conversation; the spellmaker draws through the frame's adapter.
#[test]
fn the_engine_runs_the_frames_screens_itself() {
    use daggerfall::frame::FrameHooks;
    let Some(mut e) = new_game() else { return };
    for a in [0x4_193C, 0x4_33DA, 0x5_6004, 0x5_D876, 0x7_5968, 0x7_5BF2, 0x7_6826, 0x7_5101, 0x1_4EA8] {
        assert!(e.h.screen(&mut e.m, a), "{a:X}");
    }
    assert!(!e.h.screen(&mut e.m, 0x3_7014));
}
