//! An arrow a frame in flight, 73B3E (src/attack.rs `arrow_flight`),
//! against the original's (harness/gen_arrowfly.py): on the scene session
//! (Engine::scene), the case's arrow, creature (an arrows stack now and
//! then), thing and camera; 219B8 answered with the case's flags and
//! [195C48], the blow's unported callees logged and answered 0. Compared:
//! EAX, the calls, and every byte of memory the call changed.
mod common;

use daggerfall::engine::Engine;
use daggerfall::frame::{ByCall, FrameHooks};
use daggerfall::machine::Machine;

const BUF: u32 = 0x1F0_0000;
const ARROW: u32 = BUF;
const CREATURE: u32 = BUF + 0x400;
const THING: u32 = BUF + 0xC00;
const SKIP: (usize, usize) = (0x3D_0000, 0x40_0000);
const PAGE: usize = 0x1000;

struct Hooks {
    calls: Vec<String>,
    flags: u32,
    hit: u32,
}

impl FrameHooks for Hooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        match addr {
            0xC_2043 => daggerfall::xnvec::step(m, a(0), a(1), a(2)).unwrap_or(0),
            0x2_19B8 => {
                let s: Vec<String> = args[1..].iter().map(|v| format!("{v:x}")).collect();
                common::log(m, &mut self.calls, format!("219b8 {:x} {}", a(0), s.join(" ")));
                m.w32(0x19_5C48, self.hit);
                self.flags
            }
            _ => {
                // the register arguments gen_arrowfly logs
                let n = match addr {
                    0x4_0AFD => 0,
                    0x6_9938 => 3,
                    0x6_4589 => 2,
                    _ => 1,
                };
                let mut s = format!("{addr:x}");
                for i in 0..n {
                    s += &format!(" {:x}", a(i));
                }
                common::log(m, &mut self.calls, s);
                0
            }
        }
    }
    fn call2(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> (u32, u32) {
        (self.call(m, addr, args), 0)
    }
    fn call_out(&mut self, m: &mut Machine, addr: u32, args: &[u32], _out: &mut [u32]) -> u32 {
        self.call(m, addr, args)
    }
    fn stale(&mut self, _m: &mut Machine, _addr: u32) -> u32 {
        0
    }
}

fn diff(before: &[u8], after: &[u8]) -> String {
    let mut out = Vec::new();
    let mut n = 0;
    for p in (0..before.len()).step_by(PAGE) {
        if (SKIP.0..SKIP.1).contains(&p) || before[p..p + PAGE] == after[p..p + PAGE] {
            continue;
        }
        for i in p..p + PAGE {
            if before[i] != after[i] {
                out.extend_from_slice(&(i as u32).to_le_bytes());
                out.push(after[i]);
                n += 1;
            }
        }
    }
    format!("diff {n:x} {:08x}", common::fnv(&out))
}

#[test]
fn arrows_fly_as_the_original() {
    let Some(img) = common::image() else { return };
    let mut e = Engine::scene(&img).expect("scene");
    let base = e.m.mem.clone();
    let (mut bad, mut n) = (Vec::new(), 0);
    for line in common::vectors("arrowfly.txt").lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        let (case, seed) = f[0].trim_start_matches("case ").split_once(' ').unwrap();
        let seed = u64::from_str_radix(seed, 16).unwrap();
        let g: Vec<u32> = f[1].split(' ').map(common::hex).collect();
        let m = &mut e.m;
        m.mem.copy_from_slice(&base);
        m.mem[BUF as usize..BUF as usize + 0x1000].fill(0);
        for t in f[2].trim_start_matches("set ").split_whitespace() {
            if let Some(t) = t.strip_prefix('f') {
                let (a, len) = t.split_once(':').unwrap();
                let (a, len) = (common::hex(a) as usize, common::hex(len) as usize);
                m.mem[a..a + len].copy_from_slice(&common::fill(seed, len));
                continue;
            }
            let v: Vec<u32> = t.split(':').map(common::hex).collect();
            match v[1] {
                1 => m.w8(v[0], v[2] as u8),
                2 => m.w16(v[0], v[2] as u16),
                _ => m.w32(v[0], v[2]),
            }
        }
        let player = m.r32(0x19_5AA0);
        let hit = [CREATURE, THING, player, 0][g[7] as usize];
        let mut h = Hooks { calls: Vec::new(), flags: g[6], hit };
        let pre = m.mem.clone();
        let r = m.guard(|m| daggerfall::attack::arrow_flight(m, &mut ByCall::new(&mut h), ARROW)).flatten();
        let out = match r {
            Some(v) if !m.latched() => format!("ok {v:x}"),
            _ => "fault -".to_string(),
        };
        let got = format!("{out} | {} | calls {}", diff(&pre, &m.mem), h.calls.join(";"));
        let want = f[3..].join(" | ");
        if got != want {
            bad.push(format!("case {case}: want {want}\n          got  {got}"));
        }
        n += 1;
    }
    assert!(bad.is_empty(), "{} of {n} differ:\n{}", bad.len(), bad.join("\n"));
    assert!(n > 0);
}
