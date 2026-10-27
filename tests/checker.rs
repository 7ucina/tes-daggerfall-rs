//! The debug checker 6A319 (jmem.rs) against the original
//! (harness/gen_checker.py: object trees and block lists aimed at each
//! check, the fatal box ending the game or not).
use daggerfall::jmem::{self, JmemHooks};
use daggerfall::machine::{MEM_TOP, Machine};
mod common;
use common::hex;

const BUF: u32 = 0x30_0000;
const SIZE: u32 = 0x8000;
const WORDS: [u32; 5] = [0x18_DBFC, 0x1A_9B14, 0x1A_9B18, 0x18_8A9B, 0x18_8A9F];

struct Hooks {
    answer: u32,
    /// The fatal box ends the game (the switch cleared, unless [1962AA]).
    stop: bool,
    calls: Vec<String>,
}

impl JmemHooks for Hooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let s = match addr {
            0xA_29BA => format!("heap {:x}", args[0]),
            0xC_E8D5 => format!("xn {:x}", args[0]),
            _ => panic!("unexpected call {addr:x}"),
        };
        common::log(m, &mut self.calls, s);
        if addr == 0xA_29BA { self.answer } else { 0 }
    }
    fn fatal(&mut self, m: &mut Machine, msg: u32) -> bool {
        common::log(m, &mut self.calls, format!("fatal {msg:x}"));
        self.stop && m.fatal_box(|_| {})
    }
}

fn digest(m: &Machine) -> u32 {
    let mut b = m.mem[BUF as usize..(BUF + SIZE) as usize].to_vec();
    b.extend_from_slice(&m.mem[(MEM_TOP - 0x200) as usize..MEM_TOP as usize]);
    for w in WORDS {
        b.extend_from_slice(&m.r32(w).to_le_bytes());
    }
    common::fnv(&b)
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let mut seen = std::collections::BTreeMap::new();
    for line in common::vectors("checker.txt").lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        common::fresh_case(&mut m);
        m.exit_code = None;
        m.mem[BUF as usize..(BUF + SIZE) as usize].fill(0);
        m.mem[(MEM_TOP - 0x200) as usize..MEM_TOP as usize].fill(0);
        for p in f[1].split(',').filter(|p| !p.is_empty()) {
            let v: Vec<u32> = p.split(':').map(hex).collect();
            for i in 0..v[1] {
                if v[0] + i < MEM_TOP {
                    m.w8(v[0] + i, (v[2] >> (8 * i)) as u8);
                }
            }
        }
        let op: Vec<u32> = f[0].split(' ').map(hex).collect();
        let mut h = Hooks { answer: op[1], stop: op[2] != 0, calls: Vec::new() };
        let r = common::run(&mut m, |m| jmem::check(m, &mut h, op[0]));
        let res = if m.exit_code.is_some() {
            "exit"
        } else if r.is_some() {
            "ok"
        } else {
            "fault"
        };
        let c = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(";") };
        let got = format!("{c} | {res} | {:08x}", digest(&m));
        assert_eq!(got, f[2..].join(" | "), "{line}");
        *seen.entry(res).or_insert(0) += 1;
    }
    eprintln!("{seen:?}");
    assert!(seen.len() >= 3, "{seen:?}");
}
