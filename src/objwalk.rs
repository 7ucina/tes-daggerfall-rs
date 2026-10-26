//! Small object routines the Engine reached only by address
//! (wholeframe-5's defaults inventory):
//! - 8E3F7(first, routine): every object in the list from `first` (the
//!   next link +37h) and, before each, its children (+3Fh), depth first:
//!   the next link is read before the children are walked and before the
//!   routine runs on the object.
//! - 96ECC(obj): one item repaired by the strength [195B84] (8E3F7's
//!   routine for the ongoing repair effect): an item (kind 2) not of
//!   group 3/12h, unidentified (+43h = -1) unless the cheat [195DBC] is
//!   set, gains the strength in condition (+2Ch) up to its maximum
//!   (+2Eh), unsigned; the strength is then spent (0).
//! - 7E31C(obj): an object shown from now: its +13h word the clock
//!   [1343C0] / 32 (arithmetic), its +17h word 0.
use crate::machine::Machine;

/// The repair's strength left this turn.
pub const REPAIR: u32 = 0x19_5B84;
/// The cheat that repairs unidentified items too.
const CHEAT: u32 = 0x19_5DBC;
const CLOCK: u32 = 0x13_43C0;

/// How deep the walk's children go, and how many objects it visits,
/// before it counts as the original running away round a cycle (a list
/// that leads back into itself loops for ever; a child that holds its
/// parent recurses until the stack is gone): a bound stop. Real trees are
/// a few levels deep.
pub const WALK_DEPTH: u32 = 4096;
pub const WALK_STEPS: u32 = 0x10000;

/// 7E31C: `obj` shown from now.
pub fn show(m: &mut Machine, obj: u32) {
    let t = (m.r32(CLOCK) as i32) >> 5;
    m.w16(obj.wrapping_add(0x13), t as u16);
    m.w16(obj.wrapping_add(0x17), 0);
}

/// 96ECC: the item `obj` repaired by [195B84] (and the strength spent).
pub fn repair_one(m: &mut Machine, obj: u32) {
    if m.r8(obj) != 2 || m.r32(REPAIR) == 0 {
        return;
    }
    let b = obj.wrapping_add(0x47);
    if m.r16(b.wrapping_add(0x20)) == 3 && m.r16(b.wrapping_add(0x22)) == 0x12 {
        return;
    }
    if m.r16(b.wrapping_add(0x43)) as i16 != -1 && m.r32(CHEAT) == 0 {
        return;
    }
    let max = m.r16(b.wrapping_add(0x2E));
    if m.r16(b.wrapping_add(0x2C)) == max {
        return;
    }
    let v = m.r16(b.wrapping_add(0x2C)).wrapping_add(m.r16(REPAIR));
    m.w16(b.wrapping_add(0x2C), v);
    if v > m.r16(b.wrapping_add(0x2E)) {
        m.w16(b.wrapping_add(0x2C), m.r16(b.wrapping_add(0x2E)));
    }
    m.w32(REPAIR, 0);
}

/// 8E3F7: `routine` on every object from `first` and their children.
/// None where the original faults, or at the bound (a cycle).
pub fn walk(m: &mut Machine, first: u32, routine: &mut impl FnMut(&mut Machine, u32) -> Option<()>) -> Option<()> {
    let mut steps = 0u32;
    walk_at(m, first, routine, 0, &mut steps)
}

fn walk_at(
    m: &mut Machine,
    first: u32,
    routine: &mut impl FnMut(&mut Machine, u32) -> Option<()>,
    depth: u32,
    steps: &mut u32,
) -> Option<()> {
    let mut o = first;
    while o != 0 {
        *steps += 1;
        if depth > WALK_DEPTH || *steps > WALK_STEPS {
            m.bound_stop();
            return None;
        }
        let next = m.r32(o.wrapping_add(0x37));
        let child = m.r32(o.wrapping_add(0x3F));
        if m.faulted() {
            return None;
        }
        if child != 0 {
            walk_at(m, child, routine, depth + 1, steps)?;
        }
        routine(m, o)?;
        if m.faulted() {
            return None;
        }
        o = next;
    }
    Some(())
}
