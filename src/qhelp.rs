//! The five small routines past automap.c (from 290DD) that qcom.c's
//! interpreter (29958) hands its action types to:
//!   - 290DD, type 2Bh: is the action's object (slot 1, +2Fh) in the same
//!     building as the player? Sets slot 1's task to the answer;
//!   - 292C5, type 11h: the door of the building the action's object is in
//!     locked to the action's level (+2Bh) for its time (+3Ah) (7E3CD);
//!   - 295BE, type 9: now and then (+2Bh minutes apart, a chance of +38h in
//!     100) the action's creatures placed near the player, +16h's count of
//!     them (33764), +49h times;
//!   - 29670, type 57h: as 295BE but once a time, the chance +3Ah, and a
//!     kind-22h twin of the creature deleted first (8DA91, the sweep 7DC28
//!     after it when [187CA8] is set);
//!   - 297BA, type 46h: are slots 2-4's items (+11h) all carried by the
//!     player? Sets slot 1's task to the answer.
//!
//! Kept quirks: 290DD reads the kind of the object its walk stopped at even
//! when the walk ran out (address 0). 297BA reads the item's +33h before
//! testing for the allocator's fill 96969696h. Walks up the parents (+43h)
//! that go round run on in the original (a hang line); the port stops after
//! `CHAIN_STEPS` links.

use crate::keep::lock_door;
use crate::machine::Machine;
use crate::object::{CHAIN_STEPS, delete_tree};
use crate::qacts::place_creature;
use crate::qcom::{CLOCK, QcomHooks, set_slot};
use crate::qinit::building_record;
use crate::random::rand;

const PLAYER: u32 = 0x19_5AA4;
const CARRIED: u32 = 0x19_5AA0;
/// The sweep after a delete (29670) runs only with this byte set.
const SWEEP_ON: u32 = 0x18_7CA8;
const FILL: u32 = 0x9696_9696;

/// A building (kind 2Bh with +15h bit 0) or the world (kind 1).
fn building_or_world(m: &Machine, o: u32) -> bool {
    (m.r8(o) == 0x2B && m.r16(o.wrapping_add(0x15)) & 1 != 0) || m.r8(o) == 1
}

/// `o` and its parents (+43h) until `stop` says so or the walk runs out
/// (0); None (a bound stop) when the links go round.
fn up(m: &Machine, mut o: u32, stop: impl Fn(&Machine, u32) -> bool) -> Option<u32> {
    let mut steps = 0u32;
    while o != 0 && !stop(m, o) {
        o = m.r32(o.wrapping_add(0x43));
        steps += 1;
        if steps > CHAIN_STEPS {
            m.bound_stop();
            return None;
        }
    }
    Some(o)
}

/// 290DD, type 2Bh (see the module doc). `q` is the quest.
pub fn same_building(m: &mut Machine, q: u32, a: u32) -> Option<u32> {
    let _ = q;
    let o = m.r32(a.wrapping_add(0x2F));
    if o == 0 {
        return Some(0);
    }
    if m.r32(o.wrapping_add(0x33)) == 0 {
        set_slot(m, a, 1, 0);
        return Some(0);
    }
    // the twin's building (or a kind-2Fh place, or the world)
    let mut p = up(m, m.r32(o.wrapping_add(0x33)), |m, p| building_or_world(m, p) || m.r8(p) == 0x2F)?;
    let k = m.r8(p);
    if k != 0x2B && k != 0x2F && k != 1 {
        return Some(0);
    }
    let s = up(m, m.r32(m.r32(PLAYER).wrapping_add(0x43)), building_or_world)?;
    let k = m.r8(s);
    if k != 0x2B && k != 1 {
        return Some(0);
    }
    if m.r8(p) == 0x2F {
        p = m.r32(p.wrapping_add(0x43));
    }
    let same = (m.r32(s.wrapping_add(0x1F)) == m.r32(p.wrapping_add(0x1F))) as u32;
    set_slot(m, a, 1, same as u8);
    Some(same)
}

/// 292C5, type 11h (see the module doc).
pub fn lock(m: &mut Machine, a: u32) {
    let o = m.r32(a.wrapping_add(0x20));
    let t = m.r32(o.wrapping_add(0x33));
    if t == 0 {
        return;
    }
    let rec = building_record(m, t);
    if rec != 0 {
        let until = m.r32(CLOCK).wrapping_add(m.r32(a.wrapping_add(0x3A)));
        lock_door(m, rec, m.r8(a.wrapping_add(0x2B)), until);
    }
}

/// The time check 295BE and 29670 share: none left (+49h 0), or less than
/// +2Bh minutes since the last (+53h): false; else the time noted.
fn due(m: &mut Machine, a: u32) -> bool {
    if m.r32(a.wrapping_add(0x49)) == 0 {
        return false;
    }
    let now = m.r32(CLOCK);
    if now.wrapping_sub(m.r32(a.wrapping_add(0x53))) < m.r32(a.wrapping_add(0x2B)) {
        return false;
    }
    m.w32(a.wrapping_add(0x53), now);
    true
}

/// One fewer left (+49h), unless it is -1 (no end).
fn spend(m: &mut Machine, a: u32) {
    let n = m.r32(a.wrapping_add(0x49));
    if n != 0xFFFF_FFFF {
        m.w32(a.wrapping_add(0x49), n.wrapping_sub(1));
    }
}

/// 295BE, type 9 (see the module doc).
pub fn place_some(m: &mut Machine, h: &mut impl QcomHooks, a: u32) -> Option<()> {
    if !due(m, a) {
        return Some(());
    }
    let roll = rand(m) as i32 % 100;
    if roll > m.r16(a.wrapping_add(0x38)) as i16 as i32 {
        return Some(());
    }
    spend(m, a);
    let p = m.r32(a.wrapping_add(0x16));
    let mut i = 0i32;
    while (m.r8(p.wrapping_add(4)) as i32) > i {
        place_creature(m, h, a, 0)?;
        i += 1;
    }
    Some(())
}

/// 29670, type 57h (see the module doc).
pub fn place_one(m: &mut Machine, h: &mut impl QcomHooks, a: u32) -> Option<()> {
    if !due(m, a) {
        return Some(());
    }
    let x = m.r32(m.r32(a.wrapping_add(0x16)).wrapping_add(0xA));
    let t = m.r32(x.wrapping_add(0x33));
    if t != 0 {
        if m.r8(t) != 0x22 {
            return Some(());
        }
        delete_tree(m, t)?;
        if m.r8(SWEEP_ON) != 0 {
            h.call(m, 0x7_DC28, &[]);
        }
    }
    let roll = rand(m) as i32 % 100;
    if roll > m.r32(a.wrapping_add(0x3A)) as i32 {
        return Some(());
    }
    spend(m, a);
    place_creature(m, h, a, 0)
}

/// 297BA, type 46h (see the module doc). `q` is the quest.
pub fn all_carried(m: &mut Machine, q: u32, a: u32) -> Option<u32> {
    let _ = q;
    for k in 2..5 {
        let s = a.wrapping_add(k * 0xF);
        if m.r32(s.wrapping_add(0xD)) == 0xFFFF_FFFF {
            continue;
        }
        let p = m.r32(s.wrapping_add(0x11));
        if p == 0 || m.r32(p.wrapping_add(0x33)) == 0 || p == FILL {
            set_slot(m, a, 1, 0);
            return Some(0);
        }
        let p = m.r32(p.wrapping_add(0x33));
        if p == FILL {
            set_slot(m, a, 1, 0);
            return Some(0);
        }
        let carried = m.r32(CARRIED);
        let p = up(m, p, |m, p| p == m.r32(CARRIED))?;
        if p != carried {
            set_slot(m, a, 1, 0);
            return Some(0);
        }
    }
    set_slot(m, a, 1, 1);
    Some(1)
}
