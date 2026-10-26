//! The bank's offers listed against the original
//! (harness/gen_banktarget.py): 6B7EE (a building on sale, 8523E
//! answered by the case) and 8523E (a model's id for 85163).
use daggerfall::machine::{MEM_TOP, Machine};
use daggerfall::objwalk;
mod common;
use common::hex;

const BUF: u32 = 0x30_0000;
const SIZE: u32 = 0x4000;
const LIST: u32 = 0x1A_3FAC;
const LIST_END: u32 = 0x1A_41F4;

fn digest(m: &Machine) -> u32 {
    let mut b = m.mem[BUF as usize..(BUF + SIZE) as usize].to_vec();
    b.extend_from_slice(&m.mem[LIST as usize..LIST_END as usize]);
    common::fnv(&b)
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let mut seen = std::collections::BTreeMap::new();
    for line in common::vectors("banktarget.txt").lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        common::fresh_case(&mut m);
        m.mem[BUF as usize..(BUF + SIZE) as usize].fill(0);
        m.mem[LIST as usize..LIST_END as usize].fill(0);
        m.mem[(MEM_TOP - 0x100) as usize..MEM_TOP as usize].fill(0);
        for p in f[1].split(',').filter(|p| !p.is_empty()) {
            let v: Vec<u32> = p.split(':').map(hex).collect();
            for i in 0..v[1] {
                if v[0] + i < MEM_TOP {
                    m.w8(v[0] + i, (v[2] >> (8 * i)) as u8);
                }
            }
        }
        let op: Vec<&str> = f[0].split(' ').collect();
        // 8523E's answers, in order, from the vectors' calls
        let mut answers: Vec<u32> =
            f[2].split(';').filter(|c| c.starts_with("8523e")).map(|c| hex(c.split(' ').nth(4).unwrap())).collect();
        answers.reverse();
        let mut calls = Vec::new();
        let mut eax = 0;
        let r = common::run(&mut m, |m| {
            if op[0] == "id" {
                eax = objwalk::model_id(m, hex(op[1]), hex(op[2]), hex(op[3]));
                common::log(m, &mut calls, format!("85163 {eax:x}"));
            } else {
                objwalk::bank_target(m, hex(op[1]), &mut |m: &mut Machine, a, b, c| {
                    let v = answers.pop().unwrap_or(0);
                    common::log(m, &mut calls, format!("8523e {a:x} {b:x} {c:x} {v:x}"));
                    Some(v)
                })?;
            }
            (!m.faulted()).then_some(())
        });
        let res = match (r.is_some(), op[0]) {
            (false, _) => "fault".to_string(),
            (true, "id") => format!("ok {eax:x}"),
            _ => "ok".to_string(),
        };
        let c = if calls.is_empty() { "-".to_string() } else { calls.join(";") };
        let got = format!("{c} | {res} | {:08x}", digest(&m));
        assert_eq!(got, f[2..].join(" | "), "{line}");
        *seen.entry((op[0], res.starts_with("ok"))).or_insert(0) += 1;
    }
    eprintln!("{seen:?}");
    assert_eq!(seen.len(), 3, "{seen:?}");
}
