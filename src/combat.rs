//! damage.c's combat formulas: the to-hit roll, damage of a blow,
//! enchantment bonuses against a target's kind.
//!
//! Combat code works on the "+47h block" of an entity (the creature or
//! character data that follows the 47h-byte object header). Offsets below
//! are into that block unless marked "object".
//!   26, 2E   word  attributes compared /10 in to-hit (attacker minus target)
//!   43       byte  race / career kind (< 2Bh: a class, so +40 to be hit)
//!   44+part  sbyte armour value by body part
//!   7C, 7E   word  fatigue, max fatigue (below max/8 = exhausted)
//!   81       byte  level
//!   115      word  subtracted /4 from to-hit
//!   169      word  critical strike chance: rand 1..100 below it adds it/10
//!   1FB      word  to-hit bonus
//!   234      word  bit 4: exhaustion matters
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
    let exhausted = |m: &Machine, e: u32| w(m, e + 0x7C) < w(m, e + 0x7E) >> 3 && m.r16(e + 0x234) & 4 != 0;
    let mut c = chance;
    if exhausted(m, attacker) {
        c = c.wrapping_add(5);
    }
    if exhausted(m, target) {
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
