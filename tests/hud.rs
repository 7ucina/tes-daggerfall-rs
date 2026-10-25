//! The view's pictures (icons.c 5CE17, 5DB02, 5D151, 7EDD3, 7ED6C)
//! against the original (harness/gen_hud.py).
use daggerfall::hud::*;
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
mod common;
use common::{fill, fnv, hex};

const DG: (u32, usize) = (0x17_0000, 0x1B_4000 - 0x17_0000);
const SCRATCH: (u32, usize) = (0x3A_0000, 0x10000);
const SCREEN: (u32, usize) = (0x3B_0000, 0x12000);
const VIEWP: u32 = 0x3A_0000;
const ICONS: u32 = 0x3A_8000;
const FACE: u32 = 0x3A_9000;
const BARS: [u32; 3] = [0x3A_9400, 0x3A_9600, 0x3A_9800];
const COMPASS: [u32; 4] = [0x3A_A000, 0x3A_B000, 0x3A_C000, 0x3A_D000];
const HEADING: u32 = 0x3A_E000;
const CAMERA: u32 = 0x3A_E100;
const TARGET: u32 = 0x3A_E200;
const FLAGS: u32 = 0x3A_E300;
const BLOCK: u32 = 0x3A_F000;

struct Rec {
    calls: Vec<String>,
    heading: u32,
}

impl Rec {
    fn log(&mut self, addr: u32, args: &[u32]) {
        let a: String = args.iter().map(|v| format!(" {v:x}")).collect();
        self.calls.push(format!("{addr:x}{a}"));
    }
}

impl HudHooks for Rec {
    fn blit(&mut self, _: &mut Machine, x: u32, y: u32, w: u32, h: u32, src: u32, flag: u32) {
        self.log(0x14_4ED8, &[x, y, w, h, src, flag]);
    }
    fn bar(&mut self, _: &mut Machine, x: u32, y: u32, w: u32, h: u32, src: u32) {
        self.log(0x14_4F68, &[x, y, w, h, src]);
    }
    fn picture(&mut self, _: &mut Machine, x: u32, y: u32, w: u32, h: u32, src: u32) {
        self.log(0x14_4FB4, &[x, y, w, h, src]);
    }
    fn heading(&mut self, _: &mut Machine, x0: u32, z0: u32, x1: u32, z1: u32) -> u32 {
        self.log(0xC_808D, &[x0, z0, x1, z1]);
        self.heading
    }
}

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
}

fn digest(m: &Machine, (a, n): (u32, usize)) -> String {
    format!("{:08x}", fnv(&m.mem[a as usize..a as usize + n]))
}

/// gen_hud.build (`screen`: PART 'screen' - the screen starts as a
/// picture, the clip rectangle and pitch are set, and the pictures are of
/// the game's sizes).
fn build(m: &mut Machine, seed: u32, ui: &[u32], st: &[u32], aim: bool, screen: bool) {
    put(m, SCRATCH.0, &fill(seed as u64, SCRATCH.1));
    if screen {
        put(m, SCREEN.0, &fill((seed ^ 0x3D3D) as u64, SCREEN.1));
        m.w32(0x14_2930, 0x140);
        for (i, v) in [0u32, 0, 320, 200].into_iter().enumerate() {
            m.w32(0x14_2940 + 4 * i as u32, v);
        }
    } else {
        put(m, SCREEN.0, &vec![0; SCREEN.1]);
    }
    for i in 0..200 {
        m.w32(0x14_2950 + 4 * i, 0x140 * i);
    }
    m.w32(0x14_3550, SCREEN.0);
    m.w32(0x19_5BF8, FLAGS);
    m.w16(FLAGS, ui[0] as u16);
    m.w32(0x19_5B68, VIEWP);
    m.w16(VIEWP + 2, ui[1] as u16);
    m.w16(VIEWP + 0xA, ui[2] as u16);
    m.w32(0x19_5B6C, 0x3A_4000);
    m.w8(0x19_6276, ui[3] as u8);
    m.w32(0x19_5D74, ICONS);
    let mut p = ICONS;
    for _ in 0..4 {
        m.w16(p + 0xA, m.r16(p + 0xA) & 0x3FF);
        if screen {
            m.w16(p, m.r16(p) % 0x140);
            m.w16(p + 2, m.r16(p + 2) % 0xC8);
            m.w16(p + 4, m.r16(p + 4) & 0x3F);
            m.w16(p + 6, m.r16(p + 6) & 0x3F);
        }
        p += m.r16(p + 0xA) as u32 + 0xC;
    }
    if screen {
        m.w16(FACE + 4, m.r16(FACE + 4) & 0x3F);
        m.w16(FACE + 6, m.r16(FACE + 6) & 0x3F);
    }
    m.w32(0x19_5B78, FACE);
    for (i, b) in BARS.iter().enumerate() {
        m.w32(0x19_5C7C + 4 * i as u32, *b);
    }
    for (i, c) in COMPASS.iter().enumerate() {
        m.w32(0x19_0904 + 4 * i as u32, *c);
        if !aim {
            m.w16(c + 4, m.r16(c + 4) & 0x1F);
            m.w16(c + 6, m.r16(c + 6) & 0x1F);
        }
    }
    m.w32(0x19_5A98, HEADING);
    m.w16(HEADING + 3, ui[7] as u16);
    m.w8(0x19_6290, ui[4] as u8);
    m.w8(0x19_9D71, ui[5] as u8);
    m.w8(0x19_40D6, ui[6] as u8);
    m.w32(0x19_0C74, ui[8]);
    m.w32(0x19_0C7C, ui[9]);
    m.w32(0x46C, ui[10]);
    m.w32(0x19_5AA4, CAMERA);
    m.w32(0x19_5A7C, if ui[11] != 0 { TARGET } else { 0 });
    m.w32(0x19_5BE0, BLOCK);
    for (off, i) in [(0x7C, 0), (0x7E, 1), (0x9B, 2), (0x20, 3), (0x28, 4), (0x8D, 5), (0x8F, 6)] {
        m.w16(BLOCK + off, st[i] as u16);
    }
    m.w32(0x19_59FC, st[7]);
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut m = Machine::new(&img);
    let (mut cases, mut bars, mut needles, mut spun, mut icons) = (0, 0, 0, 0, 0);
    for line in common::vectors("hud.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        m.mem.copy_from_slice(&base.mem);
        m.dpmi_top = base.dpmi_top;
        m.dos = base.dos.clone();
        let head: Vec<&str> = p[0].split(' ').collect();
        let (case, seed) = (head[0], hex(head[1]));
        m.w32(SEED, seed);
        let ui: Vec<u32> = p[1].split(' ').map(hex).collect();
        let st: Vec<u32> = p[2].split(' ').map(hex).collect();
        build(&mut m, seed, &ui, &st, head.len() > 2, false);
        let spin = m.r32(0x19_0C74);
        let mut h = Rec { calls: Vec::new(), heading: hex(p[3]) };
        let res = draw(&mut m, &mut h);
        if p[4] == "ok" {
            res.unwrap_or_else(|| panic!("case {case}: None"));
        } else {
            assert_eq!(res, None, "case {case}");
        }
        let got = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(got, p[5], "calls, case {case}");
        let ds = format!("{} {} {}", digest(&m, DG), digest(&m, SCREEN), digest(&m, SCRATCH));
        assert_eq!(ds, p[6], "state, case {case}");
        bars += got.matches("144f68 31 ").count().min(1) + got.matches("144f68 39 ").count().min(1);
        needles += got.contains("c808d") as u32;
        spun += (m.r32(0x19_0C74) != spin) as u32;
        icons += got.matches("144f68").count().saturating_sub(got.matches("144f68 31 ").count() + got.matches("144f68 39 ").count() + got.matches("144f68 41 ").count()).min(1);
        cases += 1;
    }
    assert_eq!(cases, 2200);
    assert!(
        bars > 1000 && needles > 200 && spun > 200 && icons > 500,
        "{bars} bars, {needles} pointed, {spun} spun, {icons} hand icons"
    );
}

/// The heading only: the drawing runs the trait's defaults, the ported
/// copies into the screen.
struct Drawn {
    calls: Vec<String>,
    heading: u32,
}

impl HudHooks for Drawn {
    fn heading(&mut self, m: &mut Machine, x0: u32, z0: u32, x1: u32, z1: u32) -> u32 {
        common::log(m, &mut self.calls, format!("c808d {x0:x} {z0:x} {x1:x} {z1:x}"));
        self.heading
    }
}

/// The frame drawn for real (harness/gen_hudscreen.py): XnGine's copies
/// ported, the screen's digest compared - fault lines too, the port
/// rolling back what it wrote past the fault.
#[test]
fn screen_matches_original() {
    let Some(img) = common::image() else { return };
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut m = Machine::new(&img);
    let (mut cases, mut faults) = (0, 0);
    for line in common::vectors("hudscreen.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        m.mem.copy_from_slice(&base.mem);
        m.dpmi_top = base.dpmi_top;
        m.dos = base.dos.clone();
        let head: Vec<&str> = p[0].split(' ').collect();
        let (case, seed) = (head[0], hex(head[1]));
        m.w32(SEED, seed);
        let ui: Vec<u32> = p[1].split(' ').map(hex).collect();
        let st: Vec<u32> = p[2].split(' ').map(hex).collect();
        build(&mut m, seed, &ui, &st, head.len() > 2, true);
        let mut h = Drawn { calls: Vec::new(), heading: hex(p[3]) };
        let res = common::run(&mut m, |m| draw(m, &mut h));
        match p[4] {
            "ok" => {
                res.unwrap_or_else(|| panic!("case {case}: None"));
            }
            "fault" => {
                assert!(res.is_none() && m.latched(), "case {case}: fault expected");
                faults += 1;
            }
            o => panic!("{o}"),
        }
        let got = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(got, p[5], "calls, case {case}");
        let ds = format!("{} {} {}", digest(&m, DG), digest(&m, SCREEN), digest(&m, SCRATCH));
        assert_eq!(ds, p[6], "frame, case {case}");
        cases += 1;
    }
    assert_eq!(cases, 2200);
    assert!(faults > 0);
}
