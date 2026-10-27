//! custom.c's screens (52DC3 with 53494, 537B6, the name entry 53A89 and
//! the help menu 53DA9) against the original (harness/gen_customclass.py):
//! drawing for real over the real art and fonts; the whole screen,
//! DGROUP, the heap, the player, the class and the pictures compared, and
//! every hook call.
use std::collections::VecDeque;

use daggerfall::custom::CustomHooks;
use daggerfall::customclass::{self, ClassHooks};
use daggerfall::machine::Machine;
mod common;
use common::{fnv, hex};

const SCREEN: u32 = 0x1E0_0000;
const BACK: u32 = 0x1E1_0000;
const PICS: u32 = 0x1E2_0000;
const PICS_SIZE: usize = 0x2_0000;
const FONTBASE: u32 = 0x1E4_0000;
const PLAYER: u32 = 0x1E6_0000;
const CLASSREC: u32 = 0x1E6_1000;
const NAME: u32 = 0x1E6_2000;
const PATHED: u32 = NAME + 0x100;
const ARTS: [(&str, u32); 5] = [
    ("CUST08I0.IMG", 0),
    ("CUST09I0.IMG", 0x2000),
    ("CUST03I0.IMG", 0x3000),
    ("CUST01I0.IMG", 0x8000),
    ("CUST02I0.IMG", 0x1_4000),
];
const TABLES: [(u32, u32); 4] = [(0x18_54F4, 0x1C), (0x18_565C, 6), (0x18_56A4, 3), (0x18_5644, 2)];

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

#[derive(Default)]
struct Rec {
    calls: Vec<String>,
    script: VecDeque<(u8, u16, u16)>,
    field: VecDeque<u32>,
    polls: VecDeque<u32>,
    field_buf: u32,
}

impl Rec {
    fn log(&mut self, m: &Machine, s: String) {
        common::log(m, &mut self.calls, s);
    }
}

impl daggerfall::archive::ArchiveHooks for Rec {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.log(m, format!("E {msg:x}"));
    }
}

impl CustomHooks for Rec {
    fn message(&mut self, m: &mut Machine, id: u32, kind: u32) {
        self.log(m, format!("M {id:x} {kind:x}"));
    }
    fn open_menu(&mut self, m: &mut Machine, list: u32) {
        self.log(m, format!("L {list:x}"));
    }
    fn poll_menu(&mut self, m: &mut Machine) -> u32 {
        let v = self.polls.pop_front().unwrap_or(0xFFFF_FFFF);
        self.log(m, format!("Q {v:x}"));
        v
    }
    fn frame(&mut self, m: &mut Machine) -> Option<()> {
        self.log(m, "I".to_string());
        if m.faulted() || m.stopped() {
            None
        } else {
            Some(())
        }
    }
    fn input(&mut self, m: &mut Machine, addr: u32, _args: &[u32]) -> u32 {
        self.log(m, format!("unexpected {addr:x}"));
        0
    }
    fn mouse(&mut self, m: &mut Machine) {
        match self.script.pop_front() {
            Some((b, x, y)) => {
                self.log(m, "P".to_string());
                m.w8(0x12_AC00, b);
                m.w16(0x12_AC04, x);
                m.w16(0x12_AC06, y);
                m.w32(0x46C, m.r32(0x46C).wrapping_add(7));
            }
            None => {
                // the original's stub stops here; the buttons let go so the
                // port's waits for a release end (undone with the stop)
                m.bound_stop();
                m.w8(0x12_AC00, 0);
            }
        }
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
    fn font(&mut self, m: &mut Machine, n: u32) {
        daggerfall::screen::font_select(m, n);
    }
    fn blit(&mut self, m: &mut Machine, x: u32, y: u32, w: u32, h: u32, src: u32) {
        let _ = daggerfall::screen::blit(m, x as i32, y as i32, w as i32, h as i32, src);
    }
    fn blit_keyed(&mut self, m: &mut Machine, x: u32, y: u32, w: u32, h: u32, src: u32) {
        let _ = daggerfall::screen::picture(m, x as i32, y as i32, w as i32, h as i32, src);
    }
    fn text(&mut self, m: &mut Machine, s: u32, x: i32, y: i32) {
        let _ = daggerfall::screen::text_in(m, s, x, y, 0x91, 0x8D);
    }
    fn present(&mut self, m: &mut Machine) {
        self.log(m, "R".to_string());
    }
    fn load_file(&mut self, m: &mut Machine, name: u32, dest: u32) -> u32 {
        let mut path = b"ARENA2\\".to_vec();
        let mut p = name;
        while m.r8(p) != 0 && path.len() < 0x48 {
            path.push(m.r8(p));
            p += 1;
        }
        path.push(0);
        put(m, PATHED, &path);
        daggerfall::disk::load_file(m, self, PATHED, dest).unwrap_or(0)
    }
    fn save_class(&mut self, m: &mut Machine) {
        self.log(m, "W".to_string());
    }
    fn sound(&mut self, m: &mut Machine, n: u32) {
        self.log(m, format!("D {n:x}"));
    }
    fn flip(&mut self, m: &mut Machine, _src: u32, line: u32) {
        self.log(m, format!("V {:x} {line:x}", customclass::CUSTOM_FILE));
    }
}

impl ClassHooks for Rec {
    fn play(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32) {
        self.log(m, format!("X {sound:x} {source:x} {volume:x}"));
    }
    fn field_open(&mut self, m: &mut Machine, buf: u32, n: u32) {
        self.field_buf = buf;
        self.log(m, format!("O {buf:x} {n:x}"));
    }
    fn field_frame(&mut self, m: &mut Machine) -> Option<u32> {
        let v = self.field.pop_front().unwrap_or(0);
        if v != 0 {
            put(m, self.field_buf, b"Ab\0");
        }
        self.log(m, format!("T {v:x}"));
        Some(v)
    }
    fn handler(&mut self, m: &mut Machine, addr: u32) {
        self.log(m, format!("unexpected handler {addr:x}"));
    }
}

fn mouse_states(s: &str) -> VecDeque<(u8, u16, u16)> {
    s.split(' ')
        .filter(|t| !t.is_empty())
        .map(|t| {
            let p: Vec<&str> = t.split(',').collect();
            (hex(p[0]) as u8, hex(p[1]) as u16, hex(p[2]) as u16)
        })
        .collect()
}

fn values(s: &str) -> VecDeque<u32> {
    s.split(' ').filter(|t| !t.is_empty()).map(hex).collect()
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let dir = daggerfall::exe::Image::path().parent().unwrap().join("ARENA2");
    let read = |n: &str| std::fs::read(dir.join(n)).unwrap();
    let fonts: Vec<Vec<u8>> = (0..5).map(|i| read(&format!("FONT{i:04}.FNT"))).collect();
    let arts: Vec<Vec<u8>> = ARTS.iter().map(|(n, _)| read(n)).collect();
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap();
    let mut m = base.m;
    let tables: Vec<Vec<u8>> =
        TABLES.iter().map(|&(a, n)| m.mem[a as usize..(a + n * 12) as usize].to_vec()).collect();
    let mut counts = std::collections::BTreeMap::<String, u32>::new();
    let mut cases = 0;
    for line in common::vectors("customclass.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = f[0].split(' ').collect();
        let (n, seed, font, kind) = (head[1], hex(head[2]) as u64, head[3].parse::<u32>().unwrap(), head[4]);
        put(&mut m, SCREEN, &common::fill(seed ^ 1, 64000));
        put(&mut m, BACK, &common::fill(seed ^ 2, 64000));
        put(&mut m, PLAYER, &common::fill(seed ^ 3, 0x300));
        put(&mut m, CLASSREC, &common::fill(seed ^ 4, 0x100));
        put(&mut m, PICS, &common::fill(seed ^ 5, PICS_SIZE));
        for ((_, at), b) in ARTS.iter().zip(arts.iter()) {
            put(&mut m, PICS + at, b);
        }
        for (&(a, _), t) in TABLES.iter().zip(tables.iter()) {
            put(&mut m, a, t);
        }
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
        m.w32(customclass::PLAYER, PLAYER);
        m.w32(customclass::CLASS, CLASSREC);
        if f[1] != "-" {
            for wr in f[1].split(' ') {
                let p: Vec<&str> = wr.split(':').collect();
                let (wa, size, v) = (hex(p[0]), p[1].parse::<u32>().unwrap(), u128::from_str_radix(p[2], 16).unwrap());
                for k in 0..size {
                    m.w8(wa + k, (v >> (8 * k)) as u8);
                }
            }
        }
        if std::env::var_os("CASE_TRACE").is_some() {
            eprintln!("case {n} {kind}");
        }
        let mut h = Rec::default();
        m.exit_code = None;
        let arg = f[2];
        let got: Option<()> = match kind {
            "main" => {
                let names = hex(arg) as u16 != 0;
                common::run(&mut m, |m| m.guard(|m| customclass::main_page(m, &mut h, names)).flatten())
            }
            "reps" => common::run(&mut m, |m| m.guard(|m| customclass::reputations(m, &mut h)).flatten()),
            _ => {
                let p: Vec<&str> = arg.split('/').map(str::trim).collect();
                h.script = mouse_states(p[0]);
                h.field = values(p[1]);
                h.polls = values(p[2]);
                match kind {
                    "name" => common::run(&mut m, |m| {
                        m.guard(|m| customclass::name_entry(m, &mut h, CLASSREC + 0x1C, 0xE)).flatten()
                    }),
                    "help" => common::run(&mut m, |m| m.guard(|m| customclass::help(m, &mut h)).flatten()),
                    _ => common::run(&mut m, |m| m.guard(|m| customclass::run(m, &mut h)).flatten()),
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
        let dig = [
            fnv(&m.mem[SCREEN as usize..SCREEN as usize + 64000]),
            fnv(&m.mem[0x17_0000..0x1B_4000]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
            fnv(&m.mem[PLAYER as usize..PLAYER as usize + 0x300]),
            fnv(&m.mem[CLASSREC as usize..CLASSREC as usize + 0x100]),
            fnv(&m.mem[0x12_B500..0x12_B510]),
            fnv(&m.mem[0x14_7960..0x14_7970]),
            fnv(&m.mem[PICS as usize..PICS as usize + PICS_SIZE]),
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
