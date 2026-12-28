//! The Engine's movement, line of sight and collisions run for real
//! (enginemove.rs): a creature placed from its marker, an aimed spell let
//! go at it flying frame by frame (5C448, 219B8, C2000/C2043) and hitting
//! it (the hit queue cast, 5ABE6), a touch spell laid on it by activating
//! it (74024), and the last spell cast again (5B24C).
mod common;

use daggerfall::engine::{Engine, Input, Options};
use daggerfall::machine::Machine;

const MODE: u32 = 0x19_6274;
const PLAYER: u32 = 0x19_5BE0;
const CAMERA: u32 = 0x19_5AA4;
const PLAYER_OBJECT: u32 = 0x19_5AA0;
const WORLD: u32 = 0x19_5AC4;
const CREATURES: u32 = 0x19_0504;
const CREATURE_COUNT: u32 = 0x19_5B14;
const HELD_MISSILE: u32 = 0x19_5B40;
const HELD_TOUCH: u32 = 0x19_5B48;
/// The view (the vehicle: +1 pitch, +3 heading).
const VIEW: u32 = 0x19_5A98;

fn new_game() -> Option<Engine> {
    let img = common::image()?;
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    e.turn(&Input::default()).expect("a turn in the world");
    Some(e)
}

fn objects(m: &Machine, o: u32, out: &mut Vec<u32>) {
    let mut c = m.r32(o + 0x3F);
    while c != 0 && out.len() < 100_000 {
        out.push(c);
        objects(m, c, out);
        c = m.r32(c + 0x37);
    }
}

fn set_pos(m: &mut Machine, o: u32, p: [u32; 3]) {
    for (k, v) in [7, 0xB, 0xF].into_iter().zip(p) {
        m.w32(o + k, v);
    }
}

/// The camera stood 200h from a monster's marker (file 6390h; one whose
/// kind is a monster's), level with it, turns run until the sweep has
/// made its creature (2599F: 2455D, 2257C) and it stays listed, moving
/// under the block it stands in (9A915) - a lone creature that keeps
/// away (+40h bit 2 of its block) is dropped at once by 61E9B: the next
/// marker is tried.
fn meet_creature(e: &mut Engine) -> u32 {
    let mut all = vec![];
    objects(&e.m, e.m.r32(WORLD), &mut all);
    let markers: Vec<u32> = all
        .into_iter()
        .filter(|&o| e.m.r8(o) == 0x22 && e.m.r16(o + 0x1B) & 0x1F == 0x10 && e.m.r16(o + 0x13) < 0x2B)
        .collect();
    for marker in markers {
        let (x, y, z) = (e.m.r32(marker + 7), e.m.r32(marker + 0xB), e.m.r32(marker + 0xF));
        e.m.w16(marker + 0x17, 0);
        for o in [e.m.r32(CAMERA), e.m.r32(PLAYER_OBJECT)] {
            set_pos(&mut e.m, o, [x, y.wrapping_sub(0x28), z.wrapping_add(0x200)]);
        }
        for _ in 0..8 {
            e.turn(&Input::default()).expect("a turn");
        }
        let listed = (0..e.m.r32(CREATURE_COUNT)).any(|i| e.m.r32(CREATURES + 4 * i) == marker);
        // and the camera sees it (23C72: no wall of the dungeon's models
        // between them)
        let cam = e.m.r32(CAMERA);
        let mut h = std::mem::take(&mut e.h);
        let seen = h.answer(&mut e.m, 0x2_3C72, &[cam, marker]);
        e.h = h;
        if e.m.r8(marker) == 0x12 && listed && seen != 0 {
            return marker;
        }
    }
    panic!("no creature stays")
}

/// A spellbook (item 1Bh/0) holding the list's first spell `pick`
/// accepts.
fn give_spellbook(e: &mut Engine, pick: impl Fn(&Machine, u32) -> bool) {
    let m = &mut e.m;
    let player = m.r32(PLAYER_OBJECT);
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
    let b = m.r32(PLAYER);
    m.w16(b + 0x8D, 2000);
}

/// A spell of target kind `target` with an effect of damage to health
/// (type 4, subtype 0).
fn damaging(target: u8) -> impl Fn(&Machine, u32) -> bool {
    move |m, r| m.r8(r + 7) == target && (0..3).any(|n| m.r8(r + 2 * n) == 4 && m.r8(r + 2 * n + 1) == 0)
}

fn cast_from_book(e: &mut Engine) {
    let press = e.input_for(&[0x1C]);
    e.turn(&press).expect("the book opens");
    assert_eq!(e.m.r8(MODE), 5, "the book is up");
    e.turn(&Input { keys: vec![0x1C], ..Input::default() }).expect("Enter on the spell");
    e.turn(&Input::default()).expect("a turn after");
    assert_eq!(e.m.r8(MODE), 0, "the cast closes the book");
}

fn health(m: &Machine, creature: u32) -> u16 {
    m.r16(creature + 0x47 + 0x7C)
}

/// The view turned on `creature`: the heading the let-go adds the view's
/// to, the cursor where its offset is none.
fn face(e: &mut Engine, creature: u32) {
    let m = &mut e.m;
    let cam = m.r32(CAMERA);
    let h = daggerfall::text::heading(m, m.r32(cam + 7), m.r32(cam + 0xF), m.r32(creature + 7), m.r32(creature + 0xF))
        .expect("a heading");
    let (extra_p, extra_h) = if m.r8(0x15_3408) != 0 {
        (m.r32(0x15_340D), m.r16(0x15_3411) as u32)
    } else {
        (m.r32(0x19_59B8), m.r32(0x19_59BC))
    };
    let view = m.r32(VIEW);
    m.w16(view + 1, extra_p.wrapping_neg() as u16 & 0x7FF);
    m.w16(view + 3, h.wrapping_sub(extra_h) as u16 & 0x7FF);
}

/// An aimed spell chosen from the book is held; a right click in the
/// view lets it go (80A72(0) with no pick: 5BCDE) along the view; it flies a frame at a time (5C448 with
/// 219B8's collisions) and hits the creature, whose queued hit is cast.
#[test]
fn an_aimed_spell_flies_and_hits_a_creature() {
    let Some(mut e) = new_game() else { return };
    let creature = meet_creature(&mut e);
    give_spellbook(&mut e, damaging(2));
    cast_from_book(&mut e);
    let held = e.m.r32(HELD_MISSILE);
    assert_ne!(held, 0, "the missile is held");
    face(&mut e, creature);
    let before = health(&e.m, creature);
    let (cx, cy) = (e.m.r16(0xC_EA30) as i32 - 6, e.m.r16(0xC_EA34) as i32 - 6);
    let click = Input { right: true, at: Some((cx, cy)), ..Input::default() };
    e.turn(&click).expect("the click");
    assert_eq!(e.m.r32(HELD_MISSILE), 0, "let go");
    let mut hit = false;
    for _ in 0..40 {
        e.turn(&Input { at: Some((cx, cy)), ..Input::default() }).expect("a turn of flight");
        if health(&e.m, creature) < before {
            hit = true;
            break;
        }
    }
    assert!(hit, "the missile hit and hurt the creature (health {before})");
    for a in [0x5_C448, 0x2_19B8, 0xC_2000, 0xC_2043, 0x5_BCDE, 0x5_ABE6, 0x2_455D, 0x2_257C, 0x2_3C72, 0x9_A915] {
        assert_eq!(e.defaulted().get(&a), None, "{a:X} runs for real");
    }
}

/// A touch spell held ([195B48]) is laid on the creature activated
/// within reach (74024: 75F48), which takes it.
#[test]
fn a_held_touch_spell_is_laid_on_a_creature() {
    // whether it hurts is the spell's rolls on the game's random stream
    // (as the original's: the music chooser 77B9E re-seeds it each turn,
    // the player's hurt flash 2F3FA draws for its shake): laid at once,
    // the creature takes it; a turn later, it saves
    if new_game().is_none() {
        return;
    }
    assert!(touch_spell(0), "laid at once, the creature takes it");
    assert!(!touch_spell(1), "laid a turn later, the creature saves");
}

/// The touch spell laid on the creature after `wait` turns with it held;
/// whether it hurt.
fn touch_spell(wait: u32) -> bool {
    let Some(mut e) = new_game() else { return false };
    let creature = meet_creature(&mut e);
    let cam = e.m.r32(CAMERA);
    let p = [e.m.r32(creature + 7), e.m.r32(creature + 0xB).wrapping_sub(0x28), e.m.r32(creature + 0xF).wrapping_add(0x40)];
    set_pos(&mut e.m, cam, p);
    give_spellbook(&mut e, damaging(1));
    cast_from_book(&mut e);
    assert_ne!(e.m.r32(HELD_TOUCH), 0, "the touch spell is held");
    let before = health(&e.m, creature);
    for _ in 0..wait {
        e.turn(&Input::default()).expect("a turn");
    }
    // what the view's pick (13F4B, XnGine's 12A608 under it) would have
    // found: the creature, 40h away
    e.m.w32(daggerfall::walk::CLICK_BUF, 1);
    e.m.w32(daggerfall::walk::CLICK_BUF + 4, creature);
    e.m.w32(daggerfall::click::DISTANCE, 0x40);
    let mut h = std::mem::take(&mut e.h);
    h.answer(&mut e.m, 0x7_4024, &[creature]);
    e.h = h;
    assert_eq!(e.m.r32(HELD_TOUCH), 0, "the touch spell is used up");
    for a in [0x7_4024, 0x7_5F48, 0x5_ABE6] {
        assert_eq!(e.defaulted().get(&a), None, "{a:X} runs for real");
    }
    health(&e.m, creature) < before
}

/// The last spell cast again (5B24C, its key): paid for and cast without
/// the book.
#[test]
fn the_last_spell_is_cast_again() {
    let Some(mut e) = new_game() else { return };
    give_spellbook(&mut e, |m, r| m.r8(r + 7) == 0 && {
        let n: Vec<u8> = (0..0x20).map(|k| m.r8(r + 0x2F + k)).take_while(|&c| c != 0).collect();
        n == b"Heal"
    });
    let b = e.m.r32(PLAYER);
    e.m.w16(b + 0x7C, 1);
    cast_from_book(&mut e);
    let healed = e.m.r16(b + 0x7C);
    assert!(healed > 1, "the first cast heals");
    e.m.w16(b + 0x7C, 1);
    let points = e.m.r16(b + 0x8D);
    let again = e.input_for(&[0x1D]);
    // the key pressed until the last cast's recovery ([195D60]) is over
    for _ in 0..200 {
        e.turn(&again).expect("recast");
        e.turn(&Input::default()).expect("a turn after");
        if e.m.r16(b + 0x7C) > 1 {
            break;
        }
    }
    assert!(e.m.r16(b + 0x7C) > 1, "cast again: healed");
    assert!(e.m.r16(b + 0x8D) < points, "and paid for again");
}

/// 23EC2 as the missile code asks it (the point by value, reach 41h): a
/// listed creature 0..64h below the point and nearer than 41h across is
/// met ([195C48]); 41h away it is not.
#[test]
fn a_creature_at_a_point() {
    let Some(mut e) = new_game() else { return };
    let creature = meet_creature(&mut e);
    let cam = e.m.r32(CAMERA);
    let (x, y, z) = (e.m.r32(creature + 7), e.m.r32(creature + 0xB), e.m.r32(creature + 0xF));
    let mut h = std::mem::take(&mut e.h);
    e.m.w32(0x19_5C48, 0);
    let near = h.answer(&mut e.m, 0x2_3EC2, &[cam, x, y.wrapping_sub(0x20), z.wrapping_add(0x30)]);
    let met = e.m.r32(0x19_5C48);
    let far = h.answer(&mut e.m, 0x2_3EC2, &[cam, x, y.wrapping_sub(0x20), z.wrapping_add(0x41)]);
    // 2455D over the whole world: the floor of the dungeon's models under
    // the creature (not the default's 0, nor none: 100000)
    let floor = h.answer(&mut e.m, 0x2_455D, &[creature]);
    e.h = h;
    assert_eq!((near, met, far), (1, creature, 0));
    assert!(floor != 0 && floor != 100_000, "a floor met: {floor:x}");
}


/// Blows by the mouse as the window gives it (the button held, a flick
/// across: 12B47E's motion, 72AC7's swing, 733AD's blow): fists swung at
/// a creature within reach hurt it before long.
#[test]
fn a_mouse_swing_hurts_a_creature() {
    let Some(mut e) = new_game() else { return };
    let creature = meet_creature(&mut e);
    e.h.mouse_at_read = true;
    e.h.feed_view = true;
    let at = Some((160, 90));
    let press = Input { at, ..e.input_for(&[0x20]) };
    let drawn = |e: &Engine| e.m.r8(0x19_40D6) & 0x40 != 0;
    if !drawn(&e) {
        e.turn(&press).expect("the weapon drawn");
    }
    // Hand-to-Hand (skill 1Eh) mastered: the blows' chance (2D62F)
    let p = e.m.r32(PLAYER);
    e.m.w16(p + 0x1E * 6 + 0x9D, 100);
    let before = health(&e.m, creature);
    for n in 0..1500 {
        // within a blow's 5Ah of it, facing it, too hale for its own
        let (x, y, z) = (e.m.r32(creature + 7), e.m.r32(creature + 0xB), e.m.r32(creature + 0xF));
        for o in [e.m.r32(CAMERA), e.m.r32(PLAYER_OBJECT)] {
            set_pos(&mut e.m, o, [x, y.wrapping_sub(0x28), z.wrapping_add(0x40)]);
        }
        let p = e.m.r32(PLAYER);
        for at in [0x7C, 0x7E] {
            e.m.w16(p + at, 0x7000);
        }
        face(&mut e, creature);
        // (the camera's heading, which the blow takes, as turning keeps it:
        // the view's)
        let (cam, view) = (e.m.r32(CAMERA), e.m.r32(VIEW));
        e.m.w16(cam + 3, e.m.r16(view + 3));
        // a flick when the hand is at rest
        let dx = if e.m.r32(0x1A_4A70) == 0 && n % 2 == 0 { 60 } else { 0 };
        e.turn(&Input { at, right: true, dx, ..Input::default() }).expect("a turn");
        assert_eq!(e.m.r8(creature), 0x12, "turn {n}: the creature gone unhurt");
        if health(&e.m, creature) < before {
            println!("hurt on turn {n}: {before} to {}", health(&e.m, creature));
            return;
        }
    }
    panic!("the blows never hurt it (health {before}, weapon drawn {})", drawn(&e));
}
