//! World leftovers (world-2): the night's spawns 26508 (mplace.c), the
//! sky's buffers freed 3503D (sky.c), the object pool freed 8D9B9
//! (object.c, with jmem.c's 69F39 for any pool) and haggling's offer
//! settled 686DA (trade.c). What they reach beyond goes to `WorldHooks`
//! by address: the placed spawn 266C7, the game's free A0024
//! (pointer, file, line) and the record box 3F09F.
//!
//! The rest of round 6's list is ported inline in its callers or never
//! called: see docs/rounds/world-2.md.

use crate::machine::Machine;
use crate::random;

/// Calls by address.
pub trait WorldHooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

/// The sky's four buffers 3503D frees, with their sky.c lines.
const SKY_BUFFERS: [(u32, u32); 4] = [(0x19_8500, 0x170), (0x19_8504, 0x171), (0x19_70E0, 0x172), (0x19_70E4, 0x173)];
/// sky.c's name, for the free's call site.
const SKY_C: u32 = 0x17_0A86;
/// jmem.c's name.
const JMEM_C: u32 = 0x17_5AD4;
/// A freed pointer's mark.
const FREED: u32 = 0x9797_9797;
/// The object pool's record.
pub const OBJECT_POOL: u32 = 0x19_5E18;
/// The night's four spawn kinds.
const NIGHT_KINDS: u32 = 0x17_A028;

/// 26508(t): two to five of the night's creatures, each a kind drawn at
/// random from the four at 17A028 and placed (266C7). `t` is unused.
pub fn night_spawns(m: &mut Machine, h: &mut impl WorldHooks) {
    let n = random::range(m, 2, 5).unwrap_or(2);
    let mut i = 0i32;
    while i < n {
        let k = random::rand(m) & 3;
        let kind = m.r8(NIGHT_KINDS + k) as u32;
        h.call(m, 0x2_66C7, &[kind]);
        if m.faulted() {
            return;
        }
        i += 1;
    }
}

/// 3503D: the sky's four buffers freed (each that is set and not already
/// freed), and marked freed.
pub fn sky_free(m: &mut Machine, h: &mut impl WorldHooks) {
    for (at, line) in SKY_BUFFERS {
        let p = m.r32(at);
        if p != 0 && p != FREED {
            h.call(m, 0xA_0024, &[p, SKY_C, line]);
            m.w32(at, FREED);
        }
    }
}

/// 69F39(pool): the pool's block back to the heap, once.
pub fn pool_done(m: &mut Machine, h: &mut impl WorldHooks, pool: u32) {
    let b = m.r32(pool.wrapping_add(4));
    if b != 0 && b != FREED {
        h.call(m, 0xA_0024, &[b, JMEM_C, 0x54]);
        m.w32(pool.wrapping_add(4), FREED);
    }
}

/// 8D9B9: the object pool freed (69F39 on 195E18).
pub fn objects_done(m: &mut Machine, h: &mut impl WorldHooks) {
    pool_done(m, h, OBJECT_POOL);
}

/// 686DA(v): haggling's offer settled: an offer over the player's gold
/// (unsigned, at +85h of [195BE0]) is refused with box 1C6h and taken
/// as 0; the offer kept at [195B0C] and the mode popped (7D12D).
pub fn offer_settled(m: &mut Machine, h: &mut impl WorldHooks, v: u32) {
    let mut v = v;
    if (v as i32) > 0 {
        let gold = m.r32(m.r32(0x19_5BE0).wrapping_add(0x85));
        if m.faulted() {
            return;
        }
        if v > gold {
            h.call(m, 0x3_F09F, &[0x1C6, 1]);
            if m.faulted() {
                return;
            }
            v = 0;
        }
    }
    m.w32(0x19_5B0C, v);
    crate::msgbox::pop_mode(m);
}
