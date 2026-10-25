//! damage.c 2D62F, one blow, against the original (harness/gen_blow.py),
//! on a pool-backed session (the coating's poison and deletion run).
use daggerfall::combat::{BlowHooks, LAST_WEAPON, blow};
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
    effect: Vec<u32>,
    dmg: common::DmgAnswers,
}

damage_hooks!(Rec);

impl Rec {
    fn log(&mut self, tag: &str, v: &[u32]) {
        let mut s = tag.to_string();
        for x in v {
            s += &format!(" {x:x}");
        }
        self.calls.push(s);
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
        // 5AAE4, stubbed once in the generator for both its callers
        self.log("effect", &[attacker, target, effect]);
    }
    fn black_out(&mut self, _: &mut Machine, target: u32) {
        self.log("B", &[target]);
    }
}

impl BlowHooks for Rec {
    fn splash(&mut self, _: &mut Machine, target: u32, force: i32, angle: u32, size: i32) {
        self.log("K", &[target, force as u32, angle, size as u32]);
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
    let Some(mut pw) = common::PoolWorld::new() else { return };
    let mut cases = 0;
    for line in common::vectors("blow.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let i: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = i[0].parse().unwrap();
        let b = common::bufs(n * 6, &SIZES, i[19]);
        pw.restore();
        common::place(&mut pw.m, &ADDRS, &b);
        let (answers, coating) = i[18].rsplit_once('/').unwrap();
        let (coated, coat_kind) = coating.split_once('.').unwrap();
        if hex(coated) != 0 {
            // the coating: a pool object under the weapon (0x302000)
            let coat = pw.child(ADDRS[2], 0x40);
            pw.m.w8(coat + 0x47, hex(coat_kind) as u8);
        }
        let m = &mut pw.m;
        for (k, &(a, s)) in GLOBALS.iter().enumerate() {
            let v = hex(i[6 + k]);
            m.mem[a as usize..a as usize + s].copy_from_slice(&v.to_le_bytes()[..s]);
        }
        m.w32(SEED, hex(i[1]));
        m.w8(0x19_628D, 0);
        m.w8(0x19_70C4, 0);
        let (dq, hq) = answers.split_once('/').unwrap();
        let a: Vec<u32> = dq.split('.').map(hex).collect();
        let dmg = common::DmgAnswers { guards: a[0], infected: a[1] };
        let mut h = Rec { effect: list(hq), dmg, ..Default::default() };
        let got = blow(m, &mut h, hex(i[4]), hex(i[5]), hex(i[3]), hex(i[2]) as i32);
        if p[1].starts_with("hang") || p[1].starts_with("fault") {
            assert!(got.is_none(), "{line}");
            assert_eq!(pw.m.exit_code, None, "the port ended the game where the original faulted");
            cases += 1;
            continue;
        }
        assert!(got.is_some(), "{line}");
        let o: Vec<&str> = p[1].split(' ').collect();
        assert_eq!(common::digests(m, &ADDRS, &SIZES), o[..6].join(" "), "{line}");
        assert_eq!(m.r32(LAST_WEAPON), hex(o[6]), "{line}");
        assert_eq!(m.r32(SEED), o[7].parse::<u32>().unwrap(), "{line}");
        assert_eq!(pw.digests(), o[8..11].join(" "), "{line}");
        assert_eq!(h.calls.join(" ; "), p.get(2).copied().unwrap_or(""), "{line}");
        cases += 1;
    }
    assert!(cases >= 6000, "{cases}");
}
