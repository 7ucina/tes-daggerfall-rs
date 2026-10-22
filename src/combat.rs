//! damage.c's combat formulas: the to-hit roll, damage of a blow,
//! enchantment bonuses against a target's kind.
//!
//! Combat code works on the "+47h block" of an entity (the creature or
//! character data that follows the 47h-byte object header). Offsets below
//! are into that block unless marked "object".
//!   26, 2E   word  attributes compared /10 in to-hit (attacker minus target)
//!   43       byte  race / career kind (< 2Bh: a class, so +40 to be hit)
//!   44+part  sbyte armour value by body part
//!   7C, 7E   word  health, max health (object C3h/C5h; 2E914 subtracts damage)
//!   81       byte  level
//!   115      word  subtracted /4 from to-hit
//!   169      word  critical strike chance: rand 1..100 below it adds it/10
//!   1FB      word  to-hit bonus
//!   234      word  bit 4: berserker (to-hit +5 below 1/8 health, -5 to be hit)
//!   23A      byte  enchantment bits against the four target groups
//! Globals:
//!   195BE0 dword player's block
//!   1A4B7A word  swing-direction to-hit bonus (weapons.c 72AC7)
//!   18DDDC dword to-hit penalty when the player is the target

use crate::machine::Machine;
use crate::random::range;

pub const PLAYER: u32 = 0x19_5BE0;
pub const SWING_TO_HIT: u32 = 0x1A_4B7A;
pub const PLAYER_DEFENCE: u32 = 0x18_DDDC;

/// Routines a blow reaches outside the formulas.
pub trait CombatHooks {
    /// 3D01C (sheet.c): tally a use of a skill toward advancement.
    fn tally_skill(&mut self, m: &mut Machine, skill: u32, times: u32);
    /// 2E914: deal `amount` damage to the entity object (header, not block)
    /// from `source` (an item object or 0); returns the damage dealt.
    fn damage(&mut self, m: &mut Machine, entity: u32, amount: i32, source: u32) -> i32;
}

/// Group (0 undead/daedra.. as the 184FD7 table assigns) of each creature
/// or class kind, for enchantments and class bonuses against groups.
pub const KIND_GROUP: u32 = 0x18_4FD7;

/// 2E55C: an item's (and the attacker's class) bonus to damage against the
/// target's group. `item` is the item's block: 10 enchantments at 43h as
/// (type, parameter) words, -1 ending the list. Type 4 adds the attacker's
/// level against its parameter's group, 14h subtracts it, and 15h with
/// parameter 0 hurts the wielder level/4+1 (via 2E914).
///
/// Kept bug: reaching the -1 that ends a list returns 0, discarding the
/// whole bonus, the class bits at 23Ah included, so they only count for
/// items with all ten enchantment slots in use.
pub fn enchantment_bonus(m: &mut Machine, h: &mut impl CombatHooks, item: u32, attacker: u32, target: u32) -> i32 {
    let group = m.r8(KIND_GROUP + m.r8(target + 0x43) as u32);
    let level = m.r8(attacker + 0x81) as i32;
    let bits = m.r8(attacker + 0x23A);
    let mut bonus = 0i32;
    if bits != 0 {
        for g in 0..4u8 {
            if bits & (1 << g) != 0 && group == g {
                bonus = bonus.wrapping_add(level);
            }
        }
        for g in 0..4u8 {
            if bits & (0x10 << g) != 0 && group == g {
                bonus = bonus.wrapping_sub(level);
            }
        }
    }
    for k in 0..10 {
        let at = item + 0x43 + 4 * k;
        let kind = m.r16(at) as i16;
        if kind == -1 {
            return 0;
        }
        let param = m.r16(at + 2);
        if kind == 4 && param == group as u16 {
            bonus = bonus.wrapping_add(m.r8(attacker + 0x81) as i32);
        }
        if kind == 0x14 && param == group as u16 {
            bonus = bonus.wrapping_sub(m.r8(attacker + 0x81) as i32);
        }
        if kind == 0x15 && param == 0 {
            let lvl = m.r8(attacker + 0x81) as i32;
            h.damage(m, attacker.wrapping_sub(0x47), (lvl >> 2) + 1, 0);
        }
    }
    bonus
}

/// 2E8AE: heal `amount` health, capped at the maximum; returns what was
/// actually added. Signed 16-bit fields.
pub fn heal(m: &mut Machine, block: u32, amount: i32) -> i32 {
    let cur = (m.r16(block + 0x7C) as i16).wrapping_add(amount as i16);
    m.w16(block + 0x7C, cur as u16);
    let max = m.r16(block + 0x7E) as i16;
    if cur > max {
        m.w16(block + 0x7C, max as u16);
        return amount.wrapping_sub(cur as i32 - max as i32);
    }
    amount
}

/// 2E032: does the attack land? `part` indexes the target's armour,
/// `chance` is the base (skill), `weapon` the weapon kind (-1 hand to
/// hand; < 10h melee, else missile), `bonus` the material bonus.
pub fn to_hit(
    m: &mut Machine,
    h: &mut impl CombatHooks,
    attacker: u32,
    target: u32,
    part: u32,
    chance: i32,
    weapon: i32,
    bonus: i32,
) -> bool {
    let w = |m: &Machine, a: u32| m.r16(a) as i16 as i32;
    let berserk = |m: &Machine, e: u32| w(m, e + 0x7C) < w(m, e + 0x7E) >> 3 && m.r16(e + 0x234) & 4 != 0;
    let mut c = chance;
    if berserk(m, attacker) {
        c = c.wrapping_add(5);
    }
    if berserk(m, target) {
        c = c.wrapping_sub(5);
    }
    let player = m.r32(PLAYER);
    if attacker == player {
        c = c.wrapping_add(w(m, SWING_TO_HIT));
    }
    if target == player {
        c = c.wrapping_sub(m.r32(PLAYER_DEFENCE) as i32);
    }
    c = c.wrapping_add(bonus);
    c = c.wrapping_add((w(m, attacker + 0x26) - w(m, target + 0x26)) / 10);
    c = c.wrapping_add((w(m, attacker + 0x2E) - w(m, target + 0x2E)) / 10);
    c = c.wrapping_add(m.r8(target.wrapping_add(part).wrapping_add(0x44)) as i8 as i32);
    if m.r8(target + 0x43) < 0x2B {
        c = c.wrapping_add(40);
    }
    c = c.wrapping_add(w(m, attacker + 0x1FB));
    let (race, level) = (m.r8(attacker + 0x43), m.r8(attacker + 0x81) as i32);
    if race == 1 && weapon < 0x10 {
        c = c.wrapping_add(level / 3);
    }
    if race == 5 && weapon >= 0x10 {
        c = c.wrapping_add(level / 3);
    }
    if race == 3 {
        c = c.wrapping_add(level >> 2);
    }
    c = c.wrapping_sub(w(m, attacker + 0x115) / 4);
    let crit = w(m, attacker + 0x169);
    if range(m, 1, 100).unwrap() < crit {
        c = c.wrapping_add(crit / 10);
    }
    if attacker == player {
        h.tally_skill(m, 0x22, 1);
    }
    if target == player {
        h.tally_skill(m, 0x14, 1);
    }
    c = c.wrapping_sub(50).clamp(3, 0x61);
    range(m, 0, 100).unwrap() <= c
}
