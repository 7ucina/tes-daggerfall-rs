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

/// Is `name` ever among the quests 4C274 rolls for `letters`?
fn offered(img: &Image, on: bool, letters: [u8; 4], level: u8, name: &str) -> bool {
    let fixes = if on { 1 << fixes::QUEST_WITHOUT_TEXT.bit } else { 0 };
    let mut e = Engine::new_game(img, &Options { fixes, ..Options::default() }).expect("new game");
    (0..150).any(|_| {
        assert_eq!(daggerfall::quests::pick(&mut e.m, letters, level), Some(1));
        name.bytes().enumerate().all(|(i, b)| e.m.r8(daggerfall::quests::PICKED + i as u32) == b)
    })
}

#[test]
fn quest_without_text_both_sides() {
    let Some(img) = common::image() else { return };
    for (letters, level, name) in [(*b"R\x000C", 4, "R0C40Y23"), (*b"AK0C", 0, "A0C00Y04")] {
        assert!(offered(&img, false, letters, level, name), "the original offers {name}");
        assert!(!offered(&img, true, letters, level, name), "{name} has no texts");
    }
}

/// K0C00Y06 taken from somebody in a tavern of the town, then the game
/// saved: the save's error, if any. None if the quest wasn't to be had.
fn quest_and_save(img: &Image, clock: u32, on: bool) -> Option<Option<String>> {
    let fixes = if on { 1 << fixes::QUEST_PLACE_TWICE.bit } else { 0 };
    let start = Options { fixes, clock: Some(clock), region: Some(17), location: Some(1231), dungeon: Some(false), ..Options::default() };
    let mut e = Engine::new_game(img, &start).expect("new game");
    e.h.feed_view = true;
    e.h.mouse_at_read = true;
    let mut n = 0;
    // the quest accepted (Y), its boxes closed (Enter)
    e.h.feed = Some(Box::new(move |_| {
        n += 1;
        assert!(n < 4000, "a box waits for ever");
        let k = [0x15, 0x1C][(n / 4 % 2) as usize];
        Input { keys: if n % 4 == 0 { vec![k] } else { vec![] }, ..Input::default() }
    }));
    e.turn(&Input::default())?;
    let block = e.m.r32(object::WORLD_BLOCK);
    let (n, at) = (e.m.r16(block + 0x29) as u32, e.m.r32(block + 0x2B));
    let tavern = (0..n).map(|k| at + 0x1A * k).find(|r| e.m.r8(r + 0x18) == 0xF).expect("a tavern");
    let mut h = std::mem::take(&mut e.h);
    e.m.guard(|m| keep::front_door(m, &mut h, tavern));
    e.h = h;
    e.turn(&Input::default())?;
    assert_eq!(e.m.r8(AREA), 2, "inside the tavern");
    let mut people = vec![];
    let world = e.m.r32(0x19_5AC4);
    object::post_order(&mut e.m, world, &mut |m, o| {
        let house = daggerfall::qinit::building_kind(m, m.r16(o + 0x1B) as u32);
        if matches!(m.r8(o), 0x12 | 0x20..=0x22) && m.r32(o + 0x33) == 0 && house != 0 {
            people.push((o, m.r16(o + 0x47)));
        }
        0
    });
    people.sort_by_key(|p| p.1 == 0);
    let &(giver, person) = people.first().expect("somebody in the tavern");
    e.m.w32(0x19_5CE8, giver);
    e.m.w32(0x1A_4C88, giver);
    e.m.w16(0x19_5F68, person);
    if !e.start_quest("K0C00Y06.QBN") {
        assert!(e.h.errors.is_empty(), "{:?}", e.h.errors);
        return None;
    }
    Some(e.save(1, "q").err().map(|x| x.to_string()))
}

#[test]
fn quest_place_twice_both_sides() {
    let Some(img) = common::image() else { return };
    let clocks = (0..12).map(|i| 763_926 + 977 * i);
    let (mut failed, mut saved) = (0, 0);
    for clock in clocks {
        failed += matches!(quest_and_save(&img, clock, false), Some(Some(_))) as u32;
        match quest_and_save(&img, clock, true) {
            Some(Some(x)) => panic!("clock {clock}: {x}"),
            Some(None) => saved += 1,
            None => {}
        }
    }
    println!("{failed} of the original's saves failed, {saved} good with the fix");
    assert!(failed > 0 && saved > 0, "{failed} failed, {saved} good with the fix");
}

/// A touch spell readied as a magic item readies it (5A91A) in a dungeon,
/// the dungeon left by its door (`load`: the game saved before loaded
/// instead), then E, which gives the spell up: did the game go on?
fn spell_left(img: &Image, on: bool, load: bool) -> bool {
    const TOUCH: u32 = 0x19_5B48;
    let fixes = if on { 1 << fixes::HELD_SPELL_LEFT.bit } else { 0 };
    let start = Options { fixes, region: Some(17), location: Some(9), dungeon: Some(true), clock: Some(763_926), ..Options::default() };
    let mut e = Engine::new_game(img, &start).expect("new game");
    let go = |e: &mut Engine, n: u32, i: Input| (0..n).all(|_| e.turn(&i).is_some());
    let still = Input { at: Some((160, 90)), ..Input::default() };
    // turned to the way out
    assert!(go(&mut e, 3, still.clone()) && go(&mut e, 40, Input { keys: vec![0x4D], ..still.clone() }) && go(&mut e, 3, still.clone()));
    e.save(1, "spell").expect("saved");
    let list = e.m.r32(0x19_5B04);
    let shock = (0..128).map(|k| list + 0x59 * k).find(|r| b"Shock\0".iter().enumerate().all(|(i, b)| e.m.r8(r + 0x2F + i as u32) == *b));
    let shock = shock.expect("Shock in the list");
    e.m.w8(shock + 7, 1); // touch
    let id = e.m.r8(shock + 0x49) as u32;
    let mut h = std::mem::take(&mut e.h);
    h.answer(&mut e.m, 0x5_A91A, &[id]);
    e.h = h;
    assert_ne!(e.m.r32(TOUCH), 0, "held");
    if load {
        e.load(1).expect("loaded");
    } else {
        assert!(go(&mut e, 2, Input { left: true, ..still.clone() }) && go(&mut e, 5, still.clone()));
        assert_eq!(e.m.r8(AREA), 1, "outside");
    }
    assert_eq!(e.m.r32(TOUCH) == 0, on, "given up only by the fix (load {load})");
    go(&mut e, 2, Input { keys: vec![0x12], ..still.clone() }) && go(&mut e, 5, still)
}

#[test]
fn held_spell_left_both_sides() {
    let Some(img) = common::image() else { return };
    for load in [false, true] {
        assert!(spell_left(&img, true, load), "the game goes on (load {load})");
    }
    assert!(!spell_left(&img, false, false), "the original ends here");
}

/// Out in the wild (off the town's ground) the player collapses for two
/// weeks (2F369), then forty turns: how it ended, and the creatures about.
fn collapse(img: &Image, location: u32, on: bool) -> Option<(Vec<String>, u32)> {
    let fixes = if on { 1 << fixes::COLLAPSE_CROWD.bit } else { 0 };
    let mut start = Options { fixes, region: Some(17), location: Some(location), dungeon: Some(false), clock: Some(763_926), ..Options::default() };
    start.character.level = 20;
    let mut e = Engine::new_game(img, &start).ok()?;
    let go = |e: &mut Engine, n: u32| (0..n).all(|_| e.turn(&Input::default()).is_some());
    assert!(go(&mut e, 4));
    for o in [e.m.r32(0x19_5AA4), e.m.r32(0x19_5A98)] {
        for a in [o + 7, o + 0xF] {
            let v = e.m.r32(a);
            e.m.w32(a, v.wrapping_sub(0x6000));
        }
    }
    assert!(go(&mut e, 20));
    let mut h = std::mem::take(&mut e.h);
    e.m.guard(|m| h.answer(m, 0x2_F369, &[]));
    e.h = h;
    assert!(!e.m.bounded(), "stopped at a loop's limit");
    assert_eq!(e.m.r8(0x19_6294), 0, "the rolls on again");
    let on = go(&mut e, 40);
    assert_eq!(on, e.h.errors.is_empty(), "stopped without a word");
    Some((std::mem::take(&mut e.h.errors), e.m.r32(0x19_5B14)))
}

#[test]
fn collapse_crowd_both_sides() {
    let Some(img) = common::image() else { return };
    let (mut ended, mut most) = (0, 0);
    for location in [0, 7, 14, 21] {
        let Some((errors, n)) = collapse(&img, location, false) else { continue };
        ended += errors.iter().any(|x| x.contains("Insufficient texture memory")) as u32;
        most = most.max(n);
        let (errors, n) = collapse(&img, location, true).expect("the same start");
        assert!(errors.is_empty() && n < 10, "location {location}: {errors:?}, {n} creatures");
    }
    println!("the original: {ended} games ended, at most {most} creatures");
    assert!(ended > 0 || most > 40, "{ended} ended, {most} creatures");
}

/// A loan of `region` due in 30 minutes, then the clock moved on by each of
/// `steps` and forty turns: how it ended, the most creatures more at once,
/// and what each region's standing lost.
fn overdue(img: &Image, region: u32, steps: &[u32], on: bool) -> (Vec<String>, u32, Vec<(u32, i16)>) {
    let fixes = if on { 1 << fixes::LOAN_COLLECTORS.bit } else { 0 };
    let mut start = Options { fixes, region: Some(17), location: Some(7), dungeon: Some(false), clock: Some(763_926), ..Options::default() };
    start.character.level = 20;
    let mut e = Engine::new_game(img, &start).expect("new game");
    assert!((0..20).all(|_| e.turn(&Input::default()).is_some()));
    // not the day's own look at the standings meanwhile
    let now = e.m.r32(0x19_5BF4);
    assert!(now % 1440 < 1300);
    let account = e.m.r32(0x19_5A04) + 0x47 + 0xD * region;
    e.m.w32(account + 4, 1100);
    e.m.w32(account + 8, now + 30);
    let standing = |e: &Engine| (0..62u32).map(|r| e.m.r16(0x18_F08C + 2 + 0x50 * r) as i16).collect::<Vec<_>>();
    let before = standing(&e);
    let mut h = std::mem::take(&mut e.h);
    for &n in steps {
        e.m.guard(|m| h.answer(m, 0x4_AB2F, &[n]));
    }
    e.h = h;
    assert!(!e.m.bounded(), "stopped at a loop's limit");
    assert_eq!(e.m.r32(0x19_5BF4), now + steps.iter().sum::<u32>());
    let lost = standing(&e).iter().zip(&before).enumerate().filter(|(_, (a, b))| a != b).map(|(r, (a, b))| (r as u32, b - a)).collect();
    // the next look at the loans now
    e.m.w32(0x19_599C, 0);
    let crowd = e.m.r32(0x19_5B14);
    let mut most = 0;
    for _ in 0..40 {
        if e.turn(&Input::default()).is_none() {
            break;
        }
        most = most.max(e.m.r32(0x19_5B14).saturating_sub(crowd));
    }
    (std::mem::take(&mut e.h.errors), most, lost)
}

#[test]
fn loan_collectors_both_sides() {
    let Some(img) = common::image() else { return };
    // minute by minute, past it in one go, and landing on it
    let (slow, past, on_it) = (&[1; 40][..], &[60][..], &[30, 1][..]);
    for region in [0, 17, 61] {
        for (steps, each) in [(slow, 5), (past, 0), (on_it, 150)] {
            let (errors, n, lost) = overdue(&img, region, steps, false);
            println!("the original, region {region}: {n} collectors, {} regions lose {:?}, {errors:?}", lost.len(), lost.first());
            if region == 0 {
                let want: Vec<(u32, i16)> = if each == 0 { vec![] } else { (0..62).map(|r| (r, each)).collect() };
                assert_eq!(lost, want);
                assert!(errors.iter().any(|x| x.contains("Insufficient texture memory")) || n > 60, "{n} collectors, {errors:?}");
            } else {
                assert!(lost.is_empty() && n < 2 && errors.is_empty(), "region {region}: {n}, {lost:?}");
            }
            let (errors, n, lost) = overdue(&img, region, steps, true);
            println!("corrected, region {region}: {n} collectors, {lost:?}, {errors:?}");
            assert!(errors.is_empty() && (1..=6).contains(&n), "region {region}: {n}, {errors:?}");
            assert_eq!(lost, [(region, 5)]);
        }
    }
}
