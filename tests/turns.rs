//! Whole turns of main's loop against the original's (harness/gen_turns.py):
//! the scene session (Engine::scene_at), then turns in a row through
//! Engine::turn with the vectors' input, each turn's 320x200 screen and
//! DGROUP compared. A block's turns run on one session, so the first turn
//! that differs is the one that matters.
//!
//! DGROUP is compared with the C runtime's start-up stack 1B53D8..1B5520
//! zeroed: residue of the DOS start-up the Engine doesn't run, nothing
//! reads it.
//!
//! Not every turn matches yet (docs/rounds/wholeframe*.md list what
//! differs), so this is a ratchet: each block's run of leading turns
//! whose screen and DGROUP both match (after a matching set-up) must be
//! exactly `MATCHING` - a fix that lengthens it raises the number here.
//! Every difference is printed.
mod common;

use daggerfall::engine::{Engine, Input};

const SCREEN: u32 = 0x14_3550;
/// Per block (Privateer's Hold, outdoors at 17, 179, a town at 23, 0;
/// then rain outdoors, snow in the town, the dungeon with the view the
/// whole screen - the `poke` lines after their set-up): the leading turns
/// whose screen and DGROUP match the original's.
const MATCHING: [usize; 6] = [64, 64, 64, 32, 32, 32];
const RESIDUE: std::ops::Range<usize> = 0x1B_53D8..0x1B_5520;

/// DGROUP (170000..1B6000) with the residue zeroed, its digest.
fn dgroup(m: &[u8]) -> u32 {
    let mut dg = m[0x17_0000..0x1B_6000].to_vec();
    dg[RESIDUE.start - 0x17_0000..RESIDUE.end - 0x17_0000].fill(0);
    common::fnv(&dg)
}

#[test]
fn turns_match_the_original() {
    let Some(img) = common::image() else { return };
    let png = std::env::var("TURN_PNG").ok();
    let mut bad = Vec::new();
    let mut n = 0;
    let mut e: Option<Engine> = None;
    // per block: the leading turns whose screens matched, still leading
    let mut lead: Vec<(usize, bool)> = Vec::new();
    for line in common::vectors("turns.txt").lines() {
        if let Some(s) = line.strip_prefix("start ") {
            let w: Vec<&str> = s.split(' ').collect();
            let start = (w[0] != "z")
                .then(|| (w[0].parse::<u8>().unwrap(), w[1].parse::<u32>().unwrap(), w[2].as_bytes()[0]));
            if let (Some(e), Some(_)) = (&e, std::env::var_os("TURN_DEFAULTS")) {
                eprintln!("defaulted in the turns: {:x?}", e.defaulted());
            }
            let mut s = Engine::scene_at(&img, start).expect("scene");
            if std::env::var_os("TURN_DEFAULTS").is_some() {
                eprintln!("defaulted in the set-up: {:x?}", s.defaulted());
                eprintln!("mouse 12AC00: {:02x?}", &s.m.mem[0x12_AC00..0x12_AC10]);
                s.h.answered.clear();
            }
            e = Some(s);
            lead.push((0, true));
            continue;
        }
        let Some(e) = e.as_mut() else { continue };
        if let Some(p) = line.strip_prefix("poke ") {
            let v: Vec<u32> = p.split(' ').map(common::hex).collect();
            for i in 0..v[1] {
                e.m.w8(v[0] + i, (v[2] >> (8 * i)) as u8);
            }
            continue;
        }
        if let Some(want) = line.strip_prefix("setup | ") {
            let dg = &e.m.mem[0x17_0000..0x1B_6000];
            if let Some(p) = &png {
                std::fs::write(format!("{p}.s{n}.dg"), dg).unwrap();
            }
            let got = format!("dg {:08x}", dgroup(&e.m.mem));
            if got != want {
                bad.push(format!("setup before turn {n}: want {want}, got {got}"));
                if let Some((_, still)) = lead.last_mut() {
                    *still = false;
                }
            }
            continue;
        }
        let f: Vec<&str> = line.split(" | ").collect();
        let turn = f[0].trim_start_matches("turn ");
        let o: Vec<&str> = f[1].split(' ').collect();
        let keys = if o[0] == "-" { Vec::new() } else { o[0].split(',').map(|k| common::hex(k) as u8).collect() };
        let buttons = o[1].parse::<u8>().unwrap();
        let inp = Input {
            keys,
            left: buttons & 1 != 0,
            right: buttons & 2 != 0,
            dx: o[2].parse().unwrap(),
            dy: o[3].parse().unwrap(),
            at: None,
        };
        let r = e.turn(&inp);
        let m = &e.m;
        let scr = m.r32(SCREEN) as usize;
        let screen = &m.mem[scr..scr + 64000];
        let got = match r {
            Some(()) => format!(
                "ok | screen {:08x} dg {:08x}",
                common::fnv(screen),
                dgroup(&m.mem)
            ),
            None => format!("stopped (fault {}, exit {:?})", m.faulted(), m.exit_code),
        };
        if let Some(p) = &png {
            std::fs::write(format!("{p}.{n}.raw"), screen).unwrap();
            std::fs::write(format!("{p}.{n}.dg"), &m.mem[0x17_0000..0x1B_6000]).unwrap();
            std::fs::write(format!("{p}.{n}.xn"), &m.mem[0xC_0000..0x16_0000]).unwrap();
        }
        let want = f[2..].join(" | ");
        if got != want {
            bad.push(format!("turn {turn}: want {want}, got {got}"));
        }
        if let Some((k, still)) = lead.last_mut() {
            *still &= got == want;
            *k += *still as usize;
        }
        n += 1;
    }
    if let (Some(e), Some(_)) = (&e, std::env::var_os("TURN_DEFAULTS")) {
        eprintln!("defaulted in the turns: {:x?}", e.defaulted());
    }
    eprintln!("{} of {n} turns differ:\n{}", bad.len(), bad.join("\n"));
    let got: Vec<usize> = lead.iter().map(|l| l.0).collect();
    assert_eq!(got, MATCHING, "leading turns with the original's screen and DGROUP, per block");
}
