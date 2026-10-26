//! XnGine's polygon-to-spans step - the edge walker 15B9A0 and the span
//! insert 158D04 - against the original (harness/gen_spans.py).
use daggerfall::machine::Machine;
use daggerfall::render::{reset_spans, HEAD_ROWS, PITCH, WIDTH};
use daggerfall::spans::*;
mod common;
use common::{fill, fnv, hex};

const HEADS_AREA: (u32, usize) = (0xF_39E0, 0x10000);
const SURF: (u32, usize) = (0xD_B320, 0x2000);
const CODE: (u32, usize) = (0x15_B9C0, 0xE0);
const GLOB: [u32; 4] = [GRAD, EDGES, POOL, SURFACE];
const TOP_AREA: (u32, usize) = (0x1FF_0000, 0x10000);
const SCRATCH: (u32, usize) = (0x3A_0000, 0x10000);
const LIST: u32 = 0x3A_0000;
const VERTS: u32 = 0x3A_1000;

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
}

fn digest(m: &Machine, (a, n): (u32, usize)) -> String {
    format!("{:08x}", fnv(&m.mem[a as usize..a as usize + n]))
}

/// gen_spans.walk's set-up for one polygon, then the port's walker.
fn polygon(m: &mut Machine, text: &str) -> Option<()> {
    let mut parts = text.split(';');
    let h: Vec<u32> = parts.next().unwrap().split(',').map(hex).collect();
    let (top, edges, grad, t) = (h[0], h[1], h[2], h[3]);
    let s = m.r32(SURFACE);
    m.w32(s + 0x5C, grad);
    m.w32(GRAD, grad);
    m.w8(EDGES, edges as u8);
    let mut addrs = Vec::new();
    for (i, v) in parts.enumerate() {
        let at_top = v.starts_with('!');
        let f: Vec<u32> = v.trim_start_matches('!').split('/').map(hex).collect();
        let mut a = VERTS + 16 * i as u32;
        if at_top {
            a = 0x200_0000 - 6;
        } else {
            m.w32(a, f[0]);
            m.w32(a + 4, f[1]);
            m.w32(a + 8, f[2]);
        }
        addrs.push(a);
    }
    let n = addrs.len() as i64;
    let k = if edges & 0xFF < 0x40 { n } else { (edges & 0xFF) as i64 };
    for j in -k..=k {
        m.w32(LIST + 4 * (k + j) as u32, addrs[((t as i64 + j).rem_euclid(n)) as usize]);
    }
    common::run(m, |m| walk(m, top, LIST + 4 * k as u32))
}

const POLY: u32 = 0x3A_2000;
const PROJ: (u32, usize) = (0xD_1AC0, 0x1000);
const RING_AREA: (u32, usize) = (0x15_8EA0, 0x200);

/// gen_spans.block3's polygon through the port's 158420.
fn projected(m: &mut Machine, text: &str) -> Option<u32> {
    let mut parts = text.split(';');
    let h: Vec<u32> = parts.next().unwrap().split(',').map(hex).collect();
    let (cnt, grad) = (h[0], h[1]);
    let s = m.r32(SURFACE);
    m.w32(s + 0x5C, grad);
    m.w32(GRAD, grad);
    m.w8(POLY, cnt as u8);
    for (i, v) in parts.enumerate() {
        let (rec, xyz) = v.split_once('@').unwrap();
        let rec = hex(rec);
        let f: Vec<u32> = xyz.split('/').map(hex).collect();
        m.w32(POLY + 8 + 8 * i as u32, rec);
        if rec < 0xF00 {
            m.w32(PROJ.0 + rec, f[0]);
            m.w32(PROJ.0 + rec + 4, f[1]);
            m.w32(PROJ.0 + rec + 8, f[2]);
        }
    }
    common::run(m, |m| daggerfall::spans::polygon(m, POLY))
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    reciprocals(&mut base);
    let mut m = Machine::new(&img);
    let text = common::vectors("spans.txt");
    let mut lines = text.lines();
    let tables = lines.next().unwrap();
    assert_eq!(
        tables,
        format!("tables {} {}", digest(&base, (RECIP16, 0x1000)), digest(&base, (RECIP32, 0x1000))),
        "the reciprocal tables"
    );
    let (mut cases, mut walks, mut faults, mut multi, mut polys, mut hangs) = (0, 0, 0, 0, 0, 0);
    for line in lines {
        let p: Vec<&str> = line.split(" | ").collect();
        m.mem.copy_from_slice(&base.mem);
        m.dpmi_top = base.dpmi_top;
        m.dos = base.dos.clone();
        let head: Vec<&str> = p[0].split(' ').collect();
        let (case, seed) = (head[0], hex(head[1]));
        let view: Vec<u32> = p[1].split(' ').map(hex).collect();
        put(&mut m, HEADS_AREA.0, &fill(seed as u64, HEADS_AREA.1));
        put(&mut m, SURF.0, &fill((seed ^ 0x77) as u64, SURF.1));
        put(&mut m, TOP_AREA.0, &fill((seed ^ 0x3C3C_3C3C) as u64, TOP_AREA.1));
        put(&mut m, SCRATCH.0, &fill((seed ^ 0x5A5A_5A5A) as u64, SCRATCH.1));
        m.w32(HEAD_ROWS, view[0]);
        m.w32(WIDTH, view[1]);
        m.w32(PITCH, 0x140);
        reset_spans(&mut m);
        if head.get(2) == Some(&"p") {
            put(&mut m, PROJ.0, &fill((seed ^ 0x99) as u64, PROJ.1));
            put(&mut m, RING_AREA.0, &fill((seed ^ 0x98) as u64, RING_AREA.1));
            for (i, (poly, out)) in p[3].split(' ').zip(p[4].split(' ')).enumerate() {
                let res = projected(&mut m, poly);
                match out.split_once(':') {
                    Some(("ok", eax)) => {
                        assert_eq!(res, Some(hex(eax)), "case {case} polygon {i}");
                        polys += 1;
                    }
                    _ if out == "fault" => {
                        assert_eq!(res, None, "case {case} polygon {i}");
                        assert!(m.latched(), "case {case} polygon {i}: not stopped at a fault");
                        faults += 1;
                    }
                    _ => {
                        // a spent budget: the result only
                        assert_eq!(res, None, "case {case} polygon {i}");
                        hangs += 1;
                        break;
                    }
                }
                let s = m.r32(SURFACE);
                m.w32(SURFACE, s.wrapping_add(0x64));
            }
            if p[4].ends_with("hang") {
                continue;
            }
            let glob: Vec<u8> = GLOB.iter().flat_map(|a| m.r32(*a).to_le_bytes()).collect();
            let ds = format!(
                "{} {} {} {:08x} {} {} {} {}",
                digest(&m, HEADS_AREA),
                digest(&m, SURF),
                digest(&m, CODE),
                fnv(&glob),
                digest(&m, TOP_AREA),
                digest(&m, SCRATCH),
                digest(&m, PROJ),
                digest(&m, RING_AREA)
            );
            assert_eq!(ds, p[5], "state, case {case}: {}", p[3]);
            cases += 1;
            continue;
        }
        let pool = hex(p[2]);
        if pool != 0 {
            m.w32(POOL, pool);
        }
        let outs: Vec<&str> = p[4].split(' ').collect();
        let mut hang = false;
        for (i, poly) in p[3].split(' ').enumerate() {
            let before = m.r32(POOL);
            let res = polygon(&mut m, poly);
            match outs[i] {
                "ok" => {
                    assert_eq!(res, Some(()), "case {case} polygon {i}");
                    walks += 1;
                    multi += (m.r32(POOL).wrapping_sub(before) > 0x10) as u32;
                }
                "fault" => {
                    assert_eq!(res, None, "case {case} polygon {i}");
                    assert!(m.latched(), "case {case} polygon {i}: not stopped at a fault");
                    faults += 1;
                }
                _ => {
                    assert_eq!(res, None, "case {case} polygon {i}");
                    hang = true;
                }
            }
            let s = m.r32(SURFACE);
            m.w32(SURFACE, s.wrapping_add(0x64));
            if outs[i] != "ok" {
                break;
            }
        }
        if hang {
            continue;
        }
        let glob: Vec<u8> = GLOB.iter().flat_map(|a| m.r32(*a).to_le_bytes()).collect();
        let ds = format!(
            "{} {} {} {:08x} {} {}",
            digest(&m, HEADS_AREA),
            digest(&m, SURF),
            digest(&m, CODE),
            fnv(&glob),
            digest(&m, TOP_AREA),
            digest(&m, SCRATCH)
        );
        assert_eq!(ds, p[5], "state, case {case}: {}", p[3]);
        cases += 1;
    }
    assert!(cases >= 2100, "{cases} cases");
    assert!(polys > 400 && hangs < 20, "{polys} polygons through 158420, {hangs} hangs");
    assert!(walks > 3000 && faults > 30 && multi > 300, "{walks} walks, {faults} faults, {multi} with more than one span");
}
