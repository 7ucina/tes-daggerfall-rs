//! The quest interpreter 29958 against the original (harness/gen_qcom.py).
use daggerfall::machine::Machine;
use daggerfall::qcom::{QcomHooks, run};
use daggerfall::random::SEED;
mod common;
use common::hex;

const QB: u32 = 0x30_0000;
const BUFS: [(u32, usize); 9] = [
    (0x30_0000, 0x2000),
    (0x31_0000, 0x100),
    (0x32_0000, 0x800),
    (0x33_0000, 0x400),
    (0x34_0000, 0x100),
    (0x35_0000, 0x200),
    (0x36_0000, 0x40),
    (0x36_1000, 0x40),
    (0x36_2000, 0x40),
];
const DGROUP: (usize, usize) = (0x17_0000, 0x4_6000);

/// Replays the original's logged calls: each call must match the next
/// entry, and gets its recorded answer.
struct Replay {
    log: Vec<(u32, Vec<u32>, u32)>,
    at: usize,
}

impl QcomHooks for Replay {
    fn call(&mut self, _: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let (want, wargs, ret) = self.log.get(self.at).unwrap_or_else(|| panic!("extra call {addr:x} {args:x?}"));
        assert_eq!((addr, args), (*want, wargs.as_slice()), "call {} differs", self.at);
        self.at += 1;
        *ret
    }
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let pristine = m.mem[DGROUP.0..DGROUP.0 + DGROUP.1].to_vec();
    let xbyte = m.r8(0x12_B508);
    let mut cases = 0;
    for line in common::vectors("qcom.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        m.mem[DGROUP.0..DGROUP.0 + DGROUP.1].copy_from_slice(&pristine);
        m.w8(0x12_B508, xbyte);
        for op in p[1].split(" ; ") {
            let w: Vec<&str> = op.split(' ').collect();
            let at = hex(w[1]) as usize;
            if w[0] == "f" {
                let n = hex(w[2]) as usize;
                m.mem[at..at + n].copy_from_slice(&common::fill(w[3].parse().unwrap(), n));
            } else {
                let b = unhex(w[2]);
                m.mem[at..at + b.len()].copy_from_slice(&b);
            }
        }
        m.w32(SEED, hex(head[1]));
        let log = if p[3] == "-" {
            Vec::new()
        } else {
            p[3].split(" ; ")
                .map(|e| {
                    let (call, ret) = e.rsplit_once('=').unwrap();
                    let (addr, args) = call.split_once(' ').unwrap();
                    let args = args.split(',').filter(|s| !s.is_empty()).map(hex).collect();
                    (hex(addr), args, hex(ret))
                })
                .collect()
        };
        let mut h = Replay { log, at: 0 };
        let got = run(&mut m, &mut h, QB);
        if p[2] == "fault" {
            assert_eq!(got, None, "case {}", head[0]);
        } else {
            assert_eq!(got, Some(()), "case {}", head[0]);
            assert_eq!(h.at, h.log.len(), "calls missing, case {}", head[0]);
            let mut ds = vec![format!("{:08x}", common::fnv(&m.mem[DGROUP.0..DGROUP.0 + DGROUP.1]))];
            ds.extend(BUFS.iter().map(|&(a, s)| format!("{:08x}", common::fnv(&m.mem[a as usize..a as usize + s]))));
            let want: Vec<&str> = p[4].split(' ').collect();
            assert_eq!(ds.join(" "), want[..10].join(" "), "memory, case {}", head[0]);
            assert_eq!((m.r8(0x12_B508) as u32, m.r32(SEED)), (hex(want[10]), hex(want[11])), "case {}", head[0]);
        }
        cases += 1;
    }
    assert_eq!(cases, 1500);
}
