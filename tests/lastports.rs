//! The game's last small routines against the original
//! (harness/gen_lastports.py): custom.c's attribute buttons 53F1D /
//! 53F61 / 53FE9 and reputation sliders 54371 / 54393 / 543B5, the tongue
//! check 164CD, the number box 7CAEB, a recipe's ingredients chosen
//! 90572, the resistance sum 5B6AE, the list popup's set-up 7D62B, the
//! lock wrapper 13438, the menu's Talk button 769C6 and the spell flag
//! 390AD; the result, the calls by address, DGROUP and the work areas
//! compared, faults included.
use daggerfall::lastports::{self, LastHooks};
use daggerfall::machine::Machine;
mod common;
use common::{fill, fnv, hex};

const ITEMS: u32 = 0x30_2000;
const TABLE: u32 = 0x31_0000;
const TOP: u32 = 0x1FF_F000;

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
}

/// The stubs, logged as the generator logs them: 7CA85 with its text,
/// 12B136 letting the mouse go after `mouse` calls, 1345E answering
/// `lock`.
struct Rec {
    calls: Vec<String>,
    lock: u32,
    mouse: u32,
}

impl LastHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let mut s = format!("{addr:x}");
        let mut r = 0;
        match addr {
            0x7_CA85 => {
                let mut t = String::new();
                let mut a = args[0];
                while t.len() < 0x80 && m.r8(a) != 0 {
                    t += &format!("{:02x}", m.r8(a));
                    a += 1;
                }
                s += &format!(" {}", if t.is_empty() { "-" } else { &t });
                for v in &args[1..] {
                    s += &format!(" {v:x}");
                }
            }
            0x12_B136 => {
                self.mouse = self.mouse.saturating_sub(1);
                if self.mouse == 0 {
                    m.w8(0x12_AC00, 0);
                }
            }
            _ => {
                for a in args {
                    s += &format!(" {a:x}");
                }
                if addr == 0x1_345E {
                    r = self.lock;
                    s += &format!(" {r:x}");
                }
            }
        }
        common::log(m, &mut self.calls, s);
        r
    }
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let keep: Vec<(usize, Vec<u8>)> = [
        (0x17_0000usize, 0x4_0000usize),
        (0x13_2F00, 0x100),
        (0x14_2300, 0x100),
        (0x15_2A00, 0x40),
        (0x12_AC00, 0x10),
        (0x12_B500, 0x10),
        (0x12_DA40, 0x20),
    ]
    .iter()
    .map(|&(a, k)| (a, m.mem[a..a + k].to_vec()))
    .collect();
    let mut cases = 0;
    for line in common::vectors("lastports.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let seed = hex(head[2]) as u64;
        for (a, b) in &keep {
            m.mem[*a..*a + b.len()].copy_from_slice(b);
        }
        for (a, k, s) in [(ITEMS, 0x4000, 1), (TABLE, 0x4000, 2), (TOP, 0x1000, 3)] {
            put(&mut m, a, &fill(seed ^ s, k));
        }
        for wr in p[2].split(' ').filter(|s| !s.is_empty() && *s != "-") {
            let f: Vec<&str> = wr.split(':').collect();
            let (wa, size, v) = (hex(f[0]), f[1].parse::<u32>().unwrap(), hex(f[2]));
            for k in 0..size {
                m.w8(wa + k, (v >> (8 * k)) as u8);
            }
        }
        let a: Vec<u32> = p[1].split(' ').map(hex).collect();
        // the stubs' planned answers, as the generator's log shows them
        let lock = p[4].split(" ; ").find_map(|c| c.strip_prefix("1345e ")).map_or(0, |c| hex(c.split(' ').nth(1).unwrap_or("0")));
        let mouse = p[4].split(" ; ").filter(|c| *c == "12b136").count() as u32;
        let mut h = Rec { calls: Vec::new(), lock, mouse };
        let got = common::run(&mut m, |m| {
            let v = match head[0] {
                "attr1" => {
                    lastports::attribute_button(m, 1);
                    None
                }
                "attr3" => {
                    lastports::attribute_button(m, 3);
                    None
                }
                "attr7" => {
                    lastports::attribute_button(m, 7);
                    None
                }
                "rep1" | "rep2" | "rep3" => {
                    lastports::reputation_button(m, (head[0].as_bytes()[3] - b'0') as i32);
                    None
                }
                "speaks" => Some(lastports::speaks()),
                "number" => {
                    lastports::number_box(m, &mut h, a[0], a[1], a[2], a[3], a[4], a[5], a[6]);
                    None
                }
                "recipe" => {
                    lastports::choose_recipe(m, &mut h, a[0]);
                    None
                }
                "resist" => Some(lastports::resistance_sum(m, a[0], a[1])),
                "popup" => {
                    lastports::list_popup(m, &mut h, a[0], a[1], a[2], a[3], a[4], a[5], a[6]);
                    None
                }
                "lock" => Some(lastports::pick_lock(m, &mut h, a[0])),
                "talk" => {
                    lastports::talk_button(m, &mut h);
                    None
                }
                "flag" => {
                    lastports::spell_flag(m);
                    None
                }
                op => panic!("op {op}"),
            };
            Some(v)
        });
        let res = match got {
            None => "fault".to_string(),
            Some(None) => "ok".to_string(),
            Some(Some(v)) => format!("{v:x}"),
        };
        assert_eq!(res, p[3], "result: {}", p[0]);
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, p[4], "calls: {}", p[0]);
        let dig = [
            fnv(&m.mem[0x17_0000..0x1B_0000]),
            fnv(&m.mem[ITEMS as usize..ITEMS as usize + 0x4000]),
            fnv(&m.mem[TABLE as usize..TABLE as usize + 0x4000]),
            fnv(&m.mem[TOP as usize..TOP as usize + 0x1000]),
            fnv(&m.mem[0x12_B500..0x12_B510]),
            fnv(&m.mem[0x14_2300..0x14_2400]),
        ];
        let want: Vec<&str> = p[5].split(' ').collect();
        for (i, (g, w)) in dig.iter().zip(want.iter()).enumerate() {
            assert_eq!(&format!("{g:08x}"), w, "digest {i}: {}", p[0]);
        }
        cases += 1;
    }
    assert_eq!(cases, 1200);
}
