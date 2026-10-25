//! sheet.c skill advancement against the original (harness/gen_progress.py).
use daggerfall::character::{ProgressHooks, add_skill_uses, skill_advances, skill_tally};
use daggerfall::machine::Machine;
mod common;
use common::{fill, fnv};

const PLAYER: u32 = 0x30_2000;
const CLASS: u32 = 0x30_5000;
const PSIZE: usize = 0x400;

fn hex(s: &str) -> u32 {
    u32::from_str_radix(s, 16).unwrap()
}

fn word_mod(b: &mut [u8], a: usize, m: u16) {
    let v = u16::from_le_bytes([b[a], b[a + 1]]) % m;
    b[a..a + 2].copy_from_slice(&v.to_le_bytes());
}

/// gen_progress.setup
fn setup(n: u64, shaped: bool) -> (Vec<u8>, Vec<u8>) {
    let mut p = fill(n * 4, PSIZE);
    let mut c = fill(n * 4 + 1, 0x4A);
    if shaped {
        for s in 0..0x23 {
            word_mod(&mut p, 0x9D + 6 * s, 106);
            word_mod(&mut p, 0x9F + 6 * s, 3000);
        }
        for i in 0..16 {
            word_mod(&mut p, 0x20 + 2 * i, 110);
        }
        for i in 0..12 {
            c[0x10 + i] %= 0x23;
        }
    }
    (p, c)
}

fn install(m: &mut Machine, p: &[u8], c: &[u8]) {
    m.mem[PLAYER as usize..PLAYER as usize + PSIZE].copy_from_slice(p);
    m.mem[CLASS as usize..CLASS as usize + 0x4A].copy_from_slice(c);
    m.w32(0x19_5BE0, PLAYER);
    m.w32(0x19_5BEC, CLASS);
}

struct Rec(Vec<String>);

impl ProgressHooks for Rec {
    fn strip_modifiers(&mut self, _: &mut Machine) {
        self.0.push("K".into());
    }
    fn restore_modifiers(&mut self, _: &mut Machine) {
        self.0.push("R".into());
    }
    fn message(&mut self, m: &mut Machine, text: u32) {
        let b = &m.mem[text as usize..];
        let s: String = b[..b.iter().position(|&c| c == 0).unwrap()].iter().map(|&c| c as char).collect();
        self.0.push(format!("T {s}"));
    }
    fn popup(&mut self, _: &mut Machine, id: u32, flag: u32) {
        self.0.push(format!("U {id:x} {flag:x}"));
    }
    fn sound(&mut self, _: &mut Machine, id: u32, entity: u32, volume: u32) {
        self.0.push(format!("S {id:x} {entity:x} {volume:x}"));
    }
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let (mut advs, mut uses, mut tallies) = (0, 0, 0);
    for line in common::vectors("progress.txt").lines() {
        common::fresh_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let i: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = i[1].parse().unwrap();
        match i[0] {
            "adv" => {
                let (mut pl, mut cl) = setup(n, false);
                pl[0x81] = hex(i[2]) as u8;
                pl[0x82] = hex(i[3]) as u8;
                cl[0x36..0x3A].copy_from_slice(&hex(i[4]).to_le_bytes());
                install(&mut m, &pl, &cl);
                let got = skill_advances(&m, hex(i[5]) as i32, hex(i[6]) as i32, hex(i[7]) as i32);
                assert_eq!((got as u32).to_string(), p[1], "{line}");
                advs += 1;
            }
            "uses" => {
                let (pl, cl) = setup(n, i[4] == "1");
                install(&mut m, &pl, &cl);
                add_skill_uses(&mut m, hex(i[2]) as i32, hex(i[3]) as i32);
                let d = fnv(&m.mem[PLAYER as usize..PLAYER as usize + PSIZE]);
                assert_eq!(format!("{d:08x}"), p[1], "{line}");
                uses += 1;
            }
            "tally" => {
                let (mut pl, mut cl) = setup(n, i[2] == "1");
                pl[0x81] = hex(i[3]) as u8;
                pl[0x82] = hex(i[4]) as u8;
                pl[0x58..0x5C].copy_from_slice(&hex(i[5]).to_le_bytes());
                cl[0x36..0x3A].copy_from_slice(&hex(i[6]).to_le_bytes());
                install(&mut m, &pl, &cl);
                m.w32(0x19_5AA4, 0x30_F000);
                m.w32(0x19_9640, 0x1234);
                m.w8(0x19_40D9, n as u8);
                let mut h = Rec(Vec::new());
                skill_tally(&mut m, &mut h);
                let got = format!(
                    "{:08x} {:x} {:02x} {:08x}",
                    fnv(&m.mem[PLAYER as usize..PLAYER as usize + PSIZE]),
                    m.r32(0x19_9640),
                    m.r8(0x19_40D9),
                    fnv(&m.mem[0x19_03A4..0x19_03A4 + 64])
                );
                assert_eq!(got, p[1], "{line}");
                assert_eq!(h.0.join(" ; "), p[2], "{line}");
                tallies += 1;
            }
            _ => unreachable!(),
        }
    }
    assert_eq!((advs, uses, tallies), (24000, 1000, 4000));
}
