//! The frame's text panel 7CD98 (and 7CD64 showing a text) against the original
//! (harness/gen_panel.py): the lines measured, the box darkened through
//! the shade table, the lines drawn, the click letting it go; the screen
//! and the 64K before it, DGROUP, the colours, the font's state and the
//! heap compared.
use daggerfall::machine::Machine;
use daggerfall::panel;
mod common;
use common::{fnv, hex};

const BEFORE: u32 = 0x1DF_0000;
const SCREEN: u32 = 0x1E0_0000;
const SHADES: u32 = 0x1E2_0000;
const FONTBASE: u32 = 0x1E5_0000;
const TEXTS: u32 = 0x1E6_0000;

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn bytes(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn result(m: &Machine, got: Option<()>) -> &'static str {
    match got {
        Some(()) => "ok",
        None if m.latched() => "fault",
        None => "stop",
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let dir = daggerfall::exe::Image::path().parent().unwrap().join("ARENA2");
    let fonts: Vec<Vec<u8>> = (0..5).map(|i| std::fs::read(dir.join(format!("FONT{i:04}.FNT"))).unwrap()).collect();
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut m = Machine::new(&img);
    m.mem.copy_from_slice(&base.mem);
    m.dpmi_top = base.dpmi_top;
    let mut cases = 0;
    for line in common::vectors("panel.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = f[0].split(' ').collect();
        let (n, seed) = (hex(head[1]), hex(head[2]) as u64);
        put(&mut m, BEFORE, &common::fill(seed ^ 1, 0x1_0000));
        put(&mut m, SCREEN, &common::fill(seed ^ 2, 0x1_0000));
        put(&mut m, SHADES, &common::fill(seed ^ 3, 0x1800));
        put(&mut m, TEXTS, &[0; 0x4000]);
        put(&mut m, 0x1FF_E000, &[0; 0x2000]);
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
        m.w32(0x14_3550, SCREEN);
        for wr in f[1].split(' ') {
            let p: Vec<&str> = wr.split(':').collect();
            match p[0] {
                "font" => {
                    daggerfall::screen::font_select(&mut m, hex(p[1]));
                }
                "bytes" => put(&mut m, hex(p[1]), &bytes(p[2])),
                "show" => panel::show(&mut m, hex(p[1])),
                _ => {
                    let (a, size, v) = (hex(p[0]), hex(p[1]), hex(p[2]));
                    for k in 0..size {
                        m.w8(a + k, (v >> (8 * k)) as u8);
                    }
                }
            }
        }
        let got = common::run(&mut m, panel::frame);
        assert_eq!(result(&m, got), f[2], "result, case {n}: {}", f[0]);
        let dig = [
            fnv(&m.mem[BEFORE as usize..BEFORE as usize + 0x2_0000]),
            fnv(&m.mem[0x17_0000..0x1B_0000]),
            fnv(&m.mem[0x12_B500..0x12_B510]),
            fnv(&m.mem[0x12_DA00..0x12_DB00]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
        ];
        let want: Vec<&str> = f[3].split(' ').collect();
        for (i, (g, w)) in dig.iter().zip(want.iter()).enumerate() {
            assert_eq!(&format!("{g:08x}"), w, "digest {i}, case {n}: {}", f[0]);
        }
        cases += 1;
    }
    assert_eq!(cases, 720);
}
