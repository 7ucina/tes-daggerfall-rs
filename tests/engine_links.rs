//! The Engine's links between ported routines (enginelinks.rs), found by
//! playing: each was ported and tested alone, yet reached by its address
//! it was answered 0 by default, so a button or a service did nothing.
mod common;

use std::cell::Cell;
use std::rc::Rc;

use daggerfall::engine::{Defaults, Engine, Input, Options};
use daggerfall::machine::Machine;

const MODE: u32 = 0x19_6274;
const SHOWN: u32 = 0x19_6272;
const PLAYER: u32 = 0x19_5BE0;
const CLOCK: u32 = 0x19_5BF4;
const TWICE: u32 = 0x12_AC02;

fn game() -> Option<Engine> {
    let img = common::image()?;
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    e.h.feed_view = true;
    e.h.mouse_at_read = true;
    Some(e)
}

/// The routine at `addr` run as the game's own code reaches it.
fn call(e: &mut Engine, addr: u32, args: &[u32]) -> u32 {
    let mut h: Defaults = std::mem::take(&mut e.h);
    let r = h.answer(&mut e.m, addr, args);
    e.h = h;
    r
}

/// Input for a modal loop's frames, by the frame's number (from 1).
fn feed(e: &mut Engine, f: impl Fn(u32, &Machine) -> Input + 'static) -> Rc<Cell<u32>> {
    let n = Rc::new(Cell::new(0));
    let k = n.clone();
    e.h.feed = Some(Box::new(move |m| {
        k.set(k.get() + 1);
        assert!(k.get() < 3000, "a loop waits for ever");
        f(k.get(), m)
    }));
    n
}

/// Every box answered: Enter, N and Escape by turns, let go between.
fn answer_all(e: &mut Engine) {
    feed(e, |n, _| {
        let k = [0x1C, 0x31, 1][(n / 4 % 3) as usize];
        Input { keys: if n % 4 == 0 { vec![k] } else { vec![] }, ..Input::default() }
    });
}

fn turns(e: &mut Engine, n: usize, i: &Input) {
    for _ in 0..n {
        assert!(e.turn(i).is_some(), "the game stopped: {:?}", e.h.errors);
    }
}

fn click(e: &mut Engine, x: i32, y: i32) {
    turns(e, 2, &Input { at: Some((x, y)), left: true, ..Input::default() });
    turns(e, 3, &Input { at: Some((x, y)), ..Input::default() });
}

/// The handlers the screens' button tables name which go by address: the
/// bank's (186E24), the book reader's (185BE4), the logbook's way back,
/// the spell settings' Exit; and the library's pick (74ABA), stored in
/// [195AE4].
#[test]
fn buttons_answered() {
    let Some(mut e) = game() else { return };
    answer_all(&mut e);
    assert_eq!(call(&mut e, 0x6_B376, &[1]), 1, "the bank open");
    let bank: Vec<u32> = (0..0x13).map(|i| e.m.r32(0x18_6E24 + 12 * i + 8)).collect();
    let others = [0x5_A337, 0x5_A375, 0x6_B0ED, 0x3_90AD, 0x7_4ABA];
    for a in bank.into_iter().filter(|a| *a != 0x6_B510).chain(others) {
        let was = e.h.answered.get(&a).copied();
        call(&mut e, a, &[0]);
        assert_eq!(e.h.answered.get(&a).copied(), was, "{a:X} answered by default");
    }
}

/// The bank opened as its menu does (769ED runs [1A4C98] with 1), then 500
/// typed at Deposit.
#[test]
fn bank_deposit() {
    let Some(mut e) = game() else { return };
    let p = e.m.r32(PLAYER);
    e.m.w32(p + 0x85, 800);
    e.m.w32(0x1A_4C98, 0x6_B376);
    call(&mut e, 0x7_69ED, &[]);
    assert_eq!(e.m.r8(MODE), 0xF, "the bank up");
    let account = e.m.r32(0x1A_41EC);
    let had = e.m.r32(account);
    // 5, 0, 0 (scan codes 6, 0Bh, 0Bh) and Enter, let go between
    feed(&mut e, |n, _| {
        let k = [6, 0xB, 0xB, 0x1C].get((n / 4) as usize).copied();
        Input { keys: if n % 4 == 1 { k.into_iter().collect() } else { vec![] }, ..Input::default() }
    });
    click(&mut e, 190, 67);
    assert_eq!((e.m.r32(p + 0x85), e.m.r32(account) - had), (300, 500));
}

/// 38911's help box over the spell settings: kind 4, which takes no input
/// and leaves the screen's mode as it was once closed ([1940D5] bit 20h).
/// (Put up as kind 1, it stole the first click and left the mode wrong:
/// no button worked after, and Exit stopped the game.)
#[test]
fn spell_settings_box() {
    let Some(mut e) = game() else { return };
    e.m.w8(MODE, 2);
    e.m.w8(SHOWN, 1);
    call(&mut e, 0x3_F181, &[0x5DC]);
    assert_eq!((e.m.r8(0x19_6270), e.m.r8(MODE)), (4, 8));
    e.m.w8(MODE, 2);
    call(&mut e, 0x3_90AD, &[]);
    call(&mut e, 0x3_F358, &[]);
    assert_eq!(e.m.r8(0x19_6270), 0, "closed");
}

/// 12B196's double-click: a second press within 8 BIOS ticks and 4 pixels
/// sets [12AC02] bit 0; a far one doesn't.
#[test]
fn double_click() {
    let Some(mut e) = game() else { return };
    let mut press = |x: i32, y: i32| {
        turns(&mut e, 1, &Input { at: Some((x, y)), ..Input::default() });
        turns(&mut e, 1, &Input { at: Some((x, y)), left: true, ..Input::default() });
        e.m.r8(TWICE) & 1
    };
    assert_eq!([press(100, 60), press(101, 61), press(200, 60)], [0, 1, 0]);
}

/// The days in prison (217E7) shown one by one, inside the one turn the
/// court's step takes, and the clock moved by them.
#[test]
fn prison_days_shown() {
    let Some(mut e) = game() else { return };
    let days = Rc::new(Cell::new(0));
    let d = days.clone();
    // the plea's box: a click on Guilty
    feed(&mut e, move |n, m| {
        if m.r8(0x19_6294) == 1 {
            d.set(d.get() + 1);
        }
        Input { at: Some((128, 172)), left: matches!(n % 8, 3 | 4), ..Input::default() }
    });
    assert_eq!(call(&mut e, 0x2_0C87, &[2]), 1, "the court sits");
    let clock = e.m.r32(CLOCK);
    e.m.w16(0x19_0DC8, 5);
    e.m.w8(0x19_0D18, 3);
    e.m.w8(MODE, 0x15);
    turns(&mut e, 1, &Input::default());
    assert_eq!(days.get(), 5);
    assert!(e.m.r32(CLOCK) - clock >= 5 * 0x5A0);
}

/// The routines enginelinks.rs answers aren't answered by default: a
/// sample over its groups, those safe to run on nothing.
#[test]
fn links_answered() {
    let Some(mut e) = game() else { return };
    answer_all(&mut e);
    let p = e.m.r32(0x19_5AA0);
    for (a, args) in [
        (0x5_B772, vec![p, 0, 0]),
        (0x6_7270, vec![]),
        (0x2_001F, vec![]),
        (0x7_653C, vec![0, p]),
        (0x9_26AD, vec![1]),
    ] {
        let was = e.h.answered.get(&a).copied();
        call(&mut e, a, &args);
        assert_eq!(e.h.answered.get(&a).copied(), was, "{a:X} answered by default");
    }
}
