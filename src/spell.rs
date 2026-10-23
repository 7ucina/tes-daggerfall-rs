//! Spell rules from spells.c and runspell.c: the spell-point cost of a
//! spell, the saving throw against it, and the lookups of active spells on
//! an object.
//!
//! Spell record (59h bytes; an active spell object holds a copy at +47h):
//!   00 + 2n  effect n type (FF = none), 01 + 2n its subtype (FF = none)
//!   06       element (saving throw; its flags byte at 185C3A)
//!   07       target kind (0 caster only, 3 lands on its caster unchecked;
//!            index of the cost multiplier word at 17B235)
//!   0E + 3n  duration: base, plus, per levels
//!   17 + 3n  chance: base, plus, per levels
//!   20 + 5n  magnitude: base min, base max, plus min, plus max, per levels
//!   (all signed bytes)
//!   48 (+8Fh in the object) caster kind; 49 (+90h) spell id
//!   50 + 2n  (word) effect n parameter; 56 + n effect n chance byte
//! Objects: +00 kind (9 = active spell), +37 next sibling, +3F first child.
//! Effect costs: 17B202[type] picks one of seven formulas (3937B..3988A);
//! 17AF6B[type*12 + subtype] indexes eight-byte factor sets at 17AE13
//! (four words f0..f3, copied to 19961C); the school of a type is
//! 17A84C[type], its skill 185C34[school] (skill value at block 9Dh+6*skill).

use crate::cstring::memcpy_mc;
use crate::heap::mc_call;
use crate::machine::Machine;
use crate::random::range;

/// Object list links.
const CHILD: u32 = 0x3F;
const NEXT: u32 = 0x37;
const ACTIVE_SPELL: u8 = 9;

/// The object and slot find_effect last matched.
pub const FOUND_OBJECT: u32 = 0x19_5B50;
pub const FOUND_SLOT: u32 = 0x19_5F30;
/// Spell record the cost formulas read.
pub const COST_RECORD: u32 = 0x17_8A0A;
/// The effect's four cost factors, copied in by spell_cost.
pub const FACTORS: u32 = 0x19_961C;
/// Saving throw modifier added to every throw.
pub const SAVE_BONUS: u32 = 0x18_DDD8;

const KIND: u32 = 0x17_B202;
const FACTOR_INDEX: u32 = 0x17_AF6B;
const FACTOR_SETS: u32 = 0x17_AE13;
const SCHOOL: u32 = 0x17_A84C;
const SCHOOL_SKILL: u32 = 0x18_5C34;
const ELEMENT_MULT: u32 = 0x17_B235;
/// "spells.c", for the memory checker's call-site note.
const SPELLS_C: u32 = 0x17_0B13;

/// 5B772: the active spell on `obj` with spell id `id` (and caster kind
/// `kind` when nonzero), or 0.
pub fn has_effect(m: &Machine, obj: u32, id: u32, kind: u32) -> u32 {
    let mut p = m.r32(obj + CHILD);
    while p != 0 {
        if m.r8(p) == ACTIVE_SPELL {
            let pid = m.r8(p + 0x90) as u32;
            if kind != 0 && pid == id && m.r8(p + 0x8F) as u32 == kind {
                return p;
            }
            if kind == 0 && pid == id {
                return p;
            }
        }
        p = m.r32(p + NEXT);
    }
    0
}

/// 5B905: the first active spell on `obj` with an effect of type `effect`;
/// returns its record (object + 47h) or 0. Stores the effect's chance byte
/// at `chance` and its parameter word at `param` (when nonzero), and the
/// object and slot in FOUND_OBJECT / FOUND_SLOT.
pub fn find_effect(m: &mut Machine, obj: u32, effect: u32, chance: u32, param: u32) -> u32 {
    let mut p = m.r32(obj + CHILD);
    while p != 0 {
        if m.r8(p) == ACTIVE_SPELL {
            let rec = p + 0x47;
            for n in 0..3 {
                if m.r8(rec + 2 * n) as u32 == effect {
                    if chance != 0 {
                        let v = m.r8(rec + n + 0x56) as u32;
                        m.w32(chance, v);
                    }
                    if param != 0 {
                        let v = m.r16(rec + 2 * n + 0x50) as u32;
                        m.w32(param, v);
                    }
                    m.w32(FOUND_OBJECT, p);
                    m.w16(FOUND_SLOT, n as u16);
                    return rec;
                }
            }
        }
        p = m.r32(p + NEXT);
    }
    0
}

/// Signed byte of the cost record.
fn rb(m: &Machine, off: u32) -> i32 {
    m.r8(m.r32(COST_RECORD).wrapping_add(off)) as i8 as i32
}

/// Factor word k (signed).
fn f(m: &Machine, k: u32) -> i32 {
    m.r16(FACTORS + 2 * k) as i16 as i32
}

/// A formula's division; a zero divisor gives 0 (the game's divide-error
/// handler, `random::div0`). An Option so the formulas keep their shape.
fn div(a: i32, b: i32) -> Option<i32> {
    Some(crate::random::div0(a, b))
}

/// (a + b) / 2 rounding toward zero, as the compiler's sar/sub/sar.
fn half(a: i32) -> i32 {
    a.wrapping_sub(a >> 31) >> 1
}

fn low16(v: i32) -> i32 {
    v as i16 as i32
}

/// 3937B..3988A: the effect's cost by formula `kind` (1-7) for the effect
/// in FOUND_SLOT. Arithmetic keeps only 16 bits, as the original does.
pub(crate) fn cost_formula(m: &Machine, kind: u8) -> Option<i32> {
    let s = m.r16(FOUND_SLOT) as i16 as i32 as u32;
    let d = |o: u32| rb(m, 3u32.wrapping_mul(s).wrapping_add(o));
    let g = |o: u32| rb(m, 5u32.wrapping_mul(s).wrapping_add(o));
    let duration = |m: &Machine| -> Option<i32> {
        Some(f(m, 0).wrapping_mul(d(0xE)).wrapping_add(f(m, 1).wrapping_mul(div(d(0xF), d(0x10))?)))
    };
    let v = match kind {
        // duration and chance
        1 => duration(m)?
            .wrapping_add(d(0x17).wrapping_mul(f(m, 2)))
            .wrapping_add(f(m, 3).wrapping_mul(div(d(0x18), d(0x19))?)),
        // duration and magnitude
        2 => duration(m)?
            .wrapping_add(f(m, 2).wrapping_mul(half(g(0x20) + g(0x21))))
            .wrapping_add(f(m, 3).wrapping_mul(div(half(g(0x23) + g(0x22)), g(0x24))?)),
        // duration only
        3 => duration(m)?,
        // chance only
        4 => f(m, 0).wrapping_mul(d(0x17)).wrapping_add(f(m, 1).wrapping_mul(div(d(0x18), d(0x19))?)),
        // magnitude only
        5 => half(g(0x20) + g(0x21))
            .wrapping_mul(f(m, 0))
            .wrapping_add(f(m, 1).wrapping_mul(div(half(g(0x23) + g(0x22)), g(0x24))?)),
        // magnitude and duration; its halves floor (a plain sar)
        6 => {
            let acc = f(m, 2)
                .wrapping_mul((g(0x20) + g(0x21)) >> 1)
                .wrapping_add(((g(0x22) + g(0x23)) >> 1).wrapping_mul(div(f(m, 3), g(0x24))?));
            let acc = low16(acc).wrapping_add(d(0xE).wrapping_mul(f(m, 0)));
            low16(acc).wrapping_add(div(f(m, 1).wrapping_mul(d(0xF)), d(0x10))?)
        }
        // magnitude scaled by duration
        7 => {
            let acc = div(half(g(0x22) + g(0x23)), g(0x24))?.wrapping_mul(f(m, 1));
            let acc = low16(acc).wrapping_add(f(m, 0).wrapping_mul(half(g(0x20) + g(0x21))));
            div(d(0xE).wrapping_mul(low16(acc)), d(0xF))?
        }
        _ => return None,
    };
    Some(low16(v))
}

/// 3A0C0: spell points to cast the spell `record` for the caster whose
/// block is `caster`: each effect's cost formula, scaled by (110 - school
/// skill)%, plus one per effect type 33h and up, times the element's
/// multiplier / 2, at least 5 (a zero per-levels byte divides to 0, by
/// the game's divide-error handler). None where its formula dispatch
/// leaves the seven formulas (types whose kind byte is 0 or above 7).
pub fn spell_cost(m: &mut Machine, record: u32, caster: u32) -> Option<i32> {
    let saved = m.r16(FOUND_SLOT);
    m.w32(COST_RECORD, record);
    let mut total: i32 = 0;
    for n in 0..3u32 {
        let ty = m.r8(record + 2 * n);
        if ty == 0xFF {
            continue;
        }
        m.w16(FOUND_SLOT, n as u16);
        let sub = m.r8(record + 2 * n + 1);
        let (index, line) = if sub == 0xFF {
            (ty as u32 * 12, 0x696)
        } else {
            (sub as u32 + ty as u32 * 12, 0x694)
        };
        // A1023, the checked memcpy
        mc_call(m, 8, line, SPELLS_C);
        let src = FACTOR_SETS + 8 * m.r8(FACTOR_INDEX + index) as u32;
        memcpy_mc(m, FACTORS, src, 8);
        if ty >= 0x33 {
            total = total.wrapping_add(1);
        }
        let kind = m.r8(KIND + ty as u32);
        let cost = cost_formula(m, kind)?;
        let skill = m.r8(SCHOOL_SKILL + m.r8(SCHOOL + ty as u32) as u32) as u32;
        let value = m.r16(caster.wrapping_add(skill * 6 + 0x9D)) as i16 as i32;
        total = total.wrapping_add((0x6E - value).wrapping_mul(cost) / 100);
    }
    m.w16(FOUND_SLOT, saved);
    let mult = m.r16(ELEMENT_MULT + 2 * m.r8(record + 7) as u32) as i16 as i32;
    Some((mult.wrapping_mul(total) >> 1).max(5))
}

/// 8ADC3: the saving throw of the target whose block is `target` against
/// element `element` (flags `flags` against the resistance bytes at
/// `resist`, which may be 0), with `modifier` added. Returns the share of
/// the effect that lands: 0, 100, or 5 points per point the roll falls
/// short of the chance inside its last 20.
pub fn saving_throw(m: &mut Machine, element: u32, flags: u32, target: u32, resist: u32, modifier: u32) -> u32 {
    let mask = m.r32(0x18_7FC6u32.wrapping_add(element.wrapping_mul(4)));
    if mask & m.r32(target + 0x89) != 0 {
        let immunity = m.r8(target.wrapping_add(element).wrapping_add(0x22B)) as i32;
        if range(m, 1, 100).unwrap() <= immunity {
            return 0;
        }
    }
    let mut chance: i32 = 0x32;
    if resist != 0 {
        if flags & m.r8(resist + 1) as u32 != 0 {
            return 0;
        }
        if flags & m.r8(resist + 3) as u32 != 0 {
            return 100;
        }
        if flags & m.r8(resist + 2) as u32 != 0 {
            chance >>= 1;
        }
        if flags & m.r8(resist) as u32 != 0 {
            chance += chance >> 1;
        }
    }
    chance = chance.wrapping_add(modifier as i32).wrapping_add(m.r32(SAVE_BONUS) as i32);
    if element == 1 && m.r8(target + 0x43) == 2 {
        chance = chance.wrapping_add(0x1E);
    }
    if element == 4 && m.r8(target + 0x43) == 0 {
        chance = chance.wrapping_add(0x1E);
    }
    chance = chance.clamp(5, 0x5F);
    let roll = range(m, 1, 100).unwrap();
    if roll > chance {
        100
    } else if chance - 20 > roll {
        0
    } else {
        ((roll - chance).wrapping_neg() * 5) as u32
    }
}

/// Game time in minutes.
pub const GAME_TIME: u32 = 0x19_5BF4;
/// 1 where the sky is seen (outdoors).
pub const OUTDOORS: u32 = 0x17_89FA;

/// 4B192: daytime (minute of day 360..=1080) under the open sky.
pub fn in_sunlight(m: &Machine) -> bool {
    let minute = m.r32(GAME_TIME) % 0x5A0;
    (0x168..=0x438).contains(&minute) && m.r8(OUTDOORS) == 1
}

/// What a landing spell reaches outside the rules.
pub trait SpellHooks {
    /// 7CBA1: show a message (absorbed, reflected, resisted).
    fn message(&mut self, m: &mut Machine, text: u32);
}

/// find_effect as 5B408 calls it, with the chance going to its stack
/// word: the effect's chance byte when found.
fn effect_chance(m: &mut Machine, obj: u32, effect: u32) -> Option<u32> {
    let rec = find_effect(m, obj, effect, 0, 0);
    (rec != 0).then(|| m.r8(rec + m.r16(FOUND_SLOT) as u32 + 0x56) as u32)
}

/// 5B408: whether the active spell object `spell` lands on the object at
/// [target_ptr], as the share of it that does (0-100, or the saving
/// throw's partial value). Absorption (the target's flag bit 2 at block
/// 8Ah, or the record byte at block 239h: bit 4 always, bit 2 out of the
/// sun, bit 1 in it) adds the spell's cost to the target's spell points if
/// they stay under the maximum; reflection (flag bit 4) turns it back on
/// the caster by rewriting [target_ptr]; resistance (flag bit 8) stops it;
/// then the saving throw on the record's element (byte 6), 5 points per
/// level of difference. Spells of target kind (byte 7) 0, and kind 3 on
/// their own caster, land fully.
///
/// The reflection and resistance chances come from a stack word only
/// find_effect or the absorption roll writes: without either, the original
/// reads whatever was there; `stale` stands for it (kept).
pub fn spell_lands(m: &mut Machine, h: &mut impl SpellHooks, spell: u32, target_ptr: u32, stale: u32) -> Option<u32> {
    let rec = spell + 0x47;
    if m.r8(rec + 7) == 0 {
        return Some(100);
    }
    if m.r32(spell + 0x2F) == m.r32(target_ptr) && m.r8(rec + 7) == 3 {
        return Some(100);
    }
    let mut block = m.r32(target_ptr) + 0x47;
    let mut resist = block + 0x230;
    let mut chance = stale;
    let bits = m.r8(resist + 9);
    let absorbs = m.r8(block + 0x8A) & 2 != 0;
    let attempt = absorbs
        || bits & 4 != 0
        || (bits & 2 != 0 && !in_sunlight(m))
        || (bits & 1 != 0 && in_sunlight(m));
    'absorb: {
        if !attempt {
            break 'absorb;
        }
        if absorbs {
            chance = match effect_chance(m, m.r32(target_ptr), 0x14) {
                Some(c) => c,
                None => m.r8(block + 0x81) as u32 + 0x19,
            };
            if range(m, 1, 100).unwrap() > chance as i32 {
                break 'absorb;
            }
        }
        let cost = spell_cost(m, rec, block)?;
        let points = m.r16(block + 0x8D) as i16 as i32;
        if cost.wrapping_add(points) > m.r16(block + 0x8F) as i16 as i32 {
            break 'absorb;
        }
        m.w16(block + 0x8D, (points as u16).wrapping_add(cost as u16));
        h.message(m, 0x17_5858);
        return Some(0);
    }
    if m.r8(block + 0x8A) & 4 != 0 {
        if let Some(c) = effect_chance(m, m.r32(target_ptr), 0x15) {
            chance = c;
        }
        if range(m, 1, 100).unwrap() <= chance as i32 {
            let caster = m.r32(spell + 0x2F);
            m.w32(target_ptr, caster);
            block = caster + 0x47;
            resist = block + 0x230;
            h.message(m, 0x17_586C);
        }
    }
    if m.r8(block + 0x8A) & 8 != 0 {
        if let Some(c) = effect_chance(m, m.r32(target_ptr), 0x16) {
            chance = c;
        }
        if range(m, 1, 100).unwrap() <= chance as i32 {
            h.message(m, 0x17_5881);
            return Some(0);
        }
    }
    let element = m.r8(rec + 6) as u32;
    let flags = m.r8(0x18_5C3A + element) as u32;
    let diff = (m.r8(m.r32(spell + 0x2F) + 0xC8) as i32 - m.r8(block + 0x81) as i32).wrapping_neg() * 5;
    Some(saving_throw(m, element, flags, block, resist, diff as u32))
}
