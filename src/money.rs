//! support.c's money: the player's gold, letters of credit, what can be
//! afforded and carried.
//!
//! Gold carried is the dword at player block +85h (object +CCh); letters
//! of credit are items (kind 2, group 1Bh, kind 2) anywhere in the
//! player's inventory tree, worth their value word +24h of the item block
//! (object +6Bh). An item weighs its +39h block dword; gold weighs one
//! unit per 100 coins.

use crate::machine::Machine;
use crate::object::{delete_tree, post_order, search};

/// The player object and its block.
pub const PLAYER_OBJ: u32 = 0x19_5AA0;
pub const PLAYER: u32 = 0x19_5BE0;
/// The walks' running total / amount still to take.
const TALLY: u32 = 0x19_5B84;
/// The letter found by 7F4DB.
const FOUND: u32 = 0x19_5AF4;
/// Objects queued for deletion (7D6EA/7D723): count and list.
const QUEUED: u32 = 0x19_5D68;
const QUEUE: u32 = 0x1A_51E8;
/// Carried weight being added up (4A3EC).
const WEIGHT: u32 = 0x19_5B54;
/// Containers whose contents weigh nothing (4 pointers), the wagon (whose
/// direct contents count only when 1962AE is set).
const WEIGHTLESS: u32 = 0x19_59EC;
const WAGON: u32 = 0x19_59E8;
const WAGON_COUNTS: u32 = 0x19_62AE;
/// Creature weights by monster number below 2Ch.
const CREATURE_WEIGHT: u32 = 0x18_42D9;

fn is_letter(m: &Machine, o: u32) -> bool {
    m.r8(o) == 2 && m.r16(o + 0x47 + 0x20) == 0x1B && m.r16(o + 0x47 + 0x22) == 2
}

/// 7F349 (and 7F558, which only calls it): gold carried plus the value of
/// every letter of credit.
pub fn wealth(m: &mut Machine) -> u32 {
    m.w32(TALLY, 0);
    let first = m.r32(m.r32(PLAYER_OBJ) + 0x3F);
    post_order(m, first, &mut |m, o| {
        if is_letter(m, o) {
            let v = m.r32(TALLY).wrapping_add(m.r32(o + 0x6B));
            m.w32(TALLY, v);
        }
        0
    });
    m.r32(TALLY).wrapping_add(m.r32(m.r32(PLAYER) + 0x85))
}

/// 7F394: a walk's visit: a letter of credit worth at least the tally is
/// kept as the one found (1); 0 for anything else.
pub fn covers(m: &mut Machine, o: u32) -> u32 {
    if is_letter(m, o) && m.r32(o + 0x6B) >= m.r32(TALLY) {
        m.w32(FOUND, o);
        1
    } else {
        0
    }
}

/// 7F41F: a walk's visit spending a letter of credit against the tally:
/// one worth more pays it all (the rest left on it), one worth less is
/// queued for deletion and its worth taken off the tally. Always 0.
pub fn pay(m: &mut Machine, o: u32) -> u32 {
    let left = m.r32(TALLY);
    if m.r8(o) == 2 && left != 0 && is_letter(m, o) {
        let v = m.r32(o + 0x6B);
        if v > left {
            m.w32(o + 0x6B, v.wrapping_sub(left));
            m.w32(TALLY, 0);
        } else {
            queue_delete(m, o);
            m.w32(TALLY, left.wrapping_sub(v));
        }
    }
    0
}

/// 7F4DB: the first letter of credit in the player's inventory worth at
/// least `gold` (7F394 through the search 8E55F); the one found before
/// stands when none is.
pub fn letter_for(m: &mut Machine, gold: u32) -> u32 {
    m.w32(TALLY, gold);
    let first = m.r32(m.r32(PLAYER_OBJ) + 0x3F);
    search(m, first, &mut |m, o| covers(m, o));
    m.r32(FOUND)
}

/// 7F2A8: 1 if the wealth reaches `gold` (signed).
pub fn can_afford(m: &mut Machine, gold: u32) -> u32 {
    ((wealth(m) as i32) >= gold as i32) as u32
}

/// 7D6EA: queue `o` for deletion (0 is ignored).
pub fn queue_delete(m: &mut Machine, o: u32) {
    if o != 0 {
        let n = m.r32(QUEUED);
        m.w32(QUEUED, n.wrapping_add(1));
        m.w32(QUEUE.wrapping_add(n.wrapping_mul(4)), o);
    }
}

/// 7D723: delete the queued objects. A letter queued after one it was
/// stored inside is deleted twice: the second walk follows the freed
/// block's stale links, and where those lead past the address space the
/// original faults - the Machine's panic on that same read becomes None.
pub fn flush_deletes(m: &mut Machine) -> Option<()> {
    let mut i = 0;
    while (i as i32) < m.r32(QUEUED) as i32 {
        let o = m.r32(QUEUE + 4 * i);
        // a twice-deleted letter's stale links can run past the address
        // space, where the original faults
        m.guard(|m| delete_tree(m, o))??;
        i += 1;
    }
    m.w32(QUEUED, 0);
    Some(())
}

/// 7F1E3: take `gold` from the player: from the gold carried if it is
/// enough; else from one letter of credit worth at least as much; else
/// from the letters in order (spent ones deleted), the rest from the gold
/// carried, never below 0.
pub fn take_gold(m: &mut Machine, gold: u32) -> Option<()> {
    let block = m.r32(PLAYER);
    let carried = m.r32(block + 0x85);
    if carried >= gold {
        m.w32(block + 0x85, carried.wrapping_sub(gold));
        return Some(());
    }
    m.w32(FOUND, 0);
    let letter = letter_for(m, gold);
    if letter != 0 {
        m.w32(letter + 0x6B, m.r32(letter + 0x6B).wrapping_sub(gold));
        return Some(());
    }
    m.w32(QUEUED, 0);
    m.w32(TALLY, gold);
    let first = m.r32(m.r32(PLAYER_OBJ) + 0x3F);
    // spend the letters in turn
    search(m, first, &mut |m, o| pay(m, o));
    flush_deletes(m)?;
    let left = m.r32(TALLY);
    if left != 0 {
        let block = m.r32(PLAYER);
        let g = m.r32(block + 0x85).wrapping_sub(left);
        m.w32(block + 0x85, g);
        if (g as i32) < 0 {
            m.w32(block + 0x85, 0);
        }
    }
    Some(())
}

/// 7F638: the player loses all gold carried and every letter of credit.
pub fn lose_all(m: &mut Machine) -> Option<()> {
    let block = m.r32(PLAYER);
    m.w32(block + 0x85, 0);
    let first = m.r32(m.r32(PLAYER_OBJ) + 0x3F);
    let mut failed = false;
    post_order(m, first, &mut |m, o| {
        if is_letter(m, o) && delete_tree(m, o).is_none() {
            failed = true;
        }
        0
    });
    (!failed).then_some(())
}

/// 4A282: add an item's weight to the tally unless it sits in a
/// weightless container (any ancestor among the four at 1959EC), or
/// directly in the wagon while wagon contents don't count. A gold pile
/// (1Ch/0) weighs value/100; an item enchanted with a type-0Bh effect
/// weighs 1 and a type-17h one 4 x weight (at least 20) - the first such
/// of its ten enchantments; anything else its weight.
fn weigh(m: &mut Machine, o: u32) {
    if m.r8(o) != 2 {
        return;
    }
    let b = o + 0x47;
    if m.r16(b + 0x20) == 0x17 {
        return;
    }
    let mut a = m.r32(o + 0x43);
    while a != 0 && !(0..4).any(|i| m.r32(WEIGHTLESS + 4 * i) == a) {
        a = m.r32(a + 0x43);
    }
    if a != 0 {
        return;
    }
    if m.r8(WAGON_COUNTS) == 0 && m.r32(o + 0x43) == m.r32(WAGON) {
        return;
    }
    let add = |m: &mut Machine, v: u32| {
        let t = m.r32(WEIGHT).wrapping_add(v);
        m.w32(WEIGHT, t);
    };
    if m.r16(b + 0x20) == 0x1C && m.r16(b + 0x22) == 0 {
        let v = m.r32(b + 0x24) / 100;
        add(m, v);
        return;
    }
    if m.r16(b + 0x43) as i16 != -1 {
        for i in 0..10 {
            let t = m.r16(b + 0x43 + 4 * i);
            if t == 0xB {
                add(m, 1);
                return;
            }
            if t == 0x17 {
                let w = (m.r32(b + 0x39) << 2) as i32;
                add(m, w.max(0x14) as u32);
                return;
            }
        }
    }
    let w = m.r32(b + 0x39);
    add(m, w);
}

/// 4A3EC: what `o` weighs with everything in it: the player adds the
/// gold carried at 100 coins a unit; a bundle of arrows (3/12h) its count
/// times its weight; a creature (kind 12h) its monster's weight (or 240
/// / 350 by sex for the people from 2Ch).
pub fn carried_weight(m: &mut Machine, o: u32) -> u32 {
    m.w32(WEIGHT, 0);
    let first = m.r32(o + 0x3F);
    post_order(m, first, &mut |m, x| {
        weigh(m, x);
        0
    });
    let t = m.r32(WEIGHT);
    if o == m.r32(PLAYER_OBJ) {
        return t.wrapping_add(m.r32(o + 0xCC) / 100);
    }
    match m.r8(o) {
        2 => {
            let b = o + 0x47;
            if m.r16(b + 0x20) == 3 && m.r16(b + 0x22) == 0x12 {
                t.wrapping_add((m.r8(b + 0x31) as u32).wrapping_mul(m.r32(b + 0x39)))
            } else if m.r16(b + 0x20) == 0x17 {
                t
            } else {
                weigh(m, o);
                m.r32(WEIGHT)
            }
        }
        0x12 => {
            let b = o + 0x47;
            let n = m.r8(b + 0x43) as u32;
            if n > 0x2B {
                t.wrapping_add(if m.r16(b + 0x40) & 1 != 0 { 0xF0 } else { 0x15E })
            } else {
                t.wrapping_add(m.r16(CREATURE_WEIGHT + 2 * n) as i16 as i32 as u32)
            }
        }
        _ => t,
    }
}

/// 801A4: how much the player can carry: STR x 1.5, x 1.25 (or x 1.5 with
/// a nonzero parameter) for the first equipped item enchanted with type 7.
pub fn carry_limit(m: &Machine) -> i32 {
    let p = m.r32(PLAYER);
    let s = m.r16(p + 0x20) as i16 as i32;
    let limit = (s >> 1) + s;
    for slot in 0..0x1B {
        let item = m.r32(p + 0x16F + 4 * slot);
        if item == 0 {
            continue;
        }
        let b = item + 0x47;
        for i in 0..10 {
            let t = m.r16(b + 0x43 + 4 * i) as i16;
            if t == -1 {
                break;
            }
            if t == 7 {
                let f = if m.r16(b + 0x45 + 4 * i) != 0 { 0x180 } else { 0x140 };
                return limit.wrapping_mul(f) / 256;
            }
        }
    }
    limit
}

/// 7F57B: 1 if the player can carry `gold` more coins: carried weight plus
/// gold/100 within four times the carry limit (signed).
pub fn can_carry(m: &mut Machine, gold: u32) -> u32 {
    let obj = m.r32(PLAYER_OBJ);
    let w = carried_weight(m, obj) as i32;
    let total = w.wrapping_add((gold as i32) / 100);
    (total <= carry_limit(m).wrapping_shl(2)) as u32
}
