//! The Engine's routes to the potion maker (potionmaker.rs: its frame
//! 8F31F, opening 8F246, closing 8FC79, a recipe shown 90426) and the small
//! interface routines (uisupport.rs: the message line 7CB4F, the saved
//! views 7E0FB / 7E14E, the trail's step back 784EE, the light 5D486, the
//! debug keys 45F25 / 45F8F, the guild box 7DE23, the list popup 7D3CA /
//! 7D5D9, 7E350, 7E441, 7EC8F, the icons' clicks 5D2DE, 80727, 45E45,
//! 46114, click.c's 7567B / 757C9 / 76503 and
//! wrappers, the letters of credit 7F394 / 7F41F / 7F4DB / 7F558, the
//! placers 76FF2 / 7716B / 77412 with 76E98 and 77960 for kinds 1 and 2,
//! the message box 7DE82, the inventory's tabs 97D5A..97DC0 and 93ECD).
//! What they reach beyond
//! goes back to `Defaults::answer`; the message line's text is kept for
//! the front end as before.

use crate::engine::Defaults;
use crate::machine::Machine;
use crate::{money, potionmaker, uisupport};

/// The routines ported here, by address; None for the rest.
pub fn route(m: &mut Machine, d: &mut Defaults, addr: u32, args: &[u32]) -> Option<u32> {
    let a = |i: usize| args.get(i).copied().unwrap_or(0);
    match addr {
        0x8_F31F => {
            let _ = potionmaker::frame(m, &mut By(d));
        }
        0x8_F246 => return Some(potionmaker::open(m, &mut By(d), a(0))),
        0x8_FC79 => return Some(potionmaker::close(m, &mut By(d)).unwrap_or(0)),
        0x9_0426 => potionmaker::show_recipe(m, &mut By(d), a(0)),
        0x7_CB4F => {
            let _ = m.guard(|m| uisupport::message(m, a(0)));
            if a(0) != 0 {
                let mut t = String::new();
                for i in 0..0x5A0u32 {
                    let c = m.r8(a(0).wrapping_add(i));
                    if c == 0 {
                        break;
                    }
                    t.push(c as char);
                }
                d.messages.push(t);
            }
        }
        0x7_E0FB => uisupport::keep_view(m, a(0)),
        0x7_E14E => uisupport::restore_view(m, a(0)),
        0x7_84EE => uisupport::trail_back(m),
        0x5_D486 => uisupport::light(m, &mut By(d)),
        0x4_5F25 => uisupport::raise_records(m, &mut By(d)),
        0x4_5F8F => uisupport::raise_skills(m, &mut By(d)),
        0x7_DE23 => uisupport::guild_box(m, &mut By(d), a(0)),
        0x7_D3CA => uisupport::popup(m, &mut By(d), a(0)),
        0x7_D5D9 => return Some(uisupport::popup_run(m, &mut By(d))),
        // the popup of strings 7D24F and a frame of it 392AD (clickscreen.rs:
        // the spellmaker's effects, a potion's recipes, the debug list)
        0x7_D24F => crate::clickscreen::open(m, &mut By(d), a(0)),
        // a list run for a frame 7D53F (picklist.rs) and a spell's page 41E7D
        // (spellbook.rs): the spell shop's, the spellbook's, the class's
        0x7_D53F => return Some(crate::picklist::run(m, a(0)).unwrap_or(u32::MAX)),
        0x4_1E7D => {
            let _ = crate::spellbook::page(m, a(0));
        }
        0x3_92AD => return Some(crate::clickscreen::run(m).unwrap_or(u32::MAX)),
        0x7_E350 => return Some(uisupport::building_byte(m, a(0))),
        0x7_E441 => return Some(uisupport::nearest_marker(m, a(0))),
        // its fifth (stack) argument, the texts, only when the caller
        // passes it
        0x7_EC8F if args.len() >= 5 => uisupport::hot_texts(m, &mut By(d), a(0), a(1), a(2), a(3), a(4)),
        // its one four-argument caller, the spellmaker's tips (37014 at
        // 3763B, through frame.rs's `tips`): the boxes 17B23F, and the
        // texts its stack argument pushes, 1845D0 ("Fire based ...")
        0x7_EC8F if args.len() == 4 && a(3) == 0x17_B23F => {
            uisupport::hot_texts(m, &mut By(d), a(0), a(1), a(2), a(3), 0x18_45D0)
        }
        0x5_D2DE => uisupport::icon_click(m, &mut By(d), a(0)),
        0x8_0727 => uisupport::scale_view(m),
        0x4_5E45 => return Some(uisupport::find_entry(m, a(0))),
        0x4_6114 => uisupport::nearer_20(m, a(0)),
        // 77960, the place dispatch, runs for kinds 1 to 3 (their placers
        // ported; 777B8 in engineequip.rs); the stale other kinds stay by
        // address
        0x7_7960 if matches!(m.r8(0x17_89FA), 1..=3) => {
            return Some(uisupport::place(m, &mut By(d), a(0), a(1), a(2)));
        }
        0x7_6FF2 => return Some(uisupport::place_ahead(m, &mut By(d), a(0))),
        0x7_716B => return Some(uisupport::place_near(m, &mut By(d), a(0), a(1), a(2))),
        0x7_7412 => return Some(uisupport::place_at_marker(m, &mut By(d), a(0)).unwrap_or(0)),
        0x7_6E98 => return Some(uisupport::in_front(m, &mut By(d), a(0)).unwrap_or(0)),
        0x7_DE82 => {
            let _ = uisupport::message_box(m, &mut By(d), a(0), a(1));
        }
        0x9_7D5A => uisupport::inventory_tab(m, 1),
        0x9_7D7C => uisupport::inventory_tab(m, 2),
        0x9_7D9E => uisupport::inventory_tab(m, 3),
        0x9_7DC0 => uisupport::inventory_tab(m, 4),
        0x9_3ECD => {}
        0x7_567B => uisupport::open_container(m, &mut By(d), a(0), a(1)),
        0x7_57C9 => uisupport::count_items(m, a(0)),
        0x7_6503 => uisupport::click_low_modes(m, &mut By(d), a(0), a(1)),
        // click.c's and kludge.c's wrappers: 75E7B passes the click on
        // (7653C), 7606C does nothing, 76A15 runs 75B3F, 44EE0 1D739
        0x7_5E7B => return Some(d.answer(m, 0x7_653C, &[a(0), a(1)])),
        0x7_606C => {}
        0x7_6A15 => return Some(d.answer(m, 0x7_5B3F, &[])),
        0x4_4EE0 => return Some(d.answer(m, 0x1_D739, &[])),
        0x7_F394 => return Some(money::covers(m, a(0))),
        0x7_F41F => return Some(money::pay(m, a(0))),
        0x7_F4DB => return Some(money::letter_for(m, a(0))),
        0x7_F558 => return Some(money::wealth(m)),
        _ => return None,
    }
    Some(0)
}

/// Their calls by address. The spin on escape in 8FC79 stands for the
/// keyboard interrupt letting the key go: frames fed until it does.
struct By<'a>(&'a mut Defaults);

impl By<'_> {
    fn by(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            potionmaker::SPIN_CLOSE => {
                self.0.let_go(m, 1);
                0
            }
            // the list popup's window (7D3CA, 7D5D9: the class list among
            // them): set up, filled and run by picklist.rs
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
            0x7_D53F if !args.is_empty() => crate::picklist::run(m, args[0]).unwrap_or(u32::MAX),
            _ => self.0.answer(m, addr, args),
        }
    }
}

impl crate::picklist::PickHooks for By<'_> {
    fn blit(&mut self, m: &mut Machine, x: u32, y: u32, w: u32, h: u32, pic: u32) {
        self.0.answer(m, 0x14_4E84, &[x, y, w, h, pic, 0]);
    }
}

impl crate::building::BuildingHooks for By<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.by(m, addr, args)
    }
}

impl crate::itemgen::ItemHooks for By<'_> {
    fn magic_item(&mut self, m: &mut Machine, item: u32, arg: u32) {
        self.by(m, 0x6_0430, &[item, arg]);
    }
    fn artifact(&mut self, m: &mut Machine, item: u32, arg: u32) {
        self.by(m, 0x6_077F, &[item, arg]);
    }
    fn book(&mut self, m: &mut Machine, item: u32, kind: u32) {
        self.by(m, 0x5_F75B, &[item, kind]);
    }
}

impl potionmaker::PotionHooks for By<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.by(m, addr, args)
    }
}

impl uisupport::SupportHooks for By<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.by(m, addr, args)
    }
}
