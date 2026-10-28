//! disease.c: catching diseases.
//!
//! A disease is a child object (object.rs; kind 0Bh, flags word +15h = 8003h) of the
//! creature, whose block (+47h) holds a copy of the disease's 2Fh-byte
//! record from the table at 186A64:
//!   +00 byte  disease number
//!   +17 word  incubation days (rolled when the disease is a special one;
//!             the daily tick counts it down before the disease acts)
//!   +1B word  days to run, rolled between itself and +1D (which then
//!             becomes the days passed: 0) unless it is 0FFh. The table
//!             marks the indefinite diseases with -1 instead, so they
//!             roll range(-1, -1) = -1 and stay indefinite anyway.
//! Creature block fields used: +81 level (level 1 never catches anything);
//! +230 the resistance bytes for the saving throw.

use crate::cstring::{memcpy_at, strcpy_at, strlen};
use crate::quests::PICKED;
use crate::machine::{MEM_TOP, Machine};
use crate::inventory::{EquipHooks, InvHooks, wear};
use crate::itemgen::{NoItemHooks, item_of_kind};
use crate::object::{create_child, delete_one, delete_tree, find_item, new_id, post_order};
use crate::politics::region_faction;
use crate::random::range;
use crate::spell::saving_throw;

pub const PLAYER: u32 = 0x19_5BE0;
/// The player's class record: byte +1 bit 40h immune to disease, bit 4h
/// immune to the special diseases.
pub const CLASS: u32 = 0x19_5BEC;
const DISEASES: u32 = 0x18_6A64;
const SPECIAL: u32 = 0x18_6D83;
/// Saving-throw modifiers against disease and against the special ones.
const DISEASE_SAVE: u32 = 0x18_DDD4;
const SPECIAL_SAVE: u32 = 0x18_DDE0;

/// Not immune, the saving throw failed (unless `forced`), not level 1.
fn catches(m: &mut Machine, creature: u32, immune_bit: u8, forced: u32, modifier: u32) -> bool {
    let block = creature + 0x47;
    if block == m.r32(PLAYER) && m.r8(m.r32(CLASS) + 1) & immune_bit != 0 {
        return false;
    }
    if forced == 0 {
        let modifier = m.r32(modifier);
        // the throw answers the share that lands (100 the save failed, 0
        // resisted): taking 100 as the escape inverts it - resistance
        // catches more, critical weakness never; fixed, only a failed save
        // catches
        let lands = saving_throw(m, 2, immune_bit as u32, block, block + 0x230, modifier);
        let escapes = if m.fix(&crate::fixes::DISEASE_SAVE_INVERTED) { lands != 100 } else { lands == 100 };
        if escapes {
            return false;
        }
    }
    m.r8(block + 0x81) != 1
}

/// 65937: `creature` may catch disease number `which`, or (when `list`
/// is not 0) one picked from the FFh-terminated list at `list`. `forced`
/// skips the saving throw. An empty list makes the dice divide by zero:
/// the divide-error handler picks index 0, the list's FFh terminator.
pub fn catch_disease(
    m: &mut Machine,
    creature: u32,
    list: u32,
    which: u32,
    forced: u32,
) -> Option<()> {
    if !catches(m, creature, 0x40, forced, DISEASE_SAVE) {
        return Some(());
    }
    let obj = create_child(m, creature, 0, 0x2F)?;
    m.w8(obj, 0xB);
    m.w16(obj + 0x15, 0x8003);
    let rec = obj + 0x47;
    let mut which = which;
    if list != 0 {
        let mut n = 0u32;
        loop {
            let b = m.r8(list.wrapping_add(n));
            n += 1;
            if b == 0xFF {
                break;
            }
        }
        let pick = range(m, 0, n as i32 - 2)?;
        which = m.r8(list.wrapping_add(pick as u32)) as u32;
    }
    memcpy_at(m, rec, DISEASES.wrapping_add(which.wrapping_mul(0x2F)), 0x2F, 0x17_5970, 0x53, 4);
    let days = m.r16(rec + 0x1B) as i16 as i32;
    if days != 0xFF {
        let to = m.r16(rec + 0x1D) as i16 as i32;
        let d = range(m, days, to)?;
        m.w16(rec + 0x1B, d as u16);
    }
    m.w16(rec + 0x1D, 0);
    Some(())
}

/// The special disease `kind`'s ranges: days to run and severity, words
/// in the table at 186D83 (kinds from 80h).
fn special_ranges(m: &Machine, kind: u32) -> [(i32, i32); 2] {
    let at = |k: u32| m.r16(SPECIAL.wrapping_add(kind.wrapping_mul(8).wrapping_sub(0x400)).wrapping_add(k)) as i16 as i32;
    [(at(4), at(6)), (at(0), at(2))]
}

/// 65A8C: `creature` may catch the special disease `kind` (lycanthropy,
/// vampirism: kinds from 80h); `forced` skips the saving throw.
pub fn catch_special(m: &mut Machine, creature: u32, kind: u32, forced: u32) -> Option<()> {
    if !catches(m, creature, 4, forced, SPECIAL_SAVE) {
        return Some(());
    }
    let obj = create_child(m, creature, 0, 0x2F)?;
    m.w8(obj, 0xB);
    m.w16(obj + 0x15, 0x8003);
    let rec = obj + 0x47;
    m.w8(rec, kind as u8);
    let [days, severity] = special_ranges(m, kind);
    let d = range(m, days.0, days.1)?;
    m.w16(rec + 0x1B, d as u16);
    m.w16(rec + 0x1D, 0);
    let s = range(m, severity.0, severity.1)?;
    m.w16(rec + 0x17, s as u16);
    Some(())
}

// --- Progression (65C38..6770E) -----------------------------------------
//
// A disease record as the daily tick uses it:
//   +00 byte  disease number: 80h..8Bh the common diseases (below 80h it
//             is no disease to tick; 64h vampirism, 65h/66h lycanthropy)
//   +01 word  x8: per attribute, set once the disease has drained it
//   +17 word  incubation days left
//   +1B word  days to run (counting down; FEh once run out after draining)
//   +1D word  0 new, 1 running, 2 has drained something
//   +1F word  x8: per attribute, what the disease took (negative = gave;
//             the lycanthropies record their boosts here)
// The player's block ([195BE0]): attributes +20..+2E (STR INT WIL AGI END
// PER SPD LUC), maxima +30..+3E; +40 flags; +43 state (8 = vampire); +60
// when the curse took hold; +6C pending lycanthropy kind + 1 (0 =
// vampirism); +1F2 the state before the curse; +1F3 when a pending curse
// takes hold; +224 a signed resistance bonus.

/// The player object; its block is [PLAYER].
pub const PLAYER_OBJECT: u32 = 0x19_5AA0;
/// The object whose health and spell points (block +8Dh/+8Fh) the
/// diseases hit.
pub const VICTIM: u32 = 0x19_5AA8;
const CLOCK: u32 = 0x19_5BF4;
/// The spellbook: 59h-byte records, +2F in use, +49 the spell's id.
const SPELLBOOK: u32 = 0x19_5B04;
/// "disease.c", for the memory checker.
const DISEASE_C: u32 = 0x17_5970;
/// The four attributes lycanthropy raises.
const WERE_ATTRIBUTES: u32 = 0x18_6DE7;
/// The skills lycanthropy raises by 30 (and its cure lowers).
const WERE_SKILLS: [u32; 7] = [0x103, 0x109, 0xAF, 0xFD, 0x11B, 0x169, 0x151];
/// The skills vampirism's cure lowers by 30.
const VAMPIRE_SKILLS: [u32; 6] = [0xAF, 0x11B, 0xFD, 0x169, 0x109, 0x151];
const DISEASE_FILE: u32 = 0x17_5970;

/// The daily tick's callees; damage (2E914) runs ported, through
/// DamageHooks, whose `message` (7CBA1) the tick's messages use too.
pub trait TickHooks: crate::damage::DamageHooks {
    /// 7242F (rest.c): fatigue changes by `amount` (64 to a point).
    fn fatigue(&mut self, m: &mut Machine, amount: u32);
}

/// TimeHooks: time passing's callees (becoming a vampire runs time.rs's
/// 4AB2F for real).
pub trait CurseHooks: crate::time::TimeHooks {
    /// 58E15(0, 0): redraw the player's picture.
    fn redraw(&mut self, m: &mut Machine);
    /// 3F09F: a message from the text table.
    fn message(&mut self, m: &mut Machine, id: u32, flag: u32);
    /// 1E34D(area, 0, index): read the region's dungeon `index` (kind 0,
    /// by rank) into the work area `area` - area.rs's dungeon_of_kind by
    /// default, through `CurseEnter`.
    fn load_location(&mut self, m: &mut Machine, area: u32, index: u32) -> Option<()>
    where
        Self: Sized,
    {
        crate::area::dungeon_of_kind(m, &mut CurseEnter(self), area, 0, index)
    }
    /// 876AD(region, 3, word, 0): put the player at the location -
    /// enter.rs's relocate by default, through `CurseEnter`.
    fn place(&mut self, m: &mut Machine, region: u32, kind: u32, word: u32, zero: u32) -> Option<()>
    where
        Self: Sized,
    {
        crate::enter::relocate(m, &mut CurseEnter(self), region, kind, word, zero)
    }
    /// 9A0A0(obj, 9, 0): marker 0 of kind 9 under the world object
    /// (objcode.rs's nth by default), or 0.
    fn place_flag(&mut self, m: &mut Machine, obj: u32, n: u32, zero: u32) -> u32 {
        crate::objcode::nth(m, obj, n, zero)
    }
    /// 9A6D0(obj, 9) (XnGine, not ported): by address through
    /// TimeHooks::call.
    fn clear_place_flag(&mut self, m: &mut Machine, obj: u32, n: u32) {
        self.call(m, 0x9_A6D0, &[obj, n]);
    }
    /// 86397(area): let go of the work area (area.rs's free by default).
    fn free_location(&mut self, m: &mut Machine, area: u32) {
        crate::area::free(m, area);
    }
    /// 1EC32 inside the burial's 876AD: a town's blocks (the port's
    /// townblock.rs by default; generators that stub it answer by address).
    fn burial_town_blocks(&mut self, m: &mut Machine) -> Option<()>
    where
        Self: Sized,
    {
        crate::arrive::town_blocks(m, &mut CurseEnter(self))
    }
    /// 35D6D inside the burial's 876AD: one dungeon block (the port's
    /// dungeonblock.rs by default).
    fn burial_dungeon_block(&mut self, m: &mut Machine, rec: u32) -> Option<()>
    where
        Self: Sized,
    {
        crate::arrive::dungeon_block(m, &mut CurseEnter(self), rec)
    }
    /// What taking the equipment off and putting it back on (94E25,
    /// 94F31: inventory::equipment_off/on, ported) reaches that is not
    /// ported: the sound 69938(id, at, volume), the quest messages
    /// 3EDF4/7DE23 of the equipped event, and 96F95(item), an item worn
    /// out by its held spell's cost. 3F09F goes to `message`, the held
    /// spell's start to `start_spell`.
    fn equip_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
    /// 5AFD5(spell) as 96CCF calls it when an item with a cast-when-held
    /// spell goes back on: the ported start, effect::start_held, for a
    /// caller holding the effect hooks. The default sends it by address
    /// through `equip_call` (Some). None where the start faults.
    fn start_spell(&mut self, m: &mut Machine, spell: u32) -> Option<()> {
        self.equip_call(m, 0x5_AFD5, &[spell]);
        Some(())
    }
    /// The cures 67309/6691F fill three locals only when their walk finds
    /// the object - the disease's record, the saved class, the disease
    /// (67309: [ebp-1Ch], [ebp-28h], [ebp-2Ch]; 6691F: [ebp-18h],
    /// [ebp-24h], [ebp-28h]) - and otherwise use the stale stack words
    /// there, which the port doesn't keep. These are those words at the
    /// cure's entry (generators capture them there); asked once per cure
    /// call. None, the default: a missing object stops the cure.
    fn cure_stale(&mut self, _m: &mut Machine) -> Option<[u32; 3]> {
        None
    }
}

/// The equipment's routines' callees, from the curse hooks; the effects
/// ended (8A4E4), objects made (8DCE3) and deleted (8DA4D) for real, a
/// held spell started through `CurseHooks::start_spell`. A fault inside
/// one of those sets `faulted`.
struct Equipping<'a, H> {
    h: &'a mut H,
    faulted: bool,
}

impl<H: CurseHooks> InvHooks for Equipping<'_, H> {
    fn break_item(&mut self, m: &mut Machine, item: u32) -> Option<()> {
        // a held spell's cost wearing its item out (96CCF)
        self.h.equip_call(m, 0x9_6F95, &[item]);
        Some(())
    }
    fn message(&mut self, m: &mut Machine, id: u32, flag: u32) {
        self.h.message(m, id, flag);
    }
    fn quest_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.h.equip_call(m, addr, args)
    }
    fn remove_effect(&mut self, m: &mut Machine, effect: u32) {
        if crate::effect::end_effect(m, effect).is_none() {
            self.faulted = true;
        }
    }
    fn start_spell(&mut self, m: &mut Machine, obj: u32) {
        if self.h.start_spell(m, obj).is_none() {
            self.faulted = true;
        }
    }
}

impl<H: CurseHooks> EquipHooks for Equipping<'_, H> {
    fn sound(&mut self, m: &mut Machine, id: u32, at: u32, volume: u32) {
        self.h.equip_call(m, 0x6_9938, &[id, at, volume]);
    }
}

/// 94E25 with the curse hooks; None where it faults.
fn equipment_off(m: &mut Machine, h: &mut impl CurseHooks) -> Option<()> {
    let mut e = Equipping { h, faulted: false };
    m.guard(|m| crate::inventory::equipment_off(m, &mut e))?;
    if e.faulted { None } else { Some(()) }
}

/// 94F31 with the curse hooks; None where it faults.
fn equipment_on(m: &mut Machine, h: &mut impl CurseHooks) -> Option<()> {
    let mut e = Equipping { h, faulted: false };
    m.guard(|m| crate::inventory::equipment_on(m, &mut e))??;
    if e.faulted { None } else { Some(()) }
}

/// Attribute `i` loses `amount` to the record. An attribute below 1 is
/// set back to 1, but the record's correction is worked out after that
/// and so is always 0: the record keeps the whole amount (kept).
fn drain(m: &mut Machine, rec: u32, i: u32, amount: i32) {
    let p = m.r32(PLAYER);
    m.w16(rec + 1 + 2 * i, 1);
    m.w16(rec + 0x1F + 2 * i, m.r16(rec + 0x1F + 2 * i).wrapping_add(amount as u16));
    let a = p + 0x20 + 2 * i;
    m.w16(a, m.r16(a).wrapping_sub(amount as u16));
    if (m.r16(a) as i16) < 1 {
        m.w16(a, 1);
        let fix = 1u16.wrapping_sub(m.r16(a));
        m.w16(rec + 0x1F + 2 * i, m.r16(rec + 0x1F + 2 * i).wrapping_sub(fix));
    }
}

/// Attribute `i` gains `amount` (recorded as a negative take).
fn gain(m: &mut Machine, rec: u32, i: u32, amount: i32) {
    let p = m.r32(PLAYER);
    m.w16(rec + 1 + 2 * i, 1);
    m.w16(rec + 0x1F + 2 * i, m.r16(rec + 0x1F + 2 * i).wrapping_sub(amount as u16));
    let a = p + 0x20 + 2 * i;
    m.w16(a, m.r16(a).wrapping_add(amount as u16));
}

fn roll(m: &mut Machine, lo: i32, hi: i32) -> i32 {
    range(m, lo, hi).unwrap()
}

/// 65C38: a day of the disease in the record at `rec`. Returns 1 while it
/// goes on (or is no disease to tick), 0 once its days ran out without it
/// having drained anything; one that drained becomes number 0 with FEh
/// days instead.
pub fn daily_tick(m: &mut Machine, h: &mut impl TickHooks, rec: u32) -> Option<u32> {
    let number = m.r8(rec) as u32;
    if number < 0x80 {
        return Some(1);
    }
    if m.r16(rec + 0x17) != 0 {
        m.w16(rec + 0x17, m.r16(rec + 0x17).wrapping_sub(1));
        return Some(1);
    }
    if m.r16(rec + 0x1D) == 0 {
        m.w16(rec + 0x1D, 1);
    }
    let points = |m: &Machine| m.r32(VICTIM) + 0x47 + 0x8D;
    match number - 0x80 {
        0 => {
            let d = roll(m, 2, 12);
            let v = m.r32(VICTIM);
            crate::damage::apply_damage(m, h, v, d, 0)?;
        }
        1 => {
            let v = m.r32(VICTIM);
            crate::damage::apply_damage(m, h, v, 2, 0)?;
            let p = m.r32(PLAYER);
            m.w16(rec + 9, 1);
            m.w16(rec + 0x27, m.r16(rec + 0x27).wrapping_add(1));
            m.w16(p + 0x28, m.r16(p + 0x28).wrapping_sub(1));
            if (m.r16(p + 0x28) as i16) < 1 {
                m.w16(p + 0x28, 1);
                m.w16(rec + 0x27, m.r16(rec + 0x27).wrapping_sub(1));
            }
            m.w16(rec + 0x1D, 2);
        }
        2 => {
            let d = roll(m, 1, 10);
            let v = m.r32(VICTIM);
            crate::damage::apply_damage(m, h, v, d, 0)?;
        }
        3 => {
            let d = roll(m, 5, 10);
            drain(m, rec, 0, d);
            let d = roll(m, 1, 5);
            drain(m, rec, 3, d);
            let d = roll(m, 1, 5);
            drain(m, rec, 6, d);
            m.w16(rec + 0x1D, 2);
        }
        4 => {
            let d = roll(m, 10, 100);
            h.fatigue(m, d.wrapping_neg() as u32);
        }
        5 => {
            let d = roll(m, 1, 30);
            let v = m.r32(VICTIM);
            crate::damage::apply_damage(m, h, v, d, 0)?;
        }
        6 => {
            let d = roll(m, 1, 5);
            drain(m, rec, 2, d);
            let a = points(m);
            let d = roll(m, 5, 15);
            m.w16(a, m.r16(a).wrapping_sub(d as u16));
            if (m.r16(a) as i16) < 0 {
                m.w16(a, 0);
            }
            m.w16(rec + 0x1D, 2);
        }
        7 => {
            let d = roll(m, 5, 20);
            drain(m, rec, 2, d);
            let d = roll(m, 10, 20);
            drain(m, rec, 5, d);
            m.w16(rec + 0x1D, 2);
        }
        8 => {
            let d = roll(m, 10, 100);
            h.fatigue(m, d.wrapping_neg() as u32);
            let d = roll(m, 4, 10);
            gain(m, rec, 7, d);
            m.w16(rec + 0x1D, 2);
        }
        9 => {
            let d = roll(m, 10, 30);
            drain(m, rec, 1, d);
            let d = roll(m, 5, 20);
            gain(m, rec, 0, d);
            m.w16(rec + 0x1D, 2);
        }
        10 => {
            let d = roll(m, 5, 10);
            h.fatigue(m, (d << 6) as u32);
            let d = roll(m, 1, 4);
            drain(m, rec, 2, d);
            m.w16(rec + 0x1D, 2);
        }
        11 => {
            let a = points(m);
            let d = roll(m, 5, 10);
            m.w16(a, m.r16(a).wrapping_add(d as u16));
            if (m.r16(a) as i16) > (m.r16(a + 2) as i16) {
                m.w16(a, m.r16(a + 2));
            }
            let d = roll(m, 1, 5);
            drain(m, rec, 4, d);
            m.w16(rec + 0x1D, 2);
        }
        _ => {}
    }
    m.w8(0x19_6290, m.r8(0x19_6290) | 1);
    let text = m.r32(0x18_5083);
    h.message(m, text);
    if m.r16(rec + 0x1B) != 0 {
        m.w16(rec + 0x1B, m.r16(rec + 0x1B).wrapping_sub(1));
        return Some(1);
    }
    if m.r16(rec + 0x1D) as i16 != 2 {
        return Some(0);
    }
    m.w16(rec + 0x1B, 0xFE);
    m.w8(rec, 0);
    Some(1)
}

/// 67270: the player carries a lycanthropy (a kind-0Bh child whose record
/// is 65h or 66h).
pub fn is_werebeast(m: &Machine) -> bool {
    let mut o = m.r32(m.r32(PLAYER_OBJECT) + 0x3F);
    while o != 0 {
        if m.r8(o) == 0xB && matches!(m.r8(o + 0x47), 0x65 | 0x66) {
            return true;
        }
        o = m.r32(o + 0x37);
    }
    false
}

/// 67875: an item's (kind 2) part of the resistance to the element in
/// [190CE4] (see `resistance`), added into [195B84].
fn item_resistance(m: &mut Machine, o: u32) -> u32 {
    if m.r8(o) != 2 || m.r16(o + 0x8A) as i16 == -1 {
        return 0;
    }
    let want = m.r8(0x19_0CE4) as i8 as i16;
    for i in 0..10u32 {
        let at = o + 0x8A + 4 * i;
        let (ty, arg) = (m.r16(at) as i16, m.r16(at + 2) as i16);
        if ty == -1 {
            break;
        }
        let t = m.r32(0x19_5B84);
        if ty == 0xE && (arg == 5 || arg == want) {
            m.w32(0x19_5B84, t.wrapping_add(10));
        } else if ty == 0x19 && (arg == 5 || arg == want) {
            m.w32(0x19_5B84, t.wrapping_sub(10));
        }
    }
    0
}

/// 679BB (67875 per object): the inventory's resistance to `element`:
/// on every item (kind 2) under the player, +10 per enchantment 0Eh and
/// -10 per 19h whose argument is the element or 5 (all), plus the
/// player's signed byte +224h. Kept in [195B84].
pub fn resistance(m: &mut Machine, element: u32) -> u32 {
    m.w8(0x19_0CE4, element as u8);
    m.w32(0x19_5B84, 0);
    let first = m.r32(m.r32(PLAYER_OBJECT) + 0x3F);
    post_order(m, first, &mut item_resistance);
    let bonus = m.r8(m.r32(PLAYER) + 0x224) as i8 as i32 as u32;
    let t = m.r32(0x19_5B84).wrapping_add(bonus);
    m.w32(0x19_5B84, t);
    t
}

/// 676A4: a pending curse takes hold once the clock passes its time:
/// lycanthropy of the pending kind, or (kind 0) vampirism.
pub fn curse_takes_hold(m: &mut Machine, h: &mut impl CurseHooks) -> Option<()> {
    let p = m.r32(PLAYER);
    let due = m.r32(p + 0x1F3);
    if due == 0 || m.r32(CLOCK) <= due {
        return Some(());
    }
    m.w32(p + 0x1F3, 0);
    let kind = m.r16(p + 0x6C);
    if kind != 0 {
        become_werebeast(m, (kind as i16 as i32 - 1) as u32)
    } else {
        become_vampire(m, h)
    }
}

/// The spellbook entry of spell `id`, searched without bound as the
/// original does; None past the address space.
fn spellbook_entry(m: &Machine, id: u8) -> Option<u32> {
    let book = m.r32(SPELLBOOK);
    let mut i = 0u32;
    loop {
        let e = book.wrapping_add(i.wrapping_mul(0x59));
        if e as u64 + 0x59 > MEM_TOP as u64 {
            return None;
        }
        if m.r8(e + 0x2F) != 0 && m.r8(e + 0x49) == id {
            return Some(e);
        }
        i += 1;
    }
}

/// 66D3C: the player becomes a werebeast of `kind` (0 wolf, 1 boar),
/// unless level 1, one already, or in a state above 7: a lycanthropy
/// record (65h + kind) and a copy of the class (a kind-1Ch object) under
/// the player; four attributes +40 with their maxima capped at 100 (the
/// boost recorded as negative drain); the class immune to disease; the
/// spellbook's spell 5Ch copied under the saved class; seven skills +30.
pub fn become_werebeast(m: &mut Machine, kind: u32) -> Option<()> {
    let p = m.r32(PLAYER);
    if m.r8(p + 0x81) == 1 || is_werebeast(m) || m.r8(p + 0x43) > 7 {
        return Some(());
    }
    m.w32(p + 0x1F3, 0);
    m.w16(p + 0x6C, 0);
    m.w8(p + 0x40, m.r8(p + 0x40) | 0x14);
    let owner = m.r32(PLAYER_OBJECT);
    let dis = create_child(m, owner, 0, 0x2F)?;
    m.w8(dis, 0xB);
    m.w16(dis + 0x15, 0x8003);
    let owner = m.r32(PLAYER_OBJECT);
    let saved = create_child(m, owner, 0, 0x4A)?;
    m.w8(saved, 0x1C);
    m.w16(saved + 0x15, 3);
    let rec = dis + 0x47;
    m.w8(rec, (kind as u8).wrapping_add(0x65));
    let class = m.r32(CLASS);
    memcpy_at(m, saved + 0x47, class, 0x4A, DISEASE_FILE, 0x2B9, 4);
    for i in 0..4 {
        let a = m.r8(WERE_ATTRIBUTES + i) as u32;
        let p = m.r32(PLAYER);
        m.w16(rec + 0x1F + 2 * a, 0x28);
        m.w16(p + 0x20 + 2 * a, m.r16(p + 0x20 + 2 * a).wrapping_add(0x28));
        m.w16(p + 0x30 + 2 * a, m.r16(p + 0x30 + 2 * a).wrapping_add(0x28));
        let over = m.r16(p + 0x30 + 2 * a) as i16 as i32 - 100;
        if over > 0 {
            let o = over as u16;
            m.w16(p + 0x30 + 2 * a, m.r16(p + 0x30 + 2 * a).wrapping_sub(o));
            m.w16(p + 0x20 + 2 * a, m.r16(p + 0x20 + 2 * a).wrapping_sub(o));
            m.w16(rec + 0x1F + 2 * a, m.r16(rec + 0x1F + 2 * a).wrapping_sub(o));
        }
    }
    let class = m.r32(CLASS);
    m.w8(class + 1, m.r8(class + 1) | 0x40);
    let spell = create_child(m, saved, 0, 0x59)?;
    m.w8(spell, 9);
    m.w16(spell + 0x15, 3);
    let id = new_id(m, m.r32(saved + 0x1F) >> 16);
    m.w32(spell + 0x1F, id);
    let entry = spellbook_entry(m, 0x5C)?;
    memcpy_at(m, spell + 0x47, entry, 0x59, DISEASE_FILE, 0x2D5, 4);
    m.w16(spell + 0x47 + 0xC, 0);
    m.w16(spell + 0x47 + 0xA, 0);
    m.w16(spell + 0x47 + 8, 0);
    let p = m.r32(PLAYER);
    for s in WERE_SKILLS {
        m.w16(p + s, m.r16(p + s).wrapping_add(0x1E));
    }
    m.w8(p + 0x1F2, m.r8(p + 0x43));
    m.w32(p + 0x60, m.r32(CLOCK));
    Some(())
}

/// Give the attributes and their maxima back what the record took.
fn restore_attributes(m: &mut Machine, rec: u32) {
    let p = m.r32(PLAYER);
    for i in 0..8 {
        let d = m.r16(rec + 0x1F + 2 * i);
        m.w16(p + 0x20 + 2 * i, m.r16(p + 0x20 + 2 * i).wrapping_sub(d));
        m.w16(p + 0x30 + 2 * i, m.r16(p + 0x30 + 2 * i).wrapping_sub(d));
    }
}

/// 67309: cure lycanthropy. A pending lycanthropy is cancelled; then, for
/// a werebeast: attributes and skills restored, the class copied back from
/// its saved object, the saved class and the lycanthropy deleted, the
/// state restored, the spells with id 5Ch under the item 1Bh/0 deleted -
/// though the werebeast spell lived under the saved class, already gone
/// (kept). A saved class or disease never found is the local's stale stack
/// word (CurseHooks::cure_stale; None there stops).
pub fn cure_werebeast(m: &mut Machine, h: &mut impl CurseHooks) -> Option<()> {
    let stale = h.cure_stale(m);
    let p = m.r32(PLAYER);
    if m.r32(p + 0x1F3) != 0 && m.r16(p + 0x6C) != 0 {
        m.w32(p + 0x1F3, 0);
        m.w16(p + 0x6C, 0);
    }
    if !is_werebeast(m) {
        return Some(());
    }
    m.w8(p + 0x40, m.r8(p + 0x40) & 0xFB);
    let [mut rec, mut saved, mut dis] = stale.map_or([None; 3], |s| s.map(Some));
    let mut o = m.r32(m.r32(PLAYER_OBJECT) + 0x3F);
    while o != 0 {
        if m.r8(o) == 0x1C {
            saved = Some(o);
        }
        if m.r8(o) == 0xB && matches!(m.r8(o + 0x47), 0x65 | 0x66) {
            dis = Some(o);
            rec = Some(o + 0x47);
        }
        o = m.r32(o + 0x37);
    }
    restore_attributes(m, rec?);
    let p = m.r32(PLAYER);
    for s in WERE_SKILLS {
        m.w16(p + s, m.r16(p + s).wrapping_sub(0x1E));
    }
    let saved = saved?;
    let class = m.r32(CLASS);
    memcpy_at(m, class, saved.wrapping_add(0x47), 0x4A, DISEASE_FILE, 0x36A, 4);
    delete_tree(m, saved)?;
    delete_tree(m, dis?)?;
    let p = m.r32(PLAYER);
    m.w8(p + 0x43, m.r8(p + 0x1F2));
    let first = m.r32(m.r32(PLAYER_OBJECT) + 0x3F);
    let book = find_item(m, first, 0x1B, 0);
    if book == 0 {
        return Some(());
    }
    let mut o = m.r32(book + 0x3F);
    while o != 0 {
        let next = m.r32(o + 0x37);
        if m.r8(o + 0x90) == 0x5C {
            delete_tree(m, o)?;
        }
        o = next;
    }
    m.w8(0x19_40D8, m.r8(0x19_40D8) | 8);
    h.redraw(m);
    let p = m.r32(PLAYER);
    m.w16(p + 0x7E, m.r16(p + 0x5C));
    Some(())
}

/// 6691F: cure vampirism. A pending vampirism is cancelled; then, for a
/// vampire (state 8): attributes restored from the last disease record
/// met among the player's children - whichever disease that is (kept) -,
/// six skills -30, the class copied back, objects of kinds 0Ah and 1Dh
/// swapped everywhere under the player (6630B), the state restored, and,
/// only if the item 1Bh/0 exists, its spells marked '$' after their name
/// deleted along with the saved class and the vampirism (without it both
/// stay - kept). Objects never found are the locals' stale stack words
/// (CurseHooks::cure_stale; None there stops).
pub fn cure_vampire(m: &mut Machine, h: &mut impl CurseHooks) -> Option<()> {
    let stale = h.cure_stale(m);
    let p = m.r32(PLAYER);
    if m.r32(p + 0x1F3) != 0 && m.r16(p + 0x6C) == 0 {
        m.w32(p + 0x1F3, 0);
        m.w16(p + 0x6C, 0);
    }
    if m.r8(p + 0x43) != 8 {
        return Some(());
    }
    m.w8(p + 0x40, m.r8(p + 0x40) & 0xFB);
    let [mut rec, mut saved, mut dis] = stale.map_or([None; 3], |s| s.map(Some));
    let mut o = m.r32(m.r32(PLAYER_OBJECT) + 0x3F);
    while o != 0 {
        if m.r8(o) == 0x1C {
            saved = Some(o);
        }
        if m.r8(o) == 0xB {
            rec = Some(o + 0x47);
            if m.r8(o + 0x47) == 0x64 {
                dis = Some(o);
            }
        }
        o = m.r32(o + 0x37);
    }
    restore_attributes(m, rec?);
    let p = m.r32(PLAYER);
    for s in VAMPIRE_SKILLS {
        m.w16(p + s, m.r16(p + s).wrapping_sub(0x1E));
    }
    let saved = saved?;
    let class = m.r32(CLASS);
    memcpy_at(m, class, saved.wrapping_add(0x47), 0x4A, DISEASE_FILE, 0x24E, 4);
    let first = m.r32(m.r32(PLAYER_OBJECT) + 0x3F);
    post_order(m, first, &mut |m, o| {
        match m.r8(o) {
            0xA => m.w8(o, 0x1D),
            0x1D => m.w8(o, 0xA),
            _ => {}
        }
        0
    });
    let p = m.r32(PLAYER);
    m.w8(p + 0x43, m.r8(p + 0x1F2));
    m.w8(p + 0x42, 0);
    let first = m.r32(m.r32(PLAYER_OBJECT) + 0x3F);
    let book = find_item(m, first, 0x1B, 0);
    if book == 0 {
        return Some(());
    }
    let mut o = m.r32(book + 0x3F);
    while o != 0 {
        let next = m.r32(o + 0x37);
        let len = strlen(m, o + 0x76);
        if m.r8(o + 0x77 + len) == b'$' {
            delete_tree(m, o)?;
        }
        o = next;
    }
    delete_tree(m, saved)?;
    delete_tree(m, dis?)?;
    let p = m.r32(PLAYER);
    m.w16(p + 0x7E, m.r16(p + 0x5C));
    m.w8(0x19_40D8, m.r8(0x19_40D8) | 8);
    h.redraw(m);
    Some(())
}

/// 6630B: an object of kind 0Ah becomes 1Dh and one of 1Dh becomes 0Ah.
fn swap_kind(m: &mut Machine, o: u32) -> u32 {
    match m.r8(o) {
        0xA => m.w8(o, 0x1D),
        0x1D => m.w8(o, 0xA),
        _ => {}
    }
    0
}

/// Objects of kinds 0Ah and 1Dh swap kinds under `first` (6630B on a
/// post-order walk).
fn swap_kinds(m: &mut Machine, first: u32) {
    post_order(m, first, &mut swap_kind);
}

/// 8AF3E: cure `block`'s ordinary diseases (records below 64h among the
/// children of `obj`): each gives its eight attributes back, capped at
/// their maxima (signed), and is deleted. The player's pending curse is
/// cleared whoever is cured; for the player the equipment's effects come
/// off around it.
pub fn cure_diseases(m: &mut Machine, h: &mut impl CurseHooks, obj: u32, block: u32) -> Option<()> {
    let player = block == m.r32(PLAYER);
    if player {
        equipment_off(m, h)?;
    }
    let mut o = m.r32(obj + 0x3F);
    while o != 0 {
        if m.r8(o) == 0xB && m.r8(o + 0x47) < 0x64 {
            let rec = o + 0x47;
            for i in 0..8 {
                let a = block + 0x20 + 2 * i;
                m.w16(a, m.r16(a).wrapping_add(m.r16(rec + 0x1F + 2 * i)));
                if (m.r16(a) as i16) > (m.r16(a + 0x10) as i16) {
                    m.w16(a, m.r16(a + 0x10));
                }
            }
            o = delete_one(m, o)?;
        } else {
            o = m.r32(o + 0x37);
        }
    }
    let p = m.r32(PLAYER);
    m.w32(p + 0x1F3, 0);
    m.w16(p + 0x6C, 0);
    if player {
        equipment_on(m, h)?;
    }
    Some(())
}

/// 66853: a copy of the spellbook's spell `id` as a new spell object (kind
/// 9) under `obj`, marked '$' one byte past its name's end (what the
/// vampire cure looks for). The spellbook is searched without bound;
/// None past the address space. A name running to its record's end puts
/// the mark past the object's block onto the pool's next header, which
/// the original then trips over later; not modelled (game names are
/// short).
pub fn add_spell(m: &mut Machine, obj: u32, id: u32) -> Option<()> {
    let spell = create_child(m, obj, 0, 0x59)?;
    m.w8(spell, 9);
    m.w16(spell + 0x15, 3);
    let nid = new_id(m, m.r32(obj + 0x1F) >> 16);
    m.w32(spell + 0x1F, nid);
    let rec = spell + 0x47;
    let book = m.r32(SPELLBOOK);
    let mut i = 0u32;
    let entry = loop {
        let e = book.wrapping_add(i.wrapping_mul(0x59));
        if e as u64 + 0x59 > MEM_TOP as u64 {
            return None;
        }
        if m.r8(e + 0x2F) != 0 && m.r8(e + 0x49) as u32 == id {
            break e;
        }
        i += 1;
    };
    memcpy_at(m, rec, entry, 0x59, DISEASE_FILE, 0x21C, 4);
    let len = strlen(m, rec + 0x2F);
    m.w8(rec + 0x30 + len, b'$');
    Some(())
}

/// The vampire's spells, FFh-terminated.
const VAMPIRE_SPELLS: u32 = 0x18_6DE3;
/// Locations of the region the new vampire may wake in.
const LOCATIONS: u32 = 0x19_6A30;
const REGION: u32 = 0x19_6268;
const WORLD_OBJECT: u32 = 0x19_5AC4;

/// Attribute `i` +20 in the vampirism record `rec` and on the player,
/// value and maximum, the excess over 100 of attribute `cap_of`'s maximum
/// taken back from all three.
fn vampire_raise(m: &mut Machine, rec: u32, i: u32, cap_of: u32) {
    let p = m.r32(PLAYER);
    m.w16(rec + 0x1F + 2 * i, m.r16(rec + 0x1F + 2 * i).wrapping_add(0x14));
    m.w16(p + 0x20 + 2 * i, m.r16(p + 0x20 + 2 * i).wrapping_add(0x14));
    m.w16(p + 0x30 + 2 * i, m.r16(p + 0x30 + 2 * i).wrapping_add(0x14));
    let over = m.r16(p + 0x30 + 2 * cap_of) as i16 as i32 - 100;
    if over > 0 {
        let o = over as u16;
        m.w16(p + 0x30 + 2 * i, m.r16(p + 0x30 + 2 * i).wrapping_sub(o));
        m.w16(p + 0x20 + 2 * i, m.r16(p + 0x20 + 2 * i).wrapping_sub(o));
        m.w16(rec + 0x1F + 2 * i, m.r16(rec + 0x1F + 2 * i).wrapping_sub(o));
    }
}

/// The work area 66352 reads the burial's location into: a stack local
/// there ([ebp-58h], 34h bytes); the port's, in the disk scratch, which
/// no test compares.
pub const BURIAL_AREA: u32 = crate::disk::SCRATCH + 0x6900;

/// 663CC..6643F, the burial in becoming a vampire: with locations in the
/// region, a random one (rand() mod [196A30]) - the region's dungeon of
/// that rank, read into `area` (1E34D) - and the player put there
/// (876AD(region, 3, its word +1Bh of +0Ch, 0)); the world's kind-9
/// marker 0 (9A0A0), if any, cleared (9A6D0); the area let go (86397).
/// None where one of them faults or ends the game.
pub fn burial(m: &mut Machine, h: &mut impl CurseHooks, area: u32) -> Option<()> {
    let count = m.r32(LOCATIONS);
    if count == 0 {
        return Some(());
    }
    let r = crate::random::rand(m) as i32;
    let index = crate::random::rem0(r, count as i32) as u32;
    h.load_location(m, area, index)?;
    let word = m.r16(m.r32(area + 0xC).wrapping_add(0x1B)) as u32;
    if m.stopped() {
        return None;
    }
    let region = m.r8(REGION) as u32;
    h.place(m, region, 3, word, 0)?;
    let world = m.r32(WORLD_OBJECT);
    if h.place_flag(m, world, 9, 0) != 0 {
        let world = m.r32(WORLD_OBJECT);
        h.clear_place_flag(m, world, 9);
    }
    h.free_location(m, area);
    if m.stopped() { None } else { Some(()) }
}

/// 66352: the player becomes a vampire, unless in a state above 7 or a
/// werebeast. The pending curse clears, a message shows and 7620h
/// minutes (about 21 days) pass; the player wakes at a random location of
/// the region if it has any. The region's vampire clan is its faction of
/// type 7 (99h without one). Then: a vampirism record (64h) and a copy of
/// the class under the player; seven attributes (not 1) +20 with their
/// maxima capped at 100 (the boost recorded as negative drain); six
/// skills +30; the class immune to disease and more (+1 |= 41h, +4 |=
/// 30h); the ordinary diseases cured (8AF3E); kinds 0Ah/1Dh swapped under
/// the player; state 8; the spellbook item (made if missing) gets the
/// vampire spells and the clan's own. Clan 9Dh's +20 to attribute 1 is
/// capped by the maximum of the attribute the spell loop's counter left
/// (3: the three vampire spells) - kept.
pub fn become_vampire(m: &mut Machine, h: &mut impl CurseHooks) -> Option<()> {
    let p = m.r32(PLAYER);
    if m.r8(p + 0x43) > 7 || is_werebeast(m) {
        return Some(());
    }
    m.w32(p + 0x1F3, 0);
    m.w16(p + 0x6C, 0);
    h.message(m, 0x191, 1);
    let saved_flag = m.r8(0x19_6294);
    m.w8(0x19_6294, 1);
    crate::time::pass_minutes(m, h, 0x7620)?;
    m.w8(0x19_6294, saved_flag);
    burial(m, h, BURIAL_AREA)?;
    let region = m.r8(REGION) as u32;
    // the ruling family's vampire clan (+23h), 99h without one
    let faction = region_faction(m, region, 7)?;
    let clan = if faction != 0 { m.r16(faction + 0x23) as u32 } else { 0x99 };
    m.w8(0x19_40D8, m.r8(0x19_40D8) | 8);
    let p = m.r32(PLAYER);
    m.w8(p + 0x40, m.r8(p + 0x40) | 0x14);
    let owner = m.r32(PLAYER_OBJECT);
    let dis = create_child(m, owner, 0, 0x2F)?;
    m.w8(dis, 0xB);
    m.w16(dis + 0x15, 0x8003);
    let owner = m.r32(PLAYER_OBJECT);
    let saved = create_child(m, owner, 0, 0x4A)?;
    m.w8(saved, 0x1C);
    m.w16(saved + 0x15, 3);
    let rec = dis + 0x47;
    m.w8(rec, 0x64);
    let class = m.r32(CLASS);
    memcpy_at(m, saved + 0x47, class, 0x4A, DISEASE_FILE, 0x197, 4);
    for i in 0..8 {
        if i != 1 {
            // the record's drain is set to 20 here, not added to
            m.w16(rec + 0x1F + 2 * i, 0);
            vampire_raise(m, rec, i, i);
        }
    }
    let p = m.r32(PLAYER);
    for s in VAMPIRE_SKILLS {
        m.w16(p + s, m.r16(p + s).wrapping_add(0x1E));
    }
    let class = m.r32(CLASS);
    m.w8(class + 1, m.r8(class + 1) | 0x41);
    m.w8(class + 4, m.r8(class + 4) | 0x30);
    let (obj, block) = (m.r32(PLAYER_OBJECT), m.r32(PLAYER));
    cure_diseases(m, h, obj, block)?;
    let first = m.r32(m.r32(PLAYER_OBJECT) + 0x3F);
    swap_kinds(m, first);
    let p = m.r32(PLAYER);
    m.w8(p + 0x1F2, m.r8(p + 0x43));
    m.w8(p + 0x43, 8);
    m.w8(p + 0x42, 2);
    let first = m.r32(m.r32(PLAYER_OBJECT) + 0x3F);
    let mut book = find_item(m, first, 0x1B, 0);
    if book == 0 {
        let world = m.r32(WORLD_OBJECT);
        book = create_child(m, world, 0, 0x6B)?;
        m.w8(book, 2);
        m.w8(book + 0x15, m.r8(book + 0x15) | 1);
        item_of_kind(m, &mut NoItemHooks, 0x1B, 0, book + 0x47)?;
        crate::inventory::give_item(m, book);
    }
    let mut n = 0u32;
    loop {
        let id = m.r8(VAMPIRE_SPELLS + n);
        if id == 0xFF {
            break;
        }
        n += 1;
        add_spell(m, book, id as u32)?;
    }
    let extra: &[u32] = match clan.wrapping_sub(0x96) {
        0 => &[0x55],
        1 => &[0x14, 0x21],
        2 => &[0x40],
        3 => &[0x17, 6],
        4 => &[0xA],
        5 => &[0x32],
        6 => &[0x11],
        8 => &[0xB, 0xC, 0xD],
        _ => &[],
    };
    for &id in extra {
        add_spell(m, book, id)?;
    }
    if clan.wrapping_sub(0x96) == 7 {
        vampire_raise(m, rec, 1, n);
    }
    let p = m.r32(PLAYER);
    m.w8(p + 0x21D, clan as u8);
    h.redraw(m);
    Some(())
}

/// 66B7A: take the vampire's and the werebeast's skill bonuses (their
/// +30s) off, after the equipment's effects (94E25). None where taking
/// the equipment off faults.
pub fn skill_bonuses_off(m: &mut Machine, h: &mut impl CurseHooks) -> Option<()> {
    equipment_off(m, h)?;
    skill_bonuses(m, 0x1Eu16.wrapping_neg());
    Some(())
}

/// 66C5B: put them back, after the equipment's effects (94F31). None
/// where putting the equipment back faults.
pub fn skill_bonuses_on(m: &mut Machine, h: &mut impl CurseHooks) -> Option<()> {
    equipment_on(m, h)?;
    skill_bonuses(m, 0x1E);
    Some(())
}

fn skill_bonuses(m: &mut Machine, d: u16) {
    let p = m.r32(PLAYER);
    if m.r8(p + 0x43) == 8 {
        for s in VAMPIRE_SKILLS {
            m.w16(p + s, m.r16(p + s).wrapping_add(d));
        }
    }
    if is_werebeast(m) {
        let p = m.r32(PLAYER);
        for s in WERE_SKILLS {
            m.w16(p + s, m.r16(p + s).wrapping_add(d));
        }
    }
}

/// The first of the 27 equipment slots whose item's first enchantment is
/// 1Ah with argument `arg` (only the first pair is looked at - kept).
fn worn_with(m: &Machine, arg: u32) -> Option<u32> {
    let p = m.r32(PLAYER);
    (0..0x1B).map(|i| m.r32(p + 0x16F + 4 * i)).find(|&item| {
        if item == 0 {
            return false;
        }
        let ty = m.r16(item + 0x47 + 0x43) as i16 as i32;
        ty != -1 && ty == 0x1A && m.r16(item + 0x47 + 0x45) as i16 as i32 == arg as i32
    })
}

/// 67C04: is an item with enchantment 1Ah(`arg`) equipped (1/0)?
pub fn wears_enchantment(m: &Machine, arg: u32) -> u32 {
    worn_with(m, arg).is_some() as u32
}

/// 67CA4: the first such item wears by `amount` (60270).
pub fn wear_enchanted(m: &mut Machine, h: &mut impl InvHooks, arg: u32, amount: u32) {
    if let Some(item) = worn_with(m, arg) {
        wear(m, h, item, amount);
    }
}

/// 67A47: 4Bh where condition `kind` holds, else 0. 0-3: the month's
/// byte at 18320A + month is `kind`; 4: one of the two day counters
/// (195F24 the day mod 22, 195F25 the day mod 16) is 0; 5: one is 8 or
/// 18h (the second never is); 6: one is 10h (likewise); 7-10: a
/// creature whose career's group (184FD7) is kind-7, among the [195B14]
/// listed at 190504, is within 400h of the player (`distance`, XnGine's
/// C7FD9).
pub fn condition(m: &mut Machine, kind: u32, distance: &mut impl FnMut(&mut Machine, u32, u32, u32, u32) -> i32) -> u32 {
    let a = m.r8(0x19_5F24) as u32;
    let b = m.r8(0x19_5F25) as u32;
    let hit = match kind {
        0..=3 => m.r8(0x18_320A_u32.wrapping_add(m.r32(0x19_5B38))) as u32 == kind,
        4 => a == 0 || b == 0,
        5 => a == 8 || b == 8 || a == 0x18 || b == 0x18,
        6 => a == 0x10 || b == 0x10,
        7..=10 => {
            let group = kind - 7;
            let mut found = false;
            let mut i: i32 = 0;
            while i < m.r32(0x19_5B14) as i32 {
                let o = m.r32(0x19_0504_u32.wrapping_add(4 * i as u32));
                let pl = m.r32(PLAYER_OBJECT);
                let (px, pz, ox, oz) = (m.r32(pl + 7), m.r32(pl + 0xF), m.r32(o + 7), m.r32(o + 0xF));
                if distance(m, px, pz, ox, oz) < 0x400
                    && m.r8(0x18_4FD7_u32.wrapping_add(m.r8(o + 0x47 + 0x43) as u32)) as u32 == group
                {
                    found = true;
                    break;
                }
                i += 1;
            }
            found
        }
        _ => false,
    };
    if hit { 0x4B } else { 0 }
}

/// 65BBA: set up the special disease `kind` in the record at `rec`.
pub fn init_special(m: &mut Machine, rec: u32, kind: u32) -> Option<()> {
    m.w8(rec, kind as u8);
    let [days, severity] = special_ranges(m, kind);
    let d = range(m, days.0, days.1)?;
    m.w16(rec + 0x1B, d as u16);
    let s = range(m, severity.0, severity.1)?;
    m.w16(rec + 0x17, s as u16);
    Some(())
}

// --- The moon and the hunt (67027..6770E) ------------------------------

/// The werebeast's and vampire's schedule reaches these callees.
pub trait ScheduleHooks {
    /// 7CBA1: the text at `text` in the message line.
    fn message(&mut self, m: &mut Machine, text: u32);
    /// 3EC2A(text, flag): a message box.
    fn notice(&mut self, m: &mut Machine, text: u32, flag: u32);
    /// 58E15(0, 0): the paper doll redrawn.
    fn paper_doll(&mut self, m: &mut Machine);
    /// 728D2: the hands' pictures for the weapons at player +1C3h/+1BBh.
    fn hands(&mut self, m: &mut Machine);
    /// 4C274(a, b, c, d, level): a quest file rolled into [1961F5]
    /// (quests::pick); 0 when none fits, None where it faults.
    fn pick_quest(&mut self, m: &mut Machine, letters: [u8; 4], level: u8) -> Option<u32> {
        crate::quests::pick(m, letters, level)
    }
}

/// The lycanthropy record (block +47h of a kind-0Bh child of the player
/// whose record is 65h or 66h), as 67027 searches for it; 0 if none.
fn lycanthropy(m: &Machine) -> u32 {
    let mut o = m.r32(m.r32(PLAYER_OBJECT) + 0x3F);
    while o != 0 && !m.faulted() {
        if m.r8(o) == 0xB && matches!(m.r8(o + 0x47), 0x65 | 0x66) {
            return o + 0x47;
        }
        o = m.r32(o + 0x37);
    }
    0
}

/// 67027: the werebeast changes shape (`forced` 0: cast by the player,
/// refused - "Can only be cast once per day" - within 4B0h minutes of
/// the last change while in human form, unless an item of enchantment
/// 1Ah(3) is worn). The time is noted and, with a lycanthropy, a human
/// (state below 8) becomes the beast (state 9 wolf, 10 boar): the five
/// words at +91h..+99h lose 100, +42h = 2 and the weapons at +1BBh/+1C3h
/// leave the hands; a beast becomes human again (the state from +1F2h,
/// the words gain 100, +42h = 0). Either way +7Ch takes +7Eh.
pub fn shapechange(m: &mut Machine, h: &mut impl ScheduleHooks, forced: u32) -> Option<()> {
    m.guard(|m| {
        let p = m.r32(PLAYER);
        if forced == 0
            && m.r8(p + 0x43) < 8
            && m.r32(CLOCK).wrapping_sub(m.r32(p + 0x201)) < 0x4B0
            && wears_enchantment(m, 3) == 0
        {
            if m.faulted() {
                return None;
            }
            h.notice(m, 0x17_597A, 1);
            return Some(());
        }
        m.w8(0x19_40D8, m.r8(0x19_40D8) | 8);
        m.w32(p + 0x201, m.r32(CLOCK));
        let rec = lycanthropy(m);
        if m.faulted() {
            return None;
        }
        if rec == 0 {
            return Some(());
        }
        let human = m.r8(p + 0x43) < 8;
        let (state, delta, form) = if human {
            (if m.r8(rec) == 0x65 { 9 } else { 10 }, 100u16.wrapping_neg(), 2)
        } else {
            (m.r8(p + 0x1F2), 100, 0)
        };
        m.w8(p + 0x43, state);
        for i in 0..5 {
            let at = p + 0x91 + 2 * i;
            m.w16(at, m.r16(at).wrapping_add(delta));
        }
        m.w8(p + 0x42, form);
        m.w16(p + 0x7C, m.r16(p + 0x7E));
        m.w8(0x19_40D8, m.r8(0x19_40D8) | 8);
        if m.faulted() {
            return None;
        }
        h.paper_doll(m);
        if human {
            m.w32(p + 0x1BB, 0);
            m.w32(p + 0x1C3, 0);
        }
        h.hands(m);
        Some(())
    })
    .flatten()
}

/// 67550: the werebeast's night (each time time passes). With a
/// lycanthropy and no item of enchantment 1Ah(3) worn: past 4EC0h
/// minutes since the last kill (+60h) the beast's limit +7Eh shrinks
/// with the time unfed - +7Eh * ((t - 4EC0h) * 256 / 4EC0h) / 256, at
/// least 4, and just 4 beyond twice that time ("You feel the need to
/// hunt" when it changes), +7Ch cut to it; and a human (state at most 8)
/// on the day of the full moon (the day count mod 32 is 0, or is 4 days
/// on) dreams of the moon and changes shape (67027(1)).
pub fn moon(m: &mut Machine, h: &mut impl ScheduleHooks) -> Option<()> {
    let clock = m.r32(CLOCK);
    let day = (clock / 0x5A0) & 0x1F;
    let later = (clock.wrapping_add(0x1680) / 0x5A0) & 0x1F;
    if !m.guard(|m| is_werebeast(m))? || m.guard(|m| wears_enchantment(m, 3))? != 0 {
        return Some(());
    }
    let dream = m
        .guard(|m| {
            let p = m.r32(PLAYER);
            let unfed = m.r32(CLOCK).wrapping_sub(m.r32(p + 0x60));
            if unfed > 0x4EC0 {
                let t = unfed.wrapping_sub(0x4EC0) as i32;
                let limit = if t > 0x4EC0 {
                    4
                } else {
                    let x = (m.r16(p + 0x7E) as i16 as i32).wrapping_mul(t.wrapping_shl(8) / 0x4EC0);
                    (x / 256).max(4)
                };
                if m.r16(p + 0x7E) as i16 as i32 != limit {
                    if m.faulted() {
                        return None;
                    }
                    h.message(m, 0x17_599B);
                }
                m.w16(p + 0x7E, limit as u16);
                if (m.r16(p + 0x7C) as i16 as i32) > limit {
                    m.w16(p + 0x7C, limit as u16);
                }
            }
            Some(m.r8(p + 0x43) <= 8 && (day == 0 || later == 0))
        })
        .flatten()?;
    if dream {
        h.message(m, 0x17_59C5);
        shapechange(m, h, 1)?;
    }
    Some(())
}

/// 6770E: the curse-cure quests. A vampire (state 8): with `month` set
/// (every 1D880h minutes), range(10, 100) < 30 names the cure
/// "$CUREVAM.QBN" in [1961F5]; with it clear (every 0D5C0h minutes) a
/// quest of the vampire's own is picked up to the player's level: P0B
/// (when +1F8h is set) on range(1, 100) < 50, else P0A on another such
/// roll, a file found then setting +1F8h. A werebeast with `month` set
/// gets "$CUREWER.QBN" on range(1, 100) < 30.
pub fn cure_quests(m: &mut Machine, h: &mut impl ScheduleHooks, month: u32) -> Option<()> {
    m.guard(|m| {
        let p = m.r32(PLAYER);
        let level = m.r8(p + 0x81);
        if m.r8(p + 0x43) == 8 {
            if month != 0 && range(m, 10, 100)? < 0x1E {
                strcpy_at(m, PICKED, 0x17_59EB, 0xD, DISEASE_C, 0x3B8);
            } else if month == 0 && m.r8(p + 0x1F8) != 0 && range(m, 1, 100)? < 0x32 {
                h.pick_quest(m, [0x50, 0, 0x30, 0x42], level)?;
            } else if month == 0 && range(m, 1, 100)? < 0x32 {
                h.pick_quest(m, [0x50, 0, 0x30, 0x41], level)?;
                if m.r8(PICKED) != 0 {
                    m.w8(p + 0x1F8, 1);
                }
            }
        } else if is_werebeast(m) && !m.faulted() && month != 0 && range(m, 1, 100)? < 0x1E {
            strcpy_at(m, PICKED, 0x17_59F8, 0xD, DISEASE_C, 0x3CB);
        }
        Some(())
    })
    .flatten()
}

/// 67A1D (a walk's callback, the condition in EDX): [1A3AA4] gains 67A47's
/// value for condition `kind`.
pub fn add_condition(m: &mut Machine, kind: u32, distance: &mut impl FnMut(&mut Machine, u32, u32, u32, u32) -> i32) {
    let v = condition(m, kind, distance);
    m.w32(0x1A_3AA4, m.r32(0x1A_3AA4).wrapping_add(v));
}

/// The arrival code's hooks for a `CurseHooks` (the burial's 1E34D and
/// 876AD): its unported callees by address through TimeHooks::call, the
/// fatal box as 50069, the discovery bits 1DC12 (ported, map.rs) and the
/// new region's load 1DF7F by address; leaving the region (86314) runs
/// ported; the block builders through `burial_town_blocks` /
/// `burial_dungeon_block` (the ports by default).
pub struct CurseEnter<'a, H: CurseHooks>(pub &'a mut H);

impl<H: CurseHooks> crate::archive::ArchiveHooks for CurseEnter<'_, H> {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.0.call(m, 0x5_0069, &[msg]);
    }
}

impl<H: CurseHooks> crate::map::RegionHooks for CurseEnter<'_, H> {
    fn leave_area(&mut self, m: &mut Machine) {
        crate::enter::leave_region(m, self);
    }
    fn load_region(&mut self, m: &mut Machine, region: u32) {
        self.0.call(m, 0x1_DF7F, &[region]);
    }
}

impl<H: CurseHooks> crate::map::MapHooks for CurseEnter<'_, H> {
    fn save_bits(&mut self, m: &mut Machine, region: u32) {
        crate::map::save_bits(m, self, region);
    }
    fn location_id(&mut self, m: &mut Machine, x: u32, z: u32) -> u32 {
        self.0.call(m, 0xC_2D81, &[x, z])
    }
}

impl<H: CurseHooks> crate::enter::EnterHooks for CurseEnter<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.call(m, addr, args)
    }
    fn town_blocks(&mut self, m: &mut Machine) -> Option<()> {
        self.0.burial_town_blocks(m)
    }
    fn dungeon_block(&mut self, m: &mut Machine, rec: u32) -> Option<()> {
        self.0.burial_dungeon_block(m, rec)
    }
}
