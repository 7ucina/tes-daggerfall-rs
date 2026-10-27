//! The Engine's quest and text routines reached by address that are
//! ported (quests-2): a TEXT.RSC record copied into a buffer (4A82A,
//! text.rs), placing a quest object (33EE7) and the quest actions'
//! helpers qacts.rs ports (the carried items' marks 30F39, a map
//! location's flag 8824A). What they reach beyond goes back to
//! `Defaults::answer`.

use crate::engine::Defaults;
use crate::machine::Machine;
use crate::qacts;

/// The routines ported here, by address; None for the rest.
pub fn route(m: &mut Machine, d: &mut Defaults, addr: u32, args: &[u32]) -> Option<u32> {
    let a = |i: usize| args.get(i).copied().unwrap_or(0);
    match addr {
        0x4_A82A => Some(crate::text::text_record_into(m, d, a(0), a(1)).unwrap_or(0)),
        0x3_3EE7 => Some(qacts::place(m, d, a(0), a(1)).unwrap_or(0)),
        0x3_0F39 => {
            let _ = qacts::clear_carried_marks(m);
            Some(0)
        }
        0x8_824A => {
            qacts::location_flag(m, a(0), a(1));
            Some(0)
        }
        _ => None,
    }
}
