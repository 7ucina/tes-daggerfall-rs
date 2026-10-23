//! equip.c: making an item from the template table, and random items of a
//! group.
//!
//! Template table at 17D22A: 288 records of 30h bytes (index 0..11Fh):
//!   00  name (copied as a string)    18  dword weight (quarter units?)
//!   1C  word hit points              1E  dword: a word for the item's +28,
//!                                         or (flag 2B bit 0) a byte to 19626E
//!   22  dword base value             26  word enchantment points
//!   28  byte rarity (to 19626D)      29  byte variants
//!   2A  byte (to item +42, 195F28)   2B  byte flags (to item +2A)
//!   2C  word picture                 2E  word picture (7F00 = special)
//! Per-group template lists: pointers at 185F88 (group 0..1Ch; 4, 5, 0Bh
//! have none), word template indices ended by -1.
//!
//! Item record (the routines fill a caller's buffer):
//!   00  name           20  word group      22  word kind
//!   24  dword value    28  word            2A  word flags
//!   2C  word hit points  2E  word max hit points
//!   30  byte 0         31  byte (scroll/ingredient roll)
//!   32  word picture   34  word picture
//!   36  byte material  37  byte armour class (0 leather, 1 chain, 2 plate)
//!   38  byte colour/dye  39  dword weight  3D  word enchantment points
//!   3F  word (paintings: a rand; books: id)
//!   41  byte variants  42  byte          43  ten (type, param) word pairs
//!
//! Globals: [195BE0] player record (+40 bit 0 female, +43 race, +81 level,
//! +1F2 race for clothing); 1789FA location kind (2 = dungeon) with
//! [195A9C]+19 the dungeon's level; 1962AB forced material + 1 (used once).

use crate::cstring::{memset_at, strcpy_at};
use crate::machine::Machine;
use crate::random::{rand, range};

pub const TEMPLATES: u32 = 0x17_D22A;
pub const GROUP_LISTS: u32 = 0x18_5F88;
const PLAYER: u32 = 0x19_5BE0;
const DUNGEON: u32 = 0x19_5A9C;
const LOCATION: u32 = 0x17_89FA;
const FORCED_MATERIAL: u32 = 0x19_62AB;
/// "equip.c", the file the checked strcpy/memset record.
const EQUIP_C: u32 = 0x17_58B8;

/// Item kinds made elsewhere.
pub trait ItemHooks {
    /// 60430: a magic item (group 4); `arg` -1 for random.
    fn magic_item(&mut self, m: &mut Machine, item: u32, arg: u32);
    /// 6077F: an artifact (group 5).
    fn artifact(&mut self, m: &mut Machine, item: u32, arg: u32);
    /// 5F75B: a book's id and value (group 7; reads the book's file).
    fn book(&mut self, m: &mut Machine, item: u32, kind: u32);
}

/// The item hooks of a caller whose group never reaches them (the
/// spellbook and letters of credit are group 1Bh).
pub struct NoItemHooks;

impl ItemHooks for NoItemHooks {
    fn magic_item(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!("group 1Bh makes no magic item")
    }
    fn artifact(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!("group 1Bh makes no artifact")
    }
    fn book(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!("group 1Bh makes no book")
    }
}

fn w16(m: &mut Machine, a: u32, v: u32) {
    m.w16(a, v as u16);
}

/// 5DE74: make `item` from template `index` as group/kind (16-bit, signed
/// in the comparisons). None where the original faults (a zero span for
/// the dice) or meets a template past the table (index >= 120h): it then
/// calls the fatal error box 50069, which ends the game (exit 10) unless
/// it is already reporting an error ([1962AA] set) - unreachable in play.
/// A kind past a group's list (item_of_kind) reads the list's FFFFh end
/// as the template, so it ends there too.
pub fn make_item(m: &mut Machine, h: &mut impl ItemHooks, index: u32, group: u32, kind: u32, item: u32) -> Option<()> {
    let mut index = index;
    let mut group = group as i16 as i32;
    let mut kind = kind;
    let player = m.r32(PLAYER);
    if group == 0xD {
        kind = 0;
        index = 0x11C;
    }
    let female = m.r16(player + 0x40) & 1 != 0;
    if group == 6 && female {
        group = 0xC;
    }
    if group == 0xC && !female {
        group = 6;
    }
    if group == 4 {
        h.magic_item(m, item, 0xFFFF_FFFF);
        return Some(());
    }
    let k = |kind: u32| kind as i16 as i32;
    if group == 9 && (k(kind) < 2 || k(kind) == 4) {
        kind = 2;
    }
    if group == 0xA && k(kind) == 0xB {
        kind = 0xA;
    }
    if group == 7 {
        m.w8(0x19_0CF2, m.r8(0x19_0CF2).wrapping_add(1));
        index = 0x115;
        if k(kind) > 3 {
            kind = range(m, 0, 3)? as u32;
        }
    }
    let index = index & 0xFFFF;
    if index >= 0x120 {
        // the message (puts, sprintf into 1911E4) is not modelled; the box
        // ends the game, and with [1962AA] set the read past the table
        // that follows is left unported too
        m.fatal_box(|_| {});
        return None;
    }
    let t = TEMPLATES + index * 0x30;
    if m.r16(t + 0x2E) == 0x7F00 {
        m.w16(item + 0x22, 0);
    }
    strcpy_at(m, item, t, 0x20, EQUIP_C, 0x44);
    w16(m, item + 0x20, group as u32);
    w16(m, item + 0x22, kind);
    m.w32(item + 0x24, m.r32(t + 0x22));
    if m.r32(t + 0x1E) != 0 && m.r8(t + 0x2B) & 1 != 0 {
        m.w8(0x19_626E, m.r8(t + 0x1E));
        m.w16(item + 0x28, 0);
    } else {
        m.w8(0x19_626E, 0);
        m.w16(item + 0x28, m.r16(t + 0x1E));
    }
    m.w16(item + 0x2A, m.r8(t + 0x2B) as u16);
    m.w16(item + 0x2E, m.r16(t + 0x1C));
    m.w16(item + 0x2C, m.r16(item + 0x2E));
    m.w8(item + 0x30, 0);
    let (p2c, p2e) = (m.r16(t + 0x2C), m.r16(t + 0x2E));
    if p2e != 0 && p2c == 0 {
        m.w16(item + 0x34, p2e);
    }
    if p2c != 0 && p2e == 0 {
        m.w16(item + 0x32, p2c);
    }
    if p2e != 0 {
        m.w16(item + 0x32, p2e);
    }
    if p2c != 0 {
        m.w16(item + 0x34, p2c);
    }
    if m.r16(item + 0x32) & 0xFF80 == 0x7A80 && m.r16(player + 0x40) & 1 == 0 {
        let v = (m.r16(item + 0x32) & 0x7F) | 0x7C80;
        m.w16(item + 0x32, v);
    }
    m.w8(item + 0x37, 0);
    m.w8(item + 0x36, 0);
    if group == 1 && (k(kind) == 4 || k(kind) == 5) {
        if rand(m) & 3 != 0 {
            let base = if k(kind) == 4 { 0x18 } else { 0x1A };
            let c = (rand(m) & 1) as u8 + base;
            m.w8(item + 0x38, c);
        }
    } else {
        m.w8(item + 0x38, 0x12);
    }
    m.w32(item + 0x39, m.r32(t + 0x18));
    m.w16(item + 0x3D, m.r16(t + 0x26));
    m.w8(item + 0x41, m.r8(t + 0x29));
    m.w8(item + 0x42, m.r8(t + 0x2A));
    memset_at(m, item + 0x43, 0xFFFF_FFFF, 0x28, EQUIP_C, 0x76, 0x28);
    m.w8(0x19_626D, m.r8(t + 0x28));
    m.w16(0x19_5F28, m.r8(t + 0x2A) as u16);
    if group == 0x1B && k(kind) == 4 {
        let r = rand(m) as i32;
        m.w8(item + 0x31, (r % 0x14) as u8);
    }
    if group == 6 || group == 0xC || group == 2 {
        clothing_variant(m, item)?;
        let race = m.r8(player + 0x43) as u32;
        race_picture(m, item, race);
    }
    if group == 3 {
        weapon_material(m, item)?;
    }
    if group == 2 {
        armour_material(m, item)?;
        let kind = m.r16(item + 0x22);
        if kind != 5 && kind < 7 && m.r8(item + 0x36) == 2 {
            weapon_material(m, item)?;
        }
    }
    if group == 3 && k(kind) == 0x12 {
        let r = range(m, 1, 0x14)?;
        m.w8(item + 0x31, r as u8);
        m.w16(item + 0x2C, 0);
    }
    if group == 7 {
        h.book(m, item, k(kind) as u32);
    }
    if group == 0xD {
        let r = rand(m);
        m.w16(item + 0x3F, r as u16);
    }
    Some(())
}

/// 5E5D7: the race's picture row (races past 7 take the player's +1F2).
pub fn race_picture(m: &mut Machine, item: u32, race: u32) {
    let race = if (race as i32) > 7 { m.r8(m.r32(PLAYER) + 0x1F2) as u32 } else { race };
    let add = (m.r8(0x18_6589u32.wrapping_add(race)) as u32) << 7;
    let v = m.r16(item + 0x32).wrapping_add(add as u16);
    m.w16(item + 0x32, v);
}

/// 5E636: a random variant; clothing rolls its dye and bumps the picture
/// for the kinds 9/10 (women's) or 13/14 (men's).
pub fn clothing_variant(m: &mut Machine, item: u32) -> Option<()> {
    let variants = m.r8(item + 0x41) as i32;
    let special = match m.r16(item + 0x20) {
        2 => {
            let r = range(m, 0, variants - 1)?;
            let v = m.r16(item + 0x32).wrapping_add(r as u16);
            m.w16(item + 0x32, v);
            return Some(());
        }
        6 => 0xD,
        0xC => 9,
        _ => 0,
    };
    if variants >= 2 {
        let r = range(m, 0, variants - 1)?;
        let v = m.r16(item + 0x32).wrapping_add(r as u16);
        m.w16(item + 0x32, v);
    }
    dye(m, item)?;
    let kind = m.r16(item + 0x22) as u32;
    if kind == special || kind == special + 1 {
        let v = m.r16(item + 0x32).wrapping_add(1);
        m.w16(item + 0x32, v);
    }
    Some(())
}

/// 5ED19: three times in four a dye 1..10; some clothes from short lists.
pub fn dye(m: &mut Machine, item: u32) -> Option<()> {
    if range(m, 0, 100)? < 0x19 {
        return Some(());
    }
    let c = range(m, 1, 10)?;
    m.w8(item + 0x38, c as u8);
    let (group, kind) = (m.r16(item + 0x20), m.r16(item + 0x22));
    if group == 6 {
        if kind == 10 || kind == 11 {
            let r = rand(m) & 3;
            let c = m.r8(0x18_659B + r);
            m.w8(item + 0x38, c);
        } else if kind == 4 {
            let r = rand(m) & 3;
            let c = m.r8(0x18_659F + r);
            m.w8(item + 0x38, c);
        }
    } else if group == 0xC && kind == 8 {
        let r = rand(m) & 3;
        let c = m.r8(0x18_659B + r);
        m.w8(item + 0x38, c);
    }
    Some(())
}

/// The material roll shared by weapons (5E874) and plate (5EA8F): 0..255
/// (+60 when enchanted, capped), +2/level above 10 or -4/level below, -2
/// per level above 14 in a dungeon, clamped to 0..256, then walked down
/// the rarity table 186591; then value, weight, hit points and
/// enchantment points scale by the material's tables.
fn roll_material(m: &mut Machine, item: u32) -> Option<()> {
    let mut r = range(m, 0, 0xFF)?;
    if m.r16(item + 0x43) as i16 != -1 {
        r += 0x3C;
        if r > 0xFF {
            r = 0xFF;
        }
    }
    let level = m.r8(m.r32(PLAYER) + 0x81) as i32 - 10;
    r += if level < 0 { level << 2 } else { level << 1 };
    if m.r8(LOCATION) == 2 {
        let dl = m.r8(m.r32(DUNGEON) + 0x19) as i32;
        r -= (0xE - dl) * 2;
    }
    r = r.clamp(0, 0x100);
    let forced = m.r8(FORCED_MATERIAL);
    if forced != 0 {
        m.w8(item + 0x36, forced.wrapping_sub(1));
        m.w8(FORCED_MATERIAL, 0);
    } else {
        let mut guard = 0;
        loop {
            let w = m.r8(0x18_6591 + m.r8(item + 0x36) as u32) as i32;
            if w >= r {
                break;
            }
            r -= w;
            m.w8(item + 0x36, m.r8(item + 0x36).wrapping_add(1));
            guard += 1;
            if guard > 0x10000 {
                return None; // the original would spin forever
            }
        }
    }
    let mat = m.r8(item + 0x36) as u32 * 2;
    let f = m.r16(0x18_69C0 + mat) as i16 as i32;
    let v = (m.r32(item + 0x24) as i32).wrapping_mul(f * 3);
    m.w32(item + 0x24, v as u32);
    let f = m.r16(0x18_69D4 + mat) as i16 as i32;
    let w = f.wrapping_mul(m.r32(item + 0x39) as i32) as u32 >> 2;
    m.w32(item + 0x39, w);
    let f = m.r16(0x18_69EA + mat) as i16 as i32;
    let hp = ((m.r16(item + 0x2E) as i32).wrapping_mul(f) >> 2) as u16;
    m.w16(item + 0x2E, hp);
    m.w16(item + 0x2C, hp);
    let f = m.r16(0x18_69FE + mat) as i16 as i32;
    let ep = ((m.r16(item + 0x3D) as i32).wrapping_mul(f) >> 2) as u16;
    m.w16(item + 0x3D, ep);
    m.w8(item + 0x38, m.r8(item + 0x36).wrapping_add(0x10));
    Some(())
}

/// 5E874: a weapon's material (arrows, kind 12h, have none).
pub fn weapon_material(m: &mut Machine, item: u32) -> Option<()> {
    m.w8(item + 0x36, 0);
    if m.r16(item + 0x20) == 3 && m.r16(item + 0x22) == 0x12 {
        return Some(());
    }
    roll_material(m, item)
}

/// 5EA8F: armour: leather (70%, half weight), chain (20%) or plate (a
/// material roll); then the picture for the class and kind.
pub fn armour_material(m: &mut Machine, item: u32) -> Option<()> {
    let r = range(m, 1, 100)?;
    let forced = m.r8(FORCED_MATERIAL) != 0;
    if r < 0x46 && !forced {
        m.w8(item + 0x37, 0);
        m.w32(item + 0x39, m.r32(item + 0x39) >> 1);
    } else if r < 0x5A && !forced {
        m.w8(item + 0x37, 1);
    } else {
        m.w8(item + 0x37, 2);
    }
    let class = m.r8(item + 0x37) as u32;
    if class == 2 {
        roll_material(m, item)?;
    } else {
        let v = m.r32(item + 0x24).wrapping_mul(class + 1);
        m.w32(item + 0x24, v);
    }
    let pic = armour_picture(m, class, m.r16(item + 0x22) as u32)?;
    if pic != 0xFFFF_FFFF {
        let v = (pic as u16).wrapping_add(m.r16(item + 0x32) & 0xFF80);
        m.w16(item + 0x32, v);
    }
    Some(())
}

/// 602C0: the picture offset for an armour class and kind; -1 for kinds
/// without one.
pub fn armour_picture(m: &mut Machine, class: u32, kind: u32) -> Option<u32> {
    let pick = |m: &mut Machine, a: u32, b: u32, lo: i32, hi: i32| -> Option<u32> {
        Some(match class {
            0 => a,
            1 => b,
            _ => range(m, lo, hi)? as u32,
        })
    };
    Some(match kind {
        0 => pick(m, 3, 7, 4, 6)?,
        1 => {
            if class == 0 { 8 } else { 9 }
        }
        2 => {
            if class == 0 {
                range(m, 10, 11)? as u32
            } else if class == 1 {
                0x10
            } else {
                range(m, 0xC, 0xF)? as u32
            }
        }
        3 => pick(m, 0x11, 0x15, 0x12, 0x14)?,
        4 => pick(m, 0x16, 0x1A, 0x17, 0x19)?,
        6 => (class != 0) as u32,
        _ => 0xFFFF_FFFF,
    })
}

/// The template a group's list gives at `n`.
fn listed(m: &Machine, group: u32, n: u32) -> u32 {
    let list = m.r32(GROUP_LISTS + (group & 0xFFFF) * 4);
    m.r16(list.wrapping_add(n.wrapping_mul(2))) as u32
}

/// 5E37F: an item of `group` with kind lo..hi (one roll when they differ;
/// artifacts roll their own).
pub fn item_in_range(m: &mut Machine, h: &mut impl ItemHooks, group: u32, lo: u32, hi: u32, item: u32) -> Option<()> {
    let n = if lo != hi { range(m, lo as i32, hi as i32)? as u32 } else { lo };
    match group & 0xFFFF {
        4 => h.magic_item(m, item, 0xFFFF_FFFF),
        5 => {
            let a = range(m, lo as i32, hi as i32)? as u32;
            h.artifact(m, item, a);
        }
        0xB => make_item(m, h, 0x11F, 0x1B, 8, item)?,
        _ => {
            let t = listed(m, group, n);
            make_item(m, h, t, group as i16 as i32 as u32, n as i16 as i32 as u32, item)?
        }
    }
    Some(())
}

/// 5E450: any item of `group`, its kind from the whole list.
pub fn random_item(m: &mut Machine, h: &mut impl ItemHooks, group: u32, item: u32) -> Option<()> {
    match group & 0xFFFF {
        4 => h.magic_item(m, item, 0xFFFF_FFFF),
        5 => {
            let a = range(m, 0, 0x16)? as u32;
            h.artifact(m, item, a);
        }
        0xB => make_item(m, h, 0x11F, 0x1B, 8, item)?,
        _ => {
            let mut count = 0u32;
            while listed(m, group, count) as u16 as i16 != -1 {
                count += 1;
            }
            let n = range(m, 0, count as i32 - 1)? as u32;
            let t = listed(m, group, n);
            make_item(m, h, t, group as i16 as i32 as u32, n as i16 as i32 as u32, item)?
        }
    }
    Some(())
}

/// 5E540: the item of `group` and `kind` (group compared as a dword).
pub fn item_of_kind(m: &mut Machine, h: &mut impl ItemHooks, group: u32, kind: u32, item: u32) -> Option<()> {
    match group {
        4 => h.magic_item(m, item, kind),
        5 => h.artifact(m, item, kind),
        0xB => make_item(m, h, 0x11F, 0x1B, 8, item)?,
        _ => {
            let list = m.r32(GROUP_LISTS.wrapping_add(group.wrapping_mul(4)));
            let t = m.r16(list.wrapping_add(kind.wrapping_mul(2))) as u32;
            make_item(m, h, t, group as i16 as i32 as u32, kind as i16 as i32 as u32, item)?
        }
    }
    Some(())
}
