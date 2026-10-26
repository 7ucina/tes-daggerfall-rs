//! XnGine's hurt sieve CD53C against the original
//! (harness/gen_overlay.py).
use daggerfall::machine::MEM_TOP;
mod common;
use common::hex;

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let low = (MEM_TOP - 0x3_0000) as usize;
    let mut seen = std::collections::BTreeMap::new();
    for line in common::vectors("overlay.txt").lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        let v: Vec<u32> = f[0].split(' ').map(hex).collect();
        common::fresh_case(&mut m);
        m.mem[low..MEM_TOP as usize].fill(0);
        for i in 0..0x400u32 {
            m.w32(0x14_2950 + 4 * i, 0x140 * i);
        }
        m.w32(0x14_2944, v[0]);
        m.w32(0x14_294C, v[1]);
        m.w32(0x14_3550, v[2]);
        let r = common::run(&mut m, daggerfall::damage::hurt_overlay);
        let res = if r.is_some() { "ok" } else { "fault" };
        let got = format!("{res} | {:08x}", common::fnv(&m.mem[low..MEM_TOP as usize]));
        assert_eq!(got, f[1..].join(" | "), "{line}");
        *seen.entry(res).or_insert(0) += 1;
    }
    eprintln!("{seen:?}");
    assert_eq!(seen.len(), 2, "{seen:?}");
}
