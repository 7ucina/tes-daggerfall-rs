//! XnGine's pick 12A608 and the flats' pick 155508 against the original
//! (harness/gen_xnpick.py).
use daggerfall::machine::Machine;
use daggerfall::xnpick::{self, XnPickHooks};
mod common;
use common::{fill, fnv, hex};

const HEADS: (u32, usize) = (0xF_39E0, 0x1000);
const OUTS: (u32, usize) = (0x12_0280, 0x30);
const RINGS: (u32, usize) = (0x15_8EA0, 0x80);
const CLIPG: (u32, usize) = (0x15_8200, 0x14);
const GLOBS: (u32, usize) = (0x15_4C40, 0x30);
const SPANS: (u32, usize) = (0x3A_0000, 0x2000);
const FLATS: (u32, usize) = (0x3A_4000, 0x1000);
const FILLED: [(u32, usize); 7] = [HEADS, OUTS, RINGS, CLIPG, GLOBS, SPANS, FLATS];
const DIGESTS: [(u32, usize); 6] = [OUTS, RINGS, CLIPG, GLOBS, SPANS, FLATS];

/// 135DE4 answered as the original's stub was, in order; logged.
struct Rec {
    answers: Vec<u32>,
    calls: Vec<String>,
}

impl XnPickHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        assert_eq!(addr, 0x13_5DE4);
        let v = self.answers.get(self.calls.len()).copied().unwrap_or(0);
        common::log(m, &mut self.calls, format!("h {:x} {:x} {v:x}", args[0], args[1]));
        v
    }
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let (mut cases, mut faults, mut bounds, mut hits) = (0, 0, 0, 0);
    for line in common::vectors("xnpick.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let seed = hex(head[1]) as u64;
        let xy: Vec<u32> = p[1].split(' ').map(hex).collect();
        common::fresh_case(&mut m);
        for (i, (a, n)) in FILLED.iter().enumerate() {
            let b = fill(seed ^ (0x1111 * (i as u64 + 1)), *n);
            m.mem[*a as usize..*a as usize + n].copy_from_slice(&b);
        }
        for w in p[2].split(' ') {
            let (a, v) = w.split_once('=').unwrap();
            m.w32(hex(a), hex(v));
        }
        let answers = if p[4] == "-" {
            vec![]
        } else {
            p[4].split(" ; ").map(|c| hex(c.split(' ').nth(3).unwrap())).collect()
        };
        let mut h = Rec { answers, calls: vec![] };
        let res = common::run(&mut m, |m| xnpick::pick(m, &mut h, xy[0], xy[1]));
        let ctx = format!("case {}: {}", head[0], &line[..line.len().min(300)]);
        match p[3] {
            "fault" => {
                assert_eq!(res, None, "{ctx}");
                assert!(m.latched(), "{ctx}: not stopped at a fault");
                faults += 1;
            }
            "bound" => {
                assert_eq!(res, None, "{ctx}");
                assert!(m.bounded(), "{ctx}: not stopped at the bound");
                bounds += 1;
            }
            out => {
                assert_eq!(res.map(|v| format!("{v:x}")).as_deref(), Some(out), "{ctx}");
                if out != "0" {
                    hits += 1;
                }
            }
        }
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, p[4], "calls, {ctx}");
        let digs: Vec<String> =
            DIGESTS.iter().map(|(a, n)| format!("{:08x}", fnv(&m.mem[*a as usize..*a as usize + n]))).collect();
        assert_eq!(digs.join(" "), p[5], "digests, {ctx}");
        cases += 1;
    }
    assert!(cases >= 1500 && faults > 20 && bounds > 20 && hits > 300, "{cases} cases, {faults} faults, {bounds} bounds, {hits} hits");
}
