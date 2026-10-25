//! links.c's moving side against the original (harness/gen_linkmove.py).
use daggerfall::links;
mod common;
use common::{hex, PoolWorld};

const LINKS: u32 = 0x19_9D78;
const ACTIVE: u32 = 0x1A_3978;

#[test]
fn matches_original() {
    let Some(mut pw) = PoolWorld::new() else { return };
    let mut cases = 0;
    let mut faults = 0;
    for line in common::vectors("linkmove.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let (n, op): (u64, &str) = (head[0].parse().unwrap(), head[1]);
        pw.restore();
        let world = pw.m.r32(common::WORLD);
        for z in p[1].split(' ') {
            pw.child(world, hex(z));
        }
        let m = &mut pw.m;
        m.mem[LINKS as usize..LINKS as usize + 0x40 * 0x27].copy_from_slice(&common::fill(n, 0x40 * 0x27));
        m.mem[ACTIVE as usize..ACTIVE as usize + 0x100].copy_from_slice(&common::fill(n + 1_000_000, 0x100));
        for t in p[2].split(' ').filter(|t| !t.is_empty()) {
            let f: Vec<&str> = t.split(':').collect();
            let (a, k): (u32, usize) = (hex(f[0]), f[1].parse().unwrap());
            m.mem[a as usize..a as usize + k].copy_from_slice(&hex(f[2]).to_le_bytes()[..k]);
        }
        let args: Vec<u32> = if p[3] == "-" { vec![] } else { p[3].split(' ').map(hex).collect() };
        let mut calls: Vec<String> = vec![];
        let got: Option<u32> = match op {
            "setup" => links::set_up(m, |_, msg| calls.push(format!("50069 {msg:x}"))).map(|()| 0),
            "start" => links::start(m, args[0], args[1]).map(|()| 0),
            "ready" => m.guard(|m| links::ready(m, args[0])).map(|()| 0),
            "dir" => links::set_direction(m, args[0], args[1]).map(|()| 0),
            "move" => links::movement(m, args[0]),
            o => panic!("{o}"),
        };
        let (res, rcalls) = p[4].split_once(' ').unwrap();
        let calls = if calls.is_empty() { "-".to_string() } else { calls.join(" ; ") };
        assert_eq!(calls, rcalls, "{n} {op}: calls");
        match res {
            "fault" | "hang" => assert!(got.is_none() && pw.m.exit_code.is_none(), "{n} {op}: the original gives {res}"),
            "exit" => assert!(got.is_none() && pw.m.exit_code == Some(10), "{n} {op}: exit"),
            _ => {
                assert!(got.is_some(), "{n} {op}: the port stops");
                // only 657B2 has a result
                if op == "move" {
                    assert_eq!(format!("{:x}", got.unwrap()), res, "{n} {op}: result");
                }
            }
        }
        // a fault line's state too, up to the fault (a hang, or a modelled
        // stop, the result only)
        if res != "hang" && (res != "fault" || pw.m.latched()) {
            assert_eq!(pw.digests(), p[5], "{n} {op}: digests");
            faults += usize::from(res == "fault");
        }
        cases += 1;
    }
    assert!(cases >= 1000, "{cases} cases");
    eprintln!("fault lines compared: {faults}");
}
