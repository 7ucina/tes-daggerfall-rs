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
const MAPLOGIC_C: u32 = 0x17_6C94;
/// XnGine's two terrain maps (gen_enter.TERRAIN).
const TERRAIN: u32 = 0x60_0000;

struct Rec {
    calls: Vec<String>,
    rets: [u32; 4],
}

impl ArchiveHooks for Rec {
    fn error(&mut self, _: &mut Machine, msg: u32) {
        self.calls.push(format!("E {msg:x}"));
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
    fn call(&mut self, _: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let (tag, ret) = match addr {
            0xC_2FF5 => ("CAM", None),
            0x6_9D36 => ("SND", None),
            0x8_6794 => ("DUN", None),
            0x4_A6B5 => ("TXT", None),
            0xC_3FCB => ("C3F", None),
            0xC_3A60 => ("C3A", None),
            0x7_6CF7 => ("CF7", None),
            0x6_0430 => ("MAG", None),
            0x6_077F => ("ART", None),
            0x5_F75B => ("BOOK", None),
            0x8_6B0B => ("BLK", None),
            0x7_CBA1 => ("MSG", None),
            0x3_F09F => ("BOX", None),
            0x6_9938 => ("S", None),
            0x7_0370 => ("REP", None),
            0x4_0C87 => ("G", None),
            0x1_38E4 => ("J", None),
            0x9_A6D0 => ("FL", None),
            0xC_2D81 => ("ID", Some(self.rets[0])),
            0x4_1347 => ("SEEN", Some(self.rets[1])),
            0x3_42E3 => ("Q", Some(self.rets[2])),
            0x14_B45B => ("Y", Some(self.rets[3])),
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

/// POLITIC and CLIMATE with one run a row (gen_enter.tables).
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

fn build(pw: &mut PoolWorld, steps: &str, objs: &mut Vec<u32>) {
    for s in steps.split(' ') {
        let f: Vec<&str> = s.split(':').collect();
        let a: Vec<u32> = f[1..].iter().map(|x| hex(x)).collect();
        match f[0] {
            "p" => {
                let p = pw.player_sized(a[0]);
                objs.push(p);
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
            "v" => pw.m.mem[a[0] as usize..(a[0] + a[1]) as usize].fill(a[2] as u8),
            "f" => {
                let b = common::fill(a[1] as u64, a[2] as usize);
                pw.m.mem[a[0] as usize..a[0] as usize + b.len()].copy_from_slice(&b);
            }
            "T" => tables(&mut pw.m, a[0], a[1]),
            "a" => {
                let p = daggerfall::heap::alloc(&mut pw.m, a[1], MAPLOGIC_C, 1);
                pw.m.w32(a[0], p);
            }
            o => panic!("step {o}"),
        }
    }
}

#[test]
fn matches_original() {
    let Some(mut pw) = PoolWorld::new() else { return };
    let mut n = 0;
    let mut ops = std::collections::HashMap::new();
    for line in common::vectors("enter.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        pw.restore();
        pw.m.mem[0..0x100].fill(0);
        pw.m.mem[TERRAIN as usize..TERRAIN as usize + 0x4_0000].fill(0);
        let world = pw.m.r32(0x19_5AC4);
        let mut objs = vec![world];
        build(&mut pw, p[1], &mut objs);
        // the op, its arguments and the hooks' answers
        let w: Vec<&str> = p[2].split(' ').filter(|s| !s.is_empty()).collect();
        let a: Vec<u32> = w[1..w.len() - 4].iter().map(|x| hex(x)).collect();
        let rets: Vec<u32> = w[w.len() - 4..].iter().map(|x| hex(x)).collect();
        let mut h = Rec { calls: Vec::new(), rets: [rets[0], rets[1], rets[2], rets[3]] };
        let m = &mut pw.m;
        let got = m
            .guard(|m| match w[0] {
                "leave" => leave(m, &mut h, a[0]).map(|_| None),
                "region" => leave_region(m, &mut h).map(|_| None),
                "repos" => reposition(m, &mut h).map(|_| None),
                "relocate" => relocate(m, &mut h, a[0], a[1], a[2], a[3]).map(|_| None),
                "enter" => may_enter(m, &mut h, a[0]).map(Some),
                "pick" => pick_lock(m, &mut h, a[0], a[1] as i32, a[2]).map(Some),
                o => panic!("{o}"),
            })
            .flatten();
        let exited = pw.m.exit_code == Some(10);
        if exited {
            h.calls.push("X".to_string());
        }
        *ops.entry(format!("{} {}", w[0], p[4])).or_insert(0) += 1;
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        if p[4] == "fault" {
            assert_eq!(got, None, "{line:.300}");
            n += 1;
            continue;
        }
        assert_eq!(calls, p[3], "calls: {line:.300}");
        let res = match got {
            Some(Some(v)) => format!("{v:x}"),
            Some(None) => "-".to_string(),
            None if exited => "exit".to_string(),
            None => "fault".to_string(),
        };
        assert_eq!(res, p[4], "{line:.300}");
        let d = format!(
            "{} {:08x} {:08x} {:08x}",
            pw.digests(),
            common::fnv(&pw.m.mem[SCRATCH as usize..SCRATCH as usize + 0x6000]),
            common::fnv(&pw.m.mem[0..0x100]),
            common::fnv(&pw.m.mem[TERRAIN as usize..TERRAIN as usize + 0x4_0000])
        );
        assert_eq!(d, p[5], "{line:.300}");
        n += 1;
    }
    assert!(n > 1000, "{n}");
    eprintln!("{ops:?}");
}
