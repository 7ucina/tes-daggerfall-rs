//! Collisions (colstuff.c), the terrain's height (14B45B), the normaliser
//! (14BDDD) and moving an object (8DEB4/8DFA1) against the original
//! (harness/gen_collide.py).
use daggerfall::collide::{self, CollideHooks};
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
use std::collections::HashMap;
mod common;
use common::{PoolWorld, fill, fnv, hex};

const SCRATCH: (usize, usize) = (0x3A_0000, 0x2_0000);
const MV: u32 = 0x3A_0100;
const VEC: u32 = 0x3A_0180;
const MAP: usize = 0x3B_0000;
const XN: [(usize, usize); 3] = [(0xC_2300, 0x900), (0x14_A100, 0x40), (0x14_BB00, 0x40)];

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

impl CollideHooks for Rec {
    fn segment(&mut self, m: &mut Machine, model: u32, a: u32, b: u32, mode: u32) -> u32 {
        common::log(m, &mut self.calls, format!("14a300 {model:x} {a:x} {b:x} {mode:x}"));
        self.pop(0x14_A300)
    }
    fn sphere(&mut self, m: &mut Machine, model: u32, p: u32, mode: u32) -> u32 {
        common::log(m, &mut self.calls, format!("14aa92 {model:x} {p:x} {mode:x}"));
        self.pop(0x14_AA92)
    }
    fn body(&mut self, m: &mut Machine, at: u32, a: u32, b: u32, size: u32) -> u32 {
        common::log(m, &mut self.calls, format!("14b1c7 {at:x} {a:x} {b:x} {size:x}"));
        self.pop(0x14_B1C7)
    }
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            0x9_9922 => {
                common::log(m, &mut self.calls, format!("99922 {:x} {:x}", args[0], args[1]));
                self.pop(0x9_9922)
            }
            0x5_0069 => {
                common::log(m, &mut self.calls, format!("X {:x}", args[0]));
                0
            }
            a => panic!("unexpected call {a:x}"),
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
    let mut outs: HashMap<String, u32> = HashMap::new();
    pw.restore();
    let scratch0 = pw.m.mem[SCRATCH.0..SCRATCH.0 + SCRATCH.1].to_vec();
    for line in common::vectors("collide.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let (op, seed) = (head[1], hex(head[2]) as u64);
        let args: Vec<u32> = head[3..].iter().filter(|a| **a != "-").map(|a| hex(a)).collect();
        pw.restore();
        pw.m.mem[SCRATCH.0..SCRATCH.0 + SCRATCH.1].copy_from_slice(&scratch0);
        pw.m.mem[MAP..MAP + 0x10000].copy_from_slice(&fill(seed * 64 + 63, 0x10000));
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
        let m = &mut pw.m;
        let got = match op {
            "height" => common::run(m, |m| Some(collide::height(m, args[0], args[1]))),
            "unit" => common::run(m, |m| {
                collide::normalize(m, VEC);
                Some(m.r32(VEC))
            }),
            "place" => common::run(m, |m| {
                collide::place(m, args[0], args[1], args[2], args[3], args[4], args[5], args[6]);
                Some(0)
            }),
            "shift" => common::run(m, |m| {
                collide::shift(m, args[0], args[1], args[2], args[3], args[4], args[5], args[6]);
                Some(0)
            }),
            "near" => common::run(m, |m| {
                collide::nearest(m);
                Some(0)
            }),
            "spot" => common::run(m, |m| Some(collide::creature_at(m, args[0], MV, args[1] as i32) as u32)),
            "missile" => common::run(m, |m| collide::missile(m, &mut h, args[0], MV, args[1])),
            "walk" => common::run(m, |m| collide::walk_move(m, &mut h, args[0], MV)),
            "creature" => common::run(m, |m| collide::creature_move(m, &mut h, args[0], MV)),
            "under" => common::run(m, |m| collide::under(m, &mut h, args[0])),
            "sight" => common::run(m, |m| collide::sight(m, &mut h, args[0], args[1])),
            "floor" => common::run(m, |m| collide::floor_under(m, &mut h, args[0])),
            _ => panic!("{op}"),
        };
        let (out, res) = p[4].split_once(' ').unwrap();
        *outs.entry(format!("{op} {out}")).or_default() += 1;
        match out {
            "ok" => assert_eq!(got, Some(hex(res)), "result: {line}"),
            "exit" => {
                assert!(got.is_none() && pw.m.exit_code == Some(10), "result: {line}");
            }
            "hang" => {
                assert!(got.is_none() && pw.m.exit_code.is_none(), "result: {line}");
                continue;
            }
            _ => {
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
        for (i, &(a, l)) in XN.iter().enumerate() {
            assert_eq!(format!("{:08x}", fnv(&pw.m.mem[a..a + l])), d[4 + i], "xngine {i}: {line}");
        }
    }
    assert!(outs.values().sum::<u32>() >= 40, "{outs:?}");
}
