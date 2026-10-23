//! rest.c: resting, recovery, fatigue and breath.
//!
//! Creature block (object + 47h):
//!   +28 endurance (word)        +43 race (8 vampire, 7 Argonian)
//!   +7C/+7E health and its maximum
//!   +8D/+8F spell points and their maximum
//!   +234 word: class flags (8: no spell-point recovery)
//!   +236 byte: recovery bonuses (4 always, 1 in sunlight, 2 in darkness)
//! Player record ([195BE0], the player's block): +20/+28 current STR/END,
//! +30/+38 their base values, +9B fatigue (word, 64 per point), +9D the
//! Medical skill's value, +103 Swimming's, +74 house, +78 ship, +1FD time
//! of the last feeding (vampires).
//! The rest state at 1A4A28 (image), 1A4A2C, 190D1A, 190DD0, 190CBC.

use crate::character::add_skill_uses;
use crate::guild::membership;
use crate::machine::Machine;
use crate::time::{TimeHooks, pass_time};
use crate::random::range;
use crate::spell::in_sunlight;
use crate::tavern;

/// The ported death (2ECBE) for the player: on that path it only sounds
/// and starts the end countdown.
struct Death<'a, H: RestHooks>(&'a mut H);

impl<H: RestHooks> crate::damage::DamageHooks for Death<'_, H> {
    fn sound(&mut self, m: &mut Machine, id: u32, obj: u32, vol: u32) {
        self.0.sound(m, id, obj, vol)
    }
    fn guards_near(&mut self, _: &mut Machine) -> u32 {
        unreachable!("the player's death only sounds")
    }
    fn surrender(&mut self, _: &mut Machine, _: u32) {
        unreachable!("the player's death only sounds")
    }
    fn faction_event(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!("the player's death only sounds")
    }
    fn message_id(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!("the player's death only sounds")
    }
    fn hurt_effect(&mut self, _: &mut Machine, _: u32) {
        unreachable!("the player's death only sounds")
    }
    fn player_hurt(&mut self, _: &mut Machine, _: i32) {
        unreachable!("the player's death only sounds")
    }
    fn transform(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!("the player's death only sounds")
    }
    fn quest_call(&mut self, _: &mut Machine, _: u32, _: &[u32]) -> u32 {
        unreachable!("the player's death only sounds")
    }
    fn message(&mut self, _: &mut Machine, _: u32) {
        unreachable!("the player's death only sounds")
    }
    fn loot(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!("the player's death only sounds")
    }
    fn break_item(&mut self, _: &mut Machine, _: u32) -> Option<()> {
        unreachable!("the player's death only sounds")
    }
    fn infected(&mut self, _: &mut Machine) -> u32 {
        unreachable!("the player's death only sounds")
    }
    fn strike_cast(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!("the player's death only sounds")
    }
    fn strike_effect(&mut self, _: &mut Machine, _: u32, _: u32, _: u32) {
        unreachable!("the player's death only sounds")
    }
}

/// 2ECBE on the player object (it is [195AA0] at both call sites, so the
/// ported death takes its player path, which cannot fault).
fn player_dies(m: &mut Machine, h: &mut impl RestHooks, obj: u32) {
    crate::damage::die(m, &mut Death(h), obj).expect("the player's death does not fault");
}

pub const PLAYER: u32 = 0x19_5BE0;
pub const PLAYER_OBJECT: u32 = 0x19_5AA0;
pub const CLOCK: u32 = 0x19_5BF4;
/// The BIOS tick count.
pub const TICKS: u32 = 0x46C;
/// Nonzero: fatigue is not tracked (the player is dead or in a movie).
const NO_FATIGUE: u32 = 0x19_5D7C;
/// Nonzero: in a dungeon (passing out kills there).
const IN_DUNGEON: u32 = 0x19_5B14;
const COLOUR: u32 = 0x12_B508;
const PASSED_OUT: u32 = 0x19_62A4;
const BREATH: u32 = 0x19_5CDC;
const BREATH_TICKS: u32 = 0x1A_4A24;
/// How deep passing out may recurse before the port gives up (the
/// original recurses without end when STR+END is not positive).
const MAX_DEPTH: u32 = 64;

/// Time passing (time.rs) runs for real; its own unported callees go to
/// TimeHooks::call.
pub trait RestHooks: TimeHooks {
    /// 3F09F: show message `id`.
    fn message(&mut self, m: &mut Machine, id: u32);
    /// 3EC2A: show the text at `text`.
    fn notice(&mut self, m: &mut Machine, text: u32);
    /// 69938: a sound at an object (the player's death sound, from the
    /// ported death 2ECBE).
    fn sound(&mut self, m: &mut Machine, id: u32, obj: u32, vol: u32);
    /// 144D00: the breath bar (x, y, w, h).
    fn draw_breath(&mut self, m: &mut Machine, x: u32, y: u32, w: u32, h: u32);
    /// 7DF35: the record of the building the object is in, or 0.
    fn building(&mut self, m: &mut Machine, object: u32) -> u32;
    /// 40C87: the guards' warning (trespassing).
    fn warn(&mut self, m: &mut Machine, n: u32);
    /// 6CB53: load the image file named at `name`; returns its buffer.
    fn load_image(&mut self, m: &mut Machine, name: u32) -> u32;
}

/// A vampire who has not fed for 960 minutes recovers nothing.
fn starving(m: &Machine, race_of: u32) -> bool {
    let p = m.r32(PLAYER);
    m.r8(race_of + 0x43) == 8 && m.r32(CLOCK).wrapping_sub(m.r32(p + 0x1FD)) > 0x3C0
}

/// 71606: an hour of rest for `object`: health by (60, +40 with a
/// bonus) + the player's Medical skill per mille of the maximum, plus
/// (END - 50)/10, at least 1; an eighth of the *player's* base fatigue;
/// an eighth of the spell points. The player's Medical skill gets a use.
pub fn recover_hour(m: &mut Machine, h: &mut impl RestHooks, object: u32) -> Option<()> {
    recover(m, h, object, 0)
}

fn recover(m: &mut Machine, h: &mut impl RestHooks, object: u32, depth: u32) -> Option<()> {
    let b = object.wrapping_add(0x47);
    if starving(m, b) {
        return Some(());
    }
    let flags = m.r8(b + 0x236);
    let mut rate: i32 = 0x3C;
    if flags != 0
        && (flags & 4 != 0 || (flags & 1 != 0 && in_sunlight(m)) || (flags & 2 != 0 && !in_sunlight(m)))
    {
        rate += 0x28;
    }
    let p = m.r32(PLAYER);
    rate += m.r16(p + 0x9D) as i16 as i32;
    add_skill_uses(m, 0, 1);
    let max = m.r16(b + 0x7E) as i16 as i32;
    let end = m.r16(b + 0x28) as i16 as i32;
    let heal = (max.wrapping_mul(rate) / 1000 + (end - 0x32) / 10).max(1);
    let hp = m.r16(b + 0x7C).wrapping_add(heal as u16);
    m.w16(b + 0x7C, hp);
    if hp as i16 > m.r16(b + 0x7E) as i16 {
        m.w16(b + 0x7C, m.r16(b + 0x7E));
    }
    let p = m.r32(PLAYER);
    let base = (m.r16(p + 0x30) as i16 as i32 + m.r16(p + 0x38) as i16 as i32).wrapping_shl(6) >> 3;
    fatigue(m, h, base, depth)?;
    if m.r16(b + 0x234) & 8 == 0 && (m.r16(b + 0x8D) as i16) < m.r16(b + 0x8F) as i16 {
        let sp = (m.r16(b + 0x8D) as i16 as i32).wrapping_add((m.r16(b + 0x8F) as i16 as i32) >> 3);
        m.w16(b + 0x8D, sp as u16);
        if m.r16(b + 0x8D) as i16 > m.r16(b + 0x8F) as i16 {
            m.w16(b + 0x8D, m.r16(b + 0x8F));
        }
    }
    Some(())
}

/// 7242F: change the player's fatigue by `delta`, capped at (STR + END)
/// x 64 of the current attributes. At 0 the player passes out: in a
/// dungeon that kills; elsewhere an hour passes and is rested (which
/// can pass out again - endlessly when STR+END is not positive: None).
pub fn change_fatigue(m: &mut Machine, h: &mut impl RestHooks, delta: i32) -> Option<()> {
    fatigue(m, h, delta, 0)
}

fn fatigue(m: &mut Machine, h: &mut impl RestHooks, delta: i32, depth: u32) -> Option<()> {
    if m.r32(NO_FATIGUE) != 0 {
        return Some(());
    }
    let p = m.r32(PLAYER);
    let mut f = (m.r16(p + 0x9B) as i32).wrapping_add(delta);
    let max = (m.r16(p + 0x20) as i16 as i32 + m.r16(p + 0x28) as i16 as i32).wrapping_shl(6);
    if f > max {
        f = max;
    }
    m.w16(p + 0x9B, f as u16);
    if f >= 1 {
        return Some(());
    }
    m.w8(COLOUR, 0x92);
    m.w16(p + 0x9B, 0);
    let obj = m.r32(PLAYER_OBJECT);
    if m.r32(IN_DUNGEON) != 0 {
        h.message(m, 0x430);
        player_dies(m, h, obj);
        return Some(());
    }
    if depth >= MAX_DEPTH {
        return None;
    }
    h.message(m, 0x42F);
    m.w8(PASSED_OUT, 1);
    pass_time(m, h, 0x3C)?;
    recover(m, h, obj, depth + 1)?;
    m.w8(PASSED_OUT, 0);
    Some(())
}

/// 72360: the fatigue a moment of play costs: 11 points (in 64ths),
/// 44 when swimming fails a Swimming roll (Argonians never roll; the
/// skill gets a use either way), 88 or 22 in the two exhausting states.
/// Nothing while resting (mode 10h/13h) or paused.
pub fn tick_fatigue(m: &mut Machine, h: &mut impl RestHooks) -> Option<()> {
    let mode = m.r8(0x19_6274);
    if mode == 0x10 || mode == 0x13 {
        return Some(());
    }
    if m.r32(0x18_DDE4) != 0 && m.r8(0x19_59AC) & 3 == 0 {
        return Some(());
    }
    let mut delta: i32 = -11;
    let p = m.r32(PLAYER);
    if m.r8(0x19_627D) != 0 && m.r8(p + 0x43) != 7 {
        let swim = m.r16(p + 0x103) as i16 as i32;
        if range(m, 1, 100)? > swim {
            delta = -44;
        }
        add_skill_uses(m, 0x11, 1);
    }
    if m.r8(0x19_40D9) & 0x10 != 0 {
        delta = -88;
    }
    if m.r8(0x19_40DB) & 0x20 != 0 {
        delta = -22;
    }
    change_fatigue(m, h, delta)
}

/// 72517: breath under water (state 6Bh): END/2 (END capped at 100) up
/// to 50, + 3 per point of a water-breathing item's byte, one lost per
/// 18 ticks (Argonians keep it on odd ticks); out of breath is death.
pub fn breath(m: &mut Machine, h: &mut impl RestHooks) {
    let p = m.r32(PLAYER);
    let mut end = m.r16(p + 0x28) as i16 as i32;
    if m.r8(0x18_7CA8) == 0 {
        return;
    }
    end = end.min(100);
    if m.r8(0x19_6283) != 0x6B {
        m.w32(BREATH, 0);
        m.w32(BREATH_TICKS, m.r32(TICKS));
        return;
    }
    if m.r8(p + 0x8B) & 8 != 0 {
        return;
    }
    if m.r32(BREATH) == 0 {
        m.w32(BREATH, ((end >> 1).min(0x32)) as u32);
        // 702A0 for guild 95h, which (sign-extended) no guild byte matches:
        // a membership of faction 0 is found (kept)
        let item = membership(m, 0x95);
        if item != 0 {
            let more = m.r8(item) as u32 * 3;
            m.w32(BREATH, m.r32(BREATH).wrapping_add(more));
        }
    }
    let now = m.r32(TICKS);
    if now.wrapping_sub(m.r32(BREATH_TICKS)) > 0x12 {
        m.w32(BREATH, m.r32(BREATH).wrapping_sub(1));
        if m.r8(p + 0x43) == 7 && now & 1 != 0 {
            m.w32(BREATH, m.r32(BREATH).wrapping_add(1));
        }
        m.w32(BREATH_TICKS, m.r32(TICKS));
    }
    m.w8(COLOUR, 0x91);
    let left = m.r32(BREATH) as i32;
    if (end >> 3) + 4 > left {
        m.w8(COLOUR, 0xF6);
    }
    if left != 0 {
        let two = (m.r16(BREATH) as u32).wrapping_mul(2);
        let y = (0x78u32.wrapping_sub(two)) as u16 as i16 as i32 as u32;
        let hgt = (two as u16 as i16) as i32 as u32;
        h.draw_breath(m, 0x136, y, 6, hgt);
    }
    if m.r32(BREATH) == 0 {
        let obj = m.r32(PLAYER_OBJECT);
        player_dies(m, h, obj);
    }
}

/// 7269F: may the player rest here? On a ship close to it (world id
/// below 1000), yes; outdoors (1789FA = 1) yes unless in a town street
/// of the wrong kind (the guards object, message 11h); indoors (= 2)
/// only in a rented tavern room, a guild hall with the right membership,
/// or one's own house (else the guards object). A rented room puts the
/// camera at its bed (tavern.rs 1F525). None where the original faults.
pub fn can_rest(m: &mut Machine, h: &mut impl RestHooks) -> Option<u32> {
    m.guard(|m| can_rest_body(m, h))
}

fn can_rest_body(m: &mut Machine, h: &mut impl RestHooks) -> u32 {
    let p = m.r32(PLAYER);
    let world = m.r32(0x19_5AC4);
    if m.r32(p + 0x78) != 0 && (m.r32(world + 0x1F) >> 16) < 1000 {
        return 1;
    }
    match m.r8(0x17_89FA) {
        1 => {
            if m.r16(world + 0x1B) == 0xFFFF {
                return 1;
            }
            let kind = m.r8(m.r32(0x19_5BDC) + 0x22);
            if kind == 4 || kind == 7 || kind > 9 {
                return 1;
            }
            m.w8(0x19_627E, 8);
            h.warn(m, 1);
            h.message(m, 0x11);
            0
        }
        2 => {
            let here = m.r32(0x19_5A9C);
            if m.r8(here + 0x18) == 0xF {
                m.w32(0x19_5AF0, here);
                if tavern::rented(m) == 0 {
                    let text = m.r32(0x18_5087);
                    h.notice(m, text);
                    return 0;
                }
                tavern::use_room(m);
                return 1;
            }
            if m.r16(here + 0x12) == 0x29 && membership(m, 2) != 0 {
                tavern::use_room(m);
                return 1;
            }
            if m.r32(here + 0x14) != m.r32(m.r32(PLAYER) + 0x74) {
                m.w8(0x19_627E, 8);
                h.warn(m, 1);
                return 0;
            }
            1
        }
        _ => 1,
    }
}

/// 72851: has the rented room's time run out? (a tavern, 18h = 0Fh,
/// with a rented room, flag 2 at +0Fh, whose end at +2 is past).
pub fn room_expired(m: &mut Machine, h: &mut impl RestHooks) -> u32 {
    let obj = m.r32(0x19_5AA4);
    let rec = h.building(m, obj);
    if rec == 0 || m.r8(rec + 0x18) != 0xF {
        return 0;
    }
    (m.r8(rec + 0xF) & 2 != 0 && m.r32(CLOCK) > m.r32(rec + 2)) as u32
}

/// 717EC: start resting: refused to a starving vampire (24h), in a
/// dungeon unless the level allows it (162h), with enemies about or
/// when hunted (163h); otherwise the rest screen is loaded and the rest
/// state set up.
pub fn start_rest(m: &mut Machine, h: &mut impl RestHooks) {
    m.w8(0x1A_4A2C, 0);
    m.w32(0x1A_4A28, 0);
    let p = m.r32(PLAYER);
    if starving(m, p) {
        h.message(m, 0x24);
        return;
    }
    if m.r32(IN_DUNGEON) != 0 && m.r8(0x19_5AE8) & 0x20 == 0 {
        m.w8(COLOUR, 0x92);
        h.message(m, 0x162);
        return;
    }
    if m.r32(0x19_5AB8) != 0 {
        return;
    }
    if m.r8(0x19_627D) != 0 || m.r8(0x19_62A0) != 0 || (m.r8(p + 0x89) & 8 != 0 && m.r8(0x19_6277) == 0) {
        m.w8(COLOUR, 0x92);
        h.message(m, 0x163);
        return;
    }
    let img = h.load_image(m, 0x17_60A4);
    m.w32(0x1A_4A28, img);
    m.w8(0x19_6274, 0x10);
    m.w8(0x19_6272, 1);
    m.w8(0x19_0D1A, 0);
    m.w16(0x19_0DD0, 0);
    m.w32(0x19_0CBC, m.r32(TICKS));
    m.w8(0x18_7CA8, 0);
    m.w8(0x19_6299, 0);
}
