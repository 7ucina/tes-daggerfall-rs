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
//!
//! The rest screen (7193D, one call a frame while the mode [196274] is
//! 10h): [190D1A] its state - 0 choosing (rest for hours, rest until
//! healed, loiter), 1 the hours typed into the number entry ([195B8C]),
//! 2 counting the hours down, 3 counting up until healed; [190DD0] the
//! hours; [1A4A2C] loitering (no recovery, at most 3 hours); [1A4A20] the
//! ticks an hour takes on screen and [190CBC] the tick count of the last.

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
    fn surrender(&mut self, _: &mut Machine, _: u32) -> Option<()> {
        unreachable!("the player's death only sounds")
    }
    fn open_case(&mut self, _: &mut Machine, _: u32) -> Option<()> {
        unreachable!("the player's death only sounds")
    }
    fn screen(&mut self, _: &mut Machine, _: u32, _: &[u32]) -> u32 {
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
/// original recurses without end when STR+END is not positive). Levels
/// count across chains (a pass-out inside an hour's time passing, through
/// 72360, nests in the outer one), as the generators' bound counts nested
/// visits of 724DC (harness/bound.py): the port stops there with
/// `Machine::bound_stop`, the generator stops the original there too.
const MAX_DEPTH: u32 = 64;

/// Time passing (time.rs) runs for real; its own unported callees go to
/// TimeHooks::call.
pub trait RestHooks: TimeHooks {
    /// 3F09F: show message `id`.
    fn message(&mut self, m: &mut Machine, id: u32);
    /// 3EC2A: show the text at `text` (`kind` 1 a notice, 2 the hours
    /// prompt over the number entry).
    fn notice(&mut self, m: &mut Machine, text: u32, kind: u32);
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
    recover(m, h, object)
}

fn recover(m: &mut Machine, h: &mut impl RestHooks, object: u32) -> Option<()> {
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
    // toward zero in the original; the fix LowEnduranceRest rounds down
    let modifier = if m.fix(&crate::fixes::LOW_ENDURANCE_REST) { (end - 0x32).div_euclid(10) } else { (end - 0x32) / 10 };
    let heal = (max.wrapping_mul(rate) / 1000 + modifier).max(1);
    let hp = m.r16(b + 0x7C).wrapping_add(heal as u16);
    m.w16(b + 0x7C, hp);
    if hp as i16 > m.r16(b + 0x7E) as i16 {
        m.w16(b + 0x7C, m.r16(b + 0x7E));
    }
    let p = m.r32(PLAYER);
    let base = (m.r16(p + 0x30) as i16 as i32 + m.r16(p + 0x38) as i16 as i32).wrapping_shl(6) >> 3;
    fatigue(m, h, base)?;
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
    fatigue(m, h, delta)
}

fn fatigue(m: &mut Machine, h: &mut impl RestHooks, delta: i32) -> Option<()> {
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
    if m.nest_enter() >= MAX_DEPTH {
        m.nest_exit();
        m.bound_stop();
        return None;
    }
    let r = pass_out(m, h, obj);
    m.nest_exit();
    r
}

/// 724DC..: passed out - message 42Fh, an hour passes and is rested.
fn pass_out(m: &mut Machine, h: &mut impl RestHooks, obj: u32) -> Option<()> {
    h.message(m, 0x42F);
    m.w8(PASSED_OUT, 1);
    pass_time(m, h, 0x3C)?;
    recover(m, h, obj)?;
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
                    h.notice(m, text, 1);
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

const MODE: u32 = 0x19_6274;
const IMAGE: u32 = 0x1A_4A28;
const LOITER: u32 = 0x1A_4A2C;
const STATE: u32 = 0x19_0D1A;
const HOURS: u32 = 0x19_0DD0;
const LAST_TICK: u32 = 0x19_0CBC;
const HOUR_TICKS: u32 = 0x1A_4A20;
const CLICKED: u32 = 0x12_AC00;
const REST_C: u32 = 0x17_60D6;
/// What a freed image pointer is set to.
const FREED: u32 = 0x9797_9797;

/// 8D800 (with its swap 8D88B): is (x, y) inside the rectangle (x1, y1)
/// to (x2, y2), edges included? The corners are put in order first; all
/// compared as signed words.
pub fn in_rect(x: u32, y: u32, x1: u32, y1: u32, x2: u32, y2: u32) -> bool {
    let (mut x1, mut y1, mut x2, mut y2) = (x1 as i16, y1 as i16, x2 as i16, y2 as i16);
    if x2 < x1 {
        std::mem::swap(&mut x1, &mut x2);
    }
    if y2 < y1 {
        std::mem::swap(&mut y1, &mut y2);
    }
    let (x, y) = (x as i16, y as i16);
    x >= x1 && x <= x2 && y >= y1 && y <= y2
}

/// A click (the button down, no dialog up) inside a rectangle.
fn clicked(m: &Machine, x1: u32, y1: u32, x2: u32, y2: u32) -> bool {
    m.r8(CLICKED) != 0 && m.r8(0x19_6279) == 0 && in_rect(m.r16(0x12_AC04) as u32, m.r16(0x12_AC06) as u32, x1, y1, x2, y2)
}

/// Until the button is let go (12B136 takes the waiting event).
fn wait_release(m: &mut Machine, h: &mut impl RestHooks) {
    while m.r8(CLICKED) != 0 {
        h.call(m, 0x12_B136, &[]);
    }
}

/// Free the screen's image (A0024 from rest.c line `line`).
fn free_image(m: &mut Machine, line: u32) {
    let img = m.r32(IMAGE);
    if img != 0 && img != FREED {
        crate::heap::release(m, img, REST_C, line);
        m.w32(IMAGE, FREED);
    }
}

/// The screen's picture (144F68: the image's x, y, width and height
/// words and its pixels at +0Ch).
fn draw(m: &mut Machine, h: &mut impl RestHooks) {
    let img = m.r32(IMAGE);
    let a = [m.r16(img) as u32, m.r16(img + 2) as u32, m.r16(img + 4) as u32, m.r16(img + 6) as u32];
    if m.faulted() {
        return;
    }
    h.call(m, 0x14_4F68, &[a[0], a[1], a[2], a[3], img.wrapping_add(0xC)]);
}

/// The hours shown (A0DD9 into 1903A4h, then 7CA85).
fn show_hours(m: &mut Machine, h: &mut impl RestHooks) {
    let text = crate::text::itoa(m, m.r16(HOURS) as i16 as i32, 0x19_03A4);
    h.call(m, 0x7_CA85, &[text, 0x76, 0x3E, 0x92, 0x9C]);
}

/// The number entry's prompt: the text at [`arg`] formatted by `fmt` into
/// [195C44] + 55000 (sprintf from rest.c line `line`), a second
/// terminator one past its end, the entry started (8C4E4(0)) and the
/// prompt shown (3EC2A kind 2).
fn prompt(m: &mut Machine, h: &mut impl RestHooks, line: u32, arg: u32, fmt: u32) -> Option<()> {
    let buf = m.r32(0x19_5C44).wrapping_add(55000);
    crate::heap::mc_site(m, REST_C, line);
    let s = m.r32(arg);
    crate::printf::sprintf_args(m, buf, fmt, &[s])?;
    let len = crate::cstring::strlen(m, buf);
    m.w8(buf.wrapping_add(len).wrapping_add(1), 0);
    h.call(m, 0x8_C4E4, &[0]);
    h.notice(m, buf, 2);
    Some(())
}

/// The original then spins at `at` (71B62 after the prompt, 71D59 after
/// loitering's) until [142324] (a key's flag) clears - the keyboard
/// interrupt's work. With it still down, a call at the spinning address
/// stands for the interrupt letting the key go (the harness's code hook
/// there clears it and logs the address); left down, the original spins
/// for ever: None.
pub const KEY_PROMPT: u32 = 0x7_1B62;
pub const KEY_LOITER: u32 = 0x7_1D59;

fn key_wait(m: &mut Machine, h: &mut impl RestHooks, at: u32) -> Option<()> {
    if m.r8(0x14_2324) != 0 {
        h.call(m, at, &[]);
    }
    (m.r8(0x14_2324) == 0).then_some(())
}

/// 7269F from the rest screen: None where the game ended in it (the
/// guards' warning can reach the fatal box) - nothing after it runs.
fn may_rest(m: &mut Machine, h: &mut impl RestHooks) -> Option<u32> {
    let r = can_rest(m, h)?;
    if m.exit_code.is_some() {
        return None;
    }
    Some(r)
}

/// An hour has passed on screen: more than [1A4A20] ticks since the last.
fn hour_due(m: &Machine) -> bool {
    m.r32(TICKS).wrapping_sub(m.r32(LAST_TICK)) > m.r32(HOUR_TICKS)
}

/// 7193D: the rest screen's frame, in the rest mode (10h, or 8 - the
/// number entry - over the rest screen, [19626F] 10h). Rest ends (7212B)
/// when the room's time is up ("Your time for this room has expired."),
/// in a dungeon or with [196299] set (message 162h), or on an
/// interruption ([142309]); otherwise by [190D1A]:
/// - 0, the choice: rest for hours (number entry, 9 ticks an hour),
///   until healed (state 3), or loiter (number entry, 20h ticks an hour,
///   no recovery), the first two only where 7269F allows resting;
/// - 1, the hours typed: more than 99 (loitering 3) refused with message
///   1Ah (1Bh), else counted down in state 2;
/// - 2, each hour: an hour passes (4AC01) and is rested (71606, not when
///   loitering); the stop button or the count at 0 (message 161h, 15Dh
///   loitering) ends it;
/// - 3, each hour as 2, counted up, until health, spell points (unless
///   the class recovers none) and fatigue are full (message 15Eh).
///
/// None where the original faults or hangs (waiting for [142324]).
pub fn rest_frame(m: &mut Machine, h: &mut impl RestHooks) -> Option<()> {
    m.guard(|m| rest_frame_body(m, h)).flatten()
}

/// The view's pictures (hud.rs 5CE17, run for real): XnGine's drawing
/// through TimeHooks::call.
struct Hud<'a, H>(&'a mut H);

impl<H: RestHooks> crate::hud::HudHooks for Hud<'_, H> {
    fn blit(&mut self, m: &mut Machine, x: u32, y: u32, w: u32, h: u32, src: u32, flag: u32) {
        self.0.call(m, 0x14_4ED8, &[x, y, w, h, src, flag]);
    }
    fn bar(&mut self, m: &mut Machine, x: u32, y: u32, w: u32, h: u32, src: u32) {
        self.0.call(m, 0x14_4F68, &[x, y, w, h, src]);
    }
    fn picture(&mut self, m: &mut Machine, x: u32, y: u32, w: u32, h: u32, src: u32) {
        self.0.call(m, 0x14_4FB4, &[x, y, w, h, src]);
    }
    fn heading(&mut self, m: &mut Machine, x0: u32, z0: u32, x1: u32, z1: u32) -> u32 {
        self.0.call(m, 0xC_808D, &[x0, z0, x1, z1])
    }
}

fn rest_frame_body(m: &mut Machine, h: &mut impl RestHooks) -> Option<()> {
    m.w8(0x19_629E, 0);
    let mode = m.r8(MODE);
    if !(mode == 0x10 || (m.r8(0x19_626F) == 0x10 && mode == 8)) {
        return Some(());
    }
    h.call(m, 0x14_3914, &[0]);
    // a drawing call that faulted (run for real) stopped the original
    if m.stopped() {
        return None;
    }
    crate::hud::draw(m, &mut Hud(h))?;
    m.w8(0x19_629E, 1);
    m.w8(COLOUR, 0x92);
    if room_expired(m, h) != 0 {
        h.notice(m, 0x17_60B1, 1);
        end_rest(m, h);
        return Some(());
    }
    if m.r32(IN_DUNGEON) != 0 || m.r8(0x19_6299) != 0 {
        h.message(m, 0x162);
        end_rest(m, h);
        return Some(());
    }
    if m.r8(0x14_2309) != 0 {
        m.w8(0x14_2309, 0);
        end_rest(m, h);
        return Some(());
    }
    match m.r8(STATE) {
        0 => {
            draw(m, h);
            if m.stopped() {
                return None;
            }
            if m.faulted() {
                return Some(());
            }
            if clicked(m, 0x57, 0x3F, 0x86, 0x56) {
                wait_release(m, h);
                if may_rest(m, h)? == 0 {
                    end_rest(m, h);
                    return Some(());
                }
                m.w32(HOUR_TICKS, 9);
                m.w8(STATE, 1);
                free_image(m, 0xA5);
                let img = h.load_image(m, 0x17_60DD);
                m.w32(IMAGE, img);
                prompt(m, h, 0xA8, 0x17_D1FA, 0x17_60EA)?;
                key_wait(m, h, KEY_PROMPT)?;
            } else if clicked(m, 0x88, 0x3F, 0xB7, 0x56) {
                wait_release(m, h);
                if may_rest(m, h)? == 0 {
                    end_rest(m, h);
                    return Some(());
                }
                m.w32(HOUR_TICKS, 9);
                m.w8(STATE, 3);
                free_image(m, 0xB8);
                let img = h.load_image(m, 0x17_610F);
                m.w32(IMAGE, img);
                m.w32(LAST_TICK, m.r32(TICKS));
            } else if clicked(m, 0xB9, 0x3F, 0xE8, 0x56) {
                wait_release(m, h);
                m.w32(HOUR_TICKS, 0x20);
                m.w8(STATE, 1);
                free_image(m, 0xC1);
                let img = h.load_image(m, 0x17_60DD);
                m.w32(IMAGE, img);
                prompt(m, h, 0xC4, 0x17_D1FE, 0x17_611C)?;
                m.w8(LOITER, 1);
                m.w8(0x19_6294, 1);
                key_wait(m, h, KEY_LOITER)?;
            }
        }
        1 => {
            if mode != 8 {
                let loiter = m.r8(LOITER) != 0;
                let most = if loiter { 3 } else { 0x63 };
                if m.r32(0x19_5B8C) as i32 > most {
                    m.w8(0x14_2324, 0);
                    h.message(m, if loiter { 0x1B } else { 0x1A });
                    end_rest(m, h);
                } else {
                    m.w16(HOURS, m.r16(0x19_5B8C));
                    m.w8(STATE, 2);
                    m.w32(LAST_TICK, m.r32(TICKS));
                }
            }
        }
        2 => {
            draw(m, h);
            if m.stopped() {
                return None;
            }
            if m.faulted() {
                return Some(());
            }
            show_hours(m, h);
            if m.stopped() {
                return None;
            }
            if clicked(m, 0x8C, 0x4C, 0xB3, 0x55) {
                end_rest(m, h);
            }
            if hour_due(m) {
                pass_time(m, h, 0x3C)?;
                if m.r8(LOITER) == 0 {
                    let obj = m.r32(PLAYER_OBJECT);
                    recover_hour(m, h, obj)?;
                }
                m.w16(HOURS, m.r16(HOURS).wrapping_sub(1));
                m.w32(LAST_TICK, m.r32(TICKS));
            }
            if m.r16(HOURS) == 0 {
                h.message(m, if m.r8(LOITER) != 0 { 0x15D } else { 0x161 });
                end_rest(m, h);
            }
        }
        3 => {
            draw(m, h);
            if m.stopped() {
                return None;
            }
            if m.faulted() {
                return Some(());
            }
            show_hours(m, h);
            if m.stopped() {
                return None;
            }
            if clicked(m, 0x8C, 0x4C, 0xB3, 0x55) {
                end_rest(m, h);
            } else if hour_due(m) {
                pass_time(m, h, 0x3C)?;
                let obj = m.r32(PLAYER_OBJECT);
                recover_hour(m, h, obj)?;
                m.w16(HOURS, m.r16(HOURS).wrapping_add(1));
                m.w32(LAST_TICK, m.r32(TICKS));
            }
            let p = m.r32(PLAYER);
            let most = (m.r16(p + 0x20) as i16 as i32).wrapping_add(m.r16(p + 0x28) as i16 as i32).wrapping_shl(6);
            let full = m.r16(p + 0x7C) == m.r16(p + 0x7E)
                && (m.r16(p + 0x8D) == m.r16(p + 0x8F) || m.r16(m.r32(0x19_5BEC).wrapping_add(4)) & 8 != 0)
                && m.r16(p + 0x9B) as u32 == most as u32;
            if full {
                h.message(m, 0x15E);
                end_rest(m, h);
            }
        }
        _ => {}
    }
    Some(())
}

/// 3CCA3's hooks as calls.
struct Tally<'a, H: RestHooks>(&'a mut H);

impl<H: RestHooks> crate::character::ProgressHooks for Tally<'_, H> {
    fn strip_modifiers(&mut self, m: &mut Machine) {
        self.0.call(m, 0x6_6B7A, &[]);
    }
    fn restore_modifiers(&mut self, m: &mut Machine) {
        self.0.call(m, 0x6_6C5B, &[]);
    }
    fn message(&mut self, m: &mut Machine, text: u32) {
        self.0.call(m, 0x7_CBA1, &[text]);
    }
    // 3CCA3's popup is always 3F09F(id, 1)
    fn popup(&mut self, m: &mut Machine, id: u32, _flag: u32) {
        self.0.message(m, id);
    }
    fn sound(&mut self, m: &mut Machine, id: u32, entity: u32, volume: u32) {
        self.0.sound(m, id, entity, volume);
    }
}

/// A transformation's movie: the flag cleared, 6D13E's path of `name`
/// played by C1500 between two clears of the screen (A0040 of A0000h from
/// rest.c lines `line` and `line` + 2), then 4FF2E.
fn movie(m: &mut Machine, h: &mut impl RestHooks, name: u32, line: u32) {
    let p = m.r32(PLAYER);
    m.w8(p + 0x40, m.r8(p + 0x40) & 0xEF);
    wait_release(m, h);
    let path = h.call(m, 0x6_D13E, &[name]);
    h.call(m, 0xA_0040, &[0xA_0000, 0, 0xFA00, REST_C, line, 4]);
    h.call(m, 0xC_1500, &[path, 0, 0, 1]);
    h.call(m, 0xA_0040, &[0xA_0000, 0, 0xFA00, REST_C, line + 2, 4]);
    h.call(m, 0x4_FF2E, &[]);
    m.w8(0x19_629B, 0);
    m.w32(0x19_5D48, 10000);
}

/// 7212B: end resting (only in the rest mode): the image freed and the
/// modes back to play; a transformation waiting ([player+1F3h] set, flag
/// 10h at +40h) plays its movie - anim0002 with [+6Ch] set, anim0004
/// without; and more than 360 minutes after the last tally ([195998])
/// the skills are tallied (3CCA3).
pub fn end_rest(m: &mut Machine, h: &mut impl RestHooks) {
    if m.r8(MODE) != 0x10 {
        return;
    }
    free_image(m, 0x10F);
    m.w8(0x19_6272, 0);
    m.w8(MODE, 0);
    m.w8(0x19_626F, 0x10);
    m.w8(0x18_7CA8, 1);
    m.w8(0x19_6294, 0);
    m.w8(0x19_629B, 0);
    m.w32(0x19_5D48, 10000);
    let p = m.r32(PLAYER);
    let waiting = m.r32(p + 0x1F3) != 0 && m.r16(p + 0x40) & 0x10 != 0;
    if waiting && m.r16(p + 0x6C) != 0 {
        movie(m, h, 0x17_6141, 0x11D);
    } else if waiting {
        movie(m, h, 0x17_614E, 0x129);
    }
    let now = m.r32(CLOCK);
    if now.wrapping_sub(m.r32(0x19_5998)) > 0x168 {
        m.w32(0x19_5998, now);
        crate::character::skill_tally(m, &mut Tally(h));
    }
}
