//! fin2-e: XnGine's mouse sensitivities read CE8A0 in the Engine - run
//! (xninit::mouse_get), not answered by default, with `Defaults`' int 33h
//! 1Bh giving back the speeds CE88D (a stand-in) last set, as the mouse
//! driver does. init.c sets them from BETAPLYR.DAT times 6; the details
//! screen 43F9C reads them back and divides by 6, so its sliders keep the
//! file's values (by default they were left and divided again).
mod common;

use daggerfall::engine::{Defaults, Engine, Input, Options};
use daggerfall::optscreens::CTRL;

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

fn defaults_of(e: &Engine, a: u32) -> u64 {
    e.defaulted().get(&a).copied().unwrap_or(0)
}

/// A read stores BX's byte at the first address and CX's at the second:
/// the speeds the last CE88D set, or the driver's 32h each before any.
#[test]
fn the_read_gives_back_the_speeds_set() {
    let Some(mut e) = new_game() else { return };
    let (a, b) = (CTRL + 2, CTRL + 3);
    e.m.w8(a, 0);
    e.m.w8(b, 0);
    answer(&mut e, 0xC_E88D, &[0x48, 0x1E]);
    answer(&mut e, 0xC_E8A0, &[a, b]);
    assert_eq!((e.m.r8(a), e.m.r8(b)), (0x48, 0x1E), "BX's byte to the first, CX's to the second");
    assert_eq!(defaults_of(&e, 0xC_E8A0), 0, "CE8A0 runs for real");
    assert!(defaults_of(&e, 0xC_E88D) > 0, "CE88D stays a stand-in");
    // a driver nothing has set yet
    let mut h = Defaults::default();
    h.answer(&mut e.m, 0xC_E8A0, &[a, b]);
    assert_eq!((e.m.r8(a), e.m.r8(b)), (0x32, 0x32), "the driver's power-on speeds");
}

/// The details screen under a feed: its sliders keep BETAPLYR.DAT's
/// sensitivities (init.c's CE88D set them times 6, 43F9C reads them back
/// and divides by 6).
#[test]
fn the_details_screen_keeps_the_files_sensitivities() {
    let Some(mut e) = new_game() else { return };
    let (x, y) = (e.m.r8(CTRL + 2), e.m.r8(CTRL + 3));
    assert!(x > 0 && y > 0, "BETAPLYR.DAT's sensitivities: {x} {y}");
    e.h.feed = Some(Box::new(|_| Input::default()));
    e.h.stop_at = Some(0x8_059B);
    answer(&mut e, 0x4_3F9C, &[]);
    assert_eq!((e.m.r8(CTRL + 2), e.m.r8(CTRL + 3)), (x, y), "the sliders keep the file's values");
    assert_eq!(defaults_of(&e, 0xC_E8A0), 0, "CE8A0 runs for real");
}
