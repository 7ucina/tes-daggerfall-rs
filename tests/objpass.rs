//! XnGine's object pass 140284 - the S-buffer occlusion test 140910, the
//! object's matrix, its frame and planes, its polygons (1403AF), the
//! lights 140606 and the scaled matrix 1406D6 - against the original
//! (harness/gen_objpass.py, gen_poly.py's PART 'obj'); and blocks 4 and
//! 5's frames, 12A870 with objects queued: 12A7D0's walk through 140284
//! and 12A814's through 154E20 (flatpoly.rs, real flats in block 5) as
//! render.rs wires them.
use daggerfall::machine::Machine;
use daggerfall::objpass;
use daggerfall::poly::{self, PolyHooks};
use daggerfall::render::{self, reset_spans, RenderHooks, HEAD_ROWS, PITCH, WIDTH};
use daggerfall::spans::reciprocals;
mod common;
use common::{fill, fnv, hex};

const HEADS: (u32, usize) = (0xF_39E0, 0x10000);
const SURF: (u32, usize) = (0xD_B320, 0x2000);
const VERTS: (u32, usize) = (0xC_EAC0, 0x9000);
const RINGS: (u32, usize) = (0x15_8EA0, 0x400);
const CLIPG: (u32, usize) = (0x15_8200, 0x14);
const GLOB: [u32; 5] = [0x15_B980, 0x15_B984, 0xC_EA60, 0xC_EA64, 0xC_EA4C];
const PATCH: (u32, usize) = (0x14_0400, 0x140);
const WALKER: (u32, usize) = (0x15_B9C0, 0xE0);
const SCRATCH: (u32, usize) = (0x3A_0000, 0x10000);
const TOP: (u32, usize) = (0x1FF_0000, 0x10000);
const QUEUE: (u32, usize) = (0x13_F784, 0x400);
const CLEAR: (u32, usize) = (0x14_0A28, 0x1808);
const OBJ_REGIONS: [(u32, usize); 9] = [
    (0x13_6540, 0x200),
    (0x13_6E00, 0x48),
    (0x13_F740, 0x50),
    (0x13_7190, 0x20),
    (0x13_FDC0, 0x20),
    (0x14_0300, 0x10),
    (0x14_0600, 0x140),
    (0xC_EA20, 0x60),
    (0xC_23C0, 0x10),
];
const RECS: u32 = 0x3A_9000;
const OBJ: u32 = 0x3A_E000;
const COVER: u32 = 0x3A_4000;
const COVER_SURF: u32 = 0x3A_5000;
const SENTINEL: u32 = 0xF_39E0;
const FSCREEN: (u32, usize) = (0x3C_0000, 0x10000);
const SHADE: u32 = 0x3A_7000;

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
}

fn digest(m: &Machine, (a, n): (u32, usize)) -> String {
    format!("{:08x}", fnv(&m.mem[a as usize..a as usize + n]))
}

fn digests(m: &Machine) -> String {
    let glob: Vec<u8> = GLOB.iter().flat_map(|a| m.r32(*a).to_le_bytes()).collect();
    let mut d: Vec<String> = [HEADS, SURF, VERTS, RINGS, CLIPG].iter().map(|r| digest(m, *r)).collect();
    d.push(format!("{:08x}", fnv(&glob)));
    d.extend([PATCH, WALKER, SCRATCH, TOP, QUEUE, CLEAR].iter().map(|r| digest(m, *r)));
    d.extend(OBJ_REGIONS.iter().map(|r| digest(m, *r)));
    d.join(" ")
}

/// gen_poly's plant_cover: one span per row over rows first.., then the
/// sentinel, all of one surface.
fn plant_cover(m: &mut Machine, p: &[u32; 6], step: u32, lead: Option<(u32, u32)>) {
    let [depth, start, end, first, rows, grad] = *p;
    m.w32(COVER_SURF + 0x5C, grad);
    for y in first..first + rows {
        let sp = COVER + 16 * y;
        m.w32(0xF_39F0 + 16 * y, sp);
        if let Some((ends, d)) = lead {
            let ld = 0x3A_6000 + 16 * y;
            m.w32(0xF_39F0 + 16 * y, ld);
            m.w32(ld, sp);
            m.w32(ld + 4, ends);
            m.w32(ld + 8, d);
            m.w32(ld + 0xC, COVER_SURF);
        }
        m.w32(sp, SENTINEL);
        m.w16(sp + 4, end as u16);
        m.w16(sp + 6, start as u16);
        m.w32(sp + 8, depth.wrapping_add(y.wrapping_mul(step)));
        m.w32(sp + 0xC, COVER_SURF);
    }
}

/// Block 5's drawers' reciprocal table.
const RECIP: u32 = 0x1C0_0000;

/// gen_poly's frame_view: the frames' screen (rows of 140h), the
/// colour-dword table 149980, the per-row table 1218C0, the surface
/// pool's shade tables and block 5's reciprocal table.
fn frame_view(m: &mut Machine, seed: u32) {
    for i in 0..200 {
        m.w32(0x14_2950 + 4 * i, 0x140 * i);
    }
    m.w32(0x14_3550, FSCREEN.0);
    put(m, FSCREEN.0, &fill((seed ^ 0x246_8ACE) as u64, FSCREEN.1));
    let t = fill((seed ^ 0x123_4567) as u64, 0x400 + 0x1000);
    put(m, 0x14_9980, &t[..0x400]);
    put(m, 0x12_18C0 - 0x800, &t[0x400..]);
    for i in 0..SURF.1 as u32 / 0x64 {
        m.w32(SURF.0 + 0x64 * i + 0x14, SHADE);
    }
    // block 5's drawers' reciprocal table (gen_flatdraw's)
    for i in 1..0x1_0000u32 {
        m.w32(RECIP + 4 * i, 0x100_0000 / i);
    }
    m.w32(RECIP, 0x105_4028);
}

/// gen_poly's 135D00 stub (the carry from the second call on when
/// `fail`); 140284 isn't reached through the hooks here. In a frame,
/// gen_poly's 6A319 and STAND_IN (12A6F8) stubs (the hook's log).
struct Rec {
    calls: Vec<String>,
    fail: bool,
}

impl PolyHooks for Rec {
    fn picture(&mut self, m: &mut Machine, file: u32, index: u32) -> Option<u32> {
        RenderHooks::picture(self, m, file, index, 0xFFFF_FFFF)
    }
    fn object(&mut self, _: &mut Machine, _: u32, _: u32) -> bool {
        unreachable!("the object pass doesn't queue objects")
    }
}

impl RenderHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let a: String = args.iter().map(|v| format!(" {v:x}")).collect();
        common::log(m, &mut self.calls, format!("{addr:x}{a}"));
        0
    }
    fn picture(&mut self, m: &mut Machine, file: u32, index: u32, frame: u32) -> Option<u32> {
        common::log(m, &mut self.calls, format!("p {file:x} {index:x} {frame:x}"));
        if self.fail && self.calls.len() >= 2 {
            return None;
        }
        Some(RECS + 0x20 * (index.wrapping_add(file) & 3))
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    reciprocals(&mut base);
    let text = common::vectors("objpass.txt");
    let mut lines = text.lines();
    let init = lines.next().unwrap();
    let drawers: Vec<u32> = init.split(" | ").nth(1).unwrap().split(' ').map(hex).collect();
    for (i, d) in drawers.iter().enumerate() {
        base.w32(poly::DRAWERS + 4 * i as u32, *d);
    }
    // the init's contents of the object regions (light defaults, globals)
    let kept: Vec<&str> = init.split(" | ").nth(2).unwrap().split(' ').collect();
    for ((a, _), h) in OBJ_REGIONS.iter().zip(kept) {
        let bytes: Vec<u8> = (0..h.len()).step_by(2).map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap()).collect();
        put(&mut base, *a, &bytes);
    }
    let mut m = Machine::new(&img);
    let mut seen = std::collections::HashMap::<String, u32>::new();
    for line in lines {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let (case, seed) = (head[0], hex(head[1]));
        m.mem.copy_from_slice(&base.mem);
        m.dpmi_top = base.dpmi_top;
        m.dos = base.dos.clone();
        let view: Vec<u32> = p[1].split(' ').map(hex).collect();
        put(&mut m, HEADS.0, &fill(seed as u64, HEADS.1));
        put(&mut m, SURF.0, &fill((seed ^ 0x77) as u64, SURF.1));
        put(&mut m, VERTS.0, &fill((seed ^ 0x11) as u64, VERTS.1));
        put(&mut m, RINGS.0, &fill((seed ^ 0x98) as u64, RINGS.1));
        put(&mut m, CLIPG.0, &fill((seed ^ 0x55) as u64, CLIPG.1));
        put(&mut m, TOP.0, &fill((seed ^ 0x3C3C_3C3C) as u64, TOP.1));
        put(&mut m, SCRATCH.0, &fill((seed ^ 0x5A5A_5A5A) as u64, SCRATCH.1));
        put(&mut m, QUEUE.0, &fill((seed ^ 0x66) as u64, QUEUE.1));
        m.w32(HEAD_ROWS, view[0]);
        m.w32(WIDTH, view[1]);
        m.w32(PITCH, 0x140);
        reset_spans(&mut m);
        let mut fail = false;
        let mut cover = [0u32; 6];
        let mut covered = false;
        let mut step = 3;
        let mut lead = (None, 0);
        let mut mode = None;
        for w in p[2].split(' ') {
            let (a, v) = w.split_once('=').unwrap();
            let (a, v) = (hex(a), hex(v));
            match a {
                1 => fail = v != 0,
                8 => step = v,
                9 => lead.0 = Some(v),
                10 => lead.1 = v,
                11 => mode = Some(v),
                2..=7 => {
                    cover[a as usize - 2] = v;
                    if a == 7 {
                        covered = true;
                        plant_cover(&mut m, &cover, step, lead.0.map(|e| (e, lead.1)));
                    }
                }
                _ => m.w32(a, v),
            }
        }
        // f: block 4's frames, F: block 5's (real flats)
        let frame = head[2] == "f" || head[2] == "F";
        if frame {
            frame_view(&mut m, seed);
        }
        let mut h = Rec { calls: Vec::new(), fail };
        let res = match mode {
            Some(mode) => common::run(&mut m, |m| render::draw(m, &mut h, mode)).map(|v| format!("ok {v:x}")),
            None => common::run(&mut m, |m| objpass::object(m, &mut h, OBJ)).map(|c| format!("ok:{}", c as u8)),
        };
        let hid = m.r8(OBJ + 0x39) & 1;
        if std::env::var("OBJ_DUMP").ok().as_deref() == Some(case) {
            let mut regions = OBJ_REGIONS.to_vec();
            regions.extend([(0x3A_A000, 0x30), (0x3A_C000, 0x60), (0x3A_E000, 0x40), FSCREEN, (0x3A_0000, 0x10000),
                            (0x15_4C40, 0x50), (0x15_50E0, 0x320), (0x15_8EA0, 0x400), (0x12_0288, 12)]);
            for (a, k) in regions {
                let hex: String = m.mem[a as usize..a as usize + k].iter().map(|b| format!("{b:02x}")).collect();
                eprintln!("D {a:x} {hex}");
            }
        }
        let out = p[3];
        let ctx = format!("case {case}: {}", &line[..line.len().min(300)]);
        match out {
            "hang" => panic!("{ctx}: a hang line"),
            "bound" => {
                assert_eq!(res, None, "{ctx}");
                assert!(m.bounded(), "{ctx}: not stopped at the bound");
            }
            "fault" => {
                assert_eq!(res, None, "{ctx}");
                assert!(m.latched(), "{ctx}: not stopped at a fault");
            }
            _ => assert_eq!(res.as_deref(), Some(out), "{ctx}"),
        }
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, p[4], "calls, {ctx}");
        let mut digs = digests(&m);
        if frame {
            digs += &format!(" {}", digest(&m, FSCREEN));
        }
        assert_eq!(digs, p[5], "state, {ctx}");
        *seen.entry(if frame { format!("frame {out}") } else { out.to_string() }).or_default() += 1;
        if frame && h.calls.iter().any(|c| c.starts_with("p ")) {
            *seen.entry("frame with pictures".into()).or_default() += 1;
        }
        if covered && out == "ok:0" {
            *seen.entry(format!("covered hidden:{hid}")).or_default() += 1;
        }
    }
    eprintln!("{seen:?}");
}
