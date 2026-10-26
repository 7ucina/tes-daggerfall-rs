//! The Engine's spell casting: 5ABE6, the cast proper, runs for real
//! (effect::cast) wherever the game reaches it by address - the
//! spellbook's cast of a chosen spell (5AE5F), a held spell let go on a
//! creature (click.c), the queued missile hits (7D7BA). What the spell
//! runtime reaches beyond the rules goes back to `Defaults::answer`
//! (its message lines and boxes kept as text, the paper doll drawn by
//! the port, sound and XnGine by default).

use crate::damage::DamageHooks;
use crate::engine::Defaults;
use crate::machine::Machine;

/// 5ABE6(spell, target, forced) for real. No stale stack in a front end
/// (the landing's word is 0, as the port's other casts without one).
pub fn cast(d: &mut Defaults, m: &mut Machine, spell: u32, target: u32, forced: u32) {
    let _ = crate::effect::cast(m, &mut Casting(d), spell, target, forced, 0);
}

/// 5A72F: a minute of `creature`'s effects (effect::tick_effects) over
/// the same hooks.
pub fn tick(d: &mut Defaults, m: &mut Machine, creature: u32) {
    let _ = crate::effect::tick_effects(m, &mut Casting(d), creature);
}

/// The spell runtime's hooks over the Engine's defaults.
pub(crate) struct Casting<'a>(pub(crate) &'a mut Defaults);

impl Casting<'_> {
    fn by(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.answer(m, addr, args)
    }
}

/// A disease's day (65C38, time passing's walk): fatigue (7242F) by
/// address.
impl crate::disease::TickHooks for Casting<'_> {
    fn fatigue(&mut self, m: &mut Machine, amount: u32) {
        self.by(m, 0x7_242F, &[amount]);
    }
}

impl crate::spell::SpellHooks for Casting<'_> {
    fn message(&mut self, m: &mut Machine, text: u32) {
        self.by(m, 0x7_CBA1, &[text]);
    }
}

impl DamageHooks for Casting<'_> {
    fn open_case(&mut self, m: &mut Machine, crime: u32) -> Option<()> {
        self.by(m, 0x2_0C87, &[crime]);
        Some(())
    }
    fn screen(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.by(m, addr, args)
    }
    fn faction_event(&mut self, m: &mut Machine, faction: u32, delta: u32) {
        self.by(m, 0x1_B470, &[faction, delta]);
    }
    fn message_id(&mut self, m: &mut Machine, id: u32, flag: u32) {
        self.by(m, 0x3_F09F, &[id, flag]);
    }
    fn hurt_effect(&mut self, m: &mut Machine, obj: u32) {
        self.by(m, 0x2_F490, &[obj, 0, 2]);
    }
    fn transform(&mut self, m: &mut Machine, item: u32, obj: u32) {
        self.by(m, 0x7_97E2, &[item, obj]);
    }
    fn quest_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.by(m, addr, args)
    }
    fn sound(&mut self, m: &mut Machine, id: u32, obj: u32, vol: u32) {
        self.by(m, 0x6_9938, &[id, obj, vol]);
    }
    fn message(&mut self, m: &mut Machine, text: u32) {
        self.by(m, 0x7_CBA1, &[text]);
    }
    fn loot(&mut self, m: &mut Machine, obj: u32, place: u32) {
        self.by(m, 0x2_257C, &[obj, 0, place, 0]);
    }
    fn break_item(&mut self, m: &mut Machine, item: u32) -> Option<()> {
        self.by(m, 0x9_6F95, &[item]);
        Some(())
    }
    fn infected(&mut self, m: &mut Machine) -> u32 {
        self.by(m, 0x6_7270, &[])
    }
    fn strike_effect(&mut self, m: &mut Machine, attacker: u32, target: u32, spell: u32) {
        self.by(m, 0x5_AAE4, &[attacker, target, spell]);
    }
}

impl crate::itemgen::ItemHooks for Casting<'_> {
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

impl crate::missile::MissileHooks for Casting<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.by(m, addr, args)
    }
}

impl crate::effect::EffectHooks for Casting<'_> {
    fn notice(&mut self, m: &mut Machine, text: u32, flag: u32) {
        self.by(m, 0x3_EC2A, &[text, flag]);
    }
    fn paper_doll(&mut self, m: &mut Machine) {
        self.by(m, 0x5_8E15, &[0, 0]);
    }
    fn hands(&mut self, m: &mut Machine) {
        self.by(m, 0x7_28D2, &[]);
    }
    fn pick_list(&mut self, m: &mut Machine, list: u32) {
        self.by(m, 0x7_D3CA, &[list]);
    }
    fn release_channel(&mut self, m: &mut Machine) {
        self.by(m, 0x8_2487, &[]);
    }
    fn ask(&mut self, m: &mut Machine, args: [u32; 7]) {
        self.by(m, 0x7_D62B, &args);
    }
    fn stray_text(&mut self, m: &mut Machine) {
        self.by(m, 0x1_D739, &[]);
    }
    fn equip_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.by(m, addr, args)
    }
}
