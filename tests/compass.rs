//! The compass 5DB95 against the original (harness/gen_compass.py).
use daggerfall::machine::{MEM_TOP, Machine};
mod common;
use common::hex;

const SCR: usize = 0x30_0000;
const BOX: usize = 0x31_0000;
const STRIP: usize = 0x32_0000;

fn poke(m: &mut Machine, list: &str) {
    for p in list.split(',').filter(|p| !p.is_empty()) {
        let v: Vec<u32> = p.split(':').map(hex).collect();
        for i in 0..v[1] {
            if v[0] + i < MEM_TOP {
                m.w8(v[0] + i, (v[2] >> (8 * i)) as u8);
            }
        }
    }
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let (scr, bx, strip) = (common::fill(1, 0x1_0000), common::fill(2, 0x4000), common::fill(3, 0x2000));
    let mut seen = std::collections::BTreeMap::new();
    for line in common::vectors("compass.txt").lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        common::fresh_case(&mut m);
        m.mem[(MEM_TOP - 0x2000) as usize..MEM_TOP as usize].fill(0);
        m.mem[SCR..SCR + scr.len()].copy_from_slice(&scr);
        m.mem[BOX + 0xC..BOX + 0xC + bx.len()].copy_from_slice(&bx);
        m.mem[STRIP..STRIP + strip.len()].copy_from_slice(&strip);
        poke(&mut m, f[1]);
        let eax = hex(f[0]);
        let res = match common::run(&mut m, |m| daggerfall::compass::compass(m, eax)) {
            Some(()) => "ok",
            None => "fault",
        };
        let got = format!(
            "{res} | {:08x} {:08x}",
            common::fnv(&m.mem[SCR..SCR + 0x1_0000]),
            common::fnv(&m.mem[0x17_0000..0x1B_6000])
        );
        assert_eq!(got, f[2..].join(" | "), "{line}");
        *seen.entry(res).or_insert(0) += 1;
    }
    eprintln!("{seen:?}");
    assert!(seen.len() >= 2, "{seen:?}");
}
