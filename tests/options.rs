//! The options screen's frame 433DA against the original
//! (harness/gen_options.py): opened, drawn over the saved screen with
//! OPTN00I0.IMG and the settings' marks, a click on a button or escape
//! closing it; the whole screen, DGROUP, the colours, the scan codes,
//! the heap and the font's state compared.
use daggerfall::machine::Machine;
use daggerfall::options::{self, OptionsHooks};
mod common;
use common::{fnv, hex};

const SCREEN: u32 = 0x1E0_0000;
const OPTN: u32 = 0x1E1_0000;
const SET: u32 = 0x1E2_0000;
const FONTBASE: u32 = 0x1E3_0000;
const KEYS: u32 = 0x14_2308;

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

struct Rec {
    calls: Vec<String>,
    picture: u32,
}

impl OptionsHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            options::SPIN_OPEN | options::SPIN_CLOSE => {
                common::log(m, &mut self.calls, format!("spin {addr:x}"));
                m.w8(KEYS + 1, 0);
                0
            }
            0x6_CB53 => {
                common::log(m, &mut self.calls, format!("6cb53 {:x} {:x} {:x}", args[0], args[1], self.picture));
                self.picture
            }
            _ => {
                let mut s = format!("{addr:x}");
                for a in args {
                    s += &format!(" {a:x}");
                }
                common::log(m, &mut self.calls, s);
                0
            }
        }
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let dir = daggerfall::exe::Image::path().parent().unwrap().join("ARENA2");
    let fonts: Vec<Vec<u8>> = (0..5).map(|i| std::fs::read(dir.join(format!("FONT{i:04}.FNT"))).unwrap()).collect();
    let picture = std::fs::read(dir.join("OPTN00I0.IMG")).unwrap();
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut m = Machine::new(&img);
    m.mem.copy_from_slice(&base.mem);
    m.dpmi_top = base.dpmi_top;
    let mut cases = 0;
    for line in common::vectors("options.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let a: Vec<u32> = f[0].split(' ').skip(1).map(hex).collect();
        let (n, seed, pic) = (a[0], a[1] as u64, a[2]);
        put(&mut m, SCREEN, &common::fill(seed ^ 1, 64000));
        put(&mut m, 0x1FF_0000, &common::fill(seed ^ 0x7f7f, 0x10000));
        put(&mut m, KEYS, &[0; 0x100]);
        put(&mut m, 0x19_0484, &[0; 0x100]);
        put(&mut m, OPTN, &picture);
        put(&mut m, OPTN + picture.len() as u32, &vec![0; 0x10000 - picture.len()]);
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
        let mut h = Rec { calls: Vec::new(), picture: pic };
        for wr in f[1].split(' ') {
            if let Some(forced) = wr.strip_prefix("open:") {
                // the screen opened first (4330A forced), its calls not logged
                let _ = common::run(&mut m, |m| options::open(m, &mut h, hex(forced)));
                h.calls.clear();
                continue;
            }
            let p: Vec<&str> = wr.split(':').collect();
            let (wa, size, v) = (hex(p[0]), p[1].parse::<u32>().unwrap(), hex(p[2]));
            for k in 0..size {
                m.w8(wa + k, (v >> (8 * k)) as u8);
            }
        }
        let got = common::run(&mut m, |m| options::frame(m, &mut h));
        let result = match got {
            Some(()) => "ok",
            None if m.latched() => "fault",
            None => "stop",
        };
        assert_eq!(result, f[3], "result, case {n}");
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, f[2], "calls, case {n}");
        let dig = [
            fnv(&m.mem[SCREEN as usize..SCREEN as usize + 64000]),
            fnv(&m.mem[0x17_0000..0x1B_0000]),
            fnv(&m.mem[0x12_B500..0x12_B510]),
            fnv(&m.mem[KEYS as usize..KEYS as usize + 0x100]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
            fnv(&m.mem[0x12_DA00..0x12_DB00]),
        ];
        let want: Vec<&str> = f[4].split(' ').collect();
        for (i, (g, w)) in dig.iter().zip(want.iter()).enumerate() {
            assert_eq!(&format!("{g:08x}"), w, "digest {i}, case {n}: {}", f[0]);
        }
        cases += 1;
    }
    assert_eq!(cases, 600);
}
