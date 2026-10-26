//! The Engine's routes to the potion maker (potionmaker.rs: its frame
//! 8F31F, opening 8F246, closing 8FC79, a recipe shown 90426) and the small
//! interface routines (uisupport.rs: the message line 7CB4F, the saved
//! views 7E0FB / 7E14E, the trail's step back 784EE, the light 5D486, the
//! debug keys 45F25 / 45F8F, the guild box 7DE23). What they reach beyond
//! goes back to `Defaults::answer`; the message line's text is kept for
//! the front end as before.

use crate::engine::Defaults;
use crate::machine::Machine;
use crate::{potionmaker, uisupport};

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
        _ => return None,
    }
    Some(0)
}

/// Their calls by address. The spin on escape in 8FC79 stands for the
/// keyboard interrupt letting the key go: the Engine lets it go at once.
struct By<'a>(&'a mut Defaults);

impl By<'_> {
    fn by(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            potionmaker::SPIN_CLOSE => {
                m.w8(crate::input::KEYS + 1, 0);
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
