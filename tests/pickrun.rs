//! The pick list run 7D53F, its input 8CFE6, its drawing 8D497 and the
//! line CE4FA against the original (harness/gen_pickrun.py): the screen,
//! DGROUP, the colours, the heap, the list record and the line's
//! variables compared.
use daggerfall::heap::alloc;
use daggerfall::machine::Machine;
use daggerfall::{picklist, screen};
mod common;
use common::{fill, fnv, hex};

const SCREEN: u32 = 0x1E0_0000;
const FONTBASE: u32 = 0x1E1_0000;
const LIST: u32 = 0x1E3_0000;
const PICKLIST_C: u32 = 0x17_6E38;

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn bytes(s: &str) -> Vec<u8> {
    if s == "-" {
        return Vec::new();
    }
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
}

/// The screen, the fonts (`font` current) as the generator sets them.
pub fn screen_setup(m: &mut Machine, fonts: &[Vec<u8>], font: u32) {
    for i in 0..200 {
        m.w32(screen::ROWS + 4 * i, 320 * i);
    }
    m.w32(screen::PITCH, 320);
    for (i, v) in [0u32, 0, 319, 199].iter().enumerate() {
        m.w32(screen::CLIP + 4 * i as u32, *v);
    }
    screen::font_reset(m);
    for (i, f) in fonts.iter().enumerate() {
        let fa = FONTBASE + i as u32 * 0x4000;
        put(m, fa, f);
        m.w32(screen::FONTS + 4 * i as u32, fa);
    }
    screen::font_select(m, font);
    m.w32(screen::SCREEN, SCREEN);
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
    for line in common::vectors("pickrun.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = f[0].split(' ').collect();
        let (op, seed, font, drawn) = (a[2], hex(a[3]) as u64, hex(a[4]), hex(a[5]));
        put(&mut m, SCREEN, &fill(seed ^ 1, 64000));
        screen_setup(&mut m, &fonts, font);
        let mut ends = Vec::new();
        if op == "line" {
            ends = f[1].split(' ').map(hex).collect();
            put(&mut m, LIST, &[0; 0x3B]);
        } else {
            let rec = bytes(f[1]);
            let w = |at: usize| u16::from_le_bytes([rec[at], rec[at + 1]]) as u32;
            let items = alloc(&mut m, 0x8980, PICKLIST_C, 0x28);
            put(&mut m, items, &bytes(f[2]));
            if drawn != 0 {
                let n = w(9) * w(0xB);
                let p = alloc(&mut m, n, PICKLIST_C, 0x2C);
                put(&mut m, p, &fill(seed ^ 2, n as usize));
                let n = w(0x21) * w(0x23);
                let p = alloc(&mut m, n, PICKLIST_C, 0x2D);
                put(&mut m, p, &fill(seed ^ 3, n as usize));
            }
            put(&mut m, LIST, &rec);
        }
        for p in f[3].split(' ').filter(|s| !s.is_empty()) {
            let v: Vec<u32> = p.split(':').map(hex).collect();
            match v[0] {
                1 => m.w8(v[1], v[2] as u8),
                2 => m.w16(v[1], v[2] as u16),
                _ => m.w32(v[1], v[2]),
            }
        }
        let got = common::run(&mut m, |m| match op {
            "line" => screen::line(m, ends[0] as i32, ends[1] as i32, ends[2] as i32, ends[3] as i32).map(|_| 0),
            "run" => picklist::run(m, LIST),
            "draw" => picklist::draw_list(m, LIST).map(|_| 0),
            _ => picklist::input(m, LIST),
        });
        let result = match got {
            Some(v) => format!("ok {v:x}"),
            None if m.latched() => "fault 0".into(),
            None => "stop 0".into(),
        };
        assert_eq!(result, f[4], "result: {}", f[0]);
        let dig = [
            fnv(&m.mem[SCREEN as usize..SCREEN as usize + 64000]),
            fnv(&m.mem[0x17_0000..0x1B_0000]),
            fnv(&m.mem[0x12_B500..0x12_B510]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
            fnv(&m.mem[LIST as usize..LIST as usize + 0x3B]),
            fnv(&m.mem[0xC_DE33..0xC_DE4F]),
        ];
        let got: Vec<String> = dig.iter().map(|v| format!("{v:08x}")).collect();
        assert_eq!(got.join(" "), f[5], "digests: {}", f[0]);
        cases += 1;
    }
    assert_eq!(cases, 1360);
}
