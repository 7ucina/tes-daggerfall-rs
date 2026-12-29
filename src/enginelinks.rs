//! The Engine's links between ported routines: the ones another ported
//! routine asks for by its address (because its own generator stubs it)
//! and nothing else answered, so that the game went on as if they had done
//! nothing - a creature's spell cast (5B107), a weapon's wear and spells,
//! fatigue, diseases, the court (40FC1, 20C87), the inventory opened by a
//! button (926AD), a building's name said (7653C), the news and rumours,
//! the regions' tables for the quests, the bank's buttons (186E24's
//! handlers), a book's pages and a library's pick. Each runs its port here, over the
//! hook sets the frame and the spell runtime already use.

use crate::building::ByCall as Rooms;
use crate::engine::{Defaults, Screens};
use crate::enginecast::Casting;
use crate::enginemove::Clicking;
use crate::frame::ByCall;
use crate::machine::Machine;
use crate::{bank, damage, disease, effect, enter, guild, inventory, invwin, money, object, rest, rumour, tavern};

/// The BIOS tick counter.
const TICKS: u32 = 0x46C;

/// The routine at `addr` for real, or None when it isn't one of these.
pub fn route(m: &mut Machine, d: &mut Defaults, addr: u32, args: &[u32]) -> Option<u32> {
    let a = |i: usize| args.get(i).copied().unwrap_or(0);
    let r = match addr {
        // --- spells (effect.rs, spell.rs; no stale stack in a front end) ---
        0x5_B107 => effect::dispatch(m, &mut Casting(d), a(0), a(1), a(2), 0),
        0x5_AAE4 => effect::add_effect(m, &mut Casting(d), a(0), a(1), a(2), 0).map(|c| c as u32),
        0x5_A9F8 => effect::strike_cast(m, &mut Casting(d), a(0), a(1), 0).map(|c| c as u32),
        0x5_AFD5 => effect::start_held(m, &mut Casting(d), a(0), 0).map(|_| 1),
        0x5_B772 => Some(crate::spell::has_effect(m, a(0), a(1), a(2))),
        0x8_A4E4 => effect::end_effect(m, a(0)).map(|_| 0),
        0x4_204E => {
            crate::spellbook::effect_help(m, &mut Screens(d), a(0));
            Some(0)
        }
        0x3_6F69 => crate::spellmaker::open(m, &mut ByCall::new(d), a(0)),
        // --- hurt, disease, fatigue, death (damage.rs, disease.rs, rest.rs) ---
        0x2_ECBE => damage::die(m, &mut ByCall::new(d), a(0)).map(|_| 0),
        0x2_F369 => damage::black_out(m, &mut ByCall::new(d)).map(|_| 0),
        // C9F08: the BIOS clock; black_out waits on it, so a frame goes by
        // at each look (a tick, without a front end)
        0xC_9F08 => {
            if d.feed.is_some() {
                d.present(m);
            } else {
                m.w32(TICKS, m.r32(TICKS).wrapping_add(1));
            }
            Some(crate::xninit::bios_clock(m))
        }
        0x6_5937 => disease::catch_disease(m, a(0), a(1), a(2), a(3)).map(|_| 0),
        0x6_7270 => Some(disease::is_werebeast(m) as u32),
        0x7_242F => rest::change_fatigue(m, &mut ByCall::new(d), a(0) as i32).map(|_| 0),
        0x7_212B => {
            rest::end_rest(m, &mut ByCall::new(d));
            Some(0)
        }
        0x7_97E2 => crate::creature::transform(m, &mut Rooms(&mut ByCall::new(d)), a(0), a(1)).map(|_| 0),
        // who hears a blow or a shot (63DDC's test)
        0x6_328F => crate::ai::hears(m, a(0), a(1), a(2), a(3)),
        0x6_3495 => crate::creature::spawn(m, &mut ByCall::new(d), a(0), 0),
        0x7_8DDD => crate::monster::outfit(m, &mut ByCall::new(d), a(0)).map(|_| 0),
        0x2_66C7 => crate::spawn::spawn_placed(m, &mut ByCall::new(d), a(0)).map(|_| 0),
        // --- the court, factions, guilds (crime.rs, faction.rs, guild.rs) ---
        0x4_0FC1 => {
            let mut b = ByCall::new(d);
            damage::surrender(m, &mut Yielding(&mut b), a(0)).map(|_| 0)
        }
        0x2_0C87 => crate::crime::open_case(m, &mut ByCall::new(d), a(0)),
        0x1_B470 => {
            crate::faction::rep_event(m, a(0), a(1));
            Some(0)
        }
        0x7_0370 => {
            guild::count_toward(m, &mut Infected, a(0), a(1));
            Some(0)
        }
        0x7_0624 => guild::join(m, a(0), a(1)),
        // --- rumours and the news (rumour.rs) ---
        0x1_CF3E => rumour::write(m, d, a(0), a(1), a(2), a(3), a(4)).map(|_| 0),
        0x1_D113 => rumour::open(m).map(|_| 0),
        0x1_D176 => {
            rumour::close(m);
            Some(0)
        }
        0x1_D8AD => rumour::compact(m, d).map(|_| 0),
        0x1_D739 => rumour::show_news(m, &mut rumour::ByCall(d)).map(|_| 0),
        // --- items (inventory.rs, magicitem.rs, money.rs, potion.rs) ---
        0x6_0270 => inventory::wear(m, &mut Rooms(&mut ByCall::new(d)), a(0), a(1)).map(|_| 0),
        0x6_01ED => inventory::weapon_wear(m, &mut Rooms(&mut ByCall::new(d)), a(0), a(1)).map(|_| 0),
        0x6_077F => crate::magicitem::artifact(m, &mut ByCall::new(d), a(0), a(1)).map(|_| 0),
        0x8_F89A => crate::potion::choose(m, &mut ByCall::new(d), a(0)).map(|_| 0),
        // the potion maker's buttons: the ingredients a row up and down,
        // the mixing, the recipes carried
        0x8_EE48 => {
            crate::potion::scroll_up(m);
            Some(0)
        }
        0x8_EE7A => {
            crate::potion::scroll_down(m);
            Some(0)
        }
        0x8_EEBC => crate::potion::mix(m, &mut ByCall::new(d)).map(|_| 0),
        0x8_F1B2 => {
            crate::potion::recipe_list(m, &mut ByCall::new(d));
            Some(0)
        }
        // the item maker's (185AF4): a tab, its list a row up and down
        0x5_67CA => {
            crate::itemmaker::category(m, a(0));
            Some(0)
        }
        0x9_3EE5 => {
            invwin::scroll_up(m, invwin::LEFT_TOP);
            Some(0)
        }
        0x9_3F0C => {
            invwin::scroll_down(m, invwin::LEFT_TOP, invwin::LEFT_TOTAL);
            Some(0)
        }
        // the spell shop's Exit (1874FD), the spellbook's icon (17B6DC)
        0x4_1D27 => crate::spellbook::close(m, &mut Screens(d)).map(|_| 0),
        0x3_9993 => {
            crate::spellmaker::icon_button(m);
            Some(0)
        }
        0x4_A3EC => Some(money::carried_weight(m, a(0))),
        0x7_D723 => money::flush_deletes(m).map(|_| 0),
        0x7_F2A8 => Some(money::can_afford(m, a(0))),
        0x7_F1E3 => money::take_gold(m, a(0)).map(|_| 0),
        0x7_5172 => crate::building::book_title(m, a(0), a(1)).map(|_| 0),
        // --- objects (object.rs, sweep.rs) ---
        0x8_DCE3 => object::create_child(m, a(0), a(1), a(2)),
        0x8_DD46 => Some(object::move_to(m, a(0), a(1))),
        0x8_E6C5 => Some(object::find_item(m, a(0), a(1) as u16, a(2) as u16)),
        0x8_EB88 => Some(object::new_id(m, a(0))),
        0x7_DC28 => crate::sweep::sweep(m, &mut ByCall::new(d)).map(|_| 0),
        // --- windows (invwin.rs, tavern.rs, charsheet.rs, msgbox.rs) ---
        0x9_26AD => invwin::open(m, &mut Rooms(&mut ByCall::new(d)), a(0), a(1), a(2)),
        0x9_3BD9 => invwin::gold_picture(m, a(1), a(2)).map(|_| 0),
        0x1_EE84 => tavern::open(m, &mut ByCall::new(d), a(0)),
        0x1_F0C5 => tavern::close(m, &mut ByCall::new(d)).map(|_| 0),
        0x3_BDB0 => crate::charsheet::skills(m, &mut ByCall::new(d), a(0), a(1)).map(|_| 0),
        0x3_C5A4 => {
            crate::charsheet::points_at(m, a(0));
            Some(0)
        }
        0x5_5748 => crate::custom::describe(m),
        0x3_F557 => {
            crate::msgbox::close(m, &mut Screens(d));
            Some(0)
        }
        // 3F358: the box's frame, where another screen keeps it up itself
        // (the spellmaker's settings, the bank's question, a quest's offer)
        0x3_F358 => {
            d.box_frame(m);
            Some(0)
        }
        0x7_CD98 => crate::panel::frame(m).map(|_| 0),
        0x5_A5D2 => crate::screen::text_centred(m, a(1) as i32, a(2) as i32, a(0)).map(|_| 0),
        0x4_2E24 => crate::input::step_mode(m, &mut Screens(d), a(0)).map(|_| 0),
        0x7_D068 => Some(crate::input::key_pressed(m, a(0) as u8)),
        // a creature's animation cleared as a save is loaded (7A23E)
        0xC_010F => {
            crate::xnanim::reset(m, a(0));
            Some(0)
        }
        // XnGine's: a picture shaded on, a spell's icon, a box filled (the
        // breath bar), a text
        0xC_B552 => crate::charsheet::shade_copy(m, a(0)).map(|_| 0),
        0xC_D20E => crate::spellbook::icon(m, a(0), a(1), a(2)).map(|_| 0),
        0x14_4D00 => crate::screen::fill(m, a(0) as i32, a(1) as i32, a(2), a(3)).map(|_| 0),
        0x12_DBCC => crate::screen::text(m, a(0) as i32, a(1) as i32, a(2)).map(|_| 0),
        // --- places (building.rs, keep.rs, click.rs, enter.rs, map.rs) ---
        // the book reader's page buttons (table 185BE4), the logbook's way
        // back from its copy page (186E08) and the spell settings' Exit
        0x5_A337 => {
            crate::book::back(m, &mut ByCall::new(d));
            Some(0)
        }
        0x5_A375 => {
            crate::book::on(m, &mut ByCall::new(d));
            Some(0)
        }
        0x6_B0ED => {
            crate::logbook::back(m, d);
            Some(0)
        }
        0x3_90AD => {
            crate::lastports::spell_flag(m);
            Some(0)
        }
        // a frame shown: a turn's own is the front end's, drawn after it. The
        // days in prison (217E7: the court's mode 15h, no rolls [196294]) go
        // by inside one turn, each shown
        0xC_DD81 if m.r8(0x19_6274) == 0x15 && m.r8(0x19_6294) == 1 => {
            d.present(m);
            crate::screen::after_shown(m, a(0));
            Some(0)
        }
        // 74ABA: a library's book picked from the popup ([195AE4])
        0x7_4ABA => {
            crate::building::book_picked(m, &mut ByCall::new(d), a(0));
            Some(0)
        }
        // bank.c's buttons (the bank's screen 6B6BB finds them in its table
        // 186E24): the account's page, the houses' and the ships'
        0x6_BCCC => {
            bank::deposit(m, &mut Screens(d));
            Some(0)
        }
        0x6_BD2D => {
            bank::withdraw(m, &mut Screens(d));
            Some(0)
        }
        0x6_BE24 => bank::cash_letters(m, &mut Screens(d)).map(|_| 0),
        0x6_BE5C => bank::buy_letter(m, &mut Screens(d)).map(|_| 0),
        0x6_BF30 => bank::repay(m, &mut Screens(d)).map(|_| 0),
        0x6_C008 => {
            bank::loan(m, &mut Screens(d));
            Some(0)
        }
        0x6_C0F7 => {
            bank::houses_page(m, &mut Screens(d));
            Some(0)
        }
        0x6_C153 => {
            bank::sell_house(m, &mut Screens(d));
            Some(0)
        }
        0x6_C1C9 => {
            bank::ships_page(m, &mut Screens(d));
            Some(0)
        }
        0x6_C225 => {
            bank::sell_ship(m, &mut Screens(d));
            Some(0)
        }
        0x6_C722 => {
            bank::pick_house(m);
            Some(0)
        }
        0x6_C76F => {
            bank::scroll_up(m);
            Some(0)
        }
        0x6_C796 => {
            bank::scroll_down(m);
            Some(0)
        }
        0x6_C7D2 => {
            bank::pick_ship(m);
            Some(0)
        }
        0x6_C818 => {
            bank::buy_house(m, &mut Screens(d));
            Some(0)
        }
        0x6_C924 => {
            bank::buy_ship(m, &mut Screens(d));
            Some(0)
        }
        0x6_C9C3 => {
            bank::back(m);
            Some(0)
        }
        0x7_653C => crate::building::look_at(m, &mut ByCall::new(d), a(1)).map(|_| 0),
        0x2_87BD => crate::keep::mark_place(m, d, a(0), a(1)).map(|_| 0),
        0x8_BD50 => crate::names::building_name(m, d, a(0)),
        // 1490D: the kind (its low byte) of a house's shelf (keep.rs)
        0x1_490D => Some(crate::keep::stocked_kind(a(0) & 0xFF) as u32),
        0x1_345E => Some(crate::click::pick_lock(m, &mut Clicking(d), a(0))),
        0x1_38E4 => {
            crate::attack::judge_lock(m, &mut ByCall::new(d), a(0));
            Some(0)
        }
        0x3_5D6D => crate::arrive::dungeon_block(m, &mut ByCall::new(d), a(0)).map(|_| 0),
        0x8_76AD => enter::relocate(m, &mut ByCall::new(d), a(0), a(1), a(2), a(3)).map(|_| 0),
        0x8_661C => Some(crate::arrive::in_area(m, a(0), a(1)) as u32),
        0x8_6397 => {
            crate::area::free(m, a(0));
            Some(0)
        }
        0x8_8213 => {
            crate::keep::mark_location(m, a(0), a(1));
            Some(0)
        }
        0x1_DD39 => crate::map::load_region(m, d, a(0)).map(|_| 0),
        0x1_DF08 => crate::map::load_names(m, d, a(0)).map(|_| 0),
        0x1_DFA2 => {
            crate::map::drop_names(m);
            Some(0)
        }
        0x2_001F => Some(crate::map::terrain_here(m)),
        // 4C274: a quest file picked by its letters (quests.rs)
        0x4_C274 => crate::quests::pick(m, [a(0) as u8, a(1) as u8, a(2) as u8, a(3) as u8], a(4) as u8),
        _ => return None,
    };
    Some(r.unwrap_or(0))
}

/// 40FC1's death (2ECBE) and court (20C87) over the frame's hooks.
struct Yielding<'a, 'b>(&'a mut ByCall<'b, Defaults>);

impl damage::YieldHooks for Yielding<'_, '_> {
    fn die(&mut self, m: &mut Machine, obj: u32) -> Option<()> {
        damage::die(m, self.0, obj)
    }
    fn open_case(&mut self, m: &mut Machine, crime: u32) -> Option<()> {
        crate::crime::open_case(m, self.0, crime).map(|_| ())
    }
}

/// The potion maker's notice, sound and recipes by their addresses.
impl crate::potion::RecipeHooks for ByCall<'_, Defaults> {
    fn notice(&mut self, m: &mut Machine, text: u32, arg: u32) {
        self.h.answer(m, 0x3_EC2A, &[text, arg]);
    }
    fn show(&mut self, m: &mut Machine, recipe: u32) {
        self.h.answer(m, 0x9_0426, &[recipe]);
    }
    fn list(&mut self, m: &mut Machine, names: u32) {
        self.h.answer(m, 0x7_D3CA, &[names]);
    }
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32) {
        self.h.answer(m, 0x6_9938, &[sound, source, volume]);
    }
}

/// 70370's question (67270: is the player a werebeast?).
struct Infected;

impl guild::GuildHooks for Infected {
    fn infected(&mut self, m: &mut Machine) -> u32 {
        disease::is_werebeast(m) as u32
    }
}

/// 42E24's message line by address.
impl crate::input::InputHooks for Screens<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.answer(m, addr, args)
    }
}
