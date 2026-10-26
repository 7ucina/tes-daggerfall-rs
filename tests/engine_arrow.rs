//! The player's bow in the Engine: an arrow loosed (73980) flies frame
//! by frame (830C7's record 3E6h: 73B3E, attack::arrow_flight, with
//! 219B8's collisions and C2043's steps) and strikes the creature it
//! reaches, which is given the arrow (972C7) as the arrow goes (7D6EA).
mod common;

use daggerfall::engine::{Engine, Input, Options};
use daggerfall::frame::ByCall;
use daggerfall::machine::Machine;

#[allow(dead_code)]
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

/// The arrows (kind 2, model 3E6h) directly below `o`, and their count.
fn arrows_under(m: &Machine, o: u32) -> (u32, u32) {
    let (mut n, mut count) = (0, 0);
    let mut c = m.r32(o + 0x3F);
    while c != 0 && n < 1000 {
        if m.r8(c) == 2 && m.r16(c + 0x1D) == 0x3E6 {
            count += m.r8(c + 0x78) as u32;
        }
        n += 1;
        c = m.r32(c + 0x37);
    }
    (n, count)
}

#[test]
fn a_loosed_arrow_flies_and_strikes_a_creature() {
    let Some(mut e) = new_game() else { return };
    let creature = meet_creature(&mut e);
    // a quiver of ten
    let player = e.m.r32(PLAYER_OBJECT);
    let quiver = daggerfall::object::create_child(&mut e.m, player, 0, 0x6B).expect("a quiver");
    e.m.w8(quiver, 2);
    e.m.w16(quiver + 0x1D, 0x3E6);
    e.m.w16(quiver + 0x1B, 0);
    e.m.w8(quiver + 0x78, 10);
    face(&mut e, creature);
    e.turn(&Input::default()).expect("a turn facing it");
    let cam = e.m.r32(CAMERA);
    let h = daggerfall::text::heading(&e.m, e.m.r32(cam + 7), e.m.r32(cam + 0xF), e.m.r32(creature + 7), e.m.r32(creature + 0xF))
        .expect("a heading");
    e.m.w16(cam + 1, 0);
    e.m.w16(cam + 3, h as u16);
    let (_, before) = arrows_under(&e.m, creature);
    let mut hk = std::mem::take(&mut e.h);
    daggerfall::attack::loose_arrow(&mut e.m, &mut ByCall::new(&mut hk)).expect("loosed");
    e.h = hk;
    assert_eq!(e.m.r8(quiver + 0x78), 9, "one arrow used");
    let mut given = false;
    for _ in 0..60 {
        e.turn(&Input::default()).expect("a turn of flight");
        if arrows_under(&e.m, creature).1 > before {
            given = true;
            break;
        }
    }
    assert!(given, "the arrow reached the creature, which keeps it");
    for a in [0x7_3B3E, 0x2_19B8, 0xC_2043] {
        assert_eq!(e.defaulted().get(&a), None, "{a:X} runs for real");
    }
}
