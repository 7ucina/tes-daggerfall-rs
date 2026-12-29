//! The Engine's routes to the screens' leftovers: sheet.c's buttons
//! (sheetbuttons.rs), career.c's biography viewer (biography.rs) and the
//! icons', logbook's, pickbook's, click.c's and book.c's small routines
//! (screenbits.rs). Their callees go back to `Defaults::answer`; the
//! biography's loop runs only with a feed.

use crate::biography as bio;
use crate::engine::Defaults;
use crate::machine::Machine;
use crate::screenbits as sb;
use crate::sheetbuttons as sheet;

/// The routines ported here, by address; None for the rest.
pub fn route(m: &mut Machine, d: &mut Defaults, addr: u32, args: &[u32]) -> Option<u32> {
    let a = |i: usize| args.get(i).copied().unwrap_or(0);
    let h = &mut By(d);
    match addr {
        0x3_BAD0 => {
            let _ = sheet::name_box(m, h);
        }
        0x3_BB48 => {
            let _ = sheet::inventory(m, h);
        }
        0x3_BB8D => sheet::faction_line(m, a(0)),
        0x3_BC48 => {
            let _ = sheet::factions(m, h);
        }
        0x3_BD06 => {
            let _ = sheet::spellbook(m, h);
        }
        0x3_BD44 => sheet::primary_skills(m, h),
        0x3_BD65 => sheet::major_skills(m, h),
        0x3_BD89 => sheet::minor_skills(m, h),
        0x3_C400 => {
            let _ = sheet::class_help(m, h);
        }
        0x3_C4A0 => {
            let _ = sheet::logbook(m, h);
        }
        0x3_C522 => sheet::nothing(),
        0x3_C53A => sheet::attribute(m, h, a(0)),
        0x3_C9C1 => sheet::trainer(m, h, a(0)),
        0x3_D3F0 => sheet::close_text(m, h),
        // the biography's loop waits for a click on its third button: fed
        // as the modal screens' are (without a feed nothing could close
        // it: a default)
        0x2_55B7 if h.0.feed.is_some() => {
            let _ = bio::show(m, h);
        }
        0x2_54E2 => {
            let _ = bio::page_down(m);
        }
        0x2_5539 => {
            let _ = bio::page_up(m);
        }
        0x2_576B => {
            let _ = bio::draw(m, h);
        }
        0x2_581C => return Some(bio::count_lines(m).unwrap_or(0)),
        0x2_4BD9 => bio::pick_answer(m),
        0x5_D3DB => sb::icon_sheet(m, h),
        0x5_D3FD => sb::icon_spellbook(m, h),
        0x5_D41F => sb::icon_use(m, h),
        0x5_D45D => sb::icon_inventory(m, h),
        0x5_D4F2 => sb::icon_4259c(m, h),
        0x5_D514 => sb::icon_98651(m, h),
        0x5_D531 => sb::icon_map(m, h, a(0)),
        0x5_D566 => sb::icon_717ec(m, h),
        0x5_D583 => sb::icon_4330a(m, h),
        0x6_AB2B => sb::log_back(m, h),
        0x6_AB67 => sb::log_on(m, h),
        0x6_B072 => sb::log_clear(m, a(0), a(1)),
        0x7_5AE9 => sb::click_75ae9(m, h),
        0x7_5B18 => sb::click_75b18(m, h),
        0x7_5B3F => sb::click_75b3f(m, h),
        0x7_5D73 => sb::click_75d73(m, h),
        0x7_5D9A => sb::click_75d9a(m, h),
        0x7_5DC1 => sb::click_75dc1(m, h),
        0x5_A54A => sb::book_5a54a(m, h, a(0), a(1), a(2)),
        _ => return None,
    }
    Some(0)
}

struct By<'a>(&'a mut Defaults);

impl sheet::SheetHooks for By<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.answer(m, addr, args)
    }
}

/// The biography's loop notes the held buttons, polls the mouse and then
/// shows the frame (CDD81): each frame shown takes the front end's next
/// input, its mouse kept for the next poll.
impl bio::BioHooks for By<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            0xC_DD81 => {
                self.0.present_unread(m);
                0
            }
            0x12_B136 => {
                self.0.mouse_read(m);
                0
            }
            _ => self.0.answer(m, addr, args),
        }
    }
}

impl sb::ScreenHooks for By<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.answer(m, addr, args)
    }
}
