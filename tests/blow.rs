//! damage.c 2D62F, one blow, against the original (harness/gen_blow.py).
use daggerfall::combat::{BlowHooks, CombatHooks, LAST_WEAPON, blow};
use daggerfall::damage::HitHooks;
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
mod common;
use common::hex;

const ADDRS: [u32; 6] = [0x30_0000, 0x30_1000, 0x30_2000, 0x30_3000, 0x30_4000, 0x30_5000];
const SIZES: [usize; 6] = [0x400, 0x400, 0x100, 0x100, 0x400, 0x20];
const GLOBALS: [(u32, usize); 12] = [
    (0x19_5AA0, 4),
    (0x19_5BE0, 4),
    (0x19_5AA4, 4),
    (0x19_6274, 1),
    (0x1A_4B7C, 2),
    (0x1A_4B7A, 2),
    (0x18_DDDC, 4),
    (0x19_5A08, 4),
    (0x19_5ABC, 4),
    (0x19_5BEC, 4),
    (0x19_628E, 1),
    (0x19_629C, 1),
];

#[derive(Default)]
struct Rec {
    calls: Vec<String>,
    damage: Vec<u32>,
    effect: Vec<u32>,
}

impl Rec {
    fn log(&mut self, tag: &str, v: &[u32]) {
        let mut s = tag.to_string();
        for x in v {
            s += &format!(" {x:x}");
        }
        self.calls.push(s);
    }
}

impl CombatHooks for Rec {
    fn tally_skill(&mut self, _: &mut Machine, skill: u32, times: u32) {
        self.log("S", &[skill, times]);
    }
    fn damage(&mut self, _: &mut Machine, entity: u32, amount: i32, source: u32) -> i32 {
        let v = if self.damage.is_empty() { 0 } else { self.damage.remove(0) };
        self.log("D", &[entity, amount as u32, source, v]);
        v as i32
    }
}

impl HitHooks for Rec {
    fn disease(&mut self, _: &mut Machine, target: u32, table: u32) {
        self.log("Z", &[target, table]);
    }
    fn has_effect(&mut self, _: &mut Machine, target: u32, effect: u32) -> u32 {
        let v = if self.effect.is_empty() { 0 } else { self.effect.remove(0) };
        self.log("H", &[target, effect, v]);
        v
    }
    fn add_effect(&mut self, _: &mut Machine, attacker: u32, target: u32, effect: u32) {
        self.log("A", &[attacker, target, effect]);
    }
    fn black_out(&mut self, _: &mut Machine, target: u32) {
        self.log("B", &[target]);
    }
}

impl BlowHooks for Rec {
    fn sound(&mut self, _: &mut Machine, id: u32, obj: u32, vol: u32) {
        self.log("N", &[id, obj, vol]);
    }
    fn message(&mut self, _: &mut Machine, text: u32) {
        self.log("M", &[text]);
    }
    fn reveal(&mut self, _: &mut Machine, obj: u32) {
        self.log("R", &[obj]);
    }
    fn splash(&mut self, _: &mut Machine, target: u32, force: i32, angle: u32, size: i32) {
        self.log("K", &[target, force as u32, angle, size as u32]);
    }
    fn poison(&mut self, _: &mut Machine, target: u32, kind: u32) {
        self.log("P", &[target, kind]);
    }
    fn free_object(&mut self, _: &mut Machine, obj: u32) {
        self.log("F", &[obj]);
    }
    fn strike_effects(&mut self, _: &mut Machine, weapon: u32, attacker: u32, target: u32, dealt: i32) {
        self.log("E", &[weapon, attacker, target, dealt as u32]);
    }
    fn special(&mut self, _: &mut Machine, attacker: u32, target: u32, dealt: i32) {
        self.log("X", &[attacker, target, dealt as u32]);
    }
    fn wear(&mut self, _: &mut Machine, item: u32, dealt: i32) {
        self.log("W", &[item, dealt as u32]);
    }
}

fn list(s: &str) -> Vec<u32> {
    s.split(',').filter(|x| !x.is_empty()).map(hex).collect()
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let mut cases = 0;
    for line in include_str!("vectors/blow.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let i: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = i[0].parse().unwrap();
        let b = common::bufs(n * 6, &SIZES, i[19]);
        common::place(&mut m, &ADDRS, &b);
        for (k, &(a, s)) in GLOBALS.iter().enumerate() {
            let v = hex(i[6 + k]);
            m.mem[a as usize..a as usize + s].copy_from_slice(&v.to_le_bytes()[..s]);
        }
        m.w32(SEED, hex(i[1]));
        let (dq, hq) = i[18].split_once('/').unwrap();
        let mut h = Rec { damage: list(dq), effect: list(hq), ..Default::default() };
        let got = blow(&mut m, &mut h, hex(i[4]), hex(i[5]), hex(i[3]), hex(i[2]) as i32);
        assert!(got.is_some(), "{line}");
        let o: Vec<&str> = p[1].split(' ').collect();
        assert_eq!(common::digests(&m, &ADDRS, &SIZES), o[..6].join(" "), "{line}");
        assert_eq!(m.r32(LAST_WEAPON), hex(o[6]), "{line}");
        assert_eq!(m.r32(SEED), o[7].parse::<u32>().unwrap(), "{line}");
        assert_eq!(h.calls.join(" ; "), p.get(2).copied().unwrap_or(""), "{line}");
        cases += 1;
    }
    assert!(cases >= 8000, "{cases}");
}
