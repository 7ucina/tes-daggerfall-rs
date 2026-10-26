//! XnGine's outdoor world maps (src/xnworld.rs) against the original's
//! (harness/gen_xnworld.py): on the scene session started outside
//! Privateer's Hold (Engine::scene_at), the camera put at the case's place,
//! the camera set C2FF5, then (scroll cases) the camera moved and C2E05,
//! (some) a second C2FF5 elsewhere, then the quarter tiles C3A60; the four
//! maps, the scratch and the world variables compared.
mod common;

use daggerfall::engine::Engine;
use daggerfall::machine::Machine;

const MAPS: [u32; 4] = [0xC_28BC, 0xC_28C0, 0xC_28C4, 0xC_28C8];
const MAP_LEN: usize = 0x1_0100;

fn digests(m: &Machine) -> String {
    let d = |a: u32, n: usize| common::fnv(&m.mem[a as usize..a as usize + n]);
    let maps: Vec<String> = MAPS.iter().map(|&p| format!("{:08x}", d(m.r32(p), MAP_LEN))).collect();
    format!("maps {} scratch {:08x} vars {:08x}", maps.join(" "), d(m.r32(0x14_7954), MAP_LEN), d(0xC_2300, 0x700))
}

#[test]
fn world_maps_match_the_original() {
    let Some(img) = common::image() else { return };
    let mut bad = Vec::new();
    let mut n = 0;
    for line in common::vectors("xnworld.txt").lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        let case = f[0].trim_start_matches("case ");
        let o: Vec<i64> = f[1].split(' ').map(|v| v.parse().unwrap()).collect();
        let (x, z, dx, dz) = (o[0] as u32, o[1] as u32, o[2] as u32, o[3] as u32);
        let (x2, z2) = (o[4] as u32, o[5] as u32);
        let quarter = case.parse::<u32>().unwrap() & 3;
        let mut e = Engine::scene_at(&img, Some((17, 179, b't'))).expect("scene");
        e.m.w32(0xC_23C4, x);
        e.m.w32(0xC_23CC, z);
        let h = &mut e.h;
        let r = e.m.guard(|m| {
            daggerfall::view::route(m, h, 0xC_2FF5, &[]);
            if (dx | dz) != 0 && !m.faulted() {
                m.w32(0xC_23C4, x.wrapping_add(dx));
                m.w32(0xC_23CC, z.wrapping_add(dz));
                daggerfall::view::route(m, h, 0xC_2E05, &[]);
            }
            if (x2 | z2) != 0 && !m.faulted() {
                m.w32(0xC_23C4, x2);
                m.w32(0xC_23CC, z2);
                daggerfall::view::route(m, h, 0xC_2FF5, &[]);
            }
            if !m.faulted() {
                daggerfall::view::route(m, h, 0xC_3A60, &[quarter]);
            }
        });
        let m = &e.m;
        let got = match r {
            Some(()) if !m.faulted() => format!("ok | {}", digests(m)),
            _ => "fault".to_string(),
        };
        let want = f[2..].join(" | ");
        let want = if want.starts_with("fault") { "fault".to_string() } else { want };
        if got != want {
            bad.push(format!("case {case}: want {want}, got {got}"));
        }
        n += 1;
    }
    assert!(n > 0);
    assert!(bad.is_empty(), "{} of {n} differ:\n{}", bad.len(), bad.join("\n"));
}
