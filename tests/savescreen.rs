//! The save and load screen (loadsave.c 7B222..7B9A0) against the
//! original (harness/gen_savescreen.py): the screen or one of its parts
//! with scripted slots, mouse reads, keys per frame and the box's answer;
//! the calls, the result and the screen, DGROUP, the colours, the scan
//! codes and their latches, the heap, the font's state, the pen, the
//! thumbnails and the names compared.
use daggerfall::machine::Machine;
use daggerfall::savescreen::{self, SaveScreenHooks};
mod common;
use common::{fnv, hex};

const SCREEN: u32 = 0x1E0_0000;
const THUMBS: u32 = 0x1E2_0000;
const NAMES: u32 = 0x1E3_0000;
const ARROW: u32 = 0x1E4_0000;
const FONTBASE: u32 = 0x1E7_0000;
const KEYS: u32 = 0x14_2308;
const LATCH: u32 = 0x19_0484;
const LIMIT: u32 = 12;
const FILES: [(&str, u32); 2] = [("load00i0.img", 0x1E1_0000), ("save00i0.img", 0x1E1_FC00)];

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn cstr(m: &Machine, mut a: u32) -> String {
    let mut s = String::new();
    while m.r8(a) != 0 && s.chars().count() < 64 {
        s.push(m.r8(a) as char);
        a += 1;
    }
    s
}

fn name_bytes(seed: u64, slot: u32) -> Vec<u8> {
    let b = common::fill(seed ^ (0x80 | slot as u64), 0x20);
    let n = (b[0] % 0x1F) as usize;
    let mut out: Vec<u8> = b[1..n + 1].iter().map(|x| 0x61 + x % 26).collect();
    out.resize(0x20, 0);
    out
}

struct Rec {
    calls: Vec<String>,
    mouse: Vec<(u8, u16, u16)>,
    keys: Vec<Option<(u32, u8)>>,
    frames: u32,
    images: u32,
    names: u32,
    answer: u8,
    seed: u64,
    open: (bool, u32),
    nofile: String,
}

impl SaveScreenHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        let (line, ret) = match addr {
            0x6_CB53 => {
                let name = cstr(m, a(0)).to_lowercase();
                let v = if name == self.nofile { 0 } else { FILES.iter().find(|f| f.0 == name).map_or(0, |f| f.1) };
                (format!("6cb53 {:x} {:x} {v:x}", a(0), a(1)), v)
            }
            0x9_DC59 => {
                let path = cstr(m, a(0));
                let slot = path.as_bytes().get(4).map_or(0, |c| (*c as u32).wrapping_sub(0x30));
                let image = path.to_lowercase().ends_with("image.raw");
                let set = if image { self.images } else { self.names };
                let v = if slot < 6 && set >> slot & 1 != 0 { 0x10 + slot } else { 0xFFFF_FFFF };
                self.open = (image, slot);
                (format!("9dc59 {path} {:x} {v:x}", a(1)), v)
            }
            0xA_00CB => {
                let (image, slot) = self.open;
                let n = a(2) as usize;
                let data = if image {
                    common::fill(self.seed ^ (0x40 | slot as u64), n)
                } else {
                    name_bytes(self.seed, slot)[..n.min(0x20)].to_vec()
                };
                for (k, b) in data.iter().enumerate() {
                    m.w8(a(1).wrapping_add(k as u32), *b);
                }
                (format!("a00cb {:x} {:x} {:x}", a(0), a(1), a(2)), a(2))
            }
            0x9_DEA7 => (format!("9dea7 {:x}", a(0)), 0),
            0x12_B136 => {
                if self.mouse.is_empty() {
                    m.w8(0x12_AC00, 0);
                } else {
                    let (b, x, y) = self.mouse.remove(0);
                    m.w8(0x12_AC00, b);
                    m.w16(0x12_AC04, x);
                    m.w16(0x12_AC06, y);
                }
                ("12b136".into(), 0)
            }
            0xC_DD81 => {
                common::log(m, &mut self.calls, format!("cdd81 {:x}", a(0)));
                self.frames += 1;
                if self.frames > LIMIT {
                    m.bound_stop();
                } else if !self.keys.is_empty() {
                    if let Some((k, v)) = self.keys.remove(0) {
                        m.w8(KEYS + k, v);
                    }
                }
                return 0;
            }
            0x3_EC2A => {
                let s = format!("3ec2a {:x} {:x} {}", a(0), a(1), cstr(m, a(0)));
                m.w8(0x19_966C, self.answer);
                (s, 0)
            }
            _ => {
                let n = match addr {
                    0x7_A983 => 1,
                    0x7_A638 => 2,
                    0x6_9938 => 3,
                    _ => 0,
                };
                let mut s = format!("{addr:x}");
                for i in 0..n {
                    s += &format!(" {:x}", a(i));
                }
                (s, 0)
            }
        };
        common::log(m, &mut self.calls, line);
        ret
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let dir = daggerfall::exe::Image::path().parent().unwrap().join("ARENA2");
    let fonts: Vec<Vec<u8>> = (0..5).map(|i| std::fs::read(dir.join(format!("FONT{i:04}.FNT"))).unwrap()).collect();
    let files: Vec<Vec<u8>> = FILES.iter().map(|f| std::fs::read(dir.join(f.0.to_uppercase())).unwrap()).collect();
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut m = Machine::new(&img);
    m.mem.copy_from_slice(&base.mem);
    m.dpmi_top = base.dpmi_top;
    let mut cases = 0;
    for line in common::vectors("savescreen.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let a: Vec<u32> = f[0].split(' ').skip(1).map(hex).collect();
        let (n, seed, addr) = (a[0], a[1] as u64, a[2]);
        let (eax, edx, ebx, ecx) = (a[3], a[4], a[5], a[6]);
        put(&mut m, SCREEN, &common::fill(seed ^ 1, 64000));
        put(&mut m, THUMBS, &common::fill(seed ^ 2, 6 * 4000));
        put(&mut m, NAMES, &common::fill(seed ^ 3, 0xD800));
        put(&mut m, ARROW, &common::fill(seed ^ 4, 100));
        put(&mut m, KEYS, &[0; 0x100]);
        put(&mut m, LATCH, &[0; 0x100]);
        for (k, file) in FILES.iter().enumerate() {
            put(&mut m, file.1, &files[k]);
        }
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
        let mut nofile = String::new();
        for wr in f[1].split(' ') {
            let p: Vec<&str> = wr.split(':').collect();
            if p[0] == "nofile" {
                nofile = p[1].to_string();
                continue;
            }
            let (wa, size, v) = (hex(p[0]), p[1].parse::<u32>().unwrap(), hex(p[2]));
            for k in 0..size {
                m.w8(wa + k, (v >> (8 * k)) as u8);
            }
        }
        let s: Vec<u32> = f[2].split(' ').map(hex).collect();
        let mut h = Rec {
            calls: Vec::new(),
            mouse: Vec::new(),
            keys: Vec::new(),
            frames: 0,
            images: s[0],
            names: s[1],
            answer: s[2] as u8,
            seed,
            open: (false, 0),
            nofile,
        };
        if f[3] != "-" {
            for t in f[3].split(' ') {
                let v: Vec<u32> = t.split(',').map(hex).collect();
                h.mouse.push((v[0] as u8, v[1] as u16, v[2] as u16));
            }
        }
        if f[4] != "-" {
            for t in f[4].split(' ') {
                h.keys.push(if t == "-" {
                    None
                } else {
                    let v: Vec<u32> = t.split(',').map(hex).collect();
                    Some((v[0], v[1] as u8))
                });
            }
        }
        let got = common::run(&mut m, |m| match addr {
            0x7_B222 => savescreen::run(m, &mut h, eax).map(|_| 0),
            0x7_B75C => savescreen::draw(m, eax, edx, ebx).map(|_| 0),
            0x7_B5AF => savescreen::slot(m, &mut h, eax, edx, ebx, ecx),
            0x7_B624 => savescreen::act(m, &mut h, edx, ebx),
            0x7_B72D => Some(savescreen::cancel(m)),
            _ => panic!("{addr:x}"),
        });
        let result = match got {
            Some(_) if addr == 0x7_B222 || addr == 0x7_B75C => "ok".to_string(),
            Some(v) => format!("ok {v:x}"),
            None if m.bounded() => "bound".into(),
            None if m.latched() => "fault".into(),
            None => "stop".into(),
        };
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, f[5], "calls, case {n}: {}", f[0]);
        assert_eq!(result, f[6], "result, case {n}: {}", f[0]);
        let dig = [
            fnv(&m.mem[SCREEN as usize..SCREEN as usize + 64000]),
            fnv(&m.mem[0x17_0000..0x1B_0000]),
            fnv(&m.mem[0x12_B500..0x12_B510]),
            fnv(&m.mem[KEYS as usize..KEYS as usize + 0x100]),
            fnv(&m.mem[LATCH as usize..LATCH as usize + 0x100]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
            fnv(&m.mem[0x12_DA00..0x12_DB00]),
            fnv(&m.mem[0x14_2928..0x14_2930]),
            fnv(&m.mem[THUMBS as usize..THUMBS as usize + 6 * 4000]),
            fnv(&m.mem[NAMES as usize..NAMES as usize + 0xD800]),
            fnv(&m.mem[0x12_AC00..0x12_AC08]),
        ];
        let want: Vec<&str> = f[7].split(' ').collect();
        assert_eq!(want.len(), dig.len(), "digests, case {n}");
        for (i, (g, w)) in dig.iter().zip(want.iter()).enumerate() {
            assert_eq!(&format!("{g:08x}"), w, "digest {i}, case {n}: {}", f[0]);
        }
        cases += 1;
    }
    assert!(cases > 0);
}
