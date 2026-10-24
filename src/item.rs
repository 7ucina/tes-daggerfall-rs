//! itemmakr.c: the Mages Guild item maker's enchantment rules - what each
//! enchantment costs in points, an item's total, and the checks on the
//! enchantments being chosen. (generate.c, despite its name, is the
//! custom-class screens of character creation.)
//!
//! An enchantment is a (type, parameter) pair of words; an item block keeps
//! ten at +43h (type -1 = empty). Types 0..0Eh are the positive powers, the
//! negative side ("side effects") has its own 11 types; the maker stores a
//! negative type as type + 0Fh while it toggles (58AF7).
//!
//! Cost class of a type: dword tables, positive 1857E5 (15 types),
//! negative 1858DB (11). Below 100 a class: 99 = per-parameter from the
//! dword table 187966 (whole points, or hundredths); 5..7 = a spell's cost
//! (types 0..2, "cast when used/held/strikes"); else the word at 18598A +
//! 2 * class. From 100 up the entry is a pointer to words per parameter.
//!
//! The maker's selection (globals): 190CE4 side byte per slot (-1 empty,
//! 0 positive, else negative), 199910 "came with a preset" byte, 1998E0
//! (type, parameter) word pairs.

use crate::machine::Machine;

pub const POSITIVE: u32 = 0x18_57E5;
pub const NEGATIVE: u32 = 0x18_58DB;
const CLASS_POINTS: u32 = 0x18_598A;
const PER_PARAM: u32 = 0x18_7966;
/// Spell id per parameter, a byte table pointer per type (types 0..2).
const TYPE_SPELLS: u32 = 0x18_5875;
pub const SIDE: u32 = 0x19_0CE4;
pub const PRESET: u32 = 0x19_9910;
pub const PAIRS: u32 = 0x19_98E0;
/// Pointer to the player's spellbook, 128 entries of 59h bytes.
pub const SPELLBOOK: u32 = 0x19_5B04;
/// The stand-in caster spell costs are priced for (skills 50, level 1).
pub const CASTER: u32 = 0x19_574C;

/// Routines outside itemmakr.c the rules reach.
pub trait ItemHooks {
    /// 3A0C0 (spells.c): a spellbook entry's cost for `caster`.
    fn spell_cost(&mut self, m: &mut Machine, spell: u32, caster: u32) -> u32;
    /// 60430 (magicitem.rs) sets its group local [ebp-1Ch] only for a
    /// record of category 0-2: a higher category leaves that slot's stale
    /// stack dword, which the port doesn't keep. This is that word
    /// (generators capture it at 60540); None, the default, stops there.
    fn group_stale(&mut self, _m: &mut Machine) -> Option<u32> {
        None
    }
}

fn pair(m: &Machine, at: u32) -> (i32, i32) {
    (m.r16(at) as i16 as i32, m.r16(at + 2) as i16 as i32)
}

/// 579FC: ten times the cost of the first spell in the player's book with
/// this id, priced for a level-1 caster with every skill at 50; 0 if none.
pub fn spell_points(m: &mut Machine, h: &mut impl ItemHooks, id: u8) -> u32 {
    for i in 0..0x23 {
        m.w16(CASTER + 0x9D + 6 * i, 0x32);
    }
    m.w8(CASTER + 0x81, 1);
    let book = m.r32(SPELLBOOK);
    for i in 0..0x80u32 {
        let e = book.wrapping_add(i * 0x59);
        if m.r8(e + 0x2F) != 0 && m.r8(e + 0x49) == id {
            return h.spell_cost(m, e, CASTER).wrapping_mul(10);
        }
    }
    0
}

/// Class 99: the per-parameter dword, in hundredths unless `whole` is 0
/// ... and 10 means ten per parameter step; negated.
fn per_param(m: &Machine, param: u8, whole: u8) -> u32 {
    let mut x = m.r32(PER_PARAM + 4 * param as u32) as i32;
    if whole != 0 {
        x /= 100;
    }
    if x == 10 {
        x = (param as i32).wrapping_mul(10);
    }
    x.wrapping_neg() as u32
}

/// 57C5F: points for an enchantment of cost class `class` (< 100) and
/// parameter `param`; spell classes look the spell up by the parameter.
pub fn class_points(m: &mut Machine, h: &mut impl ItemHooks, class: u32, param: u8, whole: u8) -> u32 {
    let c = class as i32;
    if c == 99 {
        per_param(m, param, whole)
    } else if !(5..=7).contains(&c) {
        m.r16(CLASS_POINTS.wrapping_add(2 * class)) as i16 as i32 as u32
    } else {
        spell_points(m, h, param)
    }
}

/// 57BAE: as 57C5F, but a spell class finds its spell through the type's
/// table of spell ids (the parameter indexes it).
pub fn type_points(m: &mut Machine, h: &mut impl ItemHooks, class: u32, param: u8, whole: u8, kind: i32) -> u32 {
    let c = class as i32;
    if c == 99 {
        per_param(m, param, whole)
    } else if !(5..=7).contains(&c) {
        m.r16(CLASS_POINTS.wrapping_add(2 * class)) as i16 as i32 as u32
    } else {
        let table = m.r32(TYPE_SPELLS.wrapping_add((kind as u32).wrapping_mul(4)));
        let id = m.r8(table.wrapping_add(param as u32));
        spell_points(m, h, id)
    }
}

/// Points of one (type, param) through a cost-class table: classes below
/// 100 by rule, larger entries point at words per parameter.
fn table_points(m: &mut Machine, h: &mut impl ItemHooks, table: u32, kind: i32, param: i32, whole: u8, by_type: bool) -> u32 {
    let class = m.r32(table.wrapping_add((kind as u32).wrapping_mul(4)));
    if class == 0 {
        return 0;
    }
    if class < 100 {
        if by_type {
            type_points(m, h, class, param as u8, whole, kind)
        } else {
            class_points(m, h, class, param as u8, whole)
        }
    } else {
        m.r16(class.wrapping_add((param as u32).wrapping_mul(2))) as i16 as i32 as u32
    }
}

/// 5879B: an item block's enchantment points (its positive types).
pub fn item_points(m: &mut Machine, h: &mut impl ItemHooks, item: u32) -> u32 {
    let mut total = 0u32;
    for i in 0..10 {
        let (kind, param) = pair(m, item + 0x43 + 4 * i);
        if kind >= 0x10 || kind == -1 {
            continue;
        }
        let class = m.r32(POSITIVE.wrapping_add((kind as u32).wrapping_mul(4))) as i32;
        if class == 0 {
            continue;
        }
        // signed here: a class from 100 up, or negative, is a pointer
        let p = if class < 100 && class > 0 {
            class_points(m, h, class as u32, m.r8(item + 0x45 + 4 * i), 0)
        } else {
            m.r16((class as u32).wrapping_add((param as u32).wrapping_mul(2))) as i16 as i32 as u32
        };
        total = total.wrapping_add(p);
    }
    total
}

/// 57AB4: points of the maker's chosen enchantments (presets excluded;
/// negative ones through their own table, in hundredths).
pub fn selection_points(m: &mut Machine, h: &mut impl ItemHooks) -> u32 {
    let mut total = 0u32;
    for i in 0..10 {
        let side = m.r8(SIDE + i) as i8;
        if side == -1 || m.r8(PRESET + i) != 0 {
            continue;
        }
        let table = if side == 0 { POSITIVE } else { NEGATIVE };
        let (kind, param) = pair(m, PAIRS + 4 * i);
        let p = table_points(m, h, table, kind, param, 1, true);
        total = total.wrapping_add(p);
    }
    total
}

/// 57CFB: the gold the positive choices cost: ten per point (presets too).
pub fn selection_gold(m: &mut Machine, h: &mut impl ItemHooks) -> u32 {
    let mut total = 0u32;
    for i in 0..10 {
        if m.r8(SIDE + i) != 0 {
            continue;
        }
        let (kind, param) = pair(m, PAIRS + 4 * i);
        let p = table_points(m, h, POSITIVE, kind, param, 0, true);
        total = total.wrapping_add(p);
    }
    total.wrapping_mul(10)
}

/// 57E76 / 57EDB: is a negative enchantment of type `kind` chosen?
pub fn has_negative(m: &Machine, kind: i32) -> bool {
    (0..10).any(|i| m.r8(SIDE + i) as i8 == 1 && pair(m, PAIRS + 4 * i).0 == kind)
}

/// 58AF7: move negative slots' types into (or out of) the shared numbering:
/// below 0Fh add 0Fh, else take it off. Not its own inverse outside 0..1Dh.
pub fn toggle_negative(m: &mut Machine) {
    for i in 0..10 {
        let t = m.r16(PAIRS + 4 * i) as i16;
        if t == -1 || m.r8(SIDE + i) as i8 <= 0 {
            continue;
        }
        let t = if t >= 0xF { t.wrapping_sub(0xF) } else { t.wrapping_add(0xF) };
        m.w16(PAIRS + 4 * i, t as u16);
    }
}

/// 58890: would adding (`kind`, `param`) clash? For kinds 19h and 0Eh
/// (a pair of opposites): the same kind with parameter 5 against a
/// specific one either way, or the opposite kind with this parameter.
/// Compared in the toggled numbering.
pub fn clashes(m: &mut Machine, kind: i32, param: i32) -> bool {
    toggle_negative(m);
    let other = match kind {
        0x19 => 0xE,
        0xE => 0x19,
        _ => {
            toggle_negative(m);
            return false;
        }
    };
    let mut hit = false;
    for i in 0..10 {
        let (t, p) = pair(m, PAIRS + 4 * i);
        // same kind where either side is 5, or the opposite kind with this parameter
        if (t == kind && (p == 5 || param == 5)) || (t == other && p == param) {
            hit = true;
            break;
        }
    }
    toggle_negative(m);
    hit
}

/// 58A31: is `kind` (19h or 0Eh) chosen with parameter 5 ("all")?
pub fn has_all(m: &mut Machine, kind: i32) -> bool {
    toggle_negative(m);
    let hit = (kind == 0x19 || kind == 0xE) && (0..10).any(|i| pair(m, PAIRS + 4 * i) == (kind, 5));
    toggle_negative(m);
    hit
}
