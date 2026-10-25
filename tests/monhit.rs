//! damage.c 2F02C against the original (harness/gen_monhit.py).
use daggerfall::damage::{GAME_TIME, HitHooks, PLAYER, monster_hit};
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
mod common;
use common::hex;

const ATTACKER: u32 = 0x30_0000;
const TARGET: u32 = 0x30_1000;
const PLAYER_REC: u32 = 0x30_2000;
const SIZE: usize = 0x400;

struct Rec {
    calls: Vec<String>,
    answer: u32,
}

impl HitHooks for Rec {
    fn disease(&mut self, _: &mut Machine, target: u32, table: u32) {
        self.calls.push(format!("D {target:x} {table:x} 0 0"));
    }
    fn has_effect(&mut self, _: &mut Machine, target: u32, effect: u32) -> u32 {
        self.calls.push(format!("H {target:x} {effect:x} 0 {}", self.answer));
        self.answer
    }
    fn add_effect(&mut self, _: &mut Machine, attacker: u32, target: u32, effect: u32) {
        self.calls.push(format!("A {attacker:x} {target:x} {effect:x}"));
    }
    fn black_out(&mut self, _: &mut Machine, target: u32) {
        self.calls.push(format!("B {target:x}"));
    }
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let mut cases = 0;
    for line in common::vectors("monhit.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let i: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = i[0].parse().unwrap();
        for (k, a) in [ATTACKER, TARGET, PLAYER_REC].into_iter().enumerate() {
            let b = common::fill(n * 3 + k as u64, SIZE);
            m.mem[a as usize..a as usize + SIZE].copy_from_slice(&b);
        }
        m.w8(PLAYER_REC + 0x81, hex(i[4]) as u8);
        m.w8(PLAYER_REC + 0x43, hex(i[5]) as u8);
        m.w16(TARGET + 0xE2, hex(i[6]) as u16);
        m.w8(ATTACKER + 0x8A, hex(i[7]) as u8);
        m.w32(PLAYER, PLAYER_REC);
        m.w32(GAME_TIME, hex(i[2]));
        m.w32(SEED, hex(i[1]));
        let mut h = Rec { calls: Vec::new(), answer: hex(i[3]) };
        monster_hit(&mut m, &mut h, ATTACKER, TARGET);
        let after: Vec<String> = [ATTACKER, TARGET, PLAYER_REC]
            .iter()
            .map(|&a| format!("{:08x}", common::fnv(&m.mem[a as usize..a as usize + SIZE])))
            .collect();
        let o: Vec<&str> = p[1].split(' ').collect();
        assert_eq!(after.join(" "), o[..3].join(" "), "{line}");
        assert_eq!(m.r32(SEED), o[3].parse::<u32>().unwrap(), "{line}");
        assert_eq!(h.calls.join(" ; "), p.get(2).copied().unwrap_or(""), "{line}");
        cases += 1;
    }
    assert_eq!(cases, 3000);
}
