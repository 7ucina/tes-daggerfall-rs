//! Entering and leaving areas against the original (harness/gen_enter.py):
//! each case's world built on a pool-backed session from the steps in
//! its line, then one routine run.
use daggerfall::archive::ArchiveHooks;
use daggerfall::enter::*;
use daggerfall::machine::Machine;
use daggerfall::map::RegionHooks;
mod common;
use common::{hex, PoolWorld};

const SCRATCH: u32 = 0x3C_0000;
/// XnGine's two terrain maps (gen_enter.TERRAIN).
const TERRAIN: u32 = 0x60_0000;
/// The answers the synthetic cases give 86B0B's and 86794's callees
/// (gen_enter.FIXED): 9A6D0, 4083A, C7FD9, 25BDD's base.
const FIXED: [u32; 4] = [1, 1, 0x1234, 0];

struct Rec {
    calls: Vec<String>,
    /// C2D81, 41347, 342E3, 14B45B; then 86B0B's and 86794's 9A6D0,
    /// 4083A, C7FD9 and 25BDD's base (gen_enter.FIXED, or the line's).
    rets: Vec<u32>,
    /// 25BDD's calls so far (its answer is the base plus 7 per call and 1
    /// per 100h calls).
    lights: u32,
    /// Aim 3 ('realregion'): the port builds the blocks (townblock.rs,
    /// dungeonblock.rs) and answers their XnGine callees as gen_enter's
    /// real_answer does - rets[8..11] the SZ and MDL bases and `nils`;
    /// the calls so far to 14B45B, CE808, 85163, 135DE4 and 135D00.
    real: bool,
    counts: [u32; 5],
}

/// 135DE4's and 135D00's records (gen_enter.PICREC, PICD).
const PICREC: u32 = 0x79_F100;
const PICD: u32 = 0x7A_0000;

impl Rec {
    fn count(&mut self, i: usize) -> u32 {
        self.counts[i] += 1;
        self.counts[i] - 1
    }

    /// 135DE4 / 135D00: 0 for the case's first `nils` calls.
    fn picture(&mut self, i: usize, rec: u32) -> u32 {
        if self.count(i) < self.rets[10] { 0 } else { rec }
    }
}

impl ArchiveHooks for Rec {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        // the fatal box, stubbed "X" in the generator (with its message
        // in aim 3, where the builders' boxes differ only in it)
        common::log(m, &mut self.calls, if self.real { format!("X {msg:x}") } else { "X".to_string() });
    }
}

impl RegionHooks for Rec {
    fn leave_area(&mut self, m: &mut Machine) {
        // 86314 runs ported
        leave_region(m, self);
    }
    fn load_region(&mut self, m: &mut Machine, region: u32) {
        common::log(m, &mut self.calls, format!("R {region:x}"));
    }
}

impl EnterHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let (tag, ret) = match addr {
            0xC_2FF5 => ("CAM", None),
            0x6_9D36 => ("SND", None),
            0x4_A6B5 => ("TXT", None),
            0xC_3FCB => ("C3F", None),
            0xC_3A60 => ("C3A", None),
            0x7_6CF7 => ("CF7", None),
            0x6_0430 => ("MAG", None),
            0x6_077F => ("ART", None),
            0x5_F75B => ("BOOK", None),
            0x1_EC32 => ("BLK", None),
            0x3_5D6D => ("DB", None),
            0x2_87BD => ("MAP", None),
            0x4_10D7 => ("DR", None),
            0xC_E6E2 => ("PO", None),
            0xC_D33A => ("PAL", None),
            0x13_5E39 => ("TW", None),
            0x7_CBA1 => ("MSG", None),
            0x3_F09F => ("BOX", None),
            0x6_9938 => ("S", None),
            0x7_0370 => ("REP", None),
            0x4_0C87 => ("G", None),
            0x1_38E4 => ("J", None),
            0xC_2D81 => ("ID", Some(self.rets[0])),
            0x4_1347 => ("SEEN", Some(self.rets[1])),
            0x3_42E3 => ("Q", Some(self.rets[2])),
            0x14_B45B if self.real => {
                let i = self.count(0);
                ("Y", Some(self.rets[3].wrapping_add(0x13 * i)))
            }
            0x14_B45B => ("Y", Some(self.rets[3])),
            0xC_E808 if self.real => {
                let i = self.count(1);
                ("SZ", Some(self.rets[8].wrapping_add(0x101 * i)))
            }
            0x8_5163 if self.real => {
                let i = self.count(2);
                ("MDL", Some(self.rets[9] ^ i))
            }
            0x13_5DE4 if self.real => ("PIC", Some(self.picture(3, PICREC))),
            0x13_5D00 if self.real => ("PD", Some(self.picture(4, PICD))),
            0xC_7F07 if self.real => ("OR", None),
            0x9_A6D0 => ("FL", Some(self.rets[4])),
            0x4_083A => ("FS", Some(self.rets[5])),
            0xC_7FD9 => ("DI", Some(self.rets[6])),
            0x2_5BDD => {
                let v = self.rets[7].wrapping_add(7 * self.lights + (self.lights >> 8)) & 0xFF;
                self.lights += 1;
                ("LT", Some(v))
            }
            a => panic!("unexpected call {a:x}"),
        };
        let mut s = tag.to_string();
        for a in args {
            s += &format!(" {a:x}");
        }
        if let Some(v) = ret {
            s += &format!(" {v:x}");
        }
        common::log(m, &mut self.calls, s);
        ret.unwrap_or(0)
    }
    // gen_enter stubs the block builders (by address), except in aim 3,
    // where the port's run (the defaults')
    fn town_blocks(&mut self, m: &mut Machine) -> Option<()> {
        if self.real {
            return daggerfall::arrive::town_blocks(m, self);
        }
        self.call(m, 0x1_EC32, &[]);
        Some(())
    }
    fn dungeon_block(&mut self, m: &mut Machine, rec: u32) -> Option<()> {
        if self.real {
            return daggerfall::arrive::dungeon_block(m, self, rec);
        }
        self.call(m, 0x3_5D6D, &[rec]);
        Some(())
    }
}

/// A dungeon's door (building.rs 7461D, gen_enter's aim 2): building.rs
/// reaches the arrival code through its ByCall, which sends the fatal
/// box and the region hooks by address too.
impl daggerfall::building::BuildingHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            0x5_0069 => {
                common::log(m, &mut self.calls, "X".to_string());
                0
            }
            0x8_6314 => {
                leave_region(m, self);
                0
            }
            0x1_DF7F => {
                common::log(m, &mut self.calls, format!("R {:x}", args[0]));
                0
            }
            _ => EnterHooks::call(self, m, addr, args),
        }
    }
}

/// The region-backed cases' buffers (gen_enter.R_WORK, R_TERRAIN).
const R_WORK: u32 = 0x60_0000;
const R_TERRAIN: u32 = 0x68_0000;

// gen_enter.py prints its synthetic cases and aim block 5 (enter.txt) and
// gen_enterregion.py its region-backed blocks and aims 2-4
// (enterregion.txt); every case restores its session, so the two files
// replay on their own, in parallel
#[test]
fn matches_original() {
    replay("enter.txt", 2000);
}

#[test]
fn matches_original_region() {
    replay("enterregion.txt", 400);
}

fn replay(file: &str, min: usize) {
    let Some(mut synthetic) = PoolWorld::new() else { return };
    // the region-backed cases' session (a 'region R' line), once reached
    let mut region: Option<common::RegionWorld> = None;
    // aim 3's blocks built for real ('realregion R' lines)
    let mut real_blocks = false;
    let mut n = 0;
    let mut faults = 0;
    let mut ops = std::collections::HashMap::new();
    for line in common::vectors(file).lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        if let Some(r) = p[0].strip_prefix("region ") {
            region = common::RegionWorld::with_tables(hex(r));
            // aim 4 comes after aim 3: its blocks are stubbed again
            real_blocks = false;
            continue;
        }
        if p[0] == "synthetic" {
            // aim block 4: back to the synthetic world
            region = None;
            real_blocks = false;
            continue;
        }
        if let Some(r) = p[0].strip_prefix("realregion ") {
            region = common::RegionWorld::with_tables(hex(r));
            real_blocks = true;
            continue;
        }
        let real = region.is_some();
        let pw: &mut PoolWorld = match region.as_mut() {
            Some(rw) => rw,
            None => &mut synthetic,
        };
        pw.restore();
        pw.m.mem[0..0x100].fill(0);
        if real {
            pw.m.mem[R_WORK as usize..R_WORK as usize + 0x4_0000].fill(0);
            pw.m.mem[R_TERRAIN as usize..R_TERRAIN as usize + 0x4_0000].fill(0);
        } else {
            pw.m.mem[TERRAIN as usize..TERRAIN as usize + 0x4_0000].fill(0);
            pw.m.mem[SCRATCH as usize..SCRATCH as usize + 0x1_8000].fill(0);
        }
        let world = pw.m.r32(0x19_5AC4);
        let mut objs = vec![world];
        common::build_steps(pw, p[1], &mut objs);
        // the op, its arguments and the hooks' answers (4 and gen_enter's
        // FIXED; all 8 in the region-backed cases)
        let w: Vec<&str> = p[2].split(' ').filter(|s| !s.is_empty()).collect();
        let nrets = if real_blocks { 11 } else if real { 8 } else { 4 };
        let a: Vec<u32> = w[1..w.len() - nrets].iter().map(|x| hex(x)).collect();
        let mut rets: Vec<u32> = w[w.len() - nrets..].iter().map(|x| hex(x)).collect();
        if !real {
            rets.extend_from_slice(&FIXED);
        }
        let mut h = Rec { calls: Vec::new(), rets, lights: 0, real: real_blocks, counts: [0; 5] };
        let m = &mut pw.m;
        let got = m
            .guard(|m| match w[0] {
                "leave" => leave(m, &mut h, a[0]).map(|_| None),
                "region" => leave_region(m, &mut h).map(|_| None),
                "repos" => reposition(m, &mut h).map(|_| None),
                "relocate" => relocate(m, &mut h, a[0], a[1], a[2], a[3]).map(|_| None),
                "enter" => may_enter(m, &mut h, a[0]).map(Some),
                "pick" => pick_lock(m, &mut h, a[0], a[1] as i32, a[2]).map(Some),
                "door" => daggerfall::building::door(m, &mut h, a[0]).map(Some),
                o => panic!("{o}"),
            })
            .flatten();
        let exited = pw.m.exit_code == Some(10);
        *ops.entry(format!("{}{} {}", if real { "R " } else { "" }, w[0], p[4])).or_insert(0) += 1;
        // a box raised where no hook reaches (the pool's, 8DB21) is the
        // last call, logged as the block's stub logs it
        if let Some(msg) = pw.m.unhooked_fatal.take() {
            h.calls.push(if real_blocks { format!("X {msg:x}") } else { "X".to_string() });
        }
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        if p[4] == "garbage" || (p[4] == "fault" && !pw.m.latched()) {
            // the original ran unrelated code (a smashed return), or a
            // modelled stop: the result only
            assert_eq!((got, exited), (None, false), "{line:.300}");
            n += 1;
            continue;
        }
        if p[4] == "fault" {
            // the calls and state up to the fault are compared below
            faults += 1;
        }
        assert_eq!(calls, p[3], "calls: {line:.300}");
        let res = match got {
            Some(Some(v)) => format!("{v:x}"),
            Some(None) => "-".to_string(),
            None if exited => "exit".to_string(),
            None => "fault".to_string(),
        };
        assert_eq!(res, p[4], "{line:.300}");
        let m = &pw.m;
        let d = if real {
            format!(
                "{} {:08x} {:08x} {:08x} {:x}",
                pw.digests(),
                common::fnv(&m.mem[R_WORK as usize..R_WORK as usize + 0x4_0000]),
                common::fnv(&m.mem[0..0x100]),
                common::fnv(&m.mem[R_TERRAIN as usize..R_TERRAIN as usize + 0x4_0000]),
                m.r8(0x13_6911)
            )
        } else {
            format!(
                "{} {:08x} {:08x} {:08x}",
                pw.digests(),
                common::fnv(&m.mem[SCRATCH as usize..SCRATCH as usize + 0x6000]),
                common::fnv(&m.mem[0..0x100]),
                common::fnv(&m.mem[TERRAIN as usize..TERRAIN as usize + 0x4_0000])
            )
        };
        assert_eq!(d, p[5], "{line:.300}");
        n += 1;
    }
    assert!(n > min, "{file}: {n}");
    eprintln!("{file}: fault lines compared: {faults}");
    eprintln!("{file}: {ops:?}");
}
