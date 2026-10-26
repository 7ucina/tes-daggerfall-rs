//! XnGine's fog pass 150040 against the original (harness/gen_xnfog.py):
//! the fog set up by 14D23C (fog.rs), then the pass on a span.
use daggerfall::machine::{MEM_TOP, Machine};
mod common;
use common::hex;

const PIX: u32 = 0x30_0000;
const PAGE: u32 = 0x31_0000;

fn write(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let pix = common::fill(1, 0x1000);
    let page = common::fill(2, 0x2_0000);
    let recip: Vec<u8> = (0..0x281u32).flat_map(|i| (if i == 0 { 0 } else { 0x1_0000 / i }).to_le_bytes()).collect();
    let mut seen = std::collections::BTreeMap::new();
    for line in common::vectors("xnfog.txt").lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        let r: Vec<u32> = f[0].split(' ').map(hex).collect();
        let (start, esi, edi, ebp, ebx) = (r[0], r[1], r[2], r[3], r[4]);
        common::fresh_case(&mut m);
        m.mem[(MEM_TOP - 0x2_0000) as usize..MEM_TOP as usize].fill(0);
        write(&mut m, PIX, &pix);
        write(&mut m, PAGE, &page);
        write(&mut m, 0x14_8980, &recip);
        for p in f[1].split(',') {
            let v: Vec<u32> = p.split(':').map(hex).collect();
            for i in 0..v[1] {
                if v[0] + i < MEM_TOP {
                    m.w8(v[0] + i, (v[2] >> (8 * i)) as u8);
                }
            }
        }
        let res = common::run(&mut m, |m| {
            daggerfall::fog::fog(m, start);
            if m.faulted() {
                return None;
            }
            daggerfall::xnfog::span(m, esi, edi, ebp, ebx);
            (!m.faulted()).then_some(())
        });
        let res = match res {
            Some(()) => "ok",
            None if m.stopped() => "bound",
            None => "fault",
        };
        let got = format!(
            "{res} | {:08x} {:08x}",
            common::fnv(&m.mem[PIX as usize..PIX as usize + 0x1000]),
            common::fnv(&m.mem[0x14_D320..0x15_0040])
        );
        assert_eq!(got, f[2..].join(" | "), "{line}");
        *seen.entry(res).or_insert(0) += 1;
    }
    eprintln!("{seen:?}");
    assert!(seen.len() >= 2, "{seen:?}");
}
