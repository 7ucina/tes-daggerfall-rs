//! A creature's armour values by body part (4D195 with 4CFA7 and 4CF37):
//! what the doll's numbers and the to-hit roll read from the block's
//! +44h..+4Ah (combat.rs).
//!
//! A part's value starts at 100 and goes down by what covers it: the
//! item in the part's slot (the slot of a part is the byte at 18513E +
//! part, its item the block's +16Fh dword of that slot), the shield
//! [+1C3h] when it guards the part (a shield's kind +22h - 7, 0..3, picks
//! a row of four parts at 18512E; it takes (row + 1) * 5), and the first
//! equipped item with an enchantment 0Ch (-25) or 18h (+25) among its ten
//! (+43h, -1 ended). Clamped to -100..100.

use crate::machine::Machine;

/// The slot each body part's armour is in (seven bytes).
const PART_SLOT: u32 = 0x18_513E;
/// The parts a shield guards: four bytes a row, rows by kind - 7.
const SHIELD_PARTS: u32 = 0x18_512E;
/// An armour item's value by its material (+36h), for plate (+37h 2).
const PLATE: u32 = 0x17_CF72;
/// Otherwise by its kind (+37h).
const BY_KIND: u32 = 0x18_5128;

/// 4CF37(item, its record +47h): what the item takes off a part: plate
/// (+37h 2) the word at 17CF72 by the material +36h, plus 2Dh; anything
/// else the word at 185128 by +37h. Both words signed.
pub fn item_value(m: &Machine, item: u32) -> i32 {
    let kind = m.r8(item + 0x37) as u32;
    if kind == 2 {
        let mat = m.r8(item + 0x36) as u32;
        m.r16(PLATE + 2 * mat) as i16 as i32 + 0x2D
    } else {
        m.r16(BY_KIND + 2 * kind) as i16 as i32
    }
}

/// 4CFA7(creature, part): the armour value of `part`.
pub fn part_value(m: &mut Machine, creature: u32, part: u32) -> i32 {
    let b = creature.wrapping_add(0x47);
    let slot_item = |m: &Machine, slot: u32| m.r32(b.wrapping_add(4 * slot).wrapping_add(0x16F));
    let mut v: i32 = 100;
    let slot = m.r8(PART_SLOT.wrapping_add(part)) as u32;
    let it = slot_item(m, slot);
    if it != 0 {
        v -= item_value(m, it.wrapping_add(0x47));
    }
    let shield = m.r32(b.wrapping_add(0x1C3));
    if shield != 0 {
        let s = shield.wrapping_add(0x47);
        if m.r16(s + 0x20) == 2 {
            let row = (m.r16(s + 0x22) as i32).wrapping_sub(7);
            if (0..=3).contains(&row) {
                for j in 0..4 {
                    if m.r8(SHIELD_PARTS + row as u32 * 4 + j) as u32 == part {
                        v -= (row + 1) * 5;
                        break;
                    }
                }
            }
        }
    }
    for i in 0..0x1B {
        let it = slot_item(m, i);
        if it == 0 {
            continue;
        }
        let e = it.wrapping_add(0x47);
        let ench = |m: &Machine, j: u32| m.r16(e.wrapping_add(4 * j).wrapping_add(0x43)) as i16 as i32;
        if ench(m, 0) == -1 {
            continue;
        }
        let mut found = false;
        let mut j = 0;
        // the word is read before the count is tested: the tenth too
        while !found && !m.faulted() {
            let w = ench(m, j);
            if w == -1 || j >= 10 {
                break;
            }
            if w == 0xC {
                v -= 0x19;
                found = true;
            } else if w == 0x18 {
                v += 0x19;
                found = true;
            }
            j += 1;
        }
        if found {
            break;
        }
    }
    v.clamp(-100, 100)
}

/// 4D195(creature): the seven parts' values into the block's +44h..+4Ah
/// (a byte each).
pub fn refresh(m: &mut Machine, creature: u32) -> Option<()> {
    m.guard(|m| {
        for part in 0..7 {
            let v = part_value(m, creature, part);
            m.w8(creature.wrapping_add(0x47 + 0x44 + part), v as u8);
        }
    })
}
