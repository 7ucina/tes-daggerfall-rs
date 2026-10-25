//! support.c's sweep of the objects about the player (7DC28 and what it
//! leads to) against the original (harness/gen_sweep.py).
use daggerfall::ai::Move;
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
use daggerfall::sweep::{SweepHooks, sweep};
use std::collections::HashMap;
mod common;
use common::{PoolWorld, fill, fnv, hex};

const SCRATCH: (usize, usize) = (0x3A_0000, 0x2000);

#[derive(Default)]
struct Rec {
    calls: Vec<String>,
    answers: HashMap<u32, Vec<u32>>,
}

impl Rec {
    fn log(&mut self, addr: u32, args: &[u32]) {
        let mut s = format!("{addr:x}");
        for a in args {
            s += &format!(" {a:x}");
        }
        self.calls.push(s);
    }
    fn pop(&mut self, addr: u32, default: u32) -> u32 {
        match self.answers.get_mut(&addr) {
            Some(v) if !v.is_empty() => v.remove(0),
            _ => default,
        }
    }
}

impl SweepHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.log(addr, args);
        let v = self.pop(addr, if addr == 0x2_455D { 100_000 } else { 0 });
        if addr == 0x5_C448 && self.pop(0x5_C449, 0) != 0 {
            // the flight met something: the hit queued (gen_sweep's stub)
            let k = m.r32(0x19_5D5C);
            m.w32(0x1A_4FE8 + 8 * k, args[0]);
            m.w32(0x1A_4FEC + 8 * k, args[0]);
            m.w32(0x19_5D5C, k + 1);
        }
        v
    }
    fn collide(&mut self, m: &mut Machine, obj: u32, to: &Move) {
        let mut a = vec![obj, 0];
        a.extend(to.to);
        a.extend(to.turn);
        a.push(to.table);
        a.push(0);
        self.log(0x2_257C, &a);
        let bit = self.pop(0x2_257C, 0) as u16;
        m.w16(0x19_6D64, (m.r16(0x19_6D64) & 0xFFFE) | bit);
        if self.answers.get(&0x2_257D).is_some_and(|v| !v.is_empty()) {
            // the surface and the floor the move reports
            let v = self.pop(0x2_257D, 0);
            m.w8(0x19_6277, v as u8);
            m.w32(0x19_5C74, v);
        }
    }
}

fn queues(s: &str) -> HashMap<u32, Vec<u32>> {
    s.split(' ')
        .filter_map(|kv| kv.split_once('='))
        .map(|(a, v)| (hex(a), v.split(',').filter(|x| !x.is_empty()).map(hex).collect()))
        .collect()
}

#[test]
fn matches_original() {
    let Some(mut pw) = PoolWorld::new() else { return };
    let mut outs: HashMap<&str, u32> = HashMap::new();
    for line in common::vectors("sweep.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let seed = hex(head[1]) as u64;
        pw.restore();
        let world = pw.m.r32(common::WORLD);
        let player = pw.player_sized(0x300);
        let mut made: Vec<u32> = Vec::new();
        let objs: Vec<(i32, u32)> = p[1]
            .split(' ')
            .filter(|t| !t.is_empty())
            .map(|t| {
                let (a, b) = t.split_once(':').unwrap();
                (a.parse().unwrap(), hex(b))
            })
            .collect();
        for &(parent, size) in &objs {
            let at = match parent {
                -1 => world,
                -2 => player,
                p => made[p as usize],
            };
            made.push(pw.child(at, size));
        }
        for (k, (&o, &(_, size))) in made.iter().zip(&objs).enumerate() {
            let b = fill(seed * 64 + k as u64, size as usize);
            pw.m.mem[o as usize + 0x47..o as usize + 0x47 + size as usize].copy_from_slice(&b);
        }
        for t in p[2].split(' ').filter(|t| !t.is_empty()) {
            let f: Vec<&str> = t.split(':').collect();
            let (a, s, v) = (hex(f[0]) as usize, f[1].parse::<usize>().unwrap(), hex(f[2]));
            pw.m.mem[a..a + s].copy_from_slice(&v.to_le_bytes()[..s]);
        }
        let mut h = Rec { answers: queues(p[3]), ..Default::default() };
        pw.m.w32(SEED, seed as u32);
        let got = sweep(&mut pw.m, &mut h);
        *outs.entry(p[4]).or_default() += 1;
        match p[4] {
            "ok" => assert!(got.is_some(), "result: {line}"),
            "exit" => {
                assert!(got.is_none() && pw.m.exit_code == Some(10), "result: {line}");
                continue;
            }
            // a hang ran out the generator's budget anywhere: result only
            "hang" => {
                assert!(got.is_none() && pw.m.exit_code.is_none(), "result: {line}");
                continue;
            }
            // a fault: the calls and state up to it are compared below
            _ => assert!(got.is_none() && pw.m.exit_code.is_none(), "result: {line}"),
        }
        assert_eq!(if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") }, p[5], "calls: {line}");
        let d: Vec<&str> = p[6].split(' ').collect();
        assert_eq!(pw.digests(), d[..3].join(" "), "state: {line}");
        let sc = &pw.m.mem[SCRATCH.0..SCRATCH.0 + SCRATCH.1];
        assert_eq!(format!("{:08x}", fnv(sc)), d[3], "scratch: {line}");
        assert_eq!(pw.m.r32(SEED), hex(d[4]), "seed: {line}");
    }
    assert!(outs.values().sum::<u32>() >= 40, "{outs:?}");
}
