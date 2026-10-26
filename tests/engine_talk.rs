//! The Engine starts a conversation for real: 15674 (talk.rs: refusals,
//! the disposition, then 14AE8, the conversation, converse.rs) puts the
//! game in mode 0Ch, and the frame's conversation screen 14EA8
//! (talkscreen.rs) draws the TALK pictures; escape ends it. The click that
//! leads there (75EA2 -> 751DB -> 756C6) is the pick's, planted here as
//! the movement tests plant theirs.
mod common;

use daggerfall::engine::{Engine, Input, Options};
use daggerfall::machine::Machine;

const MODE: u32 = 0x19_6274;
const SCREEN: u32 = 0x14_3550;
const CAMERA: u32 = 0x19_5AA4;
const PLAYER_OBJECT: u32 = 0x19_5AA0;
const WORLD: u32 = 0x19_5AC4;
const CREATURES: u32 = 0x19_0504;
const CREATURE_COUNT: u32 = 0x19_5B14;
/// The careers' tongue (skill, tongue) words.
const TONGUES: u32 = 0x17_9ACC;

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

/// A creature made from its marker and listed (as engine_move.rs's).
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
        if e.m.r8(marker) == 0x12 && listed {
            return marker;
        }
    }
    panic!("no creature stays")
}

/// The faction tree's nodes ([19672C]; +54h first child, +50h next).
fn factions(m: &Machine) -> Vec<u32> {
    fn walk(m: &Machine, mut f: u32, out: &mut Vec<u32>) {
        while f != 0 && out.len() < 10_000 {
            out.push(f);
            walk(m, m.r32(f + 0x54), out);
            f = m.r32(f + 0x50);
        }
    }
    let mut out = vec![];
    walk(m, m.r32(0x19_672C), &mut out);
    out
}

fn cstr(m: &Machine, mut a: u32) -> String {
    let mut s = String::new();
    while m.r8(a) != 0 {
        s.push(m.r8(a) as char);
        a += 1;
    }
    s
}

/// A picture file's nonzero bytes on the screen where it says: (same, of).
/// A file of 64000 bytes is a whole screen, headerless.
fn on_screen(shown: &[u8], pic: &[u8]) -> (usize, usize) {
    if pic.len() == 64000 {
        let drawn: Vec<usize> = (0..64000).filter(|&i| pic[i] != 0).collect();
        return (drawn.iter().filter(|&&i| shown[i] == pic[i]).count(), drawn.len());
    }
    let w16 = |i: usize| u16::from_le_bytes([pic[i], pic[i + 1]]) as usize;
    let (x0, y0, w, h) = (w16(0), w16(2), w16(4), w16(6));
    let (mut same, mut drawn) = (0, 0);
    for y in 0..h {
        for x in 0..w {
            let c = pic[0xC + y * w + x];
            if c != 0 && x0 + x < 320 && y0 + y < 200 {
                drawn += 1;
                same += (shown[(y0 + y) * 320 + x0 + x] == c) as usize;
            }
        }
    }
    (same, drawn)
}

/// A creature of a career that speaks the common tongue (skill 1) talked
/// to: the conversation opens (mode 0Ch, the person noted), its screen
/// draws the first TALK picture, and escape closes it.
#[test]
fn talking_to_a_creature_opens_the_conversation() {
    let Some(mut e) = new_game() else { return };
    let creature = meet_creature(&mut e);
    let career = (0..0x2B).find(|&c| e.m.r16(TONGUES + c * 4) == 1).expect("a career speaking the common tongue");
    let block = creature + 0x47;
    e.m.w8(block + 0x43, career as u8);
    // of a social group (type 2, 7 or 9, not the guards' group 4) the
    // player stands well with: the greeting (18ACE) refuses when the
    // standing is under its roll of -10..5, and 50 is over every roll
    let group = factions(&e.m)
        .into_iter()
        .find(|&f| matches!(e.m.r8(f), 2 | 7 | 9) && e.m.r8(f + 0x36) != 4)
        .expect("a social group");
    e.m.w16(group + 0x1D, 50);
    e.m.w16(block + 0x227, e.m.r16(group + 0x21));
    let mut h = std::mem::take(&mut e.h);
    // 756C6, plain talk: no quest event takes it (a creature makes no
    // offer), so 15674 starts the talk
    h.answer(&mut e.m, 0x7_56C6, &[creature]);
    e.h = h;
    assert_eq!(e.m.r32(daggerfall::talk::TALKED_TO), creature, "the person talked to");
    assert_eq!(e.m.r8(MODE), 0xC, "the conversation opens");
    e.turn(&Input::default()).expect("a turn with the conversation up");
    assert_eq!(e.m.r8(MODE), 0xC, "the conversation stays up");
    let at = e.m.r32(SCREEN) as usize;
    let shown = e.m.mem[at..at + 64000].to_vec();
    let name = cstr(&e.m, 0x17_03C9).to_uppercase();
    let exe = daggerfall::exe::Image::path();
    let pic = std::fs::read(exe.parent().unwrap().join("ARENA2").join(&name)).unwrap_or_else(|x| panic!("{name}: {x}"));
    let (same, drawn) = on_screen(&shown, &pic);
    // the face, the log and the lists drawn over it
    assert!(drawn > 0 && same * 10 >= drawn * 8, "{name} on the screen: {same} of {drawn}");
    e.turn(&Input { keys: vec![0x01], ..Input::default() }).expect("escape");
    e.turn(&Input::default()).expect("a turn after");
    assert_eq!(e.m.r8(MODE), 0, "escape ends the conversation");
    for a in [0x7_56C6, 0x1_5674, 0x1_4EA8] {
        assert_eq!(e.defaulted().get(&a), None, "{a:X} runs for real");
    }
}

/// A person (kind 8) talked to: 15674 asks 59973 (person.rs) for its
/// block - the name 8B48B gives, the faction its +47h word names - and
/// the conversation opens on it.
#[test]
fn talking_to_a_person_reads_its_block() {
    let Some(mut e) = new_game() else { return };
    let person = meet_creature(&mut e);
    let group = factions(&e.m)
        .into_iter()
        .find(|&f| matches!(e.m.r8(f), 2 | 7 | 9) && e.m.r8(f + 0x36) != 4)
        .expect("a social group");
    e.m.w16(group + 0x1D, 50);
    let id = e.m.r16(group + 0x21);
    e.m.w8(person, 8);
    e.m.w16(person + 0x47, id);
    let mut h = std::mem::take(&mut e.h);
    h.answer(&mut e.m, 0x7_56C6, &[person]);
    e.h = h;
    let block = daggerfall::person::BLOCK;
    assert_eq!(e.m.r32(daggerfall::talk::TALKED_TO), person, "the person talked to");
    assert_eq!(e.m.r16(block + 0x227), id, "the person's faction");
    assert!(!cstr(&e.m, block).is_empty(), "the person's name");
    assert_eq!(e.m.r8(MODE), 0xC, "the conversation opens");
    assert_eq!(e.defaulted().get(&0x5_9973), None, "59973 runs for real");
}
