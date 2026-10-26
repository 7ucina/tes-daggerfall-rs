//! The save's thumbnail 7EE38 against the original (harness/gen_thumb.py).
use daggerfall::machine::MEM_TOP;
mod common;
use common::hex;

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let low = MEM_TOP - 0x4_0000;
    let mut seen = std::collections::BTreeMap::new();
    for line in common::vectors("thumb.txt").lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        let v: Vec<u32> = f[0].split(' ').map(hex).collect();
        common::fresh_case(&mut m);
        for (i, b) in m.mem[low as usize..MEM_TOP as usize].iter_mut().enumerate() {
            *b = (v[2] as usize + i * 7) as u8;
        }
        m.w32(0x14_3550, v[0]);
        m.w32(0x14_7954, v[1]);
        let r = common::run(&mut m, daggerfall::options::thumbnail);
        let res = if r.is_some() { "ok" } else { "fault" };
        let got = format!("{res} | {:08x}", common::fnv(&m.mem[low as usize..MEM_TOP as usize]));
        assert_eq!(got, f[1..].join(" | "), "{line}");
        *seen.entry(res).or_insert(0) += 1;
    }
    eprintln!("{seen:?}");
    assert_eq!(seen.len(), 2, "{seen:?}");
}
