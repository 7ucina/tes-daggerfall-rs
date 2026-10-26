//! The spellbook's page 41E7D against the original
//! (harness/gen_spellpage.py): a spell record's icon, element and target
//! pictures, name and effect names drawn on the screen with the game's
//! fonts; the screen, DGROUP, the colours and the heap compared.
use daggerfall::machine::Machine;
use daggerfall::{screen, spellbook};
mod common;
use common::{fill, fnv, hex};

const SCREEN: u32 = 0x1E0_0000;
const FONTBASE: u32 = 0x1E1_0000;
const KINDS: u32 = 0x1E3_0000;
const SHEET: u32 = 0x1E6_0000;
const REC: u32 = 0x1E8_0000;
const KINDSN: usize = 0x2_8000;
const SHEETN: usize = 0x1_4000;

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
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
    for line in common::vectors("spellpage.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let a: Vec<u32> = f[0].split(' ').skip(1).map(hex).collect();
        let (seed, font, kinds, sheet) = (a[1] as u64, a[2], a[3], a[4]);
        put(&mut m, SCREEN, &fill(seed ^ 1, 64000));
        put(&mut m, KINDS, &fill(seed ^ 2, KINDSN));
        put(&mut m, SHEET, &fill(seed ^ 3, SHEETN));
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
        m.w32(spellbook::KINDS, kinds);
        m.w32(spellbook::ICON_SHEET, sheet);
        let rec: Vec<u8> = (0..f[1].len() / 2).map(|i| u8::from_str_radix(&f[1][2 * i..2 * i + 2], 16).unwrap()).collect();
        put(&mut m, REC, &rec);
        let got = common::run(&mut m, |m| spellbook::page(m, REC));
        let result = match got {
            Some(()) => "ok",
            None if m.latched() => "fault",
            None => "stop",
        };
        assert_eq!(result, f[2], "result: {}", f[0]);
        let dig = [
            fnv(&m.mem[SCREEN as usize..SCREEN as usize + 64000]),
            fnv(&m.mem[0x17_0000..0x1B_0000]),
            fnv(&m.mem[0x12_B500..0x12_B510]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
        ];
        let got: Vec<String> = dig.iter().map(|v| format!("{v:08x}")).collect();
        assert_eq!(got.join(" "), f[3], "digests: {}", f[0]);
        cases += 1;
    }
    assert_eq!(cases, 800);
}
