//! The ambient loops 69B7F, a looping sound 69A62, all sounds off 69D36 /
//! 69DAA and the camera's trail 76CF7 against the original
//! (harness/gen_ambient.py).
use daggerfall::ambient::{self, AmbientHooks};
use daggerfall::machine::{MEM_TOP, Machine};
mod common;
use common::hex;

/// The outputs, in the generator's order.
const OUT: [(u32, u32); 11] = [
    (0x1A_3F20, 0xC),
    (0x1A_3F08, 4),
    (0x1A_5AD0, 4),
    (0x1A_3BD8, 4),
    (0x1A_3CE4, 4),
    (0x1A_3DF0, 4),
    (0x1A_3EFC, 4),
    (0x1A_4CA0, 0x180),
    (0x1A_4E20, 0x180),
    (0x1A_4FB8, 4),
    (0x1A_4FC8, 0x10),
];

struct Asked {
    answers: Vec<u32>,
    calls: Vec<String>,
}

impl AmbientHooks for Asked {
    fn call(&mut self, _m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let shown: Vec<String> = std::iter::once(format!("{addr:x}")).chain(args.iter().map(|a| format!("{a:x}"))).collect();
        self.calls.push(shown.join(" "));
        match addr {
            0x8_5A51 | 0x6_8F5E | 0xA_2460 => {
                if self.answers.is_empty() {
                    0
                } else {
                    self.answers.remove(0)
                }
            }
            0x6_96A3 | 0xA_2687 => 0,
            _ => panic!("{addr:x}"),
        }
    }
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let mut seen = std::collections::BTreeMap::new();
    for line in common::vectors("ambient.txt").lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = f[0].split(' ').collect();
        common::fresh_case(&mut m);
        m.mem[0x30_0000..0x30_0100].fill(0);
        m.mem[0x1A_4CA0..0x1A_4FE0].fill(0);
        for p in f[1].split(',') {
            let v: Vec<u32> = p.split(':').map(hex).collect();
            for i in 0..v[1] {
                if v[0] + i < MEM_TOP {
                    m.w8(v[0] + i, (v[2] >> (8 * i)) as u8);
                }
            }
        }
        let mut h = Asked { answers: f[2].split(',').map(hex).collect(), calls: Vec::new() };
        let r = common::run(&mut m, |m| {
            Some(match head[0] {
                "frame" => {
                    ambient::frame(m, &mut h);
                    None
                }
                "loop" => Some(ambient::play_loop(m, &mut h, hex(head[1]), hex(head[2]))),
                "off" => {
                    ambient::all_off(m, &mut h);
                    None
                }
                "release" => {
                    ambient::release(m, &mut h);
                    None
                }
                "trail" => {
                    ambient::trail(m);
                    None
                }
                op => panic!("{op}"),
            })
        });
        let res = match r {
            Some(Some(v)) => format!("ok {v:x}"),
            Some(None) => "ok".to_string(),
            None => "fault".to_string(),
        };
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(";") };
        let state: String = OUT
            .iter()
            .flat_map(|&(a, n)| (a..a + n).map(|x| format!("{:02x}", m.r8(x))).collect::<Vec<_>>())
            .collect();
        assert_eq!(format!("{calls} | {res} | {state}"), f[3..].join(" | "), "{line}");
        *seen.entry((head[0], res.starts_with("ok"))).or_insert(0) += 1;
    }
    eprintln!("{seen:?}");
    assert!(seen.len() >= 6, "{seen:?}");
}
