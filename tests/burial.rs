//! Becoming a vampire's burial (disease.rs's burial: 1E34D, 876AD, 9A0A0
//! and 86397 for real) against the original's 663CC..6643F on real
//! regions (harness/gen_burial.py).
use daggerfall::disease::{CurseHooks, burial};
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
use daggerfall::time::TimeHooks;
mod common;
use common::hex;

/// 66352's work area, as gen_burial.py's AREA (STACK_TOP - 400h).
const AREA: u32 = 0x3F_0000 - 0x400;
const R_WORK: u32 = 0x60_0000;
const R_TERRAIN: u32 = 0x68_0000;

/// Replays the original's logged calls (876AD's unported callees, the
/// block builders, 9A6D0, the fatal box).
struct Replay {
    log: Vec<(u32, Vec<u32>, u32)>,
    at: usize,
}

impl TimeHooks for Replay {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if m.stopped() {
            return 0;
        }
        let (want, wargs, ret) = self.log.get(self.at).unwrap_or_else(|| panic!("extra call {addr:x} {args:x?}"));
        assert_eq!((addr, args), (*want, wargs.as_slice()), "call {} differs", self.at);
        self.at += 1;
        *ret
    }
}

impl CurseHooks for Replay {
    fn redraw(&mut self, _: &mut Machine) {
        unreachable!("the burial redraws nothing")
    }
    fn message(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!("the burial says nothing")
    }
    fn equip_call(&mut self, _: &mut Machine, _: u32, _: &[u32]) -> u32 {
        unreachable!("the burial equips nothing")
    }
    // gen_burial stubs the block builders (as gen_enter does): by address
    fn burial_town_blocks(&mut self, m: &mut Machine) -> Option<()> {
        self.call(m, 0x1_EC32, &[]);
        Some(())
    }
    fn burial_dungeon_block(&mut self, m: &mut Machine, rec: u32) -> Option<()> {
        self.call(m, 0x3_5D6D, &[rec]);
        Some(())
    }
}

fn parse_log(s: &str) -> Vec<(u32, Vec<u32>, u32)> {
    if s == "-" {
        return Vec::new();
    }
    s.split(" ; ")
        .map(|e| {
            let (call, ret) = e.rsplit_once('=').unwrap();
            let (addr, args) = call.split_once(' ').unwrap();
            let args = args.split(',').filter(|s| !s.is_empty()).map(hex).collect();
            (hex(addr), args, hex(ret))
        })
        .collect()
}

fn case(rw: &mut common::RegionWorld, line: &str, seen: &mut std::collections::BTreeMap<String, i32>) {
    let p: Vec<&str> = line.split(" | ").collect();
    let head: Vec<&str> = p[0].split(' ').collect();
    rw.restore();
    let m = &mut rw.m;
    m.mem[0..0x100].fill(0);
    m.mem[R_WORK as usize..R_WORK as usize + 0x4_0000].fill(0);
    m.mem[R_TERRAIN as usize..R_TERRAIN as usize + 0x4_0000].fill(0);
    let world = m.r32(0x19_5AC4);
    let mut objs = vec![world];
    common::build_steps(rw, p[1], &mut objs);
    let m = &mut rw.m;
    m.w32(SEED, hex(head[2]));
    let mut h = Replay { log: parse_log(p[4]), at: 0 };
    let got = common::run(m, |m| burial(m, &mut h, AREA));
    *seen.entry(p[3].to_string()).or_insert(0) += 1;
    if p[3] == "hang" {
        // out of budget: result only
        assert_eq!((got, rw.m.exit_code), (None, None), "case {}", head[1]);
        return;
    }
    if p[3] == "fault" {
        // compared like an ok line up to the faulting access
        assert!(m.latched(), "a None that isn't a latched fault, case {}", head[1]);
    }
    let res = match got {
        Some(()) => "ok",
        None if m.exit_code == Some(10) => "exit",
        None => "fault",
    };
    assert_eq!(res, p[3], "result, case {}", head[1]);
    assert_eq!(h.at, h.log.len(), "calls missing, case {}", head[1]);
    let d = format!(
        "{} {:08x} {:08x} {:08x} {:x} {:08x} {:x}",
        rw.digests(),
        common::fnv(&rw.m.mem[R_WORK as usize..R_WORK as usize + 0x4_0000]),
        common::fnv(&rw.m.mem[0..0x100]),
        common::fnv(&rw.m.mem[R_TERRAIN as usize..R_TERRAIN as usize + 0x4_0000]),
        rw.m.r8(0x13_6911),
        common::fnv(&rw.m.mem[AREA as usize..AREA as usize + 0x34]),
        rw.m.r32(SEED)
    );
    assert_eq!(d, p[5], "memory, case {}", head[1]);
}

#[test]
fn matches_original() {
    if common::image().is_none() {
        return;
    }
    let mut seen = std::collections::BTreeMap::new();
    let mut region: Option<common::RegionWorld> = None;
    for line in common::vectors("burial.txt").lines() {
        if let Some(r) = line.strip_prefix("region ") {
            region = common::RegionWorld::with_tables(hex(r.split(' ').next().unwrap()));
            continue;
        }
        case(region.as_mut().unwrap(), line, &mut seen);
    }
    eprintln!("{seen:?}");
}
