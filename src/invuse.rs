//! inven.c: what the inventory screen does with an item - using it
//! (94FA8), taking it (949AA) and asking what it is (954DD) - with their
//! helpers: light sources (5E722), drinking a potion (9038D), a quest's
//! own item (98B91), the map item (98C7E), the gold taken (7F185, a letter
//! of credit 7F51B past what the player can carry), an object's partner
//! sharing its id (98F1D) and making a carried item (45A1D).
//!
//! The item picked on the screen is [1AA55C]; the container shown beside
//! the player's is [1AA57C] (the wagon [1959E8] when it is the wagon).
//! An item's block (+47h) holds +20h group, +22h kind, +24h value (gold:
//! the coins), +2Ah flags, +3Fh a word (a book's id, a quest item's
//! message), +43h its enchantment pairs (itemgen.rs).
//!
//! The object library, weights (money.rs), give_item 97101, the arrows
//! 972C7, the slot effects 96B77, the equip dispatcher 95F82, the item
//! maker 5E540, special diseases 65A8C, quest events 4BBD8, readying a potion (5AE5F) and sprintf
//! run for real; everything that draws, plays, reads input or casts goes
//! through `ActionHooks::call` by address.

use crate::cstring::{memcpy_at, strcat_at, strlen};
use crate::heap::mc_site;
use crate::inventory::{EquipHooks, PLAYER, PLAYER_ENTITY, Quests, equip, give_arrows, give_item, unequip_effects, wear};
use crate::itemgen::{ItemHooks, item_of_kind};
use crate::machine::Machine;
use crate::money::{carried_weight, carry_limit};
use crate::object::{WORLD, create_child, delete_one, delete_tree, move_to, new_id};
use crate::printf::sprintf_args;

/// The item picked on the inventory screen.
pub const SELECTED: u32 = 0x1A_A55C;
/// The container shown beside the player's (the wagon, or a pile).
pub const OTHER: u32 = 0x1A_A57C;
pub const WAGON: u32 = 0x19_59E8;
const WAGON_COUNTS: u32 = 0x19_62AE;
/// The third inventory container (letters of credit go there).
const LETTERS: u32 = 0x19_59E0;
/// The coins counted while taking gold.
pub const GOLD_TAKEN: u32 = 0x1A_A454;
/// The gold pile that is the player's own (not counted when taken).
const OWN_GOLD: u32 = 0x19_5B20;
const CAMERA: u32 = 0x19_5AA4;
const FLAGS: u32 = 0x19_40D8;
/// Nonzero while an input event waits (12B136 takes it).
pub const INPUT: u32 = 0x12_AC00;
const CREATURES_NEAR: u32 = 0x19_5B14;
const SUMMONING: u32 = 0x19_629D;
const FROM_ITEM: u32 = 0x19_629A;
const CAST_SAVE: u32 = 0x18_5C14;
const MAP_FRAME: u32 = 0x19_0EAC;
/// The block 98B91 found for a quest item.
pub const QUEST_FOUND: u32 = 0x19_9764;
const SCRATCH: u32 = 0x19_5C44;
const INVEN_C: u32 = 0x17_704C;
const POTIONS_C: u32 = 0x17_6E94;
const TEXT_COLOUR: u32 = 0x12_B508;
const MESSAGE_TIME: u32 = 0x19_5F2E;
const INFO_ITEM: u32 = 0x19_5AA8;
const INFO_BLOCK: u32 = 0x19_5A80;
const INFO_TEXT: u32 = 0x19_5ACC;
const INFO_BOOK: u32 = 0x19_5AD4;
const INFO_SHOWN: u32 = 0x19_6279;
const SOUND_SLOT: u32 = 0x19_5AF4;
/// The port's stand-in for 98C7E's stack frame (ebp-2Ch, 14h bytes),
/// whose address it passes to the map routines and keeps at [190EAC].
pub const MAP_SCRATCH: u32 = 0x3E_A000;

/// Everything the actions call that the port doesn't model: drawing,
/// sounds outside 95F82, input, casting, creatures, rest, books.
pub trait ActionHooks: EquipHooks + ItemHooks {
    /// The unported callee at `addr` with its register arguments; the
    /// result is EAX where the original uses it (63495's creature).
    /// 12B136 must take the waiting event (clear [12AC00]).
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

fn sx16(v: u16) -> u32 {
    v as i16 as i32 as u32
}

/// Take input events until none waits (12B136 in a loop).
fn drain_input(m: &mut Machine, h: &mut impl ActionHooks) {
    while m.r8(INPUT) != 0 && !m.faulted() {
        h.call(m, 0x12_B136, &[]);
    }
}

/// 98B91: the item belongs to a running quest (a partner and a quest
/// byte +26h): its block goes to [199764], 1; else 0.
pub fn quest_item(m: &mut Machine, obj: u32) -> u32 {
    if m.r32(obj + 0x33) == 0 || m.r8(obj + 0x26) == 0 {
        return 0;
    }
    let q = crate::quests::find(m, m.r8(obj + 0x26) as u32);
    m.w32(QUEST_FOUND, q);
    1
}

/// 5E722: a light source (block `b`, group 0Ch or 6) is turned: its step
/// +32h moves along the table of its kinds (0Ch: 185FFCh, the others
/// 18606Bh): forward when the next entry is the same, else back to the
/// first of the run, and one on for kind 9/0Ah (0Ch) or 0Dh/0Eh.
pub fn turn_light(m: &mut Machine, b: u32) {
    let (table, kind) = if m.r16(b + 0x20) == 0xC { (0x18_5FFC, 9) } else { (0x18_606B, 0xD) };
    let step = b + 0x32;
    let i = (m.r16(step) & 0x7F) as u32;
    let at = |m: &Machine, i: u32| m.r8(table + i);
    if at(m, i) == 0 {
        return;
    }
    if at(m, i + 1) == at(m, i) {
        m.w16(step, m.r16(step).wrapping_add(1));
        return;
    }
    let mut v = i.wrapping_sub(1);
    while at(m, v.wrapping_add(1)) == at(m, v) && !m.faulted() {
        v = v.wrapping_sub(1);
        m.w16(step, m.r16(step).wrapping_sub(1));
    }
    let k = m.r16(b + 0x22) as u32;
    if k == kind || k == kind + 1 {
        m.w16(step, m.r16(step).wrapping_add(1));
    }
}

/// 5AE5F's callees through ActionHooks (the book's own never come up).
struct Book<'a, H>(&'a mut H);

/// The change of shape's (67027's) callees.
impl<H: ActionHooks> crate::disease::ScheduleHooks for Book<'_, H> {
    fn message(&mut self, m: &mut Machine, text: u32) {
        self.0.call(m, 0x7_CBA1, &[text]);
    }
    fn notice(&mut self, m: &mut Machine, text: u32, flag: u32) {
        self.0.call(m, 0x3_EC2A, &[text, flag]);
    }
    fn paper_doll(&mut self, m: &mut Machine) {
        self.0.call(m, 0x5_8E15, &[0, 0]);
    }
    fn hands(&mut self, m: &mut Machine) {
        self.0.call(m, 0x7_28D2, &[]);
    }
}

impl<H: ActionHooks> crate::spellbook::BookHooks for Book<'_, H> {
    fn open(&mut self, _: &mut Machine, _: u32) -> u32 {
        unreachable!("5AE5F opens no book")
    }
    fn picture(&mut self, _: &mut Machine, _: u32) {
        unreachable!("5AE5F draws no book")
    }
    fn text(&mut self, _: &mut Machine, _: u32, _: u32, _: u32, _: u32, _: u32) {
        unreachable!("5AE5F draws no book")
    }
    fn font(&mut self, _: &mut Machine, _: u32) {
        unreachable!("5AE5F draws no book")
    }
    fn poll(&mut self, _: &mut Machine, _: u32) -> u32 {
        unreachable!("5AE5F opens no book")
    }
    fn show(&mut self, _: &mut Machine, _: u32) {
        unreachable!("5AE5F draws no book")
    }
    fn close(&mut self, _: &mut Machine) {
        unreachable!("5AE5F opens no book")
    }
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32) {
        self.0.sound(m, sound, source, volume);
    }
    fn button(&mut self, _: &mut Machine, _: u32) {
        unreachable!("5AE5F opens no book")
    }
    fn say(&mut self, m: &mut Machine, text: u32) {
        self.0.call(m, 0x7_CBA1, &[text]);
    }
    fn broadcast(&mut self, m: &mut Machine, kind: u32, obj: u32) {
        self.0.call(m, 0x4_BC43, &[kind, obj]);
    }
    fn cast(&mut self, m: &mut Machine, spell: u32, target: u32, forced: u32) {
        self.0.call(m, 0x5_ABE6, &[spell, target, forced]);
    }
}

/// 9038D: drink the potion `potion` (a kind-1Fh object, its recipe at
/// +5Bh): a spell object (kind 9, 59h block, flag +15h bit 0, a fresh
/// id of kind 321h) under the world takes the recipe's 59h bytes and is
/// readied (spellbook::ready 5AE5F, with [19629A] set) - then deleted,
/// even when 5AE5F holds it for a target (the held pointer is left
/// dangling, as in the original).
pub fn drink(m: &mut Machine, h: &mut impl ActionHooks, potion: u32) -> Option<()> {
    let o = create_child(m, m.r32(WORLD), 0, 0x59)?;
    let saved = m.r8(FROM_ITEM);
    m.w8(o, 9);
    m.w8(o + 0x15, m.r8(o + 0x15) | 1);
    let id = new_id(m, 0x321);
    m.w32(o + 0x1F, id);
    memcpy_at(m, o + 0x47, potion.wrapping_add(0x5B), 0x59, POTIONS_C, 0x21C, 4);
    m.w8(FROM_ITEM, 1);
    crate::spellbook::ready(m, &mut Book(h), o)?;
    m.w8(FROM_ITEM, saved);
    delete_tree(m, o)?;
    Some(())
}

/// The summoning enchantments (1Ah/4, 1Ah/8): with creatures about, a
/// creature of `kind` (read only then) is spawned (63495 with [19629D]
/// set) and marked bound (+87h bit 1), and the item wears by 100;
/// otherwise a message.
fn summon(m: &mut Machine, h: &mut impl ActionHooks, kind: fn(&Machine) -> u32, none: u32, failed: u32) -> Option<()> {
    if m.r32(CREATURES_NEAR) == 0 {
        h.call(m, 0x7_CBA1, &[none]);
        return Some(());
    }
    m.w8(SUMMONING, 1);
    let kind = kind(m);
    let c = h.call(m, 0x6_3495, &[kind]);
    m.w8(SUMMONING, 0);
    if c == 0 {
        h.call(m, 0x7_CBA1, &[failed]);
    } else {
        m.w8(c.wrapping_add(0x87), m.r8(c.wrapping_add(0x87)) | 2);
        let item = m.r32(SELECTED);
        wear(m, h, item, 100)?;
    }
    Some(())
}

/// 94FA8: use the picked item. Not the player's own (+15h bit 5): a
/// message. Otherwise it is marked used (block +2Bh bit 1, its partner's
/// too) and [1940D8] bit 3 set; then by its first enchantment: 1Ah/3
/// casts spell 5Ch (wear 50), 1Ah/4 and 1Ah/8 summon, 1Ah/5 rests (3B1F3)
/// and is used up, 1Ah/9 empties it (its contents deleted). Any other
/// item casts each of its type-0 spells (wear 10 each, [185C14] kept)
/// and a 15h/0 pair hurts the player by level/2+1 (wear 2); then by
/// group: a quest item 9/5 shows its message, group 0 gives its special
/// disease (kind+88h) and is used up, a letter 1Bh/0 opens (with
/// contents), a book (7) is read, a light (6, 0Ch) turned, a bottle 1/1
/// holding a potion is drunk and used up; else, if nothing was cast and
/// it is no quest's, "You cannot use this". None where the original
/// faults.
pub fn use_item(m: &mut Machine, h: &mut impl ActionHooks) -> Option<()> {
    m.guard(|m| use_inner(m, h))?
}

fn use_inner(m: &mut Machine, h: &mut impl ActionHooks) -> Option<()> {
    let obj = m.r32(SELECTED);
    let b = obj.wrapping_add(0x47);
    if m.r16(obj.wrapping_add(0x15)) & 0x20 != 0 {
        h.call(m, 0x3_EC2A, &[0x17_710F, 1]);
        return Some(());
    }
    m.w8(b + 0x2B, m.r8(b + 0x2B) | 2);
    let partner = m.r32(obj + 0x33);
    if partner != 0 {
        m.w8(partner + 0x72, m.r8(partner + 0x72) | 2);
    }
    m.w8(FLAGS, m.r8(FLAGS) | 8);
    let first = (m.r16(b + 0x43) as i16, m.r16(b + 0x45) as i16);
    match first {
        (0x1A, 3) => {
            h.call(m, 0x5_A91A, &[0x5C]);
            let item = m.r32(SELECTED);
            return wear(m, h, item, 0x32);
        }
        (0x1A, 4) => return summon(m, h, |_| 0x1B, 0x17_7129, 0x17_7147),
        // the monster kind of the current location's record
        (0x1A, 8) => return summon(m, h, |m| m.r8(m.r32(0x19_0504).wrapping_add(0x241)) as u32, 0x17_716F, 0x17_718D),
        (0x1A, 5) => {
            h.call(m, 0x3_B1F3, &[0x32]);
            let item = m.r32(SELECTED);
            delete_tree(m, item)?;
            return Some(());
        }
        (0x1A, 9) => {
            let inside = m.r32(m.r32(SELECTED).wrapping_add(0x3F));
            if inside == 0 {
                h.message(m, 0x14, 1);
            } else {
                delete_tree(m, inside)?;
                h.message(m, 0x20, 1);
            }
            return Some(());
        }
        _ => {}
    }
    let mut cast = false;
    if first.0 != -1 {
        let mut i = 0;
        while i < 10 && m.r16(b + 0x43 + 4 * i) as i16 != -1 && !m.faulted() {
            let pair = b + 0x43 + 4 * i;
            if m.r16(pair) == 0 {
                let saved = m.r16(CAST_SAVE);
                m.w8(FROM_ITEM, 1);
                h.call(m, 0x5_A91A, &[sx16(m.r16(pair + 2))]);
                m.w8(FROM_ITEM, 1);
                cast = true;
                m.w16(CAST_SAVE, saved);
                let item = m.r32(SELECTED);
                wear(m, h, item, 10)?;
            }
            if m.r16(pair) == 0x15 && m.r16(pair + 2) == 0 {
                let level = m.r8(m.r32(PLAYER) + 0x81) as u32;
                h.call(m, 0x2_E914, &[m.r32(PLAYER_ENTITY), (level >> 1) + 1, 0]);
                let item = m.r32(SELECTED);
                wear(m, h, item, 2)?;
            }
            i += 1;
        }
    }
    let group = m.r16(b + 0x20);
    let kind = m.r16(b + 0x22);
    if group == 9 && kind == 5 && m.r16(b + 0x3F) != 0 {
        let item = m.r32(SELECTED);
        if quest_item(m, item) != 0 {
            let q = m.r32(QUEST_FOUND);
            h.quest_call(m, 0x3_EDF4, &[q, sx16(m.r16(b + 0x3F)), 1]);
        } else {
            h.call(m, 0x3_EEE0, &[b + 0xA, m.r16(b + 0x3F) as u32, 1]);
        }
    } else if group == 0 {
        let player = m.r32(PLAYER_ENTITY);
        crate::disease::catch_special(m, player, kind as u32 + 0x88, 1)?;
        delete_tree(m, obj)?;
    } else if group == 0x1B && kind == 0 {
        if m.r32(obj + 0x3F) == 0 {
            h.message(m, 0xC, 1);
        } else {
            drain_input(m, h);
            h.call(m, 0x9_2BF7, &[]);
            h.call(m, 0x4_17C8, &[1]);
            m.w8(FLAGS, m.r8(FLAGS) | 0x80);
        }
    } else if group == 7 {
        drain_input(m, h);
        h.call(m, 0x9_2BF7, &[]);
        h.call(m, 0x5_9B7B, &[sx16(m.r16(b + 0x3F))]);
        m.w8(FLAGS, m.r8(FLAGS) | 0x80);
    } else if group == 6 || group == 0xC {
        turn_light(m, b);
    } else if group == 1 && kind == 1 && m.r32(obj + 0x3F) != 0 && m.r8(m.r32(obj + 0x3F)) == 0x1F {
        let potion = m.r32(obj + 0x3F);
        drink(m, h, potion)?;
        delete_tree(m, obj)?;
    } else if !cast && m.r8(obj + 0x26) == 0 {
        m.w16(MESSAGE_TIME, 0x1E);
        m.w8(TEXT_COLOUR, 0x92);
        let text = m.r32(0x18_4221);
        h.call(m, 0x3_EC2A, &[text, 1]);
    }
    Some(())
}

/// 98C7E: the map item `item` (deleted when given) reveals a location:
/// 880F8 fills a frame (the port's at MAP_SCRATCH, its address kept at
/// [190EAC]) whose +0Ch is the location record, message 1F3h, 88213
/// marks the record's +1Bh word, 86397 takes the frame.
pub fn read_map(m: &mut Machine, h: &mut impl ActionHooks, item: u32) -> Option<()> {
    if item != 0 {
        delete_tree(m, item)?;
    }
    m.w32(MAP_FRAME, MAP_SCRATCH);
    h.call(m, 0x8_80F8, &[MAP_SCRATCH]);
    h.message(m, 0x1F3, 1);
    let rec = m.r32(MAP_SCRATCH + 0xC);
    h.call(m, 0x8_8213, &[m.r16(rec.wrapping_add(0x1B)) as u32, 1]);
    h.call(m, 0x8_6397, &[MAP_SCRATCH]);
    Some(())
}

/// 45A1D: an item of `group` (a word) and `kind` made under `parent`
/// (kind 2, 6Bh block); one whose flags (+2Ah bit 3) say it comes in a
/// container is put inside a new 1/1 item, which is what is returned.
/// With ECX nonzero the original also equips the result (`make_equipped`).
pub fn make_carried(m: &mut Machine, h: &mut impl ItemHooks, parent: u32, group: u32, kind: u32) -> Option<u32> {
    let p = create_child(m, parent, 0, 0x6B)?;
    m.w8(p, 2);
    item_of_kind(m, h, group & 0xFFFF, kind, p + 0x47)?;
    if m.r16(p + 0x47 + 0x2A) & 8 == 0 {
        return Some(p);
    }
    let q = create_child(m, parent, 0, 0x6B)?;
    m.w8(q, 2);
    move_to(m, q, p);
    item_of_kind(m, h, 1, 1, q + 0x47)?;
    Some(q)
}

/// 45A1D with ECX nonzero: `make_carried`, then the result equipped
/// (95F82).
pub fn make_equipped(m: &mut Machine, h: &mut (impl ItemHooks + EquipHooks), parent: u32, group: u32, kind: u32) -> Option<u32> {
    let r = make_carried(m, h, parent, group, kind)?;
    equip(m, h, r)?;
    Some(r)
}

/// 7F51B: a letter of credit for `gold` in the letters' container (a
/// 1Bh/2 item, +6Bh the sum).
pub fn letter_of_credit(m: &mut Machine, h: &mut impl ItemHooks, gold: u32) -> Option<()> {
    let letters = m.r32(LETTERS);
    let o = make_carried(m, h, letters, 0x1B, 2)?;
    m.w32(o + 0x6B, gold);
    Some(())
}

/// 7F185: `gold` coins go to the player: past four times the carry limit
/// (weight plus gold/100, signed) as a letter of credit, else into the
/// player's gold (+85h).
pub fn add_gold(m: &mut Machine, h: &mut impl ItemHooks, gold: u32) -> Option<()> {
    let player = m.r32(PLAYER_ENTITY);
    let w = (carried_weight(m, player) as i32).wrapping_add(gold as i32 / 100);
    if w > carry_limit(m).wrapping_shl(2) {
        letter_of_credit(m, h, gold)?;
    } else {
        let a = m.r32(PLAYER) + 0x85;
        m.w32(a, m.r32(a).wrapping_add(gold));
    }
    Some(())
}

/// 98F1D: the partner (+33h) takes the object's id.
pub fn share_id(m: &mut Machine, obj: u32) {
    let partner = m.r32(obj + 0x33);
    if partner != 0 {
        m.w32(partner + 0x1F, m.r32(obj + 0x1F));
    }
}

/// 949AA: take `obj` (from a pile, the wagon, or out of what the player
/// carries). From outside the player's own containers it must fit: into
/// the wagon 3000 in all (its contents counted, [1962AE]), else within
/// four times the carry limit (not group 17h). Then: 17h/0 goes straight
/// in (97101); the map 1Bh/8 is read (on the picked item); a kind-36h
/// object becomes an item; arrows 3/12h join the stack (972C7, the count
/// shown at [195AF4]+73h); the picked item, when equipped, is taken off
/// (slot effects, slot cleared); otherwise it gets a fresh id (its
/// partner too), and gold 1Ch/0 is counted (not the player's own pile),
/// deleted and added (7F185, "... gold" shown, sound CCh), anything else
/// loses its owner (+2Fh), raises quest event 3, takes the camera's
/// position and goes into the wagon (when shown) or the inventory
/// (97101, result 1). Result 0 otherwise; None where the original faults.
pub fn take(m: &mut Machine, h: &mut impl ActionHooks, obj: u32) -> Option<u32> {
    m.guard(|m| take_inner(m, h, obj))?
}

fn take_inner(m: &mut Machine, h: &mut impl ActionHooks, obj: u32) -> Option<u32> {
    let b = obj.wrapping_add(0x47);
    if m.r32(m.r32(obj.wrapping_add(0x43)).wrapping_add(0x43)) != m.r32(PLAYER_ENTITY) {
        if m.r32(OTHER) == m.r32(WAGON) {
            let w = carried_weight(m, obj);
            m.w8(WAGON_COUNTS, 1);
            let wagon = m.r32(WAGON);
            let in_wagon = carried_weight(m, wagon);
            m.w8(WAGON_COUNTS, 0);
            if w.wrapping_add(in_wagon) as i32 > 3000 {
                h.call(m, 0x3_EC2A, &[0x17_70EA, 1]);
                return Some(0);
            }
        } else if m.r16(b + 0x20) != 0x17 {
            let w = carried_weight(m, obj);
            let player = m.r32(PLAYER_ENTITY);
            let carried = carried_weight(m, player);
            if w.wrapping_add(carried) as i32 > carry_limit(m).wrapping_shl(2) {
                h.call(m, 0x3_EC2A, &[0x17_70CA, 1]);
                return Some(0);
            }
        }
    }
    if m.r16(b + 0x20) == 0x17 && m.r16(b + 0x22) == 0 {
        give_item(m, obj);
        return Some(0);
    }
    if m.r16(b + 0x20) == 0x1B && m.r16(b + 0x22) == 8 {
        let item = m.r32(SELECTED);
        read_map(m, h, item)?;
        return Some(0);
    }
    if m.r8(obj) == 0x36 {
        m.w8(obj, 2);
    }
    if m.r16(b + 0x20) == 3 && m.r16(b + 0x22) == 0x12 {
        let count = m.r8(b + 0x31);
        let player = m.r32(PLAYER_ENTITY);
        give_arrows(m, h, player, obj, 1)?;
        let at = m.r32(SOUND_SLOT) + 0x73;
        m.w16(at, count as u16);
        return Some(0);
    }
    // CE44C: the slot holding the picked item
    let slots = m.r32(PLAYER) + 0x16F;
    let picked = m.r32(SELECTED);
    if let Some(n) = (0..0x1B).find(|&n| m.r32(slots + 4 * n) == picked) {
        let at = slots + 4 * n;
        let item = m.r32(at);
        unequip_effects(m, h, item, n);
        m.w32(at, 0);
        return Some(0);
    }
    m.w32(GOLD_TAKEN, 0);
    let id = new_id(m, 100);
    m.w32(obj + 0x1F, id);
    // once here, once more in 98F1D
    share_id(m, obj);
    share_id(m, obj);
    if m.r16(b + 0x20) == 0x1C && m.r16(b + 0x22) == 0 {
        if obj != m.r32(OWN_GOLD) {
            m.w32(GOLD_TAKEN, m.r32(GOLD_TAKEN).wrapping_add(m.r32(b + 0x24)));
        }
        delete_one(m, obj)?;
        let gold = m.r32(GOLD_TAKEN);
        if gold == 0 {
            return Some(0);
        }
        add_gold(m, h, gold)?;
        m.w8(TEXT_COLOUR, 0x90);
        mc_site(m, INVEN_C, 0x4D5);
        let fmt = m.r32(0x18_32A4);
        let gold = m.r32(GOLD_TAKEN);
        sprintf_args(m, 0x19_03A4, fmt, &[gold])?;
        h.call(m, 0x3_EC2A, &[0x19_03A4, 1]);
        let camera = m.r32(CAMERA);
        h.sound(m, 0xCC, camera, 100);
        return Some(0);
    }
    m.w32(obj + 0x2F, 0);
    crate::quests::trigger(m, &mut Quests(h), 3, obj, 0)?;
    let camera = m.r32(CAMERA);
    for off in [7, 0xB, 0xF] {
        m.w32(obj + off, m.r32(camera + off));
    }
    if m.r32(OTHER) == m.r32(WAGON) {
        let wagon = m.r32(OTHER);
        move_to(m, wagon, obj);
        return Some(0);
    }
    give_item(m, obj);
    Some(1)
}

/// 993CB: a recipe's ingredients as one string at [195C44]+D6D8h: each
/// ingredient (bytes +0.., ended by FEh or after 8; their groups at +0Ah)
/// is the item template's name (17D22Ah + 30h x the group table's entry
/// at [185F88+4 x group]), then a separator (177346h); one more NUL after
/// the end. Returns the string.
pub fn recipe_text(m: &mut Machine, rec: u32) -> u32 {
    let buf = m.r32(SCRATCH).wrapping_add(0xD6D8);
    m.w8(buf, 0);
    let mut i = 0;
    while m.r8(rec.wrapping_add(i)) as i8 != -2 && i < 8 && !m.faulted() {
        let group = m.r8(rec.wrapping_add(i + 0xA)) as i8 as i32 as u32;
        let kind = m.r8(rec.wrapping_add(i)) as i8 as i32 as u32;
        let table = m.r32(0x18_5F88u32.wrapping_add(group.wrapping_mul(4)));
        let n = m.r16(table.wrapping_add(kind.wrapping_mul(2))) as i16 as i32 as u32;
        strcat_at(m, buf, 0x17_D22Au32.wrapping_add(n.wrapping_mul(0x30)), INVEN_C, 0xC80, 4);
        strcat_at(m, buf, 0x17_7346, INVEN_C, 0xC81, 4);
        i += 1;
    }
    let n = strlen(m, buf);
    m.w8(buf.wrapping_add(n).wrapping_add(1), 0);
    buf
}

/// 954DD: what the item `obj` (block `b`) is: a message chosen by its
/// first enchantment and group (a recipe 1Bh/4 lists its ingredients, a
/// painting 0Dh is described by 5F5E7, a book 7 names its title through
/// 75172 into [195C44]+F618h), then, after the input is taken, a second
/// one (3F8h) for an enchanted item. [195AA8], [195A80] keep the item.
/// None where the original faults.
pub fn describe(m: &mut Machine, h: &mut impl ActionHooks, obj: u32, b: u32) -> Option<()> {
    m.guard(|m| describe_inner(m, h, obj, b))
}

fn describe_inner(m: &mut Machine, h: &mut impl ActionHooks, obj: u32, b: u32) {
    m.w8(TEXT_COLOUR, 0x92);
    m.w32(INFO_ITEM, obj);
    m.w32(INFO_BLOCK, b);
    let group = m.r16(b + 0x20);
    let kind = m.r16(b + 0x22);
    if m.r16(b + 0x43) as i16 == 0x1A && m.r16(b + 0x45) as i16 == 9 {
        h.message(m, 0x3EC, 1);
    } else if group == 0x1B && kind == 4 {
        let rec = 0x18_0B3A + m.r8(b + 0x31) as u32 * 0x6D;
        m.w32(INFO_TEXT, rec);
        h.call(m, 0x3_EC2A, &[0x17_71B5, 1]);
        let text = recipe_text(m, rec);
        h.call(m, 0x3_EC2A, &[text, 1]);
    } else if group == 0x1B && kind == 6 {
        h.message(m, 0x431, 1);
    } else if group == 0xD {
        h.call(m, 0x5_F5E7, &[b]);
    } else if group == 7 {
        if m.r16(b + 0x43) as i16 == 0x1A {
            h.message(m, 0x3F7, 1);
        } else {
            let buf = m.r32(SCRATCH).wrapping_add(0xF618);
            h.call(m, 0x7_5172, &[buf, m.r16(b + 0x3F) as u32]);
            m.w32(INFO_BOOK, buf);
            h.message(m, 0x3F1, 1);
        }
    } else if group == 2 {
        let id = if m.r16(m.r32(INFO_BLOCK) + 0x2A) & 0x800 != 0 { 0x3F6 } else { 0x3E8 };
        h.message(m, id, 1);
    } else if group == 3 {
        let block = m.r32(INFO_BLOCK);
        let id = if m.r32(obj + 0x3F) != 0 {
            0x3ED
        } else if m.r16(block + 0x22) == 0x12 {
            0x3F3
        } else if m.r16(block + 0x2A) & 0x800 == 0 {
            0x3E9
        } else if m.r16(block + 0x20) == 3 {
            0x3F4
        } else {
            0x3F5
        };
        h.message(m, id, 1);
    } else if group == 1 && m.r32(obj + 0x3F) != 0 && m.r8(m.r32(obj + 0x3F)) == 0xB {
        h.message(m, 0x3EE, 1);
    } else if group == 1 && kind == 1 && m.r32(obj + 0x3F) != 0 && m.r8(m.r32(obj + 0x3F)) == 0x1F {
        m.w32(INFO_TEXT, m.r32(obj + 0x3F) + 0x47);
        h.message(m, 0x3F0, 1);
    } else if group == 0x1B && kind == 1 {
        h.message(m, 0x3EC, 1);
    } else if group == 0x1B && kind == 2 {
        h.message(m, 0x3EF, 1);
    } else {
        h.message(m, 0x3EB, 1);
    }
    drain_input(m, h);
    m.w8(INFO_SHOWN, 0);
    if m.r16(b + 0x43) as i16 != -1 {
        h.message(m, 0x3F8, 1);
    }
    drain_input(m, h);
    m.w8(INFO_SHOWN, 0);
}
