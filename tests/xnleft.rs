//! XnGine's last small leftovers against the original
//! (harness/gen_xnleft.py): the BIOS clock C9F08, the palette quartered
//! CD367 (its tail jump to 12D851 logged) and the interrupt vectors'
//! check CE8D5 (the fatal box's message logged).
use daggerfall::machine::MEM_TOP;
mod common;
use common::hex;

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let low = MEM_TOP - 0x2000;
    let mut seen = std::collections::BTreeMap::new();
    for line in common::vectors("xnleft.txt").lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        let v: Vec<&str> = f[0].split(' ').collect();
        common::fresh_case(&mut m);
        let got = match v[0] {
            "clock" => {
                m.w32(0x46C, hex(v[1]));
                format!("{:x}", daggerfall::xninit::bios_clock(&m))
            }
            "quarter" => {
                let p = hex(v[2]);
                m.mem[low as usize..MEM_TOP as usize].copy_from_slice(&common::fill(hex(v[1]) as u64, 0x2000));
                let r = common::run(&mut m, |m| {
                    daggerfall::enginedraw::quarter(m, p);
                    Some(())
                });
                let (res, calls) = if r.is_some() { ("ok", format!("{p:x}")) } else { ("fault", "-".into()) };
                format!("{res} | {:08x} | {calls}", common::fnv(&m.mem[low as usize..MEM_TOP as usize]))
            }
            _ => {
                let vec = common::fill(hex(v[2]) as u64, 0x400);
                m.mem[..0x400].copy_from_slice(&vec);
                m.mem[0xC_DE4F..0xC_DE4F + 0x400].copy_from_slice(&vec);
                m.w32(0xC_DE2F, hex(v[3]));
                for ix in &v[4..] {
                    let (i, x) = ix.split_once(':').unwrap();
                    let a = 4 * hex(i);
                    m.w32(a, m.r32(a) ^ hex(x));
                }
                let boxed = daggerfall::xninit::vectors_check(&mut m);
                format!(
                    "ok | {:x} | {:08x} | {:08x} | {}",
                    m.r32(0xC_DE2F),
                    common::fnv(&m.mem[..0x400]),
                    common::fnv(&m.mem[0xC_DE4F..0xC_DE4F + 0x400]),
                    boxed.map_or("-".into(), |b| format!("box {b:x}"))
                )
            }
        };
        assert_eq!(got, f[1..].join(" | "), "{line}");
        let key = match v[0] {
            "clock" => "clock".to_string(),
            "quarter" => format!("quarter {}", f[1]),
            _ => format!("vectors {} {}", v[1], f[5]),
        };
        *seen.entry(key).or_insert(0) += 1;
    }
    eprintln!("{seen:?}");
    assert!(seen.len() >= 6, "{seen:?}");
}
