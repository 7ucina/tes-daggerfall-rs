//! XnGine's flat drawers (src/flatdraw.rs) against the original
//! (harness/gen_flatdraw.py).
use daggerfall::flatdraw;
use daggerfall::machine::Machine;
mod common;
use common::{fill, fnv, hex};

const PAGE: (u32, usize) = (0x3A_0000, 0x1000);
const SCREEN: (u32, usize) = (0x3B_0000, 0x11000);
const TOP: (u32, usize) = (0x1FE_0000, 0x20000);
const XN: (u32, usize) = (0x14_7000, 0x15_8100 - 0x14_7000);
const LIGHTS: (u32, usize) = (0x13_6540, 0x3A0);
const TEX: u32 = 0x1D0_0000;
const SHADES: u32 = 0x1E0_0000;
const TABLE2: u32 = 0x1E1_0000;
const RECIP: u32 = 0x1C0_0000;
const RECIP0: u32 = 0x105_4028;
const RECIP_SITES: [u32; 4] = [0x15_762E, 0x15_780E, 0x15_7B2E, 0x15_7E2E];

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
}

fn digest(m: &Machine, (a, n): (u32, usize)) -> String {
    format!("{:08x}", fnv(&m.mem[a as usize..a as usize + n]))
}

/// gen_flatdraw.setup: the reciprocal table and the drawers pointed at it.
fn setup(m: &mut Machine) {
    for i in 1..0x1_0000u32 {
        m.w32(RECIP + 4 * i, 0x100_0000 / i);
    }
    m.w32(RECIP, RECIP0);
    for a in RECIP_SITES {
        m.w32(a, RECIP);
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    setup(&mut base);
    let mut m = Machine::new(&img);
    let (mut cases, mut faults, mut picks) = (0, 0, [0u32; 4]);
    let mut ops = std::collections::HashMap::new();
    for line in common::vectors("flatdraw.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        m.mem.copy_from_slice(&base.mem);
        m.dpmi_top = base.dpmi_top;
        m.dos = base.dos.clone();
        let head: Vec<&str> = p[0].split(' ').collect();
        let (case, seed, op) = (head[0], hex(head[1]), head[2]);
        let drawer = hex(p[1]);
        put(&mut m, PAGE.0, &fill(seed as u64, PAGE.1));
        put(&mut m, SCREEN.0, &fill((seed ^ 0x5A5A_5A5A) as u64, SCREEN.1));
        put(&mut m, TOP.0, &fill((seed ^ 0x3C3C_3C3C) as u64, TOP.1));
        put(&mut m, TEX, &fill((seed ^ 0x7777_7777) as u64, 0x20000));
        put(&mut m, SHADES, &fill((seed ^ 0x1313_1313) as u64, 0x10000));
        put(&mut m, TABLE2, &fill((seed ^ 0x2121_2121) as u64, 0x10000));
        put(&mut m, LIGHTS.0, &fill((seed ^ 0x3535_3535) as u64, LIGHTS.1));
        for av in p[2].split(' ') {
            let (a, v) = av.split_once(':').unwrap();
            m.w32(hex(a), hex(v));
        }
        let c: Vec<u32> = p[3].split(' ').map(hex).collect();
        let (dst, count, x, depth) = (c[0], c[1], c[2], c[3]);
        let res = common::run(&mut m, |m| {
            if op != "draw" {
                flatdraw::setup(m, PAGE.0)?;
                if m.faulted() {
                    return None;
                }
            }
            if op != "setup" {
                let d = if op == "flat" { m.r32(PAGE.0 + 0x3C) } else { drawer };
                assert!(flatdraw::span(m, d, PAGE.0, dst, count, x, depth), "case {case}: drawer {d:x}");
            }
            if m.faulted() { None } else { Some(()) }
        });
        *ops.entry(op.to_string()).or_insert(0) += 1;
        match p[4] {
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
        if op != "draw" && p[4] == "ok" {
            let k = flatdraw_index(m.r32(PAGE.0 + 0x3C));
            picks[k] += 1;
        }
        let ds = format!(
            "{} {} {} {} {}",
            digest(&m, SCREEN),
            digest(&m, TOP),
            digest(&m, XN),
            digest(&m, PAGE),
            digest(&m, LIGHTS)
        );
        assert_eq!(ds, p[5], "state, case {case}: {} {}", op, p[1]);
        cases += 1;
    }
    eprintln!("flatdraw: {cases} compared, {faults} faults, ops {ops:?}, picks (unlit, shaded, fogged, blend) {picks:?}");
    assert!(cases >= 1000 && faults > 10, "{cases} cases, {faults} faults");
    assert!(picks.iter().all(|&n| n > 10), "picks {picks:?}");
}

fn flatdraw_index(d: u32) -> usize {
    match d {
        flatdraw::UNLIT => 0,
        flatdraw::SHADED => 1,
        flatdraw::FOGGED => 2,
        flatdraw::BLEND => 3,
        _ => panic!("155610 picked {d:x}"),
    }
}
