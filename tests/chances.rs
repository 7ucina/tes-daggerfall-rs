//! The area's chance sounds 78235 against the original
//! (harness/gen_chances.py).
use daggerfall::ambient::{self, AmbientHooks};
use daggerfall::machine::{MEM_TOP, Machine};
mod common;
use common::hex;

struct Asked(Vec<String>);

impl AmbientHooks for Asked {
    fn call(&mut self, _m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let a: Vec<String> = args.iter().map(|v| format!("{v:x}")).collect();
        match addr {
            0x6_9938 | 0x6_99D8 => self.0.push(format!("{addr:x} {}", a.join(" "))),
            _ => panic!("{addr:x}"),
        }
        0
    }
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let mut seen = std::collections::BTreeMap::new();
    for line in common::vectors("chances.txt").lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        common::fresh_case(&mut m);
        m.mem[0x30_0000..0x30_0500].fill(0);
        for p in f[0].split(',') {
            let v: Vec<u32> = p.split(':').map(hex).collect();
            for i in 0..v[1] {
                if v[0] + i < MEM_TOP {
                    m.w8(v[0] + i, (v[2] >> (8 * i)) as u8);
                }
            }
        }
        let mut h = Asked(Vec::new());
        let r = common::run(&mut m, |m| {
            ambient::chances(m, &mut h);
            (!m.faulted()).then_some(())
        });
        let res = if r.is_some() { "ok" } else { "fault" };
        let calls = if h.0.is_empty() { "-".to_string() } else { h.0.join(";") };
        let got = format!("{calls} | {res} | {:08x}", m.r32(0x18_89F0));
        assert_eq!(got, f[1..].join(" | "), "{line}");
        *seen.entry((res, h.0.len().min(2))).or_insert(0) += 1;
    }
    eprintln!("{seen:?}");
    assert!(seen.len() >= 4, "{seen:?}");
}
