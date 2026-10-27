//! The dungeon's random monsters in the Engine: 263D0 rolls its two
//! tables of creatures with 25BDD (encounter.rs, run for real) and each
//! random-monster marker (file 638Fh) takes its creature from them. A
//! constant 40h there made every one ASCR0149 ("File ascr0149.anc not
//! found in monster.bsa": the game ended when one was met).
mod common;

use daggerfall::engine::{Engine, Input, Options};
use daggerfall::machine::Machine;

const CAMERA: u32 = 0x19_5AA4;
const PLAYER_OBJECT: u32 = 0x19_5AA0;
const WORLD: u32 = 0x19_5AC4;
const DUNGEON: u32 = 0x19_5BDC;

fn objects(m: &Machine, o: u32, out: &mut Vec<u32>) {
    let mut c = m.r32(o + 0x3F);
    while c != 0 && out.len() < 100_000 {
        out.push(c);
        objects(m, c, out);
        c = m.r32(c + 0x37);
    }
}

fn random_monsters(m: &Machine) -> Vec<u32> {
    let mut all = vec![];
    objects(m, m.r32(WORLD), &mut all);
    all.into_iter().filter(|&o| m.r8(o) == 0x22 && m.r16(o + 0x1B) & 0x1F == 0xF).collect()
}

/// The new game's dungeon: its random-monster markers hold creatures of
/// the dungeon's table (or table 13h) - the tables' own bytes - not 40h.
#[test]
fn markers_take_the_dungeons_creatures() {
    let Some(img) = common::image() else { return };
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    e.turn(&Input::default()).expect("a turn in the world");
    let m = &e.m;
    let markers = random_monsters(m);
    assert!(markers.len() >= 4, "{} random-monster markers", markers.len());
    let row = |t: u32| -> Vec<u16> {
        let p = m.r32(daggerfall::encounter::TABLES + 4 * t);
        (0..20).map(|i| m.r8(p + i) as u16).collect()
    };
    let own = row(m.r8(m.r32(DUNGEON) + 0x22) as u32);
    let any = row(0x13);
    for &o in &markers {
        let k = m.r16(o + 0x13);
        assert!(own.contains(&k) || any.contains(&k), "marker {o:x}: creature {k:x} in neither table {own:x?} {any:x?} type {:x} all {:x?}", m.r8(m.r32(DUNGEON) + 0x22), markers.iter().map(|&o| (m.r16(o + 0x13), m.r8(o))).collect::<Vec<_>>());
    }
    let kinds: std::collections::BTreeSet<u16> = markers.iter().map(|&o| m.r16(o + 0x13)).collect();
    assert!(kinds.len() > 1 || !kinds.contains(&0x40), "every marker {kinds:x?}");
}

/// Standing by each random-monster marker in turn: the sweep makes its
/// creature (2599F, 78566 reading MONSTER.BSA) and the game goes on.
#[test]
fn meeting_a_random_monster_keeps_the_game() {
    let Some(img) = common::image() else { return };
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    e.turn(&Input::default()).expect("a turn in the world");
    let mut made = 0;
    for marker in random_monsters(&e.m) {
        let (x, y, z) = (e.m.r32(marker + 7), e.m.r32(marker + 0xB), e.m.r32(marker + 0xF));
        e.m.w16(marker + 0x17, 0);
        for o in [e.m.r32(CAMERA), e.m.r32(PLAYER_OBJECT)] {
            for (k, v) in [7, 0xB, 0xF].into_iter().zip([x, y.wrapping_sub(0x28), z.wrapping_add(0x200)]) {
                e.m.w32(o + k, v);
            }
        }
        for _ in 0..6 {
            // kept alive (health full, no dying's countdown [195D7C]): the
            // creature's blows aren't this test's (a death
            // runs the dying's end and the death/load screen, then the
            // intro's 3A3CE, not ported, would make a new game)
            let p = e.m.r32(0x19_5BE0);
            e.m.w16(p + 0x7C, e.m.r16(p + 0x7E));
            e.m.w32(0x19_5D7C, 0);
            e.turn(&Input::default()).unwrap_or_else(|| panic!("the game ended: {:?}", e.h.errors));
        }
        assert!(e.h.errors.is_empty(), "{:?}", e.h.errors);
        if e.m.r8(marker) == 0x12 {
            made += 1;
        }
    }
    assert!(made > 0, "no random monster was made");
}
