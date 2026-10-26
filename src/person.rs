//! char.c's person block 59973: what the conversation reads about the one
//! talked to (talk.rs `person_block`; the 19659C of a person).
use crate::cstring::{memset_at, strcpy_at};
use crate::machine::Machine;
use crate::{faction, names, politics, qinit, random};

/// The block (230h bytes): the name at +0, the flags word at +40h, the
/// region's byte at +43h, the five seeded words from +93h, the faction id
/// at +227h.
pub const BLOCK: u32 = 0x19_991C;
const FLAGS: u32 = 0x19_995C;
const REGION_BYTE: u32 = 0x19_995F;
const WORDS: u32 = 0x19_99AD;
const FACTION: u32 = 0x19_9B43;
const REGION: u32 = 0x19_6268;
/// A byte per region.
const REGION_BYTES: u32 = 0x18_41E3;
const CHAR_C: u32 = 0x17_573C;

/// 59973: the block of person object `obj`, cleared (A0040) and filled:
/// - flags bit 0: for kind 35h, its +19h word's bit 14 (OR'd in, a word);
///   else when its building kind (504D8 of +1Bh) has +6 bit 0, or there is
///   no such kind and its +49h has bit 4;
/// - the region's byte from 1841E3;
/// - the faction: its own +47h word for kind 8, else (and when that is 0)
///   the region's type-0Fh faction's (191DA, +21h);
/// - the name (A0AD9, 20h): that faction's when it is an individual
///   (type 4), else the person's (8B48B);
/// - four words drawn (rand) from the seed at its +1Fh.
///
/// The seed is put back - as the first rand() it drew, not as it was.
/// None where the original faults.
pub fn block(m: &mut Machine, obj: u32) -> Option<u32> {
    let saved = random::rand(m);
    let kind = qinit::building_kind(m, m.r16(obj.wrapping_add(0x1B)) as u32);
    memset_at(m, BLOCK, 0, 0x230, CHAR_C, 0xE2, 4);
    if m.r8(obj) == 0x35 {
        let bit = (m.r16(obj.wrapping_add(0x19)) & 0x4000 != 0) as u16;
        m.w16(FLAGS, m.r16(FLAGS) | bit);
    } else if (kind != 0 && m.r8(kind + 6) & 1 != 0) || (kind == 0 && m.r8(obj.wrapping_add(0x49)) & 0x10 != 0) {
        m.w8(FLAGS, m.r8(FLAGS) | 1);
    }
    let region = m.r8(REGION) as u32;
    m.w8(REGION_BYTE, m.r8(REGION_BYTES + region));
    let ruling = |m: &mut Machine| -> Option<u16> {
        let f = politics::region_faction(m, region, 0xF)?;
        Some(m.r16(f.wrapping_add(0x21)))
    };
    let id = if m.r8(obj) == 8 { m.r16(obj.wrapping_add(0x47)) } else { ruling(m)? };
    m.w16(FACTION, id);
    if m.r16(FACTION) == 0 {
        let id = ruling(m)?;
        m.w16(FACTION, id);
    }
    let f = faction::find(m, m.r16(FACTION) as i16 as i32 as u32);
    if f != 0 && m.r8(f) == 4 {
        strcpy_at(m, BLOCK, f + 3, 0x20, CHAR_C, 0xF5);
    } else {
        let name = names::person_name(m, obj)?;
        strcpy_at(m, BLOCK, name, 0x20, CHAR_C, 0xF7);
    }
    if m.faulted() {
        return None;
    }
    random::srand(m, m.r32(obj.wrapping_add(0x1F)));
    for i in 1..5u32 {
        let v = random::rand(m);
        m.w16(WORDS + 2 * i, v as u16);
    }
    random::srand(m, saved);
    (!m.faulted()).then_some(BLOCK)
}
