//! The travel map's opening, closing and buttons (travelbuttons.rs)
//! against the original (harness/gen_travelbuttons.py).
use daggerfall::machine::Machine;
use daggerfall::travelbuttons::{self as tb, ButtonHooks};
mod common;
use common::{fill, fnv, hex};

const LOADS: u32 = 0x1C0_0000;
const SLOT: u32 = 0x1_0000;
const NSLOT: u32 = 16;
const SCREEN: u32 = 0x1E0_0000;
const LOCS: u32 = 0x1E1_0000;
const PLY: u32 = 0x1E2_0000;
const OBJS: u32 = 0x1E3_0000;
const BUFS: u32 = 0x1E4_0000;
const WORK: u32 = 0x1E5_0000;

struct Rec {
    calls: Vec<String>,
    loads: u32,
    afford: u32,
    journey: u32,
    height: u32,
    left: u32,
    yes: u8,
}

impl ButtonHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let line = |args: &[u32]| {
            std::iter::once(format!("{addr:x}")).chain(args.iter().map(|v| format!("{v:x}"))).collect::<Vec<_>>().join(" ")
        };
        match addr {
            0x6_CB53 => {
                let at = LOADS + (self.loads % NSLOT) * SLOT;
                self.loads += 1;
                common::log(m, &mut self.calls, format!("6cb53 {:x} {:x} {at:x}", args[0], args[1]));
                at
            }
            0x9_CEC4 => {
                common::log(m, &mut self.calls, line(args));
                self.journey
            }
            // 876AD turns the player (the generator's stub writes the
            // heading word), which 9C3E7 then sets or puts back
            0x8_76AD => {
                common::log(m, &mut self.calls, line(args));
                m.w16(PLY + 0x9B, 0x5A5A);
                0
            }
            0x7_DDC9 => {
                common::log(m, &mut self.calls, line(args));
                m.w8(0x19_6271, self.yes);
                0
            }
            0x7_F2A8 | 0x14_B45B | 0x3_C6F1 => {
                let v = match addr {
                    0x7_F2A8 => self.afford,
                    0x14_B45B => self.height,
                    _ => self.left,
                };
                common::log(m, &mut self.calls, format!("{} {v:x}", line(args)));
                v
            }
            0x6_9938 | 0xC_D367 | 0xC_DD81 | 0x4_FF2E | 0x1_DD39 | 0x1_DF08 | 0x1_DFA2 | 0x3_EC2A | 0x3_F09F
            | 0x7_F1E3 | 0x9_CC3F | 0x9_A6D0 | 0x4_AB2F | 0x3_CCA3 | 0xA_0040 => {
                common::log(m, &mut self.calls, line(args));
                0
            }
            _ => panic!("unexpected call {addr:x}"),
        }
    }
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    // the art's heap blocks (gen_travelbuttons' set-up)
    for _ in 0..12 {
        daggerfall::heap::alloc(&mut m, 0x40, 0x17_743D, 0x59);
    }
    let dir = daggerfall::exe::Image::path().parent().unwrap().join("ARENA2");
    let whole = std::fs::read(dir.join("TRAV0I01.IMG")).unwrap();
    let mut cases = 0;
    for line in common::vectors("travelbuttons.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = f[0].split(' ').collect();
        let (n, seed, op, arg) = (hex(a[1]), hex(a[2]) as u64, a[3], hex(a[4]));
        let v: Vec<u32> = f[1].split(' ').map(hex).collect();
        put(&mut m, LOADS, &fill(seed ^ 1, (NSLOT * SLOT) as usize));
        put(&mut m, SCREEN, &fill(seed ^ 2, 0x10000));
        put(&mut m, PLY, &fill(seed ^ 3, 0x1000));
        put(&mut m, OBJS, &[0; 0x1000]);
        put(&mut m, BUFS, &fill(seed ^ 4, 0x1000));
        put(&mut m, WORK, &fill(seed ^ 5, 0x10000));
        put(&mut m, 0x19_03A4, &fill(seed ^ 7, 0x40));
        for i in 0..200 {
            m.w32(0x14_2950 + 4 * i, 320 * i);
        }
        put(&mut m, LOADS + (NSLOT - 1) * SLOT, &whole[..0xFA00]);
        let recs: Vec<u8> = (0..f[2].len() / 2).map(|i| u8::from_str_radix(&f[2][2 * i..2 * i + 2], 16).unwrap()).collect();
        put(&mut m, LOCS, &recs);
        for wr in f[3].split(' ') {
            let p: Vec<&str> = wr.split(':').collect();
            let (at, size, v) = (hex(p[0]), p[1].parse::<u32>().unwrap(), u64::from_str_radix(p[2], 16).unwrap());
            for k in 0..size {
                m.w8(at + k, (v >> (8 * k)) as u8);
            }
        }
        let mut h = Rec {
            calls: Vec::new(),
            loads: 0,
            afford: v[0],
            journey: v[1],
            height: v[2],
            left: v[3],
            yes: v[4] as u8,
        };
        let got = common::run(&mut m, |m| match op {
            "open" => tb::open(m, &mut h, arg).map(|v| format!("ok {v:x}")),
            "exit" => tb::exit(m, &mut h, arg).map(|_| "ok".into()),
            "mapclick" => tb::map_click(m, &mut h).map(|_| "ok".into()),
            "region" => tb::show_region(m, &mut h, arg).map(|_| "ok".into()),
            "option" => tb::option(m, &mut h, arg).map(|_| "ok".into()),
            "cancel" => {
                tb::cancel(m, &mut h);
                Some("ok".into())
            }
            "teleport" => tb::teleport(m, &mut h).map(|_| "ok".into()),
            "begin" => tb::begin(m, &mut h).map(|_| "ok".into()),
            "submap" => tb::submap(m, &mut h, arg).map(|_| "ok".into()),
            "where" => {
                tb::where_am_i(m);
                Some("ok".into())
            }
            "known" => tb::known_quarter(m, &mut h).map(|_| "ok".into()),
            _ => tb::place_player(m, &mut h, arg).map(|_| "ok".into()),
        });
        let result = match got {
            Some(s) => s,
            None if m.latched() => "fault".to_string(),
            None if m.exit_code.is_some() => "exit".to_string(),
            None => "hang".to_string(),
        };
        if let Some(msg) = m.unhooked_fatal {
            common::log(&m, &mut h.calls, format!("E {msg:x}"));
        }
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, f[4], "calls, case {n}: {}", f[0]);
        assert_eq!(result, f[5], "result, case {n}: {}", f[0]);
        let dig: Vec<String> = [
            &m.mem[0x17_0000..0x1B_0000],
            &m.mem[0x100_0000..m.dpmi_top as usize],
            &m.mem[LOADS as usize..(LOADS + NSLOT * SLOT) as usize],
            &m.mem[SCREEN as usize..SCREEN as usize + 0x10000],
            &m.mem[0x14_2900..0x14_3600],
            &m.mem[PLY as usize..PLY as usize + 0x1000],
            &m.mem[LOCS as usize..LOCS as usize + 0x11 * 41],
            &m.mem[0x12_B500..0x12_B510],
        ]
        .iter()
        .map(|b| format!("{:08x}", fnv(b)))
        .collect();
        assert_eq!(dig.join(" "), f[6], "digests, case {n}: {}", f[0]);
        cases += 1;
    }
    assert_eq!(cases, 780);
}
