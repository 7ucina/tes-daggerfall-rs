//! runspell.c's effect runtime: putting a spell on a target, what each
//! effect type does there (spfx.c's appliers, `apply`), the active spell
//! objects it leaves, their ticks and their ends. Missiles, area spells
//! and casting pictures stay hooks (3D/presentation), as do the pick
//! lists and question boxes some appliers put up; the picks themselves
//! (dispel 891E6, create item 88C0E) are ported.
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

use crate::cstring::{memcpy_at, strcpy_at, strlen};
use crate::damage::{DamageHooks, apply_damage, die};
use crate::disease::{CurseHooks, ScheduleHooks, cure_diseases, shapechange};
use crate::inventory::{InvHooks, give_arrows, give_item};
use crate::itemgen::{ItemHooks, item_of_kind};
use crate::machine::Machine;
use crate::missile::{self, MissileHooks};
use crate::object::{clone, create_child, delete_one, delete_tree, move_to, new_id};
use crate::random::range;
use crate::spell::{FOUND_OBJECT, FOUND_SLOT, SpellHooks, find_effect, spell_cost, spell_lands};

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

/// What the runtime reaches outside the rules. Damage and death run
/// ported (damage.rs) through DamageHooks, whose `sound` (69938) and
/// `message` (7CBA1) the runtime uses too; SpellHooks' `message` is the
/// same 7CBA1.
pub trait EffectHooks: SpellHooks + DamageHooks + ItemHooks + MissileHooks {
    /// 3EC2A(text, flag): a message box (the special spell's refusal).
    fn notice(&mut self, m: &mut Machine, text: u32, flag: u32);
    /// 58E15(0, 0): the paper doll redrawn (after a change of shape).
    fn paper_doll(&mut self, m: &mut Machine);
    /// 728D2: the hands' pictures (after a change of shape).
    fn hands(&mut self, m: &mut Machine);
    /// 7D3CA: put up the pick list `list` (a 0-ended array of string
    /// pointers; 8B054 then sets the routine the pick goes to).
    fn pick_list(&mut self, m: &mut Machine, list: u32);
    /// 82487: let go of the sound channel held in [1A5AD0].
    fn release_channel(&mut self, m: &mut Machine);
    /// 7D62B: a question box (7 arguments, 3 of them on the stack).
    fn ask(&mut self, m: &mut Machine, args: [u32; 7]);
    /// 1D739, a text box: what effect type 33h reaches (44EE0, the first
    /// entry of the table after the appliers').
    fn stray_text(&mut self, m: &mut Machine);
    /// The disease cure's equipment off/on (94E25/94F31, ported)
    /// reaching the unported: disease::CurseHooks::equip_call; and the
    /// item window's (effect type 28h opens it, invwin 926AD(1, 4, 8))
    /// other than its refusal box 3EC2A (`notice`): 92349 its drawing,
    /// 12B136 the input read.
    fn equip_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

/// The item window's callees (invwin 926AD), from the effect hooks: its
/// refusal box 3EC2A as `notice`, the rest by address (`equip_call`).
struct Window<'a, H>(&'a mut H);

impl<H: EffectHooks> InvHooks for Window<'_, H> {
    fn break_item(&mut self, m: &mut Machine, item: u32) -> Option<()> {
        self.0.equip_call(m, 0x9_6F95, &[item]);
        Some(())
    }
    fn message(&mut self, m: &mut Machine, id: u32, flag: u32) {
        self.0.equip_call(m, 0x3_F09F, &[id, flag]);
    }
    fn quest_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.equip_call(m, addr, args)
    }
    fn remove_effect(&mut self, m: &mut Machine, effect: u32) {
        self.0.equip_call(m, 0x8_A4E4, &[effect]);
    }
    fn start_spell(&mut self, m: &mut Machine, obj: u32) {
        self.0.equip_call(m, 0x5_AFD5, &[obj]);
    }
}

impl<H: EffectHooks> crate::inventory::EquipHooks for Window<'_, H> {
    fn sound(&mut self, m: &mut Machine, id: u32, at: u32, volume: u32) {
        self.0.equip_call(m, 0x6_9938, &[id, at, volume]);
    }
}

impl<H: EffectHooks> ItemHooks for Window<'_, H> {
    fn magic_item(&mut self, m: &mut Machine, item: u32, arg: u32) {
        self.0.magic_item(m, item, arg);
    }
    fn artifact(&mut self, m: &mut Machine, item: u32, arg: u32) {
        self.0.artifact(m, item, arg);
    }
    fn book(&mut self, m: &mut Machine, item: u32, kind: u32) {
        self.0.book(m, item, kind);
    }
}

impl<H: EffectHooks> crate::invuse::ActionHooks for Window<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if addr == 0x3_EC2A {
            self.0.notice(m, args[0], args[1]);
            return 0;
        }
        self.0.equip_call(m, addr, args)
    }
}

/// The change of shape's (disease::shapechange's) callees, from the
/// effect hooks.
struct Shape<'a, H>(&'a mut H);

impl<H: EffectHooks> ScheduleHooks for Shape<'_, H> {
    fn message(&mut self, m: &mut Machine, text: u32) {
        DamageHooks::message(self.0, m, text);
    }
    fn notice(&mut self, m: &mut Machine, text: u32, flag: u32) {
        self.0.notice(m, text, flag);
    }
    fn paper_doll(&mut self, m: &mut Machine) {
        self.0.paper_doll(m);
    }
    fn hands(&mut self, m: &mut Machine) {
        self.0.hands(m);
    }
}

fn flags(m: &Machine, ty: u8) -> u8 {
    m.r8(TYPE_FLAGS + ty as u32 * 0xC)
}

// The public entry points run under Machine::guard: where the original
// reads past the address space (stray pointers it follows, kept) they
// give None.

/// Signed byte of the record.
fn sb(m: &Machine, a: u32) -> i32 {
    m.r8(a) as i8 as i32
}

/// 5BA28: write the cast's values into the record at `rec` for caster
/// level `level` (8 for item-cast spells) and the landing share `share`
/// (percent): durations (base + level/per * add, scaled), chances, and
/// magnitudes rolled (min + level/per * add range) and scaled; the
/// magnitude's add range bytes are cleared. A per-levels byte of 0
/// divides by zero: the divide-error handler makes the steps 0.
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
            let v = (sb(m, d + 0xE).wrapping_add(crate::random::div0(level, per).wrapping_mul(sb(m, d + 0xF)))).wrapping_mul(share) / 100;
            m.w16(rec + 0x4A + 2 * i, v as u16);
        }
        if flags(m, ty) & 2 != 0 {
            let per = sb(m, d + 0x19);
            let c = crate::random::div0(level, per).wrapping_mul(sb(m, d + 0x18)).wrapping_add(sb(m, d + 0x17));
            m.w8(rec + 0x56 + i, c as u8);
        }
        if flags(m, ty) & 4 != 0 {
            let g = rec + 5 * i;
            let per = sb(m, g + 0x24);
            let steps = crate::random::div0(level, per);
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

/// Revealing effects (type, flag mask) - invisibility, chameleon, shadow.
const REVEALED: u32 = 0x18_5C3F;

/// 5B828: `obj` attacks, which ends its invisibility, chameleon and
/// shadow (flags +D0h, tested as a word for 3004h): for each of the three
/// types an active spell with one (5B905) has that effect undone (8A550)
/// when its subtype byte is 0 - and the spell ended (8A4E4) when it was
/// the first effect and no second follows; with no such spell the flag
/// bit is cleared. None where the original faults.
pub fn reveal(m: &mut Machine, obj: u32) -> Option<()> {
    m.guard(|m| reveal_(m, obj))?
}

fn reveal_(m: &mut Machine, obj: u32) -> Option<()> {
    if m.r16(obj + 0xD0) & 0x3004 == 0 {
        return Some(());
    }
    for i in 0..3 {
        let ty = m.r32(REVEALED + 8 * i);
        // the chance and parameter go to the routine's own dead local
        let rec = find_effect(m, obj, ty, 0, 0);
        if rec == 0 {
            let mask = m.r32(REVEALED + 8 * i + 4);
            m.w32(obj + 0xD0, m.r32(obj + 0xD0) & !mask);
            continue;
        }
        let n = m.r16(FOUND_SLOT) as i16 as i32 as u32;
        if m.r8(rec.wrapping_add(n.wrapping_mul(2)).wrapping_add(1)) != 0 {
            continue;
        }
        end_one(m, rec, n, obj);
        if m.r16(FOUND_SLOT) == 0 && m.r8(rec + 2) == 0xFF {
            end_effect_(m, m.r32(FOUND_OBJECT))?;
        }
        if m.faulted() {
            return None;
        }
    }
    Some(())
}

/// 8A90C: what effect `n` does each minute on `creature`: type 1 is
/// type 4's damage again, type 12h heals health (its subtype set to 8).
fn tick_one(m: &mut Machine, h: &mut impl EffectHooks, spell: u32, creature: u32, n: u32) -> Option<()> {
    let rec = spell + 0x47;
    match m.r8(rec + 2 * n) {
        1 => damage(m, h, spell, n, creature)?,
        0x12 => {
            m.w8(rec + 2 * n + 1, 8);
            heal(m, spell, n, creature);
        }
        0x27 => {
            m.w8(TICK_FLAGS, m.r8(TICK_FLAGS) | 0x10);
            let v = m.r8(rec + 2 * n + 1);
            m.w8(m.r32(PLAYER) + 0x221, v);
        }
        _ => {}
    }
    Some(())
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
                tick_one(m, h, spell, creature, i)?;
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
        DamageHooks::sound(h, m, s, src, 0x6E);
        if caster == player && m.r8(0x19_6291) == 0 {
            missile::cast_picture(m, element);
        } else {
            missile::flash(m, h, caster, 3, 3)?;
        }
    }
    let mut target = target;
    let share = if forced == 0 {
        m.w32(TARGET_SLOT, target);
        let s = spell_lands(m, h, spell, TARGET_SLOT, stale)?;
        target = m.r32(TARGET_SLOT);
        if s == 0 {
            let text = m.r32(SAVED_TEXT);
            SpellHooks::message(h, m, text);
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
            apply_(m, h, copy, i, target)?;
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

/// "Spell effect failed." (pointer).
const FAILED_TEXT: u32 = 0x18_5097;
/// Creatures about (dwords) and their count.
const CREATURES: u32 = 0x19_0504;
const CREATURE_COUNT: u32 = 0x19_5B14;
/// The day's minute count the timed appliers add durations to.
const NOW: u32 = 0x19_5BF4;
/// The routine the pick list's choice goes to (8B054), 1 for a question.
const PICKED: u32 = 0x19_5B2C;
/// The dispel list: spell objects (dwords) and their names (pointers,
/// 0-ended), the buffer the names go to (pointer).
const DISPEL_SPELLS: u32 = 0x19_0EE4;
const DISPEL_NAMES: u32 = 0x19_0DE4;
const NAME_BUFFER: u32 = 0x19_5C44;
/// Creature kinds (block +1FAh) dispel subtype 1 and 2 banish, 7 each.
const BANISHED: u32 = 0x18_7FB8;

/// The chance byte of effect `n` against 1-100: whether it works.
fn works(m: &mut Machine, rec: u32, n: u32) -> Option<bool> {
    let chance = m.r8(rec + 0x56 + n) as i32;
    Some(range(m, 1, 100)? <= chance)
}

/// 7CBA1 with the text a pointer at `at` points to.
fn say(m: &mut Machine, h: &mut impl EffectHooks, at: u32) {
    let text = m.r32(at);
    SpellHooks::message(h, m, text);
}

fn set(m: &mut Machine, at: u32, bits: u8) {
    m.w8(at, m.r8(at) | bits);
}

/// A flag bit, with the message at the pointer `text` when it is the
/// player's.
fn flag(m: &mut Machine, h: &mut impl EffectHooks, target: u32, at: u32, bits: u8, text: u32) {
    set(m, target + at, bits);
    if target + 0x47 == m.r32(PLAYER) {
        say(m, h, text);
    }
}

/// 5B9DF: put effect `n` of the active spell object `spell` on the
/// creature `target`. The type picks the applier from XnGine's table at
/// CAE0E (handlers 88CF5..8A4BD per type at CAF40). The table holds 33h
/// entries and runs on into the next one (CB00C): type 33h reaches 44EE0
/// (a text box), types 34h-3Fh unrelated routines (the vampire's among
/// them) and higher types jump to address 0 - None there.
///
/// Flag types set a bit of the creature's flag dwords (+D0h..+D3h; 8A550
/// clears them at the end), some with a message for the player; the
/// rest are below by type. The appliers' results are dropped by 5ABE6.
pub fn apply(m: &mut Machine, h: &mut impl EffectHooks, spell: u32, n: u32, target: u32) -> Option<()> {
    m.guard(|m| apply_(m, h, spell, n, target))?
}

fn apply_(m: &mut Machine, h: &mut impl EffectHooks, spell: u32, n: u32, target: u32) -> Option<()> {
    let rec = spell + 0x47;
    let ty = m.r8(rec + 2 * n);
    let player = target + 0x47 == m.r32(PLAYER);
    let chance = m.r8(rec + 0x56 + n);
    match ty {
        0 => paralyze(m, h, rec, n, target)?,
        // 8A90C(spell, target, n): the minute's tick at once
        1 => tick_one(m, h, spell, target, n)?,
        2 => {
            m.w8(0x19_40D8, m.r8(0x19_40D8) & 0xFE);
            let at = m.r16(rec + 0x4A + 2 * n) as u32;
            m.w32(0x1A_99F4, at.wrapping_add(m.r32(NOW)));
            h.pick_list(m, 0x18_32C4);
            m.w32(PICKED, 0x8_8C0E);
        }
        3 => cure(m, h, rec, n, target)?,
        4 => damage(m, h, spell, n, target)?,
        5 => {
            if works(m, rec, n)? {
                die(m, h, target)?;
            } else {
                say(m, h, FAILED_TEXT);
            }
        }
        6 => dispel(m, h, rec, n)?,
        7 => drain(m, h, spell, n, target)?,
        8 => {
            let sub = m.r8(rec + 2 * n + 1) as u32;
            let mask = m.r32(ELEMENT_MASK + sub * 4);
            m.w32(target + 0xD0, m.r32(target + 0xD0) | mask);
            m.w8(target + 0x272 + sub, chance);
        }
        9 => fortify(m, h, spell, n, target),
        0xA => heal(m, spell, n, target),
        0xB => {
            // transfer: half the magnitude drained from the target, healed
            // on the player
            let at = rec + 0x50 + 2 * n;
            m.w16(at, m.r16(at) >> 1);
            drain(m, h, spell, n, target)?;
            let p = m.r32(PLAYER_ENTITY);
            heal(m, spell, n, p);
        }
        0xC => soul_trap(m, h, rec, n, target)?,
        0xD => flag(m, h, target, 0xD0, 4, 0x18_4628),
        0xE => {
            set(m, target + 0xD0, 8);
            if player {
                // 98941(0), then the same again after the message
                let p = m.r32(PLAYER);
                m.w8(p + 0x41, m.r8(p + 0x41) & 0xF9);
                h.release_channel(m);
                say(m, h, 0x18_462C);
                m.w8(p + 0x41, m.r8(p + 0x41) & 0xF9);
                h.release_channel(m);
            }
        }
        0xF => set(m, target + 0xD0, 0x10),
        0x10 | 0x11 => {
            set(m, target + 0xD0, if ty == 0x10 { 0x20 } else { 0x40 });
            let p = m.r32(PLAYER);
            m.w8(p + 0x21E, chance);
        }
        0x12 => flag(m, h, target, 0xD0, 0x80, 0x18_4630),
        0x13 => {
            if works(m, rec, n)? {
                flag(m, h, target, 0xD1, 1, 0x18_4634);
            } else {
                say(m, h, FAILED_TEXT);
            }
        }
        0x14..=0x16 => set(m, target + 0xD1, 2 << (ty - 0x14)),
        0x17 => flag(m, h, target, 0xD1, 0x10, 0x18_4638),
        0x18 => flag(m, h, target, 0xD1, 0x20, 0x18_463C),
        0x19 => flag(m, h, target, 0xD1, 0x40, 0x18_4640),
        0x1A => {
            // free action: also ends a paralysis
            set(m, target + 0xD1, 0x80);
            if m.r8(target + 0xD0) & 1 != 0 {
                remove_type(m, target, 0)?;
                m.w8(target + 0xD0, m.r8(target + 0xD0) & 0xFE);
            }
        }
        0x1B | 0x1C => set(m, target + 0xD2, ty - 0x1A),
        0x1D => {
            if m.r8(target + 0xD2) & 4 == 0 {
                set(m, target + 0xD2, 4);
                m.w32(target + 0xAF, m.r8(rec + 2 * n + 1) as u32);
            } else {
                say(m, h, FAILED_TEXT);
            }
        }
        0x1E => set(m, target + 0xD2, 8),
        0x1F => set(m, target + 0xD2, 0x10),
        // and 7F87E, which does nothing
        0x20 => set(m, target + 0xD2, 0x20),
        // humanoids (block +1FAh below 80h) only, or creatures only
        0x21 | 0x22 => {
            if (m.r8(target + 0x241) < 0x80) == (ty == 0x21) {
                if works(m, rec, n)? {
                    set(m, target + 0x88, 0x80);
                } else {
                    say(m, h, FAILED_TEXT);
                }
            }
        }
        0x23 => {
            set(m, target + 0xD2, 0x40);
            m.w32(target + 0x260, m.r16(rec + 0x50 + 2 * n) as u32);
            let at = m.r16(rec + 0x4A + 2 * n) as u32;
            m.w32(target + 0xAB, at.wrapping_add(m.r32(NOW)));
        }
        0x27 => set(m, target + 0xD2, 0x80),
        0x28 => {
            let p = m.r32(PLAYER);
            m.w8(p + 0x21E, chance);
            let add = m.r16(0x19_5F62);
            m.w16(p + 0x8D, m.r16(p + 0x8D).wrapping_add(add));
            if m.r16(p + 0x8D) as i16 > m.r16(p + 0x8F) as i16 {
                m.w16(p + 0x8D, m.r16(p + 0x8F));
            }
            m.w32(0x1A_A458, add as i16 as i32 as u32);
            crate::invwin::open(m, &mut Window(h), 1, 4, 8)?;
        }
        0x2A => set(m, target + 0xD3, 1),
        0x2B => {
            h.ask(m, [4000, 0x14, 0x15, 0, 0x61, 0x74, 0]);
            m.w32(PICKED, 1);
        }
        0x2C..=0x2E => set(m, target + 0xD3, 2 << (ty - 0x2C)),
        0x24..=0x26 | 0x29 | 0x2F..=0x32 => {}
        0x33 => h.stray_text(m),
        _ => return None,
    }
    Some(())
}


/// 88CF5: paralysis, unless the creature is reflecting (block +43h = 4),
/// is the player while [195BECh]+1 bit 0 holds, is paralysed already or
/// has free action (+D1h bit 80h); then by chance (a failure says
/// nothing).
fn paralyze(m: &mut Machine, h: &mut impl EffectHooks, rec: u32, n: u32, target: u32) -> Option<()> {
    let b = target + 0x47;
    if m.r8(b + 0x43) == 4 {
        return Some(());
    }
    let player = b == m.r32(PLAYER);
    if player && m.r8(m.r32(0x19_5BEC).wrapping_add(1)) & 1 != 0 {
        return Some(());
    }
    if m.r8(target + 0xD0) & 1 != 0 || m.r8(target + 0xD1) & 0x80 != 0 {
        return Some(());
    }
    if works(m, rec, n)? {
        set(m, target + 0xD0, 1);
        if player {
            say(m, h, 0x18_461C);
        }
    }
    Some(())
}

/// CurseHooks for cure_diseases, which takes only the equipment off and on
/// (whose numbered messages go to DamageHooks::message_id).
struct Cure<'a, H>(&'a mut H);

impl<H: EffectHooks> crate::time::TimeHooks for Cure<'_, H> {
    fn call(&mut self, _: &mut Machine, _: u32, _: &[u32]) -> u32 {
        unreachable!("the cure takes no time")
    }
}

impl<H: EffectHooks> CurseHooks for Cure<'_, H> {
    fn redraw(&mut self, _: &mut Machine) {
        unreachable!("the cure redraws nothing")
    }
    fn message(&mut self, m: &mut Machine, id: u32, flag: u32) {
        // the equipment taken off and put back on around a cure of the
        // player can speak (3F09F)
        DamageHooks::message_id(self.0, m, id, flag);
    }
    fn load_location(&mut self, _: &mut Machine, _: u32, _: u32) -> Option<()> {
        unreachable!("the cure goes nowhere")
    }
    fn place(&mut self, _: &mut Machine, _: u32, _: u32, _: u32, _: u32) -> Option<()> {
        unreachable!("the cure goes nowhere")
    }
    fn place_flag(&mut self, _: &mut Machine, _: u32, _: u32, _: u32) -> u32 {
        unreachable!("the cure goes nowhere")
    }
    fn clear_place_flag(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!("the cure goes nowhere")
    }
    fn free_location(&mut self, _: &mut Machine, _: u32) {
        unreachable!("the cure goes nowhere")
    }
    fn equip_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.equip_call(m, addr, args)
    }
}

/// 88E62: cure by chance (else "Spell effect failed."): subtype 0 the
/// diseases (8AF3E; the player's pending curse is cleared again), 1 the
/// poisons (kind-0Bh children with record bytes from 80h: their eight
/// attributes given back, capped at the maxima, signed, and deleted), 2 a
/// paralysis.
fn cure(m: &mut Machine, h: &mut impl EffectHooks, rec: u32, n: u32, target: u32) -> Option<()> {
    let b = target + 0x47;
    if !works(m, rec, n)? {
        say(m, h, FAILED_TEXT);
        return Some(());
    }
    match m.r8(rec + 2 * n + 1) {
        0 => {
            cure_diseases(m, &mut Cure(h), target, b)?;
            let p = m.r32(PLAYER);
            if m.r32(p + 0x1F3) != 0 {
                m.w32(p + 0x1F3, 0);
                m.w16(p + 0x6C, 0);
            }
        }
        1 => {
            let mut o = m.r32(target + 0x3F);
            while o != 0 && !m.faulted() {
                if m.r8(o) == 0xB && m.r8(o + 0x47) > 0x7F {
                    for i in 0..8 {
                        let a = b + 0x20 + 2 * i;
                        m.w16(a, m.r16(a).wrapping_add(m.r16(o + 0x47 + 0x1F + 2 * i)));
                        if (m.r16(a) as i16) > (m.r16(a + 0x10) as i16) {
                            m.w16(a, m.r16(a + 0x10));
                        }
                    }
                    o = delete_one(m, o)?;
                } else {
                    o = m.r32(o + 0x37);
                }
            }
        }
        2 => {
            if m.r8(target + 0xD0) & 1 != 0 {
                remove_type(m, target, 0)?;
                m.w8(target + 0xD0, m.r8(target + 0xD0) & 0xFE);
            }
        }
        _ => {}
    }
    Some(())
}

/// 5BC5B: take effect type `ty` out of the first of `obj`'s active
/// spells that has it, deleting the spell when nothing is left. Two kept
/// bugs from XnGine's helpers: CE4C4 gives the slot 1-based, so the FFh
/// lands on the next slot's type (the third slot's on the element byte
/// +6), and CE4E0 checks slots 0 and 1 (slot 1 twice), never 2.
pub(crate) fn remove_type(m: &mut Machine, obj: u32, ty: u8) -> Option<()> {
    let mut o = m.r32(obj + 0x3F);
    while o != 0 && !m.faulted() {
        if m.r8(o) == 9 {
            let r = o + 0x47;
            if let Some(k) = (0..3u32).find(|&k| m.r8(r + 2 * k) == ty) {
                m.w8(r + 2 * (k + 1), 0xFF);
                if m.r8(r) == 0xFF && m.r8(r + 2) == 0xFF {
                    delete_tree(m, o)?;
                    return Some(());
                }
            }
        }
        o = m.r32(o + 0x37);
    }
    Some(())
}

/// 89035: damage by the magnitude: subtype 0 health (2E914, not on the
/// player while [195AE8h] bit 40h holds), 1 fatigue (+E2h, not below 0),
/// 2 spell points (+D4h, signed, not below 0). The magnitude goes to
/// [195F28h] first. (Links' 6546F reaches it directly: linkframe.rs.)
pub(crate) fn damage(m: &mut Machine, h: &mut impl DamageHooks, spell: u32, n: u32, target: u32) -> Option<()> {
    let rec = spell + 0x47;
    let mag = m.r16(rec + 0x50 + 2 * n);
    match m.r8(rec + 2 * n + 1) {
        0 => {
            if target + 0x47 != m.r32(PLAYER) || m.r8(0x19_5AE8) & 0x40 == 0 {
                m.w16(0x19_5F28, mag);
                apply_damage(m, h, target, mag as i32, 0)?;
            }
        }
        1 => {
            m.w16(0x19_5F28, mag);
            let v = (m.r16(target + 0xE2) as i32 - mag as i32).max(0);
            m.w16(target + 0xE2, v as u16);
        }
        2 => {
            m.w16(0x19_5F28, mag);
            m.w16(target + 0xD4, m.r16(target + 0xD4).wrapping_sub(mag));
            if (m.r16(target + 0xD4) as i16) < 0 {
                m.w16(target + 0xD4, 0);
            }
        }
        _ => {}
    }
    Some(())
}

/// 8950A: drain by the magnitude: subtype 8 health (2E914), 9 fatigue
/// (not below 1), any other the attribute word of that index from block
/// +20h (signed, not below 1; subtypes past 9 reach past the eight).
fn drain(m: &mut Machine, h: &mut impl EffectHooks, spell: u32, n: u32, target: u32) -> Option<()> {
    let rec = spell + 0x47;
    let b = target + 0x47;
    let mag = m.r16(rec + 0x50 + 2 * n);
    let sub = m.r8(rec + 2 * n + 1) as u32;
    match sub {
        8 => {
            apply_damage(m, h, target, mag as i32, 0)?;
        }
        9 => {
            let v = (m.r16(b + 0x9B) as i32 - mag as i32).max(1);
            m.w16(b + 0x9B, v as u16);
        }
        _ => {
            let a = b + 0x20 + 2 * sub;
            if m.r16(a) as i16 as i32 - (mag as i32) < 1 {
                m.w16(a, 1);
            } else {
                m.w16(a, m.r16(a).wrapping_sub(mag));
            }
        }
    }
    if b == m.r32(PLAYER) {
        say(m, h, 0x18_4620);
    }
    Some(())
}

/// 896A7: fortify the attribute word of the subtype's index by the
/// magnitude; past 100 the record's magnitude is cut first (so the end
/// takes back what was added).
fn fortify(m: &mut Machine, h: &mut impl EffectHooks, spell: u32, n: u32, target: u32) {
    let rec = spell + 0x47;
    let b = target + 0x47;
    let at = rec + 0x50 + 2 * n;
    let a = b + 0x20 + 2 * m.r8(rec + 2 * n + 1) as u32;
    let v = m.r16(a) as i16 as i32 + m.r16(at) as i32;
    if v > 100 {
        m.w16(at, m.r16(at).wrapping_sub((v - 100) as u16));
    }
    m.w16(a, m.r16(a).wrapping_add(m.r16(at)));
    if b == m.r32(PLAYER) {
        say(m, h, 0x18_4624);
    }
}

/// 89757: heal by the magnitude, capped (signed) at the maximum: subtype
/// below 8 an attribute word (maxima 10h on), 8 health (block +7Ch/+7Eh),
/// 9 fatigue (block +9Bh, 64 to a point, capped at strength plus
/// endurance), 10 spell points (+8Dh/+8Fh); others nothing.
fn heal(m: &mut Machine, spell: u32, n: u32, target: u32) {
    let rec = spell + 0x47;
    let b = target + 0x47;
    let mag = m.r16(rec + 0x50 + 2 * n);
    let capped = |m: &mut Machine, a: u32, max: u32| {
        m.w16(a, m.r16(a).wrapping_add(mag));
        if m.r16(a) as i16 > m.r16(max) as i16 {
            m.w16(a, m.r16(max));
        }
    };
    match m.r8(rec + 2 * n + 1) as u32 {
        s @ 0..=7 => capped(m, b + 0x20 + 2 * s, b + 0x30 + 2 * s),
        8 => capped(m, b + 0x7C, b + 0x7E),
        9 => {
            m.w16(b + 0x9B, m.r16(b + 0x9B).wrapping_add(mag << 6));
            let max = (m.r16(b + 0x20) as i16 as i32 + m.r16(b + 0x28) as i16 as i32) << 6;
            if m.r16(b + 0x9B) as i32 > max {
                m.w16(b + 0x9B, max as u16);
            }
        }
        10 => capped(m, b + 0x8D, b + 0x8F),
        _ => {}
    }
}

/// 892BB: dispel. Subtype 0 lists the player's active spells by name
/// (names copied end to end into [195C44h]'s buffer, no bound) for a pick
/// that 891E6 acts on; 1 and 2 banish undead or daedra about (89408).
fn dispel(m: &mut Machine, h: &mut impl EffectHooks, rec: u32, n: u32) -> Option<()> {
    match m.r8(rec + 2 * n + 1) {
        0 => {
            let mut k = 0u32;
            let mut buf = m.r32(NAME_BUFFER);
            let mut o = m.r32(m.r32(PLAYER_ENTITY) + 0x3F);
            while o != 0 && !m.faulted() {
                if m.r8(o) == 9 {
                    strcpy_at(m, buf, o + 0x76, 4, 0x17_6D55, 0x11C);
                    m.w32(DISPEL_SPELLS + 4 * k, o);
                    m.w32(DISPEL_NAMES + 4 * k, buf);
                    k = k.wrapping_add(1);
                    buf = buf.wrapping_add(strlen(m, o + 0x76) + 1);
                }
                o = m.r32(o + 0x37);
            }
            m.w32(DISPEL_NAMES + 4 * k, 0);
            h.pick_list(m, DISPEL_NAMES);
            m.w32(PICKED, 0x8_91E6);
            m.w32(0x17_8A0A, rec);
            m.w32(0x1A_99F4, n);
        }
        s @ (1 | 2) => banish(m, m.r8(rec + 0x56 + n) as i32, s as u32 - 1)?,
        _ => {}
    }
    Some(())
}

/// 89408: each creature about whose kind (block +1FAh) is among the seven
/// of `group` goes (8DA91) by `chance` plus 5 per level the player is
/// above it, held to 5-95.
fn banish(m: &mut Machine, chance: i32, group: u32) -> Option<()> {
    let mut i = 0u32;
    while (i as i32) < m.r32(CREATURE_COUNT) as i32 && !m.faulted() {
        let b = m.r32(CREATURES + 4 * i).wrapping_add(0x47);
        let kind = m.r8(b.wrapping_add(0x1FA));
        if (0..7).any(|j| m.r8(BANISHED + group * 7 + j) == kind) {
            let p = m.r8(m.r32(PLAYER) + 0x81) as i32;
            let v = chance.wrapping_add((p - m.r8(b.wrapping_add(0x81)) as i32) * 5).clamp(5, 0x5F);
            if range(m, 1, 100)? <= v {
                let c = m.r32(CREATURES + 4 * i);
                delete_tree(m, c)?;
            }
        }
        i += 1;
    }
    Some(())
}

/// 891E6: the dispel list's pick `choice`: the listed spell ends (8A4E4)
/// if the player cast it, else by the dispelling effect's chance plus 5
/// per level the player is above its caster, held to 5-95.
pub fn dispel_pick(m: &mut Machine, h: &mut impl EffectHooks, choice: u32) -> Option<()> {
    m.guard(|m| dispel_pick_(m, h, choice))?
}

fn dispel_pick_(m: &mut Machine, h: &mut impl EffectHooks, choice: u32) -> Option<()> {
    let spell = m.r32(DISPEL_SPELLS.wrapping_add(choice.wrapping_mul(4)));
    let caster = m.r32(spell + 0x2F);
    if caster != m.r32(PLAYER_ENTITY) {
        let diff = m.r8(m.r32(PLAYER) + 0x81) as i32 - m.r8(caster.wrapping_add(0xC8)) as i32;
        let chance = m.r8(m.r32(0x17_8A0A).wrapping_add(m.r32(0x1A_99F4)).wrapping_add(0x56)) as i32;
        let v = (diff * 5 + chance).clamp(5, 0x5F);
        if range(m, 1, 100)? > v {
            SpellHooks::message(h, m, 0x17_6D3E);
            return Some(());
        }
    }
    end_effect_(m, spell)?;
    SpellHooks::message(h, m, 0x17_6D20);
    Some(())
}

/// Create-item choices: (group, kind) words.
const CREATABLE: u32 = 0x18_7F44;

/// 88C0E: the create-item list's pick `choice`: a new item (6Bh block)
/// in the world, expiring at [1A99F4h], of the choice's group and kind
/// (5E540; the list's materials are not applied), marked created (+72h
/// bit 10h) and given to the player (97101); arrows (3/12h) then join
/// the player's stack (972C7, inventory::give_arrows) and are deleted.
pub fn create_pick(m: &mut Machine, h: &mut impl EffectHooks, choice: u32) -> Option<()> {
    m.guard(|m| create_pick_(m, h, choice))?
}

fn create_pick_(m: &mut Machine, h: &mut impl EffectHooks, choice: u32) -> Option<()> {
    let item = create_child(m, m.r32(WORLD), 0, 0x6B)?;
    m.w8(item, 2);
    m.w32(item + 0x2B, m.r32(0x1A_99F4));
    let e = CREATABLE.wrapping_add(choice.wrapping_mul(4));
    // the group as a word (zero-extended), -1 for [195B10h]'s word
    let group = if m.r16(e) == 0xFFFF { m.r16(0x19_5B10) } else { m.r16(e) } as u32;
    let kind = m.r16(e + 2) as i16 as i32 as u32;
    item_of_kind(m, h, group, kind, item + 0x47)?;
    set(m, item + 0x72, 0x10);
    give_item(m, item);
    if m.r16(item + 0x67) == 3 && m.r16(item + 0x69) == 0x12 {
        let p = m.r32(PLAYER_ENTITY);
        give_arrows(m, h, p, item, 1)?;
    }
    Some(())
}

/// 8992F: soul trap, on creatures only (block +1FAh from 80h says
/// "Trap will not work on humanoids!"): a kind-13h child counting the
/// effect's duration down (+1Dh) with its chance (+1Bh); the effect is
/// struck from the record (FFh), so the copy does not stay for it.
fn soul_trap(m: &mut Machine, h: &mut impl EffectHooks, rec: u32, n: u32, target: u32) -> Option<()> {
    if m.r8(target + 0x241) >= 0x80 {
        SpellHooks::message(h, m, 0x17_6D5C);
        return Some(());
    }
    SpellHooks::message(h, m, 0x17_6D7D);
    let c = create_child(m, target, 0, 0)?;
    m.w8(c, 0x13);
    m.w16(c + 0x15, 3);
    m.w16(c + 0x1D, m.r16(rec + 0x4A + 2 * n));
    m.w16(c + 0x1B, m.r8(rec + 0x56 + n) as u16);
    m.w8(rec + 2 * n, 0xFF);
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
                missile::flash(m, h, caster, 3, 3)?;
            }
            1
        }
        1 | 3 => {
            cast_(m, h, spell, target, 0, stale)?;
            1
        }
        2 | 4 => {
            missile::launch(m, h, spell, caster, target)?;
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
    // unbounded in the original: it faults at the first read past the
    // address space (latched here: the state is the original's there)
    let mut entry = book;
    loop {
        let used = m.r8(entry.wrapping_add(0x2F));
        if m.faulted() {
            return None;
        }
        if used != 0 {
            let eid = m.r8(entry.wrapping_add(0x49)) as u32;
            if m.faulted() {
                return None;
            }
            if eid == id {
                break;
            }
        }
        entry = entry.wrapping_add(0x59);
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

/// 5A9F8: the player's weapon casts spell `id` (the first spellbook entry
/// in use with that id) at `target`: a spell object (kind 9, a fresh
/// id) under the parent of the listener object [195AA4] (+43h), the entry
/// copied in, its caster byte FAh, priced against the player (3A0C0 on
/// the copied record, as the player's own casts are), started (5AFD5)
/// and, as the start always answers 1, deleted. Returns the price. None
/// where the spellbook search runs off the address space or the original
/// faults.
pub fn strike_cast(m: &mut Machine, h: &mut impl EffectHooks, id: u32, target: u32, stale: u32) -> Option<i32> {
    m.guard(|m| strike_cast_(m, h, id, target, stale))?
}

fn strike_cast_(m: &mut Machine, h: &mut impl EffectHooks, id: u32, target: u32, stale: u32) -> Option<i32> {
    let parent = m.r32(m.r32(0x19_5AA4).wrapping_add(0x43));
    let obj = create_child(m, parent, 0, 0x59)?;
    let mut entry = m.r32(SPELLBOOK);
    // unbounded in the original: it faults at the first read past the
    // address space (latched here: the state is the original's there)
    loop {
        let used = m.r8(entry.wrapping_add(0x2F));
        if m.faulted() {
            return None;
        }
        if used != 0 {
            let eid = m.r8(entry.wrapping_add(0x49)) as u32;
            if m.faulted() {
                return None;
            }
            if eid == id {
                break;
            }
        }
        entry = entry.wrapping_add(0x59);
    }
    m.w8(obj, 9);
    let wid = m.r32(m.r32(WORLD).wrapping_add(0x1F)) >> 16;
    let nid = new_id(m, wid);
    m.w32(obj.wrapping_add(0x1F), nid);
    memcpy_at(m, obj.wrapping_add(0x47), entry, 0x59, 0x17_57F4, 0x79, 4);
    m.w8(obj.wrapping_add(0x8F), 0xFA);
    let cost = spell_cost(m, obj.wrapping_add(0x47), m.r32(PLAYER))?;
    if start(m, h, obj, target, stale)? != 0 {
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
        // 67027(0): the werebeast's change of shape, cast
        shapechange(m, &mut Shape(h), 0)?;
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
            missile::area(m, h, spell)?;
            missile::cast_queued(m, h)?;
        }
        _ => {}
    }
    Some(1)
}

/// 5AFD5 as 96CCF calls it for a cast-when-held spell: EDX still holds
/// the spell's own record, so kinds 1 and 2 are cast at that record as
/// their target (kept). `stale` is 5B408's stale stack word (spell.rs).
/// None where the start faults.
pub fn start_held(m: &mut Machine, h: &mut impl EffectHooks, spell: u32, stale: u32) -> Option<()> {
    start(m, h, spell, spell + 0x47, stale).map(|_| ())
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
    fn break_item(&mut self, m: &mut Machine, item: u32) -> Option<()> {
        InvHooks::break_item(self.h, m, item)
    }
    fn message(&mut self, m: &mut Machine, id: u32, flag: u32) {
        InvHooks::message(self.h, m, id, flag);
    }
    fn quest_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        InvHooks::quest_call(self.h, m, addr, args)
    }
    fn remove_effect(&mut self, m: &mut Machine, effect: u32) {
        if end_effect(m, effect).is_none() {
            self.faulted = true;
        }
    }
    fn start_spell(&mut self, m: &mut Machine, obj: u32) {
        if start_held(m, self.h, obj, self.stale).is_none() {
            self.faulted = true;
        }
    }
}
