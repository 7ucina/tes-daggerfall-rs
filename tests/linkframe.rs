//! links.c's per-frame motion against the original (harness/gen_linkframe.py).
use daggerfall::linkframe::{self, LinkHooks};
use daggerfall::machine::Machine;
mod common;
use common::{PoolWorld, hex};
use std::collections::HashMap;

const LINKS: u32 = 0x19_9D78;
const ACTIVE: u32 = 0x1A_3978;
const SCRATCH: u32 = 0x1C2_0000;
const SCRATCH_SIZE: usize = 0x4_0000;
const LINE: u32 = SCRATCH + 0x400;

struct Rec {
    calls: Vec<String>,
    queues: HashMap<String, Vec<u32>>,
}

impl Rec {
    fn next(&mut self, q: &str, default: u32) -> u32 {
        let v = self.queues.get_mut(q).unwrap();
        if v.is_empty() { default } else { v.remove(0) }
    }
}

impl LinkHooks for Rec {
    fn call(&mut self, _m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let ret = match addr {
            0x7_CBA1 => Some(LINE),
            0x8_C5C9 => Some(self.next("8c5c9", 1)),
            0x9_9922 => Some(self.next("99922", 0)),
            _ => None,
        };
        let mut parts = vec![format!("{addr:x}")];
        parts.extend(args.iter().map(|a| format!("{a:x}")));
        if addr == 0x8_9035 {
            // the effect's block, logged as gen_linkframe's stub does
            let o = args[0];
            let (m, b) = (_m.r16(o + 0x47 + 0x50), (_m.r8(o + 0x48), _m.r8(o + 0x4D)));
            parts.extend([format!("{m:x}"), format!("{:x}", b.0), format!("{:x}", b.1)]);
        }
        if let Some(v) = ret {
            parts.push(format!("{v:x}"));
        }
        self.calls.push(parts.join(" "));
        ret.unwrap_or(0)
    }
}

#[test]
fn matches_original() {
    let Some(mut pw) = PoolWorld::new() else { return };
    let mut cases = 0;
    for line in common::vectors("linkframe.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let (n, op): (u64, &str) = (head[0].parse().unwrap(), head[1]);
        pw.restore();
        let world = pw.m.r32(common::WORLD);
        pw.player();
        for z in p[1].split(' ') {
            pw.child(world, hex(z));
        }
        let mount = pw.child(world, 0x40);
        pw.child(mount, 0x40);
        let m = &mut pw.m;
        m.mem[LINKS as usize..LINKS as usize + 0x40 * 0x27].copy_from_slice(&common::fill(n, 0x40 * 0x27));
        m.mem[ACTIVE as usize..ACTIVE as usize + 0x100].copy_from_slice(&common::fill(n + 1_000_000, 0x100));
        m.mem[SCRATCH as usize..SCRATCH as usize + SCRATCH_SIZE]
            .copy_from_slice(&common::fill(n + 2_000_000, SCRATCH_SIZE));
        for t in p[2].split(' ').filter(|t| !t.is_empty()) {
            let f: Vec<&str> = t.split(':').collect();
            let (a, k): (u32, usize) = (hex(f[0]), f[1].parse().unwrap());
            m.mem[a as usize..a as usize + k].copy_from_slice(&hex(f[2]).to_le_bytes()[..k]);
        }
        let args: Vec<u32> = if p[3] == "-" { vec![] } else { p[3].split(' ').map(hex).collect() };
        let mut queues = HashMap::new();
        for q in p[4].split(' ') {
            let (k, v) = q.split_once(':').unwrap();
            queues.insert(k.to_string(), if v == "-" { vec![] } else { v.split(',').map(hex).collect() });
        }
        let mut h = Rec { calls: vec![], queues };
        let got: Option<u32> = match op {
            "frame" => linkframe::frame(m, &mut h).map(|()| 0),
            "step" => linkframe::step(m, &mut h, args[0]),
            "show" => m.guard(|m| linkframe::show(m, &mut h, args[0])).flatten().map(|()| 0),
            "answer" => m.guard(|m| linkframe::answer(m, &mut h, args[0], args[1])).flatten(),
            "spell" => m.guard(|m| linkframe::spell_of(m, args[0])).flatten(),
            "effect" => m.guard(|m| linkframe::effect(m, &mut h, args[0], args[1])).flatten().map(|()| 0),
            o => panic!("{o}"),
        };
        let (res, rcalls) = p[5].split_once(' ').unwrap();
        match res {
            "fault" | "hang" => {
                assert!(got.is_none() && pw.m.exit_code.is_none(), "{n} {op}: the original gives {res}, the port {got:?}")
            }
            "exit" => {
                assert!(got.is_none() && pw.m.exit_code == Some(10), "{n} {op}: exit");
                pw.m.exit_code = None;
                if let Some(msg) = pw.m.unhooked_fatal.take() {
                    h.calls.push(format!("50069 {msg:x}"));
                }
            }
            _ => {
                assert!(got.is_some() && pw.m.exit_code.is_none(), "{n} {op}: the port stops, the original gives {res}");
                assert_eq!(format!("{:x}", got.unwrap()), res, "{n} {op}: result");
            }
        }
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        if res != "fault" && res != "hang" {
            assert_eq!(calls, rcalls, "{n} {op}: calls");
            let scratch = common::fnv(&pw.m.mem[SCRATCH as usize..SCRATCH as usize + SCRATCH_SIZE]);
            let low = common::fnv(&pw.m.mem[..0x1000]);
            assert_eq!(format!("{} {scratch:08x} {low:08x}", pw.digests()), p[6], "{n} {op}: digests");
        }
        cases += 1;
    }
    assert!(cases >= 1000, "{cases} cases");
}
