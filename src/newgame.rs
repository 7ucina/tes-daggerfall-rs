//! init.c's new game: the player's object tree (5069B), a fresh world
//! (4F47C), a new character's derived figures (50220 with 50344, and
//! 80E34's running speed), the start position (4F4B7), and the reset of
//! the world after a game ends (50E3F).
//!
//! The intro's screens around them (3A3CE: picking the province, class,
//! the questionnaire and the custom class) stay presentation; what they
//! decide reaches these routines through the player record ([195BE0]) and
//! the class record ([195BEC]).

use crate::calendar::{split_clock, CLOCK};
use crate::cstring::memset_at;
use crate::disk::{copy_file, sprintf_at};
use crate::enter::{self, EnterHooks, OUTDOORS, PLAYER, PLAYER_ENTITY, PLAYER_OBJECT, WORLD};
use crate::factiontxt::{self, FactionLoadHooks};
use crate::machine::Machine;
use crate::map;
use crate::object::{self, create_child, delete_children, delete_tree};
use crate::random::range;

const INIT_C: u32 = 0x17_5040;
/// The class record of the player's career.
pub const CLASS: u32 = 0x19_5BEC;
/// The camera's object (kind 5) under the player's entity.
const CAMERA_OBJECT: u32 = 0x19_5A98;
/// The four inventory containers (kind 34h, numbered 0..3 at +1Bh), then
/// the other five slots (5..8) the player object keeps.
const SLOTS: [(u32, u16); 8] = [
    (0x19_59D8, 0),
    (0x19_59DC, 1),
    (0x19_59E0, 2),
    (0x19_59E4, 3),
    (0x19_59EC, 5),
    (0x19_59F0, 6),
    (0x19_59F4, 7),
    (0x19_59F8, 8),
];
/// Where the main loop notes how far a reset got (the original's crash
/// reports show it).
const STAGE: u32 = 0x18_DBFC;
/// XnGine's camera position (x, y, z).
const XN_CAMERA: u32 = 0xC_23C4;
/// The run speed 80E34 leaves (negative, 24.8).
const RUN_SPEED: u32 = 0x19_5A8C;
/// 50344's table of eight weights (24.8), picked by the class's +4 bits 10..12.
pub(crate) const WEIGHTS: u32 = 0x17_88D3;

/// What a new game reaches that is not ported: entering and leaving
/// (EnterHooks, whose `call` also takes 4F3F6 the character screen, 728D2
/// the weapon pictures, 9A6D0/9A663 setting and testing a world flag,
/// 86794 loading a dungeon, 28C72) and FACTION.TXT's error box.
pub trait NewGameHooks: EnterHooks + FactionLoadHooks {}

impl<T: EnterHooks + FactionLoadHooks> NewGameHooks for T {}

/// 5069B: the player's objects under `root` (the world): the entity
/// (kind 4, [195AA4]) at the origin, the camera (5) under it 4Bh above
/// its feet, the player object (3, [195AA0]: the record [195BE0] at +47h,
/// the class [195BEC] at +277h) with its slots (34h) 0..3 and 5..8, the
/// spell list (10h, [195A00]), the 17h object ([1959B4]: its three words
/// at [195BF8]), the 18h and 19h blocks ([1959B0], [195A04]).
pub fn player_tree(m: &mut Machine, root: u32) -> Option<()> {
    let ent = create_child(m, root, 0, 0)?;
    m.w32(PLAYER_ENTITY, ent);
    m.w8(ent, 4);
    m.w16(ent + 0x15, 3);
    m.w32(ent + 7, 0);
    m.w32(ent + 0xB, 0);
    m.w32(ent + 0xF, 0);
    let cam = create_child(m, ent, 0, 0)?;
    m.w32(CAMERA_OBJECT, cam);
    m.w8(cam, 5);
    m.w16(cam + 0x15, 2);
    m.w32(cam + 7, m.r32(ent + 7));
    m.w32(cam + 0xB, m.r32(ent + 0xB).wrapping_sub(0x4B));
    m.w32(cam + 0xF, m.r32(ent + 0xB));
    let p = create_child(m, ent, 0, 0x27A)?;
    m.w32(PLAYER_OBJECT, p);
    m.w8(p, 3);
    m.w16(p + 0x15, 3);
    let rec = p + 0x47;
    m.w32(PLAYER, rec);
    m.w32(CLASS, p + 0x277);
    m.w16(p + 0xCA, 1);
    m.w8(rec + 0x82, 2);
    m.w8(rec + 0x1FA, 200);
    for (at, n) in SLOTS {
        let s = create_child(m, p, 0, 0)?;
        m.w32(at, s);
        m.w8(s, 0x34);
        m.w16(s + 0x15, 3);
        m.w16(s + 0x1B, n);
    }
    let spells = create_child(m, p, 0, 0)?;
    m.w32(0x19_5A00, spells);
    m.w8(spells, 0x10);
    m.w16(spells + 0x15, 3);
    let o = create_child(m, p, 0, 6)?;
    m.w32(0x19_59B4, o);
    m.w8(o, 0x17);
    m.w16(o + 0x15, 3);
    let words = o + 0x47;
    m.w32(0x19_5BF8, words);
    m.w16(words, 0x7F02);
    m.w16(words + 2, 0x7F);
    m.w16(words + 4, 0x80);
    for (at, kind, size) in [(0x19_59B0, 0x18, 0xBC0), (0x19_5A04, 0x19, 0x326)] {
        let b = create_child(m, p, 0, size)?;
        m.w32(at, b);
        m.w8(b, kind);
        m.w16(b + 0x15, 3);
    }
    Some(())
}

/// 4F47C: a fresh world: the object system started (8D8CC), the world
/// kept at [195AD0], the player's objects (5069B), the inventory window's
/// first tab (922CA) and the clock's fields (4B0C3).
pub fn new_world(m: &mut Machine) -> Option<()> {
    object::init(m)?;
    m.w32(0x19_5AD0, m.r32(WORLD));
    player_tree(m, m.r32(WORLD))?;
    crate::invwin::first_tab(m);
    split_clock(m);
    Some(())
}

/// 80E34: the run speed from the player's +20h and +2Ch attributes and the
/// +AFh percentage: ((a + b) / 2 + 50), plus that percent of it, negated,
/// 24.8.
pub fn run_speed(m: &mut Machine) {
    let p = m.r32(PLAYER);
    let a = m.r16(p + 0x2C) as i16 as i32;
    let b = m.r16(p + 0x20) as i16 as i32;
    let v = (b + a) / 2 + 0x32;
    let pct = (m.r16(p + 0xAF) as i16 as i32).wrapping_mul(v) / 100;
    m.w32(RUN_SPEED, (v.wrapping_add(pct).wrapping_neg() << 8) as u32);
}

/// 50344: the player's +8Fh and +8Dh words: its +22h attribute times the
/// class's weight (one of eight, by the class's +4 bits 10..12), 24.8
/// (rounded toward zero).
pub fn carry_weight(m: &mut Machine, p: u32, class: u32) {
    let k = (m.r16(class + 4) as u32 >> 10) & 7;
    let w = m.r16(WEIGHTS + 2 * k) as i16 as i32;
    let v = (m.r16(p + 0x22) as i16 as i32).wrapping_mul(w) / 256;
    m.w16(p + 0x8F, v as u16);
    m.w16(p + 0x8D, v as u16);
}

/// 50220: a new character's derived figures: the character screen (4F3F6),
/// the run speed (80E34), the map saves copied from "<save root>MAPS" to
/// the save root (6CEFC), +9Bh = (+20h + +28h) * 64, health +7Ch: the
/// class's +34h plus 25, plus a roll of 1..+34h for each level past the
/// first (+81h), kept in +7Eh and +5Ch; 50344; +1DDh = 1, +1DFh = 2; the
/// weapon pictures (728D2).
pub fn finish_character(m: &mut Machine, h: &mut impl NewGameHooks) -> Option<()> {
    h.call(m, 0x4_F3F6, &[]);
    run_speed(m);
    sprintf_at(m, INIT_C, 0x202, 0x19_03A4, 0x17_5313, &[0x19_17E4])?;
    copy_file(m, 0x1A_5B88, 0x19_03A4, 0x19_17E4)?;
    let (p, class) = (m.r32(PLAYER), m.r32(CLASS));
    let sum = m.r16(p + 0x20).wrapping_add(m.r16(p + 0x28));
    m.w16(p + 0x9B, sum << 6);
    let die = m.r8(class + 0x34);
    m.w16(p + 0x7C, die as u16 + 0x19);
    let mut level = 1;
    while level < m.r8(p + 0x81) as i32 {
        let roll = range(m, 1, die as i32)?;
        m.w16(p + 0x7C, m.r16(p + 0x7C).wrapping_add(roll as u16));
        level += 1;
    }
    m.w16(p + 0x7E, m.r16(p + 0x7C));
    m.w32(p + 0x5C, m.r16(p + 0x7E) as i16 as i32 as u32);
    carry_weight(m, p, class);
    m.w16(p + 0x1DD, 1);
    m.w16(p + 0x1DF, 2);
    h.call(m, 0x7_28D2, &[]);
    Some(())
}

/// 4F4B7: put a new character in the world: no location yet, a dungeon
/// start ([195C50] = 'd') or a town one, region [1A5C2B] made current
/// (1FF3F), and the player moved to location [1A5BDC] (876AD, outdoors
/// state 1 either way; a dungeon start then sets the world's flag 8 and
/// loads the dungeon: 86794, 28C72, the flag 6 kept if set). XnGine's
/// camera goes to the entity; health +7Ch back to the full +7Eh.
pub fn start_position(m: &mut Machine, h: &mut impl NewGameHooks) -> Option<()> {
    let world = m.r32(WORLD);
    m.w16(world + 0x1B, 0xFFFF);
    let dungeon = m.r8(0x19_5C50) == b'd';
    m.w8(OUTDOORS, if dungeon { 3 } else { 1 });
    // [196268] and [195B30] are set here and again by 1FF3F
    let region = m.r8(0x1A_5C2B);
    map::change_region(m, h, region as u32);
    m.w32(0x12_DE00, 10000);
    let loc = m.r32(0x1A_5BDC);
    enter::relocate(m, h, region as u32, 1, loc, 0)?;
    if dungeon {
        let world = m.r32(WORLD);
        h.call(m, 0x9_A6D0, &[world, 8]);
        crate::arrive::load_dungeon(m, h, 0xFFFF_FFFF)?;
        crate::keep::load_automap(m)?;
        let world = m.r32(WORLD);
        if h.call(m, 0x9_A663, &[world, 6]) != 0 {
            h.call(m, 0x9_A6D0, &[world, 6]);
        }
    }
    let pe = m.r32(PLAYER_ENTITY);
    m.w32(XN_CAMERA, m.r32(pe + 7));
    m.w32(XN_CAMERA + 8, m.r32(pe + 0xF));
    m.w32(XN_CAMERA + 4, m.r32(pe + 0xB));
    m.w8(0x19_5E7F, 0);
    let p = m.r32(PLAYER);
    m.w16(p + 0x7C, m.r16(p + 0x7E));
    Some(())
}

/// 50E3F: the world made new after a game ends: the area left (86D37, if
/// in one), the quest roots' children deleted (8DA1C), the player's
/// objects deleted and made again (8DA91, 5069B), the character's figures
/// (50220), the window's first tab (922CA), the world flag 8, the clock back to
/// its start (7EC2Ah minutes, kept at [195998] too), FACTION.TXT afresh (1B69D), the 62 regions' +4Eh
/// words rolled 750..1250, two tables cleared, no creatures about. The
/// stage word [18DBFC] notes 500..505 on the way. None where the original
/// faults or the faction file ends the game.
pub fn reset_world(m: &mut Machine, h: &mut impl NewGameHooks) -> Option<()> {
    let here = m.r16(m.r32(WORLD) + 0x1B) as u32;
    if here != 0xFFFF {
        enter::leave(m, h, here)?;
    }
    delete_children(m, m.r32(0x19_59A8))?;
    m.w32(STAGE, 500);
    delete_tree(m, m.r32(PLAYER_ENTITY))?;
    player_tree(m, m.r32(WORLD))?;
    m.w32(STAGE, 501);
    finish_character(m, h)?;
    m.w32(STAGE, 502);
    crate::invwin::first_tab(m);
    m.w32(STAGE, 503);
    m.w8(0x19_40D8, m.r8(0x19_40D8) | 8);
    m.w32(CLOCK, 0x7_EC2A);
    m.w32(0x19_5998, m.r32(CLOCK));
    m.w32(STAGE, 504);
    factiontxt::load_text(m, h)?;
    m.w32(STAGE, 505);
    for k in 0..0x3E {
        let v = range(m, 0, 500)? + 0x2EE;
        m.w16(0x18_F092 + k * 0x50, v as u16);
    }
    memset_at(m, 0x18_DE14, 0, 0x30, INIT_C, 0x353, 0x30);
    memset_at(m, 0x19_0504, 0, 0x200, INIT_C, 0x354, 0x200);
    m.w32(0x19_5B14, 0);
    Some(())
}
