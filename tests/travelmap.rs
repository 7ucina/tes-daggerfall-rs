//! The travel map's whole screen against the original
//! (harness/gen_travelmap.py): the frame 9AC43 with its real drawing -
//! the background, the labels, a region's map (plain with its border or
//! zoomed), the sub-map buttons, the dialog, the name under the mouse,
//! the found place blinking or its cross hairs (XnGine's lines), the
//! find prompt and the buttons; the calls, the screen, DGROUP, the
//! colours, the heap, the lines' deltas and the work buffer compared.
//! Also single lines (1532B4) under random clip rectangles.
use daggerfall::machine::{MEM_TOP, Machine};
use daggerfall::screen;
use daggerfall::travelmap::{self, MapHooks};
use daggerfall::xnline;
mod common;
use common::{fill, fnv, hex};

const SCREEN: u32 = 0x1E0_0000;
const FONTBASE: u32 = 0x1E1_0000;
const BACK: u32 = 0x1E3_0000;
const WHOLE: u32 = 0x1E4_0000;
const FMAP: u32 = 0x1E5_0000;
const MBRD: u32 = 0x1E6_0000;
const LBL0: u32 = 0x1E7_0000;
const LBL1: u32 = 0x1E7_1000;
const STRIP: u32 = 0x1E7_2000;
const BTNS: u32 = 0x1E7_3000;
const DLG: u32 = 0x1E7_4000;
const LOCS: u32 = 0x1E8_0000;
const NAMES: u32 = 0x1E9_0000;
const PLY: u32 = 0x1EA_0000;
const OBJS: u32 = 0x1EB_0000;
const SUBORIG: u32 = 0x1EC_0000;
const WORK: u32 = 0x1ED_0000;

struct Rec {
    calls: Vec<String>,
    open: u32,
    answer: Option<Vec<u8>>,
}

impl MapHooks for Rec {
    fn open(&mut self, m: &mut Machine, forced: u32) -> u32 {
        common::log(m, &mut self.calls, format!("9a993 {forced:x} {:x}", self.open));
        self.open
    }
    fn message(&mut self, m: &mut Machine, id: u32, arg: u32) {
        common::log(m, &mut self.calls, format!("3f09f {id:x} {arg:x}"));
    }
    fn question(&mut self, m: &mut Machine, id: u32) {
        common::log(m, &mut self.calls, format!("7ddc9 {id:x}"));
    }
    fn plan(&mut self, m: &mut Machine) {
        common::log(m, &mut self.calls, "9cc3f".into());
    }
    fn button(&mut self, m: &mut Machine, handler: u32, n: u32) {
        common::log(m, &mut self.calls, format!("h{handler:x} {n:x}"));
    }
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32) {
        common::log(m, &mut self.calls, format!("69938 {sound:x} {source:x} {volume:x}"));
    }
    fn flush(&mut self, m: &mut Machine) {
        common::log(m, &mut self.calls, "142790".into());
    }
    fn field(&mut self, m: &mut Machine, buf: u32, n: u32) {
        common::log(m, &mut self.calls, format!("8c566 {buf:x} {n:x}"));
        if let Some(mut s) = self.answer.clone() {
            s.push(0);
            put(m, buf, &s);
        }
    }
    fn message_box(&mut self, m: &mut Machine, s: u32, kind: u32) {
        common::log(m, &mut self.calls, format!("3ec2a {s:x} {kind:x}"));
    }
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn bytes(s: &str) -> Vec<u8> {
    if s == "-" {
        return Vec::new();
    }
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
}

fn screen_setup(m: &mut Machine, clip: [u32; 4]) {
    for i in 0..200 {
        m.w32(screen::ROWS + 4 * i, 320 * i);
    }
    m.w32(screen::PITCH, 320);
    for (i, v) in clip.iter().enumerate() {
        m.w32(screen::CLIP + 4 * i as u32, *v);
    }
    m.w32(screen::SCREEN, SCREEN);
}

fn result(m: &Machine, got: Option<()>) -> &'static str {
    match got {
        _ if m.bounded() => "bound",
        Some(()) if !m.latched() => "ok",
        _ if m.latched() => "fault",
        _ => "stop",
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let dir = daggerfall::exe::Image::path().parent().unwrap().join("ARENA2");
    let art = |name: &str| std::fs::read(dir.join(name)).unwrap();
    let fonts: Vec<Vec<u8>> = (0..5).map(|i| art(&format!("FONT{i:04}.FNT"))).collect();
    let pics: Vec<(u32, Vec<u8>)> = [
        (BACK, "TRAV0I00.IMG"),
        (WHOLE, "TRAV0I01.IMG"),
        (MBRD, "MBRD00I0.IMG"),
        (LBL0, "TRAV01I0.IMG"),
        (LBL1, "TRAV01I1.IMG"),
        (STRIP, "TRAV0I03.IMG"),
        (BTNS, "TRAVAI05.IMG"),
        (BTNS + 0x200, "TRAVBI05.IMG"),
        (BTNS + 0x400, "TRAVCI05.IMG"),
        (BTNS + 0x600, "TRAVDI05.IMG"),
    ]
    .iter()
    .map(|&(a, n)| (a, art(n)))
    .collect();
    let (tele, trav) = (art("TELE00I0.IMG"), art("TRAV0I04.IMG"));
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut m = Machine::new(&img);
    m.mem.copy_from_slice(&base.mem);
    m.dpmi_top = base.dpmi_top;
    let (mut maps, mut lines) = (0, 0);
    for line in common::vectors("travelmap.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = f[0].split(' ').collect();
        let seed = hex(a[2]) as u64;
        put(&mut m, SCREEN, &fill(seed ^ 1, 64000));
        if a[0] == "line" {
            let v: Vec<u32> = f[1].split(' ').map(hex).collect();
            screen_setup(&mut m, [v[4], v[5], v[6], v[7]]);
            daggerfall::spans::reciprocals(&mut m);
            m.w32(xnline::PEN_X, v[0]);
            m.w32(xnline::PEN_Y, v[1]);
            m.w8(screen::COLOUR, v[8] as u8);
            let got = common::run(&mut m, |m| xnline::line_to(m, v[2] as i32, v[3] as i32));
            assert_eq!(result(&m, got), f[2], "result: {line}");
            let dig = [
                fnv(&m.mem[SCREEN as usize..SCREEN as usize + 64000]),
                fnv(&m.mem[0x17_0000..0x1B_0000]),
                fnv(&m.mem[0x15_3000..0x15_3008]),
                fnv(&m.mem[0x14_2928..0x14_2930]),
            ];
            let got: Vec<String> = dig.iter().map(|v| format!("{v:08x}")).collect();
            assert_eq!(got.join(" "), f[3], "digests: {line}");
            lines += 1;
            continue;
        }
        let font = hex(a[3]);
        put(&mut m, MEM_TOP - 0x1_0000, &fill(seed ^ 3, 0x1_0000));
        put(&mut m, WORK, &fill(seed ^ 9, 0x1_0000));
        for (at, b) in &pics {
            put(&mut m, *at, b);
        }
        put(&mut m, FMAP, &art(a[4]));
        let pokes: Vec<Vec<u32>> = f[1].split(' ').map(|p| p.split(':').map(hex).collect()).collect();
        let kind = pokes.iter().find(|p| p[1] == travelmap::KIND).map_or(0, |p| p[2]);
        put(&mut m, DLG, if kind == 0x64 { &tele } else { &trav });
        screen_setup(&mut m, [0, 0, 320, 200]);
        screen::font_reset(&mut m);
        for (i, font) in fonts.iter().enumerate() {
            let fa = FONTBASE + i as u32 * 0x4000;
            put(&mut m, fa, font);
            m.w32(screen::FONTS + 4 * i as u32, fa);
        }
        screen::font_select(&mut m, font);
        let b = fill(seed ^ 7, 0x400);
        for i in 0..256usize {
            let x = (b[4 * i] as u32 | (b[4 * i + 1] as u32) << 8) % 700;
            let y = (b[4 * i + 2] as u32 | (b[4 * i + 3] as u32) << 8) % 350;
            m.w16(SUBORIG + 4 * i as u32, x as u16);
            m.w16(SUBORIG + 4 * i as u32 + 2, y as u16);
        }
        put(&mut m, LOCS, &vec![0; 0x11 * 40 + 0x40]);
        put(&mut m, NAMES, &vec![0; 0x20 * 40 + 0x40]);
        put(&mut m, LOCS, &bytes(f[2]));
        put(&mut m, NAMES, &bytes(f[3]));
        put(&mut m, PLY, &fill(seed ^ 5, 0x300));
        put(&mut m, OBJS, &[0; 0x200]);
        let (typed, answer) = f[4].split_once(':').unwrap();
        put(&mut m, 0x19_0FE4, &fill(seed ^ 11, 0x40));
        let mut nm = bytes(typed);
        nm.push(0);
        put(&mut m, 0x19_0FE4, &nm);
        for v in &pokes {
            match v[0] {
                1 => m.w8(v[1], v[2] as u8),
                2 => m.w16(v[1], v[2] as u16),
                _ => m.w32(v[1], v[2]),
            }
        }
        let open = if f[5].starts_with("9a993 0 0") { 0 } else { 1 };
        let answer = (answer != "-").then(|| bytes(answer));
        let mut h = Rec { calls: Vec::new(), open, answer };
        let got = common::run(&mut m, |m| travelmap::frame(m, &mut h));
        assert_eq!(result(&m, got), f[6], "result: {}", f[0]);
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, f[5], "calls: {}", f[0]);
        let dig = [
            fnv(&m.mem[SCREEN as usize..SCREEN as usize + 64000]),
            fnv(&m.mem[0x17_0000..0x1B_0000]),
            fnv(&m.mem[0x12_B500..0x12_B510]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
            fnv(&m.mem[0x15_3000..0x15_3008]),
            fnv(&m.mem[WORK as usize..WORK as usize + 0x1_0000]),
            fnv(&m.mem[0x14_2928..0x14_2930]),
            fnv(&m.mem[0x12_AC00..0x12_AC08]),
        ];
        let got: Vec<String> = dig.iter().map(|v| format!("{v:08x}")).collect();
        assert_eq!(got.join(" "), f[7], "digests: {}", f[0]);
        maps += 1;
    }
    assert_eq!((maps, lines), (900, 600));
}
