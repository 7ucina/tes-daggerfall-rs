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
use crate::random::{rand, srand};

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
const REGION_SET: u32 = 0x18_41E3;
const REGION: u32 = 0x19_6268;

fn handle(m: &Machine) -> u32 {
    m.r16(HANDLE) as i16 as i32 as u32
}

/// 8BCE9: read a random piece of `part` into PIECE. None where its count
/// is 0 (the original divides by zero).
fn piece(m: &mut Machine, part: u32) -> Option<()> {
    let r = rand(m) as i32;
    let count = m.r32(COUNTS + 4 * part) as i32;
    if count == 0 {
        return None;
    }
    let off = m.r32(HEADER + 4 * part).wrapping_add(r.wrapping_rem(count).wrapping_mul(10) as u32);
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
