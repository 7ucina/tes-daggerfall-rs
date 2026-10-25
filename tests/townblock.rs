//! A town's blocks against the original (harness/gen_townblock.py): 1EC32
//! on a real town of a loaded region, and 84F8F, 845F1, 843E0, 88551 and
//! 1E928 directly, on a pool-backed session restored before each case.
use daggerfall::archive::{self, ArchiveHooks};
use daggerfall::machine::Machine;
use daggerfall::map::{MapHooks, RegionHooks};
use daggerfall::townblock::{self, TownHooks};
mod common;
use common::{fnv, hex};

const NAME: u32 = 0x3F_0000;
const FILES_AREA: u32 = 0x36_0000;
const DIRS_AREA: u32 = 0x36_8000;
const WORK: u32 = 0x60_0000;
const NAMEBUF: u32 = 0x61_0000;
const BLOCK: u32 = 0x63_0000;
const SCRATCH: (usize, usize) = (0x70_0000, 0xA_0000);
const PICREC: u32 = 0x79_F100;

#[derive(Default)]
struct Rec {
    calls: Vec<String>,
    /// The answers' bases (14B45B, CE808, 85163) and how many 135DE4
    /// calls answer 0.
    y: u32,
    sz: u32,
    mdl: u32,
    nils: u32,
    n: [u32; 4],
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

impl TownHooks for Rec {
    fn call(&mut self, _: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let n = &mut self.n;
        let (tag, ret) = match addr {
            0x14_B45B => {
                n[0] += 1;
                ("Y", Some(self.y.wrapping_add(0x13 * (n[0] - 1))))
            }
            0xC_E808 => {
                n[1] += 1;
                ("SZ", Some(self.sz.wrapping_add(0x101 * (n[1] - 1))))
            }
            0x8_5163 => {
                n[2] += 1;
                ("MDL", Some(self.mdl ^ (n[2] - 1)))
            }
            0x13_5DE4 => {
                n[3] += 1;
                ("PIC", Some(if n[3] - 1 < self.nils { 0 } else { PICREC }))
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
        self.calls.push(s);
        ret.unwrap_or(0)
    }
}

fn put(m: &mut Machine, at: u32, s: &str) {
    for (i, b) in s.bytes().chain([0]).enumerate() {
        m.w8(at + i as u32, b);
    }
}

/// gen_townblock.session: the booted session with `region` loaded.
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

/// gen_townblock.read_town: 1E3D3 and 86B0B's copies of the town's object
/// and block over the world and [195BDC].
fn read_town(m: &mut Machine, t: u32) {
    daggerfall::area::town(m, &mut Rec::default(), daggerfall::area::CURRENT, t).unwrap();
    let (o, b) = (m.r32(daggerfall::area::CURRENT + 0xC), m.r32(daggerfall::area::CURRENT + 0x10));
    let world = m.r32(0x19_5AC4) as usize;
    m.mem.copy_within(o as usize..o as usize + 0x37, world);
    m.w32(0x19_5BDC, BLOCK);
    m.mem.copy_within(b as usize..b as usize + 0x30, BLOCK as usize);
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
            o => panic!("step {o}"),
        }
    }
}

#[test]
fn matches_original() {
    let mut session: Option<Session> = None;
    let mut n = 0;
    let mut kinds = std::collections::HashMap::new();
    for line in common::vectors("townblock.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        if let Some(r) = p[0].strip_prefix("region ") {
            session = Session::new(hex(r));
            if session.is_none() {
                return;
            }
            continue;
        }
        let s = session.as_mut().unwrap();
        common::leak_case(&mut s.m);
        s.restore();
        s.m.mem[0..0x100].fill(0);
        s.m.mem[SCRATCH.0..SCRATCH.0 + SCRATCH.1].fill(0);
        let w: Vec<&str> = p[1].split(' ').filter(|x| !x.is_empty()).collect();
        let args: Vec<u32> = w[1..].iter().map(|x| hex(x)).collect();
        read_town(&mut s.m, args[0]);
        let a: Vec<u32> = p[3].split(' ').map(hex).collect();
        let mut h = Rec { y: a[0], sz: a[1], mdl: a[2], nils: a[3], ..Default::default() };
        build(&mut s.m, p[2]);
        let world = s.m.r32(0x19_5AC4);
        let got = s
            .m
            .guard(|m| match w[0] {
                "blocks" => townblock::blocks(m, &mut h),
                "building" => {
                    let blk = daggerfall::object::create_child(m, world, 0, 0x1AD)?;
                    townblock::building(m, &mut h, blk, args[1]).map(|_| ())
                }
                "flat" => townblock::flat_object(m, world, args[1], args[2], args[3] == 0).map(|_| ()),
                "door" => townblock::door(m, world, args[1], args[2], args[3] != 0).map(|_| ()),
                "misc" => {
                    let blk = daggerfall::object::create_child(m, world, 0, 0x1AD)?;
                    townblock::misc(m, &mut h, blk)
                }
                "ground" => {
                    townblock::ground(m, args[1], args[2]);
                    Some(())
                }
                o => panic!("{o}"),
            })
            .flatten();
        let exited = s.m.exit_code == Some(10);
        let res = match got {
            Some(()) => "-",
            None if exited => "exit",
            None => "fault",
        };
        *kinds.entry(format!("{} {}", w[0], p[5])).or_insert(0) += 1;
        if p[5] == "fault" {
            assert_eq!(res, "fault", "{line:.300}");
            n += 1;
            continue;
        }
        let log = h.calls.join(" ; ");
        assert_eq!(format!("{:x} {:08x}", h.calls.len(), fnv(log.as_bytes())), p[4], "calls: {log:.2000}\n{line:.300}");
        assert_eq!(res, p[5], "{line:.300}");
        let m = &s.m;
        let d = format!(
            "{:08x} {:08x} {:x} {:08x} {:08x}",
            fnv(&m.mem[0x17_0000..0x1B_4000]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
            m.dpmi_top,
            fnv(&m.mem[SCRATCH.0..SCRATCH.0 + SCRATCH.1]),
            fnv(&m.mem[0..0x100]),
        );
        assert_eq!(d, p[6], "{line:.300}");
        n += 1;
    }
    assert!(n > 300, "{n}");
    eprintln!("{kinds:?}");
}
