//! The character sheet's whole screen against the original
//! (harness/gen_charsheet.py), and a skill button's list 3BDB0 (rows 3C010
//! / 3C3A8) over it, the "other skills" list 3C0D3 and the attribute
//! arrows 3C8B2: the frame 3B59E with its background CB552,
//! the paper doll 58E15 (its files from ARENA2) and the texts 3B6CF /
//! 3C81C drawn for real; the calls, the screen, DGROUP, the colours, the
//! heap and the doll's buffers compared (not the doll's stack copy: the
//! texts' calls reuse that stack in the original).
mod common;
use common::{fill, fnv, hex};
use daggerfall::charsheet::{self, SheetHooks};
use daggerfall::doll::{self, DollHooks};
use daggerfall::machine::Machine;
use daggerfall::screen;
use std::path::PathBuf;

const SCREEN: u32 = 0x1E0_0000;
const BACK: u32 = 0x1E1_0000;
const WORK: u32 = 0x1E2_0000;
const MASK: u32 = 0x1E4_0000;
const DOLLB: u32 = 0x1E6_8000;
const RECBUF: u32 = 0x1E8_0000;
const FILES: u32 = 0x1E9_0000;
const INFO: u32 = 0x1F2_0000;
const CUST: u32 = 0x1F3_8000;
const PLAYER: u32 = 0x1F0_0000;
const CLASS: u32 = 0x1F4_0000;
const FONTBASE: u32 = 0x1F5_0000;
const SLOT: u32 = 0x2_0000;
const REGIONS: [(u32, u32); 13] = [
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
    (0x1F3_0000, 0x2000),
    (0x1F4_0000, 0x100),
    (0x1F4_1000, 0x1000),
];

/// gen_doll.pixels' twin.
fn pixels(seed: u64, n: usize) -> Vec<u8> {
    fill(seed, n).into_iter().map(|b| if b < 0x30 { 0 } else if b > 0xF0 { 0xFF } else { b }).collect()
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn bytes(s: &str) -> Vec<u8> {
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
}

struct Rec {
    calls: Vec<String>,
    loads: u32,
    seed: u64,
    dir: PathBuf,
    esp: u32,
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

impl SheetHooks for Rec {
    fn open(&mut self, m: &mut Machine, forced: u32) -> u32 {
        common::log(m, &mut self.calls, format!("3b1f3 {forced:x} 1"));
        1
    }
    fn doll(&mut self, m: &mut Machine, x: u32, y: u32) {
        let ebp = self.esp.wrapping_sub(4);
        doll::paper_doll(m, self, x, y, ebp);
    }
    fn close(&mut self, _: &mut Machine) {
        unreachable!("no key is down")
    }
    fn sound(&mut self, _: &mut Machine, _: u32, _: u32, _: u32) {
        unreachable!("no button is pressed")
    }
    fn button(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!("no button is pressed")
    }
    fn palette(&mut self, m: &mut Machine, n: u32) {
        common::log(m, &mut self.calls, format!("cdd81 {n:x}"));
    }
    fn notice(&mut self, m: &mut Machine, text: u32, flag: u32) {
        common::log(m, &mut self.calls, format!("3ec2a {text:x} {flag:x}"));
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let dir = daggerfall::exe::Image::path().parent().unwrap().join("ARENA2");
    let art = |name: &str| std::fs::read(dir.join(name)).unwrap();
    let fonts: Vec<Vec<u8>> = (0..5).map(|i| art(&format!("FONT{i:04}.FNT"))).collect();
    let (info, cust) = (art("INFO00I0.IMG"), art("CUST09I0.IMG"));
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut m = Machine::new(&img);
    m.mem.copy_from_slice(&base.mem);
    m.dpmi_top = base.dpmi_top;
    let mut cases = 0;
    for line in common::vectors("charsheet.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = f[0].split(' ').collect();
        let (n, seed, esp, op) = (hex(a[1]), hex(a[2]) as u64, hex(a[3]), a[4]);
        let (first, six) = (hex(a[5]), hex(a[6]));
        put(&mut m, 0x1E0_0000, &vec![0; 0x20_0000]);
        for (i, &(at, size)) in REGIONS.iter().enumerate() {
            put(&mut m, at, &fill(seed ^ (i as u64 + 1), size as usize));
        }
        put(&mut m, RECBUF, &[0; 0x10000]);
        put(&mut m, INFO, &info);
        put(&mut m, CUST, &cust);
        for (i, font) in fonts.iter().enumerate() {
            put(&mut m, FONTBASE + i as u32 * 0x4000, font);
        }
        for i in 0..200 {
            m.w32(screen::ROWS + 4 * i, 320 * i);
        }
        m.w32(screen::PITCH, 320);
        for (i, v) in [0u32, 0, 319, 199].iter().enumerate() {
            m.w32(screen::CLIP + 4 * i as u32, *v);
        }
        screen::font_reset(&mut m);
        for i in 0..5 {
            m.w32(screen::FONTS + 4 * i, FONTBASE + i * 0x4000);
        }
        screen::font_select(&mut m, 0);
        // the names first: a skill list's pokes overwrite the class's
        // name's head (gen_charsheet writes them in that order)
        let names: Vec<&str> = f[2].split(' ').collect();
        let mut name = bytes(names[0]);
        name.push(0);
        put(&mut m, PLAYER, &name);
        let mut cname = bytes(names[1]);
        cname.push(0);
        put(&mut m, CLASS + 0x1C, &cname);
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
        let mut h = Rec { calls: Vec::new(), loads: 0, seed, dir: dir.clone(), esp };
        let got = common::run(&mut m, |m| match op {
            "skills" => charsheet::skills(m, &mut h, first, six),
            "others" => charsheet::other_skills(m, &mut h),
            "arrow" => {
                charsheet::arrow(m, first);
                Some(())
            }
            _ => charsheet::frame(m, &mut h),
        });
        let result = match got {
            Some(()) => "ok",
            None if m.latched() => "fault",
            None => "stop",
        };
        assert_eq!(result, f[4], "result, case {n}");
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, f[3], "calls, case {n}");
        let dig: Vec<String> = [
            &m.mem[SCREEN as usize..SCREEN as usize + 64000],
            &m.mem[0x17_0000..0x1B_0000],
            &m.mem[0x12_B500..0x12_B510],
            &m.mem[0x100_0000..m.dpmi_top as usize],
            &m.mem[DOLLB as usize..DOLLB as usize + 0x6200],
            &m.mem[BACK as usize..BACK as usize + 0x10000],
            &m.mem[MASK as usize - 0x2000..MASK as usize + 0x6400],
            &m.mem[(WORK + 0xD6D8) as usize..(WORK + 0xD6D8 + 0x400) as usize],
        ]
        .iter()
        .map(|b| format!("{:08x}", fnv(b)))
        .collect();
        let mut dig = dig;
        if op == "others" || op == "arrow" {
            // defaults-9's stream: the player block too
            dig.push(format!("{:08x}", fnv(&m.mem[PLAYER as usize..PLAYER as usize + 0x300])));
        }
        assert_eq!(dig.join(" "), f[5], "digests, case {n}: {}", f[0]);
        cases += 1;
    }
    assert_eq!(cases, 720);
}
