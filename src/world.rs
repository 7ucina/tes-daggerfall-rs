//! The world's update (faction.c 19676): factions' power, their alliances
//! and enmities, wars between regions, rulers, and the regions' events.
//! time.rs's pass_time calls it with 1 every 7 days - which does nothing
//! at all - and with 2 every 38 days.
//!
//! It walks the faction records as an array: [19672C] onwards, 5Ch bytes
//! apiece, [196710] of them; only types 7 (region), 2 and 3 take part.
//! Record fields beyond faction.rs's: +25 word flags (10h: the ruler never
//! changes), +27 dword the ruler's seed, +2B dword the ruler's quality
//! (20..70).
//!
//! Region events live in talk.rs's region records (REGION_EVENTS + 50h *
//! region): +1Dh + n the flag of event n, +3Ah + c the flag of category c,
//! +4Ch event 12h's faction id. The events used here: 0 war declared,
//! 1 at war, 2/3 peace (won/lost), 4..6 and 7..9 two three-stage unrest
//! events, 0Ah a guild (type 8) quarrel, 0Bh a royal quarrel, 12h the
//! kingdom's claim (the overlord of each region: a faction id word at
//! 17C912 + 4 * region).
//!
//! Rumours (1CF3E) and RUMOR.DAT's handling (1D113 open, 1D176 close,
//! 1D8AD compact) are hooks: the rumour writer expands named text records
//! (4A6B5), which are not ported.

use crate::faction::{
    self, FactionHooks, WALK, add_power, at_war, borders, break_ally, break_enemy,
    is_ally, is_enemy, is_regional, make_ally, make_enemy, power, random_faction, relation,
    strongest_below,
};
use crate::machine::Machine;
use crate::object;
use crate::politics::region_faction;
use crate::random::{rand, range};
use crate::talk::{REGION_EVENTS, end_event, start_event};

const TREE: u32 = 0x19_672C;
const COUNT: u32 = 0x19_6710;
const RECORD: u32 = 0x5C;
const POWER: u32 = 0x1F;
const FLAGS: u32 = 0x25;
const SEED: u32 = 0x27;
const QUALITY: u32 = 0x2B;
const ALLIES: u32 = 0x38;
const ENEMIES: u32 = 0x44;
const PARENT: u32 = 0x58;
/// The overlord faction id of each region (word, at 4-byte steps).
const OVERLORD: u32 = 0x17_C912;
/// Two event categories whose regional counts move faction 1FEh.
const CAT_A: u32 = 0x17_8E5F;
const CAT_B: u32 = 0x17_8E59;
/// 1962A5: rumours are being kept (RUMOR.DAT compacted first).
const KEEP_RUMOURS: u32 = 0x19_62A5;
const REGION: u32 = 0x19_6268;
const LAST_REGION: u32 = 0x19_6269;
const REGIONS: u32 = 0x3E;
/// 1CBBD's findings: the membership block it last matched.
const TIE_BLOCK: u32 = 0x1A_4A14;

pub trait WorldHooks: FactionHooks {
    /// 1D8AD: RUMOR.DAT compacted (expired rumours dropped).
    fn rumours_compact(&mut self, m: &mut Machine);
    /// 1D113: RUMOR.DAT opened for appending.
    fn rumours_open(&mut self, m: &mut Machine);
    /// 1D176: RUMOR.DAT closed.
    fn rumours_close(&mut self, m: &mut Machine);
}

fn event(m: &Machine, region: u32, n: u32) -> bool {
    m.r8(REGION_EVENTS + 0x1D + n + 0x50 * region) != 0
}

fn power16(m: &Machine, f: u32) -> i32 {
    m.r16(f.wrapping_add(POWER)) as i16 as i32
}

fn dec_power(m: &mut Machine, f: u32) {
    let a = f.wrapping_add(POWER);
    m.w16(a, m.r16(a).wrapping_sub(1));
}

fn region_of(m: &Machine, f: u32) -> u32 {
    m.r8(f.wrapping_add(1)) as u32
}

/// The sum of the powers of the three factions in `f`'s slots at `list`.
fn slot_power(m: &Machine, f: u32, list: u32) -> i32 {
    (0..3).fold(0i32, |s, i| s.wrapping_add(power(m, m.r32(f.wrapping_add(list + 4 * i))) as i32))
}

fn roll100(m: &mut Machine) -> Option<u32> {
    Some(range(m, 0, 100)? as u32)
}

/// 1AEF9: how much `a` and `b` agree: it counts their shared allies and
/// enemies (3 apiece) in a local, then returns the walk counter [195B84]
/// instead (kept): the tally is lost. The fix SharedTies returns it.
pub fn affinity(m: &Machine, a: u32, b: u32) -> u32 {
    if m.fix(&crate::fixes::SHARED_TIES) {
        let shared = |list: u32| {
            let of = |f: u32| (0..3).map(move |i| f.wrapping_add(list + 4 * i));
            of(a).map(|x| m.r32(x)).filter(|&x| x != 0 && of(b).any(|y| m.r32(y) == x)).count()
        };
        return (shared(ALLIES) + shared(ENEMIES)) as u32;
    }
    m.r32(WALK)
}

/// 1B22E: a region faction's war is over: event 0's days, events 0..3 and
/// category 0 cleared.
pub fn clear_war(m: &mut Machine, f: u32) {
    if m.r8(f) == 7 && m.r8(f + 1) != 0xFF {
        let base = REGION_EVENTS + 0x50 * region_of(m, f);
        for a in [0x3A, 0, 0x1D, 0x1E, 0x1F, 0x20] {
            m.w8(base + a, 0);
        }
    }
}

/// 1CBBD: how many of the player's memberships (kind 0Ah, faction id word
/// +4Ah) are `f`, its enemies or its allies; the last one's block goes to
/// 1A4A14 (1CB3C over the player's inventory).
pub fn player_ties(m: &mut Machine, f: u32) -> u32 {
    if f == 0 {
        return 0;
    }
    m.w32(faction::SEEK_B, f);
    m.w32(WALK, 0);
    let first = m.r32(m.r32(0x19_5AA0) + 0x3F);
    object::post_order(m, first, &mut |m: &mut Machine, o: u32| {
        if m.r8(o) == 0xA {
            let fac = faction::find(m, m.r16(o + 0x4A) as i16 as i32 as u32);
            let target = m.r32(faction::SEEK_B);
            if fac != 0 && (fac == target || is_enemy(m, fac, target) != 0 || is_ally(m, fac, target) != 0) {
                m.w32(TIE_BLOCK, o + 0x47);
                m.w32(WALK, m.r32(WALK).wrapping_add(1));
            }
        }
        0
    });
    m.r32(WALK)
}

/// A random faction of type 2, 3 or 7 (19485 until one comes up).
fn pick(m: &mut Machine) -> Option<u32> {
    loop {
        let p = random_faction(m)?;
        // a runaway walk (a cycle in the tree) gives no faction: stop
        if m.faulted() {
            return None;
        }
        if matches!(m.r8(p), 2 | 3 | 7) {
            return Some(p);
        }
    }
}

/// Tell the region's rumour of `f` about `other` (a region faction only).
fn region_rumour(m: &mut Machine, h: &mut impl WorldHooks, f: u32, other: u32, kind: u32, text: u32) -> Option<()> {
    if m.r8(f) == 7 && m.r8(f + 1) != 0xFF {
        let r = region_of(m, f);
        h.rumour(m, f, other, kind, r, text)?;
    }
    Some(())
}

/// 19676: the world's update; `kind` 1 does nothing, 2 is the full one,
/// anything else only moves powers. None where the original faults, and
/// where a faction made its own enemy has closed a cycle in the tree that
/// the original's walks never get out of (faction::WALK_DEPTH).
pub fn update(m: &mut Machine, h: &mut impl WorldHooks, kind: u32) -> Option<()> {
    m.guard(|m| update_body(m, h, kind)).flatten()
}

fn update_body(m: &mut Machine, h: &mut impl WorldHooks, kind: u32) -> Option<()> {
    if kind == 1 {
        return Some(());
    }
    if m.r8(KEEP_RUMOURS) != 0 {
        h.rumours_compact(m);
    }
    h.rumours_open(m);
    let mut f = m.r32(TREE);
    let mut i = 0i32;
    while i < m.r32(COUNT) as i32 {
        if matches!(m.r8(f), 7 | 2 | 3) {
            faction_turn(m, h, f, kind)?;
        }
        i += 1;
        f = f.wrapping_add(RECORD);
    }
    if kind == 2 {
        let count = |m: &Machine, at: u32| (0..REGIONS).filter(|&r| m.r8(at + 0x50 * r) != 0).count() as i32;
        let n = count(m, REGION_EVENTS + 0x1D + 0xB);
        let delta = (n - 1) as u32;
        let a = faction::find(m, 0x2A);
        add_power(m, a, delta);
        let b = faction::find(m, 0x6C);
        add_power(m, b, delta);
        let emperor = |m: &Machine| faction::find(m, 0x1FE);
        if count(m, REGION_EVENTS + 0x1D + 0x13) >= 3 {
            let e = emperor(m);
            add_power(m, e, 1);
        }
        if count(m, REGION_EVENTS + 0x1D + 0x14) >= 3 {
            let e = emperor(m);
            add_power(m, e, u32::MAX);
        }
        if count(m, REGION_EVENTS + 0x3A + m.r8(CAT_A) as u32) >= 3 {
            let e = emperor(m);
            add_power(m, e, u32::MAX);
        }
        if count(m, REGION_EVENTS + 0x3A + m.r8(CAT_B) as u32) >= 3 {
            let e = emperor(m);
            add_power(m, e, 1);
        }
    }
    for text in 0x5AA..=0x5B0 {
        h.rumour(m, 0, 0, 100, 0, text)?;
    }
    h.rumours_close(m);
    m.w8(LAST_REGION, m.r8(REGION));
    Some(())
}

/// One faction's turn: its power drifts; on the full update its pacts,
/// wars, ruler and region events follow.
fn faction_turn(m: &mut Machine, h: &mut impl WorldHooks, f: u32, kind: u32) -> Option<()> {
    drift(m, f)?;
    if kind != 2 {
        return Some(());
    }
    let q5 = power16(m, f) / 5;
    if is_regional(m, f) != 0 && event(m, region_of(m, f), 0) {
        let base = REGION_EVENTS + 0x50 * region_of(m, f);
        m.w8(base + 0x1D, 0);
        m.w8(base + 0x1E, 1);
    }
    pacts(m, h, f, q5)?;
    war(m, h, f)?;
    new_enemy(m, h, f, q5)?;
    ruler(m, h, f)?;
    if m.r8(f + 1) != 0xFF && m.r8(f) == 7 {
        region_events(m, h, f)?;
    }
    Some(())
}

/// Power rises when the ruler's quality plus a tenth of the allies' power
/// minus a tenth of the enemies' plus a tenth of the parent's beats d100
/// (unsigned), else falls; and rises once more if a descendant is
/// stronger.
fn drift(m: &mut Machine, f: u32) -> Option<()> {
    let allies = slot_power(m, f, ALLIES) / 10;
    let enemies = slot_power(m, f, ENEMIES) / 10;
    let parent = m.r32(f + PARENT);
    let p = if parent != 0 { power16(m, parent) / 10 } else { 0 };
    let roll = roll100(m)?;
    let score = m.r32(f + QUALITY).wrapping_add(allies as u32).wrapping_sub(enemies as u32).wrapping_add(p as u32);
    add_power(m, f, if score > roll { 1 } else { u32::MAX });
    if power16(m, f) < strongest_below(m, f) as i32 {
        add_power(m, f, 1);
    }
    Some(())
}

/// The odds of keeping a pact or making one: (quality + power/5 +
/// affinity) / 5, unsigned.
fn standing(m: &Machine, f: u32, other: u32, q5: i32) -> u32 {
    m.r32(f + QUALITY).wrapping_add(q5 as u32).wrapping_add(affinity(m, f, other)) / 5
}

/// Allies are dropped when d100 beats standing + 70, enemies (unless they
/// border) when it beats the bare standing; then one empty ally slot may
/// take a new ally.
fn pacts(m: &mut Machine, h: &mut impl WorldHooks, f: u32, q5: i32) -> Option<()> {
    for i in 0..3 {
        let roll = roll100(m)?;
        let ally = m.r32(f + ALLIES + 4 * i);
        if ally != 0 && standing(m, f, ally, q5).wrapping_add(0x46) < roll {
            break_ally(m, h, f, i)?;
        }
    }
    for i in 0..3 {
        let enemy = m.r32(f + ENEMIES + 4 * i);
        if borders(m, f, enemy) != 0 {
            continue;
        }
        let roll = roll100(m)?;
        let enemy = m.r32(f + ENEMIES + 4 * i);
        if enemy != 0 && standing(m, f, enemy, q5) < roll {
            break_enemy(m, h, f, i)?;
        }
    }
    for i in 0..3 {
        if m.r32(f + ALLIES + 4 * i) != 0 {
            continue;
        }
        let p = pick(m)?;
        if !fit(m, f, p, ALLIES) || relation(m, f, p) != 0 {
            continue;
        }
        let roll = roll100(m)?;
        if standing(m, f, p, q5) > roll {
            region_rumour(m, h, f, p, 0x1A, 0x5C9)?;
            region_rumour(m, h, p, f, 0x1A, 0x5C9)?;
            make_ally(m, h, f, i, p)?;
        }
        break;
    }
    Some(())
}

/// Whether `p` can join `f` in list `list` (allies or enemies): not
/// already an ally or enemy of `f`, not an enemy of `f`'s partners on
/// that side, not an ally of the other side's.
fn fit(m: &Machine, f: u32, p: u32, list: u32) -> bool {
    let other = if list == ALLIES { ENEMIES } else { ALLIES };
    if is_ally(m, f, p) != 0 || is_enemy(m, f, p) != 0 {
        return false;
    }
    let slots = |list: u32| (0..3).map(move |i| f + list + 4 * i);
    if slots(list).any(|s| is_enemy(m, m.r32(s), p) != 0) {
        return false;
    }
    !slots(other).any(|s| is_ally(m, m.r32(s), p) != 0)
}

/// The enemy at war, by the walk counter (re-read as the original does).
fn foe(m: &Machine, f: u32) -> u32 {
    m.r32(f + ENEMIES + 4 * m.r32(WALK))
}

/// A war with the first enemy found at war (1AC53 counts its calls in
/// [195B84], one less is that enemy's slot): peace, a declaration, or a
/// battle (5% it ends instead).
fn war(m: &mut Machine, h: &mut impl WorldHooks, f: u32) -> Option<()> {
    m.w32(WALK, 0);
    let at = |m: &mut Machine, i: u32| {
        let e = m.r32(f + ENEMIES + 4 * i);
        at_war(m, f, e) != 0
    };
    if !(at(m, 0) || at(m, 1) || at(m, 2)) {
        return Some(());
    }
    m.w32(WALK, m.r32(WALK).wrapping_sub(1));
    let r = region_of(m, f);
    if event(m, r, 2) || event(m, r, 3) {
        clear_war(m, f);
        let e = foe(m, f);
        clear_war(m, e);
        let saved = m.r32(WALK);
        m.w32(WALK, 0);
        let back = |m: &mut Machine, i: u32| {
            let e = m.r32(f + ENEMIES + 4 * i);
            at_war(m, e, f) != 0
        };
        if back(m, 0) || back(m, 1) || back(m, 2) {
            // the slot counted without taking one off (kept)
            let e = m.r32(f + ENEMIES + 4 * saved);
            m.w32(e.wrapping_add(4 * m.r32(WALK)).wrapping_add(0x40), 0);
        }
        m.w32(f + ENEMIES + 4 * saved, 0);
    } else if event(m, r, 0) {
        // never taken: at war means regional, and a regional faction's
        // event 0 became event 1 before the pacts (kept)
        let e = foe(m, f);
        h.rumour(m, f, e, 0, region_of(m, f), 0x5C7)?;
        let er = region_of(m, e);
        h.rumour(m, e, f, 0, er, 0x5C7)?;
        start_event(m, region_of(m, f), 1)?;
        start_event(m, er, 1)?;
    } else if event(m, r, 1) {
        if range(m, 1, 100)? <= 5 {
            end_event(m, region_of(m, f), 1);
            let e = foe(m, f);
            end_event(m, region_of(m, e), 1);
        } else {
            battle(m, h, f)?;
        }
    }
    Some(())
}

/// Each side loses d(strength / 10) power (strength: a fifth of its allies'
/// power plus its own); a side more than twice the other's strength wins:
/// it gains half the loser's power, the loser's region goes to event 3 and
/// the winner's to 2. Otherwise only a rumour of fighting.
fn battle(m: &mut Machine, h: &mut impl WorldHooks, f: u32) -> Option<()> {
    let ours = (slot_power(m, f, ALLIES) / 5).wrapping_add(power16(m, f));
    let e = foe(m, f);
    let theirs = (slot_power(m, e, ALLIES) / 5).wrapping_add(power16(m, e));
    let loss = range(m, 1, ours / 10)?;
    m.w16(f + POWER, m.r16(f + POWER).wrapping_sub(loss as u16));
    let e = foe(m, f);
    let loss = range(m, 1, theirs / 10)?;
    m.w16(e + POWER, m.r16(e + POWER).wrapping_sub(loss as u16));
    if ours < theirs {
        if theirs.wrapping_sub(ours) > ours {
            let e = foe(m, f);
            h.rumour(m, e, f, 100, 0, 0x580)?;
            let half = power16(m, f) / 2;
            let e = foe(m, f);
            add_power(m, e, half as u32);
            let e = foe(m, f);
            start_event(m, region_of(m, e), 2)?;
            start_event(m, region_of(m, f), 3)?;
        } else {
            let e = foe(m, f);
            h.rumour(m, f, e, 100, 0, 0x57F)?;
        }
    } else if ours.wrapping_sub(theirs) > theirs {
        let e = foe(m, f);
        h.rumour(m, f, e, 100, 0, 0x580)?;
        let half = power16(m, foe(m, f)) / 2;
        add_power(m, f, half as u32);
        let e = foe(m, f);
        start_event(m, region_of(m, e), 3)?;
        start_event(m, region_of(m, f), 2)?;
    } else {
        let e = foe(m, f);
        h.rumour(m, f, e, 100, 0, 0x57F)?;
    }
    Some(())
}

/// One empty enemy slot may take a new enemy (a rival of `f`'s own family
/// adds 10 to the odds against); bordering regions declare war.
fn new_enemy(m: &mut Machine, h: &mut impl WorldHooks, f: u32, q5: i32) -> Option<()> {
    for i in 0..3 {
        if m.r32(f + ENEMIES + 4 * i) != 0 {
            continue;
        }
        let p = pick(m)?;
        if !fit(m, f, p, ENEMIES) {
            continue;
        }
        let rel = relation(m, f, p);
        // (3 only comes through a cycle in the tree)
        if rel == 1 || rel == 3 {
            continue;
        }
        let bonus = if rel == 2 { 10 } else { 0 };
        let roll = roll100(m)?;
        if standing(m, f, p, q5).wrapping_add(bonus).wrapping_add(0x46) >= roll {
            break;
        }
        region_rumour(m, h, f, p, 0x1B, 0x5CA)?;
        region_rumour(m, h, p, f, 0x1B, 0x5CA)?;
        make_enemy(m, h, f, i, p)?;
        if is_regional(m, f) != 0 && is_regional(m, p) != 0 && borders(m, f, p) != 0 {
            h.rumour(m, f, p, 100, 0, 0x57F)?;
            region_rumour(m, h, f, p, 0x1C, 0x5C7)?;
            region_rumour(m, h, p, f, 0x1C, 0x5C7)?;
            start_event(m, region_of(m, f), 0)?;
            start_event(m, region_of(m, p), 0)?;
        }
        break;
    }
    Some(())
}

/// Unless flagged otherwise, a new ruler comes when d100 beats quality/3
/// + 70: quality 20..70, the seed shifted up with a fresh rand() below.
fn ruler(m: &mut Machine, h: &mut impl WorldHooks, f: u32) -> Option<()> {
    if m.r16(f + FLAGS) & 0x10 != 0 {
        return Some(());
    }
    let t = m.r32(f + QUALITY) / 3;
    let roll = roll100(m)?;
    if roll <= t.wrapping_add(0x46) {
        return Some(());
    }
    region_rumour(m, h, f, 0, 0xC, 0x5C8)?;
    let q = range(m, 0, 0x32)?;
    m.w32(f + QUALITY, (q + 0x14) as u32);
    let seed = m.r32(f + SEED) << 16;
    m.w32(f + SEED, seed);
    let low = rand(m);
    m.w32(f + SEED, (seed & 0xFFFF_0000) | low);
    // the player's objects may point past memory: the original faults
    if m.guard(|m| player_ties(m, f))? != 0 {
        h.rumour(m, f, 0, 100, 0, 0x57E)?;
    }
    Some(())
}

/// A region's own events: unrest (7..9, then 4..6, the second costing the
/// overlord and the region power), the kingdom's claim (12h), the royal
/// quarrel (0Bh) and the guild quarrel (0Ah).
fn region_events(m: &mut Machine, h: &mut impl WorldHooks, f: u32) -> Option<()> {
    let r = region_of(m, f);
    let allies = slot_power(m, f, ALLIES) / 10;
    let quality = m.r32(f + QUALITY);
    let odds = |m: &Machine| (allies as u32).wrapping_add(quality / 5).wrapping_add((power16(m, f) / 5) as u32);
    if event(m, r, 9) {
        end_event(m, r, 9);
    } else if event(m, r, 8) {
        let t = odds(m);
        if roll100(m)? < t {
            h.rumour(m, f, 0, 7, r, 0x5C5)?;
            start_event(m, r, 9)?;
        }
    } else if event(m, r, 7) {
        h.rumour(m, f, 0, 7, r, 0x5C5)?;
        start_event(m, r, 8)?;
    } else if range(m, 1, 100)? <= 2 {
        let t = quality.wrapping_add(allies as u32);
        if roll100(m)? > t {
            h.rumour(m, f, 0, 7, r, 0x5C5)?;
            start_event(m, r, 7)?;
        }
    }
    let lord_id = m.r32(OVERLORD + 4 * r);
    let lord = if lord_id != 0 { faction::find(m, m.r16(OVERLORD + 4 * r) as i16 as i32 as u32) } else { 0 };
    let unrest = |m: &mut Machine| {
        if lord != 0 {
            dec_power(m, lord);
        }
        dec_power(m, f);
    };
    if event(m, r, 6) {
        end_event(m, r, 6);
    } else if event(m, r, 5) {
        unrest(m);
        let t = odds(m);
        if roll100(m)? < t {
            h.rumour(m, f, 0, 4, r, 0x5C6)?;
            start_event(m, r, 6)?;
        }
    } else if event(m, r, 4) {
        unrest(m);
        h.rumour(m, f, 0, 4, r, 0x5C6)?;
        start_event(m, r, 5)?;
    } else if range(m, 1, 100)? <= 2 {
        let t = quality.wrapping_add(allies as u32);
        if roll100(m)? > t {
            unrest(m);
            h.rumour(m, f, 0, 4, r, 0x5C6)?;
            start_event(m, r, 4)?;
        }
    }
    if m.r32(OVERLORD + 4 * r) == 0 {
        end_event(m, r, 0x12);
    } else {
        let g = faction::find(m, m.r16(OVERLORD + 4 * r) as i16 as i32 as u32);
        if event(m, r, 0x12) {
            dec_power(m, g); // no check for a missing overlord (kept)
        }
        let t = (power16(m, g) - power16(m, f) + 5) / 5;
        if (range(m, 0, 100)?) < t && power16(m, g) < power16(m, f) * 2 {
            m.w16(REGION_EVENTS + 0x4C + 0x50 * r, m.r16(g.wrapping_add(0x21)));
            h.rumour(m, f, 0, 0x12, r, 0x5C4)?;
            start_event(m, r, 0x12)?;
            dec_power(m, g);
        } else {
            end_event(m, r, 0x12);
        }
    }
    if event(m, r, 0xB) {
        dec_power(m, f);
    }
    let a = faction::find(m, 0x2A);
    let b = faction::find(m, 0x6C);
    let royals = (power16(m, a) + power16(m, b)) / 2;
    let t = (royals - power16(m, f) + 5) / 5;
    if range(m, 0, 100)? < t {
        h.rumour(m, 0, 0, 0xB, r, 0x582)?;
        start_event(m, r, 0xB)?;
        dec_power(m, f);
    } else {
        end_event(m, r, 0xB);
    }
    if event(m, r, 0xA) {
        let g = region_faction(m, r, 8)?;
        add_power(m, g, u32::MAX);
    }
    let g = region_faction(m, r, 8)?;
    if g == 0 {
        end_event(m, r, 0xA);
    } else {
        let t = (power16(m, g) - power16(m, f) + 5) / 5;
        if range(m, 0, 100)? < t {
            h.rumour(m, f, 0, 0xA, r, 0x5C3)?;
            start_event(m, r, 0xA)?;
            dec_power(m, g);
        } else {
            end_event(m, r, 0xA);
        }
    }
    Some(())
}
