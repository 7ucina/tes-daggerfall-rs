//! Arriving in an area against the original (harness/gen_arrive.py): a
//! town entered (86B0B) and a dungeon loaded (86794) on a pool-backed
//! session with a real region loaded, restored before each case.
use daggerfall::archive::{self, ArchiveHooks};
use daggerfall::arrive::{enter_town, load_dungeon};
use daggerfall::enter::EnterHooks;
use daggerfall::machine::Machine;
use daggerfall::map::{MapHooks, RegionHooks};
mod common;
use common::{fnv, hex};

const NAME: u32 = 0x3F_0000;
const FILES_AREA: u32 = 0x36_0000;
const DIRS_AREA: u32 = 0x36_8000;
const SCRATCH: u32 = 0x60_0000;
const WORK: u32 = 0x60_0000;
const NAMEBUF: u32 = 0x61_0000;

#[derive(Default)]
struct Rec {
    calls: Vec<String>,
    rets: Vec<u32>,
    /// 25BDD's calls so far (its answer is the base plus 7 per call and 1
    /// per 100h calls).
    lights: u32,
}

impl ArchiveHooks for Rec {
    fn error(&mut self, _: &mut Machine, _: u32) {
        self.calls.push("X".to_string());
    }
}

impl MapHooks for Rec {
    fn save_bits(&mut self, _: &mut Machine, region: u32) {
        self.calls.push(format!("S {region:x}"));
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
    fn call(&mut self, _: &mut Machine, addr: u32, args: &[u32]) -> u32 {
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
            0x14_B45B => ("Y", Some(self.rets[0])),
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
        self.calls.push(s);
        ret.unwrap_or(0)
    }
}

fn put(m: &mut Machine, at: u32, s: &str) {
    for (i, b) in s.bytes().chain([0]).enumerate() {
        m.w8(at + i as u32, b);
    }
}

/// gen_arrive.session: the booted session with `region` loaded.
struct Session {
    m: Machine,
    image: Vec<u8>,
    stack: Vec<u8>,
    top: u32,
    arena: Vec<u8>,
    dos: daggerfall::dos::Dos,
}

impl Session {
    fn new(region: u32) -> Option<Session> {
        let img = common::image()?;
        let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
        put(&mut m, 0x19_17E4, "c:\\dagger\\arena2\\");
        put(&mut m, 0x19_1834, "d:\\dagger\\arena2\\");
        m.w32(0x1A_49FC, DIRS_AREA);
        m.w32(0x1A_49F8, DIRS_AREA);
        m.w32(0x1A_49F4, FILES_AREA);
        m.w32(0x1A_4A00, FILES_AREA);
        m.w32(0x1A_4A08, 0);
        for name in ["MAPS.BSA", "BLOCKS.BSA", "HAZE.000"] {
            put(&mut m, NAME, name);
            daggerfall::disk::add_file(&mut m, NAME);
        }
        put(&mut m, NAME, "dummy");
        daggerfall::disk::add_dir(&mut m, NAME);
        put(&mut m, 0x1A_5B88, "MAPSAVE.SAV");
        m.w32(0x19_5C44, WORK);
        m.w32(0x14_7954, NAMEBUF);
        put(&mut m, NAME, "MAPS.BSA");
        let bsa = archive::open(&mut m, NAME, 0, false).unwrap();
        m.w32(0x19_6AAC, bsa);
        daggerfall::object::init(&mut m).unwrap();
        m.w8(0x19_6268, region as u8);
        daggerfall::map::load_region(&mut m, &mut Rec::default(), region).unwrap();
        daggerfall::area::dungeon(&mut m, &mut Rec::default(), 0x3A_0000, 0).unwrap();
        let top = m.dpmi_top;
        Some(Session {
            image: m.mem[0x1_0000..0x1B_6000].to_vec(),
            stack: m.mem[0x3E_0000..0x40_0000].to_vec(),
            arena: m.mem[0x100_0000..top as usize].to_vec(),
            dos: m.dos.clone(),
            top,
            m,
        })
    }

    fn restore(&mut self) {
        let m = &mut self.m;
        if m.dpmi_top > self.top {
            m.mem[self.top as usize..m.dpmi_top as usize].fill(0);
        }
        m.dpmi_top = self.top;
        m.mem[0x1_0000..0x1B_6000].copy_from_slice(&self.image);
        m.mem[0x3E_0000..0x40_0000].copy_from_slice(&self.stack);
        m.mem[0x100_0000..self.top as usize].copy_from_slice(&self.arena);
        m.dos = self.dos.clone();
        m.exit_code = None;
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
    let mut session: Option<Session> = None;
    let mut n = 0;
    let mut kinds = std::collections::HashMap::new();
    for line in common::vectors("arrive.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        if let Some(r) = p[0].strip_prefix("region ") {
            session = Session::new(hex(r));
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
        let mut h = Rec { calls: Vec::new(), rets: w[2..].iter().map(|x| hex(x)).collect(), lights: 0 };
        let got = s
            .m
            .guard(|m| match w[0] {
                "town" => enter_town(m, &mut h, arg),
                "dungeon" => load_dungeon(m, &mut h, arg),
                o => panic!("{o}"),
            })
            .flatten();
        let exited = s.m.exit_code == Some(10);
        let res = match got {
            Some(()) => "-",
            None if exited => "exit",
            None => "fault",
        };
        *kinds.entry(format!("{} {}", w[0], p[4])).or_insert(0) += 1;
        if p[4] == "fault" {
            assert_eq!(res, "fault", "{line:.300}");
            n += 1;
            continue;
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
    assert!(n > 500, "{n}");
    eprintln!("{kinds:?}");
}
