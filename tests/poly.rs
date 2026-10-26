//! XnGine's polygon pass - the queue sort 15810E and walk 12A7D0, the
//! model polygon loop 1403AF with 1404FA, and 158420's projecting branch
//! with the clipper 158678 - against the original (harness/gen_poly.py).
use daggerfall::machine::Machine;
use daggerfall::poly::{self, PolyHooks};
use daggerfall::render::{reset_spans, HEAD_ROWS, PITCH, WIDTH};
use daggerfall::spans::reciprocals;
mod common;
use common::{fill, fnv, hex};

const HEADS: (u32, usize) = (0xF_39E0, 0x10000);
const SURF: (u32, usize) = (0xD_B320, 0x2000);
const VERTS: (u32, usize) = (0xC_EAC0, 0x9000);
const RINGS: (u32, usize) = (0x15_8EA0, 0x400);
const CLIPG: (u32, usize) = (0x15_8200, 0x14);
const GLOB: [u32; 5] = [0x15_B980, 0x15_B984, 0xC_EA60, 0xC_EA64, 0xC_EA4C];
const PATCH: (u32, usize) = (0x14_0400, 0x140);
const WALKER: (u32, usize) = (0x15_B9C0, 0xE0);
const SCRATCH: (u32, usize) = (0x3A_0000, 0x10000);
const TOP: (u32, usize) = (0x1FF_0000, 0x10000);
const QUEUE: (u32, usize) = (0x13_F784, 0x400);
const CLEAR: (u32, usize) = (0x14_0A28, 0x1808);
const MODEL: u32 = 0x3A_0000;
const RECS: u32 = 0x3A_9000;
const POLY: u32 = 0x3A_2000;

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
}

fn digest(m: &Machine, (a, n): (u32, usize)) -> String {
    format!("{:08x}", fnv(&m.mem[a as usize..a as usize + n]))
}

fn digests(m: &Machine) -> String {
    let glob: Vec<u8> = GLOB.iter().flat_map(|a| m.r32(*a).to_le_bytes()).collect();
    let mut d: Vec<String> = [HEADS, SURF, VERTS, RINGS, CLIPG].iter().map(|r| digest(m, *r)).collect();
    d.push(format!("{:08x}", fnv(&glob)));
    d.extend([PATCH, WALKER, SCRATCH, TOP, QUEUE, CLEAR].iter().map(|r| digest(m, *r)));
    d.join(" ")
}

/// gen_poly's stubs: 135D00 answers a record by its arguments (or the
/// carry from the second call on when `fail`), 140284 the carry on its
/// `stop`-th call.
struct Rec {
    calls: Vec<String>,
    fail: bool,
    stop: u32,
    objects: u32,
}

impl PolyHooks for Rec {
    fn picture(&mut self, m: &mut Machine, file: u32, index: u32) -> Option<u32> {
        common::log(m, &mut self.calls, format!("p {file:x} {index:x} ffffffff"));
        if self.fail && self.calls.len() >= 2 {
            return None;
        }
        Some(RECS + 0x20 * (index.wrapping_add(file) & 3))
    }
    fn object(&mut self, m: &mut Machine, entry: u32, object: u32) -> bool {
        self.objects += 1;
        common::log(m, &mut self.calls, format!("o {entry:x} {object:x}"));
        self.objects == self.stop
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    reciprocals(&mut base);
    let text = common::vectors("poly.txt");
    let mut lines = text.lines();
    let init = lines.next().unwrap();
    let drawers: Vec<u32> = init.split(" | ").nth(1).unwrap().split(' ').map(hex).collect();
    for (i, d) in drawers.iter().enumerate() {
        base.w32(poly::DRAWERS + 4 * i as u32, *d);
    }
    let mut m = Machine::new(&img);
    let mut seen = std::collections::HashMap::<String, u32>::new();
    for line in lines {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let (case, seed, kind) = (head[0], hex(head[1]), head[2]);
        m.mem.copy_from_slice(&base.mem);
        m.dpmi_top = base.dpmi_top;
        m.dos = base.dos.clone();
        let view: Vec<u32> = p[1].split(' ').map(hex).collect();
        put(&mut m, HEADS.0, &fill(seed as u64, HEADS.1));
        put(&mut m, SURF.0, &fill((seed ^ 0x77) as u64, SURF.1));
        put(&mut m, VERTS.0, &fill((seed ^ 0x11) as u64, VERTS.1));
        put(&mut m, RINGS.0, &fill((seed ^ 0x98) as u64, RINGS.1));
        put(&mut m, CLIPG.0, &fill((seed ^ 0x55) as u64, CLIPG.1));
        put(&mut m, TOP.0, &fill((seed ^ 0x3C3C_3C3C) as u64, TOP.1));
        put(&mut m, SCRATCH.0, &fill((seed ^ 0x5A5A_5A5A) as u64, SCRATCH.1));
        put(&mut m, QUEUE.0, &fill((seed ^ 0x66) as u64, QUEUE.1));
        m.w32(HEAD_ROWS, view[0]);
        m.w32(WIDTH, view[1]);
        m.w32(PITCH, 0x140);
        reset_spans(&mut m);
        let mut param = 0u32;
        if p[2] != "-" {
            for w in p[2].split(' ') {
                let (a, v) = w.split_once('=').unwrap();
                let (a, v) = (hex(a), hex(v));
                if a == 0 {
                    param = v;
                } else {
                    m.w32(a, v);
                }
            }
        }
        let mut h = Rec { calls: Vec::new(), fail: false, stop: 0, objects: 0 };
        let res: Option<String> = match kind {
            "s" => common::run(&mut m, |m| poly::sort(m, QUEUE.0, 0, param)).map(|_| "ok".into()),
            "q" => {
                h.stop = param;
                common::run(&mut m, |m| poly::queue(m, &mut h)).map(|_| "ok".into())
            }
            "m" => {
                h.fail = param != 0;
                common::run(&mut m, |m| poly::polygons(m, &mut h, MODEL)).map(|c| format!("ok:{}", c as u8))
            }
            _ => common::run(&mut m, |m| poly::polygon(m, POLY, param)).map(|c| format!("ok:{}", c as u8)),
        };
        let out = p[3];
        let ctx = format!("case {case} ({kind}): {}", &line[..line.len().min(300)]);
        match out {
            "hang" | "bound" => {
                // a spent budget (the span insert's endless lists, a ring
                // run past its end): the result only
                assert_eq!(res, None, "{ctx}");
                *seen.entry(format!("{kind} hang")).or_default() += 1;
                continue;
            }
            "fault" => {
                assert_eq!(res, None, "{ctx}");
                assert!(m.latched(), "{ctx}: not stopped at a fault");
            }
            _ => assert_eq!(res.as_deref(), Some(out), "{ctx}"),
        }
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, p[4], "calls, {ctx}");
        assert_eq!(digests(&m), p[5], "state, {ctx}");
        *seen.entry(format!("{kind} {out}")).or_default() += 1;
    }
    let n = |k: &str| seen.iter().filter(|(s, _)| s.starts_with(k)).map(|(_, v)| *v).sum::<u32>();
    assert!(n("s ok") >= 100 && n("q ok") >= 100, "{seen:?}");
    assert!(n("m ok:0") >= 450 && n("m fault") >= 5 && n("c ok:1") >= 60 && n("c ok:0") >= 100, "{seen:?}");
}
