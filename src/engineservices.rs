//! The services' leftovers (services.rs) in the Engine: the tavern's
//! room key 1FBF5 / 1F6E2 / 1F4E6, haggling's 68731 / 68845 / 6899B, the
//! joins 705D9 / 705FD, inven.c's 96959 / 932C9 / 98BE8 always; the
//! bank's yes/no 6C9E2 and amount 6CA5C, the guild hall's menu 7110F and
//! the spell shop's run 6F59F only when the front end feeds input (their
//! loops wait on it); the shop's opening, frame, closing, page and help
//! buttons (spellshop.rs) always, with the spells for sale (6FDBE,
//! guildsvc.rs) and the one picked bought (6F9EF, trade.rs); the bank's
//! 3D view 6C29B (bankview.rs). What they
//! reach beyond goes back to `Defaults::answer`.

use crate::engine::Defaults;
use crate::machine::Machine;
use crate::services::{self, ServiceHooks, SPIN_ESCAPE};
use crate::spellshop::{self, ShopHooks};

/// The routines ported here, by address; None for the rest.
pub fn route(m: &mut Machine, d: &mut Defaults, addr: u32, args: &[u32]) -> Option<u32> {
    let a = |i: usize| args.get(i).copied().unwrap_or(0);
    let r = match addr {
        // 6C29B: the bank's 3D view of the offer (bankview.rs); the
        // original's centre locals, with no house or ship among the
        // records, hold the stack's leftovers: 0 here
        0x6_C29B => {
            let _ = crate::bankview::view(m, d, a(0), a(1), (0, 0, 0));
            0
        }
        0x1_F4E6 => {
            services::nothing();
            0
        }
        0x1_FBF5 => services::room_key_due(m, a(0)),
        0x1_F6E2 => {
            let _ = services::stash_room_key(m, a(0));
            0
        }
        0x6_8731 => {
            let _ = services::offer_taken_back(m, &mut By(d));
            0
        }
        0x6_8845 => services::weigh_offer(m, a(0)),
        0x6_899B => {
            services::haggle_step(m);
            0
        }
        0x7_05D9 => {
            let _ = services::join_6c(m);
            0
        }
        0x7_05FD => {
            let _ = services::join_2a(m);
            0
        }
        0x9_6959 => services::cell(m, a(0), a(1)),
        0x9_32C9 => {
            services::rect_to_screen(m, a(0), a(1));
            0
        }
        0x9_8BE8 => {
            services::reflex_numbers(m, &mut By(d));
            0
        }
        0x6_C9E2 if d.feed.is_some() => services::yes_no(m, &mut By(d), a(0)).unwrap_or(0),
        0x6_CA5C if d.feed.is_some() => services::amount(m, &mut By(d)).unwrap_or(0),
        0x7_110F if d.feed.is_some() => services::hall_menu(m, &mut By(d), a(0), a(1), a(2)).unwrap_or(3),
        // the Mages Guild's spell shop (spellshop.rs): its run waits on input
        0x6_F59F if d.feed.is_some() => {
            let _ = spellshop::run(m, &mut By(d));
            0
        }
        0x6_F73A => {
            let _ = spellshop::open(m, &mut By(d));
            0
        }
        0x6_F7B5 => {
            let _ = spellshop::frame(m, &mut By(d));
            0
        }
        0x6_F92F => spellshop::close(m),
        0x6_FAD4 => {
            let _ = spellshop::page(m, &mut By(d), a(0));
            0
        }
        0x6_FD03 => {
            spellshop::effect_help(m, &mut By(d), a(0));
            0
        }
        0x6_FD5B | 0x6_FD7A | 0x6_FD9C => {
            spellshop::help_button(m, &mut By(d), addr);
            0
        }
        // the spells for sale listed (guildsvc.rs) and the one picked bought
        // (trade.rs), for the shop
        0x6_FDBE => crate::guildsvc::spells_offered(m, &mut By(d)).unwrap_or(0),
        // a temple's or a guild's member talked to: the services (guildsvc.rs),
        // and a daedra summoned from the menu's button (75D9A)
        0x6_DC35 => {
            let _ = crate::guildsvc::services(m, &mut By(d), a(0));
            0
        }
        0x2_02C5 => {
            let _ = crate::guildsvc::summon(m, &mut By(d), a(0));
            0
        }
        0x6_F9EF => {
            let _ = crate::trade::buy_spell(m, &mut By(d));
            0
        }
        _ => return None,
    };
    Some(r)
}

/// services.rs's calls by address: a frame shown takes the front end's
/// input, the mouse is read as the Engine keeps it, and 7110F's spin on
/// escape (the keyboard interrupt letting the key go) takes frames until
/// it is let go.
struct By<'a>(&'a mut Defaults);

impl ServiceHooks for By<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            SPIN_ESCAPE => {
                self.0.let_go(m, 1);
                0
            }
            // a frame shown: the front end's next input taken
            0xC_DD81 => {
                self.0.present_unread(m);
                0
            }
            0x12_B136 => {
                self.0.mouse_read(m);
                0
            }
            // the spells for sale's list (6FDBE): set up and filled by
            // picklist.rs
            0x8_CA9A if args.len() >= 22 => {
                let a = |i: usize| args[i];
                let words: [u32; 13] = std::array::from_fn(|i| a(4 + i));
                let bytes: [u8; 4] = std::array::from_fn(|i| a(17 + i) as u8);
                crate::picklist::setup(m, self, a(0), [a(1), a(2), a(3)], words, bytes, a(21) as u8);
                0
            }
            0x8_CCC8 if args.len() >= 3 => {
                crate::picklist::add(m, args[0], args[1], args[2] as u16);
                0
            }
            _ => self.0.answer(m, addr, args),
        }
    }
}

impl crate::picklist::PickHooks for By<'_> {
    fn blit(&mut self, m: &mut Machine, x: u32, y: u32, w: u32, h: u32, pic: u32) {
        self.0.answer(m, 0x14_4E84, &[x, y, w, h, pic, 0]);
    }
}

impl ShopHooks for By<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        ServiceHooks::call(self, m, addr, args)
    }
}

impl crate::guildsvc::ServiceHooks for By<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        ServiceHooks::call(self, m, addr, args)
    }
}

impl crate::trade::TradeHooks for By<'_> {
    fn message(&mut self, m: &mut Machine, n: u32, k: u32) {
        ServiceHooks::call(self, m, 0x3_F09F, &[n, k]);
    }
}
