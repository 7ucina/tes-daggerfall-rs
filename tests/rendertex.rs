//! XnGine's textured span drawers (src/rendertex.rs) against the
//! original (harness/gen_rendertex.py).
use daggerfall::machine::Machine;
use daggerfall::rendertex::*;
mod common;
use common::{fill, fnv, hex};

const PAGE: (u32, usize) = (0x3A_0000, 0x1000);
const SCREEN: (u32, usize) = (0x3B_0000, 0x11000);
const TOP: (u32, usize) = (0x1FE_0000, 0x20000);
const CODE: (u32, usize) = (0x15_5800, 0x15_7400 - 0x15_5800);
const TEX: u32 = 0x1D0_0000;
const RECIP: u32 = 0x1C0_0000;
const SHADES: u32 = 0x1E0_0000;
const RECIP0: u32 = 0x105_4028;
const XSTEP: u32 = 0x51EB;
const PATCH_SITES: [u32; 20] = [
    0x15_5D34, 0x15_5DEC, 0x15_5EDD, 0x15_5F84, 0x15_603C, 0x15_61AD, 0x15_647D, 0x15_6535, 0x15_6645, 0x15_66E1,
    0x15_6799, 0x15_6941, 0x15_6AB7, 0x15_6B9F, 0x15_6C40, 0x15_6E74, 0x15_6F07, 0x15_7090, 0x15_7254, 0x15_72F4,
];
const XSTEP_SITES: [u32; 2] = [0x15_5996, 0x15_6B74];
const LIGHTS: u32 = 0x1A0_0000;
const SQRT: u32 = 0x1A8_0000;
const MAXLIGHT: u32 = LIGHTS + 0x3F00;
const GEN: (u32, usize) = (0x1B0_0000, 0x400);
const TEMPLATES: (u32, usize) = (0x13_6900, 0x500);
const SQRT_SITES: [u32; 6] = [0x13_6C67, 0x13_6CD2, 0x13_6CF3, 0x13_6D85, 0x13_6DA0, 0x13_6DBB];
const MAX_SITES: [u32; 6] = [0x13_6C78, 0x13_6C7F, 0x13_6D04, 0x13_6D0B, 0x13_6DCC, 0x13_6DD3];
// block 4: the lit textured drawer, its pixel routine from the compiler
const POOLDST: (u32, usize) = (0x1B1_0000, 0x800);
const PIXTMPL: (u32, usize) = (0x15_C300, 0x1A2);
const SLOT: u32 = PAGE.0 + 0xC00;
// block 5: 157240's code past CODE
const CODE2: (u32, usize) = (0x15_7400, 0x220);
const TEX_ROWS: [u32; 3] = [0x15_6AC9, 0x15_6BAE, 0x15_6C59];
const FIELDS: [u32; 16] = [0x18, 0x24, 0x28, 0x2C, 0x30, 0x34, 0x38, 0x40, 0x4C, 0x50, 0x54, 0x58, 0x5C, 0x14, 0x44, 0x10];

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
}

fn digest(m: &Machine, (a, n): (u32, usize)) -> String {
    format!("{:08x}", fnv(&m.mem[a as usize..a as usize + n]))
}

/// gen_rendertex.setup: what XnGine's init leaves for the drawers.
fn setup(m: &mut Machine) {
    for i in 1..0x1_0000u32 {
        m.w32(RECIP + 4 * i, 0x100_0000 / i);
    }
    m.w32(RECIP, RECIP0);
    for a in PATCH_SITES {
        m.w32(a, RECIP);
    }
    for a in XSTEP_SITES {
        m.w32(a, XSTEP);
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
    for a in SQRT_SITES {
        m.w32(a, SQRT);
    }
    for a in MAX_SITES {
        m.w32(a, MAXLIGHT);
    }
}

// block 6: the set-up drawers, their records in AREA
const AREA: (u32, usize) = (0x3A_4000, 0x2000);
const REC6: u32 = 0x3A_4A00;
const SETCODE: (u32, usize) = (0x15_BA00, 0x200);
const GLOB: (u32, usize) = (0x15_8C28, 0x40);

/// Every drawer a set-up drawer picks is ported: a hook call is a failure.
struct NoHooks;
impl daggerfall::render::RenderHooks for NoHooks {
    fn call(&mut self, _: &mut Machine, addr: u32, _: &[u32]) -> u32 {
        panic!("set-up drawer reached the hook at {addr:x}");
    }
    fn picture(&mut self, _: &mut Machine, _: u32, _: u32, _: u32) -> Option<u32> {
        panic!("set-up drawer reached the picture lookup");
    }
}

/// A block-6 line: the surface, its records (the line's ordered writes),
/// the compiled pixel routine for 15BB8C, then the set-up drawer through
/// render.rs `span` as the span loop calls it.
fn setup_line(m: &mut Machine, p: &[&str], case: &str, seed: u32) {
    let drawer = hex(p[1]);
    let f: Vec<u32> = p[2].split(' ').map(hex).collect();
    let dr: Vec<u32> = p[3].split(' ').map(hex).collect();
    let call: Vec<u32> = p[4].split(' ').map(hex).collect();
    let l: Vec<u32> = p[7].split(' ').map(hex).collect();
    put(m, PAGE.0, &fill(seed as u64, PAGE.1));
    put(m, SCREEN.0, &fill((seed ^ 0x5A5A_5A5A) as u64, SCREEN.1));
    put(m, TOP.0, &fill((seed ^ 0x3C3C_3C3C) as u64, TOP.1));
    if f[7] == TEX {
        put(m, TEX, &fill((seed ^ 0x7777_7777) as u64, 0x20000));
    }
    put(m, SHADES, &fill((seed ^ 0x1313_1313) as u64, 0x10000));
    for (k, v) in FIELDS.iter().zip(&f) {
        m.w32(PAGE.0 + k, *v);
    }
    m.w32(PAGE.0 + 0x808, dr[0]);
    m.w32(ROW, dr[1]);
    put(m, LIGHTS, &fill((seed ^ 0x2B2B_2B2B) as u64, 0x10000));
    put(m, GEN.0, &fill((seed ^ 0x4D4D_4D4D) as u64, GEN.1));
    put(m, AREA.0, &fill((seed ^ 0x1919_1919) as u64, AREA.1));
    for (i, v) in l[..16].iter().enumerate() {
        m.w32(0x15_8C28 + 4 * i as u32, *v);
    }
    m.w32(0x13_6909, l[16]);
    for (a, v) in [0x15_5944u32, 0x15_599B, 0x15_5A4B].iter().chain(TEX_ROWS.iter()).zip(l[17..20].iter().cycle()) {
        m.w32(*a, *v);
    }
    for av in p[8].split(' ') {
        let (a, v) = av.split_once(':').unwrap();
        m.w32(hex(a), hex(v));
    }
    let comp: Option<Vec<u32>> = if p[9] == "-" { None } else { Some(p[9].split(' ').map(hex).collect()) };
    put(m, POOLDST.0, &fill((seed ^ 0x6E6E_6E6E) as u64, POOLDST.1));
    let res = common::run(m, |m| {
        if let Some(t) = &comp {
            m.w32(daggerfall::pixcomp::POOL, t[1]);
            m.w32(daggerfall::pixcomp::COUNT, t[0]);
            m.w32(SLOT + 2, t[2]);
            m.w32(t[2].wrapping_add(0xE), t[3]);
            let rout = daggerfall::pixcomp::compile(m, SLOT, t[4]);
            m.w32(REC6 + 0xA, rout);
        }
        daggerfall::render::span(m, &mut NoHooks, drawer, PAGE.0, PAGE.0 + 0x800, call[0], call[1], call[2]);
        if m.faulted() { None } else { Some(()) }
    });
    match p[5] {
        "ok" => assert_eq!(res, Some(()), "set-up case {case}"),
        "fault" => {
            assert_eq!(res, None, "set-up case {case}");
            assert!(m.latched(), "set-up case {case}: not stopped at a fault");
        }
        _ => {
            assert_eq!(res, None, "set-up case {case}");
            return;
        }
    }
    let ds = format!("{} {} {} {}", digest(m, SCREEN), digest(m, TOP), digest(m, CODE), digest(m, PAGE));
    assert_eq!(ds, p[6], "state, set-up case {case}: {}", p[1]);
    let es = format!(
        "{} {} {} {} {} {} {}",
        digest(m, AREA),
        digest(m, GEN),
        digest(m, TEMPLATES),
        digest(m, SETCODE),
        digest(m, GLOB),
        digest(m, POOLDST),
        digest(m, CODE2)
    );
    assert_eq!(es, p[10], "records, light routine, patched code, set-up case {case}: {}", p[1]);
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    setup(&mut base);
    let mut m = Machine::new(&img);
    let (mut cases, mut faults, mut long, mut short, mut lits, mut texlits, mut tiles) = (0, 0, 0, 0, 0, 0, 0);
    let mut setups = 0;
    for line in common::vectors("rendertex.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        m.mem.copy_from_slice(&base.mem);
        m.dpmi_top = base.dpmi_top;
        m.dos = base.dos.clone();
        let head: Vec<&str> = p[0].split(' ').collect();
        let (case, seed) = (head[0], hex(head[1]));
        if head.get(2) == Some(&"s") {
            setup_line(&mut m, &p, case, seed);
            setups += 1;
            continue;
        }
        let drawer = hex(p[1]);
        let f: Vec<u32> = p[2].split(' ').map(hex).collect();
        let dr: Vec<u32> = p[3].split(' ').map(hex).collect();
        let call: Vec<u32> = p[4].split(' ').map(hex).collect();
        put(&mut m, PAGE.0, &fill(seed as u64, PAGE.1));
        put(&mut m, SCREEN.0, &fill((seed ^ 0x5A5A_5A5A) as u64, SCREEN.1));
        put(&mut m, TOP.0, &fill((seed ^ 0x3C3C_3C3C) as u64, TOP.1));
        if f[7] == TEX {
            put(&mut m, TEX, &fill((seed ^ 0x7777_7777) as u64, 0x20000));
        }
        put(&mut m, SHADES, &fill((seed ^ 0x1313_1313) as u64, 0x10000));
        for (k, v) in FIELDS.iter().zip(&f) {
            m.w32(PAGE.0 + k, *v);
        }
        m.w32(PAGE.0 + 0x808, dr[0]);
        m.w32(ROW, dr[1]);
        let (dst, count, x) = (call[0], call[1], call[2]);
        // block 2: the lit drawer, its light routine made first
        // block 5 (the 64 x 64 drawers) carries one more digest and no lights
        let tile = p.len() == 8;
        let lit: Option<Vec<u32>> = if tile { None } else { p.get(7).map(|l| l.split(' ').map(hex).collect()) };
        // block 4: the texture's slot, record and the pool, then the compiler
        let tex: Option<Vec<u32>> = if p.len() == 11 { Some(p[8].split(' ').map(hex).collect()) } else { None };
        if let Some(l) = &lit {
            put(&mut m, LIGHTS, &fill((seed ^ 0x2B2B_2B2B) as u64, 0x10000));
            put(&mut m, GEN.0, &fill((seed ^ 0x4D4D_4D4D) as u64, GEN.1));
            for i in 0..16 {
                m.w32(0x15_8C28 + 4 * i as u32, l[1 + i]);
            }
            m.w32(0x13_6909, l[17]);
            let rows = if tex.is_some() { TEX_ROWS } else { [0x15_5944, 0x15_599B, 0x15_5A4B] };
            for (a, v) in rows.iter().zip(&l[18..21]) {
                m.w32(*a, *v);
            }
            lits += 1;
        }
        let res = common::run(&mut m, |m| {
            if let Some(t) = &tex {
                put(m, POOLDST.0, &fill((seed ^ 0x6E6E_6E6E) as u64, POOLDST.1));
                m.w32(daggerfall::pixcomp::POOL, t[1]);
                m.w32(daggerfall::pixcomp::COUNT, t[0]);
                m.w32(SLOT + 2, t[2]);
                m.w32(t[2].wrapping_add(0xE), t[3]);
                let rout = daggerfall::pixcomp::compile(m, SLOT, t[4]);
                m.w32(PAGE.0 + 0x44, rout);
            }
            if let Some(l) = &lit {
                assert_eq!(make_light(m, l[0], PAGE.0), 8);
            }
            if tex.is_none() || m.r32(PAGE.0 + 0x44) != 0 {
                assert!(draw_span(m, drawer, PAGE.0, PAGE.0 + 0x800, dst, count, x), "drawer {drawer:x}");
            }
            if m.faulted() { None } else { Some(()) }
        });
        match p[5] {
            "ok" => assert_eq!(res, Some(()), "case {case}"),
            "fault" => {
                assert_eq!(res, None, "case {case}");
                assert!(m.latched(), "case {case}: not stopped at a fault");
                faults += 1;
            }
            _ => {
                assert_eq!(res, None, "case {case}");
                continue;
            }
        }
        if let (Ok(n), Ok(to)) = (std::env::var("RENDERTEX_DUMP"), std::env::var("RENDERTEX_DUMP_TO")) {
            if n == case {
                if let Ok(orig) = std::fs::read(&to) {
                    let mine = &m.mem[SCREEN.0 as usize..SCREEN.0 as usize + SCREEN.1];
                    let diffs: Vec<String> = (0..orig.len())
                        .filter(|&i| orig[i] != mine[i])
                        .take(24)
                        .map(|i| format!("{:x}:{:02x}/{:02x}", SCREEN.0 as usize + i, orig[i], mine[i]))
                        .collect();
                    eprintln!("case {case} screen diffs (orig/port): {}", diffs.join(" "));
                }
            }
        }
        let ds = format!("{} {} {} {}", digest(&m, SCREEN), digest(&m, TOP), digest(&m, CODE), digest(&m, PAGE));
        assert_eq!(ds, p[6], "state, case {case}: {}", p[1]);
        if lit.is_some() {
            let gs = format!("{} {}", digest(&m, GEN), digest(&m, TEMPLATES));
            assert_eq!(gs, p[if tex.is_some() { 9 } else { 8 }], "light routine, case {case}");
        }
        if tile {
            assert_eq!(digest(&m, CODE2), p[7], "157240's code, case {case}");
            tiles += 1;
        }
        if tex.is_some() {
            let ts = format!(
                "{} {} {:x} {:x} {:x}",
                digest(&m, POOLDST),
                digest(&m, PIXTMPL),
                m.r32(daggerfall::pixcomp::COUNT),
                m.r8(daggerfall::pixcomp::REFUSE),
                m.r32(PAGE.0 + 0x44)
            );
            assert_eq!(ts, p[10], "pixel routine, case {case}");
            texlits += 1;
        }
        long += (count as i32 >= 8) as u32;
        short += (count & 7 != 0) as u32;
        cases += 1;
    }
    assert!(
        cases >= 2900 && lits >= 590 && texlits >= 200 && tiles >= 250 && setups >= 500,
        "{cases} cases, {lits} lit, {texlits} textured lit, {tiles} 64 x 64, {setups} set-up"
    );
    assert!(faults > 10 && long > 500 && short > 500, "{faults} faults, {long} long, {short} with a remainder");
}
