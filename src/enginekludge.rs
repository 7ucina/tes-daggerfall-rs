//! The Engine's routes to kludge.rs: the new game's kit 3B1D6 / 4579D
//! with the race's spells 45FFB and 45EB1, and the debug pick list's
//! dispatch CAE1C with its handlers. The kit's items (45A1D, equipped or
//! not), the arrows (973B3), the spellbook found (8E6C5) and the spells'
//! objects (8DCE3, 8EB88) run their ports; the rest goes back to
//! `Defaults::answer`.

use crate::engine::Defaults;
use crate::kludge::{self, KludgeHooks};
use crate::machine::Machine;

/// The routines ported here, by address; None for the rest.
pub fn route(m: &mut Machine, d: &mut Defaults, addr: u32, args: &[u32]) -> Option<u32> {
    let a = |i: usize| args.get(i).copied().unwrap_or(0);
    let h = &mut By(d);
    match addr {
        0x3_B1D6 => {
            let _ = kludge::new_game_kit(m, h);
        }
        0x4_579D => {
            let _ = kludge::start_kit(m, h);
        }
        0x4_5FFB => {
            let _ = kludge::race_spells(m, h, a(0));
        }
        0x4_5EB1 => return Some(kludge::has_spell(m, a(0))),
        0xC_AE1C => {
            kludge::dispatch(m, h, a(0));
        }
        0x4_4EFD => kludge::reputation(m),
        0x4_4F3A => kludge::half_month(m),
        0x4_4F5C => kludge::sheet(m, h),
        0x4_5B41 => kludge::toggle_d6_1(m),
        0x4_5B60 => kludge::toggle_d6_8(m),
        0x4_5B7F => {
            let _ = kludge::monster(m, h);
        }
        0x4_5C6B => kludge::quest_debug(m, h),
        _ => return None,
    }
    Some(0)
}

struct By<'a>(&'a mut Defaults);

impl KludgeHooks for By<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        match addr {
            0x4_5A1D => {
                let r = if a(3) != 0 {
                    crate::invuse::make_equipped(m, self, a(0), a(1), a(2))
                } else {
                    crate::invuse::make_carried(m, self, a(0), a(1), a(2))
                };
                r.unwrap_or(0)
            }
            0x9_73B3 => {
                let _ = crate::invwin::add_arrows(m, self, a(0), a(1));
                0
            }
            0x8_E6C5 => crate::object::find_item(m, a(0), a(1) as u16, a(2) as u16),
            0x8_DCE3 => crate::object::create_child(m, a(0), a(1), a(2)).unwrap_or(0),
            0x8_EB88 => crate::object::new_id(m, a(0)),
            _ => self.0.answer(m, addr, args),
        }
    }
}

impl crate::itemgen::ItemHooks for By<'_> {
    fn magic_item(&mut self, m: &mut Machine, item: u32, arg: u32) {
        self.0.answer(m, 0x6_0430, &[item, arg]);
    }
    fn artifact(&mut self, m: &mut Machine, item: u32, arg: u32) {
        self.0.answer(m, 0x6_077F, &[item, arg]);
    }
    fn book(&mut self, m: &mut Machine, item: u32, kind: u32) {
        self.0.answer(m, 0x5_F75B, &[item, kind]);
    }
}

impl crate::inventory::InvHooks for By<'_> {
    fn break_item(&mut self, m: &mut Machine, item: u32) -> Option<()> {
        self.0.answer(m, 0x9_6F95, &[item]);
        Some(())
    }
    fn message(&mut self, m: &mut Machine, id: u32, flag: u32) {
        self.0.answer(m, 0x3_F09F, &[id, flag]);
    }
    fn quest_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.answer(m, addr, args)
    }
    fn remove_effect(&mut self, m: &mut Machine, effect: u32) {
        self.0.answer(m, 0x8_A4E4, &[effect]);
    }
    fn start_spell(&mut self, m: &mut Machine, obj: u32) {
        self.0.answer(m, 0x5_AFD5, &[obj]);
    }
}

impl crate::inventory::EquipHooks for By<'_> {
    fn sound(&mut self, m: &mut Machine, id: u32, at: u32, volume: u32) {
        self.0.answer(m, 0x6_9938, &[id, at, volume]);
    }
}
