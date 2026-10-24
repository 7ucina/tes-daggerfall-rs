//! equip.c: magic items, artifacts and books - the item kinds
//! itemgen::make_item hands off through its hooks.
//!
//! Magic item table (built at run time from MAGIC.DEF): [195D4C] records
//! of 3Eh bytes, [195D40] of them:
//!   00  name (20h)          20  byte 0 = ordinary magic item, else artifact
//!   21  byte category (magic items: 0 jewellery-ish, 1 weapon-ish, 2
//!       armour) / item group (artifacts)
//!   22  byte item kind (artifacts)
//!   23  ten (type, parameter) byte pairs; type FFh ends the list,
//!       parameter FFh = none (stored as FFFFh)
//!   37  word hit points     39  dword value (artifacts)
//!   3D  byte material
//!
//! Books: [195F22] records of 4 bytes at 18E044 (built at run time from
//! the books\bok*.txt files): +0 word book number, +2 word level needed.

use crate::clib;
use crate::cstring::strcpy_at;
use crate::disk;
use crate::heap::mc_site;
use crate::item;
use crate::itemgen::{self, ItemHooks, armour_picture, item_of_kind, random_item, weapon_material};
use crate::machine::Machine;
use crate::printf::sprintf_args;
use crate::random::{rand, range, srand};

pub const TABLE: u32 = 0x19_5D4C;
pub const COUNT: u32 = 0x19_5D40;
const RECORD: u32 = 0x3E;
const PLAYER: u32 = 0x19_5BE0;
const EQUIP_C: u32 = 0x17_58B8;
/// Group picks for magic items of category 0 (7 of them) and 1 (5).
const CATEGORY0: u32 = 0x18_65CA;
const CATEGORY1: u32 = 0x18_6634;
pub const BOOKS: u32 = 0x18_E044;
pub const BOOK_COUNT: u32 = 0x19_5F22;
const BOOK_FORMAT: u32 = 0x17_58F8;
const PATH: u32 = 0x19_03A4;
/// The buffer the book's first 0EAh bytes are read into ([195C44]).
const READ_BUFFER: u32 = 0x19_5C44;

/// Artifact pictures, from the code 6077F jumps to: (artifact index,
/// picture offset from D800h - D880h for a female player -, sets item
/// flag 4). Indices 10..45 have none.
const ARTIFACT_PICTURES: [(u32, u16, bool); 23] = [
    (0, 12, false), (1, 13, true), (2, 10, true), (3, 8, false), (4, 19, false), (5, 16, false),
    (6, 25, false), (7, 18, false), (8, 21, false), (9, 2, false), (46, 24, false), (47, 26, false),
    (48, 0, false), (49, 15, false), (50, 3, false), (51, 9, false), (52, 23, false),
    (53, 17, false), (54, 7, false), (55, 1, false), (56, 22, false), (57, 20, false),
    (58, 5, true),
];

fn record(m: &Machine, i: u32) -> u32 {
    m.r32(TABLE).wrapping_add(i.wrapping_mul(RECORD))
}

/// The `n`th (0-based) record whose artifact byte is (or is not) set; the
/// count of records when it runs out (reading past the table, as the
/// original does).
fn nth(m: &Machine, artifact: bool, n: u32) -> u32 {
    let mut n = n;
    let count = m.r32(COUNT) as i32;
    let mut i = 0i32;
    while i < count {
        if (m.r8(record(m, i as u32) + 0x20) != 0) == artifact {
            if n == 0 {
                break;
            }
            n = n.wrapping_sub(1);
        }
        i += 1;
    }
    i as u32
}

/// A random record of the kind: the dice over how many there are.
fn pick(m: &mut Machine, artifact: bool) -> Option<u32> {
    let count = m.r32(COUNT) as i32;
    let mut n = 0i32;
    for i in 0..count.max(0) as u32 {
        if (m.r8(record(m, i) + 0x20) != 0) == artifact {
            n += 1;
        }
    }
    range(m, 0, n - 1).map(|v| v as u32)
}

/// Copy the record's name and enchantment pairs into the item.
fn copy_name_and_pairs(m: &mut Machine, item: u32, rec: u32, line: u32) {
    strcpy_at(m, item, rec, 0x20, EQUIP_C, line);
    for j in 0..10 {
        let t = m.r8(rec + 0x23 + 2 * j);
        if t == 0xFF {
            break;
        }
        let p = m.r8(rec + 0x24 + 2 * j);
        m.w16(item + 0x43 + 4 * j, t as u16);
        m.w16(item + 0x45 + 4 * j, if p == 0xFF { 0xFFFF } else { p as u16 });
    }
}

/// 60430: magic item `which` (-1 for a random one) into `item`: an item of
/// a group its category picks (no arrows), named and enchanted from the
/// record, its value its enchantment points. None where the original
/// faults (no magic items to pick from, a zero span). A category above 2
/// leaves the group as its slot's stale stack word
/// (item::ItemHooks::group_stale; None there stops).
pub fn magic_item<H: ItemHooks + item::ItemHooks>(m: &mut Machine, h: &mut H, item: u32, which: u32) -> Option<()> {
    let which = if which == 0xFFFF_FFFF { pick(m, false)? } else { which };
    let i = nth(m, false, which);
    let rec = record(m, i);
    let mut group = match m.r8(rec + 0x21) {
        0 => {
            let k = range(m, 0, 6)? as u32;
            m.r8(CATEGORY0 + k) as u32
        }
        1 => {
            let k = range(m, 0, 4)? as u32;
            m.r8(CATEGORY1 + k) as u32
        }
        2 => 3,
        _ => h.group_stale(m)?,
    };
    if group == 0xC || group == 6 {
        group = if m.r16(m.r32(PLAYER) + 0x40) & 1 != 0 { 0xC } else { 6 };
    }
    loop {
        random_item(m, h, group & 0xFFFF, item)?;
        // a stale group can send the item's list (or a nested magic item,
        // whose result the hook drops) past memory: the original stops
        // at that fault, so inside a guard this does too
        if m.faulted() {
            return None;
        }
        if !(m.r16(item + 0x20) == 3 && m.r16(item + 0x22) == 0x12) {
            break;
        }
    }
    copy_name_and_pairs(m, item, rec, 0x40F);
    let hp = m.r16(rec + 0x37);
    m.w16(item + 0x2E, hp);
    m.w16(item + 0x2C, hp);
    let material = m.r8(rec + 0x3D);
    m.w8(item + 0x36, material);
    let group = m.r16(item + 0x20);
    if material == 0 && (group == 2 || group == 3) {
        weapon_material(m, item)?;
    }
    if group == 2 {
        m.w8(item + 0x37, 2);
        let kind = m.r16(item + 0x22) as u32;
        let a = armour_picture(m, 2, kind)?;
        if a != 0xFFFF_FFFF {
            let old = m.r16(item + 0x32) & 0xFF80;
            m.w16(item + 0x32, (a as u16).wrapping_add(old));
        }
    }
    let points = item::item_points(m, h, item);
    m.w32(item + 0x24, points);
    Some(())
}

/// 6077F: artifact `which` (-1 for a random one) into `item`: the item of
/// the record's group and kind, named and enchanted from it, with its
/// fixed value, flags 820h, the index asked for at +69h, and (artifacts
/// 0-9 and 46-58) its own picture.
pub fn artifact<H: ItemHooks>(m: &mut Machine, h: &mut H, item: u32, which: u32) -> Option<()> {
    let which = if which == 0xFFFF_FFFF { pick(m, true)? } else { which };
    let i = nth(m, true, which);
    let rec = record(m, i);
    let group = m.r8(rec + 0x21) as u32;
    let kind = m.r8(rec + 0x22) as u32;
    item_of_kind(m, h, group, kind, item)?;
    copy_name_and_pairs(m, item, rec, 0x446);
    let hp = m.r16(rec + 0x37);
    m.w16(item + 0x2E, hp);
    m.w16(item + 0x2C, hp);
    let value = m.r32(rec + 0x39);
    m.w32(item + 0x24, value);
    let material = m.r8(rec + 0x3D);
    m.w8(item + 0x36, material);
    if m.r16(item + 0x20) == 2 {
        m.w8(item + 0x37, 2);
    }
    m.w16(item + 0x2A, m.r16(item + 0x2A) | 0x820);
    m.w16(item + 0x69, which as u16);
    if i > 0x3A {
        return Some(());
    }
    if let Some(&(_, k, flag)) = ARTIFACT_PICTURES.iter().find(|p| p.0 == i) {
        let base: u16 = if m.r16(m.r32(PLAYER) + 0x40) & 1 != 0 { 0xD880 } else { 0xD800 };
        m.w16(item + 0x32, base.wrapping_add(k));
        if flag {
            m.w8(item + 0x2A, m.r8(item + 0x2A) | 4);
        }
    }
    Some(())
}

/// 5F955: a random book among those whose level is at most `level`
/// (counting from 1 when there are none; the dice is rand() % count).
pub fn pick_book(m: &mut Machine, level: u32) -> u32 {
    let count = m.r16(BOOK_COUNT) as i32;
    let fits = |m: &Machine, i: i32| m.r16(BOOKS + 2 + 4 * i as u32) as i32 <= level as i32;
    let mut n = (0..count).filter(|&i| fits(m, i)).count() as i32;
    if n == 0 {
        n = 1;
    }
    let mut left = crate::random::rem0(rand(m) as i32, n);
    let mut i = 0i32;
    while left >= 0 {
        if fits(m, i) {
            left -= 1;
        }
        i += 1;
    }
    (i - 1) as u32
}

/// 5F75B: a book for `level`: its number at +3Fh; its value 300..800 from
/// the dice seeded by the book file's first dword. The dice is then
/// "restored" from rand()'s output, not the old seed (kept). None where
/// the file can't be opened by name.
pub fn book(m: &mut Machine, item: u32, level: u32) -> Option<()> {
    let i = pick_book(m, level);
    let id = m.r16(BOOKS + 4 * i);
    m.w16(item + 0x3F, id);
    let buf = m.r32(READ_BUFFER);
    mc_site(m, EQUIP_C, 0x2A2);
    sprintf_args(m, PATH, BOOK_FORMAT, &[id as u32])?;
    let h = disk::open(m, PATH)?;
    clib::read(m, h, buf, 0xEA);
    clib::close(m, h);
    let saved = rand(m);
    let seed = m.r32(buf);
    srand(m, seed);
    let value = range(m, 300, 800)?;
    m.w32(item + 0x24, value as u32);
    srand(m, saved);
    Some(())
}

/// itemgen's hooks done for real: magic items, artifacts and books made
/// by the ports above, with `H` answering the spell-cost hook the
/// enchantment points need.
pub struct RealItems<H>(pub H);

impl<H: item::ItemHooks> item::ItemHooks for RealItems<H> {
    fn spell_cost(&mut self, m: &mut Machine, spell: u32, caster: u32) -> u32 {
        self.0.spell_cost(m, spell, caster)
    }
    fn group_stale(&mut self, m: &mut Machine) -> Option<u32> {
        self.0.group_stale(m)
    }
}

impl<H: item::ItemHooks> itemgen::ItemHooks for RealItems<H> {
    fn magic_item(&mut self, m: &mut Machine, item: u32, arg: u32) {
        let _ = magic_item(m, self, item, arg);
    }
    fn artifact(&mut self, m: &mut Machine, item: u32, arg: u32) {
        let _ = artifact(m, self, item, arg);
    }
    fn book(&mut self, m: &mut Machine, item: u32, kind: u32) {
        let _ = book(m, item, kind);
    }
}
