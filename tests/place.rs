//! The place dispatch's placers and the message box against the original
//! (harness/gen_place.py): 76FF2 ahead of the camera, 7716B near it or at
//! the ring, 77412 at a marker, 76E98 in front of the camera, 7DE82 the
//! message box, and the inventory's tab buttons; the calls by address, the answer, DGROUP, the objects,
//! the top of memory and 12B500.. compared, faults included.
use daggerfall::machine::Machine;
use daggerfall::uisupport::{self, SupportHooks};
mod common;
use common::{fill, fnv, hex};

const OBJ: u32 = 0x32_0000;
const TOP: u32 = 0x1FF_F000;

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
}

/// Logs each call as the generator's stubs do; the answering ones take
/// the case's answers in turn.
struct Rec {
    calls: Vec<String>,
    answers: Vec<u32>,
}

const ANSWERING: [u32; 3] = [0x14_B45B, 0x4_083A, 0x2_3C72];

impl SupportHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let mut s = format!("{addr:x}");
        for a in args {
            s += &format!(" {a:x}");
        }
        common::log(m, &mut self.calls, s);
        if ANSWERING.contains(&addr) && !self.answers.is_empty() {
            self.answers.remove(0)
        } else {
            0
        }
    }
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let keep: Vec<(usize, Vec<u8>)> = [(0x17_0000usize, 0x4_0000usize), (0x1A_4CA0, 0x320), (0x12_B500, 0x10)]
        .iter()
        .map(|&(a, k)| (a, m.mem[a..a + k].to_vec()))
        .collect();
    let mut cases = 0;
    for line in common::vectors("place.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let seed = hex(head[2]) as u64;
        for (a, b) in &keep {
            m.mem[*a..*a + b.len()].copy_from_slice(b);
        }
        for (a, k, s) in [(OBJ, 0x4000, 1), (TOP, 0x1000, 4)] {
            put(&mut m, a, &fill(seed ^ s, k));
        }
        for wr in p[2].split(' ').filter(|s| !s.is_empty()) {
            let f: Vec<&str> = wr.split(':').collect();
            let (wa, size, v) = (hex(f[0]), f[1].parse::<u32>().unwrap(), hex(f[2]));
            for k in 0..size {
                m.w8(wa + k, (v >> (8 * k)) as u8);
            }
        }
        let args: Vec<u32> = p[1].split(' ').filter(|s| !s.is_empty()).map(hex).collect();
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        let answers: Vec<u32> = if p[3] == "-" { Vec::new() } else { p[3].split(' ').map(hex).collect() };
        let mut h = Rec { calls: Vec::new(), answers };
        let got = common::run(&mut m, |m| {
            Some(match head[0] {
                "ahead" => Some(uisupport::place_ahead(m, &mut h, a(0))),
                "near" => Some(uisupport::place_near(m, &mut h, a(0), a(1), a(2))),
                "marker" => Some(uisupport::place_at_marker(m, &mut h, a(0))?),
                "front" => Some(uisupport::in_front(m, &mut h, a(0))?),
                "box" => {
                    uisupport::message_box(m, &mut h, a(0), a(1))?;
                    None
                }
                "tab1" | "tab2" | "tab3" | "tab4" => {
                    uisupport::inventory_tab(m, head[0][3..].parse().unwrap());
                    None
                }
                "noop" => None,
                op => panic!("op {op}"),
            })
        });
        let res = match got {
            None => "fault".to_string(),
            Some(None) => "ok".to_string(),
            Some(Some(v)) => format!("ok {v:x}"),
        };
        assert_eq!(res, p[4], "result: {}", p[0]);
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, p[5], "calls: {}", p[0]);
        let dig = [
            fnv(&m.mem[0x17_0000..0x1B_0000]),
            fnv(&m.mem[OBJ as usize..OBJ as usize + 0x4000]),
            fnv(&m.mem[TOP as usize..TOP as usize + 0x1000]),
            fnv(&m.mem[0x12_B500..0x12_B510]),
        ];
        let want: Vec<&str> = p[6].split(' ').collect();
        for (i, (g, w)) in dig.iter().zip(want.iter()).enumerate() {
            assert_eq!(&format!("{g:08x}"), w, "digest {i}: {}", p[0]);
        }
        cases += 1;
    }
    assert_eq!(cases, 1600);
}
