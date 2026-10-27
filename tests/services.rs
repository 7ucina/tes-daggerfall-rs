//! What the services had left, against the original
//! (harness/gen_services.py): each case on a pool-backed world restored
//! first, its objects made and its writes made in the generator's order;
//! the result, the calls by address, DGROUP, the arena, the screen copy,
//! the work area and the keys compared, faults included.
use std::collections::VecDeque;

use daggerfall::machine::Machine;
use daggerfall::services::{self, ServiceHooks, SPIN_ESCAPE};
mod common;
use common::{fnv, hex, PoolWorld};

const FRAMES: u32 = 8;
const WORK: usize = 0x3A_0000;
const SCR: usize = 0x3C_0000;
const TOP: u32 = 0x200_0000;

#[derive(Default)]
struct Rec {
    calls: Vec<String>,
    mouse: VecDeque<[u32; 5]>,
    answers: VecDeque<u32>,
    done: VecDeque<u32>,
    digits: Vec<u8>,
    frames: u32,
}

impl Rec {
    fn log(&mut self, tag: &str, v: &[u32]) {
        let mut s = tag.to_string();
        for x in v {
            s += &format!(" {x:x}");
        }
        self.calls.push(s);
    }

    fn mouse(&mut self, m: &mut Machine) {
        let st = self.mouse.pop_front().unwrap_or([0; 5]);
        m.w8(0x12_AC00, st[0] as u8);
        m.w16(0x12_AC04, st[1] as u16);
        m.w16(0x12_AC06, st[2] as u16);
        m.w8(0x19_6279, st[3] as u8);
        m.w8(0x14_2309, st[4] as u8);
    }
}

impl ServiceHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, a: &[u32]) -> u32 {
        let arg = |i: usize| a.get(i).copied().unwrap_or(0);
        match addr {
            0x7_DDC9 => self.log("Q", &[arg(0)]),
            0x12_B136 => {
                self.log("K", &[]);
                let st = self.mouse.pop_front().unwrap_or([0; 5]);
                m.w8(0x12_AC00, st[0] as u8);
                m.w16(0x12_AC04, st[1] as u16);
                m.w16(0x12_AC06, st[2] as u16);
            }
            0x6_BA50 => self.log("A", &[]),
            0x3_F358 => self.log("T", &[]),
            0x8_059B => self.log("D", &[]),
            0xC_DD81 => {
                self.log("V", &[arg(0)]);
                let v = self.answers.pop_front().unwrap_or(0);
                m.w8(0x19_6271, v as u8);
                self.frames += 1;
                if self.frames >= FRAMES {
                    m.bound_stop();
                }
            }
            0x8_C566 => self.log("I", &[arg(0), arg(1)]),
            0x8_C5C9 => {
                let d = self.done.pop_front().unwrap_or(0);
                if d != 0 {
                    let b = self.digits.clone();
                    for (i, c) in b.iter().chain([0u8].iter()).enumerate() {
                        m.w8(0x19_1020 + i as u32, *c);
                    }
                }
                self.log("Y", &[d]);
                return d;
            }
            0x14_4F68 => self.log("P", &[arg(0), arg(1), arg(2), arg(3), arg(4)]),
            0x7_CA85 => self.log("C", &[arg(0), arg(1), arg(2), arg(3), arg(4)]),
            0x7_CA1F => {
                let t = arg(0);
                let mut s = String::new();
                if t < TOP - 0x10 {
                    for i in 0..0x10 {
                        let c = m.r8(t + i);
                        if c == 0 {
                            break;
                        }
                        s += &format!("{c:02x}");
                    }
                }
                if s.is_empty() {
                    s = "-".into();
                }
                self.calls.push(format!("R {:x} {:x} {:x} {s} {:x}", arg(1), arg(2), arg(3), arg(4)));
            }
            0x4_25F2 => {
                self.log("N", &[]);
                self.mouse(m);
            }
            0x8_1425 => self.log("W", &[]),
            0x6_9938 => self.log("S", &[arg(0), arg(1), arg(2)]),
            0x3_EC2A => self.log("B", &[arg(0), arg(1)]),
            SPIN_ESCAPE => {
                if m.r8(0x14_2309) != 0 {
                    self.log(&format!("spin {SPIN_ESCAPE:x}"), &[]);
                    m.w8(0x14_2309, 0);
                }
            }
            _ => panic!("unexpected call {addr:x}"),
        }
        0
    }
}

fn list(s: &str) -> VecDeque<u32> {
    if s.is_empty() || s == "-" {
        return VecDeque::new();
    }
    s.split(',').map(hex).collect()
}

#[test]
fn matches_original() {
    let Some(mut pw) = PoolWorld::new() else { return };
    let mut seen = std::collections::BTreeMap::new();
    let mut cases = 0;
    for line in common::vectors("services.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let op = head[2];
        let args: Vec<u32> = head[3..].iter().filter(|s| **s != "-").map(|s| hex(s)).collect();
        pw.restore();
        pw.m.mem[SCR..SCR + 0xFA00].fill(0);
        pw.m.mem[WORK..WORK + 0x1_0000].fill(0);
        pw.player();
        for wr in p[1].split(' ').filter(|s| !s.is_empty()) {
            let f: Vec<&str> = wr.split(':').collect();
            if f[0] == "c" {
                let c = pw.child(hex(f[1]), hex(f[2]));
                assert_eq!(c, hex(f[3]), "child: {line:.200}");
            } else {
                let (a, size, v) = (hex(f[0]), hex(f[1]), hex(f[2]));
                for i in 0..size {
                    pw.m.w8(a + i, (v >> (8 * i)) as u8);
                }
            }
        }
        let mut h = Rec::default();
        for part in p[2].split(' ') {
            let (k, v) = part.split_once(':').unwrap();
            match k {
                "answers" => h.answers = list(v),
                "done" => h.done = list(v),
                "digits" if v != "-" => {
                    h.digits = (0..v.len() / 2).map(|i| u8::from_str_radix(&v[2 * i..2 * i + 2], 16).unwrap()).collect()
                }
                "mouse" if v != "-" => {
                    h.mouse = v
                        .split(',')
                        .map(|t| {
                            let q: Vec<u32> = t.split('.').map(hex).collect();
                            [q[0], q[1], q[2], q[3], q[4]]
                        })
                        .collect()
                }
                _ => {}
            }
        }
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        let m = &mut pw.m;
        let r: Option<Option<u32>> = m.guard(|m| match op {
            "keydue" => Some(services::room_key_due(m, a(0))),
            "stash" => services::stash_room_key(m, a(0)).map(|_| 0),
            "taken" => services::offer_taken_back(m, &mut h).map(|_| 0),
            "weigh" => Some(services::weigh_offer(m, a(0))),
            "step" => {
                services::haggle_step(m);
                Some(0)
            }
            "yesno" => services::yes_no(m, &mut h, a(0)),
            "amount" => services::amount(m, &mut h),
            "menu" => services::hall_menu(m, &mut h, a(0), a(1), a(2)),
            "join6c" => services::join_6c(m).map(|_| 0),
            "join2a" => services::join_2a(m).map(|_| 0),
            "cell" => Some(services::cell(m, a(0), a(1))),
            "rect" => {
                services::rect_to_screen(m, a(0), a(1));
                Some(0)
            }
            "reflex" => {
                services::reflex_numbers(m, &mut h);
                Some(0)
            }
            "nothing" => {
                services::nothing();
                Some(0)
            }
            _ => panic!("op {op}"),
        });
        let keep = matches!(op, "keydue" | "weigh" | "yesno" | "amount" | "menu" | "cell");
        let res = match r.flatten() {
            _ if m.bounded() => "bound".to_string(),
            Some(v) if keep => format!("ok {v:x}"),
            Some(_) => "ok".to_string(),
            None if m.exit_code == Some(10) => {
                h.calls.push("X".into());
                "exit".to_string()
            }
            None => "fault".to_string(),
        };
        *seen.entry(format!("{op} {}", res.split(' ').next().unwrap())).or_insert(0) += 1;
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(res, p[3], "result: {line:.300}");
        assert_eq!(calls, p[4], "calls: {line:.600}");
        let dig = format!(
            "{} {:08x} {:08x} {:08x}",
            pw.digests(),
            fnv(&pw.m.mem[SCR..SCR + 0xFA00]),
            fnv(&pw.m.mem[WORK..WORK + 0x1_0000]),
            fnv(&pw.m.mem[0x14_2300..0x14_2400])
        );
        assert_eq!(dig, p[5], "digests: {line:.300}");
        cases += 1;
    }
    eprintln!("{seen:?}");
    assert_eq!(cases, 1700);
}
