//! The start-up's and shut-down's routines the Engine answered by default
//! (startup round): init.c's shut-down 4F5F3, 5003D around it and the
//! clean exit 4FF57 (shutdown.rs; the exit ends the game: the Engine's
//! `m.exit_code` is set and the front end stops), main's tables 4BA70, its
//! palette step 4FF11 (to 4FF2E) and jmem.c's check 6A319 (jmem.rs; its
//! pool release 69F39 is engineworld.rs's). What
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

impl crate::jmem::JmemHooks for ByAddr<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.answer(m, addr, args)
    }
    fn fatal(&mut self, m: &mut Machine, msg: u32) -> bool {
        let d = &mut *self.0;
        m.fatal_box(|m| {
            d.answer(m, 0x5_0069, &[msg]);
        })
    }
    // CE8D5: the vectors checked for real, its box shown here
    fn xn_check(&mut self, m: &mut Machine, _code: u32) -> bool {
        crate::xninit::vectors_check(m).is_some_and(|msg| self.fatal(m, msg))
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
        // 6A319: the mark, and the memory checks while [187CAD] is set
        0x6_A319 => {
            let _ = crate::jmem::check(m, &mut ByAddr(d), a(0));
            return Some(a(0));
        }
        // the shut-down's calls with ports (hwlibs round): leaving the
        // region's area (enter.rs), sound.c's shut-down (soundinit.rs, a
        // no-op with sound off), the checker's call-site note (config.rs)
        // and printf to stdout (stdio.rs; the original's pushes laid out
        // where sprintf_args lays them)
        0x8_6314 => {
            let _ = crate::enter::leave_region(m, d);
        }
        0x6_8B1B => crate::soundinit::stop(m, d),
        0x9_DA1C => crate::config::note_at(m, a(1), a(0)),
        // the C runtime's heap walk and checks (heap.rs; the checks with
        // the checker off, as the shipped game has it): 6A54B's heap check
        // walks to the end instead of spinning on a stand-in's 0
        0xA_2A76 => return Some(crate::heap::nheap_walk(m, a(0))),
        0xA_2A2B => return crate::heap::heap_chk(m),
        0xA_29BA => return crate::heap::block_chk(m),
        0x9_DAEE => {
            for (i, &v) in args.iter().skip(1).enumerate() {
                m.w32(crate::printf::SCRATCH_VA + 4 * i as u32, v);
            }
            return Some(crate::stdio::printf(m, a(0), crate::printf::SCRATCH_VA).unwrap_or(0));
        }
        _ => return None,
    }
    Some(0)
}
