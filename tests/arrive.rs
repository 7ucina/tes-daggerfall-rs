//! Arriving in an area against the original (harness/gen_arrive.py): a
//! town entered (86B0B) and a dungeon loaded (86794) on a pool-backed
//! session with a real region loaded, restored before each case. In
//! arrive.txt the block builders are stubbed (by address); in
//! arriveblocks.txt (harness/gen_arriveblocks.py) the port builds them
//! (townblock.rs, dungeonblock.rs) with their XnGine callees answered.
use daggerfall::archive::ArchiveHooks;
use daggerfall::arrive::{enter_town, load_dungeon};
use daggerfall::enter::EnterHooks;
use daggerfall::machine::Machine;
use daggerfall::map::{MapHooks, RegionHooks};
mod common;
use common::{fnv, hex};

const SCRATCH: u32 = 0x60_0000;

#[derive(Default)]
struct Rec {
    calls: Vec<String>,
    rets: Vec<u32>,
    /// 25BDD's calls so far (its answer is the base plus 7 per call and 1
    /// per 100h calls).
    lights: u32,
    /// The blocks built by the port (arriveblocks.txt), and the calls so
    /// far to 14B45B, CE808, 85163, 135DE4 and 135D00.
    real: bool,
    counts: [u32; 5],
}

const PICREC: u32 = 0x79_F100;
const PICD: u32 = 0x7A_0000;

impl Rec {
    fn count(&mut self, i: usize) -> u32 {
        self.counts[i] += 1;
        self.counts[i] - 1
    }

    /// 135DE4 / 135D00: 0 for the case's first `nils` calls.
    fn picture(&mut self, i: usize, rec: u32) -> u32 {
        if self.count(i) < self.rets[8] { 0 } else { rec }
    }
}

impl ArchiveHooks for Rec {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        common::log(m, &mut self.calls, if self.real { format!("X {msg:x}") } else { "X".to_string() });
    }
}

impl MapHooks for Rec {
    fn save_bits(&mut self, m: &mut Machine, region: u32) {
        common::log(m, &mut self.calls, format!("S {region:x}"));
    }
    fn location_id(&mut self, _: &mut Machine, _: u32, _: u32) -> u32 {
        0
    }
}

impl RegionHooks for Rec {
    fn leave_area(&mut self, _: &mut Machine) {
        panic!("leave_area");
    }
    fn load_region(&mut self, _: &mut Machine, _: u32) {
        panic!("load_region");
    }
}

impl EnterHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let (tag, ret) = match addr {
            0x6_9D36 => ("SND", None),
            0xC_2FF5 => ("CAM", None),
            0x1_EC32 => ("BLK", None),
            0x3_5D6D => ("DB", None),
            0x7_6CF7 => ("CF7", None),
            0x4_A6B5 => ("TXT", None),
            0x7_CBA1 => ("MSG", None),
            0x2_87BD => ("MAP", None),
            0x4_10D7 => ("DR", None),
            0xC_E6E2 => ("PO", None),
            0xC_D33A => ("PAL", None),
            0x13_5E39 => ("TW", None),
            0x6_0430 => ("MAG", None),
            0x6_077F => ("ART", None),
            0x5_F75B => ("BOOK", None),
            0x14_B45B if self.real => {
                let i = self.count(0);
                ("Y", Some(self.rets[0].wrapping_add(0x13 * i)))
            }
            0x14_B45B => ("Y", Some(self.rets[0])),
            0xC_E808 if self.real => {
                let i = self.count(1);
                ("SZ", Some(self.rets[6].wrapping_add(0x101 * i)))
            }
            0x8_5163 if self.real => {
                let i = self.count(2);
                ("MDL", Some(self.rets[7] ^ i))
            }
            0x13_5DE4 if self.real => ("PIC", Some(self.picture(3, PICREC))),
            0x13_5D00 if self.real => ("PD", Some(self.picture(4, PICD))),
            0xC_7F07 if self.real => ("OR", None),
            0x9_A6D0 => ("FL", Some(self.rets[1])),
            0x4_083A => ("FS", Some(self.rets[2])),
            0xC_7FD9 => ("DI", Some(self.rets[3])),
            0x2_5BDD => {
                let v = self.rets[4].wrapping_add(7 * self.lights + (self.lights >> 8)) & 0xFF;
                self.lights += 1;
                ("LT", Some(v))
            }
            0xC_2D81 => ("C", Some(self.rets[5])),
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
    // arrive.txt: gen_arrive stubs the block builders (by address)
    fn town_blocks(&mut self, m: &mut Machine) -> Option<()> {
        self.call(m, 0x1_EC32, &[]);
        Some(())
    }
    fn dungeon_block(&mut self, m: &mut Machine, rec: u32) -> Option<()> {
        self.call(m, 0x3_5D6D, &[rec]);
        Some(())
    }
}

/// arriveblocks.txt: Rec's answers with EnterHooks' own block builders
/// (the defaults: the port's 1EC32 and 35D6D).
struct Real(Rec);

impl ArchiveHooks for Real {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.0.error(m, msg);
    }
}

impl MapHooks for Real {
    fn save_bits(&mut self, m: &mut Machine, region: u32) {
        self.0.save_bits(m, region);
    }
    fn location_id(&mut self, m: &mut Machine, x: u32, z: u32) -> u32 {
        self.0.location_id(m, x, z)
    }
}

impl RegionHooks for Real {
    fn leave_area(&mut self, m: &mut Machine) {
        self.0.leave_area(m);
    }
    fn load_region(&mut self, m: &mut Machine, region: u32) {
        self.0.load_region(m, region);
    }
}

impl EnterHooks for Real {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.call(m, addr, args)
    }
}

fn build(m: &mut Machine, steps: &str) {
    let mut objs = vec![m.r32(0x19_5AC4)];
    for s in steps.split(' ') {
        let f: Vec<&str> = s.split(':').collect();
        if f[0] == "F" {
            common::faction_tree(m, f.get(1).copied().unwrap_or(""));
            continue;
        }
        let a: Vec<u32> = f[1..].iter().map(|x| hex(x)).collect();
        match f[0] {
            "p" => {
                let world = objs[0];
                let p = daggerfall::object::create_child(m, world, 0, a[0]).unwrap();
                for j in 0..4 {
                    let c = daggerfall::object::create_child(m, world, 0, 0x10).unwrap();
                    m.w32(0x19_59D8 + 4 * j, c);
                }
                m.w32(0x19_5AA0, p);
                m.w32(0x19_5BE0, p + 0x47);
                objs.push(p);
            }
            "c" => {
                let o = daggerfall::object::create_child(m, objs[a[0] as usize], 0, a[1]).unwrap();
                m.w8(o, a[2] as u8);
                m.w32(o + 0x1F, a[3]);
                objs.push(o);
            }
            "w" => m.w32(a[0], a[1]),
            "h" => m.w16(a[0], a[1] as u16),
            "b" => m.w8(a[0], a[1] as u8),
            "x" => m.w32(objs[a[0] as usize] + a[1], a[2]),
            "y" => m.w16(objs[a[0] as usize] + a[1], a[2] as u16),
            "z" => m.w8(objs[a[0] as usize] + a[1], a[2] as u8),
            "q" => {
                let at = (objs[a[0] as usize] + a[1]) as usize;
                let b = common::fill(a[2] as u64, a[3] as usize);
                m.mem[at..at + b.len()].copy_from_slice(&b);
            }
            "o" => {
                let v = objs[a[1] as usize] + a[2];
                m.w32(a[0], v);
            }
            "f" => {
                let b = common::fill(a[1] as u64, a[2] as usize);
                m.mem[a[0] as usize..a[0] as usize + b.len()].copy_from_slice(&b);
            }
            o => panic!("step {o}"),
        }
    }
}

#[test]
fn matches_original() {
    run("arrive.txt", false, 500);
}

#[test]
fn with_real_blocks() {
    run("arriveblocks.txt", true, 100);
}

fn run(file: &str, real: bool, least: u32) {
    let mut session: Option<common::RegionWorld> = None;
    let mut n = 0;
    let mut faults = 0;
    let mut kinds = std::collections::HashMap::new();
    for line in common::vectors(file).lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        if let Some(r) = p[0].strip_prefix("region ") {
            session = common::RegionWorld::new(hex(r));
            if session.is_none() {
                return;
            }
            continue;
        }
        let s = session.as_mut().unwrap();
        s.restore();
        s.m.mem[0..0x100].fill(0);
        s.m.mem[SCRATCH as usize..SCRATCH as usize + 0x4_0000].fill(0);
        build(&mut s.m, p[1]);
        let w: Vec<&str> = p[2].split(' ').filter(|x| !x.is_empty()).collect();
        let arg = hex(w[1]);
        let mut h =
            Rec { calls: Vec::new(), rets: w[2..].iter().map(|x| hex(x)).collect(), lights: 0, real, counts: [0; 5] };
        let got = if real {
            let mut r = Real(h);
            let got = s
                .m
                .guard(|m| match w[0] {
                    "town" => enter_town(m, &mut r, arg),
                    "dungeon" => load_dungeon(m, &mut r, arg),
                    o => panic!("{o}"),
                })
                .flatten();
            h = r.0;
            got
        } else {
            s.m.guard(|m| match w[0] {
                "town" => enter_town(m, &mut h, arg),
                "dungeon" => load_dungeon(m, &mut h, arg),
                o => panic!("{o}"),
            })
            .flatten()
        };
        let exited = s.m.exit_code == Some(10);
        let res = match got {
            Some(()) => "-",
            None if exited => "exit",
            None => "fault",
        };
        *kinds.entry(format!("{} {}", w[0], p[4])).or_insert(0) += 1;
        if p[4] == "hang" || p[4] == "garbage" || (p[4] == "fault" && !s.m.latched()) {
            // a hang, unrelated code run, or a modelled stop: the result only
            assert_eq!(res, "fault", "{line:.300}");
            n += 1;
            continue;
        }
        if p[4] == "fault" {
            // the calls and state up to the fault are compared below
            faults += 1;
        }
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, p[3], "calls: {line:.300}");
        assert_eq!(res, p[4], "{line:.300}");
        let m = &s.m;
        let d = format!(
            "{:08x} {:08x} {:x} {:08x} {:08x} {:x}",
            fnv(&m.mem[0x17_0000..0x1B_4000]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
            m.dpmi_top,
            fnv(&m.mem[SCRATCH as usize..SCRATCH as usize + 0x4_0000]),
            fnv(&m.mem[0..0x100]),
            m.r8(0x13_6911)
        );
        assert_eq!(d, p[5], "{line:.300}");
        n += 1;
    }
    assert!(n > least, "{n}");
    eprintln!("fault lines compared: {faults}");
    eprintln!("{kinds:?}");
}
