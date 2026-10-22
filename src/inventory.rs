//! inven.c / equip.c: item wear, repair top-up, class restrictions and
//! equipping into the player's slots.
//!
//! Items are kind-2 objects; their item block (+47h, layout in itemgen.rs)
//! holds +2C condition, +2E maximum condition, +2A flags (bit 4: two-handed),
//! +30 a byte the type-3 enchantment takes off spell points, +36 material,
//! +37 armour class, +43 ten (type, parameter) enchantment pairs ended by -1.
//!
//! The player record [195BE0] holds 27 equipment slots, dwords at +16F
//! (object pointers, 0 = empty); +8A flags (bit 2 set by type-9
//! enchantments), +8D/+8F spell points and their maximum, +9D + 6n skills.
//! The class record [195BEC]: +0B forbidden materials (bit per material),
//! +0E forbidden equipment: bits 6..8 armour classes, 9..12 shields (armour
//! kinds 7..10), and weapon kinds by the mask table at 18867D.

use crate::cstring::memcpy_at;
use crate::machine::{MEM_TOP, Machine};
use crate::random::range;
use crate::spell::{has_effect, spell_cost};

pub const PLAYER: u32 = 0x19_5BE0;
pub const CLASS: u32 = 0x19_5BEC;
pub const PLAYER_ENTITY: u32 = 0x19_5AA0;
pub const WORLD: u32 = 0x19_5AC4;
pub const SPELLBOOK: u32 = 0x19_5B04;
pub const CLOCK: u32 = 0x19_5BF4;
/// Repair waiting to be added to the next item (96ECC).
pub const REPAIR: u32 = 0x19_5B84;
/// Nonzero: items with enchantments may be topped up too.
pub const REPAIR_MAGIC: u32 = 0x19_5DBC;
/// Clock stamp of the last type-5 enchantment equipped.
pub const TYPE5_STAMP: u32 = 0x19_5B44;
const WEAPON_MASKS: u32 = 0x18_867D;
pub const SLOTS: u32 = 0x16F;
pub const SLOT_COUNT: u32 = 27;

pub trait InvHooks {
    /// 96F95: the item breaks.
    fn break_item(&mut self, m: &mut Machine, item: u32);
    /// 3F09F: a message by number.
    fn message(&mut self, m: &mut Machine, id: u32, flag: u32);
    /// 4BBD8(3, item, 0): an item was equipped.
    fn equipped(&mut self, m: &mut Machine, item: u32);
    /// 8A4E4: end a spell effect.
    fn remove_effect(&mut self, m: &mut Machine, effect: u32);
    /// 8DCE3(parent, 0, size): a new child object.
    fn new_object(&mut self, m: &mut Machine, parent: u32, size: u32) -> u32;
    /// 5AFD5: start the spell object.
    fn start_spell(&mut self, m: &mut Machine, obj: u32);
}

fn slot(m: &Machine, n: u32) -> u32 {
    m.r32(m.r32(PLAYER).wrapping_add(n.wrapping_mul(4)).wrapping_add(SLOTS))
}

fn set_slot(m: &mut Machine, n: u32, v: u32) {
    let a = m.r32(PLAYER).wrapping_add(n.wrapping_mul(4)).wrapping_add(SLOTS);
    m.w32(a, v);
}

/// 60270: the item loses `amount` condition, or breaks when it has no
/// more than that (item 0: nothing).
pub fn wear(m: &mut Machine, h: &mut impl InvHooks, item: u32, amount: u32) {
    if item == 0 {
        return;
    }
    let cond = item + 0x47 + 0x2C;
    if (m.r16(cond) as i32) > amount as i32 {
        m.w16(cond, m.r16(cond).wrapping_sub(amount as u16));
    } else {
        h.break_item(m, item);
    }
}

/// 601ED: a weapon's wear from a blow of `damage`: (damage*10+50)/100,
/// and a blow wearing nothing still wears 1 a fifth of the time.
pub fn weapon_wear(m: &mut Machine, h: &mut impl InvHooks, item: u32, damage: u32) -> Option<()> {
    let mut w = (damage as i32).wrapping_mul(10).wrapping_add(0x32) / 100;
    if w == 0 && range(m, 1, 100)? < 0x14 {
        w = 1;
    }
    let cond = item.wrapping_add(0x47 + 0x2C);
    if (m.r16(cond) as i32) > w {
        m.w16(cond, m.r16(cond).wrapping_sub(w as u16));
    } else {
        h.break_item(m, item);
    }
    Some(())
}

/// 96ECC: add the waiting repair to an item (not the item 3/12h, nor an
/// enchanted one unless allowed), capped at its maximum; the repair is used.
pub fn repair_topup(m: &mut Machine, item: u32) {
    if m.r8(item) != 2 || m.r32(REPAIR) == 0 {
        return;
    }
    let b = item + 0x47;
    if m.r16(b + 0x20) == 3 && m.r16(b + 0x22) == 0x12 {
        return;
    }
    if m.r16(b + 0x43) as i16 != -1 && m.r32(REPAIR_MAGIC) == 0 {
        return;
    }
    if m.r16(b + 0x2C) == m.r16(b + 0x2E) {
        return;
    }
    let c = m.r16(b + 0x2C).wrapping_add(m.r16(REPAIR));
    m.w16(b + 0x2C, c);
    if c > m.r16(b + 0x2E) {
        let max = m.r16(b + 0x2E);
        m.w16(b + 0x2C, max);
    }
    m.w32(REPAIR, 0);
}

/// 968F8: one-handed (flag bit 4 clear); item 0 is not.
pub fn one_handed(m: &Machine, item: u32) -> bool {
    item != 0 && m.r16(item + 0x47 + 0x2A) & 4 == 0
}

/// 98CE4: the player's class forbids the item (block `b`): message 42Ch
/// and true.
pub fn forbidden(m: &mut Machine, h: &mut impl InvHooks, b: u32) -> bool {
    let class = m.r32(CLASS);
    let materials = m.r16(class.wrapping_add(0xB)) as u32;
    let equipment = m.r16(class.wrapping_add(0xE)) as u32;
    let group = m.r16(b + 0x20) as u32;
    let kind = m.r16(b + 0x22) as u32;
    let bit = |n: u32| 1u32 << (n & 0x1F);
    if materials == 0 && equipment == 0 || (group != 3 && group != 2) {
        return false;
    }
    let refused = (group == 2 && (7..=10).contains(&kind) && equipment & (bit(kind - 7) << 9) != 0)
        || (group == 2 && kind < 7 && equipment & (bit(m.r8(b + 0x37) as u32) << 6) != 0)
        || (group == 3 && equipment & m.r16(WEAPON_MASKS + 2 * kind) as i16 as i32 as u32 != 0)
        || (group == 3 && materials & bit(m.r8(b + 0x36) as u32) != 0)
        || (m.r8(b + 0x37) == 2 && materials & bit(m.r8(b + 0x36) as u32) != 0);
    if refused {
        h.message(m, 0x42C, 1);
    }
    refused
}

/// The item's enchantment pairs up to the first -1 (at most ten).
fn enchantments(m: &Machine, b: u32) -> Vec<(u16, u32)> {
    let mut out = Vec::new();
    for i in 0..10 {
        let t = m.r16(b + 0x43 + 4 * i);
        if t as i16 == -1 {
            break;
        }
        out.push((t, b + 0x45 + 4 * i));
    }
    out
}

/// 96B77: undo the item's enchantments as it leaves slot `slot`.
pub fn unequip_effects(m: &mut Machine, h: &mut impl InvHooks, item: u32, slot: u32) {
    let b = item.wrapping_add(0x47);
    let player = m.r32(PLAYER);
    for (t, param) in enchantments(m, b) {
        match t {
            1 => {
                let id = m.r16(param) as i16 as i32 as u32;
                let e = has_effect(m, m.r32(PLAYER_ENTITY), id, slot.wrapping_add(0xC8));
                if e != 0 {
                    h.remove_effect(m, e);
                }
            }
            3 => {
                let n = m.r8(b.wrapping_add(0x30)) as u16;
                if n != 0 {
                    m.w16(player + 0x8D, m.r16(player + 0x8D).wrapping_sub(n));
                    m.w16(player + 0x8F, m.r16(player + 0x8F).wrapping_sub(n));
                    if (m.r16(player + 0x8D) as i16) < 0 {
                        m.w16(player + 0x8D, 0);
                    }
                }
            }
            9 => m.w8(player + 0x8A, m.r8(player + 0x8A) & 0xFD),
            10 => {
                let s = (m.r16(param) as i16 as i32 as u32).wrapping_mul(6).wrapping_add(player).wrapping_add(0x9D);
                m.w16(s, m.r16(s).wrapping_sub(0xF));
            }
            _ => {}
        }
    }
}

/// 96CCF: apply the item's enchantments as it goes into slot `slot`; a
/// cast-when-held spell (type 1) becomes a kind-9 spell object copied from
/// the spellbook, and the item wears by the last such spell's cost. None
/// where the spellbook search runs off the address space.
pub fn equip_effects(m: &mut Machine, h: &mut impl InvHooks, item: u32, slot: u32) -> Option<()> {
    let b = item.wrapping_add(0x47);
    let player = m.r32(PLAYER);
    let list = enchantments(m, b);
    let mut spell = 0u32;
    for &(t, param) in &list {
        match t {
            1 => {
                let book = m.r32(SPELLBOOK);
                let want = m.r16(param);
                let mut i = 0u32;
                while m.r8(book.wrapping_add(i * 0x59).wrapping_add(0x49)) as u16 != want {
                    i += 1;
                    if book.wrapping_add(i * 0x59) as u64 + 0x4A > MEM_TOP as u64 {
                        return None;
                    }
                }
                let obj = h.new_object(m, m.r32(WORLD), 0x59);
                m.w8(obj, 9);
                m.w16(obj + 0x15, 3);
                memcpy_at(m, obj + 0x47, book.wrapping_add(i * 0x59), 0x59, 0x17_704C, 0x82C, 4);
                spell = obj + 0x47;
                m.w8(spell + 0x48, (slot as u8).wrapping_add(0xC8));
                for k in 0..3 {
                    if m.r8(spell + 2 * k) != 0xFF {
                        m.w8(spell + 3 * k + 0xE, 0xFF);
                        m.w8(spell + 3 * k + 0xF, 0);
                        m.w8(spell + 3 * k + 0x10, 0);
                    }
                }
                h.start_spell(m, obj);
            }
            5 => {
                let t = m.r32(CLOCK);
                m.w32(TYPE5_STAMP, t);
            }
            9 => m.w8(player + 0x8A, m.r8(player + 0x8A) | 2),
            10 => {
                let s = (m.r16(param) as i16 as i32 as u32).wrapping_mul(6).wrapping_add(player).wrapping_add(0x9D);
                m.w16(s, m.r16(s).wrapping_add(0xF));
            }
            _ => {}
        }
    }
    if !list.is_empty() && spell != 0 {
        let cost = spell_cost(m, spell, player)?;
        wear(m, h, item, cost as u32);
    }
    Some(())
}

/// 96847: put `item` into slot `n`, taking off what was there first.
pub fn equip_slot(m: &mut Machine, h: &mut impl InvHooks, item: u32, n: u32) -> Option<()> {
    let old = slot(m, n);
    if old != 0 {
        unequip_effects(m, h, old, n);
    }
    set_slot(m, n, item);
    h.equipped(m, item);
    equip_effects(m, h, item, n)
}

/// 96782: slot `n`, or `n + other` when `n` is taken and that one free.
pub fn equip_pair(m: &mut Machine, h: &mut impl InvHooks, item: u32, n: u32, other: u32) -> Option<()> {
    if slot(m, n) != 0 && slot(m, n.wrapping_add(other)) == 0 {
        return equip_slot(m, h, item, n.wrapping_add(other));
    }
    equip_slot(m, h, item, n)
}

/// 967F9: take off whatever slot `n` holds.
pub fn unequip_slot(m: &mut Machine, h: &mut impl InvHooks, n: u32) {
    let item = slot(m, n);
    unequip_effects(m, h, item, n);
    set_slot(m, n, 0);
}

/// The repairer's container: its children are the items left for repair.
pub const REPAIR_SHOP: u32 = 0x19_5B20;

/// An item's repair time in minutes (`base` = 1440 for the item itself,
/// 720 for each further item): a day plus 1440 per 1000 points of wear.
fn repair_minutes(m: &Machine, item: u32, base: i32) -> i32 {
    let b = item + 0x47;
    let worn = m.r16(b + 0x2E) as i32 - m.r16(b + 0x2C) as i32;
    crate::random::div0(worn.wrapping_mul(0x5A0), 1000).wrapping_add(base)
}

/// 9830F: when each item left with the repairer is ready (object +2Bh, in
/// minutes of the clock). The longest repair sets the pace; every other
/// item adds its time minus half a day; each item's time is scaled by
/// total / (the longest), truncated, in the x87's doubles.
///
/// Kept bug: the running longest time and its item index start as stack
/// words the routine never sets (`stale_longest`, `stale_index`), so with
/// times all below the stale value the "longest" is that stale value and
/// no item, or a stale one, is skipped in the total.
pub fn repair_schedule(m: &mut Machine, stale_longest: i32, stale_index: i32) {
    let first = m.r32(m.r32(REPAIR_SHOP) + 0x3F);
    let (mut longest, mut index) = (stale_longest, stale_index);
    let mut i = 0;
    let mut o = first;
    while o != 0 {
        let d = repair_minutes(m, o, 0x5A0);
        if d > longest {
            longest = d;
            index = i;
        }
        i += 1;
        o = m.r32(o + 0x37);
    }
    let pace = longest;
    let mut total = longest;
    i = 0;
    o = first;
    while o != 0 {
        if i != index {
            total = total.wrapping_add(repair_minutes(m, o, 0x2D0));
        }
        i += 1;
        o = m.r32(o + 0x37);
    }
    let ratio = total as f64 / pace as f64;
    o = first;
    while o != 0 {
        let d = repair_minutes(m, o, 0x5A0);
        let t = (d as f64 * ratio).trunc();
        // fistp to a 64-bit integer: out of range (or NaN) is 8000..0
        let ticks = if t.is_nan() || t >= 9.223_372_036_854_775_808e18 || t < -9.223_372_036_854_775_808e18 {
            0
        } else {
            t as i64 as u32
        };
        let due = m.r32(CLOCK).wrapping_add(ticks);
        m.w32(o + 0x2B, due);
        o = m.r32(o + 0x37);
    }
}
