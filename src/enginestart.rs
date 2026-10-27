//! The start-up's and shut-down's routines the Engine answered by default
//! (startup round): init.c's shut-down 4F5F3, 5003D around it and the
//! clean exit 4FF57 (shutdown.rs; the exit ends the game: the Engine's
//! `m.exit_code` is set and the front end stops), main's tables 4BA70, its
//! palette step 4FF11 (to 4FF2E) and jmem.c's pool release 69F39. What
//! they reach beyond goes back to `Defaults::answer`.

use crate::engine::Defaults;
use crate::machine::Machine;
use crate::shutdown::{self, ShutdownHooks};

struct ByAddr<'a>(&'a mut Defaults);

impl ShutdownHooks for ByAddr<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.answer(m, addr, args)
    }
}

/// The routines ported here, by address; None for the rest.
pub fn route(m: &mut Machine, d: &mut Defaults, addr: u32, args: &[u32]) -> Option<u32> {
    let a = |i: usize| args.get(i).copied().unwrap_or(0);
    match addr {
        0x4_F5F3 => shutdown::shutdown(m, &mut ByAddr(d)),
        0x5_003D => shutdown::quit_all(m, &mut ByAddr(d)),
        0x4_FF57 => {
            let _ = shutdown::quit(m, &mut ByAddr(d), a(0), 0);
        }
        0x4_BA70 => shutdown::main_tables(m),
        0x4_FF11 => {
            d.answer(m, 0x4_FF2E, &[]);
        }
        0x6_9F39 => shutdown::pool_done(m, a(0)),
        _ => return None,
    }
    Some(0)
}
