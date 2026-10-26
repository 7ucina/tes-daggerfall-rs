//! XnGine's weapon-hand pictures CB473, CB381 and CB39A against the
//! original (harness/gen_xnhand.py), with 82609 (walk::climbable) and
//! CE6D4 (xnvec::sine_times).
use daggerfall::machine::{MEM_TOP, Machine};
mod common;
use common::hex;

const SCR: usize = 0x30_0000;
const PIC: usize = 0x34_0000;
const LIGHT: usize = 0x36_0000;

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
    let (scr, pic, light) = (common::fill(1, 0x2_0000), common::fill(2, 0x1_0000), common::fill(3, 0x200));
    let rows: Vec<u8> = (0..0x400u32).flat_map(|y| (y * 320).to_le_bytes()).collect();
    let mut seen = std::collections::BTreeMap::new();
    for line in common::vectors("xnhand.txt").lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        let a: Vec<u32> = f[0].split(' ').map(hex).collect();
        // 82609 and CE6D4: their EAX alone
        if a[0] >= 3 {
            common::fresh_case(&mut m);
            let out = if a[0] == 3 {
                daggerfall::walk::climbable(a[1]) as u32
            } else {
                daggerfall::xnvec::sine_times(&m, a[1], a[2])
            };
            assert_eq!(format!("ok {out:x} | -"), f[2..].join(" | "), "{line}");
            *seen.entry(format!("{} ok", a[0])).or_insert(0) += 1;
            continue;
        }
        common::fresh_case(&mut m);
        m.mem[(MEM_TOP - 0x4000) as usize..MEM_TOP as usize].fill(0);
        m.mem[SCR..SCR + scr.len()].copy_from_slice(&scr);
        m.mem[PIC..PIC + pic.len()].copy_from_slice(&pic);
        m.mem[LIGHT..LIGHT + light.len()].copy_from_slice(&light);
        m.mem[0x14_2950..0x14_2950 + rows.len()].copy_from_slice(&rows);
        poke(&mut m, f[1]);
        let r = match a[0] {
            0 => common::run(&mut m, |m| daggerfall::xnhand::rest(m, a[1], a[2]).map(|()| 0)),
            1 => common::run(&mut m, |m| daggerfall::xnhand::frame(m, a[1], a[2])),
            _ => common::run(&mut m, |m| daggerfall::xnhand::draw(m, a[1], a[2], a[3]).map(|()| 0)),
        };
        let res = match r {
            Some(v) => format!("ok {v:x}"),
            None => "fault".to_string(),
        };
        let got = format!("{res} | {:08x}", common::fnv(&m.mem[SCR..SCR + 0x2_0000]));
        assert_eq!(got, f[2..].join(" | "), "{line}");
        *seen.entry(format!("{} {}", a[0], res.split(' ').next().unwrap())).or_insert(0) += 1;
    }
    eprintln!("{seen:?}");
    assert!(seen.len() >= 5, "{seen:?}");
}
