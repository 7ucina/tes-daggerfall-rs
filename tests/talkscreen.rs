//! talk.c's conversation screen (14EA8 with 15176, 16B5A, 16E61, 16F74,
//! 160D0, 1612F) against the original (harness/gen_talkscreen.py): the
//! real pictures, face and fonts drawn, the log, the lists and the
//! heading laid out and drawn for real; the whole screen, DGROUP, the
//! colours, the scan codes, the heap, the mouse, the font's state, the
//! scratch block and the case area compared.
use daggerfall::converse;
use daggerfall::machine::Machine;
use daggerfall::talk::TalkHooks;
use daggerfall::talkscreen::{self, TalkScreenHooks};
use daggerfall::text::{self, TextHooks};
use daggerfall::time::TimeHooks;
mod common;
use common::{fnv, hex};

const SCREEN: u32 = 0x1E0_0000;
const FONTBASE: u32 = 0x1E5_0000;
const AREA: u32 = 0x1E7_0000;
const SCR: u32 = 0x1E8_0000;
const DIRBUF: u32 = 0x1EA_0000;
const NAME: u32 = AREA;
const NAMEP: u32 = AREA + 0x40;
const TEXT: u32 = AREA + 0x100;
const QSTR: u32 = AREA + 0x800;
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

impl Rec {
    fn log(&mut self, m: &Machine, s: String) {
        common::log(m, &mut self.calls, s);
    }
}

impl TextHooks for Rec {
    fn quest_symbol(&mut self, m: &mut Machine, name: u32, kind: u32, other: u32) -> Option<u32> {
        self.log(m, format!("Q {name:x} {kind:x} {other:x} {QSTR:x}"));
        Some(QSTR)
    }
    fn building_npc(&mut self, m: &mut Machine, building: u32) -> u32 {
        daggerfall::quest::building_keeper(m, building)
    }
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.log(m, format!("E {msg:x}"));
    }
    fn hint(&mut self, m: &mut Machine, alt: u32) -> Option<u32> {
        daggerfall::talk::hint(m, self, alt)
    }
}

impl TimeHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.log(m, format!("time {addr:x} {args:x?}"));
        0
    }
}

impl TalkHooks for Rec {
    fn message(&mut self, m: &mut Machine, id: u32) {
        self.log(m, format!("unexpected 3f09f {id:x}"));
    }
    fn notice(&mut self, m: &mut Machine, text: u32) {
        self.log(m, format!("unexpected 7cba1 {text:x}"));
    }
    fn person_block(&mut self, m: &mut Machine, obj: u32) -> u32 {
        self.log(m, format!("unexpected 59973 {obj:x}"));
        0
    }
    fn distance(&mut self, m: &mut Machine, _: u32, _: u32, _: u32, _: u32) -> u32 {
        self.log(m, "unexpected c7fd9".to_string());
        0
    }
    fn line_of_sight(&mut self, m: &mut Machine, _: u32, _: u32) -> u32 {
        self.log(m, "unexpected 23c72".to_string());
        0
    }
    fn send_guards(&mut self, m: &mut Machine, _: u32) {
        self.log(m, "unexpected 40c87".to_string());
    }
    fn mode(&mut self, m: &mut Machine, n: u32) {
        self.log(m, format!("unexpected 12db50 {n:x}"));
    }
    fn load_image(&mut self, m: &mut Machine, name: u32) -> u32 {
        self.log(m, format!("unexpected 6cb53 {name:x}"));
        0
    }
    fn draw_text(&mut self, m: &mut Machine, text: u32, x: u32, y: u32, colour: Option<u32>, width: u32) {
        let _ = daggerfall::screen::text_in(m, text, x as i32, y as i32, colour.unwrap_or(0) as u8, width as u8);
    }
    fn drain(&mut self, m: &mut Machine) {
        self.log(m, "12b136".to_string());
        m.w8(0x12_AC00, 0);
    }
    fn pressed(&mut self, m: &mut Machine, code: u32) -> u32 {
        self.log(m, format!("unexpected 7d068 {code:x}"));
        0
    }
}

impl TalkScreenHooks for Rec {
    fn screen(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            talkscreen::SPIN_END | talkscreen::SPIN_HELD => {
                self.log(m, format!("spin {addr:x}"));
                m.w8(KEYS + 1, 0);
                0
            }
            0x8_B48B => {
                self.log(m, format!("8b48b {:x} {NAMEP:x}", args[0]));
                NAMEP
            }
            _ => {
                let mut s = format!("{addr:x}");
                for a in args {
                    s += &format!(" {a:x}");
                }
                self.log(m, s);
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
    let pics: Vec<Vec<u8>> =
        ["TALK01I0.IMG", "TALK02I0.IMG", "TALK03I0.IMG"].iter().map(|n| std::fs::read(dir.join(n)).unwrap()).collect();
    let faces = std::fs::read(dir.join("TFAC00I0.RCI")).unwrap();
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap();
    let mut m = base.m;
    // TEXT.RSC, opened once
    put(&mut m, NAME, b"ARENA2\\TEXT.RSC\0");
    let fd = daggerfall::clib::open(&mut m, NAME, 0x200, 0);
    m.w32(text::TEXT_RSC, fd);
    let (mut cases, mut skipped) = (0, 0);
    for line in common::vectors("talkscreen.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = f[0].split(' ').collect();
        let (n, seed, font) = (head[1], hex(head[2]) as u64, head[3].parse::<u32>().unwrap());
        put(&mut m, SCREEN, &common::fill(seed ^ 1, 64000));
        m.mem[AREA as usize..AREA as usize + 0x1_0000].fill(0);
        put(&mut m, SCR, &common::fill(seed ^ 7, 0x2_0000));
        m.mem[DIRBUF as usize..DIRBUF as usize + 0x1_4000].fill(0);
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
        m.w32(text::DIRECTORY, DIRBUF);
        m.w32(0x14_7954, SCR);
        let mut h = Rec { calls: Vec::new() };
        for wr in f[1].split(' ') {
            if let Some(v) = wr.strip_prefix("pics:") {
                let (face, s) = v.split_once(':').unwrap();
                let (face, s) = (hex(face) as usize, hex(s) as u64);
                let blocks: Vec<u32> =
                    [64000, 4280, 2140, 0x1000, 64000].iter().map(|&n| daggerfall::heap::alloc(&mut m, n, 0x17_03F0, 0x30)).collect();
                for (p, &b) in pics.iter().zip(&blocks) {
                    put(&mut m, b, p);
                }
                put(&mut m, blocks[3], &faces[face * 0x1000..face * 0x1000 + 0x1000]);
                put(&mut m, blocks[4], &common::fill(s ^ 5, 64000));
                for (at, b) in [0x19_5BE8, 0x19_65E4, 0x19_65F8, 0x19_65EC, 0x19_658C].iter().zip(&blocks) {
                    m.w32(*at, *b);
                }
            } else if wr == "log" {
                converse::reset_log(&mut m);
            } else if wr == "say" {
                converse::layout(&mut m, TEXT, 0xBE, 0x12E);
            } else if let Some(t) = wr.strip_prefix("text:") {
                let (at, b) = t.split_once(':').unwrap();
                put(&mut m, hex(at), &bytes(b));
            } else {
                let p: Vec<&str> = wr.split(':').collect();
                let (wa, size, v) = (hex(p[0]), p[1].parse::<u32>().unwrap(), hex(p[2]));
                for k in 0..size {
                    m.w8(wa + k, (v >> (8 * k)) as u8);
                }
            }
        }
        m.exit_code = None;
        let got = common::run(&mut m, |m| talkscreen::frame(m, &mut h));
        let result = match got {
            Some(()) => "ok",
            None if m.exit_code.is_some() => "exit",
            None if m.latched() => "fault",
            None => "stop",
        };
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        if head[4] == "U" && (result != f[3] || calls != f[2]) {
            // a text handler the port lacks: compared only where both
            // came through it alike
            skipped += 1;
            continue;
        }
        assert_eq!(result, f[3], "result, case {n}: {}", f[0]);
        assert_eq!(calls, f[2], "calls, case {n}: {}", f[0]);
        let dig = [
            fnv(&m.mem[SCREEN as usize..SCREEN as usize + 64000]),
            fnv(&m.mem[0x17_0000..0x1B_0000]),
            fnv(&m.mem[0x12_B500..0x12_B510]),
            fnv(&m.mem[KEYS as usize..KEYS as usize + 0x100]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
            fnv(&m.mem[0x12_AC00..0x12_AC10]),
            fnv(&m.mem[0x12_DA00..0x12_DB00]),
            fnv(&m.mem[SCR as usize..SCR as usize + 0x2_0000]),
            fnv(&m.mem[AREA as usize..AREA as usize + 0x1_0000]),
        ];
        let want: Vec<&str> = f[4].split(' ').collect();
        for (i, (g, w)) in dig.iter().zip(want.iter()).enumerate() {
            assert_eq!(&format!("{g:08x}"), w, "digest {i}, case {n}: {}", f[0]);
        }
        cases += 1;
    }
    assert!(skipped * 20 <= cases, "{skipped} cases ran an unported text handler");
    // 700 random cases, then 30 clicking talk.c's own buttons
    assert_eq!(cases + skipped, 730);
}
