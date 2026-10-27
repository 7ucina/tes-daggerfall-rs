//! The bank's 3D view 6C29B (src/bankview.rs) against the original's
//! (harness/gen_bankview.py): the scene session (Engine::scene_at), the
//! case's distance, zoom keys, region, climate, clock, light scale and
//! records set, then the view run with the Engine's routes (the model
//! cache, XnGine's view and frame). The screen, DGROUP, XnGine's state
//! C0000..160000 (masked as tests/automap.rs masks them) and the records
//! are compared; the original's stale centre ("S") is fed to the port.
mod common;

use daggerfall::engine::Engine;

const RECS: u32 = 0x3A_0000;
const RECORD: u32 = 0x42;
const SCREEN: u32 = 0x14_3550;

#[test]
fn bank_view_matches_the_original() {
    let Some(img) = common::image() else { return };
    let mut bad = Vec::new();
    let mut n = 0;
    let mut start = None;
    for line in common::vectors("bankview.txt").lines() {
        if let Some(s) = line.strip_prefix("start ") {
            let w: Vec<&str> = s.split(' ').collect();
            start = Some((w[0].parse::<u8>().unwrap(), w[1].parse::<u32>().unwrap(), w[2].as_bytes()[0]));
            continue;
        }
        let f: Vec<&str> = line.split(" | ").collect();
        let case = f[0].trim_start_matches("case ");
        let o: Vec<&str> = f[1].split(' ').collect();
        let recs: Vec<u8> = (0..f[2].len()).step_by(2).map(|i| u8::from_str_radix(&f[2][i..i + 2], 16).unwrap()).collect();
        let st: Vec<u32> = f[3].trim_start_matches("S ").split(' ').map(common::hex).collect();
        // a fresh session per case (the original restores its snapshot)
        let mut e = Engine::scene_at(&img, start).expect("scene");
        let m = &mut e.m;
        m.w32(0x1A_41E0, common::hex(o[0]));
        m.w8(0x14_2314, o[1].parse().unwrap());
        m.w8(0x14_2315, o[2].parse().unwrap());
        m.w8(0x19_627B, o[3].parse().unwrap());
        let cidx: u32 = o[4].parse().unwrap();
        m.w8(0x19_6268, cidx as u8);
        m.w8(0x19_5E2A + cidx, o[5].parse().unwrap());
        m.w32(0x46C, common::hex(o[6]));
        m.w32(0x13_6911, common::hex(o[7]));
        let cnt: u32 = o[8].parse().unwrap();
        m.w8(0x13_2F58, o[9].parse().unwrap());
        for (i, b) in recs.iter().enumerate() {
            m.w8(RECS + i as u32, *b);
        }
        let r = e.m.guard(|m| daggerfall::bankview::view(m, &mut e.h, cnt, RECS, (st[0], st[1], st[2]))).flatten();
        let m = &e.m;
        let out = match r {
            Some(()) => "ok",
            None if m.exit_code.is_some() => "exit",
            None if m.bounded() => "hang",
            None => "fault",
        };
        let scr = m.r32(SCREEN) as usize;
        let xn = {
            let mut x = m.mem[0xC_0000..0x16_0000].to_vec();
            x[0xBA8..0xBAC].fill(0);
            x[0x7_2F64..0x7_2F68].fill(0);
            common::fnv(&x)
        };
        let dg = {
            let mut x = m.mem[0x17_0000..0x1B_6000].to_vec();
            x[0x4_53D8..0x4_5520].fill(0);
            x[0x2_6484..0x2_6488].fill(0);
            common::fnv(&x)
        };
        let log = if e.h.errors.is_empty() { "-".to_string() } else { e.h.errors.iter().map(|s| format!("X {}", s.trim_start_matches("fatal: ").trim_start_matches("archive: "))).collect::<Vec<_>>().join(" ") };
        let got = format!(
            "{} | {} | scr {:08x} dg {:08x} xn {:08x} recs {:08x}",
            log,
            out,
            common::fnv(&m.mem[scr..scr + 64000]),
            dg,
            xn,
            common::fnv(&m.mem[RECS as usize..(RECS + RECORD * cnt) as usize])
        );
        let want = f[4..].join(" | ");
        if got != want {
            bad.push(format!("case {case}:\n  want {want}\n  got  {got}"));
        }
        n += 1;
    }
    assert!(n > 0);
    assert!(bad.is_empty(), "{} of {n} differ:\n{}", bad.len(), bad.join("\n"));
}
