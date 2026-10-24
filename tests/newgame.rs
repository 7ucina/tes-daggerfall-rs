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
    rets: [u32; 5],
}

impl ArchiveHooks for Rec {
    fn error(&mut self, _: &mut Machine, msg: u32) {
        self.calls.push(format!("E {msg:x}"));
    }
}

impl FactionLoadHooks for Rec {
    fn error(&mut self, _: &mut Machine, text: u32) {
        self.calls.push(format!("E {text:x}"));
    }
}

impl RegionHooks for Rec {
    fn leave_area(&mut self, m: &mut Machine) {
        // 86314 runs ported
        leave_region(m, self);
    }
    fn load_region(&mut self, _: &mut Machine, region: u32) {
        self.calls.push(format!("R {region:x}"));
    }
}

impl EnterHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if addr == 0x8_6794 {
            // the dungeon load leaves the player in a dungeon
            m.w8(0x17_89FA, 3);
        }
        let (tag, ret) = match addr {
            0xC_2FF5 => ("CAM", None),
            0x6_9D36 => ("SND", None),
            0x8_6794 => ("DUN", None),
            0x4_A6B5 => ("TXT", None),
            0xC_3FCB => ("C3F", None),
            0xC_3A60 => ("C3A", None),
            0x8_6B0B => ("BLK", None),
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
            0x9_A6D0 => ("FL", None),
            0x4_F3F6 => ("INFO", None),
            0x7_28D2 => ("WP", None),
            0xC_2D81 => ("ID", Some(self.rets[0])),
            0x4_1347 => ("SEEN", Some(self.rets[1])),
            0x3_42E3 => ("Q", Some(self.rets[2])),
            0x14_B45B => ("Y", Some(self.rets[3])),
            0x9_A663 => ("FT", Some(self.rets[4])),
            a => panic!("unexpected call {a:x}"),
        };
        let mut s = tag.to_string();
        for a in args {
            s += &format!(" {a:x}");
        }
        if let Some(v) = ret {
            s += &format!(" {v:x}");
        }
        self.calls.push(s);
        ret.unwrap_or(0)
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
    let Some(mut pw) = PoolWorld::new() else { return };
    let mut n = 0;
    let mut ops = std::collections::BTreeMap::new();
    for line in common::vectors("newgame.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        pw.restore();
        pw.m.mem[0..0x100].fill(0);
        pw.m.mem[SCRATCH as usize..SCRATCH as usize + 0x18000].fill(0);
        let world = pw.m.r32(common::WORLD);
        let mut objs = vec![world];
        build(&mut pw, p[1], &mut objs);
        let w: Vec<&str> = p[2].split(' ').collect();
        let r: Vec<u32> = w[1..].iter().map(|x| hex(x)).collect();
        let mut h = Rec { calls: Vec::new(), rets: [r[0], r[1], r[2], r[3], r[4]] };
        let m = &mut pw.m;
        let got = match w[0] {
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
        };
        *ops.entry(format!("{} {}", w[0], p[4])).or_insert(0) += 1;
        if p[4] == "fault" {
            assert_eq!(got, None, "{line:.300}");
            n += 1;
            continue;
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
