//! jmem.c's check 6A319: main and the frame mark where they are with it
//! ([18DBFC] = the code), and while the debug checks are on ([187CAD]) it
//! checks the game's memory - XnGine's video buffer (A29BA, by address),
//! the quest maps' objects (6A1FD), the quest blocks' links (6A28A) and the
//! pool's block chain from [195E1C] - with the fatal box on each fault it
//! finds. (69F39, the pool's release, is worldbits.rs's `pool_done`.)

use crate::heap::mc_site;
use crate::machine::Machine;
use crate::object::{find_by_id, post_order};

pub trait JmemHooks {
    /// A29BA (the video buffer's check), by address.
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
    /// CE8D5(code) (XnGine's interrupt vectors checked, xninit.rs
    /// `vectors_check`; it shows its own fatal box): true when that box
    /// ended the game. By address unless the caller runs the port.
    fn xn_check(&mut self, m: &mut Machine, code: u32) -> bool {
        self.call(m, 0xC_E8D5, &[code]);
        false
    }
    /// The fatal box 50069 with `msg`: true when the game has ended (the
    /// caller stops).
    fn fatal(&mut self, m: &mut Machine, msg: u32) -> bool;
}

pub const MARK: u32 = 0x18_DBFC;
const CHECKS: u32 = 0x18_7CAD;
const JMEM_C: u32 = 0x17_5AD4;
const SCREEN: u32 = 0x14_3550;
const QUEST_MAPS: u32 = 0x19_59A8;
const WORLD: u32 = 0x19_5AC4;
const QUESTS: u32 = 0x19_5A00;
const POOL: u32 = 0x19_5E1C;
const POOL_SIZE: u32 = 0x1A_9B34;
const HEADER: u32 = 0x6969_6969;

/// 6A1FD: a quest map's object: one linked to a quest object (+33) that
/// isn't a kind-2 must find that object (by its id +1F) in the world, and
/// its own id (cleared for the search, then put back) must not be found
/// among the quest maps again.
fn map_object(m: &mut Machine, h: &mut impl JmemHooks, o: u32) -> bool {
    let link = m.r32(o + 0x33);
    if link != 0 && m.r8(o) != 2 {
        let id = m.r32(link + 0x1F);
        if find_by_id(m, m.r32(WORLD), id) == 0 && h.fatal(m, 0x17_5B1A) {
            return true;
        }
    }
    let id = m.r32(o + 0x1F);
    m.w32(o + 0x1F, 0);
    if find_by_id(m, m.r32(QUEST_MAPS), id) != 0 && h.fatal(m, 0x17_5B39) {
        return true;
    }
    m.w32(o + 0x1F, id);
    false
}

/// 6A28A: a quest's block (kind 0Eh): each of its +5F entries (18h bytes
/// from section 4 of the block at +47) whose object (+10) is set must
/// carry the quest's own id (+26).
fn quest_links(m: &mut Machine, h: &mut impl JmemHooks, o: u32) -> bool {
    if m.r8(o) != 0x0E {
        return false;
    }
    let mut e = crate::quest::section(m, o + 0x47, 4);
    let n = m.r16(o + 0x5F) as i16 as i32;
    let mut k = 0;
    while k < n {
        let obj = m.r32(e + 0x10);
        if obj != 0 && m.r8(o + 0x26) != m.r8(obj + 0x26) && h.fatal(m, 0x17_5B51) {
            return true;
        }
        e = e.wrapping_add(0x18);
        k += 1;
    }
    false
}

/// A pool block's fault: the note at `line`, the debug print of a
/// block's tag (its byte +12h, read first: the block before for most
/// checks, this one for the link's) and the box. True when the game
/// ended; None where the tag's read faults.
fn block_fault(m: &mut Machine, h: &mut impl JmemHooks, line: u32, tagged: u32, msg: u32) -> Option<bool> {
    mc_site(m, JMEM_C, line);
    m.r8(tagged.wrapping_add(0x12));
    if m.faulted() {
        return None;
    }
    crate::object::debug_print(m)?;
    Some(h.fatal(m, msg))
}

/// How many pool blocks the chain walk visits before it counts as the
/// original's endless walk round a cycle (a bound line).
pub const CHAIN_STEPS: u32 = 0x10_0000;

/// 6A319(code): the mark, and with the checks on, the checks. None where
/// the game ended at a box (or the original faulted).
pub fn check(m: &mut Machine, h: &mut impl JmemHooks, code: u32) -> Option<()> {
    m.w32(MARK, code);
    if m.r32(CHECKS) == 0 {
        return Some(());
    }
    mc_site(m, JMEM_C, 0x118);
    let s = m.r32(SCREEN);
    if h.call(m, 0xA_29BA, &[s]) != 0 && h.fatal(m, 0x17_5B63) {
        return None;
    }
    // 10AF6(code) does nothing
    if m.r32(0x18_DC24) != 0 && h.xn_check(m, code) {
        return None;
    }
    let mut ended = false;
    post_order(m, m.r32(QUEST_MAPS), &mut |m, o| {
        if !ended {
            ended = map_object(m, h, o);
        }
        0
    });
    if ended || m.faulted() {
        return None;
    }
    let q = m.r32(m.r32(QUESTS) + 0x3F);
    post_order(m, q, &mut |m, o| {
        if !ended {
            ended = quest_links(m, h, o);
        }
        0
    });
    if ended || m.faulted() {
        return None;
    }
    let mut b = m.r32(POOL);
    let mut prev = b;
    let mut steps = 0;
    while b != 0 {
        steps += 1;
        if steps > CHAIN_STEPS {
            m.bound_stop();
            return None;
        }
        if m.r32(b) != HEADER && block_fault(m, h, 0x12C, prev, 0x17_5B91)? {
            return None;
        }
        let next = m.r32(b + 4);
        if next != 0 && b.wrapping_add(0x12).wrapping_add(m.r32(b + 0xC)) != next && block_fault(m, h, 0x132, b, 0x17_5BA8)? {
            return None;
        }
        let size = m.r32(b + 0xC);
        if (size == 0 || size as i32 > m.r32(POOL_SIZE) as i32) && block_fault(m, h, 0x138, prev, 0x17_5BC1)? {
            return None;
        }
        let pool = m.r32(POOL);
        if (b < pool || (pool.wrapping_add(m.r32(POOL_SIZE)) as i32) < b as i32) && block_fault(m, h, 0x13E, prev, 0x17_5BDC)? {
            return None;
        }
        prev = b;
        b = m.r32(b + 4);
        if b != 0 && m.r32(b + 8) != prev && block_fault(m, h, 0x147, prev, 0x17_5BFA)? {
            return None;
        }
        if m.faulted() {
            return None;
        }
    }
    Some(())
}
