//! Round fix-investigate-2 (docs/rounds/fix-investigate-2.md): the
//! catalogue's last three unconfirmed reports, each on the case
//! harness/confirm_fixes.py runs on the original - with the fix off the
//! port gives the original's result (quoted from its output), with it on
//! the corrected one.
use daggerfall::attack::{AttackHooks, use_door};
use daggerfall::combat::{BlowHooks, blow};
use daggerfall::damage::HitHooks;
use daggerfall::fixes::{self, Fix};
use daggerfall::machine::Machine;
use daggerfall::spellbook::{BookHooks, FOUND, LAST_SPELL, recast};
#[macro_use]
mod common;

const PLAYER: u32 = 0x19_5BE0;
const PLAYER_OBJECT: u32 = 0x19_5AA0;
const CLASS: u32 = 0x19_5BEC;
const SEED: u32 = 0x18_89F0;

fn with(m: &mut Machine, f: &Fix, on: bool) {
    m.fixes = if on { 1 << f.bit } else { 0 };
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

#[derive(Default)]
struct Rec {
    calls: Vec<String>,
    dmg: common::DmgAnswers,
    said: Vec<u32>,
}

damage_hooks!(Rec);

impl HitHooks for Rec {
    fn disease(&mut self, _: &mut Machine, _: u32, _: u32) {}
    fn has_effect(&mut self, _: &mut Machine, _: u32, _: u32) -> u32 {
        0
    }
    fn add_effect(&mut self, _: &mut Machine, _: u32, _: u32, _: u32) {}
    fn black_out(&mut self, _: &mut Machine, _: u32) {}
}

impl BlowHooks for Rec {
    fn wear(&mut self, _: &mut Machine, _: u32, _: i32) {}
}

impl AttackHooks for Rec {
    fn call(&mut self, _: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if addr == 0x7_CBA1 {
            self.said.push(args.first().copied().unwrap_or(0));
        }
        0
    }
    fn heading(&mut self, _: &mut Machine, _: u32, _: u32, _: u32, _: u32) -> u32 {
        0
    }
    fn ahead(&mut self, _: &mut Machine, h1: u32, h3: u32, _: u32) -> [u32; 3] {
        [h1, h3, 0]
    }
    fn aim(&mut self, _: &mut Machine, _: u32, _: [u32; 3], _: u32) {}
    fn stale(&mut self, _: &mut Machine) -> i32 {
        0
    }
}

/// confirm_fixes.py `forbidden_h2h`: "+0Eh 0: bare hands, chance 50,
/// damage rolled yes | +0Eh 4: bare hands, chance 50, damage rolled yes |
/// 98CE4 dagger, short blade forbidden: 1 (box 42c)". The player's
/// bare-handed blows over 200 seeds, Hand-to-Hand 100: the target's
/// health falls with the class's +0Eh 0 or 4 alike in the original; with
/// the fix, a class forbidding hand to hand lands none.
#[test]
fn forbidden_hand_to_hand_both_sides() {
    let Some(mut m) = common::machine() else { return };
    let (att, tgt, cls) = (0x30_0000u32, 0x30_1000u32, 0x30_5000u32);
    let landed = |m: &mut Machine, forbid: u16| -> u32 {
        let mut n = 0;
        for seed in 0..200u32 {
            let mut a = vec![0u8; 0x400];
            let mut t = vec![0u8; 0x400];
            for b in [&mut a, &mut t] {
                for (at, v) in [(0x26usize, 50u16), (0x2E, 50), (0x7C, 100), (0x7E, 100)] {
                    b[0x47 + at..0x47 + at + 2].copy_from_slice(&v.to_le_bytes());
                }
                b[0x47 + 0x43] = 0x10;
                b[0x47 + 0x81] = 5;
            }
            a[0x47 + 0x43] = 0;
            a[0x47 + 0x81] = 10;
            let hth = 0x47 + 0x9D + 6 * 0x1E;
            a[hth..hth + 2].copy_from_slice(&100u16.to_le_bytes());
            a[0x47 + 0x151..0x47 + 0x153].copy_from_slice(&100u16.to_le_bytes());
            put(m, att, &a);
            put(m, tgt, &t);
            let mut c = vec![0u8; 0x4A];
            c[0xE..0x10].copy_from_slice(&forbid.to_le_bytes());
            put(m, cls, &c);
            m.w32(PLAYER, att + 0x47);
            m.w32(PLAYER_OBJECT, att);
            m.w32(CLASS, cls);
            m.w32(0x19_5AA4, att);
            m.w8(0x19_6274, 0);
            m.w16(0x1A_4B7A, 0);
            m.w32(0x18_DDDC, 0);
            m.w32(SEED, seed.wrapping_mul(7919).wrapping_add(1));
            let mut h = Rec::default();
            blow(m, &mut h, att, tgt, 0, 0).expect("the blow");
            n += (m.r16(tgt + 0x47 + 0x7C) < 100) as u32;
        }
        n
    };
    with(&mut m, &fixes::FORBIDDEN_HAND_TO_HAND, false);
    let (free, forbidden) = (landed(&mut m, 0), landed(&mut m, 4));
    assert!(free > 0, "bare hands land");
    assert_eq!(forbidden, free, "the original: forbidding Hand-to-Hand changes nothing");
    with(&mut m, &fixes::FORBIDDEN_HAND_TO_HAND, true);
    assert_eq!(landed(&mut m, 0), free, "fixed: an allowed Hand-to-Hand as before");
    assert_eq!(landed(&mut m, 4), 0, "fixed: a forbidden Hand-to-Hand lands nothing");
}

/// confirm_fixes.py `open_door`: "open spell (caster level 1, chance
/// 100): level 1: opened | level 5: opened | level 19: opened | level 25:
/// opened" - 7425E never compares the lock's level; fixed, only a lock up
/// to the caster's level opens (TEXT.RSC's Open), the rest "Spell effect
/// failed" as a failed roll's.
#[test]
fn open_spell_lock_level_both_sides() {
    let Some(mut m) = common::machine() else { return };
    let (player, door, bld) = (0x30_0000u32, 0x30_1000u32, 0x30_2000u32);
    let opens = |m: &mut Machine, level: u16| -> bool {
        put(m, player, &[0u8; 0x300]);
        put(m, door, &[0u8; 0x80]);
        put(m, bld, &[0u8; 0x40]);
        let pb = player + 0x47;
        m.w8(pb + 0x81, 1);
        m.w8(pb + 0x89, 0x40);
        m.w8(pb + 0x21E, 100);
        m.w32(pb + 0x74, 7);
        m.w8(door, 0x20);
        m.w16(door + 0x17, level);
        m.w32(bld + 0x14, 1);
        m.w32(PLAYER, pb);
        m.w32(PLAYER_OBJECT, player);
        m.w32(0x19_5A9C, bld);
        m.w8(0x17_89FA, 3);
        m.w32(0x1A_A604, 0);
        m.w32(SEED, 1);
        let mut h = Rec::default();
        use_door(m, &mut h, door, 0).expect("the door");
        m.r16(door + 0x15) & 0x140 == 0x140
    };
    with(&mut m, &fixes::OPEN_SPELL_LOCK_LEVEL, false);
    assert_eq!([1, 5, 19, 25].map(|l| opens(&mut m, l)), [true; 4], "the original: every lock");
    with(&mut m, &fixes::OPEN_SPELL_LOCK_LEVEL, true);
    assert_eq!([1, 5, 19, 25].map(|l| opens(&mut m, l)), [true, false, false, false], "fixed: up to the caster's level");
}

#[derive(Default)]
struct Book {
    said: Vec<u32>,
}

impl daggerfall::disease::ScheduleHooks for Book {
    fn message(&mut self, _: &mut Machine, _: u32) {}
    fn notice(&mut self, _: &mut Machine, _: u32, _: u32) {}
    fn paper_doll(&mut self, _: &mut Machine) {}
    fn hands(&mut self, _: &mut Machine) {}
}

impl BookHooks for Book {
    fn open(&mut self, _: &mut Machine, _: u32) -> u32 {
        0
    }
    fn picture(&mut self, _: &mut Machine, _: u32) {}
    fn text(&mut self, _: &mut Machine, _: u32, _: u32, _: u32, _: u32, _: u32) {}
    fn font(&mut self, _: &mut Machine, _: u32) {}
    fn poll(&mut self, _: &mut Machine, _: u32) -> u32 {
        0
    }
    fn show(&mut self, _: &mut Machine, _: u32) {}
    fn sound(&mut self, _: &mut Machine, _: u32, _: u32, _: u32) {}
    fn say(&mut self, _: &mut Machine, text: u32) {
        self.said.push(text);
    }
    fn broadcast(&mut self, _: &mut Machine, _: u32, _: u32) {}
    fn cast(&mut self, _: &mut Machine, _: u32, _: u32, _: u32) {}
}

/// confirm_fixes.py `lycan_recast`: "answer 1, found 0, 5AE5F readied
/// 100166a (record from address 47h, id 0)". A werebeast's Lycanthropy
/// (5Ch) lives under the saved class, not in the spellbook 5B24C searches,
/// so casting it again is RecastMissingSpell: the copy is made from
/// address 47h. RECAST_MISSING_SPELL (fix-creation-magic) covers it: with
/// it, nothing is cast.
#[test]
fn lycanthropy_recast_is_recast_missing_spell() {
    let Some(mut pw) = common::PoolWorld::new() else { return };
    let run = |pw: &mut common::PoolWorld, fixed: bool| -> (u32, u32, u16, u32) {
        pw.restore();
        let world = pw.m.r32(common::WORLD);
        let player = pw.child(world, 0x200);
        let m = &mut pw.m;
        with(m, &fixes::RECAST_MISSING_SPELL, fixed);
        let pb = player + 0x47;
        put(m, pb, &[0u8; 0x200]);
        m.w16(pb + 0x8D, 100);
        m.w16(pb + 0x8F, 100);
        m.w16(pb + 0x40, 4);
        m.w32(PLAYER_OBJECT, player);
        m.w32(PLAYER, pb);
        m.w32(0x19_5AA4, player);
        let book = pw.child(player, 0x80);
        pw.m.w8(book, 2);
        pw.m.w16(book + 0x67, 0x1B);
        pw.m.w16(book + 0x69, 0);
        let sp = pw.child(book, 0x59);
        pw.m.w8(sp, 9);
        pw.m.w8(sp + 0x90, 0x10);
        let saved = pw.child(player, 0x4A);
        pw.m.w8(saved, 0x1C);
        let lyc = pw.child(saved, 0x59);
        pw.m.w8(lyc, 9);
        pw.m.w8(lyc + 0x90, 0x5C);
        let m = &mut pw.m;
        m.w16(LAST_SPELL, 0x5C);
        m.w16(0x19_5F62, 0);
        m.w32(0x19_5B40, 0);
        m.w32(0x19_5B48, 0);
        let mut h = Book::default();
        let r = recast(m, &mut h).expect("the recast");
        (r, m.r32(FOUND), m.r16(LAST_SPELL), m.r16(pb + 0x8D) as u32)
    };
    let (r, found, last, _) = run(&mut pw, false);
    // the copy readied takes the id byte at address 90h (0), as the
    // original's 5AE5F was given ("id 0")
    assert_eq!((r, found, last), (1, 0, 0), "the original: cast, nothing found (a copy of address 47h)");
    let (r, found, last, points) = run(&mut pw, true);
    assert_eq!((r, found, last, points), (0, 0, 0xFFFF, 100), "fixed: nothing cast, nothing spent");
}
