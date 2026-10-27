//! Time passing's and the save's callees the Engine answers with their
//! ports (src/enginetime.rs): each reached by address runs for real and
//! is not counted as defaulted.
mod common;

use daggerfall::calendar::CLOCK;
use daggerfall::engine::{Engine, Input, Options};
use daggerfall::object::create_child;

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

fn count(e: &Engine, addr: u32) -> u64 {
    e.defaulted().get(&addr).copied().unwrap_or(0)
}

const PLAYER_OBJ: u32 = 0x19_5AA0;
const PLAYER: u32 = 0x19_5BE0;

/// 8A9A3 with 8AA11: a poison record (number 1, strength 3..3, for ever)
/// carried by the player takes 3 strength off and notes it drained.
#[test]
fn a_poison_takes_its_day() {
    let Some(mut e) = new_game() else { return };
    let player = e.m.r32(PLAYER_OBJ);
    let o = create_child(&mut e.m, player, 0, 0x70).expect("a record");
    e.m.w8(o, 0xB);
    e.m.w16(o + 0x15, 0x8000);
    let rec = o + 0x47;
    e.m.w8(rec, 1);
    for k in 0..11 {
        e.m.w16(rec + 1 + 2 * k, 0);
    }
    e.m.w16(rec + 1, 1);
    e.m.w16(rec + 0x17, 3);
    e.m.w16(rec + 0x19, 3);
    e.m.w16(rec + 0x1B, 0xFF);
    e.m.w16(rec + 0x1F, 0);
    let pb = e.m.r32(PLAYER);
    e.m.w16(pb + 0x20, 50);
    let first = e.m.r32(player + 0x3F);
    answer(&mut e, 0x8_A9A3, &[first, 0x8_AA11]);
    assert_eq!(e.m.r16(pb + 0x20), 47, "strength drained");
    assert_eq!(e.m.r16(rec + 0x1F), 3, "noted in the record");
    assert_eq!(count(&e, 0x8_A9A3), 0, "8A9A3 runs for real");
}

/// 278E4: a letter older than 30 days is dropped from what's carried.
#[test]
fn old_letters_are_dropped() {
    let Some(mut e) = new_game() else { return };
    let player = e.m.r32(PLAYER_OBJ);
    let o = create_child(&mut e.m, player, 0, 0x70).expect("a letter");
    e.m.w8(o, 0x33);
    let now = e.m.r32(CLOCK);
    e.m.w32(o + 0x2B, now.wrapping_sub(0xA8C1));
    answer(&mut e, 0x2_78E4, &[]);
    let mut c = e.m.r32(player + 0x3F);
    while c != 0 {
        assert_ne!(c, o, "the letter is gone");
        c = e.m.r32(c + 0x37);
    }
    assert_eq!(count(&e, 0x2_78E4), 0);
}

/// 4BA0F: the ruler's event due now takes 5 standing off every region.
#[test]
fn a_rulers_event_costs_standing() {
    let Some(mut e) = new_game() else { return };
    let ruler = e.m.r32(PLAYER_OBJ);
    e.m.w32(0x19_5A04, ruler);
    let now = e.m.r32(CLOCK);
    e.m.w32(ruler + 0x47 + 8, now);
    e.m.w16(0x18_F08E, 20);
    e.m.w16(0x18_F08E + 0x50 * 0x3D, 20);
    answer(&mut e, 0x4_BA0F, &[]);
    assert_eq!(e.m.r16(0x18_F08E), 15);
    assert_eq!(e.m.r16(0x18_F08E + 0x50 * 0x3D), 15);
    assert_eq!(count(&e, 0x4_BA0F), 0);
}

/// 4B9A1: a famous player in a town, inside the location, on a 30th
/// minute: the guards are sent for (40C87, by address).
#[test]
fn the_famous_draw_the_guards() {
    let Some(mut e) = new_game() else { return };
    let pb = e.m.r32(PLAYER);
    e.m.w8(pb + 0x43, 9);
    e.m.w8(0x17_89FA, 1);
    let now = e.m.r32(CLOCK);
    e.m.w32(CLOCK, now - now % 0x1E);
    let rec = 0x3E_0000 - 0x100;
    e.m.w32(0x19_6A80, rec);
    let ent = e.m.r32(0x19_5AA4);
    e.m.w32(rec + 4, 0);
    e.m.w32(rec + 8, (1 << 24) | (1 << 28));
    e.m.w32(ent + 7, 0x10);
    e.m.w32(ent + 0xF, 0x10);
    // 40C87(0) runs its port (enginerare.rs): with reason bit 0 the
    // guards' countdown starts at range(5, 10) times [12AA04]
    e.m.w8(daggerfall::guards::REASON, 1);
    e.m.w32(0x12_AA04, 3);
    e.m.w32(0x19_5B14, 0);
    e.m.w32(daggerfall::guards::COUNTDOWN, 0);
    answer(&mut e, 0x4_B9A1, &[]);
    let n = e.m.r32(daggerfall::guards::COUNTDOWN);
    assert!((15..=30).contains(&n) && n % 3 == 0, "the guards sent for: countdown {n}");
    assert_eq!(count(&e, 0x4_0C87), 0);
    assert_eq!(count(&e, 0x4_B9A1), 0);
}

/// 8B3EA: an expired timed item equipped is taken off and deleted.
#[test]
fn expired_items_go() {
    let Some(mut e) = new_game() else { return };
    let ent = e.m.r32(0x19_5AA4);
    let o = create_child(&mut e.m, ent, 0, 0x70).expect("an item");
    e.m.w8(o, 2);
    e.m.w16(o + 0x15, 0x1000);
    let now = e.m.r32(CLOCK);
    e.m.w32(o + 0x2B, now.wrapping_sub(1));
    let pb = e.m.r32(PLAYER);
    e.m.w32(pb + 0x16F, o);
    answer(&mut e, 0x8_B3EA, &[]);
    assert_eq!(e.m.r32(pb + 0x16F), 0, "taken off");
    assert_eq!(e.m.r32(0x19_5B84), 1, "one slot emptied");
    assert_eq!(count(&e, 0x8_B3EA), 0);
}

/// The wrappers: 6A654 runs the checker (6A319, now its port in
/// jmem.rs: the mark set, the checks finding nothing wrong) with its count
/// raised and back; 72AA0 the hands and a poll (6A54B, now its port
/// in engineturn.rs: with the heap check off, nothing by address).
#[test]
fn the_wrappers_pass_on() {
    let Some(mut e) = new_game() else { return };
    let checking = e.m.r32(0x18_7CAD);
    let c = count(&e, 0x6_A319);
    answer(&mut e, 0x6_A654, &[7]);
    assert_eq!(e.m.r32(0x18_7CAD), checking);
    assert_eq!(count(&e, 0x6_A319), c);
    assert_eq!(e.m.r32(daggerfall::jmem::MARK), 7, "6A319's mark");
    assert_eq!(e.m.exit_code, None, "no box");
    let (p, w) = (count(&e, 0x6_A54B), count(&e, 0xA_2A2B));
    answer(&mut e, 0x7_2AA0, &[]);
    assert_eq!(count(&e, 0x6_A54B), p);
    assert_eq!(count(&e, 0xA_2A2B), w);
    assert_eq!(count(&e, 0x6_A654) + count(&e, 0x7_2AA0), 0);
}

/// 20057: the terrain kind at a place, the climate noted (map.rs).
#[test]
fn the_terrain_is_looked_up() {
    let Some(mut e) = new_game() else { return };
    let (x, z) = (0x40_0000, 0x40_0000);
    let want = daggerfall::map::terrain_at(&mut e.m, x, z);
    let noted = e.m.r8(daggerfall::map::CLIMATE_NOW);
    e.m.w8(daggerfall::map::CLIMATE_NOW, !noted);
    assert_eq!(answer(&mut e, 0x2_0057, &[x, z]), want);
    assert_eq!(e.m.r8(daggerfall::map::CLIMATE_NOW), noted, "the climate noted");
    assert_eq!(count(&e, 0x2_0057), 0);
}

/// The rest run their ports: a creature's effects 5A72F, a curse 676A4,
/// the skill tally 3CCA3 with the bonuses off and on (66B7A/66C5B), the
/// area left 86D37 (none here: FFFFh) and the region's tables 1DF7F.
#[test]
fn ported_callees_run() {
    let Some(mut e) = new_game() else { return };
    let player = e.m.r32(PLAYER_OBJ);
    let region = e.m.r8(daggerfall::map::REGION) as u32;
    for (addr, args) in [
        (0x5_A72F, vec![player]),
        (0x6_76A4, vec![]),
        (0x3_CCA3, vec![]),
        (0x6_6B7A, vec![]),
        (0x6_6C5B, vec![]),
        (0x8_6D37, vec![0xFFFF]),
        (0x1_DF7F, vec![region]),
    ] {
        answer(&mut e, addr, &args);
        assert_eq!(count(&e, addr), 0, "{addr:x} runs for real");
    }
}
