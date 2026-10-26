//! The journey's "Days left" 9D986 against the original
//! (harness/gen_daysleft.py).
use daggerfall::heap::{MC_FILE, MC_LINE};
use daggerfall::machine::MEM_TOP;
mod common;
use common::hex;

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let low = MEM_TOP - 0x3_0000;
    let mut seen = std::collections::BTreeMap::new();
    for line in common::vectors("daysleft.txt").lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        let v: Vec<u32> = f[0].split(' ').map(hex).collect();
        common::fresh_case(&mut m);
        for (i, b) in m.mem[low as usize..MEM_TOP as usize].iter_mut().enumerate() {
            *b = (v[3] as usize + i * 5) as u8;
        }
        m.mem[0x19_03A4..0x19_03C4].fill(0);
        m.w32(0x14_3550, v[1]);
        m.w32(0x1A_A690, v[2]);
        let mut calls = Vec::new();
        let r = common::run(&mut m, |m| {
            daggerfall::travel::days_left(m, v[0], &mut |_, addr, args| {
                let a: Vec<String> = args.iter().map(|x| format!("{x:x}")).collect();
                calls.push(format!("{addr:x} {}", a.join(" ")));
            })
        });
        let res = if r.is_some() { "ok" } else { "fault" };
        let buf: String = m.mem[0x19_03A4..0x19_03C4].iter().map(|b| format!("{b:02x}")).collect();
        let got = format!(
            "{} | {res} | {:08x} | {buf} | {:x} {:x}",
            calls.join(","),
            common::fnv(&m.mem[low as usize..MEM_TOP as usize]),
            m.r32(MC_FILE),
            m.r32(MC_LINE)
        );
        assert_eq!(got, f[1..].join(" | "), "{line}");
        *seen.entry(res).or_insert(0) += 1;
    }
    eprintln!("{seen:?}");
    assert_eq!(seen.len(), 2, "{seen:?}");
}
