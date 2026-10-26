//! Picking in the Engine: what the last frame drew at a screen point
//! (XnGine's 12A608, xnpick.rs) through engsupp.c's 13F4B (pick.rs), and
//! the click handlers it leads to; a creature's animation state (62700)
//! by address.
mod common;

use daggerfall::engine::{Engine, Input, Options};

/// 13F4B's buffer: +0 flags (bit 0 found, 1 a flat, 2 a model), +4 the
/// object.
const OUT: u32 = 0x3E_DF00;

fn new_game() -> Option<Engine> {
    let img = common::image()?;
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    e.turn(&Input::default()).expect("a turn in the world");
    Some(e)
}

/// The new game's first frame drew the dungeon: the middle of the view
/// is one of its models (a block's or a 6/20h object's), found among the
/// objects about the camera; 12A608 answers the span's surface record,
/// whose second dword is that model.
#[test]
fn the_view_picks_the_dungeons_model() {
    let Some(mut e) = new_game() else { return };
    let mut h = std::mem::take(&mut e.h);
    let rec = h.answer(&mut e.m, 0x12_A608, &[0xA0, 0x40]);
    assert!(rec != 0, "nothing drawn at the view's middle");
    let found = h.answer(&mut e.m, 0x1_3F4B, &[0xA0, 0x40, OUT]);
    e.h = h;
    let flags = e.m.r8(OUT);
    assert_eq!(found & 1, 1, "13F4B found nothing (flags {flags:x})");
    assert_eq!(flags & 5, 5, "not a model: flags {flags:x}");
    let o = e.m.r32(OUT + 4);
    assert!(matches!(e.m.r8(o), 6 | 0x20 | 0x2B | 0x38), "object {o:x} of kind {:x}", e.m.r8(o));
    assert!(e.h.errors.is_empty(), "{:?}", e.h.errors);
}

/// Every row of the view answers (a surface, a flat or nothing) without
/// running off: the S-buffer the frame left is whole.
#[test]
fn every_row_of_the_view_answers() {
    let Some(mut e) = new_game() else { return };
    let mut h = std::mem::take(&mut e.h);
    let mut hits = 0;
    for y in (0..0x90).step_by(8) {
        for x in (0..0x140).step_by(16) {
            if h.answer(&mut e.m, 0x12_A608, &[x, y]) != 0 {
                hits += 1;
            }
            assert!(!e.m.bounded() && !e.m.latched(), "({x}, {y}) stopped");
        }
    }
    e.h = h;
    assert!(hits > 100, "{hits} points drew something");
}

/// 62700 by address sets a creature's animation state (ai::act): the
/// first free creature of the frame takes it.
#[test]
fn a_creatures_animation_by_address() {
    let Some(mut e) = new_game() else { return };
    let m = &mut e.m;
    let world = m.r32(0x19_5AC4);
    let o = daggerfall::object::create_child(m, world, 0, 0x47 + 0x200).expect("a creature");
    m.w8(o, 0x12);
    m.w8(o + 0x8A, 3);
    m.w8(o + 0x2D5, 0xFF);
    m.w32(0x19_9D74, 0);
    let mut h = std::mem::take(&mut e.h);
    let r = h.answer(&mut e.m, 0x6_2700, &[o, 0, 0x30]);
    e.h = h;
    assert_eq!(r, 1, "the state not taken");
    assert_eq!((e.m.r8(o + 0x23F), e.m.r8(o + 0x2D5)), (0x30, 0x30));
    assert_eq!(e.m.r32(0x19_9D74), 1, "the frame's one taken");
}
