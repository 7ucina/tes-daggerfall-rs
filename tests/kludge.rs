//! kludge.c's live routines against the original (harness/gen_kludge.py):
//! the new game's kit 4579D, the race's spells 45FFB, the spell check
//! 45EB1 and the debug pick list's dispatch CAE1C with its handlers; the
//! result, the calls by address (the stubs' planned answers), DGROUP and
//! the work areas compared, faults included.
use daggerfall::kludge::{self, KludgeHooks};
use daggerfall::machine::Machine;
mod common;
use common::{fill, fnv, hex};

const ITEMS: u32 = 0x30_2000;
const TABLE: u32 = 0x31_0000;
const TOP: u32 = 0x1FF_F000;

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
}

/// The stubs answer from the case's queue (those that return a value).
struct Rec(Vec<String>, Vec<u32>);

impl KludgeHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let mut s = format!("{addr:x}");
        for a in args {
            s += &format!(" {a:x}");
        }
        let r = if matches!(addr, 0x4_5A1D | 0x8_E6C5 | 0x8_DCE3 | 0x8_EB88) {
            let v = if self.1.is_empty() { 0 } else { self.1.remove(0) };
            s += &format!(" {v:x}");
            v
        } else {
            0
        };
        common::log(m, &mut self.0, s);
        r
    }
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let base = m.mem[0x17_0000..0x1B_0000].to_vec();
    let mut cases = 0;
    for line in common::vectors("kludge.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let seed = hex(head[2]) as u64;
        m.mem[0x17_0000..0x1B_0000].copy_from_slice(&base);
        for (a, k, s) in [(ITEMS, 0x4000, 1), (TABLE, 0x4000, 2), (TOP, 0x1000, 3)] {
            put(&mut m, a, &fill(seed ^ s, k));
        }
        for wr in p[2].split(' ').filter(|s| !s.is_empty() && *s != "-") {
            let f: Vec<&str> = wr.split(':').collect();
            let (wa, size, v) = (hex(f[0]), f[1].parse::<u32>().unwrap(), hex(f[2]));
            for k in 0..size {
                m.w8(wa + k, (v >> (8 * k)) as u8);
            }
        }
        let args: Vec<u32> = p[1].split(' ').filter(|s| !s.is_empty()).map(hex).collect();
        let arg = args[0];
        let mut h = Rec(Vec::new(), args[1..].to_vec());
        let got = common::run(&mut m, |m| {
            let v = match head[0] {
                "kit" => {
                    kludge::start_kit(m, &mut h)?;
                    None
                }
                "spells" => {
                    kludge::race_spells(m, &mut h, arg)?;
                    None
                }
                "has" => Some(kludge::has_spell(m, arg)),
                "key" => {
                    kludge::dispatch(m, &mut h, arg);
                    None
                }
                op => panic!("op {op}"),
            };
            Some(v)
        });
        let res = match got {
            None => "fault".to_string(),
            Some(None) => "ok".to_string(),
            Some(Some(v)) => format!("{v:x}"),
        };
        assert_eq!(res, p[3], "result: {}", p[0]);
        let calls = if h.0.is_empty() { "-".to_string() } else { h.0.join(" ; ") };
        assert_eq!(calls, p[4], "calls: {}", p[0]);
        let dig = [
            fnv(&m.mem[0x17_0000..0x1B_0000]),
            fnv(&m.mem[ITEMS as usize..ITEMS as usize + 0x4000]),
            fnv(&m.mem[TABLE as usize..TABLE as usize + 0x4000]),
            fnv(&m.mem[TOP as usize..TOP as usize + 0x1000]),
        ];
        let want: Vec<&str> = p[5].split(' ').collect();
        for (i, (g, w)) in dig.iter().zip(want.iter()).enumerate() {
            assert_eq!(&format!("{g:08x}"), w, "digest {i}: {}", p[0]);
        }
        cases += 1;
    }
    assert_eq!(cases, 1200);
}
