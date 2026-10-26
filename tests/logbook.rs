//! The logbook's whole screen against the original
//! (harness/gen_logbook.py): the frame 6A75C with its real drawing - the
//! background LGBK00I0.IMG, the entries' text (6ADDB, 6A907, book.c's
//! 5A13D) in the game's fonts; the calls, the screen, DGROUP, the colours
//! and the heap compared.
use daggerfall::logbook::{self, LogHooks};
use daggerfall::machine::{MEM_TOP, Machine};
use daggerfall::screen;
mod common;
use common::{fill, fnv, hex};

const SCREEN: u32 = 0x1E0_0000;
const FONTBASE: u32 = 0x1E1_0000;
const BACK: u32 = 0x1E3_0000;
const WORK: u32 = 0x1E4_0000;
const WORKN: usize = 0x8000;

struct Rec {
    calls: Vec<String>,
    open: u32,
}

impl LogHooks for Rec {
    fn open(&mut self, m: &mut Machine, forced: u32) -> u32 {
        common::log(m, &mut self.calls, format!("6a683 {forced:x} {:x}", self.open));
        self.open
    }
    fn key(&mut self, m: &mut Machine) {
        // the fourth button's handler too: the generator's one stub
        common::log(m, &mut self.calls, "h6a852".into());
    }
    fn button(&mut self, m: &mut Machine, handler: u32, _: u32) {
        common::log(m, &mut self.calls, format!("h{handler:x}"));
    }
    fn picture(&mut self, m: &mut Machine, name: u32) {
        common::log(m, &mut self.calls, format!("5a1c8 {name:x}"));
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

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let dir = daggerfall::exe::Image::path().parent().unwrap().join("ARENA2");
    let art = |name: &str| std::fs::read(dir.join(name)).unwrap();
    let fonts: Vec<Vec<u8>> = (0..5).map(|i| art(&format!("FONT{i:04}.FNT"))).collect();
    let lgbk = art("LGBK00I0.IMG");
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut m = Machine::new(&img);
    m.mem.copy_from_slice(&base.mem);
    m.dpmi_top = base.dpmi_top;
    let mut cases = 0;
    for line in common::vectors("logbook.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = f[0].split(' ').collect();
        let (seed, font, open) = (hex(a[2]) as u64, hex(a[3]), hex(a[4]));
        let (work, back) = (hex(a[5]), hex(a[6]));
        put(&mut m, SCREEN, &fill(seed ^ 1, 64000));
        put(&mut m, BACK, &lgbk);
        put(&mut m, MEM_TOP - 0x1_0000, &fill(seed ^ 3, 0x1_0000));
        put(&mut m, WORK, &vec![0; WORKN]);
        put(&mut m, work + 20000, &bytes(f[2]));
        for i in 0..200 {
            m.w32(screen::ROWS + 4 * i, 320 * i);
        }
        m.w32(screen::PITCH, 320);
        for (i, v) in [0u32, 0, 319, 199].iter().enumerate() {
            m.w32(screen::CLIP + 4 * i as u32, *v);
        }
        screen::font_reset(&mut m);
        for (i, font) in fonts.iter().enumerate() {
            let fa = FONTBASE + i as u32 * 0x4000;
            put(&mut m, fa, font);
            m.w32(screen::FONTS + 4 * i as u32, fa);
        }
        screen::font_select(&mut m, font);
        m.w32(screen::SCREEN, SCREEN);
        m.w32(0x19_5BE8, back);
        m.w32(0x19_5C44, work);
        for p in f[3].split(' ') {
            let v: Vec<u32> = p.split(':').map(hex).collect();
            match v[0] {
                1 => m.w8(v[1], v[2] as u8),
                2 => m.w16(v[1], v[2] as u16),
                _ => m.w32(v[1], v[2]),
            }
        }
        let mut h = Rec { calls: Vec::new(), open };
        let got = common::run(&mut m, |m| logbook::frame(m, &mut h));
        let result = match got {
            Some(()) if !m.latched() => "ok",
            _ if m.latched() => "fault",
            _ => "stop",
        };
        assert_eq!(result, f[5], "result: {}", f[0]);
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, f[4], "calls: {}", f[0]);
        let dig = [
            fnv(&m.mem[SCREEN as usize..SCREEN as usize + 64000]),
            fnv(&m.mem[0x17_0000..0x1B_0000]),
            fnv(&m.mem[0x12_B500..0x12_B510]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
        ];
        let got: Vec<String> = dig.iter().map(|v| format!("{v:08x}")).collect();
        assert_eq!(got.join(" "), f[6], "digests: {}", f[0]);
        cases += 1;
    }
    assert_eq!(cases, 675);
}
