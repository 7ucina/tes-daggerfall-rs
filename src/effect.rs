//! runspell.c's effect runtime: putting a spell on a target, the active
//! spell objects it leaves, their ticks and their ends.
//!
//! An active spell is a kind-9 object whose block (+47h) is a copy of the
//! 59h-byte spell record (layout in spell.rs) with the cast's values
//! written in: +4A+2n the duration left in minutes (FFFFh: as long as the
//! item that holds it stays equipped), +50+2n the magnitude, +56+n the
//! chance. Object +2F is the caster; +8F (record +48h) the caster kind:
//! below C8h a creature, C8h+slot an item in that equipment slot, FAh
//! forced (19629 2). Effect types carry flags in the 0Ch-byte table at
//! 17A94B: bit 0 has a duration, 1 a chance, 2 a magnitude.
//!
//! A creature's effect flags are dwords at object +D0h..+D3h; attributes
//! are words at object +67h (block +20h).

use crate::cstring::memcpy_at;
use crate::inventory::InvHooks;
use crate::machine::Machine;
use crate::object::{clone, create_child, delete_one, delete_tree, move_to, new_id};
use crate::random::range;
use crate::spell::{SpellHooks, spell_cost, spell_lands};

pub const PLAYER_ENTITY: u32 = 0x19_5AA0;
pub const PLAYER: u32 = 0x19_5BE0;
pub const WORLD: u32 = 0x19_5AC4;
pub const SPELLBOOK: u32 = 0x19_5B04;
/// Sound source for spell sounds; its position is where an area spell
/// cast by start goes off.
pub const LISTENER: u32 = 0x19_5AA4;
/// Effect flags per type (0Ch-byte records).
const TYPE_FLAGS: u32 = 0x17_A94B;
/// Sound per element (words).
const ELEMENT_SOUND: u32 = 0x18_5C20;
/// Element immunity masks (type 8 clears its bits).
const ELEMENT_MASK: u32 = 0x18_7FC6;
/// "Save versus spell made" (pointer).
const SAVED_TEXT: u32 = 0x18_509B;
/// Bit 10h: a type-27h effect ticked this minute (cleared per tick).
const TICK_FLAGS: u32 = 0x19_40D6;
/// The port's stand-in for 5ABE6's local the landing may rewrite.
pub const TARGET_SLOT: u32 = 0x3E_8000;

pub trait EffectHooks: SpellHooks {
    /// 69938: play `sound` from `source` at `volume`.
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32);
    /// 5C897: the player's casting picture for `element`.
    fn cast_picture(&mut self, m: &mut Machine, element: u32);
    /// 2F490(creature, 3, 3): a creature's casting flash.
    fn flash(&mut self, m: &mut Machine, creature: u32);
    /// 5B9DF: put effect `n` of the spell object `spell` on `target` (by
    /// type, through XnGine's table at CAE0E).
    fn apply(&mut self, m: &mut Machine, spell: u32, n: u32, target: u32);
    /// 5C1CA: launch the spell as a missile from `caster` at `target`.
    fn missile(&mut self, m: &mut Machine, spell: u32, caster: u32, target: u32);
    /// 67027(0): the special spell 5Ch.
    fn special(&mut self, m: &mut Machine);
    /// 5C6A2: an area spell going off at its position.
    fn area(&mut self, m: &mut Machine, spell: u32);
    /// 7D7BA.
    fn after_area(&mut self, m: &mut Machine);
    /// 89035: effect type 1's tick (spell object, effect, creature).
    fn tick_type1(&mut self, m: &mut Machine, spell: u32, n: u32, creature: u32);
    /// 89757: effect type 12h's tick.
    fn tick_type12(&mut self, m: &mut Machine, spell: u32, n: u32, creature: u32);
}

fn flags(m: &Machine, ty: u8) -> u8 {
    m.r8(TYPE_FLAGS + ty as u32 * 0xC)
}

/// The public entry points run under Machine::guard: where the original
/// reads past the address space (stray pointers it follows, kept) they
/// give None.

/// Signed byte of the record.
fn sb(m: &Machine, a: u32) -> i32 {
    m.r8(a) as i8 as i32
}

/// 5BA28: write the cast's values into the record at `rec` for caster
/// level `level` (8 for item-cast spells) and the landing share `share`
/// (percent): durations (base + level/per * add, scaled), chances, and
/// magnitudes rolled (min + level/per * add range) and scaled; the
/// magnitude's add range bytes are cleared. None where a per-levels byte
/// is 0 (the original divides by zero) or a range is empty.
pub fn scale(m: &mut Machine, rec: u32, level: u32, share: i32) -> Option<()> {
    let level = if m.r8(rec + 0x48) >= 0xC8 { 8 } else { level & 0xFFFF } as i32;
    for i in 0..3u32 {
        let ty = m.r8(rec + 2 * i);
        if ty == 0xFF {
            continue;
        }
        let d = rec + 3 * i;
        if sb(m, d + 0xE) == -1 {
            m.w16(rec + 0x4A + 2 * i, 0xFFFF);
        } else if flags(m, ty) & 1 == 0 {
            m.w16(rec + 0x4A + 2 * i, 0);
        } else {
            let per = sb(m, d + 0x10);
            if per == 0 {
                return None;
            }
            let v = (sb(m, d + 0xE).wrapping_add((level / per).wrapping_mul(sb(m, d + 0xF)))).wrapping_mul(share) / 100;
            m.w16(rec + 0x4A + 2 * i, v as u16);
        }
        if flags(m, ty) & 2 != 0 {
            let per = sb(m, d + 0x19);
            if per == 0 {
                return None;
            }
            let c = (level / per).wrapping_mul(sb(m, d + 0x18)).wrapping_add(sb(m, d + 0x17));
            m.w8(rec + 0x56 + i, c as u8);
        }
        if flags(m, ty) & 4 != 0 {
            let g = rec + 5 * i;
            let per = sb(m, g + 0x24);
            if per == 0 {
                return None;
            }
            let steps = level / per;
            let add = range(m, sb(m, g + 0x22), sb(m, g + 0x23))?;
            let base = range(m, sb(m, g + 0x20), sb(m, g + 0x21))?;
            let v = share.wrapping_mul(base.wrapping_add(steps.wrapping_mul(add))) / 100;
            m.w16(rec + 0x50 + 2 * i, v as u16);
            m.w16(g + 0x22, 0);
        }
    }
    Some(())
}

/// 8B1CC: if `target` already has an active spell with effect `n`'s type
/// and subtype, add this record's duration to it; 1 if so.
pub fn stack(m: &mut Machine, target: u32, rec: u32, n: u32) -> u32 {
    let mut o = m.r32(target + 0x3F);
    while o != 0 {
        if m.r8(o) == 9 {
            let r = o + 0x47;
            for j in 0..3u32 {
                if m.r8(r + 2 * j) == m.r8(rec + 2 * n) && m.r8(r + 2 * j + 1) == m.r8(rec + 2 * n + 1) {
                    let v = m.r16(r + 0x4A + 2 * j).wrapping_add(m.r16(rec + 0x4A + 2 * n));
                    m.w16(r + 0x4A + 2 * j, v);
                    return 1;
                }
            }
        }
        o = m.r32(o + 0x37);
    }
    0
}

/// 8A550: undo effect `n` of the record at `rec` on `creature`: clear its
/// flag bit, take a fortification off or give a drain back.
pub fn end_one(m: &mut Machine, rec: u32, n: u32, creature: u32) {
    let ty = m.r8(rec + 2 * n);
    let sub = m.r8(rec + 2 * n + 1) as u32;
    let clear = |m: &mut Machine, at: u32, bit: u8| m.w8(creature + at, m.r8(creature + at) & !bit);
    match ty {
        0 => clear(m, 0xD0, 1),
        7 => {
            let a = creature + 0x67 + sub * 2;
            m.w16(a, m.r16(a).wrapping_add(m.r16(rec + 5 * n + 0x22)));
        }
        8 => {
            let mask = m.r32(ELEMENT_MASK + sub * 4);
            m.w32(creature + 0xD0, m.r32(creature + 0xD0) & !mask);
        }
        9 => {
            let a = creature + 0x67 + sub * 2;
            m.w16(a, m.r16(a).wrapping_sub(m.r16(rec + 2 * n + 0x50)));
        }
        0xD..=0x12 => clear(m, 0xD0, 4 << (ty - 0xD)),
        0x13..=0x1A => clear(m, 0xD1, 1 << (ty - 0x13)),
        0x1B..=0x20 => clear(m, 0xD2, 1 << (ty - 0x1B)),
        0x23 => clear(m, 0xD2, 0x40),
        0x27 => clear(m, 0xD2, 0x80),
        0x2A => clear(m, 0xD3, 1),
        0x2C..=0x2E => clear(m, 0xD3, 2 << (ty - 0x2C)),
        _ => {}
    }
}

/// 8A4E4: end the active spell object `spell`: undo each effect on its
/// parent, then delete it.
pub fn end_effect(m: &mut Machine, spell: u32) -> Option<()> {
    m.guard(|m| end_effect_(m, spell))?
}

fn end_effect_(m: &mut Machine, spell: u32) -> Option<()> {
    let rec = spell + 0x47;
    for i in 0..3 {
        if m.r8(rec + 2 * i) != 0xFF {
            let parent = m.r32(spell + 0x43);
            end_one(m, rec, i, parent);
        }
    }
    delete_tree(m, spell)?;
    Some(())
}

/// 8A90C: what effect `n` does each minute on `creature`.
fn tick_one(m: &mut Machine, h: &mut impl EffectHooks, spell: u32, creature: u32, n: u32) {
    let rec = spell + 0x47;
    match m.r8(rec + 2 * n) {
        1 => h.tick_type1(m, spell, n, creature),
        0x12 => {
            m.w8(rec + 2 * n + 1, 8);
            h.tick_type12(m, spell, n, creature);
        }
        0x27 => {
            m.w8(TICK_FLAGS, m.r8(TICK_FLAGS) | 0x10);
            let v = m.r8(rec + 2 * n + 1);
            m.w8(m.r32(PLAYER) + 0x221, v);
        }
        _ => {}
    }
}

/// 5A7D5: a minute of the active spell `spell` on `creature`: each effect
/// ticks and counts down, ending at 0; an item-held effect ends when its
/// slot is empty or the item lost its enchantments. The object goes when
/// every effect has ended this minute.
pub fn tick_spell(m: &mut Machine, h: &mut impl EffectHooks, spell: u32, creature: u32) -> Option<()> {
    let rec = spell + 0x47;
    let (mut live, mut ended) = (0, 0);
    for i in 0..3u32 {
        if m.r8(rec + 2 * i) == 0xFF {
            continue;
        }
        live += 1;
        if sb(m, rec + 3 * i + 0xE) == -1 {
            // the slot from the caster kind C8h+slot (any other kind reads
            // whatever lies before the player record's slots: kept)
            let at = m.r32(PLAYER).wrapping_add((m.r8(rec + 0x48) as u32) * 4).wrapping_sub(0x1B1);
            let item = m.r32(at);
            if item == 0 || m.r16(item + 0x8A) as i16 == -1 {
                ended += 1;
                end_one(m, rec, i, creature);
            }
        } else {
            if m.r16(rec + 0x4A + 2 * i) != 0 {
                tick_one(m, h, spell, creature, i);
            }
            if m.r16(rec + 0x4A + 2 * i) == 0 {
                ended += 1;
                end_one(m, rec, i, creature);
            } else {
                m.w16(rec + 0x4A + 2 * i, m.r16(rec + 0x4A + 2 * i).wrapping_sub(1));
            }
        }
    }
    if live == ended {
        delete_tree(m, spell)?;
    }
    Some(())
}

/// 5A72F: a minute of the effects on `creature`: its active spells tick;
/// kind-13h children count their word +1Dh down and go after 0.
pub fn tick_effects(m: &mut Machine, h: &mut impl EffectHooks, creature: u32) -> Option<()> {
    m.guard(|m| tick_effects_(m, h, creature))?
}

fn tick_effects_(m: &mut Machine, h: &mut impl EffectHooks, creature: u32) -> Option<()> {
    if m.r32(creature + 0x3F) == 0 {
        return Some(());
    }
    if creature == m.r32(PLAYER_ENTITY) {
        m.w8(TICK_FLAGS, m.r8(TICK_FLAGS) & 0xEF);
    }
    let mut o = m.r32(creature + 0x3F);
    while o != 0 {
        let next = m.r32(o + 0x37);
        match m.r8(o) {
            9 => tick_spell(m, h, o, creature)?,
            0x13 => {
                let old = m.r16(o + 0x1D);
                m.w16(o + 0x1D, old.wrapping_sub(1));
                if old == 0 {
                    delete_one(m, o)?;
                }
            }
            _ => {}
        }
        o = next;
    }
    Some(())
}

/// 5ABE6: cast the spell object `spell` (its caster at +2F) on `target`:
/// unless the caster is someone else while the player is shielded
/// ([195AE8] bit 80h), or the player casts a kind-3 spell at itself.
/// Sound and picture; the landing share (5B408, which may turn the spell
/// back on its caster; `stale` as there) unless `forced`; a copy of the
/// spell scaled to the caster's level and the share; each effect stacks
/// onto the same effect already on the target (creature or forced
/// casters) or is applied; the copy stays on the target when it has
/// durations not stacked. None where the original faults.
pub fn cast(m: &mut Machine, h: &mut impl EffectHooks, spell: u32, target: u32, forced: u32, stale: u32) -> Option<()> {
    m.guard(|m| cast_(m, h, spell, target, forced, stale))?
}

fn cast_(m: &mut Machine, h: &mut impl EffectHooks, spell: u32, target: u32, forced: u32, stale: u32) -> Option<()> {
    let player = m.r32(PLAYER_ENTITY);
    let caster = m.r32(spell + 0x2F);
    if caster != player && m.r8(0x19_5AE8) & 0x80 != 0 {
        return Some(());
    }
    let rec = spell + 0x47;
    if caster == player && target == player && m.r8(rec + 7) == 3 {
        return Some(());
    }
    m.w16(0x19_5F28, 0x200);
    if !matches!(m.r8(rec + 7), 2 | 4) {
        let element = m.r8(rec + 6) as u32;
        let s = m.r16(ELEMENT_SOUND + element * 2) as i16 as i32 as u32;
        let src = m.r32(LISTENER);
        h.sound(m, s, src, 0x6E);
        if caster == player && m.r8(0x19_6291) == 0 {
            h.cast_picture(m, element);
        } else {
            h.flash(m, caster);
        }
    }
    let mut target = target;
    let share = if forced == 0 {
        m.w32(TARGET_SLOT, target);
        let s = spell_lands(m, h, spell, TARGET_SLOT, stale)?;
        target = m.r32(TARGET_SLOT);
        if s == 0 {
            let text = m.r32(SAVED_TEXT);
            h.message(m, text);
            return Some(());
        }
        s
    } else {
        100
    };
    let copy = clone(m, spell)?;
    let owner = m.r32(spell + 0x2F);
    m.w32(copy + 0x2F, owner);
    let id = new_id(m, 0x321);
    m.w32(copy + 0x1F, id);
    let crec = copy + 0x47;
    let level = m.r8(m.r32(copy + 0x2F).wrapping_add(0xC8)) as u32;
    scale(m, crec, level, share as i32)?;
    let (mut stacked, mut timed) = (0i32, 0i32);
    for i in 0..3u32 {
        if m.r8(crec + 2 * i) == 0xFF {
            continue;
        }
        let kind = m.r8(crec + 0x48);
        if (kind < 0xC8 || kind == 0xFA) && stack(m, target, crec, i) != 0 {
            stacked += 1;
        } else {
            h.apply(m, copy, i, target);
        }
        let ty = m.r8(crec + 2 * i);
        if ty != 0xFF && flags(m, ty) & 1 != 0 {
            timed += 1;
        }
    }
    if timed - stacked == 0 {
        delete_tree(m, copy)?;
    } else {
        move_to(m, target, copy);
    }
    Some(())
}

/// 5B107: send the spell object by its target kind (record +7): 0 on the
/// caster itself (a creature caster flashes too), 1 and 3 on `target`,
/// 2 and 4 as a missile (the object stays: 0); otherwise nothing. Returns
/// 1 when the object is done with.
pub fn dispatch(m: &mut Machine, h: &mut impl EffectHooks, spell: u32, caster: u32, target: u32, stale: u32) -> Option<u32> {
    m.w32(spell + 0x2F, caster);
    Some(match m.r8(spell + 0x47 + 7) {
        0 => {
            cast_(m, h, spell, caster, 0, stale)?;
            if caster != m.r32(PLAYER_ENTITY) {
                h.flash(m, caster);
            }
            1
        }
        1 | 3 => {
            cast_(m, h, spell, target, 0, stale)?;
            1
        }
        2 | 4 => {
            h.missile(m, spell, caster, target);
            0
        }
        _ => 1,
    })
}

/// 5AAE4: `caster` casts spell `id` (its first entry in the spellbook that
/// is in use) at `target`; returns its cost. The cost is priced from the
/// record 12h bytes in (object +59h, not +47h): kept. None where the
/// spellbook search runs off the address space or the original faults.
pub fn add_effect(m: &mut Machine, h: &mut impl EffectHooks, caster: u32, target: u32, id: u32, stale: u32) -> Option<i32> {
    m.guard(|m| add_effect_(m, h, caster, target, id, stale))?
}

fn add_effect_(m: &mut Machine, h: &mut impl EffectHooks, caster: u32, target: u32, id: u32, stale: u32) -> Option<i32> {
    let world = m.r32(WORLD);
    let obj = create_child(m, world, 0, 0x59)?;
    let book = m.r32(SPELLBOOK);
    // unbounded in the original: None once it runs off the address space
    let mut entry = book;
    while m.r8(entry.wrapping_add(0x2F)) == 0 || m.r8(entry.wrapping_add(0x49)) as u32 != id {
        entry = entry.wrapping_add(0x59);
        if entry as u64 + 0x4A > crate::machine::MEM_TOP as u64 {
            return None;
        }
    }
    m.w8(obj, 9);
    let wid = m.r32(m.r32(WORLD) + 0x1F) >> 16;
    let nid = new_id(m, wid);
    m.w32(obj + 0x1F, nid);
    m.w32(obj + 0x2F, caster);
    memcpy_at(m, obj + 0x47, entry, 0x59, 0x17_57F4, 0x90, 4);
    if m.r8(0x19_6292) != 0 {
        m.w8(obj + 0x8F, 0xFA);
    }
    let cost = spell_cost(m, obj + 0x59, caster + 0x47)?;
    if dispatch(m, h, obj, caster, target, stale)? != 0 {
        delete_tree(m, obj)?;
    }
    Some(cost)
}

/// 5AFD5: start the spell object `spell` (cast by the player): spell 5Ch
/// is special; else by target kind: 0 on the player, 1 and 2 on `target`,
/// 3 goes off where the listener is, 4 nothing. Always 1.
pub fn start(m: &mut Machine, h: &mut impl EffectHooks, spell: u32, target: u32, stale: u32) -> Option<u32> {
    m.guard(|m| start_(m, h, spell, target, stale))?
}

fn start_(m: &mut Machine, h: &mut impl EffectHooks, spell: u32, target: u32, stale: u32) -> Option<u32> {
    let player = m.r32(PLAYER_ENTITY);
    m.w32(spell + 0x2F, player);
    let rec = spell + 0x47;
    if m.r8(rec + 0x49) == 0x5C {
        h.special(m);
        return Some(1);
    }
    match m.r8(rec + 7) {
        0 => cast_(m, h, spell, player, 0, stale)?,
        1 | 2 => cast_(m, h, spell, target, 0, stale)?,
        3 => {
            m.w32(0x19_5D5C, 0);
            let l = m.r32(LISTENER);
            for k in [7u32, 0xB, 0xF] {
                let v = m.r32(l + k);
                m.w32(spell + k, v);
            }
            h.area(m, spell);
            h.after_area(m);
        }
        _ => {}
    }
    Some(1)
}

/// 8AC9B: a disease record's daily attribute drift, when its days word
/// (+1Bh) is FEh: each attribute marked (+1 + 2n, nonzero) drains a point
/// toward the player's floor (+30h) while above it when the mark is
/// negative, or gives a drained point (+1Fh + 2n) back toward its maximum
/// (+30h) otherwise. 1 if anything moved (always 1 for other records).
pub fn drain_drift(m: &mut Machine, rec: u32) -> u32 {
    if m.r16(rec + 0x1B) as i16 as i32 != 0xFE {
        return 1;
    }
    let p = m.r32(PLAYER);
    let mut moved = 0;
    for k in 0..8u32 {
        let mark = m.r16(rec + 1 + 2 * k) as i16;
        if mark == 0 {
            continue;
        }
        let (cur, floor) = (p + 0x20 + 2 * k, p + 0x30 + 2 * k);
        let back = rec + 0x1F + 2 * k;
        if mark < 0 && (m.r16(cur) as i16) > (m.r16(floor) as i16) {
            moved = 1;
            m.w16(cur, m.r16(cur).wrapping_sub(1));
            m.w16(back, m.r16(back).wrapping_add(1));
        } else if m.r16(back) != 0 && (m.r16(cur) as i16) < (m.r16(floor) as i16) {
            moved = 1;
            m.w16(cur, m.r16(cur).wrapping_add(1));
            m.w16(back, m.r16(back).wrapping_sub(1));
        }
    }
    moved
}

/// InvHooks for callers of inventory.rs: the effect hooks done by the
/// ports here (8A4E4 end, 8DCE3 new object, 5AFD5 start) and the rest
/// passed to `h`. 96CCF starts a held spell with EDX still holding the
/// spell's own record, so kinds 1 and 2 are cast at that record as their
/// target (kept). A fault inside a start or an end (which the hook
/// signatures cannot return) sets `faulted`; a failed object allocation
/// hands out 0, as the original carries on with its null pointer.
pub struct RealInv<'a, H> {
    pub h: &'a mut H,
    /// 5B408's stale stack word (see spell.rs) for the casts started.
    pub stale: u32,
    pub faulted: bool,
}

impl<H: InvHooks + EffectHooks> InvHooks for RealInv<'_, H> {
    fn break_item(&mut self, m: &mut Machine, item: u32) {
        self.h.break_item(m, item);
    }
    fn message(&mut self, m: &mut Machine, id: u32, flag: u32) {
        InvHooks::message(self.h, m, id, flag);
    }
    fn equipped(&mut self, m: &mut Machine, item: u32) {
        self.h.equipped(m, item);
    }
    fn remove_effect(&mut self, m: &mut Machine, effect: u32) {
        if end_effect(m, effect).is_none() {
            self.faulted = true;
        }
    }
    fn new_object(&mut self, m: &mut Machine, parent: u32, size: u32) -> u32 {
        create_child(m, parent, 0, size).unwrap_or(0)
    }
    fn start_spell(&mut self, m: &mut Machine, obj: u32) {
        if start(m, self.h, obj, obj + 0x47, self.stale).is_none() {
            self.faulted = true;
        }
    }
}
