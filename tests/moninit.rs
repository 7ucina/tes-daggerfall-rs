//! moninit.c's picture reload 78C79 / 78B8A against the original
//! (harness/gen_moninit.py).
use daggerfall::heap::{MC_FILE, MC_LINE};
use daggerfall::machine::{MEM_TOP, Machine};
use daggerfall::moninit::{self, PicturesHooks, PICTURES};
mod common;
use common::hex;

struct Log<'a> {
    calls: &'a mut Vec<String>,
    answers: Vec<u32>,
}

impl PicturesHooks for Log<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let mut s = format!("{addr:x}");
        for a in args {
            s += &format!(" {a:x}");
        }
        let r = match addr {
            0x1_2FCE | 0x1_3260 => {
                let v = if self.answers.is_empty() { 0 } else { self.answers.remove(0) };
                s += &format!(" {v:x}");
                v
            }
            _ => 0,
        };
        common::log(m, self.calls, s);
        r
    }
}

fn xs(mut x: u32) -> u32 {
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    x
}

/// gen_moninit's fills: the pictures table and the object (its first
/// byte the kind; +2C9h..+2CDh zeroed when seed & 30h is 0).
fn fill(m: &mut Machine, seed: u32, obj: u32, kind: u8) -> usize {
    let mut x = seed | 1;
    for i in 0..0x80u32 {
        x = xs(x);
        let v = [0, 0, 0x9797_9797, xs(x ^ 0x1234)][(x & 3) as usize];
        m.w32(PICTURES + 4 * i, v);
    }
    let n = (MEM_TOP.saturating_sub(obj)).min(0x300) as usize;
    let mut x = (seed ^ 0x5A5A) | 1;
    for i in 0..n {
        x = xs(x);
        m.mem[obj as usize + i] = x as u8;
    }
    if n > 0 {
        m.mem[obj as usize] = kind;
    }
    if seed & 0x30 == 0 {
        for i in 0x47 + 0x27A + 8..0x47 + 0x27A + 12 {
            if i < n {
                m.mem[obj as usize + i] = 0;
            }
        }
    }
    n
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let mut seen = std::collections::BTreeMap::new();
    for line in common::vectors("moninit.txt").lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = f[0].split(' ').collect();
        let (obj, answers) = (hex(head[2]), vec![hex(head[3]), hex(head[4])]);
        common::fresh_case(&mut m);
        m.mem[0x19_03A4..0x19_03B4].fill(0);
        m.mem[MC_FILE as usize..MC_FILE as usize + 8].fill(0);
        let v: Vec<u32> = head[5..].iter().map(|t| hex(t)).collect();
        m.w32(0x19_5AC4, v[0]);
        m.w32(0x19_59A8, v[1]);
        m.w32(0x19_5AC8, v[2]);
        let n = fill(&mut m, hex(head[1]), obj, v[3] as u8);
        let mut calls = Vec::new();
        let mut h = Log { calls: &mut calls, answers };
        let r = common::run(&mut m, |m| {
            if head[0] == "all" {
                moninit::reload(m, &mut h);
                Some(())
            } else {
                moninit::reload_one(m, &mut h, obj)
            }
        });
        let res = if r.is_some() { "ok" } else { "fault" };
        let buf: String = m.mem[0x19_03A4..0x19_03B4].iter().map(|b| format!("{b:02x}")).collect();
        let got = format!(
            "{} | {res} | {:08x} | {:08x} | {buf} | {:x} {:x}",
            calls.join(","),
            common::fnv(&m.mem[PICTURES as usize..PICTURES as usize + 0x200]),
            common::fnv(&m.mem[obj as usize..obj as usize + n]),
            m.r32(MC_FILE),
            m.r32(MC_LINE)
        );
        assert_eq!(got, f[1..].join(" | "), "{line}");
        *seen.entry(format!("{} {res}", head[0])).or_insert(0) += 1;
    }
    eprintln!("{seen:?}");
    assert_eq!(seen.len(), 3, "{seen:?}");
}
