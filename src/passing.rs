//! Time passing's smaller callees (time.rs's 4AC01 reaches them by
//! address): the walk over a list's disease and poison records (8A9A3)
//! with the poison's day (8AA11); the player's old letters dropped
//! (278E4); a high-level player's guards sent for in town (4B9A1); the
//! regions whose ruler's event is due lose standing (4BA0F); the expired
//! timed items taken from the player (8B3EA, its visit 8B341); and two
//! wrappers, the checker's progress mark (6A654) and the hands redrawn
//! with a poll (72AA0).
//!
//! What they reach outside these go through `PassHooks::call` by address:
//! a death 2ECBE, fatigue 7242F, a message line 7CBA1, the guards 40C87,
//! the hands' pictures 728D2, the checker 6A319, the poll 6A54B, and the
//! walk's callbacks other than 8AA11 (8AC9B, 65C38).

use crate::machine::Machine;
use crate::object;
use crate::random::range;

/// The game clock in minutes.
const CLOCK: u32 = 0x19_5BF4;
/// The player's character record.
const PLAYER: u32 = 0x19_5BE0;
/// The player's object (its children: what the player carries).
const PLAYER_OBJ: u32 = 0x19_5AA0;
/// The player entity (XnGine's: +7 x, +0Fh z; +3Fh its first child).
const PLAYER_ENTITY: u32 = 0x19_5AA4;
/// The outdoors byte (1: a town).
const OUTDOORS: u32 = 0x17_89FA;
/// What changed today, for the HUD (bit 1 poison, bit 0 disease).
const CHANGED: u32 = 0x19_6290;
/// "You feel somewhat bad." (a pointer to it).
const FEEL_BAD: u32 = 0x18_5083;
/// The walks' running total ([195B84]).
const TALLY: u32 = 0x19_5B84;
/// The deletion queue's count (7D6EA/7D723).
const QUEUED: u32 = 0x19_5D68;
/// The ruler's object; its block's +8 the clock minute of its event.
const RULER: u32 = 0x19_5A04;
/// The regions' table (50h each; +2 the standing word).
const REGIONS: u32 = 0x18_F08C;
/// The checker's nesting count (6A319 checks while it is nonzero).
const CHECKING: u32 = 0x18_7CAD;

/// The callback 8A9A3 is given for the poisons.
pub const POISON_DAY: u32 = 0x8_AA11;

/// Calls the routines here make by address.
pub trait PassHooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

/// 8A9A3: walk `first` and its siblings (the next taken first); each
/// object of kind 0Bh with +15h bit 8000h has its block (+47h) given to
/// `callback`, and one that answers 0 is deleted (8DA4D). 8AA11 runs
/// here; other callbacks by address. None where a deletion or the
/// poison's day faults.
pub fn walk_records(m: &mut Machine, h: &mut impl PassHooks, first: u32, callback: u32) -> Option<()> {
    let mut o = first;
    while o != 0 {
        let next = m.r32(o.wrapping_add(0x37));
        if m.r8(o) == 0x0B && m.r16(o.wrapping_add(0x15)) & 0x8000 != 0 {
            let rec = o.wrapping_add(0x47);
            let kept = if callback == POISON_DAY {
                poison_day(m, h, rec)?
            } else {
                h.call(m, callback, &[rec])
            };
            if kept == 0 {
                object::delete_one(m, o)?;
            }
        }
        if m.faulted() {
            return None;
        }
        o = next;
    }
    Some(())
}

/// 8AA11: a day of the poison in the record at `rec` (numbers below 100).
/// Its strength is rolled (+17h..+19h) first; days (+1Bh) of FEh mean it
/// has run its course, FFh lasts for ever, else a day is counted off and
/// the last one ends it (FEh). While it acts: each affected attribute
/// (+1 + 2n, n < 11, nonzero) loses the strength - 0..7 the attributes
/// (+20h + 2n, kept at 1 with the excess given back from what the record
/// drained, +1Fh + 2n; at 0 or less the player dies, 2ECBE, before the
/// clamp), 8 the health (+7Ch, death at 0 or less), 9 fatigue (7242F),
/// 10 the spell points (+8Dh, not below 0) - and "You feel somewhat
/// bad." Always 1 (the record is kept).
pub fn poison_day(m: &mut Machine, h: &mut impl PassHooks, rec: u32) -> Option<u32> {
    if m.r8(rec) > 0x63 {
        return Some(1);
    }
    let lo = m.r16(rec.wrapping_add(0x17)) as i16 as i32;
    let hi = m.r16(rec.wrapping_add(0x19)) as i16 as i32;
    let strength = range(m, lo, hi)?;
    let days = m.r16(rec.wrapping_add(0x1B)) as i16 as i32;
    if days == 0xFE {
        return Some(1);
    }
    if days != 0xFF {
        let left = m.r16(rec.wrapping_add(0x1B)).wrapping_sub(1);
        m.w16(rec.wrapping_add(0x1B), left);
        if left == 0 {
            m.w16(rec.wrapping_add(0x1B), 0xFE);
            return Some(1);
        }
    }
    m.w8(CHANGED, m.r8(CHANGED) | 2);
    m.w16(rec.wrapping_add(0x1D), 1);
    let s = strength as u16;
    for n in 0..0xBu32 {
        if m.r16(rec.wrapping_add(1 + 2 * n)) == 0 {
            continue;
        }
        let player = m.r32(PLAYER);
        match n {
            8 => {
                let a = player.wrapping_add(0x7C);
                m.w16(a, m.r16(a).wrapping_sub(s));
                if (m.r16(m.r32(PLAYER).wrapping_add(0x7C)) as i16) < 1 {
                    let obj = m.r32(PLAYER_OBJ);
                    h.call(m, 0x2_ECBE, &[obj]);
                }
            }
            9 => {
                h.call(m, 0x7_242F, &[(strength as u32).wrapping_neg()]);
            }
            10 => {
                let a = player.wrapping_add(0x8D);
                m.w16(a, m.r16(a).wrapping_sub(s));
                let a = m.r32(PLAYER).wrapping_add(0x8D);
                if (m.r16(a) as i16) < 0 {
                    m.w16(m.r32(PLAYER).wrapping_add(0x8D), 0);
                }
            }
            _ => {
                let a = player.wrapping_add(0x20 + 2 * n);
                m.w16(a, m.r16(a).wrapping_sub(s));
                if (m.r16(m.r32(PLAYER).wrapping_add(0x20 + 2 * n)) as i16) < 1 {
                    let obj = m.r32(PLAYER_OBJ);
                    h.call(m, 0x2_ECBE, &[obj]);
                }
                let d = rec.wrapping_add(0x1F + 2 * n);
                m.w16(d, m.r16(d).wrapping_add(s));
                let a = m.r32(PLAYER).wrapping_add(0x20 + 2 * n);
                if (m.r16(a) as i16 as i32) < 1 {
                    m.w16(m.r32(PLAYER).wrapping_add(0x20 + 2 * n), 1);
                    let now = m.r16(m.r32(PLAYER).wrapping_add(0x20 + 2 * n));
                    let d = rec.wrapping_add(0x1F + 2 * n);
                    m.w16(d, m.r16(d).wrapping_sub(1u16.wrapping_sub(now)));
                }
            }
        }
        if m.faulted() {
            return None;
        }
    }
    let text = m.r32(FEEL_BAD);
    h.call(m, 0x7_CBA1, &[text]);
    if m.faulted() {
        return None;
    }
    Some(1)
}

/// 278E4: the player's letters (kind 33h among what's carried) older than
/// 30 days (A8C0h minutes since +2Bh, unsigned) are deleted (8DA4D).
pub fn old_letters(m: &mut Machine) -> Option<()> {
    let mut o = m.r32(m.r32(PLAYER_OBJ).wrapping_add(0x3F));
    while o != 0 {
        let next = m.r32(o.wrapping_add(0x37));
        if m.r8(o) == 0x33 && m.r32(CLOCK).wrapping_sub(m.r32(o.wrapping_add(0x2B))) > 0xA8C0 {
            object::delete_one(m, o)?;
        }
        if m.faulted() {
            return None;
        }
        o = next;
    }
    Some(())
}

/// 4B9A1: a player above level 8 in a town, standing inside the
/// location's rectangle (86560), has the guards sent for (40C87(0)) on
/// every 30th minute.
pub fn guards_for_the_famous(m: &mut Machine, h: &mut impl PassHooks) {
    if m.r8(m.r32(PLAYER).wrapping_add(0x43)) <= 8 || m.r8(OUTDOORS) != 1 {
        return;
    }
    let e = m.r32(PLAYER_ENTITY);
    let (x, z) = (m.r32(e.wrapping_add(7)), m.r32(e.wrapping_add(0xF)));
    if crate::map::in_location(m, x, z) == 0 || m.faulted() {
        return;
    }
    if m.r32(CLOCK) % 0x1E == 0 {
        h.call(m, 0x4_0C87, &[0]);
    }
}

/// 4BA0F: the ruler's event due this minute (its block's +8 nonzero and
/// the clock): every one of the 62 regions loses 5 standing (+2) - the
/// test reads the same block each time round (kept; the block is the
/// first region's bank account and the event its loan falling due). The
/// clock is already at the end of the minutes passing, so a rest or a
/// journey goes past the minute unseen, or landing on it counts it once a
/// minute passed. `LoanCollectors` leaves it to `loans_due`.
pub fn rulers_due(m: &mut Machine) {
    let block = m.r32(RULER).wrapping_add(0x47);
    if m.fix(&crate::fixes::LOAN_COLLECTORS) {
        return;
    }
    for i in 0..0x3Eu32 {
        let due = m.r32(block.wrapping_add(8));
        if due != 0 && due == m.r32(CLOCK) {
            let a = REGIONS + 2 + i * 0x50;
            m.w16(a, m.r16(a).wrapping_sub(5));
        }
        if m.faulted() {
            return;
        }
    }
}

/// `LoanCollectors`: the clock went from `old` to `now`; each region whose
/// own loan fell due on the way loses the 5 standing, once.
pub fn loans_due(m: &mut Machine, old: u32, now: u32) {
    let block = m.r32(RULER).wrapping_add(0x47);
    for i in 0..0x3Eu32 {
        let due = m.r32(block.wrapping_add(i * 0xD + 8));
        if due != 0 && old < due && due <= now {
            let a = REGIONS + 2 + i * 0x50;
            m.w16(a, m.r16(a).wrapping_sub(5));
        }
    }
}

/// 8B341: a timed item (kind 2, +15h bit 1000h) past its time (+2Bh below
/// the clock): taken out of the player's equipped slots (27 at +16Fh,
/// each counted in [195B84]) and queued for deletion (7D6EA).
fn expired(m: &mut Machine, o: u32) -> u32 {
    if m.r16(o.wrapping_add(0x15)) & 0x1000 == 0 || m.r8(o) != 2 {
        return 0;
    }
    if m.r32(o.wrapping_add(0x2B)) >= m.r32(CLOCK) {
        return 0;
    }
    for i in 0..0x1Bu32 {
        let slot = m.r32(PLAYER).wrapping_add(0x16F + 4 * i);
        if m.r32(slot) == o {
            m.w32(m.r32(PLAYER).wrapping_add(0x16F + 4 * i), 0);
            m.w32(TALLY, m.r32(TALLY).wrapping_add(1));
        }
    }
    crate::money::queue_delete(m, o);
    0
}

/// 8B3EA: the expired timed items among the player entity's (8E3F7 with
/// 8B341), deleted (7D723); the hands redrawn (728D2) if one was
/// equipped. None where a deletion faults.
pub fn expire_items(m: &mut Machine, h: &mut impl PassHooks) -> Option<()> {
    m.w32(TALLY, 0);
    m.w32(QUEUED, 0);
    let first = m.r32(m.r32(PLAYER_ENTITY).wrapping_add(0x3F));
    object::post_order(m, first, &mut expired);
    if m.faulted() {
        return None;
    }
    crate::money::flush_deletes(m)?;
    if m.r32(TALLY) != 0 {
        h.call(m, 0x7_28D2, &[]);
    }
    if m.faulted() {
        return None;
    }
    Some(())
}

/// 6A654: the checker (6A319) run with its nesting count raised.
pub fn checked(m: &mut Machine, h: &mut impl PassHooks, mark: u32) {
    m.w32(CHECKING, m.r32(CHECKING).wrapping_add(1));
    h.call(m, 0x6_A319, &[mark]);
    m.w32(CHECKING, m.r32(CHECKING).wrapping_sub(1));
}

/// 72AA0: the hands' pictures again (728D2), then a poll (6A54B(2C0h)).
pub fn hands_and_poll(m: &mut Machine, h: &mut impl PassHooks) {
    h.call(m, 0x7_28D2, &[]);
    h.call(m, 0x6_A54B, &[0x2C0]);
}
