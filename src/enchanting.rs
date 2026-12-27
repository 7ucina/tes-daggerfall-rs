//! itemmakr.c's buttons and pick handlers: what the item maker's screen
//! (itemmaker.rs) runs through its button table (185AF4) and the pick
//! list's handler [195B7C] - choosing the item (586AF) and dropping it
//! (56EA7), the two enchantment lists (56B40 positive, 56E5C negative: a
//! type chosen, then its parameter), removing a choice (568B1 / 56B88 on a
//! list's row), naming the item (5681F), and making it (56EF0).
//!
//! Each chosen enchantment has a slot (0..9): [190CE4] its side (FFh
//! none, 0 positive, 1 negative), [199910] whether a soul's preset brought
//! it, [1998E0] its (type, parameter) words, and at 199868 + 10 x slot the
//! five (type, parameter) byte pairs it excludes from the lists (FFh for
//! "any parameter"); two more such rows at 1998CC hold a soul's spells.
//! The enchantment rules (points, gold, clashes) are item.rs's.
use crate::character::memchr;
use crate::clickscreen;
use crate::cstring::{memset_at, strcpy_at, strlen};
use crate::heap::mc_site;
use crate::item;
use crate::itemmaker::{self, MakerHooks, ITEM, OBJECT};
use crate::machine::Machine;
use crate::printf::sprintf_args;
use crate::random::div0;
use crate::{money, object, objwalk, screen};

/// The slot being chosen for (a word) and the type its parameter is being
/// chosen for (a word, set by the positive side only).
pub const SLOT: u32 = 0x19_0D64;
pub const KIND: u32 = 0x19_0D66;
/// Each slot's excluded (type, parameter) byte pairs, 10 bytes a slot,
/// then the soul's spells (1998CC, two rows).
pub const EXCLUDED: u32 = 0x19_9868;
const SOUL_SPELLS: u32 = 0x19_98CC;
/// The pick list's entries: string pointers (0 ends them) and, at the
/// work buffer + FA00h, each entry's index in its source list.
pub const NAMES: u32 = 0x19_0EE4;
const STRINGS: u32 = 0x19_0EDC;
/// The captured souls found by the walk (their +1Bh bytes) and how many;
/// the soul looked for and the object found with it.
const SOULS: u32 = 0x19_0FE4;
const COUNT: u32 = 0x19_5B84;
const SOUL: u32 = 0x19_0D63;
const FOUND: u32 = 0x19_5B50;
/// The item's capacity, kept when it is chosen.
pub const CAPACITY: u32 = 0x19_0BE4;
const WORK: u32 = 0x19_5C44;
const MAKER_KIND: u32 = 0x19_0D68;
const PLAYER: u32 = 0x19_5BE0;
const PLAYER_OBJECT: u32 = 0x19_5AA0;
const SOUND_SOURCE: u32 = 0x19_5AA4;
/// The item list shown (the category's) and the four slots on screen.
const LIST: u32 = 0x1A_A57C;
const SHOWN_ITEMS: u32 = 0x1A_A568;
/// The file an item made is written to (empty: none) and the "free"
/// switch (bit 2: no points or gold checked).
const DUMP: u32 = 0x19_5C5C;
const FREE: u32 = 0x19_5AE8;
const ITEMMAKR_C: u32 = 0x17_56A3;
/// The pick handlers the type choices leave in [195B7C].
pub const POSITIVE_SUB: u32 = 0x5_68D6;
pub const POSITIVE_TYPE: u32 = 0x5_69D7;
pub const NEGATIVE_SUB: u32 = 0x5_6BB0;
pub const NEGATIVE_TYPE: u32 = 0x5_6CF8;

/// Every routine here by its address: the buttons' and pick handlers.
pub const ROUTINES: [u32; 13] = [
    0x5_68B1, 0x5_6B88, 0x5_6B40, 0x5_6E5C, 0x5_6EA7, 0x5_6EF0, 0x5_8679, 0x5_86AF, 0x5_681F, POSITIVE_SUB,
    POSITIVE_TYPE, NEGATIVE_SUB, NEGATIVE_TYPE,
];

fn s16(v: impl Into<u32>) -> u32 {
    v.into() as u16 as i16 as i32 as u32
}

fn side(m: &Machine, slot: u32) -> i8 {
    m.r8(item::SIDE.wrapping_add(slot)) as i8
}

fn pair_at(slot: u32) -> u32 {
    item::PAIRS.wrapping_add(slot.wrapping_mul(4))
}

fn message(m: &mut Machine, h: &mut impl MakerHooks, id: u32) {
    h.call(m, 0x3_F09F, &[id, 1]);
}

/// 57147: slot `slot`'s first three excluded pairs (bytes).
pub fn exclude(m: &mut Machine, slot: u32, v: [u32; 6]) {
    let at = EXCLUDED.wrapping_add(s16(slot).wrapping_mul(10));
    for (k, b) in v.iter().enumerate() {
        m.w8(at.wrapping_add(k as u32), *b as u8);
    }
}

/// A type's exclusions: its byte in `which` (0 none: the pair itself
/// alone, "any" after it), else the four bytes of row (byte - 1) of
/// `rows` (14h a row, 4 a parameter).
fn exclude_by(m: &mut Machine, slot: u32, kind: u32, sub: u32, which: u32, rows: u32) {
    let t = m.r8(which) as u32;
    if t == 0 {
        exclude(m, slot, [kind, sub, !0, !0, !0, !0]);
        return;
    }
    let q = rows.wrapping_add(t.wrapping_sub(1).wrapping_mul(0x14)).wrapping_add(s16(sub).wrapping_mul(4));
    let b = [m.r8(q), m.r8(q.wrapping_add(1)), m.r8(q.wrapping_add(2)), m.r8(q.wrapping_add(3))];
    exclude(m, slot, [kind, sub, b[0] as u32, b[1] as u32, b[2] as u32, b[3] as u32]);
}

/// 5742F: the first free slot, -1 when all ten are taken.
pub fn free_slot(m: &Machine) -> u32 {
    let mut i = 0u32;
    while side(m, i) != -1 && i < 10 {
        i += 1;
    }
    if i == 10 { !0 } else { i }
}

/// 57485: how many slots are free.
pub fn free_count(m: &Machine) -> u32 {
    (0..10).filter(|&i| side(m, i) == -1).count() as u32
}

/// 57903: the slot shown on the mouse's row of the left list (`right` 0)
/// or the right: the rows start at y 3Ch, the font's height ([12DA44],
/// font 3) apart; -1 above them.
pub fn row_at(m: &mut Machine, right: u32) -> u32 {
    screen::font_select(m, 3);
    let y = m.r16(0x12_AC06).wrapping_sub(0x3C) as i16;
    if y < 0 {
        return !0;
    }
    let k = div0(y as i32, m.r16(0x12_DA44) as i16 as i32) as i16 as i32 as u32;
    let rows = if right as u16 != 0 { itemmaker::RIGHT_ROWS } else { itemmaker::LEFT_ROWS };
    m.r8(rows.wrapping_add(k)) as i8 as i32 as u32
}

/// 571C7: drop the choice in `slot` (none for -1, or a preset); a negative
/// soul (type 0) takes the soul's presets with it (58473).
pub fn drop_choice(m: &mut Machine, slot: u32) {
    let s = s16(slot);
    if s == !0 || m.r8(item::PRESET.wrapping_add(s)) != 0 {
        return;
    }
    if side(m, s) == 1 && m.r16(pair_at(s)) == 0 {
        drop_presets(m);
    }
    memset_at(m, EXCLUDED.wrapping_add(s.wrapping_mul(10)), !0, 10, ITEMMAKR_C, 0x1FF, 4);
    m.w8(item::SIDE.wrapping_add(s), 0xFF);
    m.w16(pair_at(s).wrapping_add(2), 0);
}

/// 58473: the preset choices dropped and the soul's spells forgotten.
pub fn drop_presets(m: &mut Machine) {
    for i in 0..10u32 {
        if m.r8(item::PRESET + i) == 0 {
            continue;
        }
        m.w8(item::PRESET + i, 0);
        m.w8(item::SIDE + i, 0xFF);
        m.w16(pair_at(i) + 2, 0);
        m.w16(pair_at(i), m.r16(pair_at(i) + 2));
        memset_at(m, EXCLUDED + i * 10, !0, 10, ITEMMAKR_C, 0x3AB, 4);
    }
    memset_at(m, SOUL_SPELLS, !0, 0x14, ITEMMAKR_C, 0x3AE, 4);
}

/// 568B1 / 56B88: the left (right) list's row under the mouse dropped.
pub fn drop_row(m: &mut Machine, right: u32) {
    let s = row_at(m, right);
    drop_choice(m, s16(s));
}

/// 7D3CA through the maker's hooks.
fn pick(m: &mut Machine, h: &mut impl MakerHooks) {
    clickscreen::open_list(m, &mut |m: &mut Machine, a: u32, args: &[u32]| h.call(m, a, args), NAMES);
}

/// Is (`kind`, `sub`) excluded by one of the first `rows` rows? (`sub`
/// None: by a pair "any parameter".)
fn excluded(m: &Machine, rows: u32, kind: u32, sub: Option<u32>) -> bool {
    (0..rows).any(|s| {
        (0..5u32).any(|k| {
            let at = EXCLUDED + s * 10 + 2 * k;
            m.r8(at) as u16 == kind as u16
                && match sub {
                    None => m.r8(at + 1) == 0xFF,
                    Some(p) => m.r8(at + 1) as u16 == p as u16,
                }
        })
    })
}

/// 574DA: the pick list of types from `names` (pointers, 0 ends them),
/// the first numbered `kind`: those not excluded "any parameter", not
/// type 14h unless the item is of kind 3, not chosen "all" already
/// (58A31), not 12h or 13h, not 0Fh or 15h with negative type 0 or 6
/// chosen (57E76, 57EDB). Each entry's index noted at the work buffer +
/// FA00h.
///
/// Kept bug: "Cast when strikes" (2) and "Potent vs" (4) are offered on any
/// item, though only a striking weapon's are ever read (2E2CF, 2E55C).
/// `ITEM_MAKER_WEAPON_ONLY` (fixes.rs) keeps them, like 14h, for weapons.
pub fn type_list(m: &mut Machine, h: &mut impl MakerHooks, names: u32, kind: u32) -> Option<()> {
    let (mut n, mut idx, mut kind, mut p) = (0u32, 0u32, kind, names);
    loop {
        if m.faulted() {
            return None;
        }
        if m.r32(p) == 0 {
            break;
        }
        let k = s16(kind) as i32;
        let weapons = k == 0x14 || (matches!(k, 2 | 4) && m.fix(&crate::fixes::ITEM_MAKER_WEAPON_ONLY));
        let skip = excluded(m, 10, kind, None)
            || (m.r16(m.r32(ITEM).wrapping_add(0x20)) != 3 && weapons)
            || item::has_all(m, k)
            || k == 0x12
            || k == 0x13
            || (k == 0xF && item::has_negative(m, 0))
            || (k == 0x15 && item::has_negative(m, 6));
        if !skip {
            m.w8(m.r32(WORK).wrapping_add(s16(n)).wrapping_add(0xFA00), idx as u8);
            m.w32(NAMES.wrapping_add(s16(n).wrapping_mul(4)), m.r32(p));
            n = n.wrapping_add(1);
        }
        p = p.wrapping_add(4);
        idx = idx.wrapping_add(1);
        kind = kind.wrapping_add(1);
    }
    m.w32(NAMES.wrapping_add(s16(n).wrapping_mul(4)), 0);
    if m.faulted() {
        return None;
    }
    pick(m, h);
    Some(())
}

/// 576FF: the pick list of a type's parameters from `names`, the type
/// numbered `kind`: those not excluded by the twelve rows and not
/// clashing (58890) with the choices while the slot's type is put aside
/// (100).
pub fn param_list(m: &mut Machine, h: &mut impl MakerHooks, names: u32, kind: u32) -> Option<()> {
    let (mut n, mut idx, mut sub, mut p) = (0u32, 0u32, 0u32, names);
    loop {
        if m.faulted() {
            return None;
        }
        if m.r32(p) == 0 {
            break;
        }
        if !excluded(m, 12, kind, Some(sub)) {
            let at = pair_at(s16(m.r16(SLOT)));
            let old = m.r16(at);
            m.w16(at, 100);
            let clash = item::clashes(m, s16(kind) as i32, s16(sub) as i32);
            m.w16(pair_at(s16(m.r16(SLOT))), old);
            if !clash {
                m.w8(m.r32(WORK).wrapping_add(s16(n)).wrapping_add(0xFA00), idx as u8);
                m.w32(NAMES.wrapping_add(s16(n).wrapping_mul(4)), m.r32(p));
                n = n.wrapping_add(1);
            }
        }
        p = p.wrapping_add(4);
        idx = idx.wrapping_add(1);
        sub = sub.wrapping_add(1);
    }
    m.w32(NAMES.wrapping_add(s16(n).wrapping_mul(4)), 0);
    if m.faulted() {
        return None;
    }
    pick(m, h);
    Some(())
}

/// 57266, 8E3F7's routine: a captured soul (kind 14h; while fewer than
/// 3Fh) noted - its +1Bh byte, its creature's name copied after the last
/// (A0AD9) and pointed to; the one whose byte is [190D63] found.
fn soul(m: &mut Machine, o: u32) {
    if m.r8(o) != 0x14 || m.r32(COUNT) as i32 > 0x3E {
        return;
    }
    if m.r8(SOUL) as i8 as i32 as u32 == m.r16(o.wrapping_add(0x1B)) as u32 {
        m.w32(FOUND, o);
    }
    m.w8(SOULS.wrapping_add(m.r32(COUNT)), m.r8(o.wrapping_add(0x1B)));
    let c = m.r32(COUNT);
    m.w32(COUNT, c.wrapping_add(1));
    m.w32(NAMES.wrapping_add(c.wrapping_mul(4)), m.r32(STRINGS));
    let name = |m: &Machine| m.r32(0x18_30E6u32.wrapping_add((m.r16(o.wrapping_add(0x1B)) as u32) * 4));
    let src = name(m);
    strcpy_at(m, m.r32(STRINGS), src, 4, ITEMMAKR_C, 0x20E);
    let s = m.r32(STRINGS);
    let len = strlen(m, name(m));
    m.w32(STRINGS, s.wrapping_add(len).wrapping_add(1));
}

fn souls(m: &mut Machine) -> Option<()> {
    let first = m.r32(m.r32(PLAYER_OBJECT).wrapping_add(0x3F));
    objwalk::walk(m, first, &mut |m, o| {
        soul(m, o);
        Some(())
    })
}

/// 57342: the parameter list for a type of class `class` (below 5): 1..3
/// the spells (39E5F, by the ids in [185871 + 4 x class]), numbered
/// class - 1; 4 the captured souls (1000), or a box (3EC2A) and 0 when
/// there are none and the maker isn't of kind 2. 1 otherwise.
pub fn class_list(m: &mut Machine, h: &mut impl MakerHooks, class: u32) -> Option<u32> {
    if (1..=3).contains(&class) {
        let names = h.call(m, 0x3_9E5F, &[m.r32(0x18_5871u32.wrapping_add(class * 4))]);
        param_list(m, h, names, class.wrapping_sub(1) as u16 as i16 as i32 as u32)?;
    } else if class == 4 {
        m.w32(NAMES, m.r32(WORK).wrapping_add(0x4E20));
        m.w32(STRINGS, m.r32(WORK).wrapping_add(0x5208));
        m.w32(COUNT, 0);
        souls(m)?;
        if m.r32(COUNT) == 0 && m.r16(MAKER_KIND) as i16 != 2 {
            h.call(m, 0x3_EC2A, &[0x17_56EC, 1]);
            return Some(0);
        }
        m.w32(NAMES.wrapping_add(m.r32(COUNT).wrapping_mul(4)), 0);
        param_list(m, h, NAMES, 1000)?;
    }
    Some(1)
}

/// 569D7 / 56CF8: a type `kind` chosen from the positive (negative) list:
/// into the first free slot (else box 679h / 67Ah), its side noted. A
/// type with parameters (its class in the table 1857A1 / 1858AB) opens
/// their list (57342 below class 5, else 576FF over the class's names)
/// with the parameter's handler next; one without has no parameter (FFFFh),
/// two of them (positive 0Bh, 0Ch; negative 8, 9) excluding their
/// opposite. The positive side notes the type in [190D66] and lets the
/// list go ([147964] bit 0).
pub fn choose_type(m: &mut Machine, h: &mut impl MakerHooks, kind: u32, negative: bool) -> Option<()> {
    if !negative {
        m.w16(KIND, kind as u16);
    }
    let slot = free_slot(m);
    m.w16(SLOT, slot as u16);
    let s = s16(slot);
    if s == !0 {
        message(m, h, if negative { 0x67A } else { 0x679 });
        return Some(());
    }
    m.w8(item::SIDE.wrapping_add(s), negative as u8);
    let k = s16(kind);
    let table = if negative { 0x18_58AB } else { 0x18_57A1 };
    let class = m.r32(table + k.wrapping_mul(4));
    if class != 0 {
        m.w16(pair_at(s), kind as u16);
        if class < 5 {
            if class_list(m, h, class)? == 0 {
                m.w8(item::SIDE.wrapping_add(s), 0xFF);
                return Some(());
            }
        } else {
            let numbered = if negative { kind.wrapping_add(0xF) as u16 as i16 as i32 as u32 } else { k };
            param_list(m, h, class, numbered)?;
        }
        m.w32(itemmaker::PICKED, if negative { NEGATIVE_SUB } else { POSITIVE_SUB });
        if negative {
            return Some(());
        }
    } else {
        let pairs: [(i32, [u32; 6]); 2] = if negative {
            [(8, [0xB, !0, 0x17, !0, !0, !0]), (9, [0xC, !0, 0x18, !0, !0, !0])]
        } else {
            [(0xB, [0x17, !0, 0xB, !0, !0, !0]), (0xC, [0x18, !0, 0xC, !0, !0, !0])]
        };
        for (t, v) in pairs {
            if k as i32 == t {
                exclude(m, s, v);
            }
        }
        m.w16(pair_at(s), kind as u16);
        m.w16(pair_at(s).wrapping_add(2), 0xFFFF);
        if negative {
            return Some(());
        }
    }
    m.w8(0x14_7964, m.r8(0x14_7964) & 0xFE);
    Some(())
}

/// 568D6: the positive type's parameter `p` chosen.
pub fn positive_param(m: &mut Machine, p: u32) {
    m.w16(pair_at(s16(m.r16(SLOT))).wrapping_add(2), p as u16);
    let kind = s16(m.r16(KIND));
    exclude_by(m, s16(m.r16(SLOT)), kind, s16(p), 0x18_5766u32.wrapping_add(kind), 0x18_5716);
}

/// 56BB0: the negative type's parameter `p` chosen; for a soul (type 0)
/// `p` is the soul's index among those found, its byte the parameter,
/// with the soul's presets (57F8B) and no row of exclusions.
pub fn negative_param(m: &mut Machine, h: &mut impl MakerHooks, p: u32) -> Option<()> {
    let (mut row, mut v) = (p, p);
    if m.r16(pair_at(s16(m.r16(SLOT)))) == 0 {
        row = 0;
        v = m.r8(SOULS.wrapping_add(s16(p))) as u32;
        soul_presets(m, h, s16(v))?;
    }
    m.w16(pair_at(s16(m.r16(SLOT))).wrapping_add(2), v as u16);
    let kind = s16(m.r16(KIND));
    let numbered = m.r16(KIND).wrapping_add(0xF) as i16 as i32 as u32;
    exclude_by(m, s16(m.r16(SLOT)), numbered, s16(row), 0x18_597Fu32.wrapping_add(kind), 0x18_5907);
    Some(())
}

/// 57F8B: a captured soul `id`'s presets: its two spells' lists (80h the
/// positive table 185825, 81h the negative 18584D: five spells each into
/// the soul's rows) and the slot's exclusions; then its up to five
/// enchantments (1859A4 + 14h x soul, type and parameter words, -1 ends)
/// into free slots as presets - or a box (3EC2A) when they don't fit.
pub fn soul_presets(m: &mut Machine, h: &mut impl MakerHooks, id: u32) -> Option<()> {
    let q = memchr(m, 0x18_5AC4, id as u8, 0xC);
    if q == 0 {
        return Some(());
    }
    let i = q.wrapping_sub(0x18_5AC4);
    let mut l = 0u32;
    while l < 4 {
        let b = m.r8(0x18_5A94 + i * 4 + l);
        let spells = match b {
            0x80 => Some((0x18_5825, 0x27, 0u8, SOUL_SPELLS)),
            0x81 => Some((0x18_584D, 0x1A, 1u8, SOUL_SPELLS + 0xA)),
            _ => None,
        };
        if let Some((table, n, sidev, rows)) = spells {
            for k in 0..5u32 {
                let list = m.r32(0x18_5AE4 + (m.r8(0x18_5A95 + i * 4 + l) as u32) * 4);
                let c = m.r8(list.wrapping_add(k));
                let f = memchr(m, table, c, n);
                if f != 0 {
                    m.w8(rows + k * 2, sidev);
                    m.w8(rows + k * 2 + 1, f.wrapping_sub(table) as u8);
                }
            }
        } else if b == 0xFF {
            l += 2;
            continue;
        }
        let s = s16(m.r16(SLOT)).wrapping_mul(10);
        m.w8(EXCLUDED.wrapping_add(2).wrapping_add(l * 2).wrapping_add(s), m.r8(0x18_5A94 + i * 4 + l));
        let s = s16(m.r16(SLOT)).wrapping_mul(10);
        m.w8(EXCLUDED.wrapping_add(3).wrapping_add(l * 2).wrapping_add(s), m.r8(0x18_5A95 + i * 4 + l));
        l += 2;
    }
    let row = |k: u32| 0x18_59A4u32.wrapping_add(i.wrapping_mul(0x14)).wrapping_add(k * 4);
    let mut n = 0u32;
    while m.r16(row(n)) as i16 != -1 {
        if m.faulted() {
            return None;
        }
        n = n.wrapping_add(1);
    }
    if n as i32 > 5 {
        n = 5;
    }
    if (free_count(m) as i32) < n as i32 {
        h.call(m, 0x3_EC2A, &[0x17_5710, 1]);
        return Some(());
    }
    for k in 0..n {
        let slot = free_slot(m);
        m.w8(item::PRESET.wrapping_add(slot), 1);
        m.w16(pair_at(slot), m.r16(row(k)));
        m.w16(pair_at(slot).wrapping_add(2), m.r16(row(k) + 2));
        let t = m.r16(row(k)) as i16 as i32 as u32;
        let sub = m.r16(row(k) + 2) as i16 as i32 as u32;
        if (t as i32) < 0xF {
            m.w8(item::SIDE.wrapping_add(slot), 0);
            exclude_by(m, s16(slot), t, sub, 0x18_5766u32.wrapping_add(t), 0x18_5716);
        } else {
            m.w8(item::SIDE.wrapping_add(slot), 1);
            m.w16(pair_at(slot), m.r16(pair_at(slot)).wrapping_sub(0xF));
            exclude_by(m, s16(slot), t, sub, 0x18_597Fu32.wrapping_add(t), 0x18_5907);
        }
        for d in 0..4u32 {
            m.w8(EXCLUDED.wrapping_add(6 + d).wrapping_add(slot.wrapping_mul(10)), m.r8(0x18_5A94 + i * 4 + d));
        }
    }
    Some(())
}

/// 56B40 / 56E5C: the positive (negative) list of types, with no item a
/// box (675h).
pub fn type_button(m: &mut Machine, h: &mut impl MakerHooks, negative: bool) -> Option<()> {
    if m.r32(ITEM) == 0 {
        message(m, h, 0x675);
        return Some(());
    }
    if negative {
        m.w32(itemmaker::PICKED, NEGATIVE_TYPE);
        type_list(m, h, 0x18_0B0A, 0xF)
    } else {
        m.w32(itemmaker::PICKED, POSITIVE_TYPE);
        type_list(m, h, 0x18_0A7A, 0)
    }
}

/// 56EA7: the item put back (97101), none chosen.
pub fn drop_item(m: &mut Machine, h: &mut impl MakerHooks) {
    if m.r32(ITEM) != 0 {
        let o = m.r32(OBJECT);
        h.call(m, 0x9_7101, &[o]);
    }
    m.w32(OBJECT, 0);
    m.w32(ITEM, 0);
    m.w32(CAPACITY, 0);
}

/// 57111: the item given (97101) and forgotten.
fn give_item(m: &mut Machine, h: &mut impl MakerHooks) {
    let o = m.r32(OBJECT);
    h.call(m, 0x9_7101, &[o]);
    m.w32(ITEM, 0);
    m.w32(OBJECT, 0);
}

/// 57F42: with a file named at [195C5C], the item block (6Bh bytes)
/// written to it (6CE0D, A0B42, 9DEA7).
fn dump(m: &mut Machine, h: &mut impl MakerHooks) {
    if m.r8(DUMP) == 0 {
        return;
    }
    let f = h.call(m, 0x6_CE0D, &[DUMP]);
    let it = m.r32(ITEM);
    h.call(m, 0xA_0B42, &[f, it, 0x6B]);
    h.call(m, 0x9_DEA7, &[f]);
}

/// 57DCA: a soul used (a negative choice of type 0): the first such
/// slot's soul looked for among the player's objects, and deleted
/// (8DA91) - and its creature (8DA4D) unless a kind 1Ah.
fn use_soul(m: &mut Machine) -> Option<()> {
    for i in 0..10u32 {
        if side(m, i) > 0 && m.r16(pair_at(i)) == 0 {
            m.w8(SOUL, m.r8(pair_at(i) + 2));
            m.w32(COUNT, 0);
            souls(m)?;
            let found = m.r32(FOUND);
            let it = m.r32(found.wrapping_add(0x43));
            object::delete_tree(m, found)?;
            if m.r16(it.wrapping_add(0x8A)) as i16 != 0x1A {
                object::delete_one(m, it)?;
            }
            return Some(());
        }
    }
    Some(())
}

/// 56EF0: make the item: none chosen a box (675h); unless free ([195AE8]
/// bit 2), more points than its capacity (673h) or too little gold (672h)
/// stop it, else the gold is taken. Then box 674h, the choices written
/// into the item's enchantments (+43h, packed; negative types +0Fh, a
/// spell's parameter its spell's id), the rest -1, its flag +2Ah bit 5;
/// the item written out (57F42), a soul used (57DCA), the item given
/// (57111), a sound (CFh) and the maker reset (55F0F).
pub fn make(m: &mut Machine, h: &mut impl MakerHooks) -> Option<()> {
    if m.r32(ITEM) == 0 {
        message(m, h, 0x675);
        return Some(());
    }
    if m.r8(FREE) & 4 == 0 {
        let cap = m.r16(m.r32(ITEM).wrapping_add(0x3D)) as i32;
        let points = item::selection_points(m, h) as i32;
        if points > cap {
            message(m, h, 0x673);
            return Some(());
        }
        let gold = item::selection_gold(m, h);
        if money::can_afford(m, gold) == 0 {
            message(m, h, 0x672);
            return Some(());
        }
        let gold = item::selection_gold(m, h);
        money::take_gold(m, gold)?;
    }
    message(m, h, 0x674);
    let mut j = 0u32;
    for i in 0..10u32 {
        let at = |m: &Machine, d: u32| m.r32(ITEM).wrapping_add(j.wrapping_mul(4)).wrapping_add(d);
        if side(m, i) != -1 {
            let a = at(m, 0x43);
            m.w16(a, m.r16(pair_at(i)));
            let a = at(m, 0x45);
            m.w16(a, m.r16(pair_at(i) + 2));
        }
        if side(m, i) > 0 {
            let a = at(m, 0x43);
            m.w16(a, m.r16(a).wrapping_add(0xF));
        }
        let t = m.r16(pair_at(i)) as i16;
        if side(m, i) == 0 && (0..=2).contains(&t) {
            let ids = m.r32(0x18_5875u32.wrapping_add((t as i32 as u32).wrapping_mul(4)));
            let id = m.r8(ids.wrapping_add(s16(m.r16(pair_at(i) + 2))));
            let a = at(m, 0x45);
            m.w16(a, id as u16);
        }
        if side(m, i) != -1 {
            j = j.wrapping_add(1);
        }
        if m.faulted() {
            return None;
        }
    }
    while (j as i32) < 10 {
        let a = m.r32(ITEM).wrapping_add(j.wrapping_mul(4)).wrapping_add(0x43);
        m.w16(a, 0xFFFF);
        j = j.wrapping_add(1);
    }
    let it = m.r32(ITEM);
    m.w8(it.wrapping_add(0x2A), m.r8(it.wrapping_add(0x2A)) | 0x20);
    if m.faulted() {
        return None;
    }
    dump(m, h);
    use_soul(m)?;
    give_item(m, h);
    let source = m.r32(SOUND_SOURCE);
    h.call(m, 0x6_9938, &[0xCF, source, 0x64]);
    itemmaker::reset(m);
    Some(())
}

/// 58679: the item list one on (+43h) unless at its end (kind 34h).
pub fn next_items(m: &mut Machine) {
    let l = m.r32(LIST);
    if m.r8(l) != 0x34 {
        m.w32(LIST, m.r32(l.wrapping_add(0x43)));
    }
}

/// 586AF: the item in shown slot `button` - 9 chosen: not one already
/// enchanted (+43h of its block not -1: box 67Ch) nor without capacity
/// (67Bh); it leaves the player's equipment slots (+16Fh, 1Bh of them)
/// and becomes the item, its capacity noted.
pub fn choose_item(m: &mut Machine, h: &mut impl MakerHooks, button: u32) {
    let it = m.r32(SHOWN_ITEMS.wrapping_add(button.wrapping_sub(9).wrapping_mul(4)));
    if it == 0 {
        return;
    }
    let blk = it.wrapping_add(0x47);
    if m.r16(blk.wrapping_add(0x43)) as i16 != -1 {
        message(m, h, 0x67C);
        return;
    }
    if m.r16(blk.wrapping_add(0x3D)) == 0 {
        message(m, h, 0x67B);
        return;
    }
    for k in 0..0x1Bu32 {
        let at = m.r32(PLAYER).wrapping_add(k * 4).wrapping_add(0x16F);
        if m.r32(at) == it {
            let at = m.r32(PLAYER).wrapping_add(k * 4).wrapping_add(0x16F);
            m.w32(at, 0);
        }
    }
    m.w32(OBJECT, it);
    m.w32(ITEM, blk);
    m.w32(CAPACITY, m.r16(m.r32(ITEM).wrapping_add(0x3D)) as u32);
}

/// 5681F: name the item: with none a box (675h); else a prompt (1756BE
/// with [17D1EA]) in the work buffer + D6D8h, the name's field on the item
/// (8C566, 17h long) and the prompt's box (3EC2A, kind 2).
pub fn name_item(m: &mut Machine, h: &mut impl MakerHooks) -> Option<()> {
    if m.r32(ITEM) == 0 {
        message(m, h, 0x675);
        return Some(());
    }
    let buf = m.r32(WORK).wrapping_add(0xD6D8);
    mc_site(m, ITEMMAKR_C, 0xF2);
    sprintf_args(m, buf, 0x17_56BE, &[m.r32(0x17_D1EA)])?;
    let len = strlen(m, buf);
    m.w8(buf.wrapping_add(len).wrapping_add(1), 0);
    if m.faulted() {
        return None;
    }
    let it = m.r32(ITEM);
    h.call(m, 0x8_C566, &[it, 0x17]);
    h.call(m, 0x3_EC2A, &[buf, 2]);
    Some(())
}

/// Run the routine at `addr` (a button's handler, its number `arg`, or a
/// pick handler, the entry's index): None when `addr` isn't one of these
/// or where the original faults.
pub fn run(m: &mut Machine, h: &mut impl MakerHooks, addr: u32, arg: u32) -> Option<()> {
    match addr {
        0x5_68B1 => drop_row(m, 0),
        0x5_6B88 => drop_row(m, 1),
        0x5_6B40 => type_button(m, h, false)?,
        0x5_6E5C => type_button(m, h, true)?,
        0x5_6EA7 => drop_item(m, h),
        0x5_6EF0 => make(m, h)?,
        0x5_8679 => next_items(m),
        0x5_86AF => choose_item(m, h, arg),
        0x5_681F => name_item(m, h)?,
        POSITIVE_SUB => positive_param(m, arg),
        POSITIVE_TYPE => choose_type(m, h, arg, false)?,
        NEGATIVE_SUB => negative_param(m, h, arg)?,
        NEGATIVE_TYPE => choose_type(m, h, arg, true)?,
        _ => return None,
    }
    Some(())
}

/// Is `addr` one of the routines `run` takes?
pub fn handles(addr: u32) -> bool {
    ROUTINES.contains(&addr)
}
