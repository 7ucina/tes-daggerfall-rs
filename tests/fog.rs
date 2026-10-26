//! The light of the hour 50C23, XnGine's fog set-up 14D23C, 3478D in a
//! dungeon or a building and C9C70 against the original
//! (harness/gen_fog.py).
use daggerfall::fog::{self, LightHooks};
use daggerfall::machine::{MEM_TOP, Machine};
mod common;
use common::hex;

/// Everything the four write, in the generator's order.
const OUT: [(u32, usize); 26] = [
    (0xC_EA24, 4),
    (0xC_EA58, 4),
    (0x14_CC0C, 4),
    (0x14_CC10, 4),
    (0x14_CC14, 4),
    (0x14_CC18, 4),
    (0x15_0056, 4),
    (0x15_0071, 4),
    (0x15_00FA, 4),
    (0x15_009B, 4),
    (0x15_00BC, 4),
    (0x15_0103, 4),
    (0x15_00D7, 4),
    (0x15_010A, 4),
    (0x15_00DF, 4),
    (0x15_011C, 4),
    (0x19_6283, 1),
    (0x19_9808, 4),
    (0x13_6911, 4),
    (0x12_DE00, 4),
    (0x19_62A1, 1),
    (0xC_7DE3, 4),
    (0xC_7DE7, 4),
    (0xC_7DEB, 4),
    (0xC_7DEF, 2),
    (0xC_7DF1, 2),
];

struct Asked {
    block: u32,
    calls: Vec<String>,
}

impl LightHooks for Asked {
    fn call(&mut self, _m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            0x9_A915 => {
                self.calls.push(format!("9a915 {:x} {:x}", args[0], args[1]));
                self.block
            }
            0x8_DD46 => {
                self.calls.push(format!("8dd46 {:x} {:x}", args[0], args[1]));
                args[1]
            }
            _ => panic!("{addr:x}"),
        }
    }
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let mut seen = std::collections::BTreeMap::new();
    for line in common::vectors("fog.txt").lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = f[0].split(' ').collect();
        let arg = head.get(1).map_or(0, |s| hex(s));
        common::fresh_case(&mut m);
        m.mem[0x30_0000..0x30_0500].fill(0);
        for p in f[1].split(',') {
            let v: Vec<u32> = p.split(':').map(hex).collect();
            for i in 0..v[1] {
                if v[0] + i < MEM_TOP {
                    m.w8(v[0] + i, (v[2] >> (8 * i)) as u8);
                }
            }
        }
        let mut h = Asked { block: arg, calls: Vec::new() };
        let r = common::run(&mut m, |m| {
            match head[0] {
                "light" => fog::light(m),
                "fog" => fog::fog(m, arg),
                "inside" => {
                    assert!(fog::inside_light(m, &mut h));
                }
                "pace" => daggerfall::pace::speeds(m),
                op => panic!("{op}"),
            }
            Some(())
        });
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(";") };
        let res = if r.is_some() { "ok" } else { "fault" };
        let state: String = OUT
            .iter()
            .flat_map(|&(a, n)| (0..n as u32).map(move |i| a + i))
            .map(|a| format!("{:02x}", m.r8(a)))
            .collect();
        let got = format!("{calls} | {res} | {state}");
        assert_eq!(got, f[2..].join(" | "), "{line}");
        *seen.entry((head[0], res)).or_insert(0) += 1;
    }
    eprintln!("{seen:?}");
    assert!(seen.len() >= 6, "{seen:?}");
}
