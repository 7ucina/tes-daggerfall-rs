//! The magic-item list (icons.c) against the original
//! (harness/gen_icons.py): opened over a random tree of the player's
//! objects (5D74A: the usable ones named into the pick list), then its
//! frame (5D876): the saved screen, MAIN02I0.IMG, the list's input and
//! drawing, a choice or escape closing it; the whole screen, DGROUP, the
//! colours, the scan codes, the heap, the font's state and the objects
//! compared.
use daggerfall::icons::{self, IconsHooks};
use daggerfall::machine::Machine;
use daggerfall::text::TextHooks;
mod common;
use common::{fnv, hex};

const SCREEN: u32 = 0x1E0_0000;
const MAIN: u32 = 0x1E1_0000;
const FONTBASE: u32 = 0x1E2_0000;
const OBJS: u32 = 0x1E4_0000;
const OBJN: u32 = 0x4000;
const KEYS: u32 = 0x14_2308;

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

struct Rec {
    calls: Vec<String>,
    picture: u32,
}

impl TextHooks for Rec {
    fn quest_symbol(&mut self, _: &mut Machine, _: u32, _: u32, _: u32) -> Option<u32> {
        None
    }
    fn building_npc(&mut self, _: &mut Machine, _: u32) -> u32 {
        0
    }
}

impl IconsHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            icons::SPIN => {
                common::log(m, &mut self.calls, "spin".into());
                m.w8(KEYS + 1, 0);
                0
            }
            icons::POLL => {
                common::log(m, &mut self.calls, "12b136 0".into());
                m.w8(0x12_AC00, 0);
                0
            }
            0x6_CB53 => {
                common::log(m, &mut self.calls, format!("6cb53 {:x} {:x} {:x}", args[0], args[1], self.picture));
                self.picture
            }
            _ => {
                let mut s = format!("{addr:x}");
                for a in args.iter().take(4) {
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

fn poke(m: &mut Machine, p: &str) {
    let v: Vec<u32> = p.split(':').map(hex).collect();
    for k in 0..v[0] {
        m.w8(v[1] + k, (v[2] >> (8 * k)) as u8);
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let dir = daggerfall::exe::Image::path().parent().unwrap().join("ARENA2");
    let fonts: Vec<Vec<u8>> = (0..5).map(|i| std::fs::read(dir.join(format!("FONT{i:04}.FNT"))).unwrap()).collect();
    let picture = std::fs::read(dir.join("MAIN02I0.IMG")).unwrap();
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut m = Machine::new(&img);
    m.mem.copy_from_slice(&base.mem);
    m.dpmi_top = base.dpmi_top;
    let mut cases = 0;
    for line in common::vectors("icons.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let a: Vec<u32> = f[0].split(' ').skip(1).map(hex).collect();
        let (n, seed, pic) = (a[0], a[1] as u64, a[2]);
        put(&mut m, SCREEN, &common::fill(seed ^ 1, 64000));
        put(&mut m, KEYS, &[0; 0x100]);
        put(&mut m, 0x19_0484, &[0; 0x100]);
        put(&mut m, MAIN, &picture);
        put(&mut m, MAIN + picture.len() as u32, &vec![0; 0x10000 - picture.len()]);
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
        put(&mut m, OBJS, &[0; OBJN as usize]);
        for o in f[1].split(" ; ") {
            let (at, bytes) = o.split_once(':').unwrap();
            let b: Vec<u8> = (0..bytes.len() / 2).map(|i| u8::from_str_radix(&bytes[2 * i..2 * i + 2], 16).unwrap()).collect();
            put(&mut m, hex(at), &b);
        }
        let mut pokes = f[2].split(' ');
        for p in pokes.by_ref() {
            if p == "frame" {
                break;
            }
            poke(&mut m, p);
        }
        let mut h = Rec { calls: Vec::new(), picture: pic };
        let got = common::run(&mut m, |m| icons::open(m, &mut h));
        assert_eq!(result(&m, got), f[4], "open result, case {n}");
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, f[3], "open calls, case {n}");
        h.calls.clear();
        if f[6] != "-" {
            for p in pokes {
                poke(&mut m, p);
            }
            let got = common::run(&mut m, |m| icons::frame(m, &mut h));
            assert_eq!(result(&m, got), f[6], "frame result, case {n}");
            let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
            assert_eq!(calls, f[5], "frame calls, case {n}");
        }
        let dig = [
            fnv(&m.mem[SCREEN as usize..SCREEN as usize + 64000]),
            fnv(&m.mem[0x17_0000..0x1B_0000]),
            fnv(&m.mem[0x12_B500..0x12_B510]),
            fnv(&m.mem[KEYS as usize..KEYS as usize + 0x100]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
            fnv(&m.mem[0x12_DA00..0x12_DB00]),
            fnv(&m.mem[OBJS as usize..(OBJS + OBJN) as usize]),
        ];
        let want: Vec<&str> = f[7].split(' ').collect();
        for (i, (g, w)) in dig.iter().zip(want.iter()).enumerate() {
            assert_eq!(&format!("{g:08x}"), w, "digest {i}, case {n}: {}", f[0]);
        }
        cases += 1;
    }
    assert_eq!(cases, 720);
}
