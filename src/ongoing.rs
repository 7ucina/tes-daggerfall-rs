//! The player's ongoing effects and the room notice, from the frame
//! (1025B) each turn:
//! - 67D4F: the minutes since its last run ([195B44]) become the effects'
//!   strength [195B08] (a quarter of them, 0 past 100 minutes); the
//!   region's own effects (the climate record [195BEC]: byte +7 bits 1..8,
//!   the word +4 bits 10h, 20h) and every equipped item's enchantments
//!   (the 1Bh slots at the player record +16Fh, each item's block +43h:
//!   up to 10 (kind, argument) words, -1 ending them) run through 680DD;
//!   then [1A3AA8] takes the light's toll on a creature of the dark
//!   (word +4 bits 40h..200h, by day or night).
//! - 680DD(block, kind, arg): one effect. Kind 1 wears the item; 3 a
//!   condition's bonus to the health (67A1D); 5 heals ([be0] +7Ch up to
//!   +7Eh) by day, by night or always; 6 drains a creature near the
//!   player's last target to heal; 8 repairs the other equipment (8E3F7
//!   over 96ECC); 10h uses the item's own condition up (it breaks at
//!   0); 11h and 15h harm the player by day, in a building of kind Eh, or
//!   after 1 or 7 days without rest.
//! - 80051: the countdown [1A59D4]; when it runs out (0, once: it goes to
//!   -1) the town's 4B796 by day inside its rectangle, then "You have a
//!   room at %s for %d hours." for each rented tavern room (kind Fh,
//!   1F5FD).
use crate::machine::Machine;

/// What these ask by address: 2E914 (damage), 60270 (an item wears),
/// 96F95 (it breaks), 8E3F7 (a walk of objects), 67A1D (a condition's
/// bonus into [1A3AA4]), 4B796, 8BD50 (a building's name), 7CBA1 (a
/// message line).
pub trait OngoingHooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

const MINUTES: u32 = 0x19_5BF4;
/// The minute 67D4F last counted from.
pub const LAST: u32 = 0x19_5B44;
/// The effects' strength this turn.
pub const STRENGTH: u32 = 0x19_5B08;
/// The item whose enchantments run.
pub const ITEM: u32 = 0x19_5AA8;
/// The light's toll on the health this turn.
pub const TOLL: u32 = 0x1A_3AA8;
const BONUS: u32 = 0x1A_3AA4;
const CLIMATE: u32 = 0x19_5BEC;
const PLAYER: u32 = 0x19_5BE0;
const PLAYER_OBJ: u32 = 0x19_5AA0;
const CAMERA: u32 = 0x19_5AA4;
const TARGET: u32 = 0x19_5DB4;
const TARGET_DIST: u32 = 0x19_5D90;
const REPAIR: u32 = 0x19_5B84;
/// The room notice's countdown.
pub const COUNTDOWN: u32 = 0x1A_59D4;
const AREA: u32 = 0x17_89FA;
const TEXT: u32 = 0x19_03A4;

/// 4B1FB: the camera is in a building record of kind Eh.
fn in_kind_e(m: &Machine) -> bool {
    let b = crate::encounter::building(m, m.r32(m.r32(CAMERA) + 0x43));
    b != 0 && m.r8(b + 0x18) == 0xE
}

fn sun(m: &Machine) -> bool {
    crate::spell::in_sunlight(m)
}

/// A call by address, unless the original faulted first.
fn call(m: &mut Machine, h: &mut impl OngoingHooks, addr: u32, args: &[u32]) -> Option<u32> {
    if m.faulted() {
        return None;
    }
    Some(h.call(m, addr, args))
}

fn wear(m: &mut Machine, h: &mut impl OngoingHooks, amount: u32) -> Option<()> {
    let item = m.r32(ITEM);
    call(m, h, 0x6_0270, &[item, amount]).map(|_| ())
}

/// 9DC25 % 10 == 0 (a signed remainder of a 15-bit roll).
fn one_in_ten(m: &mut Machine) -> bool {
    crate::random::rand(m) % 10 == 0
}

/// Health +7Ch up by the strength, to the most +7Eh (signed words).
fn heal(m: &mut Machine, p: u32) -> bool {
    m.w16(p + 0x7C, m.r16(p + 0x7C).wrapping_add(m.r16(STRENGTH)));
    if (m.r16(p + 0x7C) as i16) > (m.r16(p + 0x7E) as i16) {
        m.w16(p + 0x7C, m.r16(p + 0x7E));
        true
    } else {
        false
    }
}

/// 680DD(block, kind, arg): one effect at the turn's strength. None where
/// the original faults.
pub fn effect(m: &mut Machine, h: &mut impl OngoingHooks, block: u32, kind: u32, arg: u32) -> Option<()> {
    if kind != 3 && m.r32(STRENGTH) == 0 {
        return Some(());
    }
    match kind {
        1 => wear(m, h, 1)?,
        3 => {
            m.w32(BONUS, 0);
            call(m, h, 0x6_7A1D, &[block, arg])?;
            let p = m.r32(PLAYER);
            m.w16(p + 0x8F, m.r16(p + 0x8F).wrapping_add(m.r16(BONUS)));
            m.w32(TOLL, m.r32(TOLL).wrapping_add(m.r32(BONUS)));
            if m.r32(BONUS) != 0 && (7..=10).contains(&(arg as i32)) {
                let p = m.r32(PLAYER);
                if (m.r16(p + 0x8D) as i16) < (m.r16(p + 0x8F) as i16) {
                    let up = m.r16(STRENGTH).wrapping_mul(5);
                    m.w16(p + 0x8D, m.r16(p + 0x8D).wrapping_add(up));
                }
            }
            if m.r32(STRENGTH) != 0 && m.r8(MINUTES) & 3 == 0 {
                wear(m, h, 1)?;
            }
        }
        5 => {
            match arg {
                1 if !sun(m) => return Some(()),
                2 if sun(m) => return Some(()),
                _ => {}
            }
            let p = m.r32(PLAYER);
            if !heal(m, p) && one_in_ten(m) {
                wear(m, h, 1)?;
            }
        }
        6 => {
            let p = m.r32(PLAYER);
            if arg == 0 && (m.r32(TARGET_DIST) as i32) < 0x80 && m.r16(p + 0x7C) != m.r16(p + 0x7E) {
                let (t, s) = (m.r32(TARGET), m.r32(STRENGTH));
                call(m, h, 0x2_E914, &[t, s, 0])?;
                heal(m, m.r32(PLAYER));
                let s = m.r32(STRENGTH);
                wear(m, h, s)?;
            }
        }
        8 => {
            m.w32(REPAIR, m.r32(STRENGTH));
            let first = m.r32(m.r32(PLAYER_OBJ) + 0x3F);
            call(m, h, 0x8_E3F7, &[first, 0x9_6ECC])?;
            if one_in_ten(m) {
                wear(m, h, 1)?;
            }
        }
        0x10 => {
            match arg {
                1 if !sun(m) => return Some(()),
                2 if !in_kind_e(m) => return Some(()),
                _ => {}
            }
            let s = m.r32(STRENGTH);
            if m.r16(block + 0x2C) as i32 > s as i32 {
                m.w16(block + 0x2C, m.r16(block + 0x2C).wrapping_sub(s as u16));
            } else {
                let item = m.r32(ITEM);
                call(m, h, 0x9_6F95, &[item])?;
            }
        }
        0x11 => {
            if (arg == 0 && sun(m)) || (arg != 0 && in_kind_e(m)) {
                let (o, s) = (m.r32(PLAYER_OBJ), m.r32(STRENGTH));
                call(m, h, 0x2_E914, &[o, s, 0])?;
            }
        }
        0x15 => {
            let limit = match arg {
                1 => 0x5A0,
                2 => 0x2760,
                _ => u32::MAX,
            };
            if limit != u32::MAX && m.r32(STRENGTH) != 0 {
                let since = m.r32(MINUTES).wrapping_sub(m.r32(m.r32(PLAYER) + 0x1FD));
                if since > limit {
                    let (o, s) = (m.r32(PLAYER_OBJ), m.r32(STRENGTH));
                    call(m, h, 0x2_E914, &[o, s, 0])?;
                }
            }
        }
        _ => {}
    }
    let p = m.r32(PLAYER);
    if (m.r16(p + 0x8D) as i16) < 0 {
        m.w16(p + 0x8D, 0);
    }
    if m.faulted() { None } else { Some(()) }
}

/// 67D4F: the turn's ongoing effects (above). None where the original
/// faults.
pub fn minute(m: &mut Machine, h: &mut impl OngoingHooks) -> Option<()> {
    m.w32(TOLL, 0);
    let mut since = m.r32(MINUTES).wrapping_sub(m.r32(LAST));
    m.w32(STRENGTH, since);
    if since as i32 > 100 {
        m.w32(STRENGTH, 0);
        since = 0;
        m.w32(LAST, m.r32(MINUTES));
    }
    m.w32(STRENGTH, ((m.r32(STRENGTH) as i32) >> 2) as u32);
    if m.r32(STRENGTH) != 0 {
        m.w32(LAST, m.r32(MINUTES));
    }
    m.w32(ITEM, 0);
    if m.r32(STRENGTH) != 0 || since != 0 {
        if m.r8(m.r32(CLIMATE) + 7) != 0 && m.r32(STRENGTH) != 0 {
            if m.r8(m.r32(CLIMATE) + 7) & 4 != 0 && (m.r8(0x19_627D) != 0 || m.r8(0x19_62A0) != 0) {
                effect(m, h, 0, 5, 0)?;
            }
            if m.r8(m.r32(CLIMATE) + 7) & 8 != 0 {
                effect(m, h, 0, 5, 0)?;
            }
            if m.r8(m.r32(CLIMATE) + 7) & 1 != 0 && sun(m) {
                effect(m, h, 0, 5, 1)?;
            }
            if m.r8(m.r32(CLIMATE) + 7) & 2 != 0 && !sun(m) {
                effect(m, h, 0, 5, 2)?;
            }
        }
        let kept = m.r32(STRENGTH);
        m.w32(STRENGTH, kept.wrapping_mul(0xC));
        if m.r16(m.r32(CLIMATE) + 4) & 0x10 != 0 && sun(m) {
            effect(m, h, 0, 0x11, 0)?;
        }
        if m.r16(m.r32(CLIMATE) + 4) & 0x20 != 0 && in_kind_e(m) {
            effect(m, h, 0, 0x11, 1)?;
        }
        m.w32(STRENGTH, kept);
    }
    for i in 0..0x1B_u32 {
        let slot = |m: &Machine| m.r32(m.r32(PLAYER).wrapping_add(i * 4).wrapping_add(0x16F));
        if slot(m) == 0 {
            continue;
        }
        let block = slot(m).wrapping_add(0x47);
        if m.r16(block + 0x43) == 0xFFFF {
            continue;
        }
        m.w32(ITEM, slot(m));
        for j in 0..10_u32 {
            let e = block.wrapping_add(j * 4);
            if m.r16(e + 0x43) == 0xFFFF {
                break;
            }
            let arg = m.r16(e + 0x45) as i16 as i32 as u32;
            let kind = m.r16(e + 0x43) as i16 as i32 as u32;
            effect(m, h, block, kind, arg)?;
        }
        if m.faulted() {
            return None;
        }
    }
    let toll = |m: &Machine, half: bool| {
        let v = m.r16(m.r32(PLAYER) + 0x8F) as i16 as i32;
        (if half { v >> 1 } else { v }).wrapping_neg() as u32
    };
    for (bit, by_day, half) in [(0x80, false, true), (0x40, false, false), (0x200, true, true), (0x100, true, false)] {
        if m.r16(m.r32(CLIMATE) + 4) & bit != 0 && sun(m) == by_day {
            let v = toll(m, half);
            m.w32(TOLL, v);
        }
    }
    if m.faulted() { None } else { Some(()) }
}

/// 80051: the room notice's countdown (above). None where the original
/// faults.
pub fn room_notice(m: &mut Machine, h: &mut impl OngoingHooks) -> Option<()> {
    let n = m.r32(COUNTDOWN) as i32;
    if n > 0 {
        m.w32(COUNTDOWN, (n - 1) as u32);
        return Some(());
    }
    if n < 0 {
        return Some(());
    }
    m.w32(COUNTDOWN, 0xFFFF_FFFF);
    let cam = m.r32(CAMERA);
    if m.r8(AREA) == 1 && crate::arrive::in_area(m, m.r32(cam + 7), m.r32(cam + 0xF)) {
        let kind = m.r8(m.r32(crate::encounter::DUNGEON) + 0x22);
        if kind != 4 && kind <= 9 {
            call(m, h, 0x4_B796, &[])?;
        }
    }
    let loc = |m: &Machine| m.r32(crate::encounter::DUNGEON);
    let mut b = m.r32(loc(m) + 0x2B);
    let mut i = 0_i32;
    while (m.r16(loc(m) + 0x29) as i32) > i {
        if m.faulted() {
            return None;
        }
        if m.r8(b + 0x18) == 0xF {
            m.w32(crate::tavern::ROOM, b);
            if crate::tavern::rented(m) != 0 {
                crate::heap::mc_site(m, 0x17_6A10, 0x622);
                let hours = m.r32(b + 2).wrapping_sub(m.r32(MINUTES)) / 0x3C + 1;
                let name = call(m, h, 0x8_BD50, &[b])?;
                crate::printf::sprintf_args(m, TEXT, 0x17_6A42, &[name, hours])?;
                call(m, h, 0x7_CBA1, &[TEXT])?;
            }
        }
        i += 1;
        b = b.wrapping_add(0x1A);
    }
    if m.faulted() { None } else { Some(()) }
}
