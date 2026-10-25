//! A dungeon's blocks (fs2df.c 35D6D and kin): on loading a dungeon
//! (86794) each block record at 19676C is read from BLOCKS.BSA (an .RDB
//! record, named from the record's letter and number) into the work
//! buffer [195C44] and made into objects in the world's pool - four
//! quarter objects (kind 2Fh, a child of the world each), under each the
//! objects of its quarter's record list: models (kind 6, 3Eh bytes, their
//! id and look from the RDB's model list; models 2BFh/2C0h left out of
//! any block but the one at the corner; 226h made a door, kind 20h),
//! lights (kind 7), editor markers (844FB; the start marker 0Ah sets the
//! quarters' light colour, range and level and is only made with the
//! record's flag 4), people (845F1) and plain flats (kind 21h) - each
//! placed at the record's offset from the world's corner plus the
//! block's, flats lifted by half their picture's height. Every object
//! made is listed (record offset, id) in 1985D4 for the action pass: a
//! model with an action, or a flat that has one (not the 6390h
//! marker), starts an action chain, and every record the chain reaches
//! gets a 27h-byte action record in 199D78 (fs2df.c's door/lift/switch
//! links: the target object's id, its axis, duration and magnitude). The
//! block's automap (.RDI, 200h bytes) goes into a kind-3Ch object under
//! the first quarter.
//!
//! The line between state and 3D: everything above is game state (the
//! objects and their places, the action records the links code runs,
//! the RDB's patched model data). What stays a hook is XnGine's: a
//! picture's record (135D00, waited on with 135E39) and a model's
//! orientation matrix (C7F07, written at the model's +53h). XnGine's
//! 135E90 (clearing its 400h-byte texture cache and two words before a
//! quarter) is ported here, being three stores.
//!
//! RDB layout (as loaded at [195C44]): +4 the width, +0Ch the quarters'
//! record-list offsets (width x height dwords), +14h the model list (8
//! bytes each: 3 digits of id, 2 of look), +233Ch the action-data list
//! 361B7 walks. A record: +0 the next record's offset (0 or less ends),
//! +8/+0Ch/+10h its x, y, z, +14h its type (low 6 bits: 1 model, 2
//! light, 3 flat), +15h its resource's offset. A model resource: +0/+4/+8
//! its angles, +0Ch its model list index, +0Eh an action flag, +12h a
//! byte, +13h its action's offset (negative: 361B7 finds it). A light:
//! +0 its texture word, +3 a byte, +4 the next linked record, +8 a word.
//! A flat: +0 its texture word, +2 a word, +4/+5 bytes (a person's
//! faction), +6 the next linked record, +0Ah its kind (1Dh a person).
//!
//! Kept bugs: a record of a type other than 1..3 lists and places the
//! previous record's object again (36233's local); a chain record of no
//! type is an endless loop (None); the 201h-th listed object is written
//! over the quarter slots before the fatal box.
use crate::archive::{self, ArchiveHooks};
use crate::character::atoi;
use crate::cstring::{memset_at, strncpy_at};
use crate::disk::{sprintf_at, SCRATCH};
use crate::enter::WORLD;
use crate::machine::Machine;
use crate::object::{delete_one, make_object};
use crate::random::range;
use crate::townblock::{flat_object, marker_object};

const FS2DF_C: u32 = 0x17_0AB4;
/// The block names' formats and the letters by the record word's bits
/// 11..13 (six letters, then whatever follows).
const RDB_FMT: u32 = 0x17_0ABC;
const RDI_FMT: u32 = 0x17_0AC7;
const LETTERS: u32 = 0x17_A844;
const NAME: u32 = 0x19_03A4;
const EXCEEDED: u32 = 0x17_0AD2;
/// BLOCKS.BSA's handle (opened by 86794) and the work buffer's pointer.
pub const BSA: u32 = 0x19_6AA0;
pub const WORK: u32 = 0x19_5C44;
/// The RDB being built (its base, twice) and the block record.
pub const BASE: u32 = 0x19_95E8;
const RDB: u32 = 0x19_9604;
pub const RECORD: u32 = 0x19_9608;
/// The four quarter objects (8 j + 4 i).
pub const QUARTERS: u32 = 0x19_95D4;
/// The start marker's light colour, range and level for the quarters.
pub const COLOUR: u32 = 0x19_95F8;
pub const RANGE: u32 = 0x19_95FC;
pub const LEVEL: u32 = 0x19_62A1;
/// The objects made (record offset, id; 8 bytes each) and their count.
pub const MADE: u32 = 0x19_85D4;
pub const MADE_COUNT: u32 = 0x19_9614;
/// The resource being read: a model's, its action's, a light's, a
/// flat's.
const MODEL: u32 = 0x19_960C;
const ACTION: u32 = 0x19_9600;
const LIGHT: u32 = 0x19_95F4;
const FLAT: u32 = 0x19_95F0;
/// The action records (27h bytes), their count, the chain's head and the
/// record being filled, and the target id being linked.
pub const ACTIONS: u32 = 0x19_9D78;
pub const ACTION_COUNT: u32 = 0x1A_3A78;
const HEAD: u32 = 0x19_95E4;
const FILLING: u32 = 0x19_95EC;
const TARGET: u32 = 0x19_9618;
/// The doors' durations by a model's action flag (16 entries).
const DOOR_TIMES: u32 = 0x17_A834;
/// XnGine's texture cache 135E90 clears.
pub const CACHE: u32 = 0x13_3F6C;
pub const CACHE_WORDS: u32 = 0x13_4BFA;
/// 369A0's 0Ah-byte local (the original's stack).
const DIGITS: u32 = SCRATCH + 0xB800;
/// A chain or list walk longer than this is the original's endless loop.
const WALK: u32 = 0x10_0000;

pub trait DungeonHooks: ArchiveHooks {
    /// An unported callee: 135D00(file, frame, 0) a picture's record (0
    /// while not loaded), 135E39 (wait for one), C7F07(x, y, z, matrix) a
    /// model's orientation.
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

fn base(m: &Machine) -> u32 {
    m.r32(BASE)
}

/// The quarter object `(i, j)`'s slot.
fn quarter(i: u32, j: u32) -> u32 {
    QUARTERS + (j << 3) + (i << 2)
}

/// The block's name ("%c%07d" with `fmt`'s extension) into 1903A4 and
/// its BSA record, after the call site at `line`.
fn name(m: &mut Machine, h: &mut impl DungeonHooks, fmt: u32, line: u32) -> Option<u32> {
    let w = m.r16(m.r32(RECORD) + 2) as u32;
    let letter = m.r8(LETTERS + ((w >> 11) & 7)) as u32;
    sprintf_at(m, FS2DF_C, line, NAME, fmt, &[letter, w & 0x3FF])?;
    archive::find(m, h, m.r32(BSA), NAME, 0xD)
}

/// 135E90 (XnGine): its 400h-byte texture cache and the two words after
/// cleared.
pub fn clear_cache(m: &mut Machine) {
    for i in 0..0x100 {
        m.w32(CACHE + 4 * i, 0);
    }
    m.w32(CACHE_WORDS, 0);
    m.w32(CACHE_WORDS + 4, 0);
}

/// 35D6D: the block whose 4-byte record is at `rec` (+0/+1 its signed
/// place in blocks, +2 its word: bits 0..9 the number, 11..13 the
/// letter): its RDB loaded into the work buffer; the quarter objects
/// (kind 2Fh; +13h the quarter's index, +1Bh the number) made at the
/// world's corner plus the block's place plus 400h per quarter; each
/// quarter with a record list built (36233, after 135E90) and its actions
/// linked (367E5) and given the light colour, range and level the start
/// marker left (+17h, +19h, +13h); then the RDI into a kind-3Ch object
/// under the first quarter, at its place. None where the game ends (a
/// name not in BLOCKS.BSA, too many objects) or a walk faults.
pub fn block(m: &mut Machine, h: &mut impl DungeonHooks, rec: u32) -> Option<()> {
    m.w32(RECORD, rec);
    m.w32(BASE, m.r32(WORK));
    let r = name(m, h, RDB_FMT, 0x3B)?;
    archive::load(m, m.r32(BSA), r, base(m));
    m.w32(COLOUR, 0x10);
    m.w32(RANGE, 10000);
    m.w8(LEVEL, 0);
    m.w32(MADE_COUNT, 0);
    m.w32(RDB, base(m));
    for i in 0..2u32 {
        for j in 0..2u32 {
            let w = m.r32(m.r32(RDB) + 4);
            let o = make_object(m, m.r32(WORLD), 0x2F, 0, 0, i.wrapping_mul(w).wrapping_add(j) as u16)?;
            m.w32(quarter(i, j), o);
            let rec = m.r32(RECORD);
            m.w16(o + 0x1B, m.r16(rec + 2) & 0x3FF);
            let world = m.r32(WORLD);
            let x = m.r32(world + 7).wrapping_add(j << 10).wrapping_add(((m.r8(rec) as i8 as i32) << 11) as u32);
            m.w32(o + 7, x);
            let z = (i << 10).wrapping_add(m.r32(world + 0xF)).wrapping_add(((m.r8(rec + 1) as i8 as i32) << 11) as u32);
            m.w32(o + 0xF, z);
        }
    }
    let roots = m.r32(m.r32(RDB) + 0xC).wrapping_add(base(m));
    for pass in 0..2 {
        for i in 0..2u32 {
            for j in 0..2u32 {
                let n = i.wrapping_mul(m.r32(m.r32(RDB) + 4)).wrapping_add(j);
                let at = (n << 2).wrapping_add(roots);
                if (m.r32(at) as i32) <= 0 {
                    continue;
                }
                let list = m.r32(at).wrapping_add(base(m));
                let q = m.r32(quarter(i, j));
                if pass == 0 {
                    clear_cache(m);
                    records(m, h, q, list, n)?;
                } else {
                    actions(m, list)?;
                    m.w16(q + 0x17, m.r32(COLOUR) as u16);
                    m.w16(q + 0x19, m.r32(RANGE) as u16);
                    m.w16(q + 0x13, m.r8(LEVEL) as u16);
                }
            }
        }
    }
    let o = make_object(m, m.r32(QUARTERS), 0x3C, 0x200, 0, 0)?;
    let r = name(m, h, RDI_FMT, 0x6B)?;
    archive::load(m, m.r32(BSA), r, o + 0x47);
    let q = m.r32(QUARTERS);
    m.w32(o + 7, m.r32(q + 7));
    m.w32(o + 0xF, m.r32(q + 0xF));
    if m.faulted() { None } else { Some(()) }
}

/// 361B7: model resource `g`'s action from the RDB's action-data list
/// (+233Ch; the entry whose word at +4 is 0, following +0): +13h its
/// offset (+6), +0Eh its flag word (+0Ah), +12h its byte (+0Ch).
pub fn find_action(m: &mut Machine, g: u32) -> Option<()> {
    let mut p = m.r32(m.r32(RDB) + 0x233C).wrapping_add(base(m));
    let mut n = 0;
    while m.r16(p + 4) != 0 {
        p = m.r32(p).wrapping_add(base(m));
        n += 1;
        if n > WALK || m.faulted() {
            return None;
        }
    }
    m.w32(g + 0x13, m.r32(p + 6));
    m.w16(g + 0xE, m.r16(p + 0xA));
    m.w8(g + 0x12, m.r8(p + 0xC));
    Some(())
}

/// 369A0: model `o`'s id (+1Dh, the first three characters at `src`) and
/// look (+1Bh, the next two), through 369A0's own buffer (the third copy,
/// eight characters, goes nowhere).
pub fn model_name(m: &mut Machine, o: u32, src: u32) {
    strncpy_at(m, DIGITS, src, 3, FS2DF_C, 0x15B, 9);
    m.w8(DIGITS + 3, 0);
    let v = atoi(m, DIGITS);
    m.w16(o + 0x1D, v as u16);
    strncpy_at(m, DIGITS, src.wrapping_add(3), 2, FS2DF_C, 0x15E, 9);
    m.w8(DIGITS + 2, 0);
    let v = atoi(m, DIGITS);
    m.w16(o + 0x1B, v as u16);
    strncpy_at(m, DIGITS, src, 8, FS2DF_C, 0x162, 9);
    m.w8(DIGITS + 8, 0);
}

/// 36233: the record list from `rec` made into children of quarter
/// object `parent` (+13h `n`, the quarter's index, where 8E828 makes
/// them): a model (kind 6; its action found when its offset is 0 or
/// less; id and look from the model list; 2BFh/2C0h deleted again in
/// any block not at the corner; else oriented (C7F07) and 226h made a
/// door with its duration); a light (kind 7, +1Bh the texture, +17h the
/// word at +8); a flat: an editor marker (texture 199: frame 0Ah sets the
/// quarters' light colour (+2), range (-8 x +5) and level (+4) and makes
/// a marker only with the block record's flag 4; 0Fh its +17h/+13h (a
/// roll 1..6 for 0)/+24h; 10h its +17h/+13h/+23h/+24h), a person (kind
/// 1Dh: 845F1, its flags +2 bits 4/5 as +49h bits 20h/10h, +47h its
/// faction word) or a plain flat (kind 21h). Each object made is listed
/// in 1985D4 (more than 201h is the fatal "Object count exceeded."),
/// placed by its record from the world's corner and the block's, and a
/// flat lifted by half its picture's height.
pub fn records(m: &mut Machine, h: &mut impl DungeonHooks, parent: u32, rec: u32, n: u32) -> Option<()> {
    let mut rec = rec;
    let mut walked = 0;
    // the object made (a local of the whole walk: a record of another
    // type lists and places the previous record's object again; as the
    // first record, the original reads a stack slot earlier calls left -
    // the shipped RDBs only hold types 1..3)
    let mut o = 0u32;
    loop {
        let off = rec.wrapping_sub(base(m));
        let kind = m.r8(rec + 0x14) & 0x3F;
        match kind {
            1 => {
                let g = m.r32(rec + 0x15).wrapping_add(base(m));
                m.w32(MODEL, g);
                if (m.r32(g + 0x13) as i32) <= 0 {
                    find_action(m, g)?;
                }
                o = make_object(m, parent, 6, 0x3E, 0, n as u16)?;
                let g = m.r32(MODEL);
                let src = ((m.r16(g + 0xC) as i16 as i32) << 3) as u32;
                model_name(m, o, src.wrapping_add(m.r32(RDB) + 0x14));
                let id = m.r16(o + 0x1D);
                let r = m.r32(RECORD);
                if (id == 0x2BF || id == 0x2C0) && (m.r8(r) != 0 || m.r8(r + 1) != 0) {
                    delete_one(m, o)?;
                    o = 0;
                } else {
                    m.w16(o + 0x24, 0);
                    let g = m.r32(MODEL);
                    h.call(m, 0xC_7F07, &[m.r32(g), m.r32(g + 4), m.r32(g + 8), o + 0x53]);
                    if m.r16(o + 0x1D) == 0x226 {
                        m.w8(o, 0x20);
                        let g = m.r32(MODEL);
                        let i = (m.r16(g + 0xE) as i16 as i32) >> 4;
                        m.w16(o + 0x17, m.r8(DOOR_TIMES.wrapping_add(i as u32)) as u16);
                    }
                }
            }
            2 => {
                let l = m.r32(rec + 0x15).wrapping_add(base(m));
                m.w32(LIGHT, l);
                o = make_object(m, parent, 7, 0, m.r16(l), n as u16)?;
                m.w16(o + 0x17, m.r16(m.r32(LIGHT) + 8));
            }
            3 => {
                let f = m.r32(rec + 0x15).wrapping_add(base(m));
                m.w32(FLAT, f);
                let t = m.r16(f) as u32;
                if t >> 7 == 0xC7 {
                    let k = (t & 0x1F).wrapping_sub(2);
                    match k {
                        8 => {
                            if m.r16(f + 2) != 0 {
                                m.w32(COLOUR, m.r16(f + 2) as i16 as i32 as u32);
                            }
                            if m.r8(f + 5) != 0 {
                                m.w32(RANGE, ((m.r8(f + 5) as u32) << 3).wrapping_neg());
                            }
                            m.w8(LEVEL, m.r8(f + 4));
                            o = if m.r8(m.r32(RECORD) + 3) & 4 != 0 { marker_object(m, parent, t)? } else { 0 };
                        }
                        0xD => {
                            o = marker_object(m, parent, t)?;
                            m.w16(o + 0x17, m.r8(f + 5) as u16);
                            m.w16(o + 0x13, m.r16(f + 2));
                            if m.r16(o + 0x13) == 0 {
                                let v = range(m, 1, 6)?;
                                m.w16(o + 0x13, v as u16);
                            }
                            m.w16(o + 0x24, m.r8(f + 0xA) as u16);
                        }
                        0xE => {
                            o = marker_object(m, parent, t)?;
                            m.w16(o + 0x17, m.r8(f + 5) as u16);
                            m.w16(o + 0x13, m.r8(f + 4) as u16);
                            m.w8(o + 0x23, m.r8(f + 2));
                            m.w16(o + 0x24, m.r8(f + 0xA) as u16);
                        }
                        _ => o = marker_object(m, parent, t)?,
                    }
                } else if m.r8(f + 0xA) == 0x1D {
                    let faction = ((m.r8(f + 5) as u32) << 8).wrapping_add(m.r8(f + 4) as u32);
                    o = flat_object(m, parent, t as u16 as i16 as u32, faction as u16 as i16 as u32, true)?;
                    let p = o + 0x47;
                    if m.r16(f + 2) & 0x10 != 0 {
                        m.w8(p + 2, m.r8(p + 2) | 0x20);
                    }
                    if m.r16(f + 2) & 0x20 != 0 {
                        m.w8(p + 2, m.r8(p + 2) | 0x10);
                    }
                    m.w16(p, faction as u16);
                } else {
                    o = make_object(m, parent, 0x21, 0, t as u16, n as u16)?;
                }
            }
            _ => {}
        }
        if o != 0 {
            let c = m.r32(MADE_COUNT);
            m.w32(MADE + (c << 3), off);
            m.w32(MADE + (c << 3) + 4, m.r32(o + 0x1F));
            m.w32(MADE_COUNT, c.wrapping_add(1));
            if (c as i32) > 0x200 && m.fatal_box(|m| h.error(m, EXCEEDED)) {
                return None;
            }
            let (world, r) = (m.r32(WORLD), m.r32(RECORD));
            let x = m.r32(world + 7).wrapping_add(m.r32(rec + 8)).wrapping_add(((m.r8(r) as i8 as i32) << 11) as u32);
            m.w32(o + 7, x);
            m.w32(o + 0xB, m.r32(world + 0xB).wrapping_add(m.r32(rec + 0xC)));
            let z = m.r32(world + 0xF).wrapping_add(m.r32(rec + 0x10)).wrapping_add(((m.r8(r + 1) as i8 as i32) << 11) as u32);
            m.w32(o + 0xF, z);
            if m.r8(rec + 0x14) & 0x3F == 3 {
                let w = m.r16(o + 0x1B) as u32;
                let mut pic = h.call(m, 0x13_5D00, &[w >> 7, w & 0x7F, 0]);
                if pic == 0 {
                    h.call(m, 0x13_5E39, &[]);
                    let w = m.r16(o + 0x1B) as u32;
                    pic = h.call(m, 0x13_5D00, &[w >> 7, w & 0x7F, 0]);
                }
                let p = m.r32(pic.wrapping_add(0xC));
                let v = ((m.r16(p + 0x18) as i16 as i32).wrapping_add(0x100)).wrapping_mul(m.r16(p + 6) as i32);
                let t = v.wrapping_add(if v < 0 { 0xFF } else { 0 }) >> 8;
                m.w32(o + 0xB, m.r32(o + 0xB).wrapping_add((t >> 1) as u32));
            }
        }
        rec = m.r32(rec).wrapping_add(base(m));
        if (rec.wrapping_sub(base(m)) as i32) < 1 {
            return if m.faulted() { None } else { Some(()) };
        }
        walked += 1;
        if walked > WALK || m.faulted() {
            return None;
        }
    }
}

/// 36A41: the id listed for record offset `off` (its low word), 0 if
/// none was made.
pub fn listed(m: &Machine, off: u32) -> u16 {
    let n = m.r32(MADE_COUNT) as i32;
    let mut i = 0i32;
    while i < n {
        if m.r32(MADE + ((i as u32) << 3)) == off {
            return m.r16(MADE + ((i as u32) << 3) + 4);
        }
        i += 1;
    }
    0
}

/// 367E5: the record list from `rec` walked for actions: a model whose
/// action flag (+0Eh, its action found first when its offset is
/// negative) is set, or a flat with a word at +2 (not 638Ah), or the
/// 6392h flat 'F' 416Bh of kind 5 - but never 6390h - starts a chain
/// (36AA7) for the object listed for it.
pub fn actions(m: &mut Machine, rec: u32) -> Option<()> {
    let mut rec = rec;
    let mut walked = 0;
    loop {
        let off = rec.wrapping_sub(base(m));
        let kind = m.r8(rec + 0x14) & 0x3F;
        match kind {
            1 => {
                let g = m.r32(rec + 0x15).wrapping_add(base(m));
                m.w32(MODEL, g);
                if (m.r32(g + 0x13) as i32) < 0 {
                    find_action(m, g)?;
                }
                let g = m.r32(MODEL);
                if m.r16(g + 0xE) != 0 {
                    m.w32(ACTION, m.r32(g + 0x13).wrapping_add(base(m)));
                    let id = listed(m, off);
                    m.w16(TARGET, id);
                    chain(m, 1)?;
                }
            }
            2 => {
                let l = m.r32(rec + 0x15).wrapping_add(base(m));
                m.w32(LIGHT, l);
            }
            3 => {
                let f = m.r32(rec + 0x15).wrapping_add(base(m));
                m.w32(FLAT, f);
                let t = m.r16(f);
                let first = m.r16(f + 2) != 0 && t != 0x638A;
                let named = t == 0x6392 && m.r8(f + 4) == 0x46 && m.r32(f + 6) == 0x416B && m.r8(f + 0xA) == 5;
                if (first || named) && t != 0x6390 {
                    let id = listed(m, off);
                    m.w16(TARGET, id);
                    chain(m, 3)?;
                }
            }
            _ => {}
        }
        rec = m.r32(rec).wrapping_add(base(m));
        if (rec.wrapping_sub(base(m)) as i32) < 1 {
            return if m.faulted() { None } else { Some(()) };
        }
        walked += 1;
        if walked > WALK || m.faulted() {
            return None;
        }
    }
}

/// 36AA7: an action chain of `kind` (1 the model in [19960C] with its
/// action [199600], 3 the flat [1995F0]; its light head, kind 2, has no
/// caller): its head record (36C6F), then every record the chain's links
/// reach (36DC9 each, the target the object listed for it), until a link
/// of 0 or less. A record of another type keeps the link, and links can
/// close a cycle: the original goes round forever. The port gives up at
/// the first link met twice at the loop's top (36B43; the generator stops
/// the original there too: Machine::bound_stop, None).
pub fn chain(m: &mut Machine, kind: u32) -> Option<()> {
    let mut next = match kind {
        1 => {
            let (g, a) = (m.r32(MODEL), m.r32(ACTION));
            action_record(m, g, a, 0, 0, true);
            m.r32(m.r32(ACTION) + 5)
        }
        _ => {
            let f = m.r32(FLAT);
            let c = m.r8(f + 0xA);
            action_record(m, 0, 0, f, c, true);
            m.r32(m.r32(FLAT) + 6)
        }
    };
    let mut walked = 0;
    let mut seen = std::collections::HashSet::new();
    while (next as i32) > 0 {
        if !seen.insert(next) {
            m.bound_stop();
            return None;
        }
        let id = listed(m, next);
        m.w16(TARGET, id);
        let r = next.wrapping_add(base(m));
        match m.r8(r + 0x14) & 0x3F {
            1 => {
                let g = m.r32(r + 0x15).wrapping_add(base(m));
                m.w32(MODEL, g);
                if (m.r32(g + 0x13) as i32) < 0 {
                    find_action(m, g)?;
                }
                let g = m.r32(MODEL);
                m.w32(ACTION, m.r32(g + 0x13).wrapping_add(base(m)));
                let a = m.r32(ACTION);
                action_record(m, g, a, 0, 0, false);
                next = m.r32(m.r32(ACTION) + 5);
            }
            2 => {
                let l = m.r32(r + 0x15).wrapping_add(base(m));
                m.w32(LIGHT, l);
                let c = m.r8(l + 3);
                action_record(m, 0, 0, 0, c, false);
                next = m.r32(m.r32(LIGHT) + 4);
            }
            3 => {
                let f = m.r32(r + 0x15).wrapping_add(base(m));
                m.w32(FLAT, f);
                let c = m.r8(f + 0xA);
                action_record(m, 0, 0, f, c, false);
                next = m.r32(m.r32(FLAT) + 6);
            }
            // the link is kept: round again (met twice at the top)
            _ => {}
        }
        walked += 1;
        if walked > WALK || m.faulted() {
            return None;
        }
    }
    Some(())
}

/// 36C6F (`head`) / 36DC9: the next action record (27h bytes at 199D78,
/// cleared; the head is also [1995E4], and each later record counts on
/// its +0Ah): +0 the target id; from a model `g` with action `a`: +2 its
/// +0Eh, +3 its +12h, +4 the action's type, +5/+7 its words, +9 its kind;
/// from a flat `f`: +2/+3/+4 its +2/+5/+4 bytes and +9 `c`; else +9 `c`.
/// A kind 2..7 becomes a timed move (36F18). The head's +0Ah ends 0.
pub fn action_record(m: &mut Machine, g: u32, a: u32, f: u32, c: u8, head: bool) {
    if !head {
        let h = m.r32(HEAD);
        m.w8(h + 0xA, m.r8(h + 0xA).wrapping_add(1));
    }
    let n = m.r32(ACTION_COUNT);
    m.w32(ACTION_COUNT, n.wrapping_add(1));
    let p = ACTIONS.wrapping_add(n.wrapping_mul(0x27));
    if head {
        m.w32(HEAD, p);
    }
    m.w32(FILLING, p);
    memset_at(m, p, 0, 0x27, FS2DF_C, if head { 0x1BF } else { 0x1EA }, 4);
    let p = m.r32(FILLING);
    m.w16(p, m.r16(TARGET));
    if a != 0 {
        m.w8(p + 2, m.r8(g + 0xE));
        m.w8(p + 3, m.r8(g + 0x12));
        m.w8(p + 4, m.r8(a));
        m.w16(p + 5, m.r16(a + 1));
        m.w16(p + 7, m.r16(a + 3));
        m.w8(p + 9, m.r8(a + 9));
    } else if f != 0 {
        m.w8(p + 2, m.r8(f + 2));
        m.w8(p + 3, m.r8(f + 5));
        m.w8(p + 4, m.r8(f + 4));
        m.w8(p + 9, c);
    } else {
        m.w8(p + 9, c);
    }
    let k = m.r8(p + 9);
    if k > 1 && k < 8 {
        timed(m, p);
    }
    if head {
        let p = m.r32(FILLING);
        m.w8(p + 0xA, 0);
    }
}

/// 36F18: action record `p` made a timed move: +7 its +4 times 8, +4
/// ((kind - 2) xor 1) + 1, +5 32h, kind 1.
pub fn timed(m: &mut Machine, p: u32) {
    m.w16(p + 7, (m.r8(p + 4) as u16) << 3);
    m.w8(p + 4, ((m.r8(p + 9).wrapping_sub(2)) ^ 1).wrapping_add(1));
    m.w16(p + 5, 0x32);
    m.w8(p + 9, 1);
}
