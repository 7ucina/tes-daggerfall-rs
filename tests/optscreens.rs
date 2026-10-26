//! The options screen's handlers and sub-screens (options.c 4374C..44CA0)
//! against the original (harness/gen_optscreens.py): each case one routine
//! with scripted mouse reads and keys per frame; the calls, the result and
//! the screen, DGROUP, the colours, the scan codes, the heap, the font's
//! state and XnGine's joystick words compared.
use daggerfall::machine::Machine;
use daggerfall::optscreens::{self, OptScreenHooks};
mod common;
use common::{fnv, hex};

const SCREEN: u32 = 0x1E0_0000;
const SAVED: u32 = 0x1E4_0000;
const SET: u32 = 0x1E6_0000;
const FONTBASE: u32 = 0x1E7_0000;
const KEYS: u32 = 0x14_2308;
const LIMIT: u32 = 12;
const FILES: [(&str, u32); 8] = [
    ("cnfg00i0.img", 0x1E1_0000),
    ("cnfg00i1.img", 0x1E2_0000),
    ("cnfg01i0.img", 0x1E2_8000),
    ("cnfg02i0.img", 0x1E3_0000),
    ("cnfg03i0.img", 0x1E3_1000),
    ("cnfg04i0.img", 0x1E3_2000),
    ("cnfg05i0.cif", 0x1E3_6000),
    ("cnfg06i0.img", 0x1E3_A000),
];
/// (no value returned: EAX is left over)
const VOID: [u32; 12] = [
    0x4_374C, 0x4_3783, 0x4_37B7, 0x4_37F1, 0x4_3818, 0x4_384D, 0x4_38DF, 0x4_3958, 0x4_3978, 0x4_3B55, 0x4_41B6,
    0x4_478B,
];

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn cstr(m: &Machine, mut a: u32) -> String {
    let mut s = String::new();
    while m.r8(a) != 0 && s.len() < 64 {
        s.push(m.r8(a) as char);
        a += 1;
    }
    s
}

struct Rec {
    calls: Vec<String>,
    mouse: Vec<(u8, u16, u16)>,
    keys: Vec<Option<(u32, u8)>>,
    frames: u32,
    sens: (u8, u8),
    nofile: String,
}

impl OptScreenHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        let (line, ret) = match addr {
            0x6_CB53 => {
                let name = cstr(m, a(0)).to_lowercase();
                let v = if name == self.nofile { 0 } else { FILES.iter().find(|f| f.0 == name).map_or(0, |f| f.1) };
                (format!("6cb53 {:x} {:x} {v:x}", a(0), a(1)), v)
            }
            0x12_B136 => {
                if self.mouse.is_empty() {
                    m.w8(0x12_AC00, 0);
                } else {
                    let (b, x, y) = self.mouse.remove(0);
                    m.w8(0x12_AC00, b);
                    m.w16(0x12_AC04, x);
                    m.w16(0x12_AC06, y);
                }
                ("12b136".into(), 0)
            }
            0xC_DD81 => {
                common::log(m, &mut self.calls, format!("cdd81 {:x}", a(0)));
                self.frames += 1;
                if self.frames > LIMIT {
                    m.bound_stop();
                } else if !self.keys.is_empty() {
                    if let Some((k, v)) = self.keys.remove(0) {
                        m.w8(KEYS + k, v);
                    }
                }
                return 0;
            }
            0xC_E8A0 => {
                m.w8(a(0), self.sens.0);
                m.w8(a(1), self.sens.1);
                (format!("ce8a0 {:x} {:x}", a(0), a(1)), 0)
            }
            optscreens::SPIN_CONTROLS => {
                m.w8(KEYS + 1, 0);
                (format!("spin {addr:x}"), 0)
            }
            0x6_CE0D => (format!("6ce0d {:x} 77", a(0)), 0x77),
            0x9_DEA7 => (format!("9dea7 {:x} 0", a(0)), 0),
            _ => {
                let n = match addr {
                    0x7_B222 | 0x7_DDC9 | 0x4_FF57 | 0x6_98AF => 1,
                    0x12_A274 | 0xC_E88D | 0x3_EC2A => 2,
                    0x6_9938 | 0xA_0B42 => 3,
                    0x12_A2D0 => 4,
                    _ => 0,
                };
                let mut s = format!("{addr:x}");
                for i in 0..n {
                    s += &format!(" {:x}", a(i));
                }
                (s, 0)
            }
        };
        common::log(m, &mut self.calls, line);
        ret
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let dir = daggerfall::exe::Image::path().parent().unwrap().join("ARENA2");
    let fonts: Vec<Vec<u8>> = (0..5).map(|i| std::fs::read(dir.join(format!("FONT{i:04}.FNT"))).unwrap()).collect();
    let files: Vec<Vec<u8>> = FILES.iter().map(|f| std::fs::read(dir.join(f.0.to_uppercase())).unwrap()).collect();
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut m = Machine::new(&img);
    m.mem.copy_from_slice(&base.mem);
    m.dpmi_top = base.dpmi_top;
    let mut cases = 0;
    for line in common::vectors("optscreens.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let a: Vec<u32> = f[0].split(' ').skip(1).map(hex).collect();
        let (n, seed, addr, eax, edx) = (a[0], a[1] as u64, a[2], a[3], a[4]);
        put(&mut m, SCREEN, &common::fill(seed ^ 1, 64000));
        put(&mut m, SAVED, &common::fill(seed ^ 3, 64000));
        put(&mut m, 0x1FF_0000, &common::fill(seed ^ 0x7f7f, 0x10000));
        put(&mut m, KEYS, &[0; 0x100]);
        put(&mut m, 0x19_0484, &[0; 0x100]);
        for (k, file) in FILES.iter().enumerate() {
            put(&mut m, file.1, &files[k]);
        }
        put(&mut m, SET, &common::fill(seed ^ 2, 0x10));
        for i in 0..200 {
            m.w32(0x14_2950 + 4 * i, 320 * i);
        }
        m.w32(0x14_2930, 320);
        for (i, v) in [0u32, 0, 319, 199].iter().enumerate() {
            m.w32(0x14_2940 + 4 * i as u32, *v);
        }
        daggerfall::screen::font_reset(&mut m);
        for (i, font) in fonts.iter().enumerate() {
            let fa = FONTBASE + i as u32 * 0x4000;
            put(&mut m, fa, font);
            m.w32(daggerfall::screen::FONTS + 4 * i as u32, fa);
        }
        daggerfall::screen::font_select(&mut m, 4);
        let mut h = Rec { calls: Vec::new(), mouse: Vec::new(), keys: Vec::new(), frames: 0, sens: (0, 0), nofile: String::new() };
        for wr in f[1].split(' ') {
            let p: Vec<&str> = wr.split(':').collect();
            if p[0] == "nofile" {
                h.nofile = p[1].to_string();
                continue;
            }
            if p[0] == "ce8a0" {
                h.sens = (hex(p[1]) as u8, hex(p[2]) as u8);
                continue;
            }
            let (wa, size, v) = (hex(p[0]), p[1].parse::<u32>().unwrap(), hex(p[2]));
            for k in 0..size {
                m.w8(wa + k, (v >> (8 * k)) as u8);
            }
        }
        if f[2] != "-" {
            for t in f[2].split(' ') {
                let v: Vec<u32> = t.split(',').map(hex).collect();
                h.mouse.push((v[0] as u8, v[1] as u16, v[2] as u16));
            }
        }
        if f[3] != "-" {
            for t in f[3].split(' ') {
                h.keys.push(if t == "-" {
                    None
                } else {
                    let v: Vec<u32> = t.split(',').map(hex).collect();
                    Some((v[0], v[1] as u8))
                });
            }
        }
        let got = common::run(&mut m, |m| optscreens::run(m, &mut h, addr, eax, edx));
        let result = match got {
            Some(_) if VOID.contains(&addr) => "ok".to_string(),
            Some(v) => format!("ok {v:x}"),
            None if m.bounded() => "bound".into(),
            None if m.latched() => "fault".into(),
            None => "stop".into(),
        };
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, f[4], "calls, case {n}: {}", f[0]);
        assert_eq!(result, f[5], "result, case {n}: {}", f[0]);
        let dig = [
            fnv(&m.mem[SCREEN as usize..SCREEN as usize + 64000]),
            fnv(&m.mem[0x17_0000..0x1B_0000]),
            fnv(&m.mem[0x12_B500..0x12_B510]),
            fnv(&m.mem[KEYS as usize..KEYS as usize + 0x100]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
            fnv(&m.mem[0x12_DA00..0x12_DB00]),
            fnv(&m.mem[0x15_2A00..0x15_2A40]),
            fnv(&m.mem[SET as usize..SET as usize + 0x10]),
        ];
        let want: Vec<&str> = f[6].split(' ').collect();
        assert_eq!(want.len(), dig.len(), "digests, case {n}");
        for (i, (g, w)) in dig.iter().zip(want.iter()).enumerate() {
            assert_eq!(&format!("{g:08x}"), w, "digest {i}, case {n}: {}", f[0]);
        }
        cases += 1;
    }
    assert_eq!(cases, 1500);
}
