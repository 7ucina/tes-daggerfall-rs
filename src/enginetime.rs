//! The Engine's time passing and saves: what time.rs's 4AC01 and the
//! save's load reach by address that is ported runs for real here -
//! passing.rs's routines (the walk over disease and poison records
//! 8A9A3, old letters 278E4, the famous player's guards 4B9A1, the
//! rulers' due events 4BA0F, expired items 8B3EA, the checker's mark
//! 6A654, the hands and a poll 72AA0), a creature's active effects
//! (5A72F, effect.rs), a curse taking hold (676A4, disease.rs), the area
//! left on a load (86D37, enter.rs), the region's tables (1DF7F, map.rs),
//! the terrain under a loaded position (20057, map.rs) and the skill
//! tally (3CCA3, character.rs) with the skill bonuses off and on around
//! it (66B7A/66C5B, disease.rs). What they reach beyond goes back to
//! `Defaults::answer`.

use crate::engine::Defaults;
use crate::enginecast::Casting;
use crate::machine::Machine;

/// The routines ported here, by address; None for the rest.
pub fn route(m: &mut Machine, d: &mut Defaults, addr: u32, args: &[u32]) -> Option<u32> {
    let a = |i: usize| args.get(i).copied().unwrap_or(0);
    match addr {
        0x8_A9A3 => {
            let _ = crate::passing::walk_records(m, &mut By(d), a(0), a(1));
        }
        0x2_78E4 => {
            let _ = crate::passing::old_letters(m);
        }
        0x4_B9A1 => crate::passing::guards_for_the_famous(m, &mut By(d)),
        0x4_BA0F => crate::passing::rulers_due(m),
        0x8_B3EA => {
            let _ = crate::passing::expire_items(m, &mut By(d));
        }
        0x6_A654 => crate::passing::checked(m, &mut By(d), a(0)),
        0x7_2AA0 => crate::passing::hands_and_poll(m, &mut By(d)),
        0x5_A72F => {
            let _ = crate::effect::tick_effects(m, &mut Casting(d), a(0));
        }
        0x6_76A4 => {
            let _ = crate::disease::curse_takes_hold(m, &mut Cursed(d));
        }
        // the skill bonuses off and back on around the tally (disease.rs)
        0x6_6B7A => {
            let _ = crate::disease::skill_bonuses_off(m, &mut Cursed(d));
        }
        0x6_6C5B => {
            let _ = crate::disease::skill_bonuses_on(m, &mut Cursed(d));
        }
        // the area left before a load (save.rs's 7A983)
        0x8_6D37 => {
            let _ = crate::enter::leave(m, d, a(0));
        }
        // 1DF7F (it only calls 1DD39): load the region's tables, for
        // real (an area load after a region change: a save's load sets
        // the region to FFh first, so it always changes region)
        0x1_DF7F => {
            let _ = crate::map::load_region(m, d, a(0));
        }
        // 20057 (2010F): the terrain kind there, the climate noted
        0x2_0057 => return Some(crate::map::terrain_at(m, a(0), a(1))),
        0x3_CCA3 => crate::character::skill_tally(m, &mut Progress(d)),
        _ => return None,
    }
    Some(0)
}

/// passing.rs's calls: the walk's callbacks run their ports (8AC9B a
/// drain's drift, 65C38 a disease's day); the rest by address.
struct By<'a>(&'a mut Defaults);

impl crate::passing::PassHooks for By<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let rec = args.first().copied().unwrap_or(0);
        match addr {
            0x8_AC9B => crate::effect::drain_drift(m, rec),
            0x6_5C38 => crate::disease::daily_tick(m, &mut Casting(self.0), rec).unwrap_or(1),
            _ => self.0.answer(m, addr, args),
        }
    }
}

/// A curse taking hold (676A4): becoming a vampire passes time for real
/// (time.rs's calls back to `Defaults::answer`); the picture and the
/// message by address.
struct Cursed<'a>(&'a mut Defaults);

impl crate::time::TimeHooks for Cursed<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.answer(m, addr, args)
    }
}

impl crate::disease::CurseHooks for Cursed<'_> {
    fn redraw(&mut self, m: &mut Machine) {
        self.0.answer(m, 0x5_8E15, &[0, 0]);
    }
    fn message(&mut self, m: &mut Machine, id: u32, flag: u32) {
        self.0.answer(m, 0x3_F09F, &[id, flag]);
    }
    fn equip_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.answer(m, addr, args)
    }
}

/// The skill tally's calls (3CCA3) by address.
struct Progress<'a>(&'a mut Defaults);

impl crate::character::ProgressHooks for Progress<'_> {
    fn strip_modifiers(&mut self, m: &mut Machine) {
        self.0.answer(m, 0x6_6B7A, &[]);
    }
    fn restore_modifiers(&mut self, m: &mut Machine) {
        self.0.answer(m, 0x6_6C5B, &[]);
    }
    fn message(&mut self, m: &mut Machine, text: u32) {
        self.0.answer(m, 0x7_CBA1, &[text]);
    }
    fn popup(&mut self, m: &mut Machine, id: u32, flag: u32) {
        self.0.answer(m, 0x3_F09F, &[id, flag]);
    }
    fn sound(&mut self, m: &mut Machine, id: u32, entity: u32, volume: u32) {
        self.0.answer(m, 0x6_9938, &[id, entity, volume]);
    }
}
