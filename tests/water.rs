//! XnGine's water surface 12F79C (src/water.rs) against the original's
//! (harness/gen_water.py): on the scene session (Engine::scene), the
//! case's level, camera, view matrix and view globals, the screen and
//! round it fill(seed), the S-buffer rows' heads pointing at the case's
//! span lists in the scratch; XnGine's state, the region, the scratch
//! and the clipper's new vertex compared.
mod common;

use daggerfall::engine::Engine;
use daggerfall::machine::Machine;
use daggerfall::water;

const BUF: u32 = 0x1F0_0000;
const BUF_LEN: usize = 0x1400;
const SURF: u32 = BUF + 0x1000;
const HEADS: u32 = 0xF_39F0;
const SCREEN: u32 = 0x14_3550;
const SCRATCH: u32 = 0x14_7954;

fn lay(m: &mut Machine, lists: &str, surfs: &str, seed: u64) {
    m.mem[BUF as usize..BUF as usize + BUF_LEN].fill(0);
    let lists: Vec<&str> = lists.split('/').collect();
    for (i, l) in lists.iter().enumerate() {
        let base = BUF + 0x100 * i as u32;
        let cyc = l.starts_with('!');
        let nodes: Vec<Vec<u32>> =
            l.trim_start_matches('!').split_whitespace().map(|n| n.split(',').map(common::hex).collect()).collect();
        for (j, nd) in nodes.iter().enumerate() {
            let n = base + 0x10 * j as u32;
            let next = if cyc && j == nodes.len() - 1 { base } else { n + 0x10 };
            m.w32(n, next);
            m.w16(n + 4, nd[0] as u16);
            m.w16(n + 6, nd[1] as u16);
            m.w32(n + 8, nd[2]);
            m.w32(n + 0xC, SURF + 0x80 * nd[3]);
        }
        if !cyc {
            let t = base + 0x10 * nodes.len() as u32;
            m.w32(t, t);
        }
    }
    for (k, v) in surfs.split(' ').enumerate() {
        m.w32(SURF + 0x80 * k as u32 + 0x60, common::hex(v));
    }
    let pick = common::fill(seed ^ 0x5555, 200);
    for (r, p) in pick.iter().enumerate() {
        m.w32(HEADS + 16 * r as u32, BUF + 0x100 * (*p as usize % lists.len()) as u32);
    }
}

fn state(m: &Machine, region: u32, filled: &[u8]) -> String {
    let mut xn = m.mem[0xC_0000..0x16_0000].to_vec();
    xn[0xBA8..0xBAC].fill(0);
    let s = m.r32(SCRATCH) as usize;
    let now = &m.mem[region as usize..region as usize + 0x21000];
    let drawn = now.iter().zip(filled).filter(|(a, b)| a != b).count();
    format!(
        "w {drawn:x} st {:08x} r {:08x} b {:08x} s {:08x}",
        common::fnv(&xn),
        common::fnv(&m.mem[region as usize..region as usize + 0x21000]),
        common::fnv(&m.mem[BUF as usize..BUF as usize + BUF_LEN]),
        common::fnv(&m.mem[s..s + 16])
    )
}

#[test]
fn water_matches_the_original() {
    let Some(img) = common::image() else { return };
    let mut e = Engine::scene(&img).expect("scene");
    let base = e.m.mem.clone();
    let region = e.m.r32(SCREEN) - 0x1000;
    let (mut bad, mut n) = (Vec::new(), 0);
    for line in common::vectors("water.txt").lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        let (case, seed) = f[0].trim_start_matches("case ").split_once(' ').unwrap();
        let seed = u64::from_str_radix(seed, 16).unwrap();
        let g: Vec<u32> = f[1].split(' ').map(common::hex).collect();
        let m = &mut e.m;
        m.mem.copy_from_slice(&base);
        m.w32(water::LEVEL, g[0]);
        m.w32(0xC_23C8, g[1]);
        m.w32(0xC_23BC, g[2]);
        for i in 0..9 {
            m.w32(0x13_6E24 + 4 * i, g[3 + i as usize]);
        }
        m.w32(0x14_2944, g[12]);
        m.w32(0x14_294C, g[13]);
        m.w32(0xC_EA28, g[14]);
        m.w32(0xC_EA30, g[15]);
        m.w32(0xC_EA34, g[16]);
        m.w32(0xC_EA2C, g[17]);
        m.w32(0x13_695D, g[18]);
        m.w32(0x14_2930, g[19]);
        let fillb = common::fill(seed, 0x21000);
        m.mem[region as usize..region as usize + 0x21000].copy_from_slice(&fillb);
        lay(m, f[2].trim_start_matches("lists "), f[3].trim_start_matches("surf "), seed);
        m.guard(|m| {
            water::surface(m);
            Some(())
        });
        let out = if m.bounded() {
            "bound"
        } else if m.latched() {
            "fault"
        } else {
            "ok"
        };
        let got = format!("{out} {}", state(m, region, &fillb));
        if got != f[4] {
            bad.push(format!("case {case}: want {}\n          got  {got}", f[4]));
        }
        n += 1;
    }
    assert!(n > 0);
    assert!(bad.is_empty(), "{} of {n} differ:\n{}", bad.len(), bad.join("\n"));
}
