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

use crate::character::add_skill_uses;
use crate::damage::{DamageHooks, apply_damage, special, strike_effects};
use crate::fixes;
use crate::machine::Machine;
use crate::random::range;

pub const PLAYER: u32 = 0x19_5BE0;
pub const SWING_TO_HIT: u32 = 0x1A_4B7A;
pub const PLAYER_DEFENCE: u32 = 0x18_DDDC;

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
/// items with all ten enchantment slots in use. `GROUP_BONUS_DROPPED`
/// (fixes.rs) returns the bonus so far there instead.
pub fn enchantment_bonus(
    m: &mut Machine,
    h: &mut impl DamageHooks,
    item: u32,
    attacker: u32,
    target: u32,
) -> Option<i32> {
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
            return Some(if m.fix(&fixes::GROUP_BONUS_DROPPED) { bonus } else { 0 });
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
            apply_damage(m, h, attacker.wrapping_sub(0x47), (lvl >> 2) + 1, 0)?;
        }
    }
    Some(bonus)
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
#[allow(clippy::too_many_arguments)]
pub fn to_hit(
    m: &mut Machine,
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
    // +115h is Dodging (skill 14h); the original takes the attacker's off
    // its own aim - `DODGING_INVERTED` (fixes.rs) the target's
    let dodger = if m.fix(&fixes::DODGING_INVERTED) { target } else { attacker };
    c = c.wrapping_sub(w(m, dodger + 0x115) / 4);
    let crit = w(m, attacker + 0x169);
    if range(m, 1, 100).unwrap() < crit {
        c = c.wrapping_add(crit / 10);
    }
    if attacker == player {
        add_skill_uses(m, 0x22, 1);
    }
    if target == player {
        add_skill_uses(m, 0x14, 1);
    }
    c = c.wrapping_sub(50).clamp(3, 0x61);
    range(m, 0, 100).unwrap() <= c
}

/// Global flags and pointers the blow reads.
pub const PLAYER_OBJECT: u32 = 0x19_5AA0;
pub const CAMERA_OBJECT: u32 = 0x19_5AA4;
pub const MODE: u32 = 0x19_6274;
pub const LAST_WEAPON: u32 = 0x19_5AA8;
pub const SWING_DAMAGE: u32 = 0x1A_4B7C;
pub const STRENGTH_MOD: u32 = 0x19_5A08;
pub const SPLASH_ANGLE: u32 = 0x19_5ABC;
pub const EXPERTISE: u32 = 0x19_5BEC;
pub const DAMAGE_BOOST: u32 = 0x19_628E;
pub const BLOW_ABORT: u32 = 0x19_629C;
/// Body part struck, by a 0..19 roll.
pub const PART_ROLL: u32 = 0x17_A15A;
/// Skill of each weapon kind; 1Eh (hand to hand) without a weapon.
pub const WEAPON_SKILL: u32 = 0x17_886C;
/// Word mask per weapon kind, tested against the class's expertise byte.
pub const WEAPON_MASK: u32 = 0x18_867D;
/// Word to-hit bonus per material; a tenth of it is added to damage.
pub const MATERIAL_BONUS: u32 = 0x17_CF72;
/// Damage dice per weapon kind: (min, max) words.
pub const WEAPON_DICE: u32 = 0x17_CF86;
/// Armour slot covering each body part.
pub const PART_ARMOUR: u32 = 0x18_513E;
/// Miss sounds per weapon kind (words), and creature kinds with their own.
pub const MISS_SOUND: u32 = 0x17_A21A;
pub const MISS_KINDS: u32 = 0x17_A240;
/// The "Successful backstab!" text pointer and the weak-material message.
pub const BACKSTAB_TEXT: u32 = 0x18_506F;
pub const MATERIAL_TEXT: u32 = 0x17_0968;

/// Calls a blow makes into other systems (with the monster specials of
/// damage.c, which run ported).
pub trait BlowHooks: crate::damage::HitHooks + DamageHooks {
    /// 2F72F: knock-back on the target (`knock_back`, run for real unless
    /// an implementer answers it).
    fn splash(&mut self, m: &mut Machine, target: u32, force: i32, angle: u32, size: i32) {
        crate::damage::knock_back(m, target, force, angle, size);
    }
    /// 601ED (equip.c): an item wears by the damage.
    fn wear(&mut self, m: &mut Machine, item: u32, dealt: i32);
}

/// 2F9EE: the sound of a miss. `weapon` is the weapon's block (0: none,
/// the fist sound 176h), `kind` the target's creature kind.
///
/// Kept bug: creature kinds listed at 17A240 were meant to get their own
/// sound half the time, but the test `rand() < 8000h` always passes, so
/// they always do (and the roll is spent).
pub fn miss_sound(m: &mut Machine, weapon: u32, kind: u32) -> u32 {
    if weapon == 0 {
        return 0x176;
    }
    let table = |m: &Machine| m.r16(MISS_SOUND + 2 * m.r16(weapon + 0x22) as u32) as i16 as i32 as u32;
    if kind == 0xFFFF_FFFF || kind == 200 {
        return table(m);
    }
    // A1079 is memchr(17A240, kind, 1Ch)
    let listed = (0..0x1C).any(|i| m.r8(MISS_KINDS + i) == kind as u8);
    if listed && crate::random::rand(m) < 0x8000 {
        return range(m, 0x123, 0x12B).unwrap() as u32;
    }
    table(m)
}

/// The backstab roll after a damage roll: triple it on 1..100 <= skill.
fn backstab_roll(m: &mut Machine, h: &mut impl BlowHooks, backstab: i32, dmg: &mut i32) -> Option<()> {
    if backstab != 0 && range(m, 1, 100)? <= backstab {
        *dmg = dmg.wrapping_mul(3);
        let text = m.r32(BACKSTAB_TEXT);
        h.message(m, text);
    }
    Some(())
}

fn splash(m: &mut Machine, h: &mut impl BlowHooks, target: u32, dealt: i32) {
    let angle = m.r32(SPLASH_ANGLE);
    h.splash(m, target, dealt.wrapping_mul(10), angle, dealt.wrapping_mul(2));
}

/// Whether the class is expert with the weapon whose block is `wb` (its
/// kind's mask at 18867D against the class's expertise byte +0Dh).
fn expert(m: &Machine, wb: u32) -> bool {
    let mask = m.r16(WEAPON_MASK + 2 * m.r16(wb + 0x22) as u32) as i16 as i32;
    mask & m.r8(m.r32(EXPERTISE) + 0xD) as i32 != 0
}

/// 2D62F's skill and chance for the blow of `a` (the attacker's +47h
/// block) with `weapon` (0 bare hands): the weapon kind's skill (1Eh,
/// hand to hand, without a weapon or for races from 9), its value, and
/// for the player the level added where the class is expert with the
/// weapon. Kept bug: bare hands never test the expertise -
/// `HAND_TO_HAND_EXPERTISE` (fixes.rs) tests the class's Hand-to-Hand bit
/// (the class maker's option 2, bit 4 of +0Dh: 1808FE's names).
pub fn blow_chance(m: &Machine, a: u32, weapon: u32) -> (u32, i32) {
    let wb = weapon.wrapping_add(0x47);
    let player = m.r32(PLAYER);
    let skill = if weapon != 0 && m.r16(wb + 0x20) == 3 && m.r8(player + 0x43) < 9 {
        m.r8(WEAPON_SKILL + m.r16(wb + 0x22) as u32) as u32
    } else {
        0x1E
    };
    let mut chance = m.r16(a.wrapping_add(skill * 6).wrapping_add(0x9D)) as i16 as i32;
    if skill != 0x1E && a == player && expert(m, wb) {
        chance = chance.wrapping_add(m.r8(player + 0x81) as i32);
    }
    if skill == 0x1E && a == player && m.fix(&fixes::HAND_TO_HAND_EXPERTISE) && m.r8(m.r32(EXPERTISE) + 0xD) & 4 != 0 {
        chance = chance.wrapping_add(m.r8(player + 0x81) as i32);
    }
    (skill, chance)
}

/// 2D62F: `attacker` strikes `target` (objects; their blocks are +47h)
/// with the weapon in `slot`. Covers both a weapon blow and the five
/// natural attacks of a creature (block 1DDh: five (min, max) word pairs).
///
/// `stale` is the stack word the original never initialises before the
/// player's bare-handed blow adds its damage to it (ebp-2Ch); a nonzero
/// sum then plays the hit sound rather than the miss sound. Callers pass
/// whatever the original would hold there. (A damage roll over an empty
/// range divides by zero; the game's divide-error handler makes it the
/// range's low end, see `random::range`.)
pub fn blow(m: &mut Machine, h: &mut impl BlowHooks, attacker: u32, target: u32, slot: u32, stale: i32) -> Option<()> {
    let w = |m: &Machine, at: u32| m.r16(at) as i16 as i32;
    if m.r8(MODE) == 0x15 {
        return Some(());
    }
    let is_player = attacker == m.r32(PLAYER_OBJECT);
    if is_player && range(m, 1, 100)? <= 0x14 {
        // the player's battle cry, by race and sex
        let p = m.r32(PLAYER);
        let cam = m.r32(CAMERA_OBJECT);
        let base = match m.r8(p + 0x43) {
            8 if m.r16(p + 0x40) & 1 != 0 => Some(0x2829),
            8 => Some(0x283D),
            9 => Some(0x276B),
            10 => Some(0x279D),
            _ => None,
        };
        if let Some(base) = base {
            let id = (crate::random::rand(m) & 1) + base;
            h.sound(m, id, cam, 100);
        }
    }
    let roll = range(m, 0, 0x13)? as u32;
    let part = m.r8(PART_ROLL + roll) as u32;
    let a = attacker.wrapping_add(0x47);
    let t = target.wrapping_add(0x47);
    let weapon_at = a.wrapping_add(slot.wrapping_mul(4)).wrapping_add(0x16F);
    let weapon = m.r32(weapon_at);
    m.w32(LAST_WEAPON, weapon);
    let wb = weapon.wrapping_add(0x47);
    let player = m.r32(PLAYER);
    let (skill, mut chance) = blow_chance(m, a, weapon);
    let expert = |m: &Machine| expert(m, wb);
    let mut backstab = 0;
    if is_player {
        if m.r8(target + 0x2D5) == 0x39 {
            return Some(());
        }
        if m.r8(target + 0x2D6) > 2 {
            chance = chance.wrapping_add(w(m, player + 0x10F));
            add_skill_uses(m, 0x13, 1);
            backstab = w(m, player + 0x10F);
        }
        add_skill_uses(m, skill as i32, 1);
    }
    if skill == 0x1E {
        let mut total;
        if is_player {
            total = stale;
            // fixes::FORBIDDEN_HAND_TO_HAND: a class forbidding hand to
            // hand (+0Eh bit 2) doesn't land a bare-handed blow (the
            // original never looks; only the equip check 98CE4 does)
            let forbidden = m.fix(&fixes::FORBIDDEN_HAND_TO_HAND) && m.r16(m.r32(EXPERTISE) + 0xE) & 4 != 0;
            if !forbidden && to_hit(m, a, t, part, chance, -1, 0) {
                let hth = w(m, player + 0x151);
                let mut dmg = range(m, hth / 10 + 1, hth / 5 + 1)?;
                backstab_roll(m, h, backstab, &mut dmg)?;
                let dealt = apply_damage(m, h, target, dmg, 0)?.wrapping_add(w(m, SWING_DAMAGE));
                crate::effect::reveal(m, attacker)?;
                if dealt != 0 {
                    total = total.wrapping_add(dealt);
                    splash(m, h, target, dealt);
                }
            }
        } else {
            total = 0;
            for i in 0..5 {
                let odds = 50 - (m.r8(player + 0x82) as i32 - 2) * 10;
                let r = crate::random::rand(m) as i32 % 100;
                let pair = a + 4 * i + 0x1DD;
                if !(r < odds && m.r16(pair) != 0 && to_hit(m, a, t, part, chance, -1, 0)) {
                    continue;
                }
                let mut dmg = range(m, m.r16(pair) as i32, m.r16(pair + 2) as i32)?;
                backstab_roll(m, h, backstab, &mut dmg)?;
                let dealt = apply_damage(m, h, target, dmg, 0)?;
                total = total.wrapping_add(dealt);
                if dealt != 0 {
                    crate::damage::monster_hit(m, h, attacker, target);
                }
                if m.r8(attacker) == 0x12 {
                    special(m, h, attacker, target, dealt)?;
                }
            }
        }
        if total != 0 {
            let id = (crate::random::rand(m) & 1) + 0x17C;
            h.sound(m, id, target, 0x6E);
            crate::effect::reveal(m, attacker)?;
        } else {
            let id = miss_sound(m, 0, m.r8(t + 0x1FA) as u32);
            h.sound(m, id, target, 0x6E);
        }
        return Some(());
    }
    let material = m.r8(wb + 0x36);
    let weak = m.r8(t + 0x42) > material;
    if weak && is_player {
        h.message(m, MATERIAL_TEXT);
    }
    let kind = m.r16(wb + 0x22) as u32;
    let material_bonus = w(m, MATERIAL_BONUS + 2 * material as u32);
    if weak || !to_hit(m, a, t, part, chance, kind as i32, material_bonus) {
        let id = miss_sound(m, wb, m.r8(t + 0x1FA) as u32);
        h.sound(m, id, target, 0x6E);
        return Some(());
    }
    let mut dmg = range(m, w(m, WEAPON_DICE + 4 * kind), w(m, WEAPON_DICE + 4 * kind + 2))?;
    let (race, level) = (m.r8(a + 0x43), m.r8(a + 0x81) as i32);
    if race == 1 && kind < 0x10 {
        dmg = dmg.wrapping_add(level / 3);
    }
    if race == 5 && kind >= 0x10 {
        dmg = dmg.wrapping_add(level / 3);
    }
    if race == 3 {
        dmg = dmg.wrapping_add(level >> 2);
    }
    if is_player {
        dmg = dmg.wrapping_add(w(m, SWING_DAMAGE));
        if expert(m) {
            dmg = dmg.wrapping_add(m.r8(player + 0x81) as i32 / 3 + 1);
        }
    }
    let boost = m.r8(DAMAGE_BOOST) != 0;
    if m.r16(player + 0x40) & 0x200 != 0 && boost {
        dmg = dmg.wrapping_add(dmg.wrapping_shl(6) / 256);
    }
    if boost {
        dmg = dmg.wrapping_add(dmg.wrapping_shl(5) / 256);
    }
    if m.r8(t + 0x43) == 0xF {
        // skeletal warriors: silver doubles; anything but flag 10h halves
        if material == 2 {
            dmg = dmg.wrapping_shl(1);
        }
        if m.r16(wb + 0x2A) & 0x10 == 0 {
            dmg >>= 1;
        }
    }
    dmg = dmg.wrapping_add(material_bonus / 10);
    let strength = w(m, a + 0x20).wrapping_add(m.r32(STRENGTH_MOD) as i32).wrapping_sub(50);
    dmg = dmg.wrapping_add(strength / 5);
    if dmg < 1 {
        dmg = 0;
    }
    dmg = dmg.wrapping_add(enchantment_bonus(m, h, wb, a, t)?);
    backstab_roll(m, h, backstab, &mut dmg)?;
    let source = m.r32(weapon_at);
    let dealt = apply_damage(m, h, target, dmg, source)?;
    if m.r8(BLOW_ABORT) != 0 {
        return Some(());
    }
    if is_player && dealt != 0 {
        splash(m, h, target, dealt);
    }
    if dealt == 0 {
        return Some(());
    }
    let coat = m.r32(m.r32(weapon_at) + 0x3F);
    if coat != 0 {
        // the poison (65A8C) takes, and the coating is used up (8DA4D)
        let kind = m.r8(coat + 0x47) as u32;
        crate::disease::catch_special(m, target, kind, 0)?;
        let coat = m.r32(m.r32(weapon_at) + 0x3F);
        crate::object::delete_one(m, coat)?;
    }
    crate::effect::reveal(m, attacker)?;
    strike_effects(m, h, wb, attacker, target, dealt)?;
    if m.r8(attacker) == 0x12 {
        special(m, h, attacker, target, dealt)?;
    }
    let id = range(m, 0, 4)? as u32 + 0x17A;
    h.sound(m, id, target, 0x6E);
    let item = m.r32(weapon_at);
    if item != 0 {
        h.wear(m, item, dealt);
    }
    let armour = m.r32(t.wrapping_add(4 * m.r8(PART_ARMOUR + part) as u32).wrapping_add(0x16F));
    if armour != 0 {
        h.wear(m, armour, dealt);
    }
    Some(())
}
