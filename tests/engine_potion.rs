//! The potion maker in the Engine (engineui.rs): opened (8F246), a frame
//! (8F31F) offering the player's ingredient and choosing it on a click,
//! escape closing it (8FC79); and the small interface routines it routes
//! (uisupport.rs): the message line 7CB4F, a view kept and put back
//! (7E0FB / 7E14E), the trail's step back 784EE.
mod common;

use daggerfall::engine::{Engine, Input, Options};
use daggerfall::itemgen::{NoItemHooks, item_of_kind};
use daggerfall::potion;
use daggerfall::potionmaker;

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

#[test]
fn an_ingredient_is_chosen_and_escape_closes() {
    let Some(mut e) = new_game() else { return };
    assert_eq!(answer(&mut e, 0x8_F246, &[1]), 1, "opened");
    assert_eq!(e.m.r8(0x19_6274), 1, "the maker's mode");
    let back = e.m.r32(potionmaker::BACKGROUND);
    assert!(back != 0 && back != 0x9797_9797, "MASK00I0.IMG loaded");
    // an ingredient of the first recipe, carried by the player
    let (group, kind) = (e.m.r8(potion::RECIPES + 0xA) as u32, e.m.r8(potion::RECIPES) as u32);
    let player = e.m.r32(0x19_5AA0);
    let obj = daggerfall::object::create_child(&mut e.m, player, 0, 0x100).expect("an object");
    e.m.w8(obj, 2);
    item_of_kind(&mut e.m, &mut NoItemHooks, group, kind, obj + 0x47).expect("the item");
    e.m.w16(obj + 0x47 + 0x2A, e.m.r16(obj + 0x47 + 0x2A) | 1);
    e.m.w16(obj + 0x47 + 0x43, 0xFFFF);
    // a click on the first offered ingredient
    e.m.w8(0x12_AC00, 1);
    e.m.w8(0x19_6279, 0);
    e.m.w16(0x12_AC04, 0x10 + 0xE);
    e.m.w16(0x12_AC06, 0x1E + 0xE);
    answer(&mut e, 0x8_F31F, &[]);
    assert_eq!(e.defaulted().get(&0x8_F31F), None, "8F31F runs for real");
    assert_eq!(e.m.r32(potion::OFFERED), obj, "offered");
    assert_eq!(e.m.r32(potion::CHOSEN), obj, "chosen");
    assert_ne!(e.m.r8(potion::IDENTITY), 0xFE, "its identity noted");
    // escape closes it
    e.m.w8(0x12_AC00, 0);
    e.m.w8(0x14_2309, 1);
    answer(&mut e, 0x8_F31F, &[]);
    assert_eq!(e.m.r8(0x19_6274), 0, "closed");
    assert_eq!(e.m.r32(potionmaker::BACKGROUND), 0x9797_9797, "the background freed");
}

#[test]
fn interface_routines_run() {
    let Some(mut e) = new_game() else { return };
    let text = 0x3F_0000;
    for (i, c) in b"Hello\0".iter().enumerate() {
        e.m.w8(text + i as u32, *c);
    }
    let before = e.h.messages.len();
    answer(&mut e, 0x7_CB4F, &[text]);
    assert_eq!(e.m.r8(daggerfall::uisupport::MESSAGE), b'H', "the message line's text");
    assert_eq!(e.m.r32(daggerfall::uisupport::MESSAGE_SHOWN), daggerfall::uisupport::MESSAGE);
    assert_eq!(e.h.messages.len(), before + 1, "kept for the front end");
    let cam = e.m.r32(0x19_5AA4);
    let pos: Vec<u32> = (0..3).map(|k| e.m.r32(cam + 7 + 4 * k)).collect();
    answer(&mut e, 0x7_E0FB, &[2]);
    for k in 0..3 {
        e.m.w32(cam + 7 + 4 * k, 0x1234);
    }
    answer(&mut e, 0x7_E14E, &[2]);
    let back: Vec<u32> = (0..3).map(|k| e.m.r32(cam + 7 + 4 * k)).collect();
    assert_eq!(back, pos, "the view put back");
    e.m.w32(daggerfall::uisupport::TRAIL_AT, 0);
    answer(&mut e, 0x7_84EE, &[]);
    assert_eq!(e.m.r32(daggerfall::uisupport::TRAIL_AT), 0x1F, "the trail wraps");
    // the light toggle, the debug keys, the guild box's settings
    let d6 = e.m.r8(0x19_40D6);
    answer(&mut e, 0x5_D486, &[]);
    assert_eq!(e.m.r8(0x19_40D6), d6 ^ 0x40, "the light flipped");
    let player = e.m.r32(0x19_5BE0);
    e.m.w16(player + 0x9D, 5);
    e.m.w8(0x14_2315, 1);
    answer(&mut e, 0x4_5F8F, &[]);
    assert_eq!(e.m.r16(player + 0x9D), 6, "a skill raised");
    assert_eq!(e.m.r8(0x14_2315), 0, "the key let go");
    let recs = 0x3F_1000;
    e.m.w32(0x19_672C, recs);
    e.m.w32(0x19_6710, 1);
    e.m.w16(recs + 0x1D, 0x10);
    answer(&mut e, 0x4_5F25, &[]);
    assert_eq!(e.m.r16(recs + 0x1D), 0x1A, "a record raised");
    e.m.w8(0x19_608F, 0);
    answer(&mut e, 0x7_DE23, &[1]);
    assert_eq!(e.m.r8(0x19_608F), 4, "the guild box set up");
    e.m.w8(daggerfall::screen::COLOUR, 0);
    answer(&mut e, 0x9_0426, &[0]);
    assert_eq!(e.m.r8(daggerfall::screen::COLOUR), 0x92, "a recipe shown");
    e.m.w8(0x19_6274, 1);
    e.m.w8(0x14_2309, 0);
    assert_eq!(answer(&mut e, 0x8_FC79, &[]), 1, "closed");
    assert_eq!(e.m.r8(0x19_6274), 0, "the maker's mode cleared");
    for a in [0x7_CB4F, 0x7_E0FB, 0x7_E14E, 0x7_84EE, 0x5_D486, 0x4_5F8F, 0x4_5F25, 0x7_DE23, 0x9_0426, 0x8_FC79] {
        assert_eq!(e.defaulted().get(&a), None, "{a:x} runs for real");
    }
}
