//! click.c's building flows against the original (harness/gen_building.py).
use daggerfall::building::*;
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
use std::collections::HashMap;
mod common;
use common::{hex, PoolWorld};

const BUFS: [(u32, usize); 12] = [
    (0x30_0000, 0x100),
    (0x30_1000, 0x600),
    (0x30_2000, 0x100),
    (0x30_3000, 0x100),
    (0x30_4000, 0x80),
    (0x30_5000, 0x100),
    (0x30_6000, 0x10),
    (0x30_6800, 0x100),
    (0x30_7000, 0x5C * 12),
    (0x30_9000, 0x200),
    (0x30_A000, 0x1400),
    (0x30_C000, 0x40),
];

struct Rec {
    calls: Vec<String>,
    queues: HashMap<u32, Vec<u32>>,
    yes: u8,
    /// The held spell's XnGine callees (gen_building's missilestubs).
    mis: common::MissileAnswers,
}

impl BuildingHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if matches!(addr, 0x2_3EC2 | 0x2_19B8 | 0x13_5DE4 | 0xC_2000 | 0xC_2043) {
            return self.mis.call(m, addr, args, &mut self.calls).unwrap_or(0);
        }
        let mut s = format!("{addr:x}");
        for a in args {
            s.push_str(&format!(" {a:x}"));
        }
        if !m.stopped() {
            self.calls.push(s); // none past the fault (Machine::stopped)
        }
        if addr == 0x12_B136 {
            m.w8(0x12_AC00, 0);
        }
        if addr == 0x3_F09F && args[1] == 5 {
            m.w8(0x19_6271, self.yes);
        }
        match self.queues.get_mut(&addr) {
            Some(q) if !q.is_empty() => q.remove(0),
            _ => 0,
        }
    }
}

fn over(pw: &mut PoolWorld, ops: &str) {
    for t in ops.split(' ').filter(|t| !t.is_empty()) {
        let f: Vec<&str> = t.split(':').collect();
        let a = hex(f[0]);
        match f[1] {
            "z" => pw.m.mem[a as usize..(a + hex(f[2])) as usize].fill(0),
            "c" => {
                pw.child(a, hex(f[2]));
            }
            "s" => {
                let b: Vec<u8> = (0..f[2].len()).step_by(2).map(|i| u8::from_str_radix(&f[2][i..i + 2], 16).unwrap()).collect();
                pw.m.mem[a as usize..a as usize + b.len()].copy_from_slice(&b);
            }
            w => {
                let n: usize = w.parse().unwrap();
                pw.m.mem[a as usize..a as usize + n].copy_from_slice(&hex(f[2]).to_le_bytes()[..n]);
            }
        }
    }
}

#[test]
fn matches_original() {
    let Some(mut pw) = PoolWorld::new() else { return };
    let mut cases = 0;
    let mut seen: HashMap<String, u32> = HashMap::new();
    for line in common::vectors("building.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let (n, op): (u64, &str) = (head[0].parse().unwrap(), head[1]);
        pw.restore();
        pw.player();
        for (k, &(a, size)) in BUFS.iter().enumerate() {
            pw.m.mem[a as usize..a as usize + size].copy_from_slice(&common::fill(n * 16 + k as u64, size));
        }
        over(&mut pw, p[1]);
        let ans: Vec<&str> = p[2].split(' ').collect();
        let mut h = Rec { calls: vec![], queues: HashMap::new(), yes: hex(ans[0]) as u8, mis: Default::default() };
        for kv in &ans[1..] {
            let (a, v) = kv.split_once('=').unwrap();
            h.queues.insert(hex(a), v.split(',').map(hex).collect());
        }
        // aim 7's held spell: what 23EC2 and 219B8 answer, what met
        h.mis.way = h.queues.remove(&0x2_3EC2).unwrap_or_default();
        h.mis.col = h.queues.remove(&0x2_19B8).unwrap_or_default();
        h.mis.met = 0x1234;
        pw.m.w32(SEED, hex(head[2]));
        let args: Vec<u32> = if p[3] == "-" { vec![] } else { p[3].split(' ').map(hex).collect() };
        let m = &mut pw.m;
        let got: Option<u32> = match op {
            "shop" => enter_shop(m, &mut h, args[0], args[1], args[2]).map(|()| args[0]),
            "house" => enter_house(m, &mut h, args[0], args[1], args[2]).map(|()| args[0]),
            "enter" => {
                daggerfall::click::enter_building(m, &mut h, args[0], args[1], args[2]).map(|()| args[0])
            }
            "restock" => m.guard(|m| restock(m, args[0], args[1], args[2])).flatten(),
            "putback" => m.guard(put_back).map(|()| 0),
            "visited" => Some(visited(m, args[0])),
            "title" => m.guard(|m| book_title(m, args[0], args[1])).flatten().map(|()| 0),
            "book" => m.guard(|m| book_picked(m, &mut h, args[0])).map(|()| 0),
            "talk" => talk(m, &mut h, args[0]).map(|()| 0),
            "person" => person(m, &mut h, args[0]).map(|()| 0),
            "first" => Some(first_quest(m, &mut h, args[0])),
            "screen" => Some(match args[0] {
                0x7_58F0 => repair_screen(m, &mut h, args[1]),
                0x7_67A6 => menu_screen(m, &mut h, args[1]),
                _ => daedra_screen(m, &mut h, args[1]),
            }),
            "door" => door(m, &mut h, args[0]),
            "activate" => activate(m, &mut h, args[0], args[1]).map(|()| 0),
            o => panic!("{o}"),
        };
        let res = p[4];
        let ok = res != "fault";
        *seen.entry(format!("{op} {res}")).or_insert(0) += 1;
        if !ok {
            assert!(got.is_none(), "{n} {op}: the original faults, the port gives {got:?}");
            assert_eq!(pw.m.exit_code, None, "{n} {op}: the port ended the game where the original faulted");
            // the calls and state up to the fault are compared below
        } else if res == "exit" {
            // the fatal box ended the game (a dungeon's load on a world
            // with no MAPS.BSA open, the pool's bad pointer): its message
            // logged, nothing after; the state where it stopped is
            // compared below
            assert!(got.is_none(), "{n} {op}: the original exits, the port gives {got:?}");
            assert_eq!(pw.m.exit_code, Some(10), "{n} {op}: exit code");
            pw.m.exit_code = None;
            // a box raised where no hooks reach is the last call
            if let Some(msg) = pw.m.unhooked_fatal.take() {
                h.calls.push(format!("50069 {msg:x}"));
            }
        } else {
            assert!(got.is_some(), "{n} {op}: the port faults, the original gives {res}");
            // the routines' results (a void routine's EAX is whatever it left)
            if matches!(op, "restock" | "visited" | "first" | "screen" | "door") {
                assert_eq!(format!("{:x}", got.unwrap()), res, "{n} {op}: result");
            }
        }
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, p[5], "{n} {op}: calls");
        let mut ds: Vec<String> =
            BUFS.iter().map(|&(a, s)| format!("{:08x}", common::fnv(&pw.m.mem[a as usize..a as usize + s]))).collect();
        ds.push(pw.digests());
        ds.push(format!("{:x}", pw.m.r32(SEED)));
        assert_eq!(ds.join(" "), p[6], "{n} {op}: digests");
        cases += 1;
    }
    eprintln!("{seen:?}");
    assert!(cases >= 2000, "{cases} cases");
}
