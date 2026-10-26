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

/// 8523E(kind, n, variant): the model id for 85163, kind x 100 + n +
/// variant << 17; kind 4's n 2Eh/2Fh is the day's (2Eh while [196280])
/// or the night's (2Fh).
pub fn model_id(m: &Machine, kind: u32, n: u32, variant: u32) -> u32 {
    let mut n = n;
    if kind == 4 && (n == 0x2E || n == 0x2F) {
        n = if m.r8(0x19_6280) != 0 { 0x2E } else { 0x2F };
    }
    (variant << 17).wrapping_add(n.wrapping_add(kind.wrapping_mul(0x64)))
}

/// The bank's list of the houses and ships on offer: up to 14h entries of
/// 14h bytes from 1A3FAC, [1A41F3] of them.
const TARGETS: u32 = 0x1A_3FAC;
const TARGETS_N: u32 = 0x1A_41F3;

/// 6B7EE(obj), 8E3F7's routine for the bank: a building object (kind
/// 2Bh, with children) whose location record ([[195BDC] + 2Bh] + 1Ah x
/// its +1Bh word) has its id (+14h) and a sale flag (+18h = 1) is listed:
/// the block (+47h), the record, the id, the block's first part's +34h,
/// and 5 x the greatest +0Ch of its parts' models (8523E on each part's
/// word +0, byte +2, the region's climate class + 4 x [19627B]; the
/// model kept at the part's +4).
pub fn bank_target(
    m: &mut Machine,
    obj: u32,
    model: &mut impl FnMut(&mut Machine, u32, u32, u32) -> Option<u32>,
) -> Option<()> {
    if m.r8(obj) != 0x2B || m.r32(obj.wrapping_add(0x3F)) == 0 || m.r8(TARGETS_N) == 0x14 {
        return Some(());
    }
    let rec = m
        .r32(m.r32(0x19_5BDC).wrapping_add(0x2B))
        .wrapping_add((m.r16(obj.wrapping_add(0x1B)) as u32).wrapping_mul(0x1A));
    if m.r32(obj.wrapping_add(0x1F)) != m.r32(rec.wrapping_add(0x14)) || m.r8(rec.wrapping_add(0x18)) != 1 {
        return Some(());
    }
    let e = (m.r8(TARGETS_N) as u32).wrapping_mul(0x14);
    let b = obj.wrapping_add(0x47);
    m.w32(TARGETS.wrapping_add(e), b);
    let mut part = m.r32(b.wrapping_add(5));
    m.w32(TARGETS.wrapping_add(4).wrapping_add(e), rec);
    m.w32(TARGETS.wrapping_add(0xC).wrapping_add(e), m.r32(obj.wrapping_add(0x1F)));
    m.w32(TARGETS.wrapping_add(0x10).wrapping_add(e), m.r32(part.wrapping_add(0x34)));
    let mut max = 0i32;
    let mut i = 0i32;
    while (m.r8(b) as i32) > i {
        if m.faulted() {
            return None;
        }
        let class = m.r8(0x19_5E2A + m.r8(0x19_6268) as u32) as u32;
        let variant = ((m.r8(0x19_627B) as u32) << 2).wrapping_add(class);
        let v = model(m, m.r16(part) as u32, m.r8(part.wrapping_add(2)) as u32, variant)?;
        m.w32(part.wrapping_add(4), v);
        let size = m.r32(m.r32(part.wrapping_add(4)).wrapping_add(0xC)) as i32;
        if size > max {
            max = size;
        }
        i += 1;
        part = part.wrapping_add(0x42);
    }
    m.w32(TARGETS.wrapping_add(8).wrapping_add(e), (max as u32).wrapping_mul(5));
    m.w8(TARGETS_N, m.r8(TARGETS_N).wrapping_add(1));
    Some(())
}
