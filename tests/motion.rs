//! The player's motion against the original (harness/gen_motion.py): the
//! frame's time step 7E097, the step bob 77A23, the player put at a
//! marker 9A6D0.
use daggerfall::{motion, objcode};
mod common;
use common::{hex, PoolWorld};

const CAMERA: u32 = 0x19_5AA4;

#[test]
fn matches_original() {
    let Some(mut pw) = PoolWorld::new() else { return };
    let mut cases = 0;
    let mut faults = 0;
    for line in common::vectors("motion.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let (n, op): (u64, &str) = (head[0].parse().unwrap(), head[1]);
        pw.restore();
        let world = pw.m.r32(common::WORLD);
        for t in p[1].split(' ') {
            match t {
                "p" => {
                    pw.player();
                }
                "c" => {
                    let c = pw.child(world, 0x47);
                    pw.m.w32(CAMERA, c);
                }
                k => {
                    let (_, z) = k.split_once(':').unwrap();
                    pw.child(world, hex(z));
                }
            }
        }
        let m = &mut pw.m;
        for t in p[2].split(' ').filter(|t| !t.is_empty()) {
            let f: Vec<&str> = t.split(':').collect();
            let (a, k): (u32, usize) = (hex(f[0]), f[1].parse().unwrap());
            m.mem[a as usize..a as usize + k].copy_from_slice(&hex(f[2]).to_le_bytes()[..k]);
        }
        let args: Vec<u32> = if p[3] == "-" { vec![] } else { p[3].split(' ').map(hex).collect() };
        let got: Option<u32> = match op {
            "tick" => common::run(m, |m| {
                motion::frame_time(m);
                Some(0)
            }),
            "bob" => common::run(m, |m| {
                motion::step_bob(m);
                Some(0)
            }),
            "place" => common::run(m, |m| Some(objcode::place_player(m, args[0], args[1]))),
            o => panic!("{o}"),
        };
        let (res, rcalls) = p[4].split_once(' ').unwrap();
        assert_eq!(rcalls, "-", "{n} {op}: calls");
        match res {
            "fault" | "hang" => {
                assert!(got.is_none() && pw.m.exit_code.is_none(), "{n} {op}: the original gives {res}")
            }
            "exit" => assert!(got.is_none() && pw.m.exit_code == Some(10), "{n} {op}: exit"),
            _ => {
                assert!(got.is_some(), "{n} {op}: the port stops");
                // only 9A6D0 has a result (the others return no value)
                if op == "place" {
                    assert_eq!(format!("{:x}", got.unwrap()), res, "{n} {op}: result");
                }
            }
        }
        if res != "hang" && (res != "fault" || pw.m.latched()) {
            assert_eq!(pw.digests(), p[5], "{n} {op}: digests");
            assert_eq!(format!("{:x}", pw.m.r32(motion::CLOCK)), p[6], "{n} {op}: XnGine's clock");
            faults += usize::from(res == "fault");
        }
        cases += 1;
    }
    assert!(cases >= 3000, "{cases} cases");
    eprintln!("fault lines compared: {faults}");
}
