//! Who sees the player (41347), what is under a screen point (13F4B) and
//! knock-back (2F72F) against the original (harness/gen_seen.py).
use daggerfall::damage::knock_back;
use daggerfall::guards::seen;
use daggerfall::machine::Machine;
use daggerfall::pick::{PickHooks, pick};
use daggerfall::random::SEED;
use std::collections::HashMap;
mod common;
use common::{PoolWorld, fill, fnv, hex};

const SCRATCH: (usize, usize) = (0x3A_0000, 0x2000);
const OUT: u32 = 0x3A_0E00;
const REC: u32 = 0x3A_0F00;

#[derive(Default)]
struct Rec {
    calls: Vec<String>,
    answers: HashMap<u32, Vec<u32>>,
}

impl Rec {
    fn pop(&mut self, addr: u32) -> u32 {
        match self.answers.get_mut(&addr) {
            Some(v) if !v.is_empty() => v.remove(0),
            _ => 0,
        }
    }
}

impl PickHooks for Rec {
    fn screen_pick(&mut self, m: &mut Machine, x: u32, y: u32) -> u32 {
        common::log(m, &mut self.calls, format!("12a608 {x:x} {y:x}"));
        REC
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
    let mut outs: HashMap<String, u32> = HashMap::new();
    // the scratch lies outside the pool world's restore: the session's own
    // bytes before each case (gen_seen does the same)
    pw.restore();
    let scratch0 = pw.m.mem[SCRATCH.0..SCRATCH.0 + SCRATCH.1].to_vec();
    for line in common::vectors("seen.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let (op, seed) = (head[1], hex(head[2]) as u64);
        let args: Vec<u32> = head[3..].iter().filter(|a| **a != "-").map(|a| hex(a)).collect();
        pw.restore();
        pw.m.mem[SCRATCH.0..SCRATCH.0 + SCRATCH.1].copy_from_slice(&scratch0);
        let world = pw.m.r32(common::WORLD);
        pw.player_sized(0x300);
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
            let at = if parent == -1 { world } else { made[parent as usize] };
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
        let got = match op {
            "seen" => {
                let mut calls = Vec::new();
                let answers = &mut h.answers;
                let r = common::run(&mut pw.m, |m| {
                    seen(m, &mut |m, a, b| {
                        common::log(m, &mut calls, format!("23c72 {a:x} {b:x}"));
                        match answers.get_mut(&0x2_3C72) {
                            Some(v) if !v.is_empty() => v.remove(0),
                            _ => 0,
                        }
                    })
                });
                h.calls = calls;
                r
            }
            "pick" => common::run(&mut pw.m, |m| pick(m, &mut h, args[0], args[1], OUT)),
            _ => common::run(&mut pw.m, |m| {
                knock_back(m, args[0], args[1] as i32, args[2], args[3] as i32);
                Some(0)
            }),
        };
        let _ = h.pop(0);
        let (out, res) = p[4].split_once(' ').unwrap();
        *outs.entry(format!("{op} {out}")).or_default() += 1;
        match out {
            "ok" => assert_eq!(got, Some(hex(res)), "result: {line}"),
            "exit" => {
                assert!(got.is_none() && pw.m.exit_code == Some(10), "result: {line}");
                continue;
            }
            "hang" => {
                // out of budget anywhere: result only
                assert!(got.is_none() && pw.m.exit_code.is_none(), "result: {line}");
                continue;
            }
            _ => {
                // a fault line is compared like an ok one: the port must
                // reach the original's faulting access with the same
                // writes and calls
                assert_eq!(out, "fault", "{line}");
                assert!(got.is_none() && pw.m.exit_code.is_none(), "result: {line}");
                assert!(pw.m.latched(), "a None that isn't a latched fault: {line}");
            }
        }
        assert_eq!(if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") }, p[5], "calls: {line}");
        let d: Vec<&str> = p[6].split(' ').collect();
        assert_eq!(pw.digests(), d[..3].join(" "), "state: {line}");
        let sc = &pw.m.mem[SCRATCH.0..SCRATCH.0 + SCRATCH.1];
        assert_eq!(format!("{:08x}", fnv(sc)), d[3], "scratch: {line}");
    }
    assert!(outs.values().sum::<u32>() >= 40, "{outs:?}");
}
