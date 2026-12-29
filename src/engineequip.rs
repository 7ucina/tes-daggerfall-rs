//! The Engine's routes to equipmisc.rs: the guild shops' and map shop's
//! stock 5F1BD / 5F401 / 61326 / 61398, a container's item 60100, the
//! paintings 5F5E7 / 5F50B, the inventory's pictures 92349 / 92476, the
//! transport menu 98651 (only under a feed: it loops until a click) with
//! its buttons 98941, 98A15, 98B20, and 777B8 with 77639, 773BE, 76F3D.
//! What they reach beyond goes back to `Defaults::answer`.

use crate::engine::Defaults;
use crate::equipmisc as eq;
use crate::machine::Machine;

/// Where the stand-in object 77639 builds and 76F3D's move go: the
/// original's stack frames; here a spare stretch of the stack's area
/// (the stale words in them are what it holds).
const FAKE: u32 = 0x3E_F000;
const MOVE: u32 = 0x3E_F100;

/// The routines ported here, by address; None for the rest.
pub fn route(m: &mut Machine, d: &mut Defaults, addr: u32, args: &[u32]) -> Option<u32> {
    let a = |i: usize| args.get(i).copied().unwrap_or(0);
    let r = match addr {
        0x5_F1BD => eq::guild_stock(m, &mut By(d), a(0), a(2), a(3)).map(|_| 0),
        0x5_F401 => eq::recharges(m, &mut By(d), a(0)).map(|_| 0),
        0x6_1326 => eq::ingredient(m, a(0)).map(|_| 0),
        0x6_0100 => eq::random_content(m, &mut By(d), a(0)).map(|_| 0),
        0x6_1398 => eq::map_stock(m, &mut By(d), a(0)).map(|_| 0),
        0x5_F5E7 => eq::describe_painting(m, &mut By(d), a(0)).map(|_| 0),
        0x5_F50B => eq::show_painting(m, &mut By(d)).map(|_| 0),
        0x9_2349 => eq::load_inventory(m, &mut By(d)).map(|_| 0),
        0x9_2476 => {
            eq::free_inventory(m, &mut By(d));
            Some(0)
        }
        0x9_8941 => {
            eq::choose_transport(m, &mut By(d), a(0));
            Some(0)
        }
        0x9_8A15 => {
            eq::ship(m, &mut By(d));
            Some(0)
        }
        0x9_8B20 => Some(eq::on_ship(m)),
        0x9_8651 if d.feed.is_some() => {
            eq::transport_menu(m, &mut By(d));
            Some(0)
        }
        0x7_77B8 => eq::place_in_dungeon(m, &mut By(d), a(0), a(1), a(2)),
        0x7_7639 => eq::on_map_row(m, &mut By(d), a(0), a(1), a(2), a(3)),
        0x7_73BE => eq::crowded(m, a(0)),
        0x7_6F3D => Some(eq::fits(m, &mut By(d), a(0))),
        _ => return None,
    };
    Some(r.unwrap_or(0))
}

/// Their calls by address: the menu's frames and mouse reads as the other
/// modal screens take them, file loads by disk.c, the menu's buttons
/// (98941) run here.
struct By<'a>(&'a mut Defaults);

impl By<'_> {
    fn by(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            0xC_DD81 => {
                self.0.present_unread(m);
                crate::screen::after_shown(m, args.first().copied().unwrap_or(1));
                0
            }
            0x12_B136 => {
                self.0.mouse_read(m);
                0
            }
            0x6_CB53 => {
                let (name, dest) = (args.first().copied().unwrap_or(0), args.get(1).copied().unwrap_or(0));
                crate::disk::load_file(m, self.0, name, dest).unwrap_or(0)
            }
            0x9_8941 => {
                eq::choose_transport(m, self, args.first().copied().unwrap_or(0));
                0
            }
            _ => self.0.answer(m, addr, args),
        }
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

impl crate::uisupport::SupportHooks for By<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.by(m, addr, args)
    }
}

impl eq::EquipHooks for By<'_> {
    fn fake_object(&mut self, _: &mut Machine) -> u32 {
        FAKE
    }
    fn move_buffer(&mut self, _: &mut Machine) -> u32 {
        MOVE
    }
}
