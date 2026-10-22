//! disease.c: catching diseases.
//!
//! A disease is a child object (kind 0Bh, flags word +15h = 8003h) of the
//! creature, whose block (+47h) holds a copy of the disease's 2Fh-byte
//! record from the table at 186A64:
//!   +00 byte  disease number
//!   +17 word  severity (rolled when the disease is a special one)
//!   +1B word  days to run, rolled between itself and +1D (which then
//!             becomes the days passed: 0) unless it is 0FFh. The table
//!             marks the indefinite diseases with -1 instead, so they
//!             roll range(-1, -1) = -1 and stay indefinite anyway.
//! Creature block fields used: +81 level (level 1 never catches anything);
//! +230 the resistance bytes for the saving throw.

use crate::cstring::memcpy_at;
use crate::machine::Machine;
use crate::random::range;
use crate::spell::saving_throw;

pub const PLAYER: u32 = 0x19_5BE0;
/// The player's class record: byte +1 bit 40h immune to disease, bit 4h
/// immune to the special diseases.
pub const CLASS: u32 = 0x19_5BEC;
const DISEASES: u32 = 0x18_6A64;
const SPECIAL: u32 = 0x18_6D83;
/// Saving-throw modifiers against disease and against the special ones.
const DISEASE_SAVE: u32 = 0x18_DDD4;
const SPECIAL_SAVE: u32 = 0x18_DDE0;

pub trait DiseaseHooks {
    /// 8DCE3: a new child object of `parent` with a block of `size` bytes;
    /// returns the object.
    fn create_object(&mut self, m: &mut Machine, parent: u32, size: u32) -> u32;
}

/// Not immune, the saving throw failed (unless `forced`), not level 1.
fn catches(m: &mut Machine, creature: u32, immune_bit: u8, forced: u32, modifier: u32) -> bool {
    let block = creature + 0x47;
    if block == m.r32(PLAYER) && m.r8(m.r32(CLASS) + 1) & immune_bit != 0 {
        return false;
    }
    if forced == 0 {
        let modifier = m.r32(modifier);
        if saving_throw(m, 2, immune_bit as u32, block, block + 0x230, modifier) == 100 {
            return false;
        }
    }
    m.r8(block + 0x81) != 1
}

/// 65937: `creature` may catch disease number `which`, or (when `list`
/// is not 0) one picked from the FFh-terminated list at `list`. `forced`
/// skips the saving throw. None where the original faults (an empty
/// list makes the dice divide by zero).
pub fn catch_disease(
    m: &mut Machine,
    h: &mut impl DiseaseHooks,
    creature: u32,
    list: u32,
    which: u32,
    forced: u32,
) -> Option<()> {
    if !catches(m, creature, 0x40, forced, DISEASE_SAVE) {
        return Some(());
    }
    let obj = h.create_object(m, creature, 0x2F);
    m.w8(obj, 0xB);
    m.w16(obj + 0x15, 0x8003);
    let rec = obj + 0x47;
    let mut which = which;
    if list != 0 {
        let mut n = 0u32;
        loop {
            let b = m.r8(list.wrapping_add(n));
            n += 1;
            if b == 0xFF {
                break;
            }
        }
        let pick = range(m, 0, n as i32 - 2)?;
        which = m.r8(list.wrapping_add(pick as u32)) as u32;
    }
    memcpy_at(m, rec, DISEASES.wrapping_add(which.wrapping_mul(0x2F)), 0x2F, 0x17_5970, 0x53, 4);
    let days = m.r16(rec + 0x1B) as i16 as i32;
    if days != 0xFF {
        let to = m.r16(rec + 0x1D) as i16 as i32;
        let d = range(m, days, to)?;
        m.w16(rec + 0x1B, d as u16);
    }
    m.w16(rec + 0x1D, 0);
    Some(())
}

/// The special disease `kind`'s ranges: days to run and severity, words
/// in the table at 186D83 (kinds from 80h).
fn special_ranges(m: &Machine, kind: u32) -> [(i32, i32); 2] {
    let at = |k: u32| m.r16(SPECIAL.wrapping_add(kind.wrapping_mul(8).wrapping_sub(0x400)).wrapping_add(k)) as i16 as i32;
    [(at(4), at(6)), (at(0), at(2))]
}

/// 65A8C: `creature` may catch the special disease `kind` (lycanthropy,
/// vampirism: kinds from 80h); `forced` skips the saving throw.
pub fn catch_special(m: &mut Machine, h: &mut impl DiseaseHooks, creature: u32, kind: u32, forced: u32) -> Option<()> {
    if !catches(m, creature, 4, forced, SPECIAL_SAVE) {
        return Some(());
    }
    let obj = h.create_object(m, creature, 0x2F);
    m.w8(obj, 0xB);
    m.w16(obj + 0x15, 0x8003);
    let rec = obj + 0x47;
    m.w8(rec, kind as u8);
    let [days, severity] = special_ranges(m, kind);
    let d = range(m, days.0, days.1)?;
    m.w16(rec + 0x1B, d as u16);
    m.w16(rec + 0x1D, 0);
    let s = range(m, severity.0, severity.1)?;
    m.w16(rec + 0x17, s as u16);
    Some(())
}

/// 65BBA: set up the special disease `kind` in the record at `rec`.
pub fn init_special(m: &mut Machine, rec: u32, kind: u32) -> Option<()> {
    m.w8(rec, kind as u8);
    let [days, severity] = special_ranges(m, kind);
    let d = range(m, days.0, days.1)?;
    m.w16(rec + 0x1B, d as u16);
    let s = range(m, severity.0, severity.1)?;
    m.w16(rec + 0x17, s as u16);
    Some(())
}
