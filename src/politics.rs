//! Region factions and the slow drift of politics (faction.c's region
//! lookup, tamriel.c's time events).
//!
//! Faction records (faction.rs): +00 type, +01 region (FFh none), +02 a
//! byte the region texts index their names by, +1D reputation, +1F power,
//! +21 id, +50 next sibling, +54 first child, +58 parent. The region table
//! at 18F08C holds 50h-byte records for the 62 regions: +2 legal
//! reputation (word, signed), +6 the ruling family's standing (word,
//! 250..4000; above 2000 event 13h runs, below 500 event 14h).

use crate::faction::{COUNT, SEEK_B, TREE, find};
use crate::machine::Machine;
use crate::random::{div0, range};
use crate::talk::{end_event, start_event};

pub const REGIONS: u32 = 0x18_F08C;
pub const REGION_COUNT: u32 = 0x3E;
/// Byte: pardons don't wear off while set.
pub const NO_PARDON_DECAY: u32 = 0x19_62B0;
/// The faction whose power the rulers' standing is measured against.
pub const EMPIRE_ID: u32 = 0x1FE;

/// 19234: depth first from `first`, the faction of type `kind` in region
/// `region`. The search means to remember a region-less faction of the
/// type ([19671C]) as a fallback, but compares the zero-extended region
/// byte with -1, so it never does (kept). None past a depth the original
/// would have overflowed its stack at, or past faction::WALK_STEPS
/// siblings (a cyclic tree).
pub fn search(m: &mut Machine, first: u32, region: u32, kind: u32) -> Option<u32> {
    fn go(m: &mut Machine, first: u32, region: u16, kind: u16, depth: u32) -> Option<u32> {
        if depth > 10_000 {
            m.bound_stop();
            return None;
        }
        let mut f = first;
        let mut steps = 0;
        while f != 0 {
            // a sibling cycle: the original never leaves this loop
            steps += 1;
            if steps > crate::faction::WALK_STEPS {
                m.bound_stop();
                return None;
            }
            if m.r8(f) as u16 == kind && m.r8(f + 1) as u16 == region {
                return Some(f);
            }
            let child = m.r32(f + 0x54);
            if child != 0 {
                let r = go(m, child, region, kind, depth + 1)?;
                if r != 0 {
                    return Some(r);
                }
            }
            f = m.r32(f + 0x50);
        }
        Some(0)
    }
    go(m, first, region as u16, kind as u16, 0)
}

/// 191DA: the faction of type `kind` ruling region `region` (0 if none).
pub fn region_faction(m: &mut Machine, region: u32, kind: u32) -> Option<u32> {
    m.w32(SEEK_B, 0);
    let first = m.r32(TREE);
    let found = search(m, first, region as i16 as i32 as u32, kind as i16 as i32 as u32)?;
    Some(if found != 0 { found } else { m.r32(SEEK_B) })
}

/// 4B7E3: each region with a ruling family (type 7): its standing moves 2%
/// up or down - up when a d0..100 roll falls under 50 + (Empire's power -
/// family's power) / 5 - (standing - 1000) / 25 - clamped to 250..4000;
/// over 2000 event 13h begins, under 500 event 14h, between both end.
/// (The argument the time tick passes is not read.)
pub fn rulers_standing(m: &mut Machine) -> Option<()> {
    for r in 0..REGION_COUNT {
        let family = region_faction(m, r, 7)?;
        if family == 0 {
            continue;
        }
        let empire = find(m, EMPIRE_ID);
        let gap = m.r16(empire + 0x1F) as i16 as i32 - m.r16(family + 0x1F) as i16 as i32;
        let at = REGIONS + r * 0x50 + 6;
        let drift = div0(m.r16(at) as i32 - 1000, 25);
        let chance = div0(gap, 5) + 0x32 - drift;
        let roll = range(m, 0, 100)?;
        let s = m.r16(at) as i32;
        let s = if roll < chance { s * 0x33 / 0x32 } else { s * 0x31 / 0x32 };
        m.w16(at, s as u16);
        let s = m.r16(at) as u32;
        if s > 0xFA0 {
            m.w16(at, 0xFA0);
        } else if s < 0xFA {
            m.w16(at, 0xFA);
        }
        let s = m.r16(at) as u32;
        if s > 0x7D0 {
            start_event(m, r, 0x13)?;
        } else if s < 0x1F4 {
            start_event(m, r, 0x14)?;
        } else {
            end_event(m, r, 0x13);
            end_event(m, r, 0x14);
        }
    }
    Some(())
}

/// 4B66E: every region's legal reputation one step toward 0 (unless
/// [1962B0]), then every faction's reputation (in the record array) clamped
/// to 100 above - and below -100 also set to +100 (kept) - and one step
/// toward 0.
pub fn reputations_fade(m: &mut Machine) {
    if m.r8(NO_PARDON_DECAY) == 0 {
        for r in 0..REGION_COUNT {
            let at = REGIONS + r * 0x50 + 2;
            let v = m.r16(at) as i16;
            if v > 0 {
                m.w16(at, (v - 1) as u16);
            } else if v < 0 {
                m.w16(at, (v + 1) as u16);
            }
        }
    }
    let n = m.r32(COUNT) as i32;
    let mut i: i32 = 0;
    while i < n {
        let at = m.r32(TREE).wrapping_add((i as u32).wrapping_mul(0x5C)).wrapping_add(0x1D);
        let v = m.r16(at) as i16;
        if !(-100..=100).contains(&v) {
            m.w16(at, 100);
        }
        let v = m.r16(at) as i16;
        if v > 0 {
            m.w16(at, (v - 1) as u16);
        } else if v < 0 {
            m.w16(at, (v + 1) as u16);
        }
        i += 1;
    }
}
