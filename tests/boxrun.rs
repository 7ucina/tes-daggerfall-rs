//! The modal message box 3EC2A run whole against the original
//! (harness/gen_boxrun.py): a text laid out and drawn into its box with the
//! game's fonts and SPOP/MPOP/BUTTONS art, then frame after frame over the
//! saved screen until answered. Every frame's whole 320 x 200 screen is
//! compared (CDD81's digest), and after the run the screen, DGROUP, the
//! colours, the mouse, the scan codes and the heap.
use daggerfall::machine::Machine;
use daggerfall::msgbox::{self, ModalHooks};
use daggerfall::text::TextHooks;
mod common;
use common::{fnv, hex};

const SCREEN: u32 = 0x1E0_0000;
const FONTBASE: u32 = 0x1E1_0000;
const SPOP: u32 = 0x1E3_0000;
const MPOP: u32 = 0x1E4_0000;
const BUTTONS: u32 = 0x1E4_8000;
const KEYS: u32 = 0x14_2308;
const LIMIT: u32 = 8;
const CODES: [u32; 8] = [0x1c, 0x01, 0x15, 0x31, 0x2e, 0x1d, 0x2d, 0x2a];

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

struct Event {
    buttons: u8,
    x: u16,
    y: u16,
    keys: Vec<u8>,
    /// The held buttons [196279] the input code notes (None: left).
    held: Option<u8>,
    /// y relative to the buttons' y [195F38].
    relative: bool,
}

struct Rec {
    calls: Vec<String>,
    events: Vec<Event>,
    typed: Vec<u32>,
    frames: u32,
}

impl TextHooks for Rec {
    fn quest_symbol(&mut self, _: &mut Machine, _: u32, _: u32, _: u32) -> Option<u32> {
        unreachable!()
    }
    fn building_npc(&mut self, _: &mut Machine, _: u32) -> u32 {
        unreachable!()
    }
}

impl ModalHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            0x12_B136 => {
                common::log(m, &mut self.calls, "12b136".into());
                m.w8(msgbox::MOUSE, 0);
                0
            }
            0x8_C5C9 => {
                let v = if self.typed.is_empty() { 0 } else { self.typed.remove(0) };
                common::log(m, &mut self.calls, format!("8c5c9 {v:x}"));
                v
            }
            0xC_DD81 => {
                self.frames += 1;
                let dig = fnv(&m.mem[SCREEN as usize..SCREEN as usize + 64000]);
                common::log(m, &mut self.calls, format!("cdd81 {:x} {dig:08x}", args[0]));
                if self.frames == LIMIT {
                    m.w8(msgbox::MODE, 0);
                }
                if !self.events.is_empty() {
                    let e = self.events.remove(0);
                    m.w8(msgbox::MOUSE, e.buttons);
                    m.w16(msgbox::MOUSE + 4, e.x);
                    let y = if e.relative { e.y.wrapping_add(m.r16(msgbox::BUTTON_Y)) } else { e.y };
                    m.w16(msgbox::MOUSE + 6, y);
                    for (c, v) in CODES.iter().zip(e.keys.iter()) {
                        m.w8(KEYS + c, *v);
                    }
                    if let Some(held) = e.held {
                        m.w8(msgbox::HELD, held);
                    }
                }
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

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let dir = daggerfall::exe::Image::path().parent().unwrap().join("ARENA2");
    let fonts: Vec<Vec<u8>> = (0..5).map(|i| std::fs::read(dir.join(format!("FONT{i:04}.FNT"))).unwrap()).collect();
    let rci: Vec<Vec<u8>> =
        ["SPOP.RCI", "MPOP.RCI", "BUTTONS.RCI"].iter().map(|f| std::fs::read(dir.join(f)).unwrap()).collect();
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut m = Machine::new(&img);
    m.mem.copy_from_slice(&base.mem);
    m.dpmi_top = base.dpmi_top;
    let mut cases = 0;
    for line in common::vectors("boxrun.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let a: Vec<u32> = f[0].split(' ').skip(1).map(hex).collect();
        let (n, seed, at, kind, style) = (a[0], a[1] as u64, a[2], a[3], a[4]);
        put(&mut m, SCREEN, &common::fill(seed ^ 1, 64000));
        put(&mut m, 0x1FF_0000, &common::fill(seed ^ 0x7f7f, 0x10000));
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
        put(&mut m, SPOP, &rci[0]);
        put(&mut m, MPOP, &rci[1]);
        put(&mut m, BUTTONS, &rci[2]);
        let mut styled = false;
        for wr in f[1].split(' ') {
            let p: Vec<&str> = wr.split(':').collect();
            let (wa, size, v) = (hex(p[0]), p[1].parse::<u32>().unwrap(), hex(p[2]));
            // the style is made current (3F630) after the screen's pointer,
            // before the buttons' art
            if wa == 0x19_5B90 && !styled {
                msgbox::style(&mut m, style);
                styled = true;
            }
            for k in 0..size {
                m.w8(wa + k, (v >> (8 * k)) as u8);
            }
        }
        let text: Vec<u8> = (0..f[2].len() / 2).map(|i| u8::from_str_radix(&f[2][2 * i..2 * i + 2], 16).unwrap()).collect();
        put(&mut m, at, &text);
        let events = if f[3] == "-" {
            Vec::new()
        } else {
            f[3].split(' ')
                .map(|e| {
                    let p: Vec<&str> = e.split(',').collect();
                    Event {
                        buttons: hex(p[0]) as u8,
                        x: hex(p[1]) as u16,
                        y: hex(p[2]) as u16,
                        keys: p[3].bytes().map(|b| b - b'0').collect(),
                        held: (p[4] != "-").then(|| hex(p[4]) as u8),
                        relative: p[5] == "1",
                    }
                })
                .collect()
        };
        let typed = if f[4] == "-" { Vec::new() } else { f[4].split(' ').map(hex).collect() };
        let mut h = Rec { calls: Vec::new(), events, typed, frames: 0 };
        let got = common::run(&mut m, |m| msgbox::open(m, &mut h, at, kind));
        let result = match got {
            Some(()) => "ok",
            None if m.latched() => "fault",
            None => "bound",
        };
        assert_eq!(result, f[6], "result, case {n}");
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, f[5], "calls, case {n}");
        let dig = [
            fnv(&m.mem[SCREEN as usize..SCREEN as usize + 64000]),
            fnv(&m.mem[0x17_0000..0x1B_0000]),
            fnv(&m.mem[0x12_B500..0x12_B510]),
            fnv(&m.mem[0x12_AC00..0x12_AC10]),
            fnv(&m.mem[KEYS as usize..KEYS as usize + 0x100]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
        ];
        let want: Vec<&str> = f[7].split(' ').collect();
        for (i, (g, w)) in dig.iter().zip(want.iter()).enumerate() {
            assert_eq!(&format!("{g:08x}"), w, "digest {i}, case {n}: {}", f[0]);
        }
        cases += 1;
    }
    assert_eq!(cases, 720);
}
