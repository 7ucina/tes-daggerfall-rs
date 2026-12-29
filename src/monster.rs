//! moninit.c: outfitting a creature once 78566 has made it - its health
//! dice, its spells, its equipment and a poisoned weapon now and then.
//!
//! Creature object (block = object + 47h):
//!   block +43h  career (monsters below 2Bh; from 2Bh class-based people)
//!   block +44h  seven attribute bytes, clamped to 60 when above 50 by 792C1
//!   block +81h  level
//!   block +8Dh/+8Fh spell points, maximum
//!   block +9Dh+6n skills (n = 22..27 the magic schools, set to 80 by 7909F)
//!   block +16Fh 27 equipment slots (dwords, cleared by 792C1)
//!   block +1FAh the creature's own id byte (object +241h; 80h+ class people,
//!               8Bh the one that poisons its weapon 60% of the time)
//! Career records: 1Dh bytes at 18487A + 1Dh * career (+4 word flags at
//! 18487E: bit 2 = class people cast spells).
//!
//! Children made here (with ids from new_id of the owner's id kind):
//!   kind 16h, flags 3, no block: the spell container; under it kind 9,
//!     flags 1, 59h-byte blocks copied from the spellbook entry whose
//!     +49h byte is the listed spell id.
//!   kind 2, 6Bh-byte items (itemgen 5E37F) for the equipment slots.
//!   kind 2Fh-byte poison objects (65BBA kinds 80h..87h) under a weapon.

use crate::cstring::{memcpy_at, memset_at};
use crate::itemgen::{self, item_in_range};
use crate::machine::{MEM_TOP, Machine};
use crate::object::{create_child, new_id};
use crate::random::{rand, range};

pub const PLAYER: u32 = 0x19_5BE0;
/// The spellbook: entries of 59h bytes, the spell id at +49h.
pub const SPELLBOOK: u32 = 0x19_5B04;
const CAREER_FLAGS: u32 = 0x18_487E;
const CLASS_SPELLS: u32 = 0x18_794A;
const MONINIT_C: u32 = 0x17_6844;

pub trait MonsterHooks: itemgen::ItemHooks {
    /// 4D195: called after a tier of equipment is handed out.
    fn outfitted(&mut self, m: &mut Machine, creature: u32);
}

/// 78D28: `dice` d8 plus `base` (a monster's health).
pub fn monster_health(m: &mut Machine, dice: i32, base: i32) -> i32 {
    let mut total = 0i32;
    for _ in 0..dice.max(0) {
        total = total.wrapping_add(range(m, 1, 8).unwrap());
    }
    total.wrapping_add(base)
}

/// 78D83: `level` rolls of d`die` plus `base` (a class person's health).
/// (A die of 0 divides by zero: the divide-error handler makes each
/// roll 1.)
pub fn class_health(m: &mut Machine, die: i32, base: i32, level: i32) -> Option<i32> {
    let mut total = 0i32;
    for _ in 0..level.max(0) {
        total = total.wrapping_add(range(m, 1, die)?);
    }
    Some(total.wrapping_add(base))
}

/// 7909F: spell points (level * 10 + 100), the six magic schools at 80, a
/// spell container and a copy of each listed spell (FFh-terminated list
/// of spell ids) from the spellbook. The spellbook search has no bound:
/// None where it runs off the address space, as the original faults.
pub fn give_spells(m: &mut Machine, creature: u32, list: u32) -> Option<()> {
    let block = creature + 0x47;
    let sp = (m.r8(block + 0x81) as u16).wrapping_mul(10).wrapping_add(100);
    m.w16(block + 0x8F, sp);
    m.w16(block + 0x8D, sp);
    for k in 0..6 {
        m.w16(block + 0x121 + 6 * k, 0x50);
    }
    let kind = m.r32(creature + 0x1F) >> 16;
    let holder = create_child(m, creature, 0, 0)?;
    m.w8(holder, 0x16);
    m.w16(holder + 0x15, 3);
    let id = new_id(m, kind);
    m.w32(holder + 0x1F, id);
    let mut i = 0u32;
    loop {
        let want = m.r8(list.wrapping_add(i));
        if want == 0xFF {
            return Some(());
        }
        let book = m.r32(SPELLBOOK);
        let mut n = 0u32;
        let entry = loop {
            let e = n.wrapping_mul(0x59).wrapping_add(book);
            if e.checked_add(0x4A).is_none_or(|end| end > MEM_TOP) {
                return None;
            }
            if m.r8(e + 0x49) == want {
                break e;
            }
            n = n.wrapping_add(1);
        };
        let spell = create_child(m, holder, 0, 0x59)?;
        m.w8(spell, 9);
        m.w16(spell + 0x15, 1);
        let id = new_id(m, kind);
        m.w32(spell + 0x1F, id);
        memcpy_at(m, spell + 0x47, entry, 0x59, MONINIT_C, 0x172, 4);
        i = i.wrapping_add(1);
    }
}

/// 7921F: with `chance` percent, an item of `group` with kind lo..hi
/// under `owner`, rolled again while its kind is `exclude` (FFFFFFFF:
/// never). Returns the item object, 0 when the chance failed.
#[allow(clippy::too_many_arguments)]
pub fn maybe_item(
    m: &mut Machine,
    h: &mut impl MonsterHooks,
    owner: u32,
    group: u32,
    lo: u32,
    hi: u32,
    exclude: u32,
    chance: i32,
) -> Option<u32> {
    if range(m, 1, 100)? > chance {
        return Some(0);
    }
    let item = create_child(m, owner, 0, 0x6B)?;
    m.w8(item, 2);
    let id = new_id(m, m.r32(owner + 0x1F) >> 16);
    m.w32(item + 0x1F, id);
    loop {
        item_in_range(m, h, group & 0xFFFF, lo, hi, item + 0x47)?;
        if m.r16(item + 0x47 + 0x22) as u32 != exclude {
            return Some(item);
        }
    }
}

/// 7977F: a poison (65BBA kind 80h..87h) on `weapon`.
pub fn poison_weapon(m: &mut Machine, weapon: u32) -> Option<()> {
    let p = create_child(m, weapon, 0, 0x2F)?;
    let parent = m.r32(p + 0x43);
    let id = new_id(m, m.r32(parent.wrapping_add(0x1F)) >> 16);
    m.w32(p + 0x1F, id);
    let kind = range(m, 0, 7)? as u32 + 0x80;
    crate::disease::init_special(m, p + 0x47, kind)
}

/// 792C1: clear the equipment slots and hand out tier `tier`'s equipment
/// (0 light, 1 and 2 heavier with better odds; others nothing), clamp
/// attribute bytes above 50 to 60, and from player level 2 maybe poison
/// the weapon.
pub fn equip(m: &mut Machine, h: &mut impl MonsterHooks, creature: u32, block: u32, tier: u32) -> Option<()> {
    memset_at(m, block + 0x16F, 0, 0x6C, MONINIT_C, 0x190, 0x6C);
    // a slot gets maybe_item(group, lo, hi, exclude, chance)
    #[allow(clippy::too_many_arguments)]
    fn put(m: &mut Machine, h: &mut impl MonsterHooks, creature: u32, block: u32, slot: u32, g: u32, lo: u32, hi: u32, ex: u32, ch: i32) -> Option<()> {
        let it = maybe_item(m, h, creature, g, lo, hi, ex, ch)?;
        m.w32(block + slot, it);
        Some(())
    }
    let armour = |chance| [(0x19F, 5), (0x1A3, 4), (0x1AB, 3), (0x1B7, 0), (0x1CB, 2), (0x1D7, 6)].map(|(s, k)| (s, k, chance));
    match tier {
        0 => {
            put(m, h, creature, block, 0x1BB, 3, 5, 7, u32::MAX, 100)?;
            put(m, h, creature, block, 0x1C3, 2, 7, 8, u32::MAX, 0x32)?;
            if m.r32(block + 0x1C3) == 0 {
                put(m, h, creature, block, 0x1C3, 3, 0, 3, 2, 0x32)?;
            }
            for (slot, k, ch) in armour(0x32) {
                put(m, h, creature, block, slot, 2, k, k, u32::MAX, ch)?;
            }
            h.outfitted(m, creature);
        }
        1 | 2 => {
            put(m, h, creature, block, 0x1BB, 3, 9, 0xE, u32::MAX, 100)?;
            for (slot, k, ch) in armour(if tier == 1 { 0x4B } else { 0x5A }) {
                put(m, h, creature, block, slot, 2, k, k, u32::MAX, ch)?;
            }
            h.outfitted(m, creature);
        }
        _ => {}
    }
    // the cap is 60 (kept: 51..59 are raised to it; not with EnemyArmourCap)
    let cap = if m.fix(&crate::fixes::ENEMY_ARMOUR_CAP) { 0x3C } else { 0x32 };
    for i in 0..7 {
        if m.r8(block + 0x44 + i) as i8 > cap {
            m.w8(block + 0x44 + i, 0x3C);
        }
    }
    if m.r8(m.r32(PLAYER) + 0x81) < 2 {
        return Some(());
    }
    let own = m.r8(block + 0x1FA);
    let weapon = m.r32(block + 0x1BB);
    if own >= 0x80 && weapon != 0 {
        let chance = if own == 0x8B { 0x3C } else { 5 };
        if range(m, 1, 100)? < chance {
            poison_weapon(m, weapon)?;
        }
    } else if ((7..=8).contains(&own) || own == 0xC) && range(m, 1, 100)? < 5 {
        poison_weapon(m, weapon)?;
    }
    Some(())
}

/// 78DDD: a creature's spells and equipment by career: monsters by a
/// fixed list (lists of spell ids at 187914..; equipment tiers for
/// careers 7, 8, 0Ch, 15h, 18h); class people (career 2Bh and up) a
/// random tier 0 or 1 and, when their career casts, the spells for
/// level / 3 (at most 6).
pub fn outfit(m: &mut Machine, h: &mut impl MonsterHooks, creature: u32) -> Option<()> {
    let block = creature + 0x47;
    let career = m.r8(block + 0x43);
    if career >= 0x2B {
        let tier = rand(m) & 1;
        equip(m, h, creature, block, tier)?;
        if m.r16(CAREER_FLAGS + career as u32 * 0x1D) & 2 != 0 {
            let band = (m.r8(block + 0x81) as u32 / 3).min(6);
            let list = m.r32(CLASS_SPELLS + band * 4);
            give_spells(m, creature, list)?;
        }
        return Some(());
    }
    let spells = |m: &mut Machine, list: u32| give_spells(m, creature, list);
    match career {
        1 => spells(m, 0x18_7914)?,
        7 => equip(m, h, creature, block, 0)?,
        8 | 0xC => equip(m, h, creature, block, 1)?,
        0x12 => spells(m, 0x18_7919)?,
        0x15 => {
            equip(m, h, creature, block, 0)?;
            spells(m, 0x18_791B)?;
        }
        0x17 => spells(m, 0x18_7921)?,
        0x18 => equip(m, h, creature, block, 2)?,
        0x19 => spells(m, 0x18_7924)?,
        0x1A => spells(m, 0x18_7927)?,
        0x1B => spells(m, 0x18_792A)?,
        0x1C => spells(m, 0x18_792E)?,
        0x1D => spells(m, 0x18_7930)?,
        0x1E => spells(m, 0x18_7933)?,
        0x1F => spells(m, 0x18_7936)?,
        0x20 => spells(m, 0x18_793C)?,
        0x21 => spells(m, 0x18_7942)?,
        _ => {}
    }
    Some(())
}
