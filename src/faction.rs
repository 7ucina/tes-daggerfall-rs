//! Factions (faction.c and the helpers in front of it): the faction tree,
//! reputation and power changes and how they spread, relations, random
//! picks, alliances.
//!
//! The tree is built from FACTION.TXT; [19672C] is its first top-level
//! faction and [196710] the number of factions. A faction record (5Ch):
//!   +00 byte  type (7 = province/region)       +01 byte  region (FFh none)
//!   +02 byte  ...                               +03       name
//!   +1D word  player's reputation (-100..100)   +1F word  power (1..100)
//!   +21 word  id                                +23 word, +25 word flags
//!   +27 dword, +2B dword, +33 word, +35..+37 bytes
//!   +38 3 dwords allies    +44 3 dwords enemies   (pointers once resolved)
//!   +50 next sibling       +54 first child        +58 parent
//!
//! Several walks keep their state in globals, as the original does:
//! [195B84] (a counter or flag set shared by many routines), [190BE4],
//! [19670C], [19671C]. They are compared too.

use crate::guild::membership_bits;
use crate::machine::Machine;
use crate::random::range;

pub const TREE: u32 = 0x19_672C;
pub const COUNT: u32 = 0x19_6710;
pub const WALK: u32 = 0x19_5B84;
pub const TARGET: u32 = 0x19_0BE4;
pub const SEEK_A: u32 = 0x19_670C;
pub const SEEK_B: u32 = 0x19_671C;
/// Regions bordering each region: 11 bytes per region.
const BORDERS: u32 = 0x17_C668;

const REP: u32 = 0x1D;
const POWER: u32 = 0x1F;
const ID: u32 = 0x21;
const ALLIES: u32 = 0x38;
const ENEMIES: u32 = 0x44;
const NEXT: u32 = 0x50;
const CHILD: u32 = 0x54;
const PARENT: u32 = 0x58;

/// Routines outside the faction code.
pub trait FactionHooks {
    /// 1CF3E: a rumour about `a` and `b` (amount, kind, text id); None
    /// where it faults (its caller stops there, as the original does).
    fn rumour(&mut self, m: &mut Machine, a: u32, b: u32, amount: u32, kind: u32, text: u32) -> Option<()>;
}

fn rd(m: &Machine, a: u32) -> u32 {
    m.r32(a)
}

/// How far the tree walks below go before they count as the original
/// running away. A faction made its own enemy writes itself into its first
/// zero link past the slots (its next, child or parent link), closing a
/// cycle: the original then loops forever or recurses until its stack has
/// overwritten what lies below it. Real trees are a few levels deep and a
/// few hundred factions long.
pub const WALK_DEPTH: u32 = 4096;
pub const WALK_STEPS: u32 = 0x10000;

/// A walk past WALK_DEPTH or WALK_STEPS: the original's endless loop or
/// recursion through a cycle - a bound stop (`Machine::bound_stop`: None
/// from the guard, compared as a 'bound' line); true once the machine has
/// stopped.
fn runaway(m: &Machine, over: bool) -> bool {
    if over {
        // an endless walk of the original's: a bound stop, where the
        // generators stop it too (gen_world: the recursion's depth, a
        // node met again); outside a guard, the access past memory panics
        m.bound_stop();
        if !m.faulted() {
            m.r8(crate::machine::MEM_TOP);
        }
    }
    m.faulted()
}

/// 19323: the faction with `id` in the tree under `first` (siblings, then
/// depth first). The record's id is taken unsigned and the wanted one
/// sign-extended, so ids from 8000h are never found.
pub fn find_in(m: &Machine, first: u32, id: u32) -> u32 {
    find_at(m, first, id, 0)
}

fn find_at(m: &Machine, first: u32, id: u32, depth: u32) -> u32 {
    let want = id as u16 as i16 as i32;
    let mut f = first;
    let mut steps = 0;
    while f != 0 && !runaway(m, depth > WALK_DEPTH || steps > WALK_STEPS) {
        steps += 1;
        if m.r16(f + ID) as i32 == want {
            return f;
        }
        let c = rd(m, f + CHILD);
        if c != 0 {
            let r = find_at(m, c, id, depth + 1);
            if r != 0 {
                return r;
            }
        }
        f = rd(m, f + NEXT);
    }
    0
}

/// 192EE: the faction with `id`.
pub fn find(m: &Machine, id: u32) -> u32 {
    find_in(m, rd(m, TREE), id)
}

/// 1B418: change the reputation by `delta` (16-bit), within -100..100.
pub fn add_rep(m: &mut Machine, f: u32, delta: u32) {
    if f == 0 {
        return;
    }
    let r = (m.r16(f + REP)).wrapping_add(delta as u16);
    m.w16(f + REP, r);
    if r as i16 > 100 {
        m.w16(f + REP, 100);
    } else if (r as i16) < -100 {
        m.w16(f + REP, (-100i16) as u16);
    }
}

/// 1AE0D: change the power by `delta`, capped at 100; below 0 it becomes
/// 1, not 0 (kept).
pub fn add_power(m: &mut Machine, f: u32, delta: u32) {
    if f == 0 {
        return;
    }
    let p = (m.r16(f + POWER)).wrapping_add(delta as u16);
    m.w16(f + POWER, p);
    if p as i16 > 100 {
        m.w16(f + POWER, 100);
    } else if (p as i16) < 0 {
        m.w16(f + POWER, 1);
    }
}

/// 1B1F7: the power (0 for no faction).
pub fn power(m: &Machine, f: u32) -> u32 {
    if f == 0 { 0 } else { m.r16(f + POWER) as i16 as i32 as u32 }
}

/// 1B554: from `first` along the siblings and down: `target` gets
/// `delta`, every other faction half (rounded down).
pub fn spread_rep(m: &mut Machine, first: u32, target: u32, delta: u32) {
    spread_at(m, first, target, delta, 0)
}

fn spread_at(m: &mut Machine, first: u32, target: u32, delta: u32, depth: u32) {
    let mut f = first;
    let mut steps = 0;
    while f != 0 && !runaway(m, depth > WALK_DEPTH || steps > WALK_STEPS) {
        steps += 1;
        if f == target {
            add_rep(m, f, delta);
        } else {
            add_rep(m, f, ((delta as i32) >> 1) as u32);
        }
        let c = rd(m, f + CHILD);
        if c != 0 {
            spread_at(m, c, target, delta, depth + 1);
        }
        f = rd(m, f + NEXT);
    }
}

/// 1B5BE: a reputation change with `f` spreads from its top faction (or
/// the first ancestor with id 6Ch, which takes the change itself) over the
/// whole family. The top faction 34Ch (the Thieves Guild? kept literal)
/// also passes it to the faction of the player's membership 40h.
pub fn change_rep(m: &mut Machine, f: u32, delta: u32) {
    let mut top = f;
    let mut steps = 0;
    while rd(m, top + PARENT) != 0 && !runaway(m, steps > WALK_STEPS) {
        steps += 1;
        if m.r16(top + ID) == 0x6C {
            add_rep(m, top, delta);
            break;
        }
        top = rd(m, top + PARENT);
    }
    if rd(m, top + PARENT) == 0 && m.r16(top + ID) != 0x34C {
        add_rep(m, top, delta);
    }
    if m.r16(top + ID) == 0x34C {
        add_rep(m, top, delta);
        let rec = membership_bits(m, 0x40);
        if rec != 0 {
            top = find(m, m.r16(rec + 3) as i16 as i32 as u32);
        }
        if top != 0 {
            add_rep(m, top, delta);
        }
    }
    // with no faction found this reads the child link at address 54h
    let first = rd(m, top.wrapping_add(CHILD));
    spread_rep(m, first, f, delta);
}

/// 1B470: the player's reputation with `f` changes by `delta`: through its
/// family (1B5BE), allies by half, enemies by minus half. Faction F0h
/// stands for the faction of the player's membership 80h, if any.
pub fn rep_event(m: &mut Machine, f: u32, delta: u32) {
    if f == 0 {
        return;
    }
    let mut f = f;
    if m.r16(f + ID) == 0xF0 {
        let rec = membership_bits(m, 0x80);
        if rec != 0 {
            f = find(m, m.r16(rec + 3) as i16 as i32 as u32);
        }
    }
    change_rep(m, f, delta);
    let half = (delta as i32) >> 1;
    for i in 0..3 {
        let a = rd(m, f + ALLIES + 4 * i);
        if a != 0 {
            add_rep(m, a, half as u32);
        }
    }
    for i in 0..3 {
        let e = rd(m, f + ENEMIES + 4 * i);
        if e != 0 {
            add_rep(m, e, half.wrapping_neg() as u32);
        }
    }
}

/// 1AD21: is `b` among `a`'s enemies?
pub fn is_enemy(m: &Machine, a: u32, b: u32) -> u32 {
    if b == 0 || a == 0 {
        return 0;
    }
    ((0..3).any(|i| rd(m, a + ENEMIES + 4 * i) == b)) as u32
}

/// 1AD97: is `b` among `a`'s allies?
pub fn is_ally(m: &Machine, a: u32, b: u32) -> u32 {
    if a == 0 || b == 0 {
        return 0;
    }
    ((0..3).any(|i| rd(m, a + ALLIES + 4 * i) == b)) as u32
}

/// 1ACCA: a region's faction (type 7 with a region).
pub fn is_regional(m: &Machine, f: u32) -> u32 {
    (m.r8(f) == 7 && m.r8(f + 1) != 0xFF) as u32
}

/// 1B144: do the two factions' regions border each other?
pub fn borders(m: &Machine, a: u32, b: u32) -> u32 {
    if a == 0 || m.r8(a + 1) == 0xFF || b == 0 || m.r8(b + 1) == 0xFF {
        return 0;
    }
    let row = BORDERS + m.r8(a + 1) as u32 * 0xB;
    let rb = m.r8(b + 1);
    (0..0xB).any(|i| m.r8(row + i) == rb) as u32
}

/// 1AC53: two regional factions at war: enemies with bordering regions.
/// Counts its calls in [195B84] (kept).
pub fn at_war(m: &mut Machine, a: u32, b: u32) -> u32 {
    m.w32(WALK, m.r32(WALK).wrapping_add(1));
    (is_regional(m, a) != 0 && is_regional(m, b) != 0 && is_enemy(m, a, b) != 0 && borders(m, a, b) != 0) as u32
}

/// 1AFD5: walk under `first` looking for [19671C] (bit 1, stop) and
/// [19670C] (bit 2, stop going down); returns the bits gathered.
fn seek(m: &mut Machine, first: u32) -> u32 {
    seek_at(m, first, 0)
}

fn seek_at(m: &mut Machine, first: u32, depth: u32) -> u32 {
    if m.r32(WALK) != 0 {
        return m.r32(WALK);
    }
    let mut f = first;
    let mut steps = 0;
    while f != 0 && !runaway(m, depth > WALK_DEPTH || steps > WALK_STEPS) {
        steps += 1;
        if f == m.r32(SEEK_A) {
            m.w8(WALK, m.r8(WALK) | 2);
        }
        if f == m.r32(SEEK_B) {
            m.w8(WALK, m.r8(WALK) | 1);
            return m.r32(WALK);
        }
        let c = rd(m, f + CHILD);
        if c != 0 && m.r8(WALK) & 2 == 0 {
            seek_at(m, c, depth + 1);
        }
        f = rd(m, f + NEXT);
    }
    m.r32(WALK)
}

/// 1B06F: how `b` stands to `a`: 3 if found in its own subtree (as the
/// walk is set up, only through a cycle), 2 a sibling (or `a` itself), 1 an
/// ancestor, 0 otherwise.
pub fn relation(m: &mut Machine, a: u32, b: u32) -> u32 {
    m.w32(SEEK_B, b);
    m.w32(SEEK_A, rd(m, a + PARENT));
    m.w32(WALK, 0);
    let first = rd(m, b + CHILD);
    if seek(m, first) & 1 != 0 {
        return 3;
    }
    let parent = rd(m, a + PARENT);
    if parent != 0 {
        let mut s = rd(m, parent + CHILD);
        let mut steps = 0;
        while s != 0 && !runaway(m, steps > WALK_STEPS) {
            steps += 1;
            if s == b {
                return 2;
            }
            s = rd(m, s + NEXT);
        }
    }
    let mut p = a;
    let mut steps = 0;
    while rd(m, p + PARENT) != 0 && !runaway(m, steps > WALK_STEPS) {
        steps += 1;
        p = rd(m, p + PARENT);
        if p == b {
            return 1;
        }
    }
    0
}

/// 193DD: under `first`, note [190BE4] itself or as an ally (bit 1) and as
/// an enemy (bit 2) in [195B84]'s low byte.
fn mentions(m: &mut Machine, first: u32) {
    mentions_at(m, first, 0)
}

fn mentions_at(m: &mut Machine, first: u32, depth: u32) {
    let target = m.r32(TARGET);
    let mut f = first;
    let mut steps = 0;
    while f != 0 && !runaway(m, depth > WALK_DEPTH || steps > WALK_STEPS) {
        steps += 1;
        if f == target {
            m.w8(WALK, m.r8(WALK) | 1);
        }
        for i in 0..3 {
            if rd(m, f + ALLIES + 4 * i) == target {
                m.w8(WALK, m.r8(WALK) | 1);
            }
            if rd(m, f + ENEMIES + 4 * i) == target {
                m.w8(WALK, m.r8(WALK) | 2);
            }
        }
        let c = rd(m, f + CHILD);
        if c != 0 {
            mentions_at(m, c, depth + 1);
        }
        f = rd(m, f + NEXT);
    }
}

/// 1939C: whether `target` appears under `first` (1) or as an enemy (2).
pub fn mentioned(m: &mut Machine, target: u32, first: u32) -> u32 {
    m.w32(WALK, 0);
    m.w32(TARGET, target);
    mentions(m, first);
    m.r32(WALK)
}

/// 194C0: the [195B84]-th faction under `first`, counting down as it goes.
fn nth(m: &mut Machine, first: u32) -> u32 {
    nth_at(m, first, 0)
}

fn nth_at(m: &mut Machine, first: u32, depth: u32) -> u32 {
    let mut f = first;
    let mut steps = 0;
    while f != 0 && !runaway(m, depth > WALK_DEPTH || steps > WALK_STEPS) {
        steps += 1;
        if m.r32(WALK) == 0 {
            return f;
        }
        m.w32(WALK, m.r32(WALK).wrapping_sub(1));
        let c = rd(m, f + CHILD);
        if c != 0 {
            let r = nth_at(m, c, depth + 1);
            if r != 0 {
                return r;
            }
        }
        f = rd(m, f + NEXT);
    }
    0
}

/// 19485: a random faction (with none counted the dice divide by zero:
/// the divide-error handler makes it number 0).
pub fn random_faction(m: &mut Machine) -> Option<u32> {
    let n = range(m, 0, m.r32(COUNT).wrapping_sub(1) as i32)?;
    m.w32(WALK, n as u32);
    let first = rd(m, TREE);
    Some(nth(m, first))
}

/// 195C4: count the factions of `kind` under `first` into [195B84].
fn count_kind(m: &mut Machine, first: u32, kind: u8) {
    count_kind_at(m, first, kind, 0)
}

fn count_kind_at(m: &mut Machine, first: u32, kind: u8, depth: u32) {
    let mut f = first;
    let mut steps = 0;
    while f != 0 && !runaway(m, depth > WALK_DEPTH || steps > WALK_STEPS) {
        steps += 1;
        if m.r8(f) == kind {
            m.w32(WALK, m.r32(WALK).wrapping_add(1));
        }
        let c = rd(m, f + CHILD);
        if c != 0 {
            count_kind_at(m, c, kind, depth + 1);
        }
        f = rd(m, f + NEXT);
    }
}

/// 19532: the [195B84]-th faction of `kind`; a faction's own count goes
/// down only after its children were searched.
fn nth_kind(m: &mut Machine, first: u32, kind: u8) -> u32 {
    nth_kind_at(m, first, kind, 0)
}

fn nth_kind_at(m: &mut Machine, first: u32, kind: u8, depth: u32) -> u32 {
    let mut f = first;
    let mut steps = 0;
    while f != 0 && !runaway(m, depth > WALK_DEPTH || steps > WALK_STEPS) {
        steps += 1;
        if m.r32(WALK) == 0 && m.r8(f) == kind {
            return f;
        }
        let c = rd(m, f + CHILD);
        if c != 0 {
            let r = nth_kind_at(m, c, kind, depth + 1);
            if r != 0 {
                return r;
            }
        }
        if m.r8(f) == kind {
            m.w32(WALK, m.r32(WALK).wrapping_sub(1));
        }
        f = rd(m, f + NEXT);
    }
    0
}

/// 1961A: a random faction of type `kind` (with none of the type the dice
/// divide by zero: the divide-error handler makes it the first).
pub fn random_of_kind(m: &mut Machine, kind: u32) -> Option<u32> {
    m.w32(WALK, 0);
    let first = rd(m, TREE);
    count_kind(m, first, kind as u8);
    let n = range(m, 0, m.r32(WALK).wrapping_sub(1) as i32)?;
    m.w32(WALK, n as u32);
    Some(nth_kind(m, first, kind as u8))
}

/// 1AE63: the highest power under `first` into [195B84] (signed).
fn max_power(m: &mut Machine, first: u32) {
    max_power_at(m, first, 0)
}

fn max_power_at(m: &mut Machine, first: u32, depth: u32) {
    let mut f = first;
    let mut steps = 0;
    while f != 0 && !runaway(m, depth > WALK_DEPTH || steps > WALK_STEPS) {
        steps += 1;
        let c = rd(m, f + CHILD);
        if c != 0 {
            max_power_at(m, c, depth + 1);
        }
        let p = m.r16(f + POWER) as i16 as i32;
        if p > m.r32(WALK) as i32 {
            m.w32(WALK, p as u32);
        }
        f = rd(m, f + NEXT);
    }
}

/// 1AEBE: the highest power among `f`'s descendants (0 if none above).
pub fn strongest_below(m: &mut Machine, f: u32) -> u32 {
    m.w32(WALK, 0);
    let c = rd(m, f + CHILD);
    max_power(m, c);
    m.r32(WALK)
}

/// 1CC16: how many allies.
pub fn ally_count(m: &Machine, f: u32) -> u32 {
    (0..3).filter(|i| rd(m, f + ALLIES + 4 * i) != 0).count() as u32
}

/// 1CC6E: how many enemies.
pub fn enemy_count(m: &Machine, f: u32) -> u32 {
    (0..3).filter(|i| rd(m, f + ENEMIES + 4 * i) != 0).count() as u32
}

/// 1CCC6 / 1CD56: `b` becomes `a`'s ally (enemy) in `a`'s slot `slot` and
/// `a` takes `b`'s first free slot (searched without a bound), unless
/// `b` already has three. A rumour goes out. Returns 1 if made (None
/// where the rumour faults).
fn pact(m: &mut Machine, h: &mut impl FactionHooks, a: u32, slot: u32, b: u32, list: u32, text: u32) -> Option<u32> {
    let full = if list == ALLIES { ally_count(m, b) } else { enemy_count(m, b) };
    if full == 3 {
        return Some(0);
    }
    m.w32(a.wrapping_add(slot.wrapping_mul(4)).wrapping_add(list), b);
    let mut i = 0u32;
    while rd(m, b.wrapping_add(i * 4).wrapping_add(list)) != 0 {
        i += 1;
    }
    m.w32(b.wrapping_add(i * 4).wrapping_add(list), a);
    h.rumour(m, a, b, 100, 0, text)?;
    Some(1)
}

pub fn make_ally(m: &mut Machine, h: &mut impl FactionHooks, a: u32, slot: u32, b: u32) -> Option<u32> {
    pact(m, h, a, slot, b, ALLIES, 0x578)
}

pub fn make_enemy(m: &mut Machine, h: &mut impl FactionHooks, a: u32, slot: u32, b: u32) -> Option<u32> {
    pact(m, h, a, slot, b, ENEMIES, 0x579)
}

/// 1CDE6 / 1CE92: `a` drops the ally (enemy) in its slot `slot`, which
/// drops `a` in turn if found among its first three (the search reads one
/// slot past them before giving up). A rumour goes out first. Returns 1.
fn unpact(m: &mut Machine, h: &mut impl FactionHooks, a: u32, slot: u32, list: u32, text: u32) -> Option<u32> {
    let at = a.wrapping_add(slot.wrapping_mul(4)).wrapping_add(list);
    let b = rd(m, at);
    h.rumour(m, a, b, 100, 0, text)?;
    m.w32(at, 0);
    let mut i = 0u32;
    while rd(m, b.wrapping_add(i * 4).wrapping_add(list)) != a && i < 3 {
        i += 1;
    }
    if i != 3 {
        m.w32(b.wrapping_add(i * 4).wrapping_add(list), 0);
    }
    Some(1)
}

pub fn break_ally(m: &mut Machine, h: &mut impl FactionHooks, a: u32, slot: u32) -> Option<u32> {
    unpact(m, h, a, slot, ALLIES, 0x57A)
}

pub fn break_enemy(m: &mut Machine, h: &mut impl FactionHooks, a: u32, slot: u32) -> Option<u32> {
    unpact(m, h, a, slot, ENEMIES, 0x57B)
}

/// The background's people so far: enemies (dword), then allies.
pub const BACKGROUND_PEOPLE: u32 = 0x19_66FC;

/// 1C713: add the background's person (`ally` 0: an enemy, 1: an ally):
/// at 8 of that kind already, FFFFh; else a new 27Ah-byte child of the
/// player's object (`new_object`, 8DCE3), of kind 2Dh + ally, flags +15h
/// |= 3, numbered (+1Bh) by the count before it, holding the person's
/// 230h bytes at +47h and the class's 4Ah at +277h; returns its number.
/// None where the object can't be made (the pool is full).
pub fn add_person(
    m: &mut Machine,
    new_object: impl FnOnce(&mut Machine) -> Option<u32>,
    person: u32,
    class: u32,
    ally: u32,
) -> Option<u32> {
    let count = BACKGROUND_PEOPLE.wrapping_add(ally.wrapping_mul(4));
    if m.r32(count) == 8 {
        return Some(0xFFFF);
    }
    let p = new_object(m)?;
    m.w8(p, (ally as u8).wrapping_add(0x2D));
    m.w8(p + 0x15, m.r8(p + 0x15) | 3);
    let k = m.r32(count);
    m.w32(count, k.wrapping_add(1));
    m.w16(p + 0x1B, k as u16);
    crate::cstring::memcpy_at(m, p + 0x47, person, 0x230, 0x17_0464, 0x536, 4);
    crate::cstring::memcpy_at(m, p + 0x277, class, 0x4A, 0x17_0464, 0x537, 4);
    Some(m.r16(p + 0x1B) as u32)
}
