//! click.c's screens (repair 75968, daedra 75BF2, the generic menu
//! 76826), the pick popup (7D24F, 75101 with 392AD) and the rumour ticker
//! 13C56 against the original (harness/gen_clickscreen.py): the real
//! pictures drawn, the buttons' handlers and closes, the list's input and
//! drawing; the whole screen, DGROUP, the colours, the scan codes, the
//! heap, the mouse and the font's state compared.
use daggerfall::building::BuildingHooks;
use daggerfall::clickscreen::{self, Screen};
use daggerfall::machine::Machine;
use daggerfall::ticker;
mod common;
use common::{fnv, hex};

const SCREEN: u32 = 0x1E0_0000;
const PICS: u32 = 0x1E1_0000;
const FONTBASE: u32 = 0x1E5_0000;
const TEXTS: u32 = 0x1E6_0000;
const KEYS: u32 = 0x14_2308;
/// The pictures by their names' addresses, each in its own 64K.
const NAMES: [(u32, &str); 4] =
    [(0x17_62DD, "REPR01I0.IMG"), (0x17_62EA, "DAED00I0.IMG"), (0x17_6322, "GNRC01I0.IMG"), (0x17_6A1A, "PICK00I0.IMG")];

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
            clickscreen::SPIN_REPAIR | clickscreen::SPIN_DAEDRA | clickscreen::SPIN_MENU => {
                common::log(m, &mut self.calls, format!("spin {addr:x}"));
                m.w8(KEYS + 1, 0);
                0
            }
            0x6_CB53 => {
                let at = NAMES.iter().position(|&(a, _)| a == args[0]).map_or(0, |i| PICS + 0x1_0000 * i as u32);
                common::log(m, &mut self.calls, format!("6cb53 {:x} {:x} {:x}", args[0], args[1], at));
                at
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
    let pics: Vec<Vec<u8>> = NAMES.iter().map(|(_, n)| std::fs::read(dir.join(n)).unwrap()).collect();
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut m = Machine::new(&img);
    m.mem.copy_from_slice(&base.mem);
    m.dpmi_top = base.dpmi_top;
    let mut cases = 0;
    for line in common::vectors("clickscreen.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = f[0].split(' ').collect();
        let (n, op, seed, font) = (head[1], head[2], hex(head[3]) as u64, head[4].parse::<u32>().unwrap());
        put(&mut m, SCREEN, &common::fill(seed ^ 1, 64000));
        for (i, p) in pics.iter().enumerate() {
            let at = PICS + 0x1_0000 * i as u32;
            put(&mut m, at, p);
            put(&mut m, at + p.len() as u32, &vec![0; 0x1_0000 - p.len()]);
        }
        put(&mut m, TEXTS, &common::fill(seed ^ 3, 0x2000));
        put(&mut m, KEYS, &[0; 0x100]);
        for i in 0..200 {
            m.w32(0x14_2950 + 4 * i, 320 * i);
        }
        m.w32(0x14_2930, 320);
        for (i, v) in [0u32, 0, 319, 199].iter().enumerate() {
            m.w32(0x14_2940 + 4 * i as u32, *v);
        }
        daggerfall::screen::font_reset(&mut m);
        for (i, ft) in fonts.iter().enumerate() {
            let fa = FONTBASE + i as u32 * 0x4000;
            put(&mut m, fa, ft);
            m.w32(daggerfall::screen::FONTS + 4 * i as u32, fa);
        }
        daggerfall::screen::font_select(&mut m, font);
        m.w32(daggerfall::screen::SCREEN, SCREEN);
        let mut h = Rec { calls: Vec::new() };
        for wr in f[1].split(' ') {
            if let Some(arg) = wr.strip_prefix("open:") {
                // the screen opened first, its calls not logged
                let arg = hex(arg);
                let _ = common::run(&mut m, |m| {
                    Some(match op {
                        "repair" => daggerfall::building::repair_screen(m, &mut h, arg),
                        "daedra" => daggerfall::building::daedra_screen(m, &mut h, arg),
                        _ => daggerfall::building::menu_screen(m, &mut h, arg),
                    })
                });
                h.calls.clear();
            } else if let Some(t) = wr.strip_prefix("text:") {
                let (at, b) = t.split_once(':').unwrap();
                put(&mut m, hex(at), &bytes(b));
            } else if let Some(t) = wr.strip_prefix("popup:") {
                put(&mut m, TEXTS, &bytes(t));
                let _ = common::run(&mut m, |m| {
                    clickscreen::open(m, &mut h, TEXTS);
                    Some(())
                });
            } else if let Some(at) = wr.strip_prefix("start:") {
                let _ = common::run(&mut m, |m| {
                    ticker::start(m, hex(at));
                    Some(())
                });
            } else if let Some(size) = wr.strip_prefix("block:") {
                daggerfall::heap::alloc(&mut m, hex(size), 0x17_02CC, 0x30);
            } else {
                let p: Vec<&str> = wr.split(':').collect();
                let (wa, size, v) = (hex(p[0]), p[1].parse::<u32>().unwrap(), hex(p[2]));
                for k in 0..size {
                    m.w8(wa + k, (v >> (8 * k)) as u8);
                }
            }
        }
        let got = common::run(&mut m, |m| match op {
            "repair" => clickscreen::frame(m, &mut h, Screen::Repair),
            "daedra" => clickscreen::frame(m, &mut h, Screen::Daedra),
            "menu" => clickscreen::frame(m, &mut h, Screen::Menu),
            "popup" => clickscreen::popup_frame(m, &mut h),
            _ => ticker::frame(m),
        });
        let result = match got {
            Some(()) => "ok",
            None if m.latched() => "fault",
            None => "stop",
        };
        assert_eq!(result, f[3], "result, case {n}: {}", f[0]);
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, f[2], "calls, case {n}: {}", f[0]);
        let dig = [
            fnv(&m.mem[SCREEN as usize..SCREEN as usize + 64000]),
            fnv(&m.mem[0x17_0000..0x1B_0000]),
            fnv(&m.mem[0x12_B500..0x12_B510]),
            fnv(&m.mem[KEYS as usize..KEYS as usize + 0x100]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
            fnv(&m.mem[0x12_AC00..0x12_AC10]),
            fnv(&m.mem[0x12_DA00..0x12_DB00]),
        ];
        let want: Vec<&str> = f[4].split(' ').collect();
        for (i, (g, w)) in dig.iter().zip(want.iter()).enumerate() {
            assert_eq!(&format!("{g:08x}"), w, "digest {i}, case {n}: {}", f[0]);
        }
        cases += 1;
    }
    assert_eq!(cases, 1050);
}
