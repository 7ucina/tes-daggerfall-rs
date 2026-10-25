//! Repair scheduling 9830F against the original (harness/gen_repair.py).
use daggerfall::inventory::{CLOCK, REPAIR_SHOP, repair_schedule};
mod common;
use common::hex;

const SHOP: u32 = 0x30_0000;
const ITEMS: u32 = 0x30_1000;
const SIZE: usize = 0x100;

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let mut cases = 0;
    for line in common::vectors("repair.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let n: u64 = p[0].parse().unwrap();
        let s: Vec<u32> = p[1].split(' ').map(hex).collect();
        let words: Vec<u32> = if p[2] == "-" { vec![] } else { p[2].split(' ').map(hex).collect() };
        let count = words.len() / 2;
        let items: Vec<u32> = (0..count as u32).map(|k| ITEMS + SIZE as u32 * k).collect();
        m.mem[SHOP as usize..SHOP as usize + SIZE].copy_from_slice(&common::fill(n * 20, SIZE));
        for (k, &a) in items.iter().enumerate() {
            m.mem[a as usize..a as usize + SIZE].copy_from_slice(&common::fill(n * 20 + 1 + k as u64, SIZE));
            m.w16(a + 0x47 + 0x2C, words[2 * k] as u16);
            m.w16(a + 0x47 + 0x2E, words[2 * k + 1] as u16);
            m.w32(a + 0x37, items.get(k + 1).copied().unwrap_or(0));
        }
        m.w32(SHOP + 0x3F, items.first().copied().unwrap_or(0));
        m.w32(REPAIR_SHOP, SHOP);
        m.w32(CLOCK, s[2]);
        repair_schedule(&mut m, s[0] as i32, s[1] as i32);
        let mut bytes = m.mem[SHOP as usize..SHOP as usize + SIZE].to_vec();
        for &a in &items {
            bytes.extend_from_slice(&m.mem[a as usize..a as usize + SIZE]);
        }
        let due: Vec<String> = items.iter().map(|&a| format!("{:x}", m.r32(a + 0x2B))).collect();
        let got = format!("{:08x} {}", common::fnv(&bytes), due.join(" "));
        assert_eq!(got.trim_end(), p[3].trim_end(), "{line}");
        cases += 1;
    }
    assert_eq!(cases, 3000);
}
