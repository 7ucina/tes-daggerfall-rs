//! A dungeon's blocks against the original (harness/gen_dungeonblock.py):
//! 35D6D on real dungeon blocks of a loaded region (regionworld's
//! session, restored before each case).
use daggerfall::archive::{self, ArchiveHooks};
use daggerfall::dungeonblock::{self, DungeonHooks};
use daggerfall::machine::Machine;
mod common;
use common::{fnv, hex, RegionWorld};

const NAME: u32 = 0x3F_0000;
const BLOCK: u32 = 0x63_0000;
const PICS: u32 = 0x62_0000;
const SUB: u32 = 0x62_1000;
const WORK: (usize, usize) = (0x60_0000, 0x1_0000);
const CACHE: (usize, usize) = (0x13_3F6C, 0x400);
const CACHE_WORDS: (usize, usize) = (0x13_4BFA, 8);
const CURRENT: u32 = daggerfall::area::CURRENT;

#[derive(Default)]
struct Rec {
    calls: Vec<String>,
    /// How many 135D00 calls answer 0 before the pictures do.
    nils: u32,
    n: u32,
}

impl ArchiveHooks for Rec {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        common::log(m, &mut self.calls, format!("X {msg:x}"));
    }
}

impl DungeonHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let (tag, ret) = match addr {
            0x13_5D00 => {
                let i = self.n;
                self.n += 1;
                let v = if i < self.nils { 0 } else { PICS + 0x20 * ((args[0].wrapping_mul(31).wrapping_add(args[1])) & 15) };
                ("PIC", Some(v))
            }
            0x13_5E39 => ("TW", None),
            0xC_7F07 => ("OR", None),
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
}

fn put(m: &mut Machine, at: u32, s: &str) {
    for (i, b) in s.bytes().chain([0]).enumerate() {
        m.w8(at + i as u32, b);
    }
}

/// gen_dungeonblock.read_dungeon: 1E0C6, 86794's copies of the dungeon's
/// object and block over the world and [195BDC], BLOCKS.BSA opened.
fn read_dungeon(m: &mut Machine, dn: u32) {
    daggerfall::area::dungeon(m, &mut Rec::default(), CURRENT, dn).unwrap();
    let (o, b) = (m.r32(CURRENT + 0xC), m.r32(CURRENT + 0x10));
    let world = m.r32(0x19_5AC4) as usize;
    m.mem.copy_within(o as usize..o as usize + 0x37, world);
    m.w32(0x19_5BDC, BLOCK);
    m.mem.copy_within(b as usize..b as usize + 0x30, BLOCK as usize);
    put(m, NAME, "BLOCKS.BSA");
    let bsa = archive::open(m, NAME, 0, false).unwrap();
    m.w32(dungeonblock::BSA, bsa);
}

fn build(m: &mut Machine, steps: &str) {
    if steps == "-" {
        return;
    }
    for s in steps.split(' ') {
        let f: Vec<&str> = s.split(':').collect();
        let a: Vec<u32> = f[1..].iter().map(|x| hex(x)).collect();
        match f[0] {
            "w" => m.w32(a[0], a[1]),
            "h" => m.w16(a[0], a[1] as u16),
            "b" => m.w8(a[0], a[1] as u8),
            "f" => {
                let b = common::fill(a[1] as u64, a[2] as usize);
                m.mem[a[0] as usize..a[0] as usize + b.len()].copy_from_slice(&b);
            }
            "P" => {
                for i in 0..16 {
                    m.w32(PICS + 0x20 * i + 0xC, SUB + 0x40 * i);
                }
                let b = common::fill(a[0] as u64, 0x400);
                m.mem[SUB as usize..SUB as usize + 0x400].copy_from_slice(&b);
            }
            o => panic!("step {o}"),
        }
    }
}

#[test]
fn matches_original() {
    let mut session: Option<RegionWorld> = None;
    let mut n = 0;
    let mut kinds = std::collections::HashMap::new();
    for line in common::vectors("dungeonblock.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        if let Some(r) = p[0].strip_prefix("region ") {
            session = RegionWorld::new(hex(r));
            if session.is_none() {
                return;
            }
            continue;
        }
        let s = session.as_mut().unwrap();
        s.restore();
        s.m.mem[0..0x100].fill(0);
        s.m.mem[WORK.0..WORK.0 + WORK.1].fill(0);
        let w: Vec<&str> = p[1].split(' ').filter(|x| !x.is_empty()).collect();
        let args: Vec<u32> = w[1..].iter().map(|x| hex(x)).collect();
        read_dungeon(&mut s.m, args[0]);
        let mut h = Rec { nils: hex(p[3]), ..Default::default() };
        build(&mut s.m, p[2]);
        let got = common::run(&mut s.m, |m| match w[0] {
                "block" => dungeonblock::block(m, &mut h, 0x19_676C + 4 * args[1]),
                "list" => {
                    let world = m.r32(0x19_5AC4);
                    let parent = daggerfall::object::create_child(m, world, 0, 0)?;
                    let list = WORK.0 as u32 + args[1];
                    dungeonblock::records(m, &mut h, parent, list, args[2])?;
                    dungeonblock::actions(m, list)
                }
                "blocks" => {
                    for i in args[1]..args[1] + args[2] {
                        dungeonblock::block(m, &mut h, 0x19_676C + 4 * i)?;
                    }
                    Some(())
                }
                o => panic!("{o}"),
            });
        let exited = s.m.exit_code == Some(10);
        let res = match got {
            Some(()) => "-",
            None if exited => "exit",
            // the port gave up on an endless action chain (a link met twice)
            None if s.m.bounded() => "bound",
            None => "fault",
        };
        *kinds.entry(format!("{} {}", w[0], p[5])).or_insert(0) += 1;
        if p[5] == "hang" {
            // out of budget anywhere: result only
            assert!(res == "fault" || res == "bound", "{line:.300}");
            n += 1;
            continue;
        }
        if p[5] == "fault" {
            // compared like an ok line up to the faulting access
            assert!(s.m.latched(), "a None that isn't a latched fault: {line:.300}");
        }
        let log = h.calls.join(" ; ");
        assert_eq!(format!("{:x} {:08x}", h.calls.len(), fnv(log.as_bytes())), p[4], "calls: {log:.2000}\n{line:.300}");
        assert_eq!(res, p[5], "{line:.300}");
        let m = &s.m;
        let mut cache = m.mem[CACHE.0..CACHE.0 + CACHE.1].to_vec();
        cache.extend_from_slice(&m.mem[CACHE_WORDS.0..CACHE_WORDS.0 + CACHE_WORDS.1]);
        let d = format!(
            "{} {:08x} {:08x} {:08x}",
            s.digests(),
            fnv(&m.mem[WORK.0..WORK.0 + WORK.1]),
            fnv(&cache),
            fnv(&m.mem[0..0x100]),
        );
        assert_eq!(d, p[6], "{line:.300}");
        n += 1;
    }
    assert!(n > 100, "{n}");
    eprintln!("{kinds:?}");
}
