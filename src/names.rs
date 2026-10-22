//! names.c: people's names from ARENA2\NAMEGEN.DAT.
//!
//! The file starts with a 30h-byte header per name set (race): six dwords
//! of file offsets and six of record counts for its six parts, each a
//! list of 10-byte name pieces. The 11 shipped sets are 0..0Ah; a set past
//! them reads name text as its header. The name is read straight from the
//! file each time (nothing is loaded): a piece is picked with rand() and
//! read into 1A9A7E, then joined with the checked strcpy/strcat (their
//! call-site lines are part of the state).
//!
//! First names by set (gender 0 male, else female):
//!   1      parts 0+1+2, then 3 (male, 75%) or 4 (female)
//!   8      0 (+1 50%) +2          9   0 (+1 50%) +2 (+3 female)
//!   10     (male 25%: 3 " " 0) else 0, then +1+2
//!   others 0+1 (male) or 2+3 (female)
//! Surnames: set 1 and 8..10 none; set 2 parts 0+1+"se"; others 4+5.

use crate::clib;
use crate::cstring::{strcat_at, strcpy_at};
use crate::disk;
use crate::faction;
use crate::machine::Machine;
use crate::guild;
use crate::heap::mc_site;
use crate::printf::sprintf_args;
use crate::random::{rand, range, srand};
use crate::text::{self, TextHooks};

/// The set's header as read: offsets, then counts.
pub const HEADER: u32 = 0x1A_9A08;
const COUNTS: u32 = 0x1A_9A20;
/// The finished "first surname" (28h bytes).
pub const NAME: u32 = 0x1A_9A38;
/// The part being built (1Eh bytes); first name, then surname.
pub const PART: u32 = 0x1A_9A60;
/// The piece just read (10 bytes).
pub const PIECE: u32 = 0x1A_9A7E;
/// NAMEGEN.DAT's handle (a word).
pub const HANDLE: u32 = 0x1A_9A9C;
const FILE_NAME: u32 = 0x17_6D8C; // "namegen.dat"
const SOURCE: u32 = 0x17_6D98; // "names.c"
const SPACE: u32 = 0x17_6DA0; // " "
const SE: u32 = 0x17_6DA2; // "se"
/// Name set per region (byte), and the current region.
pub const REGION_SET: u32 = 0x18_41E3;
pub const REGION: u32 = 0x19_6268;

fn handle(m: &Machine) -> u32 {
    m.r16(HANDLE) as i16 as i32 as u32
}

/// 8BCE9: read a random piece of `part` into PIECE (a count of 0 divides
/// by zero: the divide-error handler makes it piece 0).
fn piece(m: &mut Machine, part: u32) -> Option<()> {
    let r = rand(m) as i32;
    let count = m.r32(COUNTS + 4 * part) as i32;
    let off = m.r32(HEADER + 4 * part).wrapping_add(crate::random::rem0(r, count).wrapping_mul(10) as u32);
    let h = handle(m);
    clib::lseek(m, h, off, 0);
    clib::read(m, h, PIECE, 10);
    Some(())
}

/// Start PART with a piece (checked strcpy, size 1Eh, at `line`).
fn first(m: &mut Machine, part: u32, line: u32) -> Option<()> {
    piece(m, part)?;
    strcpy_at(m, PART, PIECE, 0x1E, SOURCE, line);
    Some(())
}

/// Add a piece to PART (checked strcat at `line`).
fn more(m: &mut Machine, part: u32, line: u32) -> Option<()> {
    piece(m, part)?;
    strcat_at(m, PART, PIECE, SOURCE, line, 0x1E);
    Some(())
}

/// 8B79D: the first name for `set` and `gender`, built in PART.
pub fn first_name(m: &mut Machine, set: u8, gender: u8) -> Option<u32> {
    match set {
        1 => {
            first(m, 0, 0x9C)?;
            more(m, 1, 0x9E)?;
            more(m, 2, 0xA0)?;
            if gender == 0 && (rand(m) as i32) % 100 < 0x4B {
                more(m, 3, 0xA5)?;
            }
            if gender != 0 {
                more(m, 4, 0xAB)?;
            }
        }
        2 => {
            let base = if gender != 0 { 2 } else { 0 };
            first(m, base, 0xB1)?;
            more(m, base + 1, 0xB3)?;
        }
        8 => {
            first(m, 0, 0xB8)?;
            if (rand(m) as i32) % 0x32 < 0x19 {
                more(m, 1, 0xBD)?;
            }
            more(m, 2, 0xC1)?;
        }
        9 => {
            first(m, 0, 0xC7)?;
            if (rand(m) as i32) % 0x32 < 0x19 {
                more(m, 1, 0xCC)?;
            }
            more(m, 2, 0xD0)?;
            if gender != 0 {
                more(m, 3, 0xD5)?;
            }
        }
        10 => {
            if gender == 0 && (rand(m) as i32) % 100 < 0x19 {
                first(m, 3, 0xDF)?;
                strcat_at(m, PART, SPACE, SOURCE, 0xE0, 0x1E);
                more(m, 0, 0xE2)?;
            } else {
                first(m, 0, 0xE7)?;
            }
            more(m, 1, 0xEB)?;
            more(m, 2, 0xED)?;
        }
        _ => {
            let base = if gender != 0 { 2 } else { 0 };
            first(m, base, 0xF2)?;
            more(m, base + 1, 0xF4)?;
        }
    }
    Some(PART)
}

/// 8B65C: the surname for `set`, built in PART (empty for some sets).
pub fn surname(m: &mut Machine, set: u8) -> Option<u32> {
    m.w8(PART, 0);
    match set {
        1 | 8..=10 => {}
        2 => {
            more(m, 0, 0x7E)?;
            more(m, 1, 0x80)?;
            strcat_at(m, PART, SE, SOURCE, 0x81, 0x1E);
        }
        _ => {
            more(m, 4, 0x86)?;
            more(m, 5, 0x88)?;
        }
    }
    Some(PART)
}

/// 8B572: "first surname" for `set` and `gender` into NAME, reading
/// NAMEGEN.DAT (opened and closed again). None where the original faults.
pub fn make_name(m: &mut Machine, set: u8, gender: u8) -> Option<u32> {
    m.w8(NAME, 0);
    let h = disk::open(m, FILE_NAME)?;
    m.w16(HANDLE, h as u16);
    let h = handle(m);
    clib::lseek(m, h, set as u32 * 0x30, 0);
    clib::read(m, h, HEADER, 0x30);
    first_name(m, set, gender)?;
    strcpy_at(m, NAME, PART, 0x28, SOURCE, 0x5A);
    surname(m, set)?;
    if m.r8(PART) != 0 {
        strcat_at(m, NAME, SPACE, SOURCE, 0x60, 0x28);
        strcat_at(m, NAME, PART, SOURCE, 0x61, 0x28);
    }
    let h = handle(m);
    clib::close(m, h);
    Some(NAME)
}

/// 8B43B: the name `seed` gives. It means to leave the dice as they were
/// but saves rand()'s output, not the seed, and srands that afterwards
/// (kept).
pub fn seeded_name(m: &mut Machine, set: u8, gender: u8, seed: u32) -> Option<u32> {
    let saved = rand(m);
    srand(m, seed);
    let r = make_name(m, set, gender)?;
    srand(m, saved);
    Some(r)
}

/// 8B48B: the name of a person object (kind 8 or 35h): its faction's
/// name when it belongs to a kind-4 (individual) faction, else the name
/// its id (or, for objects with a +33h partner, its +2Bh word) seeds, in
/// the current region's name set. 0 for other objects.
pub fn person_name(m: &mut Machine, obj: u32) -> Option<u32> {
    let kind = m.r8(obj);
    if kind != 8 && kind != 0x35 {
        return Some(0);
    }
    let block = obj + 0x47;
    let id = m.r16(block);
    if id != 0 {
        let f = faction::find(m, id as i16 as i32 as u32);
        if m.r8(f) == 4 {
            return Some(f + 3);
        }
    }
    let set = m.r8(REGION_SET + m.r8(REGION) as u32);
    if m.r32(obj + 0x33) != 0 {
        let gender = m.r8(obj + 0x15) & 4;
        let seed = m.r32(obj + 0x2B);
        seeded_name(m, set, gender, seed)
    } else {
        let gender = m.r8(block + 2) & 0x10;
        let seed = m.r32(obj + 0x1F);
        seeded_name(m, set, gender, seed)
    }
}

/// 8C232: a random entry of a 0-terminated list of string pointers (an
/// empty list divides by zero: the divide-error handler picks entry 0).
fn pick(m: &mut Machine, list: u32) -> Option<u32> {
    let mut n = 0u32;
    loop {
        let e = m.r32(list.wrapping_add(4 * n));
        n += 1;
        if e == 0 {
            break;
        }
    }
    let i = range(m, 0, n as i32 - 2)?;
    Some(m.r32(list.wrapping_add((i as u32).wrapping_mul(4))))
}

const BUILDING_TEXT: u32 = 0x19_03A4;
const PLAYER: u32 = 0x19_5BE0;
const NAMES_C: u32 = 0x17_6D98;

/// 8BD50: the name of building record `b` (1Ah bytes: +0 seed word, bit
/// 8000h = a named text record; +12 faction/guild word; +14 id; +18 kind),
/// mostly into 190FE4. The dice are seeded from the record and given back
/// rand()'s output afterwards - except for the player's own house, which
/// returns early, through the expander into 190B44, without that (kept).
/// Bit 8000h names a record of TEXT.RSC (4A6B5) instead, without the
/// seeding. None where the original faults.
pub fn building_name(m: &mut Machine, h: &mut impl TextHooks, b: u32) -> Option<u32> {
    if b == 0 {
        return Some(0x17_6DA6);
    }
    let saved = rand(m);
    let player = m.r32(PLAYER);
    if m.r32(b + 0x14) == m.r32(player + 0x74) {
        let src = m.r32(0x18_4872);
        text::expand(m, h, src, 0x19_0B44)?;
        return Some(0x19_0B44);
    }
    if m.r16(b) & 0x8000 != 0 {
        // a named record of TEXT.RSC (4A6B5), with no seeding
        text::text_record(m, h, (m.r16(b) & 0x7FFF) as u32, 0, 0)?;
        return Some(text::WORK);
    }
    srand(m, m.r16(b) as u32);
    let kind = m.r8(b + 0x18);
    let copy = |m: &mut Machine, src: u32, line: u32| {
        strcpy_at(m, text::WORK, src, 0x800, NAMES_C, line);
    };
    match kind {
        0 | 2 | 5..=0xA | 0xC | 0xD => {
            mc_site(m, NAMES_C, 0x134);
            let a = pick(m, m.r32(0x18_3344 + 4 * kind as u32))?;
            let c = pick(m, 0x18_337C)?;
            sprintf_args(m, BUILDING_TEXT, 0x17_6DB0, &[c, a])?;
            text::expand(m, h, BUILDING_TEXT, text::WORK)?;
        }
        1 => {
            let id = (m.r32(m.r32(0x19_5AC4) + 0x1F) & 0xFFFF_0000).wrapping_add(m.r32(b + 0x14));
            if id == m.r32(player + 0x74) {
                copy(m, 0x17_6DB6, 0x139);
            } else {
                copy(m, 0x17_6DC2, 0x13B);
            }
        }
        3 => {
            mc_site(m, NAMES_C, 0x13E);
            let region = m.r32(0x18_37E8 + 4 * m.r8(REGION) as u32);
            sprintf_args(m, text::WORK, 0x17_6DD1, &[region])?;
        }
        0xB => {
            let f = faction::find(m, m.r16(b + 0x12) as i16 as i32 as u32);
            if f != 0 {
                copy(m, f + 3, 0x143);
            }
        }
        0xE => {
            let f = faction::find(m, m.r16(b + 0x12) as i16 as i32 as u32);
            let child = m.r32(f.wrapping_add(0x54));
            if child != 0 {
                copy(m, child + 3, 0x14C);
            } else if f != 0 {
                copy(m, f + 3, 0x14E);
            }
        }
        0xF => {
            mc_site(m, NAMES_C, 0x155);
            let a = pick(m, 0x18_3678)?;
            let c = pick(m, 0x18_35E4)?;
            sprintf_args(m, text::WORK, 0x17_6DB0, &[c, a])?;
        }
        0x10 => {
            mc_site(m, NAMES_C, 0x158);
            sprintf_args(m, text::WORK, 0x17_6DE0, &[])?;
        }
        0x17 => copy(m, 0x17_6DE7, 0x15B),
        _ => {
            let g = m.r16(b + 0x12);
            if g == 0x6C && guild::membership(m, 0) != 0 {
                copy(m, 0x17_6DF1, 0x15F);
            } else if g == 0x2A && guild::membership(m, 3) != 0 {
                copy(m, 0x17_6E06, 0x161);
            } else {
                let npc = h.building_npc(m, b);
                if npc == 0 {
                    copy(m, 0x17_6DA6, 0x16E);
                } else {
                    let set = m.r8(REGION_SET + m.r8(REGION) as u32);
                    let k = m.r8(npc);
                    let mut name = if k == 0x29 || k == 8 {
                        let gender = m.r8(npc + 0x15) & 4;
                        let s = m.r32(npc + 0x2B);
                        seeded_name(m, set, gender, s)?
                    } else {
                        let id = m.r32(b + 0x14);
                        seeded_name(m, set, 0, (id >> 16) ^ id)?
                    };
                    // the surname only
                    let q = crate::cstring::strchr(m, name, 0x20);
                    if q != 0 {
                        name = q + 1;
                    }
                    mc_site(m, NAMES_C, 0x16B);
                    sprintf_args(m, text::WORK, 0x17_6E18, &[name])?;
                }
            }
        }
    }
    srand(m, saved);
    Some(text::WORK)
}
