//! career.c 25340 and 24C88 against the original (harness/gen_career.py).
use daggerfall::character::{CareerHooks, biography_line, nearest_class};
use daggerfall::machine::Machine;
mod common;
use common::{fill, fnv};

const LINE: u32 = 0x30_0000;
const PLAYER: u32 = 0x30_2000;
const FACTION: u32 = 0x30_3000;
const CLASS: u32 = 0x30_5000;
const RECS: u32 = 0x30_6000;
const WORK: u32 = 0x31_0000;
const PSIZE: usize = 0x400;
const WINDOW: u32 = 0x18_DD00;
const WSIZE: usize = 0x3300;
const PERSON: u32 = WORK + 0x11170;
const PERSON_SIZE: usize = 0x124F8 + 0x4A - 0x11170;

fn hex(s: &str) -> i64 {
    i64::from_str_radix(s, 16).unwrap()
}

fn cstr(m: &Machine, a: u32) -> String {
    let b = &m.mem[a as usize..];
    b[..b.iter().position(|&c| c == 0).unwrap()].iter().map(|&c| c as char).collect()
}

struct Rec {
    calls: Vec<String>,
    faction: u32,
}

impl CareerHooks for Rec {
    fn load_file(&mut self, m: &mut Machine, name: u32, dest: u32) {
        self.calls.push(format!("L {} {dest:x}", cstr(m, name)));
    }
    fn faction(&mut self, _: &mut Machine, id: i32) -> u32 {
        self.calls.push(format!("F {:x} {:x}", id as u32, self.faction));
        self.faction
    }
    fn expand(&mut self, _: &mut Machine, fmt: u32, dest: u32) {
        self.calls.push(format!("X {fmt:x} {dest:x}"));
    }
}

impl daggerfall::itemgen::ItemHooks for Rec {
    fn magic_item(&mut self, _: &mut Machine, item: u32, arg: u32) {
        self.calls.push(format!("I {item:x} {arg:x}"));
    }
    fn artifact(&mut self, _: &mut Machine, item: u32, arg: u32) {
        self.calls.push(format!("A {item:x} {arg:x}"));
    }
    fn book(&mut self, _: &mut Machine, item: u32, kind: u32) {
        self.calls.push(format!("B {item:x} {kind:x}"));
    }
}

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
}

fn digest(m: &Machine, a: u32, n: usize) -> String {
    format!("{:08x}", fnv(&m.mem[a as usize..a as usize + n]))
}

#[test]
fn nearest_class_matches_original() {
    let Some(mut m) = common::machine() else { return };
    let mut cases = 0;
    for line in common::vectors("career.txt").lines().filter(|l| l.starts_with("near ")) {
        let p: Vec<&str> = line.split(" | ").collect();
        let i: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = i[1].parse().unwrap();
        let modulo = hex(i[2]) as u8;
        let mut recs = fill(n * 8, 18 * 0x4A);
        let mut cls = fill(n * 8 + 1, 0x4A);
        if modulo != 0 {
            for c in 0..18 {
                for k in 0..12 {
                    recs[c * 0x4A + 0x10 + k] %= modulo;
                }
            }
            for k in 0..12 {
                cls[0x10 + k] %= modulo;
            }
        }
        put(&mut m, RECS, &recs);
        put(&mut m, CLASS, &cls);
        m.w32(0x19_5C44, RECS);
        m.w32(0x19_5BEC, CLASS);
        let mut h = Rec { calls: Vec::new(), faction: 0 };
        let got = nearest_class(&mut m, &mut h);
        assert_eq!(format!("{got} {}", digest(&m, 0x19_03A4, 16)), p[1], "{line}");
        assert_eq!(h.calls.join(" ; "), p[2], "{line}");
        cases += 1;
    }
    assert_eq!(cases, 1500);
}

#[test]
fn biography_line_matches_original() {
    let Some(mut pw) = common::PoolWorld::new() else { return };
    let (mut cases, mut faults, mut arrows, mut exits) = (0, 0, 0, 0);
    for line in common::vectors("career.txt").lines().filter(|l| l.starts_with("bio ")) {
        let p: Vec<&str> = line.split(" | ").collect();
        let i: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = i[1].parse().unwrap();
        let text: Vec<u8> = (0..i[2].len() / 2).map(|k| hex(&i[2][2 * k..2 * k + 2]) as u8).collect();
        let mut buf = text.clone();
        buf.resize(0x100, 0);
        // the pool world: the player object and its containers are real
        pw.restore();
        pw.player();
        let m = &mut pw.m;
        m.mem[LINE as usize..LINE as usize + 0x3_0000].fill(0);
        put(m, LINE, &buf);
        for (k, (a, size)) in [(PLAYER, PSIZE), (FACTION, 0x40), (WINDOW, WSIZE)].into_iter().enumerate() {
            put(m, a, &fill(n * 8 + k as u64, size));
        }
        m.w32(0x19_0CAC, hex(i[3]) as u32);
        m.w16(0x19_0D68, hex(i[4]) as u16);
        put(m, PERSON, &fill(n * 8 + 5, PERSON_SIZE));
        m.w32(0x19_66FC, (n % 9) as u32); // the background's enemies and allies so far
        m.w32(0x19_6700, (n / 9 % 9) as u32);
        m.w32(0x19_5BE0, PLAYER);
        m.w32(0x14_7954, WORK);
        let mut h = Rec { calls: Vec::new(), faction: hex(i[5]) as u32 };
        let got = biography_line(m, &mut h, LINE);
        if m.r32(daggerfall::inventory::ARROWS) != 0 {
            arrows += 1;
        }
        if p[1].starts_with("fault") {
            assert_eq!(got, None, "{line}");
            assert_eq!(m.exit_code, None, "the port ended the game where the original faulted: {line:.200}");
            // the state at the fault
            let ds: Vec<String> = [(PLAYER, PSIZE), (FACTION, 0x40), (WINDOW, WSIZE), (PERSON, PERSON_SIZE), (0x19_03A4, 16)]
                .iter()
                .map(|&(a, s)| digest(m, a, s))
                .collect();
            let want = format!("fault {:02x} {} {}", m.r8(0x19_62AB), ds.join(" "), pw.digests_skipping(&common::CHECKER));
            assert_eq!(want, p[1], "state at the fault: {line}");
            faults += 1;
        } else if p[1] == "exit" {
            // the fatal error box (5DE74's template past the table)
            assert_eq!((got, pw.m.exit_code), (None, Some(10)), "{line:.200}");
            exits += 1;
        } else {
            let ds: Vec<String> = [(PLAYER, PSIZE), (FACTION, 0x40), (WINDOW, WSIZE), (PERSON, PERSON_SIZE), (0x19_03A4, 16)]
                .iter()
                .map(|&(a, s)| digest(m, a, s))
                .collect();
            let want = format!("{:x} {:02x} {} {}", got.expect(line), m.r8(0x19_62AB), ds.join(" "), pw.digests_skipping(&common::CHECKER));
            assert_eq!(want, p[1], "{line}");
        }
        assert_eq!(h.calls.join(" ; "), p[2], "{line}");
        cases += 1;
    }
    assert_eq!(cases, 6000);
    assert!(faults > 0 && arrows > 40 && exits > 0, "{faults} faults, {exits} exits, {arrows} cases reached the arrows stack");
}
