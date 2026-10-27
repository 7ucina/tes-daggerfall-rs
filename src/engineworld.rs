//! worldbits.rs's routines in the Engine (world-2): the night's spawns
//! 26508, the sky's buffers freed 3503D, the object pool freed 8D9B9,
//! any pool freed 69F39 and haggling's offer settled 686DA. The placed
//! spawn 266C7 runs spawn.rs's port through the frame's hooks; the rest
//! of what they reach goes back to `Defaults::answer`.

use crate::engine::Defaults;
use crate::frame::ByCall;
use crate::machine::Machine;
use crate::worldbits::{self, WorldHooks};

/// The routines ported here, by address; None for the rest.
pub fn route(m: &mut Machine, d: &mut Defaults, addr: u32, args: &[u32]) -> Option<u32> {
    let a = |i: usize| args.get(i).copied().unwrap_or(0);
    let mut h = World(d);
    match addr {
        0x2_6508 => worldbits::night_spawns(m, &mut h),
        0x3_503D => worldbits::sky_free(m, &mut h),
        0x8_D9B9 => worldbits::objects_done(m, &mut h),
        0x6_9F39 => worldbits::pool_done(m, &mut h, a(0)),
        0x6_86DA => worldbits::offer_settled(m, &mut h, a(0)),
        _ => return None,
    }
    Some(0)
}

/// worldbits.rs's calls by address.
struct World<'a>(&'a mut Defaults);

impl WorldHooks for World<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if addr == 0x2_66C7 {
            let _ = crate::spawn::spawn_placed(m, &mut ByCall::new(self.0), args.first().copied().unwrap_or(0));
            return 0;
        }
        self.0.answer(m, addr, args)
    }
}
