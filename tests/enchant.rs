//! damage.c 2E55C (enchantment/class bonus) and 2E8AE (heal) against the
//! original (harness/gen_enchant.py).
use daggerfall::combat::{CombatHooks, enchantment_bonus, heal};
use daggerfall::machine::Machine;
mod common;
use common::hex;

const I: u32 = 0x30_0000;
const A: u32 = 0x30_1000;
const T: u32 = 0x30_2000;
const SIZE: usize = 0x300;

struct Rec {
    calls: Vec<String>,
    dmg: common::DmgAnswers,
}

impl CombatHooks for Rec {
    fn tally_skill(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!()
    }
}

damage_hooks!(Rec);

fn answers(s: &str) -> common::DmgAnswers {
    let a: Vec<u32> = s.split('.').map(hex).collect();
    common::DmgAnswers { guards: a[0], infected: a[1], faction: a[2] }
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let (mut e, mut h) = (0, 0);
    for line in include_str!("vectors/enchant.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let i: Vec<&str> = p[0].split(' ').collect();
        let o: Vec<&str> = p[1].split(' ').collect();
        let n: u64 = i[1].parse().unwrap();
        if i[0] == "E" {
            let b = common::bufs(n * 3, &[SIZE; 3], i[3]);
            common::place(&mut m, &[I, A, T], &b);
            m.mem[(A - 0x47) as usize..A as usize].fill(0);
            let mut r = Rec { calls: Vec::new(), dmg: answers(i[2]) };
            let got = enchantment_bonus(&mut m, &mut r, I, A, T).expect("the original returns");
            assert_eq!(got as u32, hex(o[0]), "{line}");
            assert_eq!(common::digests(&m, &[I, A, T], &[SIZE; 3]), o[1..].join(" "), "{line}");
            assert_eq!(r.calls.join(" ; "), p.get(2).copied().unwrap_or(""), "{line}");
            e += 1;
        } else {
            let b = common::bufs(100_000 + n, &[SIZE], i[3]);
            common::place(&mut m, &[I], &b);
            let got = heal(&mut m, I, hex(i[2]) as i32);
            assert_eq!(got as u32, hex(o[0]), "{line}");
            assert_eq!(common::digests(&m, &[I], &[SIZE]), o[1], "{line}");
            h += 1;
        }
    }
    assert_eq!((e, h), (6000, 3000));
}
