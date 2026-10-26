//! The potion maker's frame 8F31F against the original
//! (harness/gen_potionmaker.py): MASK00I0.IMG shaded on, the potion's name
//! and the gold, the offered ingredients gathered from the player's objects
//! and the chosen ones drawn (their pictures with shadows, their names),
//! the box when there is nothing, the pick list's answer, escape, the
//! buttons and the clicks on the ingredients; the whole screen, DGROUP, the
//! colours, the scan codes, the heap, the mouse and the font's state
//! compared.
use daggerfall::itemgen::ItemHooks;
use daggerfall::machine::Machine;
use daggerfall::potionmaker::{self, PotionHooks};
mod common;
use common::{fnv, hex};

const SCREEN: u32 = 0x1E0_0000;
const BACK: u32 = 0x1E1_0000;
const SHADE: u32 = 0x1E3_0000;
const FONTBASE: u32 = 0x1E4_0000;
const RECS: u32 = 0x1E5_0000;
const PICS: u32 = 0x1E6_0000;
const PLAYER: u32 = 0x1E8_0000;
const POBJ: u32 = 0x1E8_1000;
const OBJS: u32 = 0x1E9_0000;
const ANSWERS: u32 = 0x1FF_8000;
const KEYS: u32 = 0x14_2308;
const GLOBALS: [(u32, usize); 5] = [(0x19_0CF2, 1), (0x19_626D, 2), (0x19_5F28, 2), (0x19_62AB, 1), (0x18_8A40, 0x90)];

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

struct Rec {
    calls: Vec<String>,
}

impl Rec {
    fn log(&mut self, m: &Machine, addr: u32, args: &[u32]) {
        let mut s = format!("{addr:x}");
        for a in args {
            s += &format!(" {a:x}");
        }
        common::log(m, &mut self.calls, s);
    }
}

impl ItemHooks for Rec {
    fn magic_item(&mut self, m: &mut Machine, item: u32, arg: u32) {
        let _ = item;
        self.log(m, 0x6_0430, &[arg]);
    }
    fn artifact(&mut self, m: &mut Machine, item: u32, arg: u32) {
        let _ = item;
        self.log(m, 0x6_077F, &[arg]);
    }
    fn book(&mut self, m: &mut Machine, item: u32, kind: u32) {
        let _ = item;
        self.log(m, 0x5_F75B, &[kind]);
    }
}

impl PotionHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            potionmaker::SPIN_CLOSE => {
                common::log(m, &mut self.calls, format!("spin {addr:x}"));
                m.w8(KEYS + 1, 0);
                0
            }
            0x6_CB53 => {
                common::log(m, &mut self.calls, "6cb53".into());
                BACK
            }
            0x13_5D00 => RECS + (args[0].wrapping_mul(3).wrapping_add(args[1]) % 8) * 0x20,
            0x3_92AD => {
                let v = m.r32(ANSWERS);
                common::log(m, &mut self.calls, format!("392ad={v:x}"));
                v
            }
            0x9_046D => {
                let v = m.r32(ANSWERS + 4);
                common::log(m, &mut self.calls, format!("9046d {:x}={v:x}", args[0]));
                v
            }
            _ => {
                self.log(m, addr, args);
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
    let background = std::fs::read(dir.join("MASK00I0.IMG")).unwrap();
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut m = Machine::new(&img);
    m.mem.copy_from_slice(&base.mem);
    m.dpmi_top = base.dpmi_top;
    let mut cases = 0;
    for line in common::vectors("potionmaker.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let a: Vec<u32> = f[0].split(' ').skip(1).map(hex).collect();
        let (n, seed) = (a[0], a[1] as u64);
        put(&mut m, SCREEN, &common::fill(seed ^ 1, 64000));
        put(&mut m, 0x1FF_0000, &common::fill(seed ^ 0x7f7f, 0x10000));
        put(&mut m, KEYS, &[0; 0x100]);
        put(&mut m, BACK, &background);
        put(&mut m, SHADE, &common::fill(seed ^ 2, 0x2000));
        put(&mut m, RECS, &common::fill(seed ^ 3, 0x100));
        put(&mut m, PICS, &common::fill(seed ^ 4, 0x10000));
        put(&mut m, PLAYER, &common::fill(seed ^ 5, 0x200));
        put(&mut m, POBJ, &[0; 0x100]);
        put(&mut m, OBJS, &common::fill(seed ^ 6, 0x2_1000));
        for (a, k) in GLOBALS {
            put(&mut m, a, &vec![0; k]);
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
        let mut h = Rec { calls: Vec::new() };
        for wr in f[1].split(' ') {
            if let Some(kind) = wr.strip_prefix("open:") {
                // the maker opened first (8F246 with a kind), its calls not
                // logged
                common::run(&mut m, |m| Some(potionmaker::open(m, &mut h, hex(kind))));
                h.calls.clear();
                continue;
            }
            let p: Vec<&str> = wr.split(':').collect();
            let (wa, size, v) = (hex(p[0]), p[1].parse::<u32>().unwrap(), hex(p[2]));
            for k in 0..size {
                m.w8(wa + k, (v >> (8 * k)) as u8);
            }
        }
        let got = common::run(&mut m, |m| potionmaker::frame(m, &mut h));
        if m.exit_code.is_some() {
            // 5E540's box: the game ends
            h.calls.push("E".into());
        }
        let result = match got {
            _ if m.exit_code.is_some() => "exit",
            Some(()) => "ok",
            None if m.latched() => "fault",
            None => "stop",
        };
        assert_eq!(result, f[3], "result, case {n}");
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, f[2], "calls, case {n}");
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
    assert_eq!(cases, 900);
}
