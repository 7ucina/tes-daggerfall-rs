//! The last of the Engine's routines answered by default that are ported
//! or small (defaults-8): the quest interpreter on a guild hall 29958
//! (qcom.rs), an object's tree deleted 8DA91 (object.rs), the inventory
//! window's item pictures and marks 93A6A / 93DCB (invwin.rs), the
//! encounter's creature pick 25BDD (encounter.rs, run before the count
//! now), and smallbits.rs's left-behind notice 3C4DE, binding held 42F0F
//! (with 42E8C), recipe ready 9046D and table marks CDC99. What they reach
//! beyond goes back to `Defaults::answer`.

use crate::engine::Defaults;
use crate::frame::ByCall;
use crate::lastports::{self, LastHooks};
use crate::machine::Machine;
use crate::smallbits::{self, SmallHooks};

/// The routines ported here, by address; None for the rest.
pub fn route(m: &mut Machine, d: &mut Defaults, addr: u32, args: &[u32]) -> Option<u32> {
    let a = |i: usize| args.get(i).copied().unwrap_or(0);
    let r = match addr {
        0x2_9958 => {
            let _ = crate::qcom::run(m, d, a(0));
            0
        }
        0x8_DA91 => crate::object::delete_tree(m, a(0)).unwrap_or(0),
        0x9_3A6A => {
            let _ = crate::invwin::item_picture(m, &mut crate::building::ByCall(&mut ByCall::new(d)), a(0), a(1), a(2));
            0
        }
        0x9_3DCB => {
            let _ = crate::invwin::mark(m, &mut crate::building::ByCall(&mut ByCall::new(d)), a(0), a(1), a(2), a(3));
            0
        }
        0x2_5BDD => crate::encounter::creature(m, a(0)).unwrap_or(0),
        // 4CB5D: a person's own quest offer, a file rolled into [1961F5]
        // (building.rs, quests.rs's 4C274)
        0x4_CB5D => {
            let _ = crate::building::offer(m, a(0));
            0
        }
        0x3_C4DE => {
            smallbits::left_notice(m, &mut Small(d));
            0
        }
        0x4_2F0F => smallbits::binding_held(m, a(0)),
        0x4_2E8C => {
            smallbits::axis_split(m, a(0));
            0
        }
        0x9_046D => smallbits::recipe_ready(m, a(0)),
        // 3D01C(skill, n): a skill's uses counted (character.rs; walk.rs's
        // climbing 12h and running 3 reach it by address)
        // 873DE: leaving a house by its front door (building.rs)
        0x8_73DE => crate::building::leave_house(m, &mut ByCall::new(d)).map_or(0, |_| 0),
        // 74C10: a shop's shelf put back as its stock, run when the trade
        // window closes ([195ADC]; building.rs)
        0x7_4C10 => {
            crate::building::put_back(m);
            0
        }
        // 824C1: climbing ends with a step along the heading (walk.rs)
        0x8_24C1 => crate::walk::climb_end(m, d),
        0x3_D01C => {
            crate::character::add_skill_uses(m, a(0) as i32, a(1) as i32);
            0
        }
        0xC_DC99 => smallbits::mark_table(m, a(0)),
        0x8_C4E4 => {
            smallbits::number_field(m, a(0));
            0
        }
        0x6_87C5 => {
            let _ = smallbits::counter_offer(m, &mut Small(d));
            0
        }
        // defaults-9: today's holiday told 4B796 and the riding sound let
        // go 82487 (smallbits.rs); a magic item made 60430 (magicitem.rs,
        // the spell costs for real), an item given 97101 (inventory.rs)
        // and the game's free A0024 (heap.rs)
        0x4_B796 => {
            smallbits::holiday_notice(m, &mut Small(d));
            0
        }
        0x8_2487 => {
            smallbits::ride_sound_release(m, &mut Small(d));
            0
        }
        0x6_0430 => {
            let _ = crate::magicitem::magic_item(m, &mut crate::magicitem::RealItems(Costs), a(0), a(1));
            0
        }
        0x9_7101 => {
            let _ = crate::inventory::give_item_checked(m, a(0));
            0
        }
        0xA_0024 => {
            crate::heap::release(m, a(0), a(1), a(2));
            0
        }
        // audit-3's ported-but-unrouted: the yes/no question 7DDC9
        // (damage.rs's state, then the box 3F09F(id, 5); without a front
        // end feeding the box, answered yes as the travel map's has been),
        // the bank's screen 6BA50 (bankscreen.rs) and an item window
        // opened 922F6 (invwin.rs)
        0x7_DDC9 => {
            let id = crate::damage::question(m, a(0));
            d.answer(m, 0x3_F09F, &[id, 5]);
            if d.feed.is_none() {
                m.w8(0x19_6271, 1);
            }
            0
        }
        0x6_BA50 => {
            let _ = m.guard(|m| crate::bankscreen::draw(m, &mut ByCall::new(d)));
            0
        }
        0x9_22F6 => {
            let _ = crate::invwin::open_over(m, &mut crate::building::ByCall(&mut ByCall::new(d)), a(0), a(1), a(2));
            0
        }
        // the sheet's "other skills" list 3C0D3 and the attribute arrows
        // 3C8B2 (charsheet.rs; the button number in EAX)
        0x3_C0D3 => {
            let _ = crate::charsheet::other_skills(m, &mut ByCall::new(d));
            0
        }
        0x3_C8B2 => {
            crate::charsheet::arrow(m, a(0));
            0
        }
        // the spell library's pick 39C09 (spellmaker.rs), under a feed only
        // (it loops until the popup answers); the VGA page copy A1023 it
        // makes each frame is the frame shown to the front end
        0x3_9C09 if d.feed.is_some() => crate::spellmaker::pick_library(m, &mut ByCall::new(d)).unwrap_or(0),
        0xA_1023 if a(0) == 0xA_0000 => {
            d.present(m);
            0
        }
        // a quest's line noted in the logbook 6AED1 (logbook.rs)
        0x6_AED1 => {
            crate::logbook::add_entry(m, a(0), a(1), a(2));
            0
        }
        // talk's copy to the logbook: the button 15F1E and the append
        // 6B130 to copyfile.dat on the DOS model (logbook.rs)
        0x1_5F1E => {
            let _ = crate::logbook::copy_button(m, d);
            0
        }
        0x6_B130 => {
            let _ = crate::logbook::copy_append(m, d, a(0));
            0
        }
        // quests-4: the town people's range 405EB (arrive.rs), parse.c's
        // building stub 4A8B6 (always 0) and holiday name 4AA47 (calendar.rs)
        0x4_05EB => {
            crate::arrive::people_range(m);
            0
        }
        0x4_A8B6 => crate::text::no_building(),
        0x4_AA47 => crate::calendar::holiday_name(m, a(0), a(1)),
        // inpstr.c's editor loop 8C2D7 (textfield.rs; the town map's and
        // automap's find), under a feed only (it loops until a key
        // answers): each frame it shows (CDD81) the front end's next input
        0x8_C2D7 if d.feed.is_some() => {
            crate::textfield::editor(m, &mut Editing(d), a(0), a(1), a(2), a(3), a(4), a(5)).unwrap_or(0)
        }
        // the custom class saved 5559C (custom.rs: the file side on the DOS
        // model)
        0x5_559C => {
            let _ = crate::custom::save_class(m);
            0
        }
        // the spellmaker's name entry 37856 (spellmaker.rs): the box's EAX
        // (%sp's text)
        0x3_7856 => crate::spellmaker::name_entry(m, &mut Small(d)).unwrap_or(0),
        // final-4: the ported-but-unrouted. A running quest's message
        // 4A748 (text.rs; rumour.rs's quest rumour), a quest file started
        // 4BDB7 (qinit.rs; building.rs's first quest), everything below
        // an object deleted 8DA1C (object.rs; screenbits.rs's click)
        0x4_A748 => {
            let _ = crate::text::quest_message(m, d, a(0), a(1), 0);
            0
        }
        0x4_BDB7 => crate::qcom::load(m, d, a(0)).unwrap_or(0),
        0x8_DA1C => {
            let _ = crate::object::delete_children(m, a(0));
            0
        }
        // 78566(obj, kind): a creature made (creature.rs). Asked with no
        // arguments it's the loader's question for the stack word 78566
        // reads as its class index (qcom.rs's Loader): the frame's answer
        // (FrameHooks::stale), as the frame's own creatures get
        0x7_8566 => {
            let stale = crate::frame::FrameHooks::stale(d, m, 0x7_8566);
            if args.len() < 2 {
                return Some(stale);
            }
            let _ = crate::creature::create(m, &mut ByCall::new(d), a(0), a(1), stale);
            0
        }
        // A0ED9(line, file): the checker's call-site note in full (heap.rs),
        // its hook A8DB9(0) by address
        0xA_0ED9 => {
            crate::heap::site_call(m, a(0), a(1), |m| {
                d.answer(m, 0xA_8DB9, &[0]);
            });
            0
        }
        // XnGine's VGA retrace waits CD308 / CD31A (xnvga.rs): the
        // Engine's status port has the bit each wants at once
        0xC_D308 => {
            crate::xnvga::wait_retrace(&mut || 8);
            0
        }
        0xC_D31A => {
            crate::xnvga::wait_display(&mut || 0);
            0
        }
        // final-2 (lastports.rs): the setting page's number boxes 7CAEB
        // (its one caller, 38911, pushes the colours 91h / 9Ch, which the
        // frame's hook leaves off), the list popup 7D62B (the spellmaker's
        // effect slots' click 390D3 passes the id alone: its colours are
        // B, A, 0 / 65h, 64h, 0) and a recipe's ingredients chosen 90572
        // (8F89A, potion.rs, for real)
        0x7_CAEB => {
            let (c, s) = if args.len() < 7 { (0x91, 0x9C) } else { (a(5), a(6)) };
            lastports::number_box(m, &mut Small(d), a(0), a(1), a(2), a(3), a(4), c, s);
            0
        }
        0x7_D62B => {
            let r = if args.len() == 1 && a(0) == 0x6AC { [0xB, 0xA, 0, 0x65, 0x64, 0] } else { [a(1), a(2), a(3), a(4), a(5), a(6)] };
            lastports::list_popup(m, &mut Small(d), a(0), r[0], r[1], r[2], r[3], r[4], r[5]);
            0
        }
        0x9_0572 => {
            lastports::choose_recipe(m, &mut Recipe(d), a(0));
            0
        }
        _ => return None,
    };
    Some(r)
}

/// smallbits.rs's calls by address.
struct Small<'a>(&'a mut Defaults);

impl SmallHooks for Small<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.answer(m, addr, args)
    }
}

impl LastHooks for Small<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.answer(m, addr, args)
    }
}

/// 90572's choice 8F89A (potion.rs) for real.
struct Recipe<'a>(&'a mut Defaults);

impl LastHooks for Recipe<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if addr == 0x8_F89A {
            let _ = crate::potion::choose(m, &mut ByCall::new(self.0), args.first().copied().unwrap_or(0));
            return 0;
        }
        self.0.answer(m, addr, args)
    }
}

/// A magic item's enchantment points: 3A0C0, the spell's cost, for real.
struct Costs;

impl crate::item::ItemHooks for Costs {
    fn spell_cost(&mut self, m: &mut Machine, spell: u32, caster: u32) -> u32 {
        crate::spell::spell_cost(m, spell, caster).unwrap_or(0) as u32
    }
}

/// 8C2D7's calls under a feed: the frame it shows (CDD81) presented, the
/// front end's next input taken (its keys reach the field); the box's
/// clear (144D00) drawn; the rest by address.
struct Editing<'a>(&'a mut Defaults);

impl crate::picture::PictureHooks for Editing<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if addr == 0xC_DD81 {
            self.0.present(m);
            return 0;
        }
        // 144D00: the box cleared, for real (screen.rs)
        if addr == 0x14_4D00 {
            let a = |i: usize| args.get(i).copied().unwrap_or(0);
            let _ = crate::screen::fill(m, a(0) as i32, a(1) as i32, a(2), a(3));
            return 0;
        }
        self.0.answer(m, addr, args)
    }
}
