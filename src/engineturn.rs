//! The Engine's per-turn routines that the frame (1025B) and the walk
//! reach by address and that are ported: turnmisc.rs's (the night's
//! events 26476, the town's people kept about 3FCBD, the sheet's key
//! 4259C, a pick popup's answer 44E89, the guild halls 4BAE2, a click at
//! the bottom 5DA1D, the heap check 6A54B, the mouse read 7EED8, a
//! haggling frame 685EC), the town's people made up (3FC4B, arrive.rs)
//! and a frame of the inventory window (92903, invwin.rs). What they
//! reach beyond goes back to `Defaults::answer`.

use crate::engine::Defaults;
use crate::machine::Machine;
use crate::turnmisc;

/// The routines ported here, by address; None for the rest.
pub fn route(m: &mut Machine, d: &mut Defaults, addr: u32, args: &[u32]) -> Option<u32> {
    let a = |i: usize| args.get(i).copied().unwrap_or(0);
    match addr {
        0x2_6476 => turnmisc::night_events(m, &mut By(d)),
        0x3_FCBD => turnmisc::people_about(m, &mut By(d)),
        0x4_259C => turnmisc::sheet_key(m, &mut By(d), a(0)),
        0x4_4E89 => turnmisc::pick_answered(m, &mut By(d)),
        0x4_BAE2 => turnmisc::guild_halls(m, &mut By(d)),
        0x5_DA1D => return Some(turnmisc::bottom_click(m, &mut By(d))),
        0x6_A54B => turnmisc::heap_check(m, &mut By(d), a(0)),
        0x7_EED8 => turnmisc::mouse_poll(m, &mut By(d)),
        0x6_85EC => turnmisc::haggle(m, &mut By(d)),
        0x3_FC4B => {
            let _ = crate::arrive::people(m, d);
        }
        0x9_2903 => {
            let _ = crate::invwin::frame(m, &mut crate::building::ByCall(&mut By(d)));
        }
        _ => return None,
    }
    Some(0)
}

/// Their calls by address; XnGine's distance C7FD9 as attack::across.
struct By<'a>(&'a mut Defaults);

impl crate::building::BuildingHooks for By<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        match addr {
            0xC_7FD9 => crate::attack::across(a(0), a(1), a(2), a(3)),
            _ => self.0.answer(m, addr, args),
        }
    }
}
