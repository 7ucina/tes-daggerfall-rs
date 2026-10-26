//! question.c, the class questionnaire (51026 with 51490, 516FD, 5175B,
//! 5183B, 51991, 51A5A), against the original (harness/gen_question.py):
//! record 9000's questions laid out and the scrolls drawn for real; the
//! whole screen, DGROUP, the work area, the heap, the class record and
//! the scrolls compared, and every hook call.
use daggerfall::machine::Machine;
use daggerfall::question::{self, QuestionHooks};
use daggerfall::text::{self, TextHooks};
mod common;
use common::{fnv, hex};

const SCREEN: u32 = 0x1E0_0000;
const WORK: u32 = 0x1E1_0000;
const SCRL: u32 = 0x1E2_0000;
const FONTBASE: u32 = 0x1E4_0000;
const CLASSREC: u32 = 0x1E6_0000;
const NAME: u32 = 0x1E6_1000;
const PATHED: u32 = NAME + 0x100;
const ARGS: u32 = 0x1E6_2000;
const KEYS: u32 = 0x14_2308;
const KEY_ORDER: [u32; 5] = [0x1E, 0x30, 0x2E, 0x48, 0x50];

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

struct Rec {
    calls: Vec<String>,
    script: Vec<(u8, u16, u16, [u8; 5])>,
    yes: u32,
}

impl Rec {
    fn log(&mut self, m: &Machine, s: String) {
        common::log(m, &mut self.calls, s);
    }
}

impl TextHooks for Rec {
    fn quest_symbol(&mut self, m: &mut Machine, name: u32, _: u32, _: u32) -> Option<u32> {
        self.log(m, format!("unexpected 2ce9e {name:x}"));
        Some(0)
    }
    fn building_npc(&mut self, _: &mut Machine, _: u32) -> u32 {
        0
    }
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.log(m, format!("E {msg:x}"));
    }
}

impl daggerfall::archive::ArchiveHooks for Rec {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.log(m, format!("E {msg:x}"));
    }
}

impl QuestionHooks for Rec {
    fn load_file(&mut self, m: &mut Machine, name: u32, dest: u32) -> Option<u32> {
        let mut path = b"ARENA2\\".to_vec();
        let mut p = name;
        while m.r8(p) != 0 && path.len() < 0x48 {
            path.push(m.r8(p));
            p += 1;
        }
        path.push(0);
        put(m, PATHED, &path);
        daggerfall::disk::load_file(m, self, PATHED, dest)
    }
    fn flip(&mut self, m: &mut Machine, line: u32) {
        let s = m.r32(0x14_3550);
        self.log(m, format!("V {s:x} {line:x}"));
    }
    fn mouse(&mut self, m: &mut Machine) -> bool {
        if self.script.is_empty() {
            return false;
        }
        let (b, x, y, keys) = self.script.remove(0);
        self.log(m, "P".to_string());
        m.w8(0x12_AC00, b);
        m.w16(0x12_AC04, x);
        m.w16(0x12_AC06, y);
        for (k, v) in KEY_ORDER.iter().zip(keys) {
            m.w8(KEYS + k, v);
        }
        true
    }
    fn cursor(&mut self, m: &mut Machine, x: i32, y: i32) {
        self.log(m, format!("C {:x} {:x}", x as u32, y as u32));
    }
    fn hide_mouse(&mut self, m: &mut Machine) {
        self.log(m, "H".to_string());
    }
    fn show_mouse(&mut self, m: &mut Machine) {
        self.log(m, "S".to_string());
    }
    fn keys(&mut self, m: &mut Machine) {
        self.log(m, "K 0".to_string());
    }
    fn palette(&mut self, m: &mut Machine, pal: u32) {
        self.log(m, format!("pal {pal:x}"));
    }
    fn colours(&mut self, m: &mut Machine, rgb: [u8; 3], first: u32, n: u32) {
        self.log(m, format!("col {:02x}{:02x}{:02x} {first:x} {n:x}", rgb[0], rgb[1], rgb[2]));
    }
    fn restore_palette(&mut self, m: &mut Machine) {
        self.log(m, "R".to_string());
    }
    fn clear(&mut self, m: &mut Machine) {
        self.log(m, "Z 0".to_string());
    }
    fn sound(&mut self, m: &mut Machine, n: u32) {
        self.log(m, format!("D {n:x}"));
    }
    fn film(&mut self, m: &mut Machine, name: u32) {
        self.log(m, format!("F {name:x}"));
    }
    fn confirm(&mut self, m: &mut Machine, id: u32) -> u32 {
        let v = self.yes;
        self.log(m, format!("Y {:x} {v:x}", id & 0xFFFF));
        v
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let dir = daggerfall::exe::Image::path().parent().unwrap().join("ARENA2");
    let fonts: Vec<Vec<u8>> = (0..5).map(|i| std::fs::read(dir.join(format!("FONT{i:04}.FNT"))).unwrap()).collect();
    let scrls: Vec<Vec<u8>> = (0..2).map(|i| std::fs::read(dir.join(format!("SCRL0{i}I0.GFX"))).unwrap()).collect();
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap();
    let mut m = base.m;
    put(&mut m, NAME, b"ARENA2\\TEXT.RSC\0");
    let fd = daggerfall::clib::open(&mut m, NAME, 0x200, 0);
    m.w32(text::RSC_HANDLE, fd);
    let mut counts = std::collections::BTreeMap::<String, u32>::new();
    let mut cases = 0;
    for line in common::vectors("question.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = f[0].split(' ').collect();
        let (n, seed, font, kind) = (head[1], hex(head[2]) as u64, head[3].parse::<u32>().unwrap(), head[4]);
        put(&mut m, SCREEN, &common::fill(seed ^ 1, 64000));
        put(&mut m, WORK, &common::fill(seed ^ 2, 0x1_0000));
        put(&mut m, CLASSREC, &common::fill(seed ^ 3, 0x100));
        put(&mut m, KEYS, &[0; 0x100]);
        for i in 0..200 {
            m.w32(0x14_2950 + 4 * i, 320 * i);
        }
        m.w32(0x14_2930, 320);
        for (i, v) in [0u32, 0, 319, 199].iter().enumerate() {
            m.w32(0x14_2940 + 4 * i as u32, *v);
        }
        daggerfall::screen::font_reset(&mut m);
        for (i, ft) in fonts.iter().enumerate() {
            let fa = FONTBASE + i as u32 * 0x4000;
            put(&mut m, fa, ft);
            m.w32(daggerfall::screen::FONTS + 4 * i as u32, fa);
        }
        daggerfall::screen::font_select(&mut m, font);
        m.w32(0x14_3550, SCREEN);
        m.w32(0x19_5C44, WORK);
        m.w32(0x19_5BEC, CLASSREC);
        for (i, s) in scrls.iter().enumerate() {
            let at = SCRL + 0x1_0000 * i as u32;
            m.mem[at as usize..at as usize + 0x1_0000].fill(0);
            put(&mut m, at, s);
        }
        m.w32(ARGS, SCRL);
        m.w32(ARGS + 4, SCRL + 0x1_0000);
        if f[1] != "-" {
            for wr in f[1].split(' ') {
                let p: Vec<&str> = wr.split(':').collect();
                let (wa, size, v) = (hex(p[0]), p[1].parse::<u32>().unwrap(), hex(p[2]));
                for k in 0..size {
                    m.w8(wa + k, (v >> (8 * k)) as u8);
                }
            }
        }
        let mut h = Rec { calls: Vec::new(), script: Vec::new(), yes: 0 };
        let scrolls = [SCRL, SCRL + 0x1_0000];
        m.exit_code = None;
        let got: Option<u32> = match kind {
            "page" => common::run(&mut m, |m| question::page(m, &mut h, scrolls)).map(|()| 0),
            "roll" => {
                let dir = hex(f[2]);
                common::run(&mut m, |m| m.guard(|m| question::show(m, &mut h, scrolls, dir)).flatten()).map(|()| 0)
            }
            "chosen" => common::run(&mut m, |m| Some(question::chosen(m))),
            "class" => common::run(&mut m, |m| m.guard(|m| question::class_of(m, &mut h)).flatten()),
            _ => {
                let mut a = f[2].split(' ');
                h.yes = hex(a.next().unwrap());
                for st in a {
                    let p: Vec<&str> = st.split(',').collect();
                    let mut keys = [0u8; 5];
                    for (i, c) in p[3].chars().enumerate() {
                        keys[i] = c.to_digit(16).unwrap() as u8;
                    }
                    h.script.push((hex(p[0]) as u8, hex(p[1]) as u16, hex(p[2]) as u16, keys));
                }
                common::run(&mut m, |m| question::run(m, &mut h))
            }
        };
        let result = match got {
            Some(_) => "ok",
            None if m.exit_code.is_some() => "exit",
            None if m.latched() => "fault",
            None => "stop",
        };
        let want: Vec<&str> = f[4].split(' ').collect();
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(result, want[0], "result, case {n}: {}", f[0]);
        assert_eq!(calls, f[3], "calls, case {n}: {}", f[0]);
        if result == "ok" && matches!(kind, "chosen" | "class" | "run") {
            assert_eq!(format!("{:x}", got.unwrap()), want[1], "returned, case {n}: {}", f[0]);
        }
        let dig = [
            fnv(&m.mem[SCREEN as usize..SCREEN as usize + 64000]),
            fnv(&m.mem[0x17_0000..0x1B_4000]),
            fnv(&m.mem[WORK as usize..WORK as usize + 0x1_0000]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
            fnv(&m.mem[CLASSREC as usize..CLASSREC as usize + 0x100]),
            fnv(&m.mem[SCRL as usize..SCRL as usize + 0x2_0000]),
            fnv(&m.mem[0x12_B500..0x12_B510]),
            fnv(&m.mem[0x14_7960..0x14_7970]),
        ];
        let wd: Vec<&str> = f[5].split(' ').collect();
        for (i, (g, w)) in dig.iter().zip(wd.iter()).enumerate() {
            assert_eq!(&format!("{g:08x}"), w, "digest {i}, case {n}: {}", f[0]);
        }
        *counts.entry(format!("{kind} {result}")).or_default() += 1;
        cases += 1;
    }
    eprintln!("{counts:?}");
    assert_eq!(cases, 900);
}
