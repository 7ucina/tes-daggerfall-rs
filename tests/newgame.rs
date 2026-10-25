//! init.c's new game against the original (harness/gen_newgame.py): each
//! case's world built on a pool-backed session from the steps in its line,
//! then one routine run.
use daggerfall::archive::ArchiveHooks;
use daggerfall::enter::{leave_region, EnterHooks};
use daggerfall::factiontxt::FactionLoadHooks;
use daggerfall::machine::Machine;
use daggerfall::map::RegionHooks;
use daggerfall::newgame::*;
mod common;
use common::{hex, PoolWorld};

const SCRATCH: u32 = 0x3C_0000;
const FILEBUF: u32 = 0x3D_0000;
const MAPLOGIC_C: u32 = 0x17_6C94;

struct Rec {
    calls: Vec<String>,
    /// C2D81, 41347, 342E3, 14B45B, 9A663; then 86B0B's and 86794's
    /// 9A6D0, 4083A, C7FD9 and 25BDD's base (gen_newgame.FIXED, or the
    /// line's).
    rets: Vec<u32>,
    /// 25BDD's calls so far (the base plus 7 per call, 1 per 100h).
    lights: u32,
    /// gen_newgame's aim 1 (a 'region R' session): the 1DF7F stub re-reads
    /// the region's tables (1DD39, map::load_region) after logging
    reload: bool,
}

/// The answers the synthetic cases give 86B0B's and 86794's callees
/// (gen_newgame.FIXED): 9A6D0, 4083A, C7FD9, 25BDD's base.
const FIXED: [u32; 4] = [1, 1, 0x1234, 0];

impl ArchiveHooks for Rec {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        common::log(m, &mut self.calls, format!("E {msg:x}"));
    }
}

impl FactionLoadHooks for Rec {
    fn error(&mut self, m: &mut Machine, text: u32) {
        common::log(m, &mut self.calls, format!("E {text:x}"));
    }
}

impl RegionHooks for Rec {
    fn leave_area(&mut self, m: &mut Machine) {
        // 86314 runs ported
        leave_region(m, self);
    }
    fn load_region(&mut self, m: &mut Machine, region: u32) {
        common::log(m, &mut self.calls, format!("R {region:x}"));
        if self.reload {
            let _ = daggerfall::map::load_region(m, self, region);
        }
    }
}

impl daggerfall::map::MapHooks for Rec {
    // regionworld's set-up stub (no effect, not in the case's log)
    fn save_bits(&mut self, _: &mut Machine, _: u32) {}
    fn location_id(&mut self, m: &mut Machine, x: u32, z: u32) -> u32 {
        self.call(m, 0xC_2D81, &[x, z])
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
            0x1_EC32 => ("BLK", None),
            0x3_5D6D => ("DB", None),
            0x2_87BD => ("MAP", None),
            0x4_10D7 => ("DR", None),
            0xC_E6E2 => ("PO", None),
            0xC_D33A => ("PAL", None),
            0x13_5E39 => ("TW", None),
            0x7_6CF7 => ("CF7", None),
            0x6_0430 => ("MAG", None),
            0x6_077F => ("ART", None),
            0x5_F75B => ("BOOK", None),
            0x7_CBA1 => ("MSG", None),
            0x3_F09F => ("BOX", None),
            0x6_9938 => ("S", None),
            0x7_0370 => ("REP", None),
            0x4_0C87 => ("G", None),
            0x1_38E4 => ("J", None),
            0x4_F3F6 => ("INFO", None),
            0x7_28D2 => ("WP", None),
            0xC_2D81 => ("ID", Some(self.rets[0])),
            0x4_1347 => ("SEEN", Some(self.rets[1])),
            0x3_42E3 => ("Q", Some(self.rets[2])),
            0x14_B45B => ("Y", Some(self.rets[3])),
            0x9_A663 => ("FT", Some(self.rets[4])),
            0x9_A6D0 => ("FL", Some(self.rets[5])),
            0x4_083A => ("FS", Some(self.rets[6])),
            0xC_7FD9 => ("DI", Some(self.rets[7])),
            0x2_5BDD => {
                let v = self.rets[8].wrapping_add(7 * self.lights + (self.lights >> 8)) & 0xFF;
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
        // no calls after the original's faulting instruction
        common::log(m, &mut self.calls, s);
        ret.unwrap_or(0)
    }
    // gen_newgame stubs the block builders: by address
    fn town_blocks(&mut self, m: &mut Machine) -> Option<()> {
        self.call(m, 0x1_EC32, &[]);
        Some(())
    }
    fn dungeon_block(&mut self, m: &mut Machine, rec: u32) -> Option<()> {
        self.call(m, 0x3_5D6D, &[rec]);
        Some(())
    }
}

/// POLITIC and CLIMATE with one run a row (gen_newgame.tables).
fn tables(m: &mut Machine, region: u32, climate: u32) {
    for (base, v) in [(SCRATCH, region), (SCRATCH + 0x1000, climate)] {
        for i in 0..500 {
            m.w32(base + 4 * i, 2000);
        }
        m.w8(base + 2000, 0xFF);
        m.w8(base + 2001, 0x7F);
        m.w8(base + 2002, v as u8);
    }
    m.w32(0x19_6B00, SCRATCH);
    m.w32(0x19_6B04, SCRATCH + 0x1000);
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn build(pw: &mut PoolWorld, steps: &str, objs: &mut Vec<u32>) {
    for s in steps.split(' ').filter(|s| !s.is_empty()) {
        let f: Vec<&str> = s.split(':').collect();
        if f[0] == "s" {
            let b: Vec<u8> = (0..f[2].len()).step_by(2).map(|i| u8::from_str_radix(&f[2][i..i + 2], 16).unwrap()).collect();
            put(&mut pw.m, hex(f[1]), &b);
            continue;
        }
        let a: Vec<u32> = f[1..].iter().map(|x| hex(x)).collect();
        match f[0] {
            "N" => {
                let world = pw.m.r32(common::WORLD);
                player_tree(&mut pw.m, world).unwrap();
                objs.push(pw.m.r32(0x19_5AA4));
                objs.push(pw.m.r32(0x19_5AA0));
            }
            "c" => {
                let o = pw.child(objs[a[0] as usize], a[1]);
                pw.m.w8(o, a[2] as u8);
                pw.m.w32(o + 0x1F, a[3]);
                objs.push(o);
            }
            "l" => {
                let (x, y) = (objs[a[0] as usize], objs[a[1] as usize]);
                pw.m.w32(x + 0x33, y);
            }
            "w" => pw.m.w32(a[0], a[1]),
            "h" => pw.m.w16(a[0], a[1] as u16),
            "b" => pw.m.w8(a[0], a[1] as u8),
            "o" => {
                let v = objs[a[1] as usize] + a[2];
                pw.m.w32(a[0], v);
            }
            "f" => put(&mut pw.m, a[0], &common::fill(a[1] as u64, a[2] as usize)),
            "T" => tables(&mut pw.m, a[0], a[1]),
            "a" => {
                let p = daggerfall::heap::alloc(&mut pw.m, a[1], MAPLOGIC_C, 1);
                pw.m.w32(a[0], p);
            }
            "F" => {
                put(&mut pw.m, FILEBUF, &common::fill(a[1] as u64, a[2] as usize));
                daggerfall::disk::write_file(&mut pw.m, a[0], FILEBUF, a[2]);
            }
            o => panic!("step {o}"),
        }
    }
}

#[test]
fn matches_original() {
    let Some(mut synthetic) = PoolWorld::new() else { return };
    // gen_newgame's aim 1: real regions ('region R' lines)
    let mut region: Option<common::RegionWorld> = None;
    let mut n = 0;
    let mut ops = std::collections::BTreeMap::new();
    for line in common::vectors("newgame.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        if let Some(r) = p[0].strip_prefix("region ") {
            region = common::RegionWorld::with_tables(hex(r));
            continue;
        }
        let reload = region.is_some();
        let pw: &mut PoolWorld = match region.as_mut() {
            Some(rw) => &mut rw.pw,
            None => &mut synthetic,
        };
        pw.restore();
        pw.m.mem[0..0x100].fill(0);
        pw.m.mem[SCRATCH as usize..SCRATCH as usize + 0x18000].fill(0);
        let world = pw.m.r32(common::WORLD);
        let mut objs = vec![world];
        build(pw, p[1], &mut objs);
        let w: Vec<&str> = p[2].split(' ').collect();
        let r: Vec<u32> = w[1..].iter().map(|x| hex(x)).collect();
        let mut h = Rec { calls: Vec::new(), rets: [&r[..], &FIXED].concat(), lights: 0, reload };
        let m = &mut pw.m;
        // one guard around the call (common::run): a nested fault stops it
        let got = common::run(m, |m| match w[0] {
            "tree" => player_tree(m, world),
            "world" => new_world(m),
            "speed" => {
                run_speed(m);
                Some(())
            }
            "finish" => finish_character(m, &mut h),
            "start" => start_position(m, &mut h),
            "reset" => reset_world(m, &mut h),
            o => panic!("{o}"),
        });
        *ops.entry(format!("{} {}", w[0], p[4])).or_insert(0) += 1;
        if p[4] == "fault" {
            // compared like an ok line up to the faulting access (HARNESS.md)
            assert_eq!((got, pw.m.exit_code), (None, None), "{line:.300}");
            assert!(pw.m.latched(), "a None that isn't a latched fault: {line:.300}");
        }
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, p[3], "calls: {line:.300}");
        let res = match got {
            Some(()) => "-",
            None if pw.m.exit_code == Some(10) => "exit",
            None => "fault",
        };
        assert_eq!(res, p[4], "{line:.300}");
        let m = &pw.m;
        let d = format!(
            "{} {:08x} {:08x} {:08x} {:x} {:08x}",
            pw.digests(),
            common::fnv(&m.mem[SCRATCH as usize..SCRATCH as usize + 0x6000]),
            common::fnv(&m.mem[0..0x100]),
            common::fnv(&m.mem[0xC_23C4..0xC_23D0]),
            m.r32(0x12_DE00),
            common::fnv(&m.mem[0x3C_8000..0x3C_8000 + 50000])
        );
        assert_eq!(d, p[5], "{line:.300}");
        n += 1;
    }
    assert!(n >= 1200, "{n}");
    eprintln!("{ops:?}");
}
