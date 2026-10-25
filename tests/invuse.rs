//! The inventory actions 94FA8, 949AA, 954DD, 7F185 and 45A1D against the
//! original (harness/gen_invuse.py).
use daggerfall::inventory::{EquipHooks, InvHooks};
use daggerfall::invuse::*;
use daggerfall::itemgen::ItemHooks;
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
mod common;
use common::hex;

const SCRATCH: u32 = 0x60_0000;
const MAPREC: u32 = 0x62_3000;
const BUFS: [(u32, usize); 6] = [
    (SCRATCH + 0xD6D8, 0x200),
    (SCRATCH + 0xF618, 0x100),
    (0x62_0000, 0x80),
    (0x62_1000, 0x20),
    (0x62_2000, 0x100),
    (MAPREC, 0x40),
];

struct Rec {
    log: Vec<String>,
    spawned: u32,
}

fn args(a: &[u32]) -> String {
    a.iter().map(|v| format!(" {v:x}")).collect()
}

impl InvHooks for Rec {
    fn break_item(&mut self, m: &mut Machine, item: u32) -> Option<()> {
        common::log(m, &mut self.log, format!("96f95 {item:x}"));
        Some(())
    }
    fn message(&mut self, m: &mut Machine, id: u32, flag: u32) {
        common::log(m, &mut self.log, format!("3f09f {id:x} {flag:x}"));
    }
    fn quest_call(&mut self, m: &mut Machine, addr: u32, a: &[u32]) -> u32 {
        common::log(m, &mut self.log, format!("{addr:x}{}", args(a)));
        0
    }
    fn remove_effect(&mut self, m: &mut Machine, effect: u32) {
        common::log(m, &mut self.log, format!("8a4e4 {effect:x}"));
    }
    fn start_spell(&mut self, m: &mut Machine, obj: u32) {
        common::log(m, &mut self.log, format!("5afd5 {obj:x}"));
    }
}

impl EquipHooks for Rec {
    fn sound(&mut self, m: &mut Machine, id: u32, at: u32, volume: u32) {
        common::log(m, &mut self.log, format!("69938 {id:x} {at:x} {volume:x}"));
    }
}

impl ItemHooks for Rec {
    fn magic_item(&mut self, m: &mut Machine, item: u32, arg: u32) {
        common::log(m, &mut self.log, format!("60430 {item:x} {arg:x}"));
    }
    fn artifact(&mut self, m: &mut Machine, item: u32, arg: u32) {
        common::log(m, &mut self.log, format!("6077f {item:x} {arg:x}"));
    }
    fn book(&mut self, m: &mut Machine, item: u32, kind: u32) {
        common::log(m, &mut self.log, format!("5f75b {item:x} {kind:x}"));
    }
}

impl ActionHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, a: &[u32]) -> u32 {
        match addr {
            0x12_B136 => {
                m.w8(INPUT, 0);
                common::log(m, &mut self.log, "12b136".to_string());
            }
            0x8_80F8 => {
                m.w32(a[0] + 0xC, MAPREC);
                common::log(m, &mut self.log, "880f8 F".to_string());
            }
            0x8_6397 => {
                let f = if a[0] == MAP_SCRATCH { "F".to_string() } else { format!("{:x}", a[0]) };
                common::log(m, &mut self.log, format!("86397 {f}"));
            }
            0x6_3495 => {
                common::log(m, &mut self.log, format!("63495{} {:x}", args(a), self.spawned));
                return self.spawned;
            }
            _ => common::log(m, &mut self.log, format!("{addr:x}{}", args(a))),
        }
        0
    }
}

#[test]
fn matches_original() {
    let Some(mut pw) = common::PoolWorld::new() else { return };
    let mut seen = std::collections::BTreeMap::<String, u32>::new();
    let low = pw.m.mem[..0x1_0000].to_vec();
    for line in common::vectors("invuse.txt").lines() {
        pw.restore();
        pw.m.mem[..0x1_0000].copy_from_slice(&low);
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let (op, n) = (head[0], head[1]);
        let a: Vec<u32> = if head[3] == "-" { vec![] } else { head[3..].iter().map(|s| hex(s)).collect() };
        pw.m.w32(SEED, hex(head[2]));
        let mut h = Rec { log: vec![], spawned: 0 };
        // the world: the player, the wagon, a pile, a bag the player carries
        let player = pw.player();
        let world = pw.m.r32(common::WORLD);
        let wagon = pw.child(world, 0x10);
        let pile = pw.child(world, 0x10);
        let bag = pw.child(player, 0x10);
        pw.m.w32(WAGON, wagon);
        let n64: u64 = n.parse().unwrap();
        for (k, (b, s)) in BUFS.into_iter().enumerate() {
            pw.m.mem[b as usize..b as usize + s].copy_from_slice(&common::fill(n64 * 8 + k as u64, s));
        }
        let mut objs = vec![];
        for t in p[1].split(' ') {
            if t == "+e" {
                // a held spell's effect under the player
                pw.child(player, 0x59);
            } else if let Some(it) = t.strip_prefix('+') {
                let f: Vec<&str> = it.split('/').collect();
                let parent = match f[0] {
                    "p" => pile,
                    "w" => wagon,
                    "b" => bag,
                    c if c.starts_with('c') => pw.m.r32(common::CONTAINERS + 4 * c[1..].parse::<u32>().unwrap()),
                    i => objs[i[1..].parse::<usize>().unwrap()],
                };
                objs.push(pw.item(&mut h, parent, hex(f[1]), hex(f[2])));
            } else if let Some(v) = t.strip_prefix("s=") {
                h.spawned = hex(v);
            } else {
                let (addr, rest) = t.split_once('=').unwrap();
                let (size, v) = rest.split_once(':').unwrap();
                let (addr, size, v) = (hex(addr) as usize, size.parse::<usize>().unwrap(), hex(v));
                pw.m.mem[addr..addr + size].copy_from_slice(&v.to_le_bytes()[..size]);
            }
        }
        h.log.clear();
        let m = &mut pw.m;
        let res: Option<u32> = common::run(m, |m| match op {
            "use" => use_item(m, &mut h).map(|_| u32::MAX),
            "take" => take(m, &mut h, a[0]),
            "info" => describe(m, &mut h, a[0], a[1]).map(|_| u32::MAX),
            "gold" => m.guard(|m| add_gold(m, &mut h, a[0])).flatten().map(|_| u32::MAX),
            "make" if a[3] != 0 => m.guard(|m| make_equipped(m, &mut h, a[0], a[1], a[2])).flatten(),
            "make" => m.guard(|m| make_carried(m, &mut h, a[0], a[1], a[2])).flatten(),
            _ => panic!("{op}"),
        });
        *seen.entry(op.to_string()).or_default() += 1;
        if p[2] == "hang" {
            // out of budget anywhere: result only
            assert_eq!(res, None, "case {n}: {}", p[0]);
            assert_eq!(m.exit_code, None, "case {n}: {}", p[0]);
            continue;
        }
        let r: Vec<&str> = p[2].splitn(2, ' ').collect();
        if r[0] == "fault" {
            // compared like an ok line up to the faulting access
            assert_eq!(res, None, "case {n}: {}", p[0]);
            assert!(m.latched(), "a None that isn't a latched fault, case {n}: {}", p[0]);
            assert_eq!(m.exit_code, None, "the port ended the game where the original faulted");
        } else {
            let res = res.unwrap_or_else(|| panic!("case {n}: port gave None, original {}", p[2]));
            if res != u32::MAX {
                assert_eq!(res, hex(r[0]), "result, case {n}: {}", p[0]);
            }
        }
        let calls = if h.log.is_empty() { "-".to_string() } else { h.log.join(" ; ") };
        assert_eq!(calls, r[1], "calls, case {n}: {}", p[0]);
        if m.r32(0x19_0EAC) == MAP_SCRATCH {
            m.w32(0x19_0EAC, 0);
        }
        let mut ds: Vec<String> = BUFS
            .iter()
            .map(|&(b, s)| format!("{:08x}", common::fnv(&m.mem[b as usize..b as usize + s])))
            .collect();
        ds.push(format!("{:x}", m.r32(SEED)));
        ds.push(pw.digests());
        assert_eq!(ds.join(" "), p[3], "state, case {n}: {}", p[0]);
    }
    assert!(seen.values().sum::<u32>() >= 3000, "{seen:?}");
}
