//! Spells in the world (5C1CA, 5BCDE, 5C448, 5C6A2, 5C856, 5C897,
//! 5C8CA, 5CA87, 7D774, 7D7BA, 2F490) against the original
//! (harness/gen_missile.py).
use daggerfall::itemgen::NoItemHooks;
use daggerfall::machine::Machine;
use daggerfall::missile::*;
use daggerfall::random::SEED;
mod common;
use common::{MissileAnswers, PoolWorld, fill, fnv, hex};

const SCR: u32 = 0x3A_0000;
const BOOK_AT: u32 = SCR + 0x1000;

#[derive(Default)]
struct Rec {
    calls: Vec<String>,
    ans: MissileAnswers,
}

impl MissileHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if let Some(v) = self.ans.call(m, addr, args, &mut self.calls) {
            return v;
        }
        let mut s = format!("{addr:x}");
        for x in args {
            s += &format!(" {x:x}");
        }
        common::log(m, &mut self.calls, s);
        0
    }
}

#[test]
fn matches_original() {
    let Some(mut pw) = PoolWorld::new() else { return };
    let low = pw.m.mem[..0x1_0000].to_vec();
    let mut cases = 0;
    let mut faults = 0;
    let mut kinds = std::collections::HashMap::new();
    for line in common::vectors("missile.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = head[0].parse().unwrap();
        let op = head[1];
        let args: Vec<u32> = head[2..].iter().filter(|s| !s.is_empty()).map(|s| hex(s)).collect();
        let ans: std::collections::HashMap<&str, &str> =
            p[2].split(' ').filter_map(|kv| kv.split_once(':')).collect();
        pw.restore();
        pw.m.mem[..0x1_0000].copy_from_slice(&low);
        let player = pw.player_sized(0x300);
        let world = pw.m.r32(common::WORLD);
        let _cam = pw.child(world, 0x80);
        let crs: Vec<u32> = (0..3).map(|_| pw.child(world, 0x300)).collect();
        let book = pw.item(&mut NoItemHooks, player, 0x1B, 0);
        let bspells: Vec<u32> = (0..3).map(|_| pw.child(book, 0xA0)).collect();
        let under = if ans["under"] == "1" { world } else { player };
        let spell = pw.child(under, 0xA0);
        pw.child(spell, 0x30);
        for (k, &o) in [player].iter().chain(&crs).enumerate() {
            let b = fill(n * 8 + k as u64, 0x300 - 0x47);
            pw.m.mem[o as usize + 0x47..o as usize + 0x300].copy_from_slice(&b);
        }
        pw.m.mem[SCR as usize..SCR as usize + 0x4000].fill(0);
        let b = fill(n * 16 + 5, 0x80 * 0x59);
        pw.m.mem[BOOK_AT as usize..BOOK_AT as usize + b.len()].copy_from_slice(&b);
        for (k, &o) in bspells.iter().enumerate() {
            let b = fill(n * 16 + 8 + k as u64, 0xA0 - 0x47);
            pw.m.mem[o as usize + 0x47..o as usize + 0xA0].copy_from_slice(&b);
        }
        let _ = spell;
        let m = &mut pw.m;
        for t in p[1].split(' ') {
            let f: Vec<&str> = t.split(':').collect();
            let (a, s, v) = (hex(f[0]) as usize, f[1].parse::<usize>().unwrap(), hex(f[2]));
            m.mem[a..a + s].copy_from_slice(&v.to_le_bytes()[..s]);
        }
        let mut h = Rec { ans: MissileAnswers::new(&ans, SCR), ..Default::default() };
        // one guard around the call: a nested fault is the original's stop
        let got: Option<u32> = common::run(m, |m| match op {
            "launch" => launch(m, &mut h, args[0], args[1], args[2]).map(|_| 0),
            "letgo" => let_go(m, &mut h, args[0]).map(|_| 0),
            "fly" => fly(m, &mut h, args[0]),
            "area" => area(m, &mut h, args[0]).map(|_| 0),
            "hit" => m.guard(|m| hit(m, &mut h, args[0], args[1])).flatten().map(|_| 0),
            "name" => m.guard(|m| name(m, args[0])).flatten().map(|_| 0),
            "cpic" => m.guard(|m| cast_picture(m, args[0])).map(|_| 0),
            "pframe" => m.guard(|m| picture_frame(m, &mut h)).map(|_| 0),
            "queue" => m.guard(|m| queue(m, args[0], args[1])).map(|_| 0),
            "drain" => cast_queued(m, &mut h).map(|_| 0),
            "flash" => flash(m, &mut h, args[0], args[1], args[2]).map(|_| 0),
            _ => panic!("{op}"),
        });
        let o: Vec<&str> = p[3].splitn(2, ' ').collect();
        let res = o[0];
        if res == "hang" || (res == "fault" && !pw.m.latched()) {
            // a hang, or a modelled stop: the result only
            assert!(got.is_none(), "{line}");
            assert_eq!(pw.m.exit_code, None, "the port ended the game where the original faulted");
        } else {
            if res == "fault" {
                // the calls and state up to the fault
                assert!(got.is_none(), "{line}");
                assert_eq!(pw.m.exit_code, None, "the port ended the game where the original faulted");
                faults += 1;
            } else {
                assert!(got.is_some(), "{line}");
            }
            if op == "fly" && res != "fault" {
                assert_eq!(got, Some(hex(res)), "{line}");
            }
            let want = p[4].rsplitn(2, ' ').collect::<Vec<_>>();
            let digest = format!("{} {:08x}", pw.digests(), fnv(&pw.m.mem[SCR as usize..SCR as usize + 0x4000]));
            assert_eq!(digest, want[1], "{line}");
            assert_eq!(pw.m.r32(SEED), want[0].parse::<u32>().unwrap(), "{line}");
            assert_eq!(h.calls.join(" ; "), if o[1] == "-" { "" } else { o[1] }, "{line}");
        }
        *kinds.entry(format!("{op} {}", if res == "fault" || res == "hang" { res } else { "ok" })).or_insert(0) += 1;
        cases += 1;
    }
    eprintln!("{kinds:?}");
    assert!(cases >= 1500, "{cases} {kinds:?}");
    eprintln!("fault lines compared: {faults}");
    assert!(faults > 0, "no fault line latched");
}
