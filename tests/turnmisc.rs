//! The frame's and the walk's small per-turn routines against the
//! original (harness/gen_turnmisc.py): the night's events 26476, the
//! town's people kept about 3FCBD, the sheet's key 4259C, a pick
//! popup's answer 44E89, the guild halls 4BAE2, a click at the bottom
//! 5DA1D, the heap check 6A54B, the mouse read 7EED8 and a haggling frame
//! 685EC; the calls (with their answers), DGROUP, the pool and the heap
//! compared.
use daggerfall::building::BuildingHooks;
use daggerfall::machine::Machine;
use daggerfall::turnmisc;
use std::collections::HashMap;
mod common;
use common::{fnv, hex};

const POOL: u32 = 0x1E7_0000;

/// The callees that answer (their queued values, the last kept).
const ANSWERS: [u32; 6] = [0xC_7FD9, 0x3_FDD2, 0x4_2F0F, 0x3_92AD, 0xA_2A76, 0x6_8845];

struct Rec {
    calls: Vec<String>,
    queues: HashMap<u32, Vec<u32>>,
}

impl BuildingHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let mut s = format!("{addr:x}");
        // A2A76's entry is the caller's stack local: not logged (the
        // generator records no registers for it)
        // A0ED9's line and file are pushed constants (6A54B: push 175AD4h,
        // push 15Dh), which the generator's register log doesn't see
        if addr == 0xA_0ED9 {
            assert_eq!(args, [0x15D, 0x17_5AD4]);
        }
        let args = if addr == 0xA_2A76 || addr == 0xA_0ED9 { &[][..] } else { args };
        for a in args {
            s += &format!(" {a:x}");
        }
        let mut v = 0;
        if ANSWERS.contains(&addr) {
            if let Some(q) = self.queues.get_mut(&addr) {
                v = if q.len() > 1 { q.remove(0) } else { q.first().copied().unwrap_or(0) };
            }
            s += &format!(" {v:x}");
        }
        common::log(m, &mut self.calls, s);
        v
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut m = Machine::new(&img);
    m.mem.copy_from_slice(&base.mem);
    m.dpmi_top = base.dpmi_top;
    let mut cases = 0;
    for line in common::vectors("turnmisc.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = f[0].split(' ').collect();
        let (n, op, seed) = (hex(head[1]), head[2], hex(head[3]) as u64);
        let fill = common::fill(seed ^ 5, 0x2000);
        m.mem[POOL as usize..POOL as usize + 0x2000].copy_from_slice(&fill);
        m.mem[0x200_0000 - 0x200..0x200_0000].fill(0);
        let mut h = Rec { calls: Vec::new(), queues: HashMap::new() };
        let mut arg = 0;
        for wr in f[1].split(' ').filter(|w| *w != "-") {
            let p: Vec<&str> = wr.split(':').collect();
            match p[0] {
                "q" => {
                    h.queues.insert(hex(p[1]), p[2].split(',').map(hex).collect());
                }
                "arg" => arg = hex(p[1]),
                _ => {
                    let (a, size, v) = (hex(p[0]), hex(p[1]), hex(p[2]));
                    for k in 0..size {
                        m.w8(a + k, (v >> (8 * k)) as u8);
                    }
                }
            }
        }
        let mut ret = None;
        let got = common::run(&mut m, |m| {
            match op {
                "night" => turnmisc::night_events(m, &mut h),
                "people" => turnmisc::people_about(m, &mut h),
                "sheet" => turnmisc::sheet_key(m, &mut h, arg),
                "pick" => turnmisc::pick_answered(m, &mut h),
                "halls" => turnmisc::guild_halls(m, &mut h),
                "bottom" => ret = Some(turnmisc::bottom_click(m, &mut h)),
                "heap" => turnmisc::heap_check(m, &mut h, arg),
                "mouse" => turnmisc::mouse_poll(m, &mut h),
                _ => turnmisc::haggle(m, &mut h),
            }
            (!m.faulted()).then_some(())
        });
        let result = match (got, ret) {
            (None, _) => "fault".to_string(),
            (Some(()), Some(v)) => format!("ok:{v:x}"),
            (Some(()), None) => "ok".to_string(),
        };
        assert_eq!(result, f[3], "result, case {n}: {}", f[0]);
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, f[2], "calls, case {n}: {}", f[0]);
        let dig = [
            fnv(&m.mem[0x17_0000..0x1B_0000]),
            fnv(&m.mem[POOL as usize..POOL as usize + 0x2000]),
            fnv(&m.mem[0x12_B500..0x12_B510]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
        ];
        let want: Vec<&str> = f[4].split(' ').collect();
        for (i, (g, w)) in dig.iter().zip(want.iter()).enumerate() {
            assert_eq!(&format!("{g:08x}"), w, "digest {i}, case {n}: {}", f[0]);
        }
        cases += 1;
    }
    assert_eq!(cases, 1200);
}
