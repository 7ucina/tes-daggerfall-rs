//! tavern.c and objcode.c's markers against the original
//! (harness/gen_tavern.py).
use daggerfall::building::BuildingHooks;
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
use daggerfall::{objcode, tavern};
use std::collections::HashMap;
mod common;
use common::{hex, PoolWorld};

const BUFS: [(u32, usize); 8] = [
    (0x30_0000, 0x40),
    (0x30_1000, 0x100),
    (0x30_1800, 0x100),
    (0x30_2000, 0x1000),
    (0x30_4000, 0x400),
    (0x30_5000, 0x40),
    (0x30_5800, 0x100),
    (0x30_6000, 0x5C * 6),
];

struct Rec {
    calls: Vec<String>,
    queues: HashMap<u32, Vec<u32>>,
    yes: u8,
}

impl BuildingHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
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
        // the keyboard interrupt letting the key go (gen_tavern's hooks)
        if addr == tavern::KEY_LEAVE {
            m.w8(0x14_2309, 0);
        }
        if addr == tavern::KEY_ROOM {
            m.w8(0x14_2324, 0);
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
            "c" => {
                pw.child(a, hex(f[2]));
            }
            "f" => {
                let n = hex(f[2]) as usize;
                pw.m.mem[a as usize..a as usize + n].copy_from_slice(&common::fill(hex(f[3]) as u64, n));
            }
            "a" => {
                let p = daggerfall::heap::alloc(&mut pw.m, hex(f[2]), 0x17_0569, 1);
                pw.m.w32(a, p);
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
    for line in common::vectors("tavern.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let (n, op): (u64, &str) = (head[0].parse().unwrap(), head[1]);
        pw.restore();
        pw.player_sized(0x300);
        for (k, &(a, size)) in BUFS.iter().enumerate() {
            pw.m.mem[a as usize..a as usize + size].copy_from_slice(&common::fill(n * 16 + k as u64, size));
        }
        over(&mut pw, p[1]);
        let ans: Vec<&str> = p[2].split(' ').collect();
        let mut h = Rec { calls: vec![], queues: HashMap::new(), yes: hex(ans[0]) as u8 };
        for kv in &ans[1..] {
            let (a, v) = kv.split_once('=').unwrap();
            h.queues.insert(hex(a), v.split(',').map(hex).collect());
        }
        pw.m.w32(SEED, hex(head[2]));
        let args: Vec<u32> = if p[3] == "-" { vec![] } else { p[3].split(' ').map(hex).collect() };
        let m = &mut pw.m;
        let unit = |r: Option<()>| r.map(|()| 0);
        let got: Option<u32> = match op {
            "open" => m.guard(|m| tavern::open(m, &mut h, args[0])).flatten(),
            "frame" => unit(tavern::frame(m, &mut h)),
            "close" => m.guard(|m| tavern::close(m, &mut h)).flatten().map(|()| 0),
            "room" => m.guard(|m| tavern::room_button(m, &mut h)).flatten().map(|()| 0),
            "rent" => m.guard(|m| tavern::rent(m, &mut h)).map(|()| 0),
            "pay" => m.guard(|m| tavern::pay(m, &mut h)).map(|()| 0),
            "food" => m.guard(|m| tavern::food(m, &mut h)).map(|()| 0),
            "buy" => m.guard(|m| tavern::buy(m, &mut h, args[0])).map(|()| 0),
            "talk" => m.guard(|m| tavern::talk(m, &mut h)).flatten().map(|()| 0),
            "rented" => m.guard(|m| tavern::rented(m)),
            "left" => m.guard(|m| tavern::days_left(m)),
            "extend" => m.guard(|m| tavern::extend(m, args[0])).map(|()| 0),
            "book" => m.guard(|m| tavern::book(m, args[0])).map(|()| 0),
            "use" => m.guard(tavern::use_room).map(|()| 0),
            "first" => m.guard(|m| objcode::first(m, args[0], args[1])),
            "nth" => m.guard(|m| objcode::nth(m, args[0], args[1], args[2])),
            "random" => m.guard(|m| objcode::random(m, args[0], args[1])),
            "grid" => m.guard(|m| objcode::grid_at(m, args[0], args[1])),
            o => panic!("{o}"),
        };
        let res = p[4];
        let ok = res != "fault" && res != "hang";
        *seen.entry(format!("{op} {}", if ok { "ok" } else { res })).or_insert(0) += 1;
        if !ok {
            assert!(got.is_none(), "{n} {op}: the original gives {res}, the port {got:?}");
            assert_eq!(pw.m.exit_code, None, "the port ended the game where the original faulted");
            // a hang ran out the generator's budget anywhere: result only; a
            // fault's calls and state up to it are compared below
            if res == "hang" {
                cases += 1;
                continue;
            }
        } else {
            assert!(got.is_some(), "{n} {op}: the port faults, the original gives {res}");
        }
        if ok && matches!(op, "open" | "rented" | "left" | "first" | "nth" | "random" | "grid") {
            assert_eq!(format!("{:x}", got.unwrap()), res, "{n} {op}: result");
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
    assert!(cases >= 300, "{cases} cases");
}
