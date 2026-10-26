//! Small object routines against the original (harness/gen_objwalk.py):
//! 7E31C (an object shown), 96ECC (one item repaired), 8E3F7 (a routine
//! on every object of a tree).
use daggerfall::machine::{MEM_TOP, Machine};
use daggerfall::objwalk;
mod common;
use common::hex;

const BUF: u32 = 0x30_0000;
const SIZE: u32 = 0x4000;

fn digest(m: &Machine) -> u32 {
    let mut b = m.mem[BUF as usize..(BUF + SIZE) as usize].to_vec();
    b.extend_from_slice(&m.mem[(MEM_TOP - 0x200) as usize..MEM_TOP as usize]);
    b.extend_from_slice(&m.r32(objwalk::REPAIR).to_le_bytes());
    common::fnv(&b)
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let mut seen = std::collections::BTreeMap::new();
    for line in common::vectors("objwalk.txt").lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        common::fresh_case(&mut m);
        m.mem[BUF as usize..(BUF + SIZE) as usize].fill(0);
        m.mem[(MEM_TOP - 0x200) as usize..MEM_TOP as usize].fill(0);
        for p in f[1].split(',').filter(|p| !p.is_empty()) {
            let v: Vec<u32> = p.split(':').map(hex).collect();
            for i in 0..v[1] {
                if v[0] + i < MEM_TOP {
                    m.w8(v[0] + i, (v[2] >> (8 * i)) as u8);
                }
            }
        }
        let op: Vec<&str> = f[0].split(' ').collect();
        let mut calls = Vec::new();
        let r = common::run(&mut m, |m| {
            match op[0] {
                "show" => objwalk::show(m, hex(op[1])),
                "repair" => objwalk::repair_one(m, hex(op[1])),
                _ => {
                    let routine = hex(op[2]);
                    objwalk::walk(m, hex(op[1]), &mut |m: &mut Machine, o| {
                        if routine == 0x9_6ECC {
                            objwalk::repair_one(m, o);
                        } else {
                            common::log(m, &mut calls, format!("{o:x}"));
                        }
                        Some(())
                    })?;
                }
            }
            (!m.faulted()).then_some(())
        });
        let res = if r.is_some() { "ok" } else { "fault" };
        let c = if calls.is_empty() { "-".to_string() } else { calls.join(";") };
        let got = format!("{c} | {res} | {:08x}", digest(&m));
        assert_eq!(got, f[2..].join(" | "), "{line}");
        *seen.entry((op[0], res)).or_insert(0) += 1;
    }
    eprintln!("{seen:?}");
    assert!(seen.len() >= 5, "{seen:?}");
}
