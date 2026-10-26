//! The paper doll 58E15 against the original (harness/gen_doll.py): the
//! whole doll drawn on a booted machine with the game's files, the screen,
//! background, work, mask, face and doll buffers, the player, the items and
//! DGROUP compared after each case.
mod common;
use common::{fill, fnv, hex};
use daggerfall::doll::{self, DollHooks};
use daggerfall::machine::Machine;
use std::path::PathBuf;

const SCREEN: u32 = 0x1E0_0000;
const RECBUF: u32 = 0x1E8_0000;
const FILES: u32 = 0x1E9_0000;
const SLOT: u32 = 0x2_0000;
const REGIONS: [(u32, u32); 10] = [
    (0x1E0_0000, 0x10000),
    (0x1E1_0000, 0x10000),
    (0x1E2_0000, 0x18000),
    (0x1E4_0000 - 0x2000, 0x8400),
    (0x1E4_8000, 0x11000),
    (0x1E6_8000, 0x6200),
    (0x1E7_0000, 0x10000),
    (0x1F0_0000, 0x300),
    (0x1F0_0800, 4),
    (0x1F1_0000, 0x1000),
];

/// gen_doll.pixels' twin.
fn pixels(seed: u64, n: usize) -> Vec<u8> {
    fill(seed, n).into_iter().map(|b| if b < 0x30 { 0 } else if b > 0xF0 { 0xFF } else { b }).collect()
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

struct Rec {
    calls: Vec<String>,
    loads: u32,
    seed: u64,
    dir: PathBuf,
}

impl DollHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            0x6_CB53 => {
                let mut name = Vec::new();
                let mut a = args[0];
                while m.r8(a) != 0 && name.len() < 0x40 {
                    name.push(m.r8(a));
                    a += 1;
                }
                let name = String::from_utf8_lossy(&name).to_uppercase();
                let at = FILES + self.loads * SLOT;
                put(m, at, &vec![0; SLOT as usize]);
                let tag = match std::fs::read(self.dir.join(&name)) {
                    Ok(d) => {
                        let n = d.len().min(SLOT as usize - 0x10);
                        put(m, at, &d[..n]);
                        name
                    }
                    Err(_) => {
                        put(m, at, &fill(self.seed ^ (100 + self.loads as u64), 0x1000));
                        "-".into()
                    }
                };
                self.loads += 1;
                common::log(m, &mut self.calls, format!("6cb53 {tag} {:x}", args[1]));
                at
            }
            0xA_0024 => {
                common::log(m, &mut self.calls, format!("a0024 {:x} {:x}", args[0], args[2]));
                0
            }
            0x13_5D00 => {
                let miss = (args[0] ^ args[1]) & 3 == 0 && !self.calls.last().is_some_and(|c| c.starts_with("135e39"));
                let ret = if miss { 0 } else { RECBUF };
                common::log(m, &mut self.calls, format!("135d00 {:x} {:x} {:x} {:x}", args[0], args[1], args[2], ret));
                ret
            }
            0x13_5E39 => {
                common::log(m, &mut self.calls, "135e39".into());
                0
            }
            0x4_D195 => {
                common::log(m, &mut self.calls, format!("4d195 {:x}", args[0]));
                0
            }
            _ => panic!("unexpected call {addr:x}"),
        }
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let dir = daggerfall::exe::Image::path().parent().unwrap().join("ARENA2");
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut m = Machine::new(&img);
    m.mem.copy_from_slice(&base.mem);
    let mut cases = 0;
    for line in common::vectors("doll.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let a: Vec<u32> = f[0].split(' ').skip(1).map(hex).collect();
        let (n, seed, x, y, esp) = (a[0], a[1] as u64, a[2], a[3], a[4]);
        // the working area starts clear (gen_doll.case)
        put(&mut m, 0x1E0_0000, &vec![0; 0x20_0000]);
        for (i, &(at, size)) in REGIONS.iter().enumerate() {
            put(&mut m, at, &fill(seed ^ (i as u64 + 1), size as usize));
        }
        // the faults' top of memory, which the per-case restore leaves
        put(&mut m, 0x1FF_0000, &fill(seed ^ 0x7f7f, 0x10000));
        // 135D00's record: only its header and rows are written below
        put(&mut m, RECBUF, &[0; 0x10000]);
        for i in 0..200 {
            m.w32(0x14_2950 + 4 * i, 320 * i);
        }
        m.w32(0x14_2930, 320);
        for (i, v) in [0u32, 0, 319, 199].iter().enumerate() {
            m.w32(0x14_2940 + 4 * i as u32, *v);
        }
        for wr in f[1].split(' ') {
            let p: Vec<&str> = wr.split(':').collect();
            let (at, size, v) = (hex(p[0]), p[1].parse::<u32>().unwrap(), hex(p[2]));
            for k in 0..size {
                m.w8(at + k, (v >> (8 * k)) as u8);
            }
        }
        let hdr = RECBUF + 0x100;
        let (pw, ph) = (m.r16(hdr + 4) as usize, m.r16(hdr + 6) as usize);
        put(&mut m, hdr + 0x400, &pixels(seed ^ 0x77, pw * ph));
        let _ = SCREEN;
        let mut h = Rec { calls: Vec::new(), loads: 0, seed, dir: dir.clone() };
        let ebp = esp.wrapping_sub(4);
        let got = common::run(&mut m, |m| doll::paper_doll(m, &mut h, x, y, ebp));
        let result = match got {
            Some(()) => "ok",
            None if m.latched() => "fault",
            None => "stop",
        };
        assert_eq!(result, f[3], "result, case {n}");
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, f[2], "calls, case {n}");
        let mut dig: Vec<String> = REGIONS.iter().map(|&(at, size)| format!("{:08x}", fnv(&m.mem[at as usize..(at + size) as usize]))).collect();
        dig.push(format!("{:08x}", fnv(&m.mem[0x17_0000..0x1B_0000])));
        if esp != 0 {
            let l = (esp - 4 - 0xA8) as usize;
            dig.push(format!("{:08x}", fnv(&m.mem[l..l + 0x6B])));
        }
        let want: Vec<&str> = f[4].split(' ').collect();
        for (i, (g, w)) in dig.iter().zip(want.iter()).enumerate() {
            assert_eq!(g, w, "digest {i}, case {n}: {}", f[0]);
        }
        cases += 1;
    }
    assert!(cases >= 100);
}
