//! The combat fixes (docs/fixes.md, round fix-combat), each on the case
//! harness/confirm_fixes.py runs on the original: with the fix off the
//! port gives the original's result (quoted from confirm_fixes.py's
//! output), with it on the corrected one.
use daggerfall::combat::{blow_chance, enchantment_bonus, to_hit};
use daggerfall::damage::strike_effects;
use daggerfall::fixes::{self, Fix};
use daggerfall::machine::Machine;
mod common;

const A: u32 = 0x30_0000;
const T: u32 = 0x30_1000;
const I: u32 = 0x30_2000;
const OTHER: u32 = 0x30_3000;
const SIZE: usize = 0x400;
const PLAYER: u32 = 0x19_5BE0;
const SEED: u32 = 0x18_89F0;
const DODGING: usize = 0x14;

fn skill(s: usize) -> usize {
    0x9D + 6 * s
}

fn w16(b: &mut [u8], at: usize, v: u16) {
    b[at..at + 2].copy_from_slice(&v.to_le_bytes());
}

/// confirm_fixes.py's `creature`: attributes 50, healthy, unarmoured, a
/// class kind (below 2Bh), level 5.
fn creature() -> Vec<u8> {
    let mut b = vec![0u8; SIZE];
    for (at, v) in [(0x26, 50), (0x2E, 50), (0x7C, 100), (0x7E, 100)] {
        w16(&mut b, at, v);
    }
    b[0x43] = 0x10;
    b[0x81] = 5;
    b
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn with(m: &mut Machine, f: &Fix, on: bool) {
    m.fixes = if on { 1 << f.bit } else { 0 };
}

struct Rec {
    calls: Vec<String>,
    dmg: common::DmgAnswers,
}

damage_hooks!(Rec);

/// confirm_fixes.py's `hit_rate`: 2E032 over 2000 seeds, chance 50, part
/// 0, bare hands, no bonus; the hits in tenths of a percent.
fn hit_rate(m: &mut Machine, attacker: &[u8], target: &[u8], player: u32) -> u32 {
    let mut hits = 0;
    for seed in 0..2000u32 {
        put(m, A, attacker);
        put(m, T, target);
        m.w32(PLAYER, player);
        m.w16(0x1A_4B7A, 0);
        m.w32(0x18_DDDC, 0);
        m.w32(SEED, seed.wrapping_mul(7919).wrapping_add(1));
        hits += to_hit(m, A, T, 0, 50, -1, 0) as u32;
    }
    hits * 1000 / 2000
}

/// confirm_fixes.py `dodging`: "hit% plain 40.6 | target (the player)
/// Dodging 100: 40.6 (should be ~15.6) | attacker (the player) Dodging
/// 100: 15.8 (should be 40.6)".
#[test]
fn dodging_protects_the_target() {
    let Some(mut m) = common::machine() else { return };
    let plain = creature();
    let mut dodger = creature();
    w16(&mut dodger, skill(DODGING), 100);
    let rates = |m: &mut Machine| {
        (hit_rate(m, &plain, &plain, OTHER), hit_rate(m, &plain, &dodger, T), hit_rate(m, &dodger, &plain, A))
    };
    with(&mut m, &fixes::DODGING_INVERTED, false);
    assert_eq!(rates(&mut m), (406, 406, 158), "the original: the attacker's Dodging spoils its own aim");
    with(&mut m, &fixes::DODGING_INVERTED, true);
    let (base, target_dodges, attacker_dodges) = rates(&mut m);
    assert_eq!(base, 406);
    assert_eq!(attacker_dodges, base, "fixed: the attacker's Dodging leaves its aim alone");
    assert_eq!(target_dodges, 158, "fixed: the target's Dodging 100 protects it");
}

/// confirm_fixes.py `group_bonus`: with the class's bonus to hit against
/// the target's group at level 12, "no enchantments: 0 (should be 12)",
/// "one: type 4 vs the group: 0 (should be 24)", "ten (a full list): 12".
#[test]
fn the_group_bonus_counts() {
    let Some(mut m) = common::machine() else { return };
    let group = m.r8(0x18_4FD7 + 0x10);
    let mut att = creature();
    att[0x23A] = 1 << group;
    att[0x81] = 12;
    let tgt = creature();
    let lists: [Vec<(u16, u16)>; 3] = [vec![], vec![(4, group as u16)], vec![(0x30, 0); 10]];
    let run = |m: &mut Machine| -> Vec<i32> {
        lists
            .iter()
            .map(|ench| {
                let mut item = vec![0u8; SIZE];
                for (k, &(t, p)) in ench.iter().enumerate() {
                    w16(&mut item, 0x43 + 4 * k, t);
                    w16(&mut item, 0x45 + 4 * k, p);
                }
                if ench.len() < 10 {
                    w16(&mut item, 0x43 + 4 * ench.len(), 0xFFFF);
                }
                put(m, I, &item);
                put(m, A, &att);
                put(m, T, &tgt);
                m.mem[(A - 0x47) as usize..A as usize].fill(0);
                let mut r = Rec { calls: Vec::new(), dmg: common::DmgAnswers { guards: 0, infected: 0 } };
                enchantment_bonus(m, &mut r, I, A, T).expect("returns")
            })
            .collect()
    };
    with(&mut m, &fixes::GROUP_BONUS_DROPPED, false);
    assert_eq!(run(&mut m), [0, 0, 12], "the original: dropped at the list's end");
    with(&mut m, &fixes::GROUP_BONUS_DROPPED, true);
    assert_eq!(run(&mut m), [12, 24, 12], "fixed: the bonus so far");
}

/// confirm_fixes.py `expertise` (2E032 stubbed to log the blow's chance):
/// expert in every class, level 10, skills 40 - "a short blade (expert):
/// chance 50 (should be 50) | hand to hand (expert): chance 40 (should be
/// 50)".
#[test]
fn hand_to_hand_expertise_applies() {
    let Some(mut m) = common::machine() else { return };
    let (att, weapon, cls) = (0x30_0000u32, 0x30_2000u32, 0x30_5000u32);
    let a = att + 0x47;
    let chances = |m: &mut Machine, expertise: u8| -> [i32; 2] {
        [true, false].map(|wielded| {
            let mut blk = creature();
            blk[0x43] = 0;
            blk[0x81] = 10;
            for s in 0..0x23 {
                w16(&mut blk, skill(s), 40);
            }
            put(m, a, &blk);
            let mut w = vec![0u8; 0x100];
            w[0x47 + 0x20] = 3;
            w[0x47 + 0x22] = 0;
            put(m, weapon, &w);
            let mut c = vec![0u8; 0x4A];
            c[0xD] = expertise;
            put(m, cls, &c);
            m.w32(PLAYER, a);
            m.w32(0x19_5BEC, cls);
            blow_chance(m, a, if wielded { weapon } else { 0 }).1
        })
    };
    with(&mut m, &fixes::HAND_TO_HAND_EXPERTISE, false);
    assert_eq!(chances(&mut m, 0xFF), [50, 40], "the original: bare hands never expert");
    with(&mut m, &fixes::HAND_TO_HAND_EXPERTISE, true);
    assert_eq!(chances(&mut m, 0xFF), [50, 50], "fixed: Hand-to-Hand's bit counts");
    // a class not expert in Hand-to-Hand (bit 4 clear) stays at 40
    assert_eq!(chances(&mut m, 0xFB)[1], 40, "the bit, not any expertise");
}

/// 2E2CF on a weapon whose ten enchantments all drain (1Ah/2), striking a
/// target with 10 spell points or fewer (strength drained): the roll lands
/// in the loop's counter, so the list never ends - the original's runs in
/// tests/vectors/death.txt that passed 100,000 rounds (`| bound`). Fixed,
/// the ten entries each drain once and the strike ends.
#[test]
fn a_draining_strike_ends() {
    let Some(mut m) = common::machine() else { return };
    let (item, attacker, target, worn) = (0x30_0000u32, 0x30_1000u32, 0x30_2000u32, 0x30_3000u32);
    let run = |m: &mut Machine| {
        let mut it = vec![0u8; SIZE];
        for k in 0..10 {
            w16(&mut it, 0x43 + 4 * k, 0x1A);
            w16(&mut it, 0x45 + 4 * k, 2);
        }
        put(m, item, &it);
        put(m, attacker, &vec![0u8; SIZE]);
        let mut t = vec![0u8; SIZE];
        t[0x47..].copy_from_slice(&creature()[..SIZE - 0x47]);
        w16(&mut t, 0x47 + 0x20, 100);
        w16(&mut t, 0x47 + 0x8D, 5);
        put(m, target, &t);
        let mut wp = vec![0u8; 0x100];
        w16(&mut wp, 0x47 + 0x1D, 30000);
        w16(&mut wp, 0x47 + 0x1F, 30000);
        put(m, worn, &wp);
        m.w32(0x19_5AA8, worn);
        m.w32(PLAYER, OTHER);
        m.w32(SEED, 1);
        let mut r = Rec { calls: Vec::new(), dmg: common::DmgAnswers { guards: 0, infected: 0 } };
        let done = common::run(m, |m| strike_effects(m, &mut r, item, attacker, target, 20)).is_some();
        (done, m.r16(target + 0x47 + 0x20))
    };
    with(&mut m, &fixes::STRIKE_DRAIN_LOOP, false);
    let (done, _) = run(&mut m);
    assert!(!done && m.bounded(), "the original: the drain's loop never ends");
    with(&mut m, &fixes::STRIKE_DRAIN_LOOP, true);
    let (done, strength) = run(&mut m);
    assert!(done, "fixed: the strike ends");
    assert_eq!(strength, 71, "ten drains of 1d6 from 100");
}
