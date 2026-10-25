//! disease.c's werebeast and vampire schedule against the original
//! (harness/gen_moon.py): 67027, 67550, 6770E, 67A1D.
use daggerfall::disease::{ScheduleHooks, add_condition, cure_quests, moon, shapechange};
use daggerfall::machine::Machine;
mod common;
use common::hex;

const BUFS: [(u32, usize); 5] = [
    (0x30_0000, 0x100),
    (0x30_1000, 0x400),
    (0x30_2000, 0x300),
    (0x30_3000, 0x300),
    (0x30_4000, 0x10),
];
const IMAGE: (usize, usize) = (0x1_0000, 0x1B_4000 - 0x1_0000);
const ARENA: usize = 0x100_0000;

struct Replay {
    log: Vec<(u32, Vec<u32>, u32)>,
    at: usize,
}

impl Replay {
    fn call(&mut self, addr: u32, args: &[u32]) -> u32 {
        let (want, wargs, ret) = self.log.get(self.at).unwrap_or_else(|| panic!("extra call {addr:x} {args:x?}"));
        assert_eq!((addr, args), (*want, wargs.as_slice()), "call {} differs", self.at);
        self.at += 1;
        *ret
    }
}

impl ScheduleHooks for Replay {
    fn message(&mut self, _: &mut Machine, text: u32) {
        self.call(0x7_CBA1, &[text]);
    }
    fn notice(&mut self, _: &mut Machine, text: u32, flag: u32) {
        self.call(0x3_EC2A, &[text, flag]);
    }
    fn paper_doll(&mut self, _: &mut Machine) {
        self.call(0x5_8E15, &[0, 0]);
    }
    fn hands(&mut self, _: &mut Machine) {
        self.call(0x7_28D2, &[]);
    }
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let image = m.mem[IMAGE.0..IMAGE.0 + IMAGE.1].to_vec();
    let top = m.dpmi_top;
    let arena = m.mem[ARENA..top as usize].to_vec();
    // low memory (dos.Snapshot restores it) and the digested mark buffer,
    // which no case fills: back to the session's bytes each case
    let low = m.mem[..0x1_0000].to_vec();
    let mark = m.mem[BUFS[4].0 as usize..BUFS[4].0 as usize + BUFS[4].1].to_vec();
    let mut cases = 0;
    let mut faults = 0;
    for line in common::vectors("moon.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        m.mem[IMAGE.0..IMAGE.0 + IMAGE.1].copy_from_slice(&image);
        m.mem[ARENA..top as usize].copy_from_slice(&arena);
        m.dpmi_top = top;
        m.mem[..0x1_0000].copy_from_slice(&low);
        m.mem[BUFS[4].0 as usize..BUFS[4].0 as usize + BUFS[4].1].copy_from_slice(&mark);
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
        let log = if p[4] == "-" {
            Vec::new()
        } else {
            p[4].split(" ; ")
                .map(|e| {
                    let (call, ret) = e.rsplit_once('=').unwrap();
                    let (addr, args) = call.split_once(' ').unwrap();
                    let args = args.split(',').filter(|s| !s.is_empty()).map(hex).collect();
                    (hex(addr), args, hex(ret))
                })
                .collect()
        };
        let mut h = Replay { log, at: 0 };
        let op: Vec<&str> = p[2].split(' ').collect();
        let got = match op[0] {
            "shape" => shapechange(&mut m, &mut h, hex(op[1])),
            "moon" => moon(&mut m, &mut h),
            "cure" => cure_quests(&mut m, &mut h, hex(op[1])),
            _ => {
                let mut dist = |_: &mut Machine, a: u32, b: u32, c: u32, d: u32| h.call(0xC_7FD9, &[a, b, c, d]) as i32;
                m.guard(|m| add_condition(m, hex(op[1]), &mut dist))
            }
        };
        if p[3] == "fault" {
            assert_eq!(got, None, "case {}", p[0]);
            assert_eq!(m.exit_code, None, "the port ended the game where the original faulted");
            faults += 1;
        } else {
            assert!(got.is_some(), "fault, case {}", p[0]);
        }
        // the calls and memory - up to the fault on a fault line
        {
            assert_eq!(h.at, h.log.len(), "calls missing, case {}", p[0]);
            let mut ds = vec![format!("{:08x}", common::fnv(&m.mem[IMAGE.0..IMAGE.0 + IMAGE.1]))];
            ds.extend(BUFS.iter().map(|&(a, s)| format!("{:08x}", common::fnv(&m.mem[a as usize..a as usize + s]))));
            ds.push(format!("{:08x}", common::fnv(&m.mem[ARENA..m.dpmi_top as usize])));
            assert_eq!(ds.join(" "), p[5], "memory, case {}", p[0]);
        }
        cases += 1;
    }
    assert_eq!(cases, 2000);
    assert!(faults > 20);
}
