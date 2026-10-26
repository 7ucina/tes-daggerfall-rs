//! The frame's five small routines against the original
//! (harness/gen_framemisc.py): the timed flags 2F992, the level-up sheet
//! 3CFB9, a dungeon's ambient sound 76AF4, the picture slots 30D02 (drawn
//! for real over the screen), training 3CA57 (the fee, the pick popup
//! on the offered skills, the skill trained) and a spell's pending step
//! 8B080 (the Recall anchor, a pick popup answered); the whole screen, DGROUP,
//! the colours, the scan codes, the heap, the font's state, the player's
//! block and object and the texts compared.
use daggerfall::building::BuildingHooks;
use daggerfall::framemisc;
use daggerfall::machine::Machine;
mod common;
use common::{fnv, hex};

const SCREEN: u32 = 0x1E0_0000;
const PICS: u32 = 0x1E1_0000;
const FONTBASE: u32 = 0x1E5_0000;
const TEXTS: u32 = 0x1E6_0000;
const PB: u32 = 0x1E7_0000;
const POBJ: u32 = 0x1E7_1000;
const KEYS: u32 = 0x14_2308;

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn bytes(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

struct Rec {
    calls: Vec<String>,
}

impl BuildingHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            0x12_B136 => {
                common::log(m, &mut self.calls, "12b136".to_string());
                m.w8(0x12_AC00, 0);
                0
            }
            0x6_CB53 => {
                common::log(m, &mut self.calls, format!("6cb53 {:x} {:x} {PICS:x}", args[0], args[1]));
                PICS
            }
            // 144FB4, a picture: drawn for real
            0x14_4FB4 => {
                let a = |i: usize| args[i] as i32;
                let _ = daggerfall::screen::picture(m, a(0), a(1), a(2), a(3), args[4]);
                0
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
    let popup = std::fs::read(dir.join("PICK00I0.IMG")).unwrap();
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut m = Machine::new(&img);
    m.mem.copy_from_slice(&base.mem);
    m.dpmi_top = base.dpmi_top;
    let mut cases = 0;
    for line in common::vectors("framemisc.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = f[0].split(' ').collect();
        let (n, op, seed) = (hex(head[1]), head[2], hex(head[3]) as u64);
        put(&mut m, SCREEN, &common::fill(seed ^ 1, 64000));
        put(&mut m, PICS, &popup);
        put(&mut m, PICS + popup.len() as u32, &vec![0; 0x4_0000 - popup.len()]);
        put(&mut m, TEXTS, &common::fill(seed ^ 3, 0x2000));
        put(&mut m, PB, &common::fill(seed ^ 4, 0x1000));
        put(&mut m, POBJ, &[0; 0x100]);
        put(&mut m, KEYS, &[0; 0x100]);
        put(&mut m, 0x19_0484, &[0; 0x100]);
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
        daggerfall::screen::font_select(&mut m, 4);
        m.w32(0x14_3550, SCREEN);
        let mut h = Rec { calls: Vec::new() };
        for wr in f[1].split(' ').filter(|w| *w != "-") {
            if wr == "popup" {
                // 7D24F on the offered names, first (its calls not logged)
                let names = m.r32(0x19_5C44);
                let _ = common::run(&mut m, |m| {
                    daggerfall::clickscreen::open(m, &mut h, names);
                    (!m.faulted()).then_some(())
                });
                h.calls.clear();
                continue;
            }
            let p: Vec<&str> = wr.split(':').collect();
            match p[0] {
                "img" => {
                    let b = std::fs::read(dir.join(p[2])).unwrap();
                    put(&mut m, hex(p[1]), &b);
                }
                "bytes" => put(&mut m, hex(p[1]), &bytes(p[2])),
                _ => {
                    let (a, size, v) = (hex(p[0]), hex(p[1]), hex(p[2]));
                    for k in 0..size {
                        m.w8(a + k, (v >> (8 * k)) as u8);
                    }
                }
            }
        }
        let got = common::run(&mut m, |m| match op {
            "timers" => {
                framemisc::timers(m);
                Some(())
            }
            "levelup" => framemisc::level_up(m, &mut h),
            "ambience" => {
                framemisc::ambience(m, &mut h);
                Some(())
            }
            "pictures" => framemisc::pictures(m, &mut h),
            "pending" => framemisc::pending(m, &mut h),
            _ => framemisc::training(m, &mut h),
        });
        assert_eq!(result(&m, got), f[3], "result, case {n}: {}", f[0]);
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, f[2], "calls, case {n}: {}", f[0]);
        let dig = [
            fnv(&m.mem[SCREEN as usize..SCREEN as usize + 64000]),
            fnv(&m.mem[0x17_0000..0x1B_0000]),
            fnv(&m.mem[0x12_B500..0x12_B510]),
            fnv(&m.mem[KEYS as usize..KEYS as usize + 0x100]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
            fnv(&m.mem[0x12_DA00..0x12_DB00]),
            fnv(&m.mem[PB as usize..PB as usize + 0x1100]),
            fnv(&m.mem[TEXTS as usize..TEXTS as usize + 0x2000]),
        ];
        let want: Vec<&str> = f[4].split(' ').collect();
        for (i, (g, w)) in dig.iter().zip(want.iter()).enumerate() {
            assert_eq!(&format!("{g:08x}"), w, "digest {i}, case {n}: {}", f[0]);
        }
        cases += 1;
    }
    assert_eq!(cases, 960);
}
