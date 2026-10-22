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

use crate::cstring::{memcpy_at, strlen};
use crate::machine::{MEM_TOP, Machine};
use crate::object::{create_child, delete_tree, find_item, new_id, post_order};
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
        if saving_throw(m, 2, immune_bit as u32, block, block + 0x230, modifier) == 100 {
            return false;
        }
    }
    m.r8(block + 0x81) != 1
}

/// 65937: `creature` may catch disease number `which`, or (when `list`
/// is not 0) one picked from the FFh-terminated list at `list`. `forced`
/// skips the saving throw. None where the original faults (an empty
/// list makes the dice divide by zero).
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
/// The four attributes lycanthropy raises.
const WERE_ATTRIBUTES: u32 = 0x18_6DE7;
/// The skills lycanthropy raises by 30 (and its cure lowers).
const WERE_SKILLS: [u32; 7] = [0x103, 0x109, 0xAF, 0xFD, 0x11B, 0x169, 0x151];
/// The skills vampirism's cure lowers by 30.
const VAMPIRE_SKILLS: [u32; 6] = [0xAF, 0x11B, 0xFD, 0x169, 0x109, 0x151];
const DISEASE_FILE: u32 = 0x17_5970;

pub trait TickHooks {
    /// 2E914: `obj` takes `amount` damage.
    fn damage(&mut self, m: &mut Machine, obj: u32, amount: u32);
    /// 7242F (rest.c): fatigue changes by `amount` (64 to a point).
    fn fatigue(&mut self, m: &mut Machine, amount: u32);
    /// 7CBA1: a message line.
    fn message(&mut self, m: &mut Machine, text: u32);
}

pub trait CurseHooks {
    /// 58E15(0, 0): redraw the player's picture.
    fn redraw(&mut self, m: &mut Machine);
    /// 66352: become a vampire (not ported).
    fn become_vampire(&mut self, m: &mut Machine);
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
pub fn daily_tick(m: &mut Machine, h: &mut impl TickHooks, rec: u32) -> u32 {
    let number = m.r8(rec) as u32;
    if number < 0x80 {
        return 1;
    }
    if m.r16(rec + 0x17) != 0 {
        m.w16(rec + 0x17, m.r16(rec + 0x17).wrapping_sub(1));
        return 1;
    }
    if m.r16(rec + 0x1D) == 0 {
        m.w16(rec + 0x1D, 1);
    }
    let points = |m: &Machine| m.r32(VICTIM) + 0x47 + 0x8D;
    match number - 0x80 {
        0 => {
            let d = roll(m, 2, 12);
            let v = m.r32(VICTIM);
            h.damage(m, v, d as u32);
        }
        1 => {
            let v = m.r32(VICTIM);
            h.damage(m, v, 2);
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
            h.damage(m, v, d as u32);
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
            h.damage(m, v, d as u32);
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
        return 1;
    }
    if m.r16(rec + 0x1D) as i16 != 2 {
        return 0;
    }
    m.w16(rec + 0x1B, 0xFE);
    m.w8(rec, 0);
    1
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

/// 679BB (67875 per object): the inventory's resistance to `element`:
/// on every item (kind 2) under the player, +10 per enchantment 0Eh and
/// -10 per 19h whose argument is the element or 5 (all), plus the
/// player's signed byte +224h. Kept in [195B84].
pub fn resistance(m: &mut Machine, element: u32) -> u32 {
    m.w8(0x19_0CE4, element as u8);
    m.w32(0x19_5B84, 0);
    let first = m.r32(m.r32(PLAYER_OBJECT) + 0x3F);
    post_order(m, first, &mut |m, o| {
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
    });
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
        h.become_vampire(m);
        Some(())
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
/// (kept). None where the original would use a saved class it never found.
pub fn cure_werebeast(m: &mut Machine, h: &mut impl CurseHooks) -> Option<()> {
    let p = m.r32(PLAYER);
    if m.r32(p + 0x1F3) != 0 && m.r16(p + 0x6C) != 0 {
        m.w32(p + 0x1F3, 0);
        m.w16(p + 0x6C, 0);
    }
    if !is_werebeast(m) {
        return Some(());
    }
    m.w8(p + 0x40, m.r8(p + 0x40) & 0xFB);
    let (mut saved, mut dis) = (None, None);
    let mut o = m.r32(m.r32(PLAYER_OBJECT) + 0x3F);
    while o != 0 {
        if m.r8(o) == 0x1C {
            saved = Some(o);
        }
        if m.r8(o) == 0xB && matches!(m.r8(o + 0x47), 0x65 | 0x66) {
            dis = Some(o);
        }
        o = m.r32(o + 0x37);
    }
    let dis = dis?;
    restore_attributes(m, dis + 0x47);
    let p = m.r32(PLAYER);
    for s in WERE_SKILLS {
        m.w16(p + s, m.r16(p + s).wrapping_sub(0x1E));
    }
    let saved = saved?;
    let class = m.r32(CLASS);
    memcpy_at(m, class, saved + 0x47, 0x4A, DISEASE_FILE, 0x36A, 4);
    delete_tree(m, saved)?;
    delete_tree(m, dis)?;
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
/// stay - kept). None where the original would use objects it never
/// found.
pub fn cure_vampire(m: &mut Machine, h: &mut impl CurseHooks) -> Option<()> {
    let p = m.r32(PLAYER);
    if m.r32(p + 0x1F3) != 0 && m.r16(p + 0x6C) == 0 {
        m.w32(p + 0x1F3, 0);
        m.w16(p + 0x6C, 0);
    }
    if m.r8(p + 0x43) != 8 {
        return Some(());
    }
    m.w8(p + 0x40, m.r8(p + 0x40) & 0xFB);
    let (mut saved, mut dis, mut rec) = (None, None, None);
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
    memcpy_at(m, class, saved + 0x47, 0x4A, DISEASE_FILE, 0x24E, 4);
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
