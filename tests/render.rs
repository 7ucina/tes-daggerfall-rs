//! XnGine's span renderer (12A4F0, 12A98B, 12A870, the drawers 155820,
//! 155800, 12A860, 12A949) against the original (harness/gen_render.py).
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
use daggerfall::render::*;
mod common;
use common::{fill, fnv, hex};

const SCRATCH: (u32, usize) = (0x3A_0000, 0x10000);
const SCREEN_AREA: (u32, usize) = (0x3B_0000, 0x11000);
const TOP_AREA: (u32, usize) = (0x1FE_0000, 0x20000);
const XN: (u32, usize) = (0xC_0000, 0x17_0000 - 0xC_0000);
const PATCHED: [u32; 9] = [
    0x12_A931, 0x12_A950, 0x12_A963, 0x15_5944, 0x15_599B, 0x15_5A4B, 0x15_6AC9, 0x15_6BAE, 0x15_6C59,
];

// block 2: textured surfaces on gen_rendertex's set-up
const TEX: u32 = 0x1D0_0000;
const TFIELDS: [u32; 12] = [0x18, 0x24, 0x28, 0x2C, 0x30, 0x34, 0x38, 0x4C, 0x50, 0x54, 0x58, 0x5C];

/// gen_rendertex.setup: what XnGine's init leaves for the textured
/// drawers (the reciprocal table and the sites it patches, the x step,
/// the lit drawers' tables).
fn tex_setup(m: &mut Machine) {
    const RECIP: u32 = 0x1C0_0000;
    const SQRT: u32 = 0x1A8_0000;
    const MAXLIGHT: u32 = 0x1A0_0000 + 0x3F00;
    for i in 1..0x1_0000u32 {
        m.w32(RECIP + 4 * i, 0x100_0000 / i);
    }
    m.w32(RECIP, 0x105_4028);
    for a in [
        0x15_5D34, 0x15_5DEC, 0x15_5EDD, 0x15_5F84, 0x15_603C, 0x15_61AD, 0x15_647D, 0x15_6535, 0x15_6645, 0x15_66E1,
        0x15_6799, 0x15_6941, 0x15_6AB7, 0x15_6B9F, 0x15_6C40, 0x15_6E74, 0x15_6F07, 0x15_7090, 0x15_7254, 0x15_72F4,
    ] {
        m.w32(a, RECIP);
    }
    for a in [0x15_5996, 0x15_6B74] {
        m.w32(a, 0x51EB);
    }
    for i in 0..0x100u32 {
        m.w32(0x14_7980 + 4 * i, 0xFFFF / i.max(1));
        m.w32(0x14_8980 + 4 * i, 0xFFFF_FFFF / i.max(1));
    }
    for i in 0..0x400u32 {
        m.w32(0x12_0AC0 + 4 * i, i * 0x20000 / 100);
    }
    for i in 0..0x1000u32 {
        m.w32(0x12_5EC0 + 4 * i, i.wrapping_mul(i).wrapping_mul(0x100));
    }
    put(m, SQRT, &fill(0x5157, 0x20000));
    for a in [0x13_6C67, 0x13_6CD2, 0x13_6CF3, 0x13_6D85, 0x13_6DA0, 0x13_6DBB] {
        m.w32(a, SQRT);
    }
    for a in [0x13_6C78, 0x13_6C7F, 0x13_6D04, 0x13_6D0B, 0x13_6DCC, 0x13_6DD3] {
        m.w32(a, MAXLIGHT);
    }
}

struct Rec {
    calls: Vec<String>,
}

impl RenderHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let a: String = args.iter().map(|v| format!(" {v:x}")).collect();
        common::log(m, &mut self.calls, format!("{addr:x}{a}"));
        0
    }
    fn picture(&mut self, _: &mut Machine, _: u32, _: u32, _: u32) -> Option<u32> {
        unreachable!("the cases queue no objects")
    }
}

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
}

fn digest(m: &Machine, (a, n): (u32, usize)) -> String {
    format!("{:08x}", fnv(&m.mem[a as usize..a as usize + n]))
}

/// gen_render.build, with the port's reset.
fn build(m: &mut Machine, seed: u32, view: &[u32], spans: &str, fields: Option<&Vec<Vec<u32>>>) {
    let (top, centre, bottom, heads, width, pitch, base) = (view[0], view[1], view[2], view[3], view[4], view[5], view[6]);
    put(m, SCRATCH.0, &fill(seed as u64, SCRATCH.1));
    put(m, SCREEN_AREA.0, &fill((seed ^ 0x5A5A_5A5A) as u64, SCREEN_AREA.1));
    put(m, TOP_AREA.0, &fill((seed ^ 0x3C3C_3C3C) as u64, TOP_AREA.1));
    let t = fill((seed ^ 0x123_4567) as u64, 0x400 + 0x1000);
    put(m, COLOURS, &t[..0x400]);
    put(m, PER_ROW - 0x800, &t[0x400..]);
    for i in 0..200 {
        m.w32(ROWS + 4 * i, pitch.wrapping_mul(i));
    }
    m.w32(SCREEN, base);
    m.w32(PITCH, pitch);
    m.w32(HEAD_ROWS, heads);
    m.w32(TOP, top);
    m.w32(WIDTH, width);
    m.w32(BOTTOM, bottom);
    m.w32(CENTRE, centre);
    m.w8(BACKGROUND, view[7] as u8);
    m.w8(OUTLINE, view[8] as u8);
    m.w32(SUB_X, view[9]);
    m.w8(REFUSE, view[10] as u8);
    m.w32(POST, 0x14_D300);
    if view.len() > 12 {
        m.w32(0xC_EA54, view[12]);
        m.w32(0x14_7954, view[13]);
        m.w32(0x13_6911, view[14]);
        m.w32(0x13_6915, view[15]);
    }
    reset_spans(m);
    let (sf, rows) = spans.split_once(" ; ").unwrap();
    let mut srec = Vec::new();
    for s in sf.split(',') {
        let f: Vec<u32> = s.split('/').map(hex).collect();
        let a = m.r32(SURFACES);
        m.w32(SURFACES, a + 0x64);
        m.w32(a + 0x3C, f[0]);
        m.w32(a + 0x14, f[1]);
        m.w32(a + 0x40, f[2]);
        if let Some(fs) = fields {
            for (o, v) in TFIELDS.iter().zip(&fs[srec.len()]) {
                m.w32(a + o, *v);
            }
        }
        srec.push(a);
    }
    if rows == "-" {
        return;
    }
    for r in rows.split(',') {
        let (row, ss) = r.split_once(':').unwrap();
        let mut prev = HEADS + 16 * hex(row);
        for s in ss.split('.') {
            let f: Vec<u32> = s.split('-').map(hex).collect();
            let sp = m.r32(SPANS);
            m.w32(SPANS, sp + 16);
            m.w32(prev, sp);
            m.w16(sp + 4, f[1] as u16);
            m.w16(sp + 6, f[0] as u16);
            m.w32(sp + 0xC, srec[f[2] as usize]);
            if let Some(fs) = fields {
                let d = fs[f[2] as usize][12].wrapping_add(f[0] * 0x40).wrapping_add(hex(row) * 0x100);
                m.w32(sp + 8, d);
            }
            prev = sp;
        }
        m.w32(prev, SENTINEL);
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut m = Machine::new(&img);
    let (mut cases, mut faults, mut refused, mut filled, mut ends, mut textured) = (0, 0, 0, 0, 0, 0);
    for line in common::vectors("render.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        m.mem.copy_from_slice(&base.mem);
        m.dpmi_top = base.dpmi_top;
        m.dos = base.dos.clone();
        let head: Vec<&str> = p[0].split(' ').collect();
        let (case, seed) = (head[0], hex(head[1]));
        m.w32(SEED, seed);
        let view: Vec<u32> = p[1].split(' ').map(hex).collect();
        // block 2: the surfaces' texture fields (and depth bases)
        let fields: Option<Vec<Vec<u32>>> =
            p.get(7).map(|f| f.split(',').map(|s| s.split('/').map(hex).collect()).collect());
        if fields.is_some() {
            tex_setup(&mut m);
            put(&mut m, TEX, &fill((seed ^ 0x7777_7777) as u64, 0x20000));
            textured += 1;
        }
        build(&mut m, seed, &view, p[2], fields.as_ref());
        let mut h = Rec { calls: Vec::new() };
        let res = common::run(&mut m, |m| draw(m, &mut h, view[11]));
        let out: Vec<&str> = p[3].split(' ').collect();
        match out[0] {
            "ok" => assert_eq!(res, Some(hex(out[1])), "case {case}"),
            "fault" => {
                assert_eq!(res, None, "case {case}");
                assert!(m.latched(), "case {case}: not stopped at a fault");
                faults += 1;
            }
            // a spent budget: the result only
            _ => {
                assert_eq!(res, None, "case {case}");
                continue;
            }
        }
        refused += (p[3] == "ok 1") as u32;
        let got = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(got, p[4], "calls, case {case}");
        let patched: Vec<String> = PATCHED.iter().map(|a| format!("{:x}", m.r32(*a))).collect();
        assert_eq!(patched.join(" "), p[5], "patched code, case {case}");
        if let (Ok(n), Ok(to)) = (std::env::var("RENDER_DUMP"), std::env::var("RENDER_DUMP_TO")) {
            if n == case {
                if let Ok(orig) = std::fs::read(&to) {
                    let mine = &m.mem[TOP_AREA.0 as usize..TOP_AREA.0 as usize + TOP_AREA.1];
                    let diffs: Vec<String> = (0..orig.len())
                        .filter(|&i| orig[i] != mine[i])
                        .take(16)
                        .map(|i| format!("{:x}:{:02x}/{:02x}", TOP_AREA.0 as usize + i, orig[i], mine[i]))
                        .collect();
                    eprintln!("case {case} top diffs (orig/port): {}", diffs.join(" "));
                }
            }
        }
        let ds = format!(
            "{} {} {} {}",
            digest(&m, SCREEN_AREA),
            digest(&m, TOP_AREA),
            digest(&m, XN),
            digest(&m, SCRATCH)
        );
        assert_eq!(ds, p[6], "state, case {case}: {}", p[1]);
        filled += (view[11] & 2 == 0 && p[3] == "ok 0") as u32;
        ends += p[2].contains("12a860/") as u32;
        cases += 1;
    }
    assert!(cases >= 1800 && textured >= 180, "{cases} cases, {textured} textured");
    assert!(faults > 10 && refused > 50 && filled > 500 && ends > 300, "{faults} faults, {refused} refused, {filled} filled, {ends} with span ends");
}
