//! Which song plays when (the music chooser after an area or building
//! changes): 77B03 picks the song tables for the device, 77B9E chooses a
//! song by where the player is, 78463 a quest dungeon's own song.
//!
//! The device is FM (an OPL2/OPL3 MIDI driver, A002h/A009h) when [1A3F5E]
//! is set (sosez.c's init sets it); the FM tables hold the FM arrangements
//! (D1FM.HMI ..), some lists repeating one song (fm_sqr_2.hmi fills all
//! five square/tavern/folk slots).
//!
//! 77B9E draws a rand() first and gives it back to srand at the end, so the
//! game's random stream after it is a function of that one draw. Kept bug:
//! 78463 picks the General MIDI songs (d1.hmi ..) on an FM device and the FM
//! ones (d1fm.hmi ..) otherwise - its two tables are swapped.

use crate::arrive::in_area;
use crate::character::memchr;
use crate::machine::Machine;
use crate::map::climate_kind;
use crate::random::{rand, rem0, srand};

/// The song tables 77B03 points at: dungeons (15), outdoors by weather
/// (19), indoors at night (7), guild halls by faction (8), squares and
/// taverns (5), towns by night (7).
pub const DUNGEON: u32 = 0x1A_4FB0;
pub const OUTDOOR: u32 = 0x1A_4FA8;
pub const NIGHT_IN: u32 = 0x1A_4FAC;
pub const GUILD: u32 = 0x1A_4FA4;
pub const SQUARE: u32 = 0x1A_4FB4;
pub const TOWN_NIGHT: u32 = 0x1A_4FA0;
/// Set when the MIDI device is FM.
pub const FM: u32 = 0x1A_3F5E;
const MUSIC_ENABLED: u32 = 0x18_7CA8;
const AREA_KIND: u32 = 0x17_89FA;
const QUEST_DUNGEON_FLAG: u32 = 0x19_62A1;
const WORLD: u32 = 0x19_5AC4;
const REGION_BYTE: u32 = 0x19_6268;
const CLOCK: u32 = 0x19_5BF4;
const DAYTIME: u32 = 0x19_6280;
const CAMERA: u32 = 0x19_5AA4;
const LOCATION: u32 = 0x19_5BDC;
const WEATHER: u32 = 0x19_5E2A;
const BUILDING_SEED: u32 = 0x19_5F5E;
const NIGHT_INSIDE: u32 = 0x19_5C78;
const BUILDING: u32 = 0x19_5A9C;
const GUILD_CLOSED: u32 = 0x19_6263;
const GUILD_FACTIONS: u32 = 0x17_89E8;
const GUILD_FACTIONS2: u32 = 0x17_89F0;
const QUEST_IDS: u32 = 0x18_7894;
const QUEST_GM: u32 = 0x18_78AC;
const QUEST_FM: u32 = 0x18_78D4;

/// The single songs 77B9E names (GM, FM).
const SHOP: (u32, u32) = (0x17_67E4, 0x17_66F9);
const MAGE_ODD: (u32, u32) = (0x17_67EE, 0x17_67FA);
const MAGE_EVEN: (u32, u32) = (0x17_6807, 0x17_67FA);
const DEFAULT: (u32, u32) = (0x17_6813, 0x17_681A);
const GUILD_OTHER: (u32, u32) = (0x17_6823, 0x17_682A);
const TEMPLE: (u32, u32) = (0x17_6833, 0x17_683A);

/// 6974E (src/sound.rs play_music) is the one callee; the generator stubs
/// it and logs the name, a front end plays it.
pub trait MusicHooks {
    fn play(&mut self, m: &mut Machine, name: u32);
}

/// 77B03: point the song tables at the FM or the General MIDI lists.
pub fn set_tables(m: &mut Machine) {
    let t: [(u32, u32, u32); 6] = [
        (DUNGEON, 0x18_77A0, 0x18_76AC),
        (OUTDOOR, 0x18_77DC, 0x18_76E8),
        (NIGHT_IN, 0x18_7828, 0x18_7734),
        (GUILD, 0x18_7844, 0x18_7750),
        (SQUARE, 0x18_7864, 0x18_7770),
        (TOWN_NIGHT, 0x18_7878, 0x18_7784),
    ];
    let fm = m.r8(FM) != 0;
    for (at, f, g) in t {
        m.w32(at, if fm { f } else { g });
    }
}

/// 78463: the song of the quest dungeon the world is (its +1Fh dword's
/// high word among the ten ids at 187894), or 0. The tables are swapped
/// (see the module doc).
pub fn quest_song(m: &Machine) -> u32 {
    let id = (m.r32(m.r32(WORLD) + 0x1F) >> 16) as u16;
    for i in 0..10 {
        if id == m.r16(QUEST_IDS + 2 * i) {
            let table = if m.r8(FM) != 0 { QUEST_GM } else { QUEST_FM };
            return m.r32(table + 4 * i);
        }
    }
    0
}

fn pick(m: &Machine, s: (u32, u32)) -> u32 {
    if m.r8(FM) == 0 { s.0 } else { s.1 }
}

/// `table[rand() % n + skip]` (a signed remainder of a 15-bit draw).
fn draw(m: &mut Machine, table: u32, n: i32, skip: u32) -> u32 {
    let i = rem0(rand(m) as i32, n) as u32;
    m.r32(m.r32(table) + 4 * i + skip)
}

/// The outdoor weather switch (two copies in the original, 77D3E and
/// 77EB2, the same cases): the weather byte of the climate's terrain kind;
/// above 6 (snow storms, flagged 80h) nothing plays.
fn weather_song(m: &mut Machine, h: &mut impl MusicHooks, kind: u32) {
    let name = match m.r8(WEATHER + kind) {
        0 => draw(m, OUTDOOR, 7, 0),
        1 => draw(m, OUTDOOR, 9, 0),
        2 | 3 | 6 => draw(m, OUTDOOR, 5, 0x1C),
        4 => draw(m, OUTDOOR, 3, 0x30),
        5 => draw(m, OUTDOOR, 3, 0x3C),
        _ => return,
    };
    h.play(m, name);
}

fn camera_in_area(m: &Machine) -> bool {
    let cam = m.r32(CAMERA);
    in_area(m, m.r32(cam + 7), m.r32(cam + 0xF))
}

/// 77B9E: choose and play the song for where the player is (nothing while
/// [187CA8] is clear). Its own rand() is drawn first and given to srand at
/// the end.
///
/// - A dungeon (area kind 3): the palace song (the outdoor table's 11th)
///   in a quest dungeon flagged at [1962A1], else the dungeon's quest song
///   (78463), else one of 15 dungeon songs seeded by the region byte and
///   the world's +1Bh word.
/// - Outdoors (kind 1), seeded by the day: at night ([196280] clear) one
///   of the 7 town-night songs; by day the weather switch, or in a town of
///   kind 4 or above 9 the town-night songs again.
/// - Inside, seeded by [195F5E]: at night ([195C78]) one of 7 night songs;
///   else by the building's kind - shops, the mages' guild (kind 0Bh,
///   faction 28h), guild halls by faction (kind 0Eh), squares and taverns
///   by the day (0Fh), temples (10h), the default song otherwise.
pub fn choose(m: &mut Machine, h: &mut impl MusicHooks) {
    if m.r8(MUSIC_ENABLED) == 0 {
        return;
    }
    let saved = rand(m);
    match m.r8(AREA_KIND) {
        3 => {
            if m.r8(QUEST_DUNGEON_FLAG) != 0 {
                let name = m.r32(m.r32(OUTDOOR) + 0x28);
                h.play(m, name);
            } else {
                let q = quest_song(m);
                if q != 0 {
                    h.play(m, q);
                } else {
                    let w = m.r16(m.r32(WORLD) + 0x1B) as u32;
                    srand(m, ((m.r8(REGION_BYTE) as u32) << 8) ^ w);
                    let name = draw(m, DUNGEON, 15, 0);
                    h.play(m, name);
                }
            }
        }
        1 => {
            let kind = climate_kind(m);
            srand(m, m.r32(CLOCK) / 0x5A0);
            if m.r8(DAYTIME) == 0 {
                let name = draw(m, TOWN_NIGHT, 7, 0);
                h.play(m, name);
            } else {
                let normal_town = |m: &Machine| {
                    let k = m.r8(m.r32(LOCATION) + 0x22);
                    k != 4 && k <= 9
                };
                if !camera_in_area(m) || normal_town(m) {
                    weather_song(m, h, kind);
                } else if camera_in_area(m) && {
                    let k = m.r8(m.r32(LOCATION) + 0x22);
                    k == 4 || k >= 9
                } {
                    let name = draw(m, TOWN_NIGHT, 7, 0);
                    h.play(m, name);
                } else {
                    weather_song(m, h, kind);
                }
            }
        }
        _ => {
            srand(m, m.r16(BUILDING_SEED) as u32);
            if m.r32(NIGHT_INSIDE) != 0 {
                let name = draw(m, NIGHT_IN, 7, 0);
                h.play(m, name);
                srand(m, saved);
                return;
            }
            let b = m.r32(BUILDING);
            let kind = m.r8(b + 0x18);
            let name = match kind {
                0 | 2 | 3 | 5..=0xA | 0xC | 0xD => pick(m, SHOP),
                0xB => {
                    if m.r16(b + 0x12) == 0x28 {
                        if rand(m) & 1 != 0 { pick(m, MAGE_ODD) } else { pick(m, MAGE_EVEN) }
                    } else {
                        pick(m, DEFAULT)
                    }
                }
                0xE => {
                    if m.r8(GUILD_CLOSED) != 0 {
                        pick(m, GUILD_OTHER)
                    } else {
                        let faction = m.r16(b + 0x12) as u8;
                        let hit = memchr(m, GUILD_FACTIONS, faction, 8);
                        let idx = if hit != 0 {
                            Some(hit.wrapping_sub(GUILD_FACTIONS))
                        } else {
                            let hit = memchr(m, GUILD_FACTIONS2, faction, 8);
                            (hit != 0).then(|| hit.wrapping_sub(GUILD_FACTIONS2))
                        };
                        match idx {
                            Some(i) => m.r32(m.r32(GUILD).wrapping_add(i.wrapping_mul(4))),
                            None => pick(m, GUILD_OTHER),
                        }
                    }
                }
                0xF => {
                    let i = (m.r32(CLOCK) / 0x5A0) % 5;
                    m.r32(m.r32(SQUARE) + 4 * i)
                }
                0x10 => {
                    rand(m);
                    pick(m, TEMPLE)
                }
                _ => pick(m, DEFAULT),
            };
            h.play(m, name);
        }
    }
    srand(m, saved);
}
