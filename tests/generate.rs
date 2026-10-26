//! generate.c's screens (9063D with 90C3A, 90FA1, 9117A, 91247, 914C8,
//! 9169B, 91817 and custom.c's name entry 53A89) against the original
//! (harness/gen_generate.py): drawing for real over the real art and
//! fonts; the whole screen, DGROUP, the heap, the player and the class
//! compared, and every hook call.
use daggerfall::generate::{self, GenerateHooks};
use daggerfall::machine::Machine;
use daggerfall::text::TextHooks;
mod common;
use common::{fnv, hex};

const SCREEN: u32 = 0x1E0_0000;
const BACK: u32 = 0x1E1_0000;
const PICS: u32 = 0x1E2_0000;
const FONTBASE: u32 = 0x1E4_0000;
const PLAYER: u32 = 0x1E6_0000;
const CLASSREC: u32 = 0x1E6_1000;
const NAME: u32 = 0x1E6_2000;
const PATHED: u32 = NAME + 0x100;
const WORK: u32 = 0x1E7_0000;
const FACEAT: u32 = PICS;
const CURAT: u32 = PICS + 0x8000;
const SKAT: u32 = PICS + 0x9000;
const REFAT: u32 = PICS + 0xA000;

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

struct Rec {
    calls: Vec<String>,
    script: Vec<(u8, u16, u16)>,
    field: Vec<u32>,
    field_buf: u32,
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

impl GenerateHooks for Rec {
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
    fn mouse(&mut self, m: &mut Machine) -> bool {
        if self.script.is_empty() {
            return false;
        }
        let (b, x, y) = self.script.remove(0);
        self.log(m, "P".to_string());
        m.w8(0x12_AC00, b);
        m.w16(0x12_AC04, x);
        m.w16(0x12_AC06, y);
        m.w32(0x46C, m.r32(0x46C).wrapping_add(7));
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
    fn frame(&mut self, m: &mut Machine) -> Option<()> {
        self.log(m, "I".to_string());
        Some(())
    }
    fn present(&mut self, m: &mut Machine) {
        self.log(m, "R".to_string());
    }
    fn message(&mut self, m: &mut Machine, id: u32, kind: u32) {
        self.log(m, format!("M {id:x} {kind:x}"));
    }
    fn notice(&mut self, m: &mut Machine, id: u32, kind: u32) {
        self.log(m, format!("N {id:x} {kind:x}"));
    }
    fn field_open(&mut self, m: &mut Machine, buf: u32, n: u32) {
        self.field_buf = buf;
        self.log(m, format!("O {buf:x} {n:x}"));
    }
    fn field_frame(&mut self, m: &mut Machine) -> Option<u32> {
        let v = if self.field.is_empty() { 0 } else { self.field.remove(0) };
        if v != 0 {
            put(m, self.field_buf, b"Ab\0");
        }
        self.log(m, format!("T {v:x}"));
        Some(v)
    }
    fn sound(&mut self, m: &mut Machine, n: u32) {
        self.log(m, format!("D {n:x}"));
    }
}

fn mouse_states(s: &str) -> Vec<(u8, u16, u16)> {
    s.split(' ')
        .filter(|t| !t.is_empty())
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
    let read = |n: &str| std::fs::read(dir.join(n)).unwrap();
    let fonts: Vec<Vec<u8>> = (0..5).map(|i| read(&format!("FONT{i:04}.FNT"))).collect();
    let mut faces: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.to_uppercase().starts_with("FACE") && n.to_uppercase() != "FACES.CIF")
        .collect();
    faces.sort();
    let (cust09, char03, char05) = (read("CUST09I0.IMG"), read("CHAR03I1.IMG"), read("CHAR05I1.IMG"));
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap();
    let mut m = base.m;
    let table: Vec<u8> = m.mem[0x18_801C..0x18_801C + 0x28 * 12].to_vec();
    let mut counts = std::collections::BTreeMap::<String, u32>::new();
    let mut cases = 0;
    for line in common::vectors("generate.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = f[0].split(' ').collect();
        let (n, seed, font, kind) = (head[1], hex(head[2]) as u64, head[3].parse::<u32>().unwrap(), head[4]);
        put(&mut m, SCREEN, &common::fill(seed ^ 1, 64000));
        put(&mut m, BACK, &common::fill(seed ^ 2, 64000));
        put(&mut m, PLAYER, &common::fill(seed ^ 3, 0x300));
        put(&mut m, CLASSREC, &common::fill(seed ^ 4, 0x100));
        m.mem[WORK as usize..WORK as usize + 0x1_0000].fill(0);
        put(&mut m, 0x18_801C, &table);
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
        m.w32(generate::PLAYER, PLAYER);
        m.w32(generate::CLASS, CLASSREC);
        m.w32(0x19_5C44, WORK);
        // the generator's rng picks the face file before the pokes; it's
        // recovered from the faces' bytes it leaves: try each
        let _ = &faces;
        if f[1] != "-" {
            for wr in f[1].split(' ') {
                let p: Vec<&str> = wr.split(':').collect();
                let (wa, size, v) = (hex(p[0]), p[1].parse::<u32>().unwrap(), hex(p[2]));
                for k in 0..size {
                    m.w8(wa + k, (v >> (8 * k)) as u8);
                }
            }
        }
        let fname = head[5];
        let fb = read(fname);
        m.mem[FACEAT as usize..FACEAT as usize + 0x8000].fill(0);
        put(&mut m, FACEAT, &fb);
        for (at, b, size) in [(CURAT, &cust09, 0x1000), (SKAT, &char03, 0x1000), (REFAT, &char05, 0x3000)] {
            m.mem[at as usize..at as usize + size].fill(0);
            put(&mut m, at, b);
        }
        let mut h = Rec { calls: Vec::new(), script: Vec::new(), field: Vec::new(), field_buf: 0 };
        m.exit_code = None;
        let arg = f[2];
        let got: Option<u32> = match kind {
            "face" => common::run(&mut m, |m| m.guard(generate::face).flatten()).map(|()| 0),
            "attrs" => common::run(&mut m, |m| m.guard(|m| generate::attributes(m, &mut h)).flatten()).map(|()| 0),
            "skills" => common::run(&mut m, |m| m.guard(generate::skills).flatten()).map(|()| 0),
            "frame" => {
                h.script = mouse_states(arg);
                common::run(&mut m, |m| m.guard(|m| generate::frame(m, &mut h)).flatten())
            }
            "select" => common::run(&mut m, |m| {
                generate::select_skill(m, hex(arg));
                Some(0)
            }),
            "step" => common::run(&mut m, |m| {
                generate::step_skill(m, hex(arg));
                Some(0)
            }),
            "buttons" => {
                let mut a = arg.splitn(3, ' ');
                let first = hex(a.next().unwrap()) as i32;
                let last = hex(a.next().unwrap()) as i32;
                h.script = mouse_states(a.next().unwrap_or(""));
                common::run(&mut m, |m| m.guard(|m| generate::buttons(m, &mut h, first, last)).flatten())
            }
            _ => {
                let p: Vec<&str> = arg.split(" / ").collect();
                h.script = mouse_states(p[0]);
                h.field = p[1].split(' ').filter(|t| !t.is_empty()).map(hex).collect();
                if kind == "name" {
                    common::run(&mut m, |m| m.guard(|m| generate::name_entry(m, &mut h, PLAYER, 0x1F)).flatten())
                        .map(|()| 0)
                } else {
                    common::run(&mut m, |m| m.guard(|m| generate::generate(m, &mut h)).flatten())
                }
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
        if result == "ok" && matches!(kind, "frame" | "buttons" | "run") {
            assert_eq!(format!("{:x}", got.unwrap()), want[1], "returned, case {n}: {}", f[0]);
        }
        let dig = [
            fnv(&m.mem[SCREEN as usize..SCREEN as usize + 64000]),
            fnv(&m.mem[0x17_0000..0x1B_4000]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
            fnv(&m.mem[PLAYER as usize..PLAYER as usize + 0x300]),
            fnv(&m.mem[CLASSREC as usize..CLASSREC as usize + 0x100]),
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
