//! The book reader's whole screen against the original
//! (harness/gen_bookread.py): the frame 59C84 with its real drawing - the
//! background BOOK00I0.IMG, a page of a real book read through the DOS
//! model (A006E / A00CB) and drawn (59F24, 5A13D) in the game's fonts,
//! the page turns (5A337 / 5A375), a page's pictures (5A1C8) and the
//! jump button (5A3BC); the calls, the screen, DGROUP, the
//! colours, the heap and the work buffer compared.
use daggerfall::book::{self, ReaderHooks};
use daggerfall::machine::{MEM_TOP, Machine};
use daggerfall::screen;
mod common;
use common::{fill, fnv, hex};

const SCREEN: u32 = 0x1E0_0000;
const FONTBASE: u32 = 0x1E1_0000;
const BACK: u32 = 0x1E3_0000;
const WORK: u32 = 0x1E4_0000;
const OFFS: u32 = 0x1E5_0000;
const NAME: u32 = 0x1E5_1000;
const WORKN: usize = 0x8000;

struct Rec {
    calls: Vec<String>,
}

/// The generator's answer to a picture's load 6CB53.
const PICTURE: u32 = 0x1E5_2000;

impl book::BookOpenHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let mut s = format!("{addr:x}");
        for a in args {
            s += &format!(" {a:x}");
        }
        let r = if addr == 0x6_CB53 { PICTURE } else { 0 };
        if addr == 0x6_CB53 {
            s += &format!(" {r:x}");
        }
        common::log(m, &mut self.calls, s);
        r
    }
}

impl ReaderHooks for Rec {
    /// 5A1C8, for real.
    fn picture(&mut self, m: &mut Machine, name: u32) {
        let _ = book::picture(m, self, name);
    }
    fn close(&mut self, m: &mut Machine) {
        common::log(m, &mut self.calls, "59e2b".into());
    }
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32) {
        common::log(m, &mut self.calls, format!("69938 {sound:x} {source:x} {volume:x}"));
    }
    fn button(&mut self, m: &mut Machine, handler: u32, _: u32) {
        // 59E2B is a button's handler too: the generator's one stub
        if handler == 0x5_A3BC {
            let _ = book::jump(m, self);
            return;
        }
        let s = if handler == 0x5_9E2B { "59e2b".into() } else { format!("h{handler:x}") };
        common::log(m, &mut self.calls, s);
    }
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let dir = daggerfall::exe::Image::path().parent().unwrap().join("ARENA2");
    let art = |name: &str| std::fs::read(dir.join(name)).unwrap();
    let fonts: Vec<Vec<u8>> = (0..5).map(|i| art(&format!("FONT{i:04}.FNT"))).collect();
    let back_img = art("BOOK00I0.IMG");
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut lines = common::vectors("bookread.txt").lines();
    let handles: Vec<u32> = lines.next().unwrap().split(' ').skip(1).map(hex).collect();
    for (i, &want) in handles.iter().enumerate() {
        put(&mut m, NAME, format!("ARENA2\\BOOKS\\BOK{i:05}.TXT\0").as_bytes());
        assert_eq!(daggerfall::clib::open(&mut m, NAME, 0x200, 0), want, "book {i}'s handle");
    }
    let mut cases = 0;
    for line in lines {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = f[0].split(' ').collect();
        let (seed, font) = (hex(a[2]) as u64, hex(a[3]));
        let (work, back) = (hex(a[5]), hex(a[6]));
        put(&mut m, SCREEN, &fill(seed ^ 1, 64000));
        put(&mut m, BACK, &back_img);
        put(&mut m, WORK, &fill(seed ^ 2, WORKN));
        let top: Vec<u8> = fill(seed ^ 3, 0x1_0000).into_iter().map(|b| if b == 0xF6 || b == 0xF9 { 0x41 } else { b }).collect();
        put(&mut m, MEM_TOP - 0x1_0000, &top);
        let offs: Vec<u8> = f[1].split(' ').flat_map(|o| hex(o).to_le_bytes()).collect();
        put(&mut m, OFFS, &offs);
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
        m.w32(book::OFFSETS, OFFS);
        for p in f[2].split(' ') {
            let v: Vec<u32> = p.split(':').map(hex).collect();
            match v[0] {
                1 => m.w8(v[1], v[2] as u8),
                2 => m.w16(v[1], v[2] as u16),
                _ => m.w32(v[1], v[2]),
            }
        }
        let mut h = Rec { calls: Vec::new() };
        let got = common::run(&mut m, |m| book::frame(m, &mut h));
        let result = match got {
            Some(()) if !m.latched() => "ok",
            _ if m.latched() => "fault",
            _ => "stop",
        };
        assert_eq!(result, f[4], "result: {}", f[0]);
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, f[3], "calls: {}", f[0]);
        let dig = [
            fnv(&m.mem[SCREEN as usize..SCREEN as usize + 64000]),
            fnv(&m.mem[0x17_0000..0x1B_0000]),
            fnv(&m.mem[0x12_B500..0x12_B510]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
            fnv(&m.mem[WORK as usize..WORK as usize + WORKN]),
        ];
        let got: Vec<String> = dig.iter().map(|v| format!("{v:08x}")).collect();
        assert_eq!(got.join(" "), f[5], "digests: {}", f[0]);
        cases += 1;
    }
    assert_eq!(cases, 712);
}
