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

use crate::cstring::{memcpy_at, memset_at};
use crate::machine::Machine;
use crate::itemgen::{ItemHooks, item_of_kind};
use crate::object::{create_child, delete_one};
use crate::qcom::QcomHooks;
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
    /// 96F95: the item breaks (break_item is the port; None where the
    /// break faults).
    fn break_item(&mut self, m: &mut Machine, item: u32) -> Option<()>;
    /// 3F09F: a message by number.
    fn message(&mut self, m: &mut Machine, id: u32, flag: u32);
    /// The equipped event's (quests::trigger's) unported callees other
    /// than 3F09F (which goes to `message`): 3EDF4 and 7DE23, its other
    /// quest messages.
    fn quest_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
    /// 8A4E4: end a spell effect.
    fn remove_effect(&mut self, m: &mut Machine, effect: u32);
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
/// more than that (item 0: nothing). None where the break faults.
pub fn wear(m: &mut Machine, h: &mut impl InvHooks, item: u32, amount: u32) -> Option<()> {
    if item == 0 {
        return Some(());
    }
    let cond = item + 0x47 + 0x2C;
    if (m.r16(cond) as i32) > amount as i32 {
        m.w16(cond, m.r16(cond).wrapping_sub(amount as u16));
    } else {
        h.break_item(m, item)?;
    }
    Some(())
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
        h.break_item(m, item)?;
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
/// where the spellbook search runs off the address space or the pool has no
/// room for the spell object (8DCE3).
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
                // the search's own read past the address space is the
                // original's fault (96D85): let it latch
                let mut i = 0u32;
                loop {
                    let v = m.r8(book.wrapping_add(i * 0x59).wrapping_add(0x49));
                    if m.faulted() {
                        return None;
                    }
                    if v as u16 == want {
                        break;
                    }
                    i += 1;
                }
                // 8DCE3: None where the pool is full
                let obj = create_child(m, m.r32(WORLD), 0, 0x59)?;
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
        wear(m, h, item, cost as u32)?;
    }
    Some(())
}

/// The equipped event's callees through InvHooks.
pub(crate) struct Quests<'a, H>(pub(crate) &'a mut H);

impl<H: InvHooks> QcomHooks for Quests<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if addr == 0x3_F09F {
            self.0.message(m, args[0], args[1]);
            return 0;
        }
        self.0.quest_call(m, addr, args)
    }
}

/// 96847: put `item` into slot `n`, taking off what was there first.
pub fn equip_slot(m: &mut Machine, h: &mut impl InvHooks, item: u32, n: u32) -> Option<()> {
    let old = slot(m, n);
    if old != 0 {
        unequip_effects(m, h, old, n);
    }
    set_slot(m, n, item);
    // 4BBD8(3, item, 0): the equipped event
    crate::quests::trigger(m, &mut Quests(h), 3, item, 0)?;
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
        let two63 = (1u64 << 63) as f64;
        let ticks = if (-two63..two63).contains(&t) { t as i64 as u32 } else { 0 };
        let due = m.r32(CLOCK).wrapping_add(ticks);
        m.w32(o + 0x2B, due);
        o = m.r32(o + 0x37);
    }
}

/// The player's inventory containers: [1959DC] takes enchanted items and
/// letters of credit; the others go to [1959D8 + 4 * byte[18822C + group]].
pub const GENERAL_CONTAINER: u32 = 0x19_59DC;
const CONTAINERS: u32 = 0x19_59D8;
const GROUP_CONTAINER: u32 = 0x18_822C;
/// The item block a break is about ([195A80]).
pub const BROKEN: u32 = 0x19_5A80;

/// 97101: put `obj` into the player's inventory: a fresh id of kind 64h
/// (its partner gets the same id - twice over, the second time in 98F1D),
/// no owner (+2F), then into its container: an item with enchantments, or
/// a letter of credit (group 1Bh, kind 0), into the general one; any other
/// into its group's.
pub fn give_item(m: &mut Machine, obj: u32) {
    give_ids(m, obj);
    place(m, obj);
}

/// 97101 for an object that may lie (or whose partner may lie) past the
/// address space: None where the original faults, stopping there.
pub fn give_item_checked(m: &mut Machine, obj: u32) -> Option<()> {
    m.guard(|m| {
        give_ids(m, obj);
        if m.faulted() {
            return None;
        }
        place(m, obj);
        (!m.faulted()).then_some(())
    })
    .flatten()
}

/// 97101's first half: a fresh id, shared with the partner.
fn give_ids(m: &mut Machine, obj: u32) {
    let id = crate::object::new_id(m, 0x64);
    m.w32(obj + 0x1F, id);
    for _ in 0..2 {
        let partner = m.r32(obj + 0x33);
        if partner != 0 {
            let id = m.r32(obj + 0x1F);
            m.w32(partner + 0x1F, id);
        }
    }
}

/// 97101's second half: no caster, into its group's container.
fn place(m: &mut Machine, obj: u32) {
    m.w32(obj + 0x2F, 0);
    let b = obj + 0x47;
    let enchanted = m.r16(b + 0x43) as i16 != -1;
    let group = m.r16(b + 0x20) as u32;
    let letter = group == 0x1B && m.r16(b + 0x22) == 0;
    let container = if enchanted || letter {
        m.r32(GENERAL_CONTAINER)
    } else {
        let k = m.r8(GROUP_CONTAINER.wrapping_add(group)) as u32;
        m.r32(CONTAINERS.wrapping_add(k * 4))
    };
    crate::object::move_to(m, container, obj);
}

/// 94E25's record of the enchanted items it took off (dwords per slot),
/// and their conditions before (dwords).
pub const TAKEN_OFF: u32 = 0x1A_A4CC;
pub const TAKEN_CONDITION: u32 = 0x1A_A460;
const INVEN_C: u32 = 0x17_704C;

/// 94DB4: take `item` out of the first slot holding it, its enchantments
/// undone (96B77).
pub fn take_off(m: &mut Machine, h: &mut impl InvHooks, item: u32) {
    for n in 0..SLOT_COUNT {
        if slot(m, n) == item {
            unequip_effects(m, h, item, n);
            set_slot(m, n, 0);
            return;
        }
    }
}

/// 94E25: take every enchanted equipped item off (as around a cure),
/// remembering it and its condition per slot (TAKEN_OFF,
/// TAKEN_CONDITION, both cleared first) and setting its condition to
/// its maximum, so putting it back cannot find it broken.
pub fn equipment_off(m: &mut Machine, h: &mut impl InvHooks) {
    memset_at(m, TAKEN_OFF, 0, 0x6C, INVEN_C, 0x4FA, 0x6C);
    memset_at(m, TAKEN_CONDITION, 0, 0x6C, INVEN_C, 0x4FB, 0x6C);
    for n in 0..SLOT_COUNT {
        let o = slot(m, n);
        if o == 0 {
            continue;
        }
        let b = o.wrapping_add(0x47);
        if m.r16(b + 0x43) as i16 == -1 {
            continue;
        }
        m.w32(TAKEN_OFF + 4 * n, o);
        m.w32(TAKEN_CONDITION + 4 * n, m.r16(b + 0x2C) as u32);
        m.w16(b + 0x2C, m.r16(b + 0x2E));
        take_off(m, h, slot(m, n));
    }
}

/// 94F31: put them back on (95F82, which picks the slot again) and give
/// each its condition back.
pub fn equipment_on(m: &mut Machine, h: &mut impl EquipHooks) -> Option<()> {
    for n in 0..SLOT_COUNT {
        let o = m.r32(TAKEN_OFF + 4 * n);
        if o != 0 {
            equip(m, h, o)?;
            let o = m.r32(TAKEN_OFF + 4 * n);
            let c = m.r16(TAKEN_CONDITION + 4 * n);
            m.w16(o.wrapping_add(0x73), c);
        }
    }
    Some(())
}

/// The arrows 972C7 found or made ([195AF4]).
pub const ARROWS: u32 = 0x19_5AF4;

/// 91D20: is `o` the arrows a stack is kept in (kind 2, words +1Dh 3E6h
/// and +1Bh 0)? Remembered in ARROWS when it is.
pub(crate) fn is_arrows(m: &mut Machine, o: u32) -> u32 {
    if m.r8(o) == 2 && m.r16(o + 0x1D) == 0x3E6 && m.r16(o + 0x1B) == 0 {
        m.w32(ARROWS, o);
        1
    } else {
        0
    }
}

/// 972C7: add the arrows `item` (count byte +78h) to `owner`'s stack: the
/// first kept arrows below the owner (pre-order, 8E55F) take the count,
/// capped at 199; with none, a new arrows item (6Bh block, kind 2, words
/// +1Dh 3E6h / +1Bh 0, made as 3/12h) is the stack, holding the count,
/// and put in the inventory when the owner is the player. `item` is then
/// deleted when `delete` is nonzero. The object library (8DCE3, 8DA91),
/// the item maker (5E540, through `h`) and 97101 run for real; None where
/// the pool fails.
pub fn give_arrows(m: &mut Machine, h: &mut impl ItemHooks, owner: u32, item: u32, delete: u32) -> Option<()> {
    m.w32(ARROWS, 0);
    let first = m.r32(owner.wrapping_add(0x3F));
    crate::object::search(m, first, &mut is_arrows);
    if m.r32(ARROWS) == 0 {
        let p = create_child(m, owner, 0, 0x6B)?;
        m.w32(ARROWS, p);
        m.w8(p, 2);
        m.w16(p + 0x1D, 0x3E6);
        m.w16(p + 0x1B, 0);
        item_of_kind(m, h, 3, 0x12, p + 0x47)?;
        let count = m.r8(item.wrapping_add(0x78));
        m.w8(p + 0x78, count);
        if owner == m.r32(PLAYER_ENTITY) {
            give_item(m, p);
        }
    } else {
        let a = m.r32(ARROWS);
        let n = (m.r8(a + 0x78) as u32 + m.r8(item.wrapping_add(0x78)) as u32).min(199);
        m.w8(a + 0x78, n as u8);
    }
    if delete != 0 {
        crate::object::delete_tree(m, item)?;
    }
    Some(())
}

/// What an item breaking does besides game state: its message passes
/// through the text expander (TextHooks) and the equipped-effects ending
/// (InvHooks).
pub trait BreakHooks: crate::text::TextHooks + InvHooks {
    /// 7CBA1: show a message line.
    fn show(&mut self, m: &mut Machine, text: u32);
    /// 63495: the creature bound by a soul (a type-0Fh enchantment's
    /// parameter); returns its record.
    fn soul_creature(&mut self, m: &mut Machine, id: u32) -> u32;
    /// 728D2: the weapon pictures redone.
    fn weapons_redrawn(&mut self, m: &mut Machine);
    /// 4F3F6: the screen refreshed.
    fn screen_refreshed(&mut self, m: &mut Machine);
}

/// 96F95: `obj` breaks: its condition goes to 0, it goes back into the
/// inventory (give_item), "<name> is broken." is shown. If it has
/// enchantments it is taken out of its equipment slot's effects (the last
/// slot holding it), each soul it held (type 0Fh) is released - the
/// message, and byte +270h of the bound creature set - and the item is
/// deleted; an item without enchantments stays, broken. The slot is
/// cleared either way. None where the original faults (as on an item
/// already deleted by an earlier break, whose freed links run off the
/// address space).
pub fn break_item(m: &mut Machine, h: &mut impl BreakHooks, obj: u32) -> Option<()> {
    m.guard(|m| break_inner(m, h, obj))?
}

fn break_inner(m: &mut Machine, h: &mut impl BreakHooks, obj: u32) -> Option<()> {
    let b = obj.wrapping_add(0x47);
    m.w32(BROKEN, b);
    m.w16(b + 0x2C, 0);
    give_item(m, obj);
    crate::disk::sprintf_at(m, 0x17_704C, 0x86D, 0x19_03A4, 0x17_71C5, &[b])?;
    crate::text::expand(m, h, 0x19_03A4, 0x19_0B44)?;
    h.show(m, 0x19_0B44);
    let mut found: Option<u32> = None;
    for n in 0..SLOT_COUNT {
        if slot(m, n) == obj {
            found = Some(n);
        }
    }
    if m.r16(b + 0x43) as i16 != -1 {
        if let Some(n) = found {
            unequip_effects(m, h, obj, n);
        }
        for i in 0..10 {
            let t = m.r16(b + 0x43 + 4 * i) as i16;
            if t == -1 {
                break;
            }
            if t == 0xF {
                h.show(m, 0x17_71D3);
                let id = m.r16(b + 0x45 + 4 * i) as i16 as i32 as u32;
                let c = h.soul_creature(m, id);
                m.w8(c.wrapping_add(0x270), 1);
            }
        }
        crate::object::delete_tree(m, obj)?;
    }
    if let Some(n) = found {
        set_slot(m, n, 0);
    }
    h.weapons_redrawn(m);
    h.screen_refreshed(m);
    Some(())
}

/// What the equip dispatcher reaches outside the inventory rules.
pub trait EquipHooks: InvHooks {
    /// 69938: a sound (id, at [195AA4], volume 100) - only when the
    /// inventory screen is up (mode byte [196274] = 4).
    fn sound(&mut self, m: &mut Machine, id: u32, at: u32, volume: u32);
}

/// Mode byte: 4 while the inventory screen is up.
pub const MODE: u32 = 0x19_6274;
const SOUND_AT: u32 = 0x19_5AA4;
/// Set by every equip attempt that gets past the condition test.
pub const SCREEN_FLAGS: u32 = 0x19_40D8;
/// Gold the gold-piece items add up to.
pub const LOOSE_GOLD: u32 = 0x1A_A454;
/// Weapon sounds by kind (words); clothing slot tables by kind (bytes).
const WEAPON_SOUNDS: u32 = 0x18_8208;
const MENS_CLOTHES: u32 = 0x18_60DA;
const WOMENS_CLOTHES: u32 = 0x18_6104;

fn equip_sound(m: &mut Machine, h: &mut impl EquipHooks, id: u32) {
    if m.r8(MODE) == 4 {
        let at = m.r32(SOUND_AT);
        h.sound(m, id, at, 100);
    }
}

/// 95F82: equip the item `obj` where its group and kind say.
/// - Groups 0Fh-16h and the item 3/12h (the arrows) are not equipped.
/// - A broken item (condition +2Ch 0) gives message 1Dh.
/// - Armour (group 2), checked against the class first: kinds 0-6 go to
///   their slots (12h, 14h, 17h, 0Fh, 0Dh, 0Ch, 1Ah); shields (7-10)
///   take slot 15h, first taking a one-handed weapon out of 13h (kept bug:
///   a two-handed one stays).
/// - Weapons (3), after the class check, as tested by 968F8: an item it
///   calls two-handed takes 13h (or 15h when 13h is taken by another of
///   its kind); one it calls one-handed takes 13h, emptying 15h when 13h
///   was not one-handed.
/// - Clothing (6 for men, 0Ch for women; the other sex's is refused):
///   the slot from the table by kind - 0Ch, 0Eh or 10h (pair), 11h,
///   18h, 1Ah.
/// - Jewellery (0Eh: amulets 0Ah/0Bh; 19h: rings, bracelets... by kind).
/// - Gold pieces (1Ch kind 0) add their value to [1AA454] and the item is
///   deleted.
pub fn equip(m: &mut Machine, h: &mut impl EquipHooks, obj: u32) -> Option<()> {
    let b = obj.wrapping_add(0x47);
    let group = m.r16(b + 0x20) as u32;
    let kind = m.r16(b + 0x22) as u32;
    if (group == 3 && kind == 0x12) || (0xF..=0x16).contains(&group) {
        return Some(());
    }
    if m.r16(b + 0x2C) == 0 {
        h.message(m, 0x1D, 1);
        return Some(());
    }
    m.w8(SCREEN_FLAGS, m.r8(SCREEN_FLAGS) | 8);
    let player = m.r32(PLAYER);
    match group {
        0x1C => {
            if kind == 0 {
                equip_sound(m, h, 0xCC);
                let v = m.r32(LOOSE_GOLD).wrapping_add(m.r32(b + 0x24));
                m.w32(LOOSE_GOLD, v);
                // 8DA4D; None where the pool is broken
                delete_one(m, obj)?;
            }
        }
        2 => {
            if forbidden(m, h, b) || kind > 10 {
                return Some(());
            }
            let class_sound = 0xE7 + m.r8(b + 0x37) as u32;
            let (sound, n) = match kind {
                0 => (class_sound, 0x12),
                1 => (0xE9, 0x14),
                2 => (class_sound, 0x17),
                3 => (class_sound, 0xF),
                4 => (class_sound, 0xD),
                5 => (0xE9, 0xC),
                6 => (class_sound, 0x1A),
                _ => {
                    equip_sound(m, h, 0xE9);
                    let right = m.r32(m.r32(PLAYER) + SLOTS + 4 * 0x13);
                    if one_handed(m, right) {
                        // as the original has it: the shield displaces a
                        // ONE-handed weapon, and leaves a two-handed one
                        unequip_effects(m, h, right, 0x13);
                        let p = m.r32(PLAYER);
                        m.w32(p + SLOTS + 4 * 0x13, 0);
                    }
                    return equip_slot(m, h, obj, 0x15);
                }
            };
            equip_sound(m, h, sound);
            equip_slot(m, h, obj, n)?;
        }
        3 => {
            if forbidden(m, h, b) {
                return Some(());
            }
            let s = m.r16(WEAPON_SOUNDS.wrapping_add(2 * kind)) as i16 as i32 as u32;
            equip_sound(m, h, s);
            let r13 = |m: &Machine| m.r32(m.r32(PLAYER) + SLOTS + 4 * 0x13);
            let r15 = |m: &Machine| m.r32(m.r32(PLAYER) + SLOTS + 4 * 0x15);
            if !one_handed(m, obj) {
                if one_handed(m, r13(m)) {
                    return equip_slot(m, h, obj, 0x13);
                }
                return equip_pair(m, h, obj, 0x13, 2);
            }
            if one_handed(m, r13(m)) || (r13(m) == 0 && r15(m) == 0) {
                return equip_slot(m, h, obj, 0x13);
            }
            if r13(m) != 0 {
                if r15(m) != 0 {
                    unequip_slot(m, h, 0x15);
                }
                return equip_slot(m, h, obj, 0x13);
            }
            if r15(m) != 0 {
                unequip_slot(m, h, 0x15);
                return equip_slot(m, h, obj, 0x13);
            }
        }
        6 | 0xC => {
            let female = m.r16(player + 0x40) & 1 != 0;
            if (group == 6 && female) || (group == 0xC && !female) {
                return Some(());
            }
            equip_sound(m, h, 0xEA);
            let table = if group == 0xC { WOMENS_CLOTHES } else { MENS_CLOTHES };
            match m.r8(table.wrapping_add(kind)) {
                0xC => equip_slot(m, h, obj, 0xC)?,
                0xD => equip_pair(m, h, obj, 0xE, 2)?,
                0x11 => equip_slot(m, h, obj, 0x11)?,
                0x16 => equip_slot(m, h, obj, 0x18)?,
                0x1A => equip_slot(m, h, obj, 0x1A)?,
                _ => {}
            }
        }
        0xE => {
            equip_sound(m, h, 0xEC);
            equip_pair(m, h, obj, 0xA, 1)?;
        }
        0x19 => {
            equip_sound(m, h, 0xEC);
            let n = match kind {
                0 | 5 => 0,
                1 => 6,
                2 => 4,
                3 | 6 => 2,
                4 => 8,
                _ => return Some(()),
            };
            equip_pair(m, h, obj, n, 1)?;
        }
        _ => {}
    }
    Some(())
}
