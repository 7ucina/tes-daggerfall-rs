//! The Mages Guild's spell shop against the original
//! (harness/gen_spellshop.py): each case on a pool-backed world restored
//! first, its writes made in the generator's order; the drawing run for
//! real (the picture copy, the fonts, the texts, the icons and strips:
//! screen.rs, spellbook.rs, image.rs) with the game's fonts; the result,
//! the calls by address, DGROUP, the arena, the screen (every pixel) and
//! the work area compared, faults included.
use std::collections::VecDeque;

use daggerfall::machine::Machine;
use daggerfall::spellshop::{self, ShopHooks};
mod common;
use common::{fnv, hex, PoolWorld};

const FRAMES: u32 = 6;
const WORK: usize = 0x3A_0000;
const SCR: usize = 0x3C_0000;
const FONTBASE: u32 = 0x1E4_0000;

#[derive(Default)]
struct Rec {
    calls: Vec<String>,
    pics: VecDeque<u32>,
    picks: VecDeque<u32>,
    mouse: VecDeque<[u32; 5]>,
    listed: u32,
    frames: u32,
}

impl Rec {
    fn log(&mut self, tag: &str, v: &[u32]) {
        let mut s = tag.to_string();
        for x in v {
            s += &format!(" {x:x}");
        }
        self.calls.push(s);
    }
}

impl ShopHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, a: &[u32]) -> u32 {
        let arg = |i: usize| a.get(i).copied().unwrap_or(0);
        match addr {
            0x6_CB53 => {
                let p = self.pics.pop_front().unwrap_or(0);
                self.log("L", &[arg(0), arg(1), p]);
                return p;
            }
            0x6_FDBE => {
                let v = self.listed;
                self.log("G", &[v]);
                return v;
            }
            0x14_4F68 => {
                let _ = daggerfall::screen::blit(m, arg(0) as i32, arg(1) as i32, arg(2) as i32, arg(3) as i32, arg(4));
            }
            0x12_DB50 => {
                daggerfall::screen::font_select(m, arg(0));
            }
            0x7_D53F => {
                let v = self.picks.pop_front().unwrap_or(0xFFFF_FFFF);
                self.log("K", &[arg(0), v]);
                return v;
            }
            0x6_F9EF => self.log("Z", &[]),
            0x4_25F2 => {
                self.log("N", &[]);
                let st = self.mouse.pop_front().unwrap_or([0; 5]);
                m.w8(0x12_AC00, st[0] as u8);
                m.w16(0x12_AC04, st[1] as u16);
                m.w16(0x12_AC06, st[2] as u16);
                m.w8(0x19_6279, st[3] as u8);
                m.w8(0x14_2309, st[4] as u8);
            }
            0x8_1425 => self.log("W", &[]),
            0xC_DD81 => {
                self.log("V", &[arg(0)]);
                self.frames += 1;
                if self.frames >= FRAMES {
                    m.bound_stop();
                }
            }
            0xC_D20E => {
                let _ = daggerfall::spellbook::icon(m, arg(0), arg(1), arg(2));
            }
            0xC_E31C => {
                let _ = daggerfall::image::copy_block(m, arg(0), arg(1), arg(2), arg(3), arg(4));
            }
            0x7_CA1F => {
                let _ = daggerfall::screen::text_in(m, arg(0), arg(1) as i32, arg(2) as i32, arg(3) as u8, arg(4) as u8);
            }
            0x7_CA85 => {
                let _ = daggerfall::screen::text_centred_in(m, arg(0), arg(1) as i32, arg(2) as i32, arg(3) as u8, arg(4) as u8);
            }
            0x3_F09F => self.log("B", &[arg(0), arg(1)]),
            0x6_FD5B | 0x6_FD7A | 0x6_FD9C | 0x4_1D27 => self.calls.push(format!("H {addr:x}")),
            _ => panic!("unexpected call {addr:x}"),
        }
        0
    }
}

fn list(s: &str) -> VecDeque<u32> {
    if s.is_empty() || s == "-" {
        return VecDeque::new();
    }
    s.split(',').map(hex).collect()
}

#[test]
fn matches_original() {
    let Some(mut pw) = PoolWorld::new() else { return };
    let mut seen = std::collections::BTreeMap::new();
    let mut cases = 0;
    let dir = daggerfall::exe::Image::path().parent().unwrap().join("ARENA2");
    let fonts: Vec<Vec<u8>> = (0..5).map(|i| std::fs::read(dir.join(format!("FONT{i:04}.FNT"))).unwrap()).collect();
    for line in common::vectors("spellshop.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let op = head[2];
        let args: Vec<u32> = head[3..].iter().filter(|s| **s != "-").map(|s| hex(s)).collect();
        pw.restore();
        pw.m.mem[SCR..SCR + 0xFA00].fill(0);
        pw.m.mem[WORK..WORK + 0x1_0000].fill(0);
        {
            let m = &mut pw.m;
            for i in 0..200 {
                m.w32(0x14_2950 + 4 * i, 320 * i);
            }
            m.w32(0x14_2930, 320);
            for (i, v) in [0u32, 0, 319, 199].iter().enumerate() {
                m.w32(0x14_2940 + 4 * i as u32, *v);
            }
            daggerfall::screen::font_reset(m);
            for (i, font) in fonts.iter().enumerate() {
                let fa = FONTBASE + i as u32 * 0x4000;
                for (k, b) in font.iter().enumerate() {
                    m.w8(fa + k as u32, *b);
                }
                m.w32(daggerfall::screen::FONTS + 4 * i as u32, fa);
            }
        }
        pw.player();
        for wr in p[1].split(' ').filter(|s| !s.is_empty()) {
            let f: Vec<&str> = wr.split(':').collect();
            if f[0] == "fill" {
                let (a, n, seed) = (hex(f[1]), hex(f[2]), hex(f[3]));
                for (i, b) in common::fill(seed as u64, n as usize).iter().enumerate() {
                    pw.m.w8(a + i as u32, *b);
                }
            } else if f[0] == "a" {
                let v = daggerfall::heap::alloc(&mut pw.m, 0x40, 0x17_5EAA, 1);
                assert_eq!(v, hex(f[2]), "alloc: {line:.200}");
                pw.m.w32(hex(f[1]), v);
            } else {
                let (a, size, v) = (hex(f[0]), hex(f[1]), hex(f[2]));
                for i in 0..size {
                    pw.m.w8(a + i, (v >> (8 * i)) as u8);
                }
            }
        }
        let mut h = Rec::default();
        for part in p[2].split(' ') {
            let (k, v) = part.split_once(':').unwrap();
            match k {
                "listed" => h.listed = hex(v),
                "pics" => h.pics = list(v),
                "picks" => h.picks = list(v),
                "mouse" if v != "-" => {
                    h.mouse = v
                        .split(',')
                        .map(|t| {
                            let q: Vec<u32> = t.split('.').map(hex).collect();
                            [q[0], q[1], q[2], q[3], q[4]]
                        })
                        .collect()
                }
                _ => {}
            }
        }
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        let m = &mut pw.m;
        let r: Option<Option<u32>> = m.guard(|m| match op {
            "run" => spellshop::run(m, &mut h).map(|_| 0),
            "open" => spellshop::open(m, &mut h).map(|_| 0),
            "frame" => spellshop::frame(m, &mut h).map(|_| 0),
            "close" => Some(spellshop::close(m)),
            "page" => spellshop::page(m, &mut h, a(0)).map(|_| 0),
            "help" => {
                spellshop::effect_help(m, &mut h, a(0));
                Some(0)
            }
            _ => panic!("op {op}"),
        });
        let res = match r.flatten() {
            _ if m.bounded() => "bound".to_string(),
            Some(v) if op == "close" => format!("ok {v:x}"),
            Some(_) => "ok".to_string(),
            None if m.exit_code == Some(10) => {
                h.calls.push("X".into());
                "exit".to_string()
            }
            None => "fault".to_string(),
        };
        *seen.entry(format!("{op} {}", res.split(' ').next().unwrap())).or_insert(0) += 1;
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(res, p[3], "result: {line:.300}");
        assert_eq!(calls, p[4], "calls: {line:.900}");
        let dig = format!(
            "{} {:08x} {:08x} {:08x}",
            pw.digests(),
            fnv(&pw.m.mem[SCR..SCR + 0xFA00]),
            fnv(&pw.m.mem[WORK..WORK + 0x1_0000]),
            fnv(&pw.m.mem[0x12_B500..0x12_B510])
        );
        assert_eq!(dig, p[5], "digests: {line:.300}");
        cases += 1;
    }
    eprintln!("{seen:?}");
    assert_eq!(cases, 1050);
}
