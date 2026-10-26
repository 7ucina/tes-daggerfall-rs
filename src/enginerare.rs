//! The Engine's rarely reached routines (STATUS.md's round 2): ported
//! routines the game's paths call by address only now and then - a
//! creature's armour values, the treasure extra, the point ahead along
//! the headings (CE70D, through `call_out`), a person's and a faction's
//! quest events, the guards sent, an item breaking and a sound from an
//! object - run for real instead of answering by default. What they reach
//! beyond their rules goes back to `Defaults::answer` (frame::ByCall).

use crate::damage::{BreakSide, DamageHooks, RealBreak};
use crate::engine::Defaults;
use crate::frame::{ByCall, FrameHooks};
use crate::machine::Machine;

/// The routine at `addr` for real, or None when it isn't one of these.
pub fn answer(d: &mut Defaults, m: &mut Machine, addr: u32, args: &[u32]) -> Option<u32> {
    let a = |i: usize| args.get(i).copied().unwrap_or(0);
    let r = match addr {
        // 4D195(creature): the armour values by body part (armour.rs)
        0x4_D195 => crate::armour::refresh(m, a(0)).map(|_| 0),
        // 614FB(creature): the 3% treasure extra (creature.rs)
        0x6_14FB => crate::creature::treasure_extra(m, &mut ByCall::new(d), a(0)).map(|_| 0),
        // 2C406(word): a person of a faction talked to (quests.rs)
        0x2_C406 => crate::quests::person_spoken(m, a(0)),
        // 31843(kind, a, b): a faction's person's quest event (quests.rs)
        0x3_1843 => crate::quests::faction_event(m, d, a(0), a(1), a(2)),
        // 40C87(now): the guards sent (guards.rs)
        0x4_0C87 => crate::guards::send(m, &mut ByCall::new(d), a(0)).map(|_| 0),
        // 96F95(item): an item breaks (inventory.rs, through damage.rs's
        // break hooks)
        0x9_6F95 => {
            let mut b = ByCall::new(d);
            RealBreak(&mut b).break_item(m, a(0)).map(|_| 0)
        }
        // 68F5E(sample, len, obj, priority): a sound from an object
        // (sound.rs)
        0x6_8F5E => crate::sound::play_at(m, d, a(0), a(1), a(2), a(3)),
        _ => return None,
    };
    Some(r.unwrap_or(0))
}

/// CE70D(pitch, yaw, len, &out) as the frame's `call_out` asks it: the
/// port (missile::ahead) run on the caller's stack copy, which the only
/// such caller (73980, attack.rs) has just cleared there (SCRATCH_VA).
pub fn ahead(m: &mut Machine, args: &[u32], out: &mut [u32]) {
    let a = |i: usize| args.get(i).copied().unwrap_or(0);
    let at = crate::printf::SCRATCH_VA;
    for (i, &v) in out.iter().enumerate() {
        m.w32(at + 4 * i as u32, v);
    }
    crate::missile::ahead(m, a(0), a(1), a(2), at);
    for (i, o) in out.iter_mut().enumerate() {
        *o = m.r32(at + 4 * i as u32);
    }
}

/// An item's break's own calls by address: the creature a released soul
/// binds (63495), the weapon pictures redone (728D2), the screen
/// refreshed (4F3F6), a held spell ended as its item leaves (8A4E4).
impl<H: FrameHooks> BreakSide for ByCall<'_, H> {
    fn soul_creature(&mut self, m: &mut Machine, id: u32) -> u32 {
        self.h.call(m, 0x6_3495, &[id])
    }
    fn weapons_redrawn(&mut self, m: &mut Machine) {
        self.h.call(m, 0x7_28D2, &[]);
    }
    fn screen_refreshed(&mut self, m: &mut Machine) {
        self.h.call(m, 0x4_F3F6, &[]);
    }
    fn remove_effect(&mut self, m: &mut Machine, effect: u32) {
        self.h.call(m, 0x8_A4E4, &[effect]);
    }
}
