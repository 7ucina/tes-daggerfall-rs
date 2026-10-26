//! The hands' pictures 728D2, 73EDB and 72916 against the original
//! (harness/gen_weapon.py).
use daggerfall::machine::{MEM_TOP, Machine};
use daggerfall::weapon::{self, WeaponHooks};
mod common;
use common::hex;

const OUT: [(u32, u32); 5] = [(0x1A_4A30, 8), (0x1A_4A58, 8), (0x1A_4A60, 8), (0x1A_4A68, 8), (0x18_8A9B, 8)];
const NAME: u32 = 0x19_03A4;

struct Asked {
    answers: Vec<u32>,
    calls: Vec<String>,
}

impl WeaponHooks for Asked {
    fn call(&mut self, _m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            0x6_CB53 => {
                self.calls.push(format!("6cb53 {:x} {:x}", args[0], args[1]));
                if self.answers.is_empty() { 0 } else { self.answers.remove(0) }
            }
            0xA_0024 => {
                self.calls.push(format!("a0024 {:x} {:x} {:x}", args[0], args[1], args[2]));
                0
            }
            _ => panic!("{addr:x}"),
        }
    }
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let mut seen = std::collections::BTreeMap::new();
    for line in common::vectors("weapon.txt").lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = f[0].split(' ').collect();
        common::fresh_case(&mut m);
        m.mem[0x30_0000..0x30_0500].fill(0);
        m.mem[NAME as usize..NAME as usize + 0x20].fill(0);
        for p in f[1].split(',') {
            let v: Vec<u32> = p.split(':').map(hex).collect();
            for i in 0..v[1] {
                if v[0] + i < MEM_TOP {
                    m.w8(v[0] + i, (v[2] >> (8 * i)) as u8);
                }
            }
        }
        let mut h = Asked { answers: f[2].split(',').map(hex).collect(), calls: Vec::new() };
        let r = common::run(&mut m, |m| match head[0] {
            "pictures" => weapon::pictures(m, &mut h),
            "free" => {
                weapon::free(m, &mut h);
                Some(())
            }
            "hand" => weapon::hand(m, &mut h, hex(head[1]), hex(head[2])),
            op => panic!("{op}"),
        });
        let res = if r.is_some() { "ok" } else { "fault" };
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(";") };
        let mut state: String =
            OUT.iter().flat_map(|&(a, n)| (a..a + n).map(|x| format!("{:02x}", m.r8(x))).collect::<Vec<_>>()).collect();
        state.push(' ');
        state.extend((NAME..NAME + 0x20).map(|a| m.r8(a)).take_while(|&b| b != 0).map(|b| b as char));
        assert_eq!(format!("{calls} | {res} | {state}"), f[3..].join(" | "), "{line}");
        *seen.entry((head[0], res)).or_insert(0) += 1;
    }
    eprintln!("{seen:?}");
    assert!(seen.len() >= 5, "{seen:?}");
}
