//! The Engine casts spells for real: a spell chosen in the spellbook
//! (4193C) is paid for and readied (5AE5F) and cast (5ABE6, the port's
//! effect::cast through enginecast.rs), not answered by default.
mod common;

use daggerfall::engine::{Engine, Input, Options};
use daggerfall::machine::Machine;

const MODE: u32 = 0x19_6274;
const PLAYER: u32 = 0x19_5BE0;

fn new_game() -> Option<Engine> {
    let img = common::image()?;
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    e.turn(&Input::default()).expect("a turn in the world");
    Some(e)
}

/// A spellbook (item 1Bh/0) holding the list's first named spell `pick`
/// accepts; that spell's record.
fn give_spellbook(e: &mut Engine, pick: impl Fn(&Machine, u32) -> bool) -> u32 {
    let m = &mut e.m;
    let player = m.r32(0x19_5AA0);
    let book = daggerfall::object::create_child(m, player, 0, 0x6B).expect("the book");
    m.w8(book, 2);
    m.w16(book + 0x67, 0x1B);
    m.w16(book + 0x69, 0);
    let spell = daggerfall::object::create_child(m, book, 0, 0x59).expect("the spell");
    m.w8(spell, 9);
    let list = m.r32(0x19_5B04);
    let rec = (0..0x40).map(|i| list + i * 0x59).find(|&r| m.r8(r + 0x2F) != 0 && pick(m, r)).expect("a spell");
    for i in 0..0x59 {
        m.w8(spell + 0x47 + i, m.r8(rec + i));
    }
    rec
}

fn named(m: &Machine, r: u32, name: &str) -> bool {
    let n: Vec<u8> = (0..0x20).map(|k| m.r8(r + 0x2F + k)).take_while(|&c| c != 0).collect();
    n == name.as_bytes()
}

/// Open the book on its binding, Enter on the (only) spell: the book
/// closes on the cast.
fn cast_from_book(e: &mut Engine) {
    let press = e.input_for(&[0x1C]);
    e.turn(&press).expect("the book opens");
    assert_eq!(e.m.r8(MODE), 5, "the book is up");
    e.turn(&Input { keys: vec![0x1C], ..Input::default() }).expect("Enter on the spell");
    e.turn(&Input::default()).expect("a turn after");
    assert_eq!(e.m.r8(MODE), 0, "the cast closes the book");
}

/// Heal (on its caster) chosen from the book: its price taken from the
/// spell points and the player's health restored by the port's cast.
#[test]
fn heal_from_the_book_restores_health() {
    let Some(mut e) = new_game() else { return };
    give_spellbook(&mut e, |m, r| named(m, r, "Heal"));
    let b = e.m.r32(PLAYER);
    e.m.w16(b + 0x8D, 200);
    e.m.w16(b + 0x7C, 1);
    let max = e.m.r16(b + 0x7E);
    assert!(max > 1, "the player can be healed");
    cast_from_book(&mut e);
    assert!(e.m.r16(b + 0x8D) < 200, "the spell is paid for");
    let health = e.m.r16(b + 0x7C);
    assert!(health > 1 && health <= max, "the cast heals ({health} of {max})");
    assert_eq!(e.defaulted().get(&0x5_ABE6), None, "5ABE6 is the port's");
}

/// A touch spell is held, not cast: "Press button to fire spell" and the
/// spell kept in [195B48] until it is let go on a creature.
#[test]
fn a_touch_spell_is_held() {
    let Some(mut e) = new_game() else { return };
    give_spellbook(&mut e, |m, r| m.r8(r + 7) == 1);
    let b = e.m.r32(PLAYER);
    e.m.w16(b + 0x8D, 200);
    cast_from_book(&mut e);
    assert_ne!(e.m.r32(0x19_5B48), 0, "the touch spell is held");
    assert!(e.h.messages.iter().any(|t| t.contains("fire spell")), "{:?}", e.h.messages);
    assert_eq!(e.defaulted().get(&0x5_ABE6), None, "nothing cast yet");
}

/// Without the points the book refuses: nothing paid, nothing cast.
#[test]
fn too_few_points_cast_nothing() {
    let Some(mut e) = new_game() else { return };
    give_spellbook(&mut e, |m, r| named(m, r, "Heal"));
    let b = e.m.r32(PLAYER);
    e.m.w16(b + 0x8D, 0);
    e.m.w16(b + 0x7C, 1);
    cast_from_book(&mut e);
    assert_eq!(e.m.r16(b + 0x7C), 1, "no heal");
    assert_eq!(e.m.r16(b + 0x8D), 0, "nothing paid");
}
