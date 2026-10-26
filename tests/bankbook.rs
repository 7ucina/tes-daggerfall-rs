//! Opening and closing the bank (6B376, 6B510) and a book (59B7B,
//! 59E2B) against the original (harness/gen_bankbook.py).
use daggerfall::bankscreen::{self, BankOpenHooks};
use daggerfall::book::{self, BookOpenHooks};
use daggerfall::machine::Machine;
mod common;
use common::{fill, fnv, hex};

const LOADS: u32 = 0x1F0_0000;
const SCREEN: u32 = 0x1F1_0000;
const REGIONS: u32 = 0x1F2_0000;
const TARGETS: u32 = 0x1F3_0000;
const SLOT: u32 = 0x100;

struct Rec {
    calls: Vec<String>,
    loads: u32,
}

impl Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            0x6_CB53 => {
                let at = LOADS + self.loads * SLOT;
                self.loads += 1;
                common::log(m, &mut self.calls, format!("6cb53 {:x} {:x} {at:x}", args[0], args[1]));
                at
            }
            0x12_B136 => {
                common::log(m, &mut self.calls, "12b136".into());
                m.w8(0x12_AC00, 0);
                0
            }
            bankscreen::SPIN_CLOSE | book::SPIN_CLOSE => {
                common::log(m, &mut self.calls, "release".into());
                m.w8(0x14_2309, 0);
                0
            }
            0x8_E3F7 | 0x6_B987 | 0x6_9938 | 0x9_26AD => {
                let a: Vec<String> = args.iter().map(|v| format!("{v:x}")).collect();
                let line = std::iter::once(format!("{addr:x}")).chain(a).collect::<Vec<_>>().join(" ");
                common::log(m, &mut self.calls, line);
                0
            }
            _ => panic!("unexpected call {addr:x}"),
        }
    }
}

impl BankOpenHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        Rec::call(self, m, addr, args)
    }
}

impl BookOpenHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        Rec::call(self, m, addr, args)
    }
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    // the pictures' heap blocks and the disk tables (gen_bankbook's set-up)
    for _ in 0..6 {
        daggerfall::heap::alloc(&mut m, 0x40, 0x17_5CC4, 0x59);
    }
    put(&mut m, daggerfall::disk::HD_PATH, b"c:\\dagger\\arena2\\\0");
    daggerfall::disk::build_tables(&mut m).expect("the disk tables");
    let mut cases = 0;
    for line in common::vectors("bankbook.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = f[0].split(' ').collect();
        let (n, seed, op, arg) = (hex(a[1]), hex(a[2]) as u64, a[3], hex(a[4]));
        put(&mut m, LOADS, &fill(seed ^ 1, 4 * SLOT as usize));
        put(&mut m, SCREEN, &fill(seed ^ 2, 0xFA00));
        put(&mut m, REGIONS, &fill(seed ^ 3, 0x1000));
        put(&mut m, TARGETS, &fill(seed ^ 4, 0x1000));
        put(&mut m, 0x19_0FE4, &fill(seed ^ 5, 0x800));
        for wr in f[1].split(' ') {
            let p: Vec<&str> = wr.split(':').collect();
            let (at, size, v) = (hex(p[0]), p[1].parse::<u32>().unwrap(), hex(p[2]));
            for k in 0..size {
                m.w8(at + k, (v >> (8 * k)) as u8);
            }
        }
        // a bookcycle's key, set between the two calls
        let key = a.get(5).map(|k| hex(k) as u8);
        let mut h = Rec { calls: Vec::new(), loads: 0 };
        let mut result = Vec::new();
        let outcome = |m: &Machine, got: Option<String>| match got {
            Some(s) => s,
            None if m.latched() => "fault".to_string(),
            None if m.exit_code.is_some() => "exit".to_string(),
            None => "hang".to_string(),
        };
        match op {
            "bankopen" => {
                let got = common::run(&mut m, |m| bankscreen::open(m, &mut h, arg)).map(|v| format!("ok {v:x}"));
                result.push(outcome(&m, got));
            }
            "bankclose" => {
                let got = common::run(&mut m, |m| bankscreen::close(m, &mut h)).map(|_| "ok".to_string());
                result.push(outcome(&m, got));
            }
            "bookclose" => {
                let got = common::run(&mut m, |m| book::close(m, &mut h)).map(|_| "ok".to_string());
                result.push(outcome(&m, got));
            }
            _ => {
                let got = common::run(&mut m, |m| book::open(m, &mut h, arg)).map(|_| ());
                let opened = got.is_some();
                let got = got.map(|_| format!("ok {:x}", m.r16(book::HANDLE)));
                result.push(outcome(&m, got));
                if op == "bookcycle" && opened {
                    m.w8(0x14_2309, key.expect("the cycle's key"));
                    let got = common::run(&mut m, |m| book::close(m, &mut h)).map(|_| "ok".to_string());
                    result.push(outcome(&m, got));
                }
            }
        }
        if let Some(msg) = m.unhooked_fatal {
            common::log(&m, &mut h.calls, format!("E {msg:x}"));
        }
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, f[2], "calls, case {n}");
        assert_eq!(result.join(" "), f[3], "result, case {n}");
        let dig: Vec<String> = [
            &m.mem[0x17_0000..0x1B_0000],
            &m.mem[0x100_0000..m.dpmi_top as usize],
            &m.mem[0xC_0000..0x16_0000],
            &m.mem[LOADS as usize..(LOADS + 4 * SLOT) as usize],
            &m.mem[TARGETS as usize..TARGETS as usize + 0x1000],
        ]
        .iter()
        .map(|b| format!("{:08x}", fnv(b)))
        .collect();
        assert_eq!(dig.join(" "), f[4], "digests, case {n}: {}", f[0]);
        // a book's file left open closed again outside the case
        let left = m.r16(book::HANDLE) as u32;
        if (op == "bookopen" || op == "bookcycle") && left > 4 && left < 0x100 {
            daggerfall::clib::close(&mut m, left);
        }
        cases += 1;
    }
    assert_eq!(cases, 640);
}
