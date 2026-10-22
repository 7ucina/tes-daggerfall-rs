//! potions.c: the potion maker's rules - choosing ingredients, matching
//! them against the recipes, and working out a potion from unknown ones.
//!
//! Recipe table at 180B3A: up to 64 records of 6Dh bytes (a record whose
//! name byte at +43h is 0 ends it):
//!   00  8 ingredient kinds (FEh = none)   0A  8 ingredient groups
//!   08  word value                        2F..  spell-like effect record
//!   43  name ("Stamina", ...)
//! The maker's state:
//!   1A9BBC  8 chosen ingredient objects (0 = free slot)
//!   1A9BDC  the ingredients on offer (objects), 1AA3E4 how many, 1AA3DC
//!           the first one shown (3 to a row, 12 shown)
//!   1A9BB4  per chosen slot: the ingredient's identity byte (item +41h)
//!   1A9BAC  per slot: its rarity (19626D); 1A9B8C its effect (195F28);
//!   1A9B94  its effect's second byte (19626E)
//!   1AA3EC  word: how many chosen
//! Ingredient objects: kind 2, item block at +47h: +20 group, +22 kind,
//! +2A flags (bit 0 = an ingredient).

use crate::character::memchr;
use crate::cstring::{memcpy_at, strcpy_at};
use crate::itemgen::{ItemHooks, item_of_kind};
use crate::machine::Machine;
use crate::object::{post_order, pre_order_open};

pub const CHOSEN: u32 = 0x1A_9BBC;
pub const OFFERED: u32 = 0x1A_9BDC;
pub const OFFERED_COUNT: u32 = 0x1A_A3E4;
pub const FIRST_SHOWN: u32 = 0x1A_A3DC;
pub const IDENTITY: u32 = 0x1A_9BB4;
pub const RARITY: u32 = 0x1A_9BAC;
pub const EFFECT: u32 = 0x1A_9B8C;
pub const EFFECT2: u32 = 0x1A_9B94;
pub const CHOSEN_COUNT: u32 = 0x1A_A3EC;
pub const RECIPES: u32 = 0x18_0B3A;
/// "potions.c", the file the checked memcpy/strcpy record.
const POTIONS_C: u32 = 0x17_6E94;
/// The port's stand-in for the original's stack: the item buffer the
/// recipe match fills, and the custom recipe's four 8-byte arrays.
pub const SCRATCH: u32 = 0x3E_8000;
const ITEM: u32 = SCRATCH;
const AMOUNT: u32 = SCRATCH + 0x100; // [ebp-4Ch]
const AUX: u32 = AMOUNT + 8; // [ebp-44h], written, never read
const SECOND: u32 = AMOUNT + 0x10; // [ebp-3Ch]
const KIND: u32 = AMOUNT + 0x18; // [ebp-34h]

/// 8EE48: the ingredient list scrolls up a row.
pub fn scroll_up(m: &mut Machine) {
    let f = m.r32(FIRST_SHOWN);
    if f != 0 {
        m.w32(FIRST_SHOWN, f.wrapping_sub(3));
    }
}

/// 8EE7A: down a row, while more than a screen (12) lies below.
pub fn scroll_down(m: &mut Machine) {
    let left = m.r32(OFFERED_COUNT).wrapping_sub(m.r32(FIRST_SHOWN)) as i32;
    if left > 0xC {
        m.w32(FIRST_SHOWN, m.r32(FIRST_SHOWN).wrapping_add(3));
    }
}

/// 8F94D: is an ingredient of `group`/`kind` among the chosen? (Both
/// compared as dwords against the item's words.)
pub fn chosen(m: &Machine, group: u32, kind: u32) -> u32 {
    for i in 0..8u32 {
        let obj = m.r32(CHOSEN + 4 * i);
        if obj != 0 {
            let item = obj.wrapping_add(0x47);
            if m.r16(item + 0x22) as u32 == kind && m.r16(item + 0x20) as u32 == group {
                return 1;
            }
        }
    }
    0
}

/// 8F89A: choose offered ingredient `n`: into the first free slot (the
/// search does not stop at 8), with its identity, rarity and effect bytes
/// from making the item of its group and kind.
pub fn choose(m: &mut Machine, h: &mut impl ItemHooks, n: u32) -> Option<()> {
    let mut i = 0u32;
    while m.r32(CHOSEN.wrapping_add(4 * i)) != 0 {
        i += 1;
    }
    let obj = m.r32(OFFERED.wrapping_add(n.wrapping_mul(4)));
    m.w32(CHOSEN + 4 * i, obj);
    let kind = m.r16(obj.wrapping_add(0x69)) as u32;
    let group = m.r16(obj.wrapping_add(0x67)) as u32;
    item_of_kind(m, h, group, kind, ITEM)?;
    m.w8(IDENTITY + i, m.r8(ITEM + 0x41));
    m.w8(RARITY + i, m.r8(0x19_626D));
    m.w8(EFFECT + i, m.r8(0x19_5F28));
    m.w8(EFFECT2 + i, m.r8(0x19_626E));
    Some(())
}

/// 8FCE7: do the chosen ingredients (identities at `ids`, rarities at
/// `rarities`; FEh = empty) make the recipe at `recipe`? Each wanted
/// ingredient adds its rarity to *out; each chosen one found among them
/// adds its own rarity to the total, each stray one subtracts it. A match
/// takes every wanted ingredient: then *out = (total - wanted)/2 + 5 (an
/// arithmetic halving), and the answer is whether that is 1 or more.
pub fn recipe_match(
    m: &mut Machine,
    h: &mut impl ItemHooks,
    recipe: u32,
    ids: u32,
    rarities: u32,
    out: u32,
) -> Option<u32> {
    m.w32(out, 0);
    let mut wanted = [0u8; 8];
    let mut left = 0i32;
    for i in 0..8u32 {
        let kind = m.r8(recipe + i) as i8 as i32;
        if kind == -2 {
            wanted[i as usize] = 0xFF;
        } else {
            let group = m.r8(recipe + 0xA + i) as i8 as i16 as u16 as u32;
            item_of_kind(m, h, group, kind as u32, ITEM)?;
            wanted[i as usize] = m.r8(ITEM + 0x41);
            let r = m.r8(0x19_626D) as u32;
            m.w32(out, m.r32(out).wrapping_add(r));
            left += 1;
        }
    }
    // memchr over the 8 wanted identities, which the original keeps on
    // its stack; the port keeps them in the scratch area
    let w = SCRATCH + 0x80;
    for (i, &b) in wanted.iter().enumerate() {
        m.w8(w + i as u32, b);
    }
    let mut total = 0i32;
    for i in 0..8u32 {
        let c = m.r8(ids + i);
        if c == 0xFE {
            continue;
        }
        let p = memchr(m, w, c, 8);
        let r = m.r8(rarities + i) as i32;
        if p == 0 {
            total = total.wrapping_sub(r);
        } else {
            total = total.wrapping_add(r);
            m.w8(p, 0xFF);
            left -= 1;
        }
    }
    if left != 0 {
        return Some(0);
    }
    let v = (total.wrapping_sub(m.r32(out) as i32) >> 1).wrapping_add(5);
    m.w32(out, v as u32);
    Some((v >= 1) as u32)
}

/// 90261: bubble-sort the `n` bytes at `a` into descending order, moving
/// the bytes at `b` and `c` along. Returns the last pass's number (`a`
/// when there is nothing to sort), which no caller uses.
pub fn sort3(m: &mut Machine, a: u32, b: u32, c: u32, n: u32) -> u32 {
    let n = n as i32;
    if n <= 1 {
        return a;
    }
    let mut pass = 1i32;
    let mut last = a;
    let mut swapped = true;
    while swapped {
        swapped = false;
        let mut i = 0i32;
        while n.wrapping_sub(pass) > i {
            let at = |p: u32| p.wrapping_add(i as u32);
            if m.r8(at(a)) < m.r8(at(a) + 1) {
                for arr in [a, b, c] {
                    let (x, y) = (m.r8(at(arr)), m.r8(at(arr) + 1));
                    m.w8(at(arr), y);
                    m.w8(at(arr) + 1, x);
                }
                swapped = true;
            }
            i += 1;
        }
        last = pass as u32;
        pass += 1;
    }
    last
}

/// 8FE48: a potion from ingredients that make no recipe: their effects
/// sorted strongest (rarity) first, equal effects merged (rarities added;
/// a run of three merges only the first pair), the three strongest kept
/// with the rest's rarity as a rival that weaker effects must exceed
/// ([a] halved beats [b] drops b and what follows). Writes the potion's
/// effect record at `rec` (named "Unknown Powers") and answers 1, or 0
/// when nothing survives. None for a chosen count beyond 0..8 (the
/// original's copies then run over its stack).
pub fn custom(m: &mut Machine, rec: u32) -> Option<u32> {
    let count = m.r16(CHOSEN_COUNT) as i16 as i32;
    if !(0..=8).contains(&count) {
        return None;
    }
    let n = count as u32;
    memcpy_at(m, KIND, EFFECT, n, POTIONS_C, 0x19A, 8);
    memcpy_at(m, AMOUNT, RARITY, n, POTIONS_C, 0x19B, 8);
    memcpy_at(m, SECOND, EFFECT2, n, POTIONS_C, 0x19C, 8);
    sort3(m, KIND, AMOUNT, SECOND, n);
    let mut count = count;
    let mut i = 0i32;
    while count - 1 > i {
        let iu = i as u32;
        if m.r8(KIND + iu) == m.r8(KIND + iu + 1) {
            let aux = m.r8(0x17_B1CF + m.r8(KIND + iu) as u32);
            m.w8(AUX + iu, aux);
            let sum = m.r8(AMOUNT + iu).wrapping_add(m.r8(AMOUNT + iu + 1));
            m.w8(AMOUNT + iu, sum);
            let rest = 8 - iu - 1;
            memcpy_at(m, KIND + iu, KIND + iu + 1, rest, POTIONS_C, 0x1A8, 4);
            memcpy_at(m, SECOND + iu, SECOND + iu + 1, rest, POTIONS_C, 0x1A9, 4);
            memcpy_at(m, AMOUNT + iu, AMOUNT + iu + 1, rest, POTIONS_C, 0x1AA, 4);
            count -= 1;
        }
        i += 1;
    }
    sort3(m, AMOUNT, KIND, SECOND, count as u32);
    let amount = |m: &Machine, k: u32| m.r8(AMOUNT + k) as i32;
    let mut rival = 0i32;
    if count > 3 {
        for k in 3..count {
            rival += amount(m, k as u32);
        }
        count = 3;
    }
    if count == 2 {
        if amount(m, 0) >> 1 > amount(m, 1) {
            count = 1;
            rival += amount(m, 1);
        }
    } else if count == 3 {
        if amount(m, 0) >> 1 > amount(m, 1) {
            count = 1;
            rival += amount(m, 1) + amount(m, 2);
        } else if amount(m, 1) >> 1 > amount(m, 2) {
            count = 2;
            rival += amount(m, 2);
        }
    }
    for k in 0..count {
        if amount(m, k as u32) <= rival {
            count = k;
            break;
        }
    }
    if count == 0 {
        return Some(0);
    }
    m.w8(rec + 6, 4);
    m.w8(rec + 7, 0);
    strcpy_at(m, rec + 0x2F, 0x17_6EEC, 0x19, POTIONS_C, 0x1E2);
    m.w8(rec + 4, 0xFF);
    m.w8(rec + 2, 0xFF);
    m.w8(rec, 0xFF);
    for k in 0..count as u32 {
        let kind = m.r8(KIND + k) as u32;
        let second = m.r8(SECOND + k) as u32;
        let flags = m.r8(0x17_A94B + second + kind * 0xC);
        m.w8(rec + 2 * k, kind as u8);
        m.w8(rec + 2 * k + 1, second as u8);
        if flags & 1 != 0 {
            for o in [0x10, 0xF, 0xE] {
                m.w8(rec + 3 * k + o, 1);
            }
        }
        if flags & 2 != 0 {
            m.w8(rec + 3 * k + 0x17, 0x46);
            m.w8(rec + 3 * k + 0x19, 1);
            m.w8(rec + 3 * k + 0x18, 1);
        }
        if flags & 4 != 0 {
            m.w8(rec + 5 * k + 0x20, 0xA);
            m.w8(rec + 5 * k + 0x22, 1);
            m.w8(rec + 5 * k + 0x21, 1);
        }
    }
    Some(1)
}

/// 8FC3A: does the player carry any ingredient? (A pre-order walk of the
/// inventory [[1959E4]+3Fh], not into closed containers.)
pub fn has_ingredients(m: &mut Machine) -> u32 {
    m.w32(OFFERED_COUNT, 0);
    let first = m.r32(m.r32(0x19_59E4).wrapping_add(0x3F));
    // 8FBE8
    pre_order_open(m, first, &mut |m, o| {
        if m.r8(o) == 2 && m.r16(o + 0x47 + 0x2A) & 1 != 0 {
            m.w32(OFFERED_COUNT, 1);
        }
        0
    });
    m.r32(OFFERED_COUNT)
}

/// What the recipe list does outside the rules.
pub trait RecipeHooks {
    /// 3EC2A: a notice ("You have no recipies.").
    fn notice(&mut self, m: &mut Machine, text: u32, arg: u32);
    /// 90426: show the one recipe.
    fn show(&mut self, m: &mut Machine, recipe: u32);
    /// 7D3CA: a list to pick from (null-terminated pointers).
    fn list(&mut self, m: &mut Machine, names: u32);
    /// 69938: a sound.
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32);
}

pub const RECIPE_COUNT: u32 = 0x19_5B84;
pub const RECIPE_ITEMS: u32 = 0x19_0BE4;
pub const RECIPE_NAMES: u32 = 0x19_0DE4;

/// 8F1B2: the recipes the player carries (items of group 1Bh, kind 4):
/// none - a notice; one - shown; more - a list of their names and a sound.
pub fn recipe_list(m: &mut Machine, h: &mut impl RecipeHooks) {
    m.w32(RECIPE_COUNT, 0);
    let first = m.r32(m.r32(0x19_5AA0).wrapping_add(0x3F));
    // 8F11D
    post_order(m, first, &mut |m, o| {
        if m.r8(o) == 2 && m.r16(o + 0x67) == 0x1B && m.r16(o + 0x69) == 4 {
            let n = m.r32(RECIPE_COUNT);
            m.w32(RECIPE_ITEMS.wrapping_add(n.wrapping_mul(4)), o + 0x47);
            m.w32(RECIPE_COUNT, n.wrapping_add(1));
            let name = RECIPES + 0x43 + m.r8(o + 0x78) as u32 * 0x6D;
            m.w32(RECIPE_NAMES.wrapping_add(n.wrapping_mul(4)), name);
        }
        0
    });
    match m.r32(RECIPE_COUNT) {
        0 => h.notice(m, 0x17_6EBA, 1),
        1 => {
            let r = m.r32(RECIPE_ITEMS);
            h.show(m, r);
        }
        n => {
            m.w32(RECIPE_NAMES.wrapping_add(n.wrapping_mul(4)), 0);
            h.list(m, RECIPE_NAMES);
            let src = m.r32(0x19_5AA4);
            h.sound(m, 0xCD, src, 100);
        }
    }
}

/// The matched recipe's rarity score (8FCE7's out-parameter, a local of
/// 8EEBC; never read after).
const SCORE: u32 = SCRATCH + 0x200;
/// The custom potion's effect record ("Unknown Powers").
pub const CUSTOM_RECORD: u32 = 0x19_6036;
const MIXED: u32 = 0x17_6E9E; // "Your potion has been mixed."
const WORLD: u32 = 0x19_5AC4;
const SOUND_AT: u32 = 0x19_5AA4;

/// 8EEBC: mix the chosen ingredients. The first recipe (of up to 64, to
/// an empty name) they match makes its potion: an item of group 1, kind
/// 1 under the world with the recipe's value (+6Bh) and number (+78h),
/// given to the player, carrying a kind-1Fh child with a copy of the
/// recipe record. Failing every recipe, a custom potion (8FE48) gets
/// value 0, number FFh and the "Unknown Powers" record copied to its
/// child's +5Bh. Either way a notice, a sound, and the chosen
/// ingredients deleted - for a recipe with no limit of 8, so a full
/// list runs on into the offered ingredients at 1A9BDC (kept bug).
/// None where the original faults.
pub fn mix(m: &mut Machine, h: &mut (impl ItemHooks + RecipeHooks)) -> Option<()> {
    let mut found = None;
    for i in 0..64u32 {
        let rec = RECIPES + i * 0x6D;
        if m.r8(rec + 0x43) == 0 {
            break;
        }
        if recipe_match(m, h, rec, IDENTITY, RARITY, SCORE)? != 0 {
            found = Some(i);
            break;
        }
    }
    let (value, number, src, dst, n, line) = match found {
        Some(i) => (m.r16(RECIPES + i * 0x6D + 8) as u32, i as u8, RECIPES + i * 0x6D, 0x47, 0x6D, 0x45),
        None => {
            if custom(m, CUSTOM_RECORD)? == 0 {
                return Some(());
            }
            (0, 0xFF, CUSTOM_RECORD, 0x5B, 0x59, 0x5E)
        }
    };
    m.guard(|m| -> Option<()> {
        let world = m.r32(WORLD);
        let obj = crate::object::create_child(m, world, 0, 0x6B)?;
        m.w8(obj, 2);
        m.w8(obj + 0x15, m.r8(obj + 0x15) | 1);
        item_of_kind(m, h, 1, 1, obj + 0x47)?;
        m.w32(obj + 0x6B, value);
        m.w8(obj + 0x78, number);
        crate::inventory::give_item(m, obj);
        let child = crate::object::create_child(m, obj, 0, 0x6D)?;
        m.w8(child, 0x1F);
        memcpy_at(m, child + dst, src, n, POTIONS_C, line, 4);
        h.notice(m, MIXED, 1);
        let at = m.r32(SOUND_AT);
        h.sound(m, 0xD0, at, 100);
        let mut k = 0u32;
        loop {
            let slot = CHOSEN.wrapping_add(k.wrapping_mul(4));
            let o = m.r32(slot);
            if o == 0 || (found.is_none() && k >= 8) || m.faulted() {
                break;
            }
            crate::object::delete_tree(m, o)?;
            m.w32(slot, 0);
            k = k.wrapping_add(1);
        }
        Some(())
    })?
}
