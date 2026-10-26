//! The info screen 4F3F6 against the original (harness/gen_infoscreen.py).
use daggerfall::charsheet::{info_screen, INFO_PIC};
mod common;
use common::hex;

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let mut freed = 0;
    for line in common::vectors("infoscreen.txt").lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        let v: Vec<u32> = f[0].split(' ').map(hex).collect();
        common::fresh_case(&mut m);
        m.w8(0x19_40D8, v[0] as u8);
        m.w32(INFO_PIC, v[1]);
        let mut calls = Vec::new();
        info_screen(&mut m, &mut |_, addr, args| {
            let mut s = format!("{addr:x}");
            for a in args {
                s += &format!(" {a:x}");
            }
            let r = if addr == 0x6_CB53 { v[2] } else { 0 };
            if addr == 0x6_CB53 {
                s += &format!(" {r:x}");
            }
            calls.push(s);
            r
        });
        freed += calls.iter().any(|c| c.starts_with("a0024")) as u32;
        let got = format!("{} | {:x} {:x}", calls.join(","), m.r8(0x19_40D8), m.r32(INFO_PIC));
        assert_eq!(got, f[1..].join(" | "), "{line}");
    }
    assert!(freed > 50, "{freed}");
}
