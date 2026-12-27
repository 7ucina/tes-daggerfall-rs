//! XnGine's snow C9A89 and rain C9CB9 against the original
//! (harness/gen_weather.py): the flakes scattered by C9BF7
//! (xninit::stars), then a frame of snow or rain on a filled screen.
use daggerfall::machine::{MEM_TOP, Machine};
mod common;
use common::hex;

const SCR: u32 = 0x30_0000;
const ROWS: u32 = 0x14_2950;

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
    let scr = common::fill(1, 0x1_0200);
    let mut seen = std::collections::BTreeMap::new();
    for line in common::vectors("weather.txt").lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        common::fresh_case(&mut m);
        m.mem[SCR as usize..SCR as usize + scr.len()].copy_from_slice(&scr);
        for y in 0..0x200u32 {
            m.w32(ROWS + 4 * y, y * 0x140);
        }
        let (before, after) = f[1].split_once('/').unwrap();
        poke(&mut m, before);
        let snow = f[0] == "snow";
        let res = common::run(&mut m, |m| {
            daggerfall::xninit::stars(m);
            if m.faulted() {
                return None;
            }
            poke(m, after);
            if snow { daggerfall::weather::snow(m) } else { daggerfall::weather::rain(m) }
        });
        let res = match res {
            Some(()) => "ok",
            None if m.bounded() => "hang",
            None => "fault",
        };
        let mut flakes = m.mem[0xC_7B8B..0xC_7B8B + 600].to_vec();
        flakes.extend_from_slice(&m.mem[0xC_5400..0xC_5404]);
        flakes.extend_from_slice(&m.mem[0x15_3800..0x15_3804]);
        let flakes = if res == "hang" { "x".to_string() } else { format!("{:08x}", common::fnv(&flakes)) };
        let got = format!(
            "{res} | {:08x} {flakes} {:08x}",
            common::fnv(&m.mem[SCR as usize..SCR as usize + 0x1_0200]),
            common::fnv(&m.mem[0xC_9A89..0xC_9EB0])
        );
        assert_eq!(got, f[2..].join(" | "), "{line}");
        *seen.entry((f[0], res)).or_insert(0) += 1;
    }
    eprintln!("{seen:?}");
    assert!(seen.len() >= 4, "{seen:?}");
}
