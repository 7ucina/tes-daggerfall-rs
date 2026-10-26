//! intro.c's new game 3A3CE, support.c's key menu 7CF6D and the yes/no
//! box 3B0B4 against the original (harness/gen_intro.py): the real art
//! (the CD's ARENA2: pick03i0.img and map100i0.img are only there) and
//! fonts, the whole screen, DGROUP, the heap, the player and the class
//! compared, and every hook call.
use daggerfall::intro::{self, IntroHooks};
use daggerfall::machine::Machine;
mod common;
use common::{fnv, hex};

const SCREEN: u32 = 0x1E0_0000;
const WORK: u32 = 0x1E1_0000;
const FONTBASE: u32 = 0x1E4_0000;
const PLAYER: u32 = 0x1E6_0000;
const CLASSREC: u32 = 0x1E6_1000;
const NAME: u32 = 0x1E6_2000;
const TABLE: u32 = 0x1E6_3000;
const PATHED: u32 = NAME + 0x100;

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

#[derive(Default)]
struct Rec {
    calls: Vec<String>,
    script: Vec<(u8, u16, u16)>,
    keys: Vec<u32>,
    answers: std::collections::BTreeMap<char, Vec<u32>>,
}

impl Rec {
    fn log(&mut self, m: &Machine, s: String) {
        common::log(m, &mut self.calls, s);
    }
    fn answer(&mut self, tag: char, default: u32) -> u32 {
        match self.answers.get_mut(&tag) {
            Some(q) if !q.is_empty() => q.remove(0),
            _ => default,
        }
    }
}

impl daggerfall::archive::ArchiveHooks for Rec {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.log(m, format!("E {msg:x}"));
    }
}

impl IntroHooks for Rec {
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
    fn flip(&mut self, m: &mut Machine, file: u32, line: u32) {
        self.log(m, format!("V {file:x} {line:x}"));
    }
    fn vga_clear(&mut self, m: &mut Machine, line: u32) {
        self.log(m, format!("Y {line:x}"));
    }
    fn mouse(&mut self, m: &mut Machine) -> bool {
        if self.script.is_empty() {
            return false;
        }
        let (b, x, y) = self.script.remove(0);
        self.log(m, "P".to_string());
        m.w8(0x12_AC00, b);
        m.w16(0x12_AC04, x);
        m.w16(0x12_AC06, y);
        true
    }
    fn cursor(&mut self, m: &mut Machine, x: i32, y: i32) {
        self.log(m, format!("C {:x} {:x}", x as u32, y as u32));
    }
    fn key(&mut self, m: &mut Machine) -> u8 {
        let v = if self.keys.is_empty() { 0 } else { self.keys.remove(0) };
        self.log(m, format!("K {v:x}"));
        v as u8
    }
    fn palette(&mut self, m: &mut Machine, pal: u32) {
        self.log(m, format!("L {pal:x}"));
    }
    fn colours(&mut self, m: &mut Machine, rgb: u32, first: u32, n: u32) {
        self.log(m, format!("A {rgb:x} {first:x} {n:x}"));
    }
    fn clear(&mut self, m: &mut Machine) {
        self.log(m, "Z".to_string());
    }
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> Option<u32> {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        let into = |s: &mut Self, m: &mut Machine, tag: char, at: u32| {
            let v = s.answer(tag, 0);
            if v != 0 {
                m.w8(at, v as u8);
            }
        };
        match addr {
            0x4_FF57 => self.log(m, format!("Q {:x}", a(0))),
            0x4_FF2E => self.log(m, "B".to_string()),
            0x7_B222 => {
                self.log(m, format!("G {:x}", a(0)));
                into(self, m, 'g', intro::LOAD_BACK);
            }
            0x4_25F2 => {
                self.log(m, "I".to_string());
                // a frame's input answers only a box waiting for one
                if m.r8(intro::ANSWER) == 0 {
                    into(self, m, 'i', intro::ANSWER);
                }
            }
            0x3_F358 => self.log(m, "R".to_string()),
            0x3_F09F => {
                self.log(m, format!("M {:x} {:x}", a(0), a(1)));
                into(self, m, 'm', intro::ANSWER);
            }
            0x6_998C => self.log(m, format!("D {:x}", a(0))),
            0x7_D3CA => self.log(m, format!("U {:x}", a(0))),
            0x5_2DC3 => self.log(m, "X".to_string()),
            0x2_45EF => self.log(m, format!("F {:x} {:x}", a(0), a(1))),
            0x7_D5D9 | 0x5_1026 | 0x9_063D => {
                let (tag, d) = match addr {
                    0x7_D5D9 => ('W', u32::MAX),
                    0x5_1026 => ('J', u32::MAX),
                    _ => ('H', 0),
                };
                let v = self.answer(tag.to_ascii_lowercase(), d);
                self.log(m, format!("{tag} {v:x}"));
                return Some(v);
            }
            0x3_AF3F => self.log(m, "a".to_string()),
            0x3_B1D6 => self.log(m, "b".to_string()),
            0x5_0220 => self.log(m, "c".to_string()),
            0x4_F4B7 => self.log(m, "d".to_string()),
            0x4_BCFA => self.log(m, "e".to_string()),
            _ => self.log(m, format!("unexpected {addr:x}")),
        }
        Some(0)
    }
}

fn mouse_states(s: &str) -> Vec<(u8, u16, u16)> {
    s.split(' ')
        .filter(|t| !t.is_empty() && *t != "-")
        .map(|t| {
            let p: Vec<&str> = t.split(',').collect();
            (hex(p[0]) as u8, hex(p[1]) as u16, hex(p[2]) as u16)
        })
        .collect()
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let dir = daggerfall::exe::Image::path().parent().unwrap().join("ARENA2");
    // the CD's directory (the model's C:\ARENA2)
    let cd = daggerfall::exe::Image::path().parent().unwrap().parent().unwrap().join("arena2");
    if !cd.join("PICK03I0.IMG").exists() {
        eprintln!("no CD directory {}: skipped", cd.display());
        return;
    }
    let fonts: Vec<Vec<u8>> = (0..5).map(|i| std::fs::read(dir.join(format!("FONT{i:04}.FNT"))).unwrap()).collect();
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap();
    let mut m = base.m;
    let mut counts = std::collections::BTreeMap::<String, u32>::new();
    let mut cases = 0;
    for line in common::vectors("intro.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = f[0].split(' ').collect();
        let (n, seed, font, kind) = (head[1], hex(head[2]) as u64, head[3].parse::<u32>().unwrap(), head[4]);
        put(&mut m, SCREEN, &common::fill(seed ^ 1, 64000));
        put(&mut m, WORK, &common::fill(seed ^ 2, 0x10400));
        put(&mut m, PLAYER, &common::fill(seed ^ 3, 0x300));
        put(&mut m, CLASSREC, &common::fill(seed ^ 4, 0x100));
        put(&mut m, TABLE, &common::fill(seed ^ 5, 0x200));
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
        m.w32(intro::PLAYER, PLAYER);
        m.w32(intro::CLASS, CLASSREC);
        m.w32(0x19_5C44, WORK);
        if f[1] != "-" {
            for wr in f[1].split(' ') {
                let p: Vec<&str> = wr.split(':').collect();
                let (wa, size, v) = (hex(p[0]), p[1].parse::<u32>().unwrap(), hex(p[2]));
                for k in 0..size {
                    m.w8(wa + k, (v >> (8 * k)) as u8);
                }
            }
        }
        let mut h = Rec::default();
        m.exit_code = None;
        let parts: Vec<&str> = f[2].split(" / ").collect();
        let lead: Vec<&str> = parts[0].splitn(if kind == "yesno" { 7 } else { 3 }, ' ').collect();
        h.keys = parts[1].split(' ').filter(|t| !t.is_empty() && *t != "-").map(hex).collect();
        for t in parts[2].split(' ').filter(|t| !t.is_empty() && *t != "-") {
            let (tag, v) = t.split_once(':').unwrap();
            h.answers.entry(tag.chars().next().unwrap()).or_default().push(hex(v));
        }
        let got: Option<u32> = match kind {
            "key" => {
                h.script = mouse_states(lead.get(2).copied().unwrap_or(""));
                let (table, nk) = (hex(lead[0]), hex(lead[1]));
                common::run(&mut m, |m| m.guard(|m| intro::menu_key(m, &mut h, table, nk)).flatten()).map(|v| v as u32)
            }
            "yesno" => {
                h.script = mouse_states(lead.get(6).copied().unwrap_or(""));
                let v: Vec<u32> = lead[..6].iter().map(|t| hex(t)).collect();
                common::run(&mut m, |m| {
                    m.guard(|m| intro::yes_no(m, &mut h, v[0], v[1] as u8, v[2] as u8, v[3], v[4] as u8, v[5] as u8))
                        .flatten()
                })
            }
            _ => {
                h.script = mouse_states(lead.get(2).copied().unwrap_or(""));
                common::run(&mut m, |m| m.guard(|m| intro::new_game(m, &mut h)).flatten()).map(|()| 0)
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
        if result == "ok" && kind != "new" {
            assert_eq!(format!("{:x}", got.unwrap()), want[1], "returned, case {n}: {}", f[0]);
        }
        let dig = [
            fnv(&m.mem[SCREEN as usize..SCREEN as usize + 64000]),
            fnv(&m.mem[0x17_0000..0x1B_4000]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
            fnv(&m.mem[PLAYER as usize..PLAYER as usize + 0x300]),
            fnv(&m.mem[CLASSREC as usize..CLASSREC as usize + 0x100]),
            fnv(&m.mem[0x12_B500..0x12_B510]),
            fnv(&m.mem[0x14_7960..0x14_7970]),
            fnv(&m.mem[WORK as usize..WORK as usize + 0x1_0400]),
            fnv(&m.mem[TABLE as usize..TABLE as usize + 0x200]),
        ];
        let wd: Vec<&str> = f[5].split(' ').collect();
        for (i, (g, w)) in dig.iter().zip(wd.iter()).enumerate() {
            assert_eq!(&format!("{g:08x}"), w, "digest {i}, case {n}: {}", f[0]);
        }
        *counts.entry(format!("{kind} {result}")).or_default() += 1;
        cases += 1;
    }
    eprintln!("{counts:?}");
    assert!(cases > 0);
}
