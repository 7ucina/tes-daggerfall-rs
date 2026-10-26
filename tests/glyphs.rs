//! XnGine's text against the original (harness/gen_glyphs.py): the real
//! fonts and a synthetic one, the screen and the font, glyph-code and
//! colour bytes compared after each call, fault lines too.
mod common;
use common::{fill, fnv, hex};
use daggerfall::exe::Image;
use daggerfall::machine::Machine;
use daggerfall::screen;

const FONTBASE: u32 = 0x1C0_0000;
const FONTSTEP: u32 = 0x4000;
const STR: u32 = 0x1D0_0000;
const MARGIN: u32 = 0x800;
const W: [u16; 16] = [0, 1, 5, 8, 15, 16, 17, 31, 32, 33, 255, 256, 300, 3, 9, 12];

/// gen_glyphs.synthetic.
fn synthetic(seed: u64) -> Vec<u8> {
    let mut b = fill(seed, FONTSTEP as usize);
    let f = fill(seed ^ 0x777, 4 + 4 * 0x5F);
    b[0..2].copy_from_slice(&[0u16, 3, 5, 0xFFFF][f[0] as usize % 4].to_le_bytes());
    b[2..4].copy_from_slice(&[0u16, 1, 7, 14, 17, 40][f[1] as usize % 6].to_le_bytes());
    for c in 0..0x5F {
        let q = &f[4 + 4 * c..8 + 4 * c];
        let off = [0x200u32, 0x400, (q[1] as u32 | (q[2] as u32) << 8) % (FONTSTEP - 0x100)][q[0] as usize % 3] as u16;
        let w = W[q[3] as usize % W.len()];
        b[4 + 4 * c..6 + 4 * c].copy_from_slice(&off.to_le_bytes());
        b[6 + 4 * c..8 + 4 * c].copy_from_slice(&w.to_le_bytes());
    }
    b
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let dir = Image::path().parent().unwrap().join("ARENA2");
    let fonts: Vec<Vec<u8>> = (0..5).map(|i| std::fs::read(dir.join(format!("FONT{i:04}.FNT"))).unwrap()).collect();
    // 12DC44's shift byte and row step live in its code: each case starts
    // from the image's
    let code = m.mem[0x12_DD00..0x12_DD14].to_vec();
    let (mut cases, mut faults, mut drawn) = (0, 0, 0);
    for line in common::vectors("glyphs.txt").lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = f[0].split(' ').collect();
        let op = a[0];
        let v: Vec<u32> = a[1..8].iter().map(|s| hex(s)).collect();
        let (seed, x, y, c, fg, bg, font) = (v[0] as u64, v[1] as i32, v[2] as i32, v[3], v[4] as u8, v[5] as u8, v[6]);
        let s: Vec<u8> = (0..a[8].len() / 2).map(|i| u8::from_str_radix(&a[8][2 * i..2 * i + 2], 16).unwrap()).collect();
        let g: Vec<u32> = f[1].split(' ').map(hex).collect();
        let (pitch, scr) = (g[4], g[5]);
        let region = (pitch * 200 + 2 * MARGIN) as usize;
        put(&mut m, scr - MARGIN, &fill(seed ^ 0x1234, region));
        for i in 0..200 {
            m.w32(screen::ROWS + 4 * i, pitch * i);
        }
        for i in 0..4 {
            m.w32(screen::CLIP + 4 * i, g[i as usize]);
        }
        m.w32(screen::PITCH, pitch);
        m.w32(screen::SCREEN, scr);
        for (i, b) in fonts.iter().enumerate() {
            put(&mut m, FONTBASE + i as u32 * FONTSTEP, b);
            m.w32(screen::FONTS + 4 * i as u32, FONTBASE + i as u32 * FONTSTEP);
        }
        put(&mut m, FONTBASE + 5 * FONTSTEP, &synthetic(seed));
        m.w32(screen::FONTS + 20, FONTBASE + 5 * FONTSTEP);
        m.w32(screen::FONTS + 24, 0);
        m.w32(screen::FONTS + 28, 0);
        m.w32(screen::SPACING, g[6]);
        m.w32(screen::LINE_GAP, g[7]);
        put(&mut m, 0x12_DA38, &[0; 8]);
        m.w8(screen::COLOUR, fg);
        m.w8(screen::COLOUR2, bg);
        put(&mut m, STR, &s);
        put(&mut m, 0x12_DD00, &code);
        assert!(screen::font_select(&mut m, font), "{line}");
        let (x16, y16) = (x as i16 as i32, y as i16 as i32);
        let got = common::run(&mut m, |m| match op {
            "text" => screen::text(m, x, y, STR),
            "char" => screen::character(m, x, y, c),
            "shadow" => screen::text_shadowed(m, x16, y16, STR),
            "centre" => screen::text_centred(m, x16, y16, STR),
            "colours" => screen::text_in(m, STR, x16, y16, fg ^ 0x55, bg ^ 0xAA),
            _ => panic!("{op}"),
        });
        match f[2] {
            "hang" => {
                assert!(got.is_none() && m.bounded(), "hang expected: {line}");
                cases += 1;
                continue;
            }
            "ok" => assert!(got.is_some(), "{line}"),
            "fault" => {
                assert!(got.is_none() && m.latched(), "fault expected: {line}");
                faults += 1;
            }
            "bound" => assert!(got.is_none() && m.bounded(), "bound expected: {line}"),
            r => panic!("{r}"),
        }
        let at = (scr - MARGIN) as usize;
        let d = format!(
            "{:08x} {:08x} {:08x} {:08x}",
            fnv(&m.mem[at..at + region]),
            fnv(&m.mem[0x12_DA38..0x12_DA78]),
            fnv(&m.mem[0x12_DD00..0x12_DD14]),
            fnv(&m.mem[0x12_B504..0x12_B50A])
        );
        if d.split(' ').next() != Some(&format!("{:08x}", fnv(&fill(seed ^ 0x1234, region)))) {
            drawn += 1;
        }
        assert_eq!(d, f[3], "{line}");
        cases += 1;
    }
    assert_eq!(cases, 3060);
    assert!(faults > 0 && drawn > 1000, "{faults} faults, {drawn} drew");
}
