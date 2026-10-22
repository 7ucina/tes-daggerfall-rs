//! damage.c 2E032, the to-hit roll, against the original (harness/gen_tohit.py).
use daggerfall::combat::{CombatHooks, PLAYER, PLAYER_DEFENCE, SWING_TO_HIT, to_hit};
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
mod common;
use common::hex;

const A: u32 = 0x30_0000;
const T: u32 = 0x30_1000;
const SIZE: usize = 0x400;

#[derive(Default)]
pub struct Rec {
    pub calls: Vec<String>,
}

impl CombatHooks for Rec {
    fn tally_skill(&mut self, _: &mut Machine, skill: u32, times: u32) {
        self.calls.push(format!("S {skill:x} {times:x}"));
    }
    fn damage(&mut self, _: &mut Machine, _: u32, _: i32, _: u32) -> i32 {
        unreachable!("to-hit deals no damage")
    }
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let mut cases = 0;
    for line in include_str!("vectors/tohit.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let i: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = i[0].parse().unwrap();
        let b = common::bufs(n * 2, &[SIZE, SIZE], i[9]);
        common::place(&mut m, &[A, T], &b);
        m.w32(SEED, hex(i[1]));
        m.w32(PLAYER, hex(i[2]));
        m.w16(SWING_TO_HIT, hex(i[7]) as u16);
        m.w32(PLAYER_DEFENCE, hex(i[8]));
        let mut h = Rec::default();
        let hit = to_hit(&mut m, &mut h, A, T, hex(i[3]), hex(i[4]) as i32, hex(i[5]) as i32, hex(i[6]) as i32);
        let o: Vec<&str> = p[1].split(' ').collect();
        assert_eq!(hit as u32, o[0].parse::<u32>().unwrap(), "{line}");
        assert_eq!(common::digests(&m, &[A, T], &[SIZE, SIZE]), o[1..3].join(" "), "{line}");
        assert_eq!(m.r32(SEED), o[3].parse::<u32>().unwrap(), "{line}");
        assert_eq!(h.calls.join(" ; "), p.get(2).copied().unwrap_or(""), "{line}");
        cases += 1;
    }
    assert_eq!(cases, 12000);
}
