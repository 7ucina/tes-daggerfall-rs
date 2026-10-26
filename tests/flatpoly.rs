//! XnGine's flat drawer 154E20 - corners, clipper and projection 158360,
//! the edge walk 1552A0 and the row spans 155200 through the real span
//! drawers - against the original (harness/gen_flatpoly.py).
use daggerfall::flatpoly::{self, FlatPolyHooks};
use daggerfall::machine::Machine;
use daggerfall::{render, spans};
mod common;
use common::{fill, fnv, hex};

const HEADS: (u32, usize) = (0xF_39E0, 0x10000);
const SURF: (u32, usize) = (0xD_B320, 0x2000);
const RINGS: (u32, usize) = (0x15_8EA0, 0x400);
const CLIPG: (u32, usize) = (0x15_8200, 0x14);
const PAGE: (u32, usize) = (0x3A_0000, 0xA000);
const GLOBS: (u32, usize) = (0x15_4C40, 0x50);
const CODE: (u32, usize) = (0x15_50E0, 0x320);
const CORNER: (u32, usize) = (0x12_0288, 0xC);
const SCREEN: (u32, usize) = (0x3B_0000, 0x11000);
const TOP: (u32, usize) = (0x1FE_0000, 0x20000);
const LIGHTS: (u32, usize) = (0x13_6540, 0x3A0);
const DIGESTS: [(u32, usize); 11] = [HEADS, SURF, RINGS, CLIPG, PAGE, GLOBS, CODE, CORNER, SCREEN, TOP, LIGHTS];
const FLAT: u32 = 0x3A_0000;
const REC: u32 = 0x3A_0100;
const TEX: u32 = 0x1D0_0000;
const SHADES: u32 = 0x1E0_0000;
const TABLE2: u32 = 0x1E1_0000;
const RECIP: u32 = 0x1C0_0000;
const RECIP0: u32 = 0x105_4028;
const RECIP_SITES: [u32; 4] = [0x15_762E, 0x15_780E, 0x15_7B2E, 0x15_7E2E];

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
}

/// gen_flatpoly.setup: the drawers' reciprocal table and the walker's.
fn setup(m: &mut Machine) {
    for i in 1..0x1_0000u32 {
        m.w32(RECIP + 4 * i, 0x100_0000 / i);
    }
    m.w32(RECIP, RECIP0);
    for a in RECIP_SITES {
        m.w32(a, RECIP);
    }
    spans::reciprocals(m);
}

/// gen_flatpoly's 135D00 stub: the record, or the carry when scripted.
struct Rec {
    calls: Vec<String>,
    fail: bool,
}

impl FlatPolyHooks for Rec {
    fn picture(&mut self, m: &mut Machine, file: u32, index: u32, frame: u32) -> Option<u32> {
        common::log(m, &mut self.calls, format!("p {file:x} {index:x} {frame:x}"));
        if self.fail { None } else { Some(REC) }
    }
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) {
        let a: String = args.iter().map(|v| format!(" {v:x}")).collect();
        common::log(m, &mut self.calls, format!("{addr:x}{a}"));
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    setup(&mut base);
    let mut m = Machine::new(&img);
    let mut seen = std::collections::BTreeMap::<String, u32>::new();
    for line in common::vectors("flatpoly.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let (case, seed, aim) = (head[0], hex(head[1]) as u64, head[2]);
        m.mem.copy_from_slice(&base.mem);
        m.dpmi_top = base.dpmi_top;
        m.dos = base.dos.clone();
        put(&mut m, HEADS.0, &fill(seed, HEADS.1));
        put(&mut m, SURF.0, &fill(seed ^ 0x77, SURF.1));
        put(&mut m, RINGS.0, &fill(seed ^ 0x98, RINGS.1));
        put(&mut m, CLIPG.0, &fill(seed ^ 0x55, CLIPG.1));
        put(&mut m, PAGE.0, &fill(seed ^ 0x11, PAGE.1));
        put(&mut m, SCREEN.0, &fill(seed ^ 0x5A5A_5A5A, SCREEN.1));
        put(&mut m, TOP.0, &fill(seed ^ 0x3C3C_3C3C, TOP.1));
        put(&mut m, TEX, &fill(seed ^ 0x7777_7777, 0x20000));
        put(&mut m, SHADES, &fill(seed ^ 0x1313_1313, 0x10000));
        put(&mut m, TABLE2, &fill(seed ^ 0x2121_2121, 0x10000));
        put(&mut m, LIGHTS.0, &fill(seed ^ 0x3535_3535, LIGHTS.1));
        let hw: Vec<u32> = p[1].split(' ').map(hex).collect();
        m.w32(0x14_2934, hw[0]);
        m.w32(0x14_2948, hw[1]);
        m.w32(0x14_2930, 0x140);
        render::reset_spans(&mut m);
        for i in 0..200 {
            m.w32(0x14_2950 + 4 * i, 0x140 * i);
        }
        m.w32(0x14_3550, SCREEN.0 + 0x400);
        let mut fail = false;
        for w in p[2].split(' ') {
            let (a, v) = w.split_once('=').unwrap();
            let (a, v) = (hex(a), hex(v));
            match a {
                1 => fail = v != 0,
                _ => m.w32(a, v),
            }
        }
        let mut h = Rec { calls: Vec::new(), fail };
        let res = common::run(&mut m, |m| flatpoly::flat(m, &mut h, FLAT)).map(|c| format!("ok:{}", c as u8));
        let ctx = format!("case {case}: {}", &line[..line.len().min(300)]);
        match p[3] {
            "hang" => panic!("{ctx}: a hang line"),
            "fault" => {
                assert_eq!(res, None, "{ctx}");
                assert!(m.latched(), "{ctx}: not stopped at a fault");
            }
            "bound" => {
                assert_eq!(res, None, "{ctx}");
                assert!(m.bounded(), "{ctx}: not stopped at the bound");
            }
            out => assert_eq!(res.as_deref(), Some(out), "{ctx}"),
        }
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, p[4], "calls, {ctx}");
        let digs: Vec<String> =
            DIGESTS.iter().map(|(a, n)| format!("{:08x}", fnv(&m.mem[*a as usize..*a as usize + n]))).collect();
        if std::env::var("FP_DUMP").ok().as_deref() == Some(case) {
            for (a, k) in [PAGE, GLOBS, CODE, CORNER, RINGS, SCREEN] {
                let hex: String = m.mem[a as usize..a as usize + k].iter().map(|b| format!("{b:02x}")).collect();
                eprintln!("D {a:x} {hex}");
            }
        }
        let want: Vec<&str> = p[5].split(' ').collect();
        for (i, (d, w)) in digs.iter().zip(&want).enumerate() {
            assert_eq!(d, w, "digest {i} ({:x}), {ctx}", DIGESTS[i].0);
        }
        let drew = if fnv(&m.mem[SCREEN.0 as usize..SCREEN.0 as usize + SCREEN.1])
            != fnv(&fill(seed ^ 0x5A5A_5A5A, SCREEN.1))
        {
            " drew"
        } else {
            ""
        };
        let walked = if m.r32(0x15_4C4C) != 0 { " walked" } else { "" };
        *seen.entry(format!("{aim} {}{walked}{drew}", p[3])).or_default() += 1;
    }
    eprintln!("{seen:?}");
}
