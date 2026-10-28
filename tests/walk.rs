//! Walking against the original (harness/gen_walk.py): the speed and
//! steering 81EF4/CAE00, a step 820AF, up or down 8227A, gravity 80CF9,
//! the lean 80EA4/80F2F, the hooves 82376, climbing's end 824C1.
use std::collections::VecDeque;

use daggerfall::machine::Machine;
use daggerfall::walk::{self, WalkHooks};
mod common;
use common::{hex, PoolWorld};

const CAMERA: u32 = 0x19_5AA4;
const VEHICLE: u32 = 0x19_5A98;

struct Rec {
    answers: VecDeque<u32>,
    log: Vec<String>,
    names: bool,
    /// gen_walk's edge frames (frameb): 234EB moves the object to its target
    through: bool,
    /// gen_walk's steering frames (framec): 81343, 804C8 and 80A72 run the
    /// ports; else they're answered as gen_walk's stubs answer them
    real: bool,
}

impl WalkHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let returns = matches!(
            addr,
            0x2_34EB | 0x6_9AB8 | 0x6_96F9 | 0x5_DA1D | 0x6_57B2 | 0x8_2609 | 0xC_7FD9 | 0x8_24C1 | 0x4_A3EC
        );
        let v = if returns { self.answers.pop_front().unwrap_or(0) } else { 0 };
        let mut parts = vec![format!("{addr:x}")];
        // the pick's buffer isn't among the registers gen_walk's stubs of
        // 13F4B (EAX, EDX) and 74024 (EDX) log
        let logged = match addr {
            0x1_3F4B => &args[..args.len().min(2)],
            0x7_4024 => &args[..args.len().min(1)],
            _ => args,
        };
        parts.extend(logged.iter().map(|a| format!("{a:x}")));
        if returns {
            parts.push(format!("{v:x}"));
        }
        common::log(m, &mut self.log, parts.join(" "));
        // gen_walk's aimed frames: a move answering bit 4 met named objects
        if addr == 0x2_34EB && self.names && v & 0x10 != 0 {
            m.w32(0x19_5CD8, 0x3E_0200);
            m.w32(0x19_5CD4, 0x3E_0220);
        }
        // the pick (13F4B, a stub in gen_walk): its result from the case's
        // planted words at 3E0310
        if addr == 0x1_3F4B {
            let (a, b) = (m.r32(0x3E_0310), m.r32(0x3E_0314));
            let buf = args.get(2).copied().unwrap_or(walk::CLICK_BUF);
            m.w32(buf, a);
            m.w32(buf + 4, b);
        }
        if addr == 0x2_34EB && self.through {
            let (obj, to) = (args[0], args[2]);
            for (off, k) in [(7, 0), (0xB, 4), (0xF, 8)] {
                let v = m.r32(to + k);
                m.w32(obj + off, v);
            }
        }
        v
    }
    /// 81343: the region and its corner from the case's answers, logged
    /// as gen_walk logs its stub.
    fn region(&mut self, m: &mut Machine, x: u32, y: u32) -> (u32, u32, u32) {
        if self.real {
            return walk::region(m, x, y);
        }
        let d = self.answers.pop_front().unwrap_or(0);
        let rx = self.answers.pop_front().unwrap_or(0);
        let ry = self.answers.pop_front().unwrap_or(0);
        common::log(m, &mut self.log, format!("81343 {x:x} {y:x} {d:x} {rx:x} {ry:x}"));
        (d, rx, ry)
    }
    fn cursor(&mut self, m: &mut Machine, dir: u32) {
        if self.real {
            return walk::cursor(m, self, dir);
        }
        common::log(m, &mut self.log, format!("804c8 {dir:x}"));
    }
    fn click(&mut self, m: &mut Machine, kind: u32, buf: u32) {
        if self.real {
            return walk::click(m, self, kind, buf);
        }
        common::log(m, &mut self.log, format!("80a72 {kind:x}"));
    }
}

#[test]
fn matches_original() {
    let Some(mut pw) = PoolWorld::new() else { return };
    let mut cases = 0;
    for line in common::vectors("walk.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let (n, op): (u64, &str) = (head[0].parse().unwrap(), head[1]);
        pw.restore();
        let world = pw.m.r32(common::WORLD);
        pw.player();
        let c = pw.child(world, 0x47);
        let v = pw.child(world, 0x47);
        pw.m.w32(CAMERA, c);
        pw.m.w32(VEHICLE, v);
        let m = &mut pw.m;
        for t in p[2].split(' ').filter(|t| !t.is_empty()) {
            let f: Vec<&str> = t.split(':').collect();
            let (a, k): (u32, usize) = (hex(f[0]), f[1].parse().unwrap());
            m.mem[a as usize..a as usize + k].copy_from_slice(&hex(f[2]).to_le_bytes()[..k]);
        }
        let args: Vec<u32> = if p[3] == "-" { vec![] } else { p[3].split(' ').map(hex).collect() };
        let answers = if p[4] == "-" { VecDeque::new() } else { p[4].split(' ').map(hex).collect() };
        let mut h = Rec { answers, log: vec![], names: op == "framea" || op == "frameb", through: op == "frameb", real: op == "framec" };
        let got: Option<u32> = match op {
            "step" => common::run(m, |m| Some(walk::step(m, &mut h, args[0]))),
            "rise" => common::run(m, |m| Some(walk::rise(m, &mut h, args[0]))),
            "gravity" => common::run(m, |m| {
                walk::gravity(m, &mut h, args[0], args[1]);
                Some(0)
            }),
            "lean" => common::run(m, |m| {
                walk::lean(m, args[0]);
                Some(0)
            }),
            "level" => common::run(m, |m| {
                walk::level(m);
                Some(0)
            }),
            "ride" => common::run(m, |m| {
                walk::ride_sound(m, &mut h, args[0]);
                Some(0)
            }),
            "steer" => common::run(m, |m| walk::steer(m, &mut h, args[0]).map(|()| 0)),
            "speed" => common::run(m, |m| walk::speed(m, &mut h, args[1], args[2], args[3]).map(|()| 0)),
            "climbend" => common::run(m, |m| Some(walk::climb_end(m, &mut h))),
            "regions" => common::run(m, |m| {
                walk::set_regions(m);
                Some(0)
            }),
            "frame" | "framea" | "frameb" | "framec" => common::run(m, |m| walk::frame(m, &mut h).map(|()| 0)),
            o => panic!("{o}"),
        };
        let (res, rcalls) = p[5].split_once(' ').unwrap();
        let calls = if h.log.is_empty() { "-".to_string() } else { h.log.join(" ; ") };
        assert_eq!(calls, rcalls, "{n} {op}: calls");
        match res {
            "fault" | "hang" => {
                assert!(got.is_none() && pw.m.exit_code.is_none(), "{n} {op}: the original gives {res}")
            }
            "exit" => assert!(got.is_none() && pw.m.exit_code == Some(10), "{n} {op}: exit"),
            _ => {
                assert!(got.is_some(), "{n} {op}: the port stops");
                // only the steps (820AF, 8227A) and 824C1 return a value
                if op == "step" || op == "rise" || op == "climbend" {
                    assert_eq!(format!("{:x}", got.unwrap()), res, "{n} {op}: result");
                }
            }
        }
        if res != "hang" && (res != "fault" || pw.m.latched()) {
            assert_eq!(pw.digests(), p[6], "{n} {op}: digests");
            assert_eq!(format!("{:x}", pw.m.r32(0xC_5400)), p[7], "{n} {op}: XnGine's lean");
            if op == "framec" {
                assert_eq!(format!("{:x}", pw.m.r32(0x12_AC04)), p[8], "{n} {op}: the cursor");
            }
        }
        cases += 1;
    }
    assert!(cases >= 5800, "{cases} cases");
}
