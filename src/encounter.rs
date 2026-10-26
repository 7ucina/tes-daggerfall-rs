//! The random encounter's creature (25BDD) and what it asks: the
//! climate's class 1FFF1, the building a point is in 7DF35 and whether a
//! point is inside the current location's map 86560. 263D0 (arrive.rs)
//! rolls the dungeon's two tables of creatures with it: a dungeon's
//! random-monster markers (638Fh) take their kind from those.

use crate::machine::Machine;
use crate::random::range;

/// The area kind: 3 in a dungeon, 1 in a town.
pub const AREA: u32 = 0x17_89FA;
/// The player's camera object (its point at +7/+0Bh/+0Fh, parent +43h).
pub const CAMERA: u32 = 0x19_5AA4;
/// The player (level at +81h).
pub const PLAYER: u32 = 0x19_5BE0;
/// The dungeon's record (+22h its type, +2Bh its buildings).
pub const DUNGEON: u32 = 0x19_5BDC;
/// The current location's map record (or 0).
pub const LOCATION: u32 = 0x19_6A80;
/// The climate (a byte; E8h the ocean).
pub const CLIMATE: u32 = 0x19_627B;
/// Night (nonzero).
pub const NIGHT: u32 = 0x19_9808;
/// A pointer to the settings word (bit 4: no creatures 0Ah, 1Dh, 2Ah).
pub const SETTINGS: u32 = 0x19_5BF8;
/// Nonzero: no creatures 12h or 17h in town.
pub const TOWN_LIMIT: u32 = 0x19_6280;
/// The climates' classes (a byte per climate).
pub const CLASSES: u32 = 0x17_9D74;
/// The encounter tables: a pointer per table to 20 creature bytes.
pub const TABLES: u32 = 0x17_A780;

/// How many draws the port tries before giving up on a table every one
/// of whose reachable entries is refused (the original draws for ever);
/// harness/gen_encounter.py stops the original at the same visit of the
/// loop's head 25BFC, counted afresh at each call. (No window of the
/// game's own tables is all refused, so only a garbage table reaches it.)
pub const DRAWS: u32 = 0x400;

/// 1FFF1: the climate's class.
pub fn climate_class(m: &Machine) -> u32 {
    m.r8(CLASSES + m.r8(CLIMATE) as u32) as u32
}

/// 86560(x, z): the point inside the location's map (its +4 low 25 bits
/// the west edge, +8 low 24 the south, +8 bits 24-27 and 28-31 its width
/// and depth in 1000h), unsigned, and the map not flagged (+7 bit 80h).
pub fn in_location(m: &Machine, x: u32, z: u32) -> bool {
    let l = m.r32(LOCATION);
    let west = m.r32(l + 4) & 0x1FF_FFFF;
    if west > x || west.wrapping_add(((m.r32(l + 8) << 4) >> 28) << 12) <= x {
        return false;
    }
    let south = m.r32(l + 8) & 0xFF_FFFF;
    if south > z || south.wrapping_add((m.r32(l + 8) >> 28) << 12) <= z {
        return false;
    }
    m.r8(l + 7) & 0x80 == 0
}

/// 7DF35(o): the building record (the dungeon's +2Bh + 1Ah per index)
/// of the first object up from `o` (by +43h) that is the world (kind 1:
/// none) or a building (kind 2Bh with +15h bit 0) with an index (+1Bh,
/// not FFFFh); 0 for none, `o` 0 or 96969696h.
pub fn building(m: &Machine, o: u32) -> u32 {
    if o == 0 || o == 0x9696_9696 {
        return 0;
    }
    let mut p = o;
    while p != 0 && m.r8(p) != 1 && !(m.r8(p) == 0x2B && m.r16(p + 0x15) & 1 != 0) {
        if m.faulted() {
            return 0;
        }
        p = m.r32(p + 0x43);
    }
    if p == 0 || m.r8(p) == 1 || m.r16(p + 0x1B) == 0xFFFF {
        return 0;
    }
    let i = m.r16(p + 0x1B) as u32 * 0x1A;
    m.r32(m.r32(DUNGEON) + 0x2B).wrapping_add(i)
}

/// The table for the climate's class outdoors: (night, day) by class 0,
/// 1, 2, 4, 5 and the ocean (E8h); other classes are their own index.
fn outdoors(m: &Machine, night: bool) -> u32 {
    let mut c = climate_class(m);
    if m.r8(CLIMATE) == 0xE8 {
        c = 0xE8;
    }
    let pick = |n: u32, d: u32| if night { n } else { d };
    match c {
        0 => pick(0x15, 0x16),
        1 => pick(0x18, 0x19),
        2 => pick(0x1B, 0x1C),
        4 => pick(0x1E, 0x1F),
        5 => pick(0x21, 0x22),
        0xE8 => pick(0x24, 0x25),
        c => c,
    }
}

/// The table inside a town's location but in no building: by the climate's
/// class, day or night alike; None for night (FFFFFFFFh, no creature).
fn streets(m: &Machine) -> Option<u32> {
    if m.r32(NIGHT) != 0 {
        return None;
    }
    let mut c = climate_class(m);
    if m.r8(CLIMATE) == 0xE8 {
        c = 0xE8;
    }
    Some(match c {
        0 => 0x14,
        1 => 0x17,
        2 => 0x1A,
        4 => 0x1D,
        5 => 0x20,
        0xE8 => 0x23,
        c => c,
    })
}

/// A building's table by its kind (+18h): 27h for most, 28h for kind
/// 0Bh, 29h 0Eh, 2Ah 10h-11h, 2Bh 12h, 2Ch 13h.
fn indoors(kind: u8) -> u32 {
    match kind {
        0xB => 0x28,
        0xE => 0x29,
        0x10 | 0x11 => 0x2A,
        0x12 => 0x2B,
        0x13 => 0x2C,
        _ => 0x27,
    }
}

/// 25BDD(any): a random encounter's creature. The table: the dungeon's
/// type in a dungeon; in the location's map a building's by its kind or
/// the streets' (none at night: FFFFFFFFh straight back); outdoors the
/// climate's by day or night; table 13h when `any`. Then a slot drawn
/// near the player's level (81 in 100: level-3 to level+3; to 95: 0 to
/// level+1; else 0 to level+2, or to 13h past level 5; below 0: 0 to 5;
/// past 13h: 0Eh to 13h) and its creature, drawn again while it is 0Ah,
/// 1Dh or 2Ah with the settings' bit 4, or 12h or 17h in a town with
/// [196280]. None at a fault, or after `DRAWS` refused draws.
pub fn creature(m: &mut Machine, any: u32) -> Option<u32> {
    m.guard(|m| {
        // counted per call: 263D0 asks 200h times in one run
        let mut draws = 0u32;
        loop {
            if m.faulted() {
                return 0;
            }
            draws += 1;
            if draws > DRAWS {
                m.bound_stop();
                return 0;
            }
            let mut table = if m.r8(AREA) == 3 {
                m.r8(m.r32(DUNGEON) + 0x22) as u32
            } else {
                let mut inside = false;
                if m.r32(LOCATION) != 0 {
                    let c = m.r32(CAMERA);
                    let (z, x) = (m.r32(c + 0xF), m.r32(m.r32(CAMERA) + 7));
                    if in_location(m, x, z) {
                        let _ = m.r32(m.r32(LOCATION) + 4);
                        inside = true;
                    }
                }
                if inside {
                    let b = building(m, m.r32(m.r32(CAMERA) + 0x43));
                    if b != 0 {
                        indoors(m.r8(b + 0x18))
                    } else {
                        match streets(m) {
                            Some(t) => t,
                            None => return 0xFFFF_FFFF,
                        }
                    }
                } else {
                    outdoors(m, m.r32(NIGHT) != 0)
                }
            };
            if any != 0 {
                table = 0x13;
            }
            let list = m.r32(TABLES.wrapping_add(table << 2));
            let roll = range(m, 1, 100).unwrap_or(0);
            let level = m.r8(m.r32(PLAYER) + 0x81) as i32;
            let (mut lo, mut hi) = if roll <= 0x50 {
                (level - 3, level + 3)
            } else if roll <= 0x5F {
                (0, level + 1)
            } else if level > 5 {
                (0, 0x13)
            } else {
                (0, level + 2)
            };
            if lo < 0 {
                lo = 0;
                hi = 5;
            }
            if hi > 0x13 {
                lo = 0xE;
                hi = 0x13;
            }
            let slot = range(m, lo, hi).unwrap_or(0) as u32;
            let at = list.wrapping_add(slot);
            let k = m.r8(at);
            if (k == 0x1D || k == 0xA || m.r8(at) == 0x2A) && m.r16(m.r32(SETTINGS)) & 4 != 0 {
                continue;
            }
            if m.r8(TOWN_LIMIT) != 0 && m.r8(AREA) == 1 && (m.r8(at) == 0x12 || m.r8(at) == 0x17) {
                continue;
            }
            return m.r8(at) as u32;
        }
    })
}
