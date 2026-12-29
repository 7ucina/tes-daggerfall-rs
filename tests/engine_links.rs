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
        (0x6_328F, vec![0, 0, 0x100, 0]),
    ] {
        let was = e.h.answered.get(&a).copied();
        call(&mut e, a, &args);
        assert_eq!(e.h.answered.get(&a).copied(), was, "{a:X} answered by default");
    }
}

/// The history page with the mouse let go: it goes on taking input (it
/// took a frame only while a button was held, and froze), and its Exit
/// closes it.
#[test]
fn history_page_closes() {
    let Some(mut e) = game() else { return };
    let b = 0x17_A002 + 2 * 0xC;
    let mid = |e: &Engine, k: u32| (e.m.r16(b + k) as i32 + e.m.r16(b + k + 4) as i32) / 2;
    let exit = (mid(&e, 0), mid(&e, 2));
    let frames = feed(&mut e, move |n, _| Input { at: Some(exit), left: (40..43).contains(&n), ..Input::default() });
    call(&mut e, 0x2_55B7, &[]);
    assert!((40..46).contains(&frames.get()), "closed at frame {}", frames.get());
}

/// A map's note with an arrow held: the cursor goes to the end that way
/// and the field takes the next input (it read the held key for ever).
#[test]
fn note_arrow_held() {
    let Some(mut e) = game() else { return };
    const TEXT: u32 = 0x19_03A4;
    e.m.w8(TEXT, 0);
    feed(&mut e, |n, _| {
        let k = match n {
            4 => 0x1E,
            8 => 0x30,
            12..=20 => 0x4B,
            24 => 0x2E,
            28 => 0x1C,
            _ => 0,
        };
        Input { keys: if k != 0 { vec![k] } else { vec![] }, ..Input::default() }
    });
    call(&mut e, 0x8_C2D7, &[TEXT, 20, 20, 100, 8, 20]);
    let text: Vec<u8> = (0..4).map(|i| e.m.r8(TEXT + i)).collect();
    assert_eq!(text, b"cab\0");
}

/// Escape and a click on a skill in one frame: the sheet closes, its
/// picture freed, and the skill's list must not end the game.
#[test]
fn sheet_closed_and_clicked() {
    let Some(mut e) = game() else { return };
    e.m.w8(SHOWN, 1);
    call(&mut e, 0x3_B1F3, &[1]);
    turns(&mut e, 3, &Input::default());
    assert_ne!(e.m.r32(0x19_5BE8), 0x9797_9797, "the sheet is open");
    let b = (0..0x17).map(|i| 0x17_B506 + i * 0xC).find(|&b| e.m.r32(b + 8) == 0x3_BD44).expect("the primary skills' button");
    let at = ((e.m.r16(b) as i32 + e.m.r16(b + 4) as i32) / 2, (e.m.r16(b + 2) as i32 + e.m.r16(b + 6) as i32) / 2);
    // the mouse is read after the frame, the keys before it: Escape a turn
    // later meets the click
    turns(&mut e, 1, &Input { at: Some(at), left: true, ..Input::default() });
    turns(&mut e, 1, &Input { at: Some(at), left: true, keys: vec![1], ..Input::default() });
    assert_eq!(e.m.r32(0x19_5BE8), 0x9797_9797, "the sheet closed");
    turns(&mut e, 3, &Input::default());
}

/// A screen that keeps its own loop is one run however long it stays
/// open: the endless-loop limits start over with each frame shown.
#[test]
fn long_screen_is_no_endless_loop() {
    let Some(mut e) = game() else { return };
    let frames = feed(&mut e, |n, m| {
        assert!(!m.count_bound(0x8_5163, 1), "frame {n}: the frames' lookups added up");
        Input { keys: if n == 200 { vec![1] } else { vec![] }, ..Input::default() }
    });
    turns(&mut e, 1, &Input { keys: vec![0x32], ..Input::default() });
    assert!(frames.get() >= 200, "the map stayed open: {} frames", frames.get());
}

/// The potion maker's, the item maker's, the spell shop's and the
/// spellbook's buttons that only one of their screens (or none) ran.
#[test]
fn makers_buttons_answered() {
    let Some(mut e) = game() else { return };
    answer_all(&mut e);
    for a in [0x8_EE48, 0x8_EE7A, 0x8_EEBC, 0x8_F1B2, 0x9_3EE5, 0x9_3F0C] {
        let was = e.h.answered.get(&a).copied();
        call(&mut e, a, &[0]);
        assert_eq!(e.h.answered.get(&a).copied(), was, "{a:X} answered by default");
    }
    // the icon of the spell record in hand goes on by one
    let rec = 0x19_03A4;
    e.m.w32(0x17_8A0A, rec);
    e.m.w8(rec + 0x48, 7);
    call(&mut e, 0x3_9993, &[]);
    assert_eq!(e.m.r8(rec + 0x48), 8, "the spellbook's icon");
    // the spell shop's Exit leaves its mode
    e.m.w8(MODE, 5);
    call(&mut e, 0x4_1D27, &[]);
    assert_eq!(e.m.r8(MODE), 0, "the spell shop closed");
    // the item maker's third tab, by a click
    call(&mut e, 0x5_5E35, &[1]);
    turns(&mut e, 2, &Input::default());
    let tab = 0x18_5BA8 + 2 * 0xC;
    press(&mut e, tab, 0x5_67CA);
    assert_eq!(e.m.r8(daggerfall::itemmaker::CATEGORY), 2, "the tab picked");
}

/// Presses the middle of the button at `b` (x0, y0, x1, y1, handler),
/// after making sure it is `handler`'s.
fn press(e: &mut Engine, b: u32, handler: u32) {
    assert_eq!(e.m.r32(b + 8), handler, "the button at {b:x}");
    let mid = |k: u32| (e.m.r16(b + k) as i32 + e.m.r16(b + k + 4) as i32) / 2;
    let (x, y) = (mid(0), mid(2));
    click(e, x, y);
}

/// The potion maker by its own buttons: a recipe's ingredients carried,
/// chosen and mixed give that recipe's potion; the recipes button says
/// there are none.
#[test]
fn potion_mixed() {
    use daggerfall::potion::{CHOSEN, RECIPES};
    let Some(mut e) = game() else { return };
    let bag = e.m.r32(0x19_5AA0);
    // the potions of recipe 0 carried (group 1, kind 1, +78h the recipe)
    let potions = |e: &mut Engine| {
        let (first, mut n) = (e.m.r32(bag + 0x3F), 0);
        daggerfall::object::post_order(&mut e.m, first, &mut |m, o| {
            n += (m.r8(o) == 2 && m.r16(o + 0x67) == 1 && m.r16(o + 0x69) == 1 && m.r8(o + 0x78) == 0) as u32;
            0
        });
        n
    };
    let mut wanted = 0;
    for i in 0..8 {
        let kind = e.m.r8(RECIPES + i) as i8 as i32;
        if kind != -2 {
            let group = e.m.r8(RECIPES + 0xA + i) as i8 as i32 as u32;
            let mut h = std::mem::take(&mut e.h);
            let o = daggerfall::object::create_child(&mut e.m, bag, 0, 0x6B).expect("an item");
            e.m.w8(o, 2);
            let mut by = daggerfall::frame::ByCall::new(&mut h);
            daggerfall::itemgen::item_of_kind(&mut e.m, &mut by, group, kind as u32, o + 0x47).expect("an ingredient");
            daggerfall::inventory::give_item(&mut e.m, o);
            e.h = h;
            wanted += 1;
        }
    }
    assert!(wanted > 1);
    let before = potions(&mut e);
    call(&mut e, 0x8_F246, &[1]);
    turns(&mut e, 2, &Input::default());
    assert_eq!(e.m.r32(daggerfall::potion::OFFERED_COUNT), wanted, "the ingredients offered");
    for n in 0..wanted {
        call(&mut e, 0x8_F89A, &[n]);
    }
    let table = 0x18_7FE0;
    let at = |e: &Engine, f: u32| (0..5).map(|i| table + i * 0xC).find(|b| e.m.r32(b + 8) == f).expect("a button");
    answer_all(&mut e);
    let b = at(&e, 0x8_F1B2);
    press(&mut e, b, 0x8_F1B2);
    assert!(e.h.messages.iter().any(|t| t.contains("recip")), "{:?}", e.h.messages);
    let b = at(&e, 0x8_EEBC);
    press(&mut e, b, 0x8_EEBC);
    assert_eq!(e.m.r32(CHOSEN), 0, "the ingredients are used up");
    assert_eq!(potions(&mut e), before + 1, "the potion of the recipe");
}

/// Exit on the title - its button or its key, E - ends the game: the menu's
/// loop gets no more frames (it went on waiting, the quit routine having
/// returned to it).
#[test]
fn title_exit_ends() {
    let Some(img) = common::image() else { return };
    let exit = |n: u32, how: u32| match (n, how) {
        (20..=22, 0) => Input { at: Some((145, 152)), left: true, ..Input::default() },
        (20..=22, 1) => Input { at: Some((145, 100)), keys: vec![0x12], ..Input::default() },
        _ => Input { at: Some((145, 100)), ..Input::default() },
    };
    for how in 0..2 {
        let mut e = Engine::new_game(&img, &Options { title: true, ..Options::default() }).expect("the title");
        let mut n = 0;
        e.h.feed = Some(Box::new(move |_| {
            n += 1;
            assert!(n < 200, "the title still waits (way {how})");
            exit(n, how)
        }));
        assert!(e.restart().is_none());
        assert_eq!(e.m.exit_code, Some(0), "way {how}");
    }
}

/// C010F, run on every creature of a loaded save: the animation's record
/// is cleared, not left pointing into the game played before.
#[test]
fn animation_record_cleared() {
    let Some(mut e) = game() else { return };
    const REC: u32 = 0x19_03A4;
    for i in 0..0x17 {
        e.m.w8(REC + i, 0xAA);
    }
    call(&mut e, 0xC_010F, &[REC]);
    assert_eq!(e.m.r32(REC + 8), 0, "the script");
    assert_eq!([0, 2, 0x10].map(|i| e.m.r16(REC + i)), [0; 3]);
    assert_eq!([0x12, 0x13, 0x15, 0x16].map(|i| e.m.r8(REC + i)), [0, 0xFF, 0, 0]);
}

/// A message of a quest whose text file the game lacks: no box, and the
/// game's own texts are still found afterwards.
#[test]
fn quest_without_texts() {
    const RSC: u32 = 0x19_5D6C;
    let Some(mut e) = game() else { return };
    turns(&mut e, 2, &Input::default());
    let rsc = e.m.r32(RSC);
    // a quest's record: its file's name (+6), no number of its own (+4)
    let quest = daggerfall::heap::alloc(&mut e.m, 0x3C, 0x17_0D55, 1);
    for (i, b) in b"\0\0\0\0\0\0R0C40Y23\0".iter().enumerate() {
        e.m.w8(quest + i as u32, *b);
    }
    call(&mut e, 0x3_EDF4, &[quest, 1000, 1]);
    assert_eq!(e.m.r8(MODE), 0, "no box");
    assert_eq!(e.m.r32(RSC), rsc, "TEXT.RSC's handle");
    turns(&mut e, 5, &Input::default());
    answer_all(&mut e);
    call(&mut e, 0x3_EC2A, &[0x17_0F0C, 1]);
    turns(&mut e, 5, &Input::default());
    assert!(e.h.errors.is_empty(), "{:?}", e.h.errors);
}

/// Two weeks pass at once when a nymph's blows wear the player out
/// (2F369), out in the wild with an encounter rolled each twelfth minute:
/// some hundred creatures made in one turn, their pictures decoded and
/// pushed out of the texture memory again and again. The limits set on
/// the decoders' loops for the recorded runs must not end the game there
/// (the maker, 62F98, then waited for ever for its picture).
#[test]
fn a_hundred_creatures_in_one_turn() {
    let Some(mut e) = game() else { return };
    turns(&mut e, 2, &Input::default());
    let mut h: Defaults = std::mem::take(&mut e.h);
    let fetched = e.m.guard(|m| {
        (0..400u32)
            .filter(|i| {
                let slot = 0xFF + i % 0x20;
                if h.answer(m, 0x13_5D00, &[slot, 5, 0]) != 0 {
                    return true;
                }
                // no room: all dropped, and asked for again
                h.answer(m, 0x13_5E39, &[]);
                h.answer(m, 0x13_5D00, &[slot, 5, 0]) != 0
            })
            .count()
    });
    e.h = h;
    assert!(!e.m.bounded(), "stopped at a loop's limit");
    assert_eq!(fetched, Some(400), "pictures fetched");
}
