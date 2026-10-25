//! qmisc.c's routines and the offer 4C075 against the original
//! (harness/gen_qmisc.py).
use daggerfall::machine::Machine;
use daggerfall::object::{create_child, init};
use daggerfall::qcom::{Enter, QcomHooks};
use daggerfall::random::SEED;
use daggerfall::{qmisc, quests};
mod common;
use common::hex;

const BUFS: [(u32, usize); 7] = [
    (0x30_0000, 0x2000),
    (0x33_0000, 0x400),
    (0x34_0000, 0x100),
    (0x35_0000, 0x400),
    (0x35_1000, 0x100),
    (0x36_0000, 0x40),
    (0x36_1000, 0x40),
];
const IMAGE: (usize, usize) = (0x1_0000, 0x1B_4000 - 0x1_0000);
const ARENA: usize = 0x100_0000;

/// Replays the original's logged calls; the yes/no box 7DE23 and its
/// wait CDD81 set the mode and answer as gen_qmisc.py's stubs do.
struct Replay {
    log: Vec<(u32, Vec<u32>, u32)>,
    at: usize,
    answer: u32,
    /// The original faulted: calls past its log are the port's own way on.
    lenient: bool,
    /// A region-backed case (gen_qmisc's aim 1): 1DD39, 876AD and 86794
    /// run ported (through qcom::Enter); else, as gen_qmisc stubs them,
    /// by address.
    real: bool,
}

impl QcomHooks for Replay {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        // the original made no call after its faulting access
        if m.stopped() || (self.lenient && self.at >= self.log.len()) {
            return 0;
        }
        let (want, wargs, ret) = self.log.get(self.at).unwrap_or_else(|| panic!("extra call {addr:x} {args:x?}"));
        assert_eq!((addr, args), (*want, wargs.as_slice()), "call {} differs", self.at);
        self.at += 1;
        match addr {
            0x7_DE23 => {
                m.w8(0x19_6274, 8);
                m.w8(0x19_6271, self.answer as u8);
            }
            0xC_DD81 => m.w8(0x19_6274, 0),
            _ => {}
        }
        *ret
    }
    fn region_table(&mut self, m: &mut Machine, region: u32) -> Option<()> {
        if self.real {
            return daggerfall::map::load_region(m, &mut Enter(self), region);
        }
        self.call(m, 0x1_DD39, &[region]);
        Some(())
    }
    fn relocate(&mut self, m: &mut Machine, region: u32, outdoors: u32, loc: u32, door: u32) -> Option<()> {
        if self.real {
            return daggerfall::enter::relocate(m, &mut Enter(self), region, outdoors, loc, door);
        }
        self.call(m, 0x8_76AD, &[region, outdoors, loc, door]);
        Some(())
    }
    fn load_dungeon(&mut self, m: &mut Machine, n: u32) -> Option<()> {
        if self.real {
            return daggerfall::arrive::load_dungeon(m, &mut Enter(self), n);
        }
        self.call(m, 0x8_6794, &[n]);
        Some(())
    }
    // gen_qmisc stubs the block builders (as gen_enter does): by address
    fn town_blocks(&mut self, m: &mut Machine) -> Option<()> {
        self.call(m, 0x1_EC32, &[]);
        Some(())
    }
    fn dungeon_block(&mut self, m: &mut Machine, rec: u32) -> Option<()> {
        self.call(m, 0x3_5D6D, &[rec]);
        Some(())
    }
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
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

/// gen_qmisc's aim 1: 319B6 on a region-backed session (entercase's
/// steps, its buffers and the action at ACT).
const ACT: u32 = 0x70_0000;
const R_WORK: u32 = 0x60_0000;
const R_TERRAIN: u32 = 0x68_0000;

fn region_case(rw: &mut common::RegionWorld, line: &str, seen: &mut std::collections::BTreeMap<String, i32>) {
    let p: Vec<&str> = line.split(" | ").collect();
    let head: Vec<&str> = p[0].split(' ').collect();
    rw.restore();
    let m = &mut rw.m;
    m.mem[0..0x100].fill(0);
    m.mem[R_WORK as usize..R_WORK as usize + 0x4_0000].fill(0);
    m.mem[R_TERRAIN as usize..R_TERRAIN as usize + 0x4_0000].fill(0);
    m.mem[ACT as usize..ACT as usize + 0x100].fill(0);
    let world = m.r32(0x19_5AC4);
    let mut objs = vec![world];
    common::build_steps(rw, p[1], &mut objs);
    let m = &mut rw.m;
    m.w32(SEED, hex(head[2]));
    let mut h = Replay { log: parse_log(p[4]), at: 0, answer: 0, lenient: p[3] == "hang", real: true };
    let got = common::run(m, |m| qmisc::move_to_place(m, &mut h, ACT));
    *seen.entry(format!("R {}", p[3])).or_insert(0) += 1;
    if p[3] == "hang" {
        // out of budget anywhere: result only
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
        common::fnv(&rw.m.mem[ACT as usize..ACT as usize + 0x100]),
        rw.m.r32(SEED)
    );
    assert_eq!(d, p[5], "memory, case {}", head[1]);
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    // gen_qmisc.py's session (gen_qcom.py's)
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    init(&mut m).unwrap();
    let world = m.r32(0x19_5AC4);
    let player = create_child(&mut m, world, 0, 0x300).unwrap();
    create_child(&mut m, world, 0, 0x40).unwrap();
    for _ in 0..8 {
        create_child(&mut m, world, 0, 0x80).unwrap();
    }
    create_child(&mut m, player, 0, 0x0D).unwrap();
    for k in 0..4 {
        let c = create_child(&mut m, world, 0, 0x10).unwrap();
        m.w32(0x19_59D8 + 4 * k, c);
    }
    let image = m.mem[IMAGE.0..IMAGE.0 + IMAGE.1].to_vec();
    let top = m.dpmi_top;
    let arena = m.mem[ARENA..top as usize].to_vec();
    let mut seen = std::collections::BTreeMap::new();
    let mut region: Option<common::RegionWorld> = None;
    for line in common::vectors("qmisc.txt").lines() {
        if let Some(r) = line.strip_prefix("region ") {
            region = common::RegionWorld::with_tables(hex(r.split(' ').next().unwrap()));
            continue;
        }
        if line.starts_with("R ") {
            region_case(region.as_mut().unwrap(), line, &mut seen);
            continue;
        }
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        m.mem[IMAGE.0..IMAGE.0 + IMAGE.1].copy_from_slice(&image);
        m.mem[ARENA..top as usize].copy_from_slice(&arena);
        m.dpmi_top = top;
        for &(a, s) in &BUFS {
            m.mem[a as usize..a as usize + s].fill(0);
        }
        for op in p[1].split(" ; ") {
            let w: Vec<&str> = op.split(' ').collect();
            let at = hex(w[1]) as usize;
            if w[0] == "f" {
                let n = hex(w[2]) as usize;
                m.mem[at..at + n].copy_from_slice(&common::fill(w[3].parse().unwrap(), n));
            } else {
                let b = unhex(w[2]);
                m.mem[at..at + b.len()].copy_from_slice(&b);
            }
        }
        m.w32(SEED, hex(head[1]));
        let log = parse_log(p[4]);
        let op: Vec<&str> = p[2].split(' ').collect();
        let a: Vec<u32> = op[1..].iter().map(|s| hex(s)).collect();
        let mut h = Replay { log, at: 0, answer: if op[0] == "o" { a[1] } else { 0 }, lenient: p[3] == "hang", real: false };
        let got = match op[0] {
            "t" => common::run(&mut m, |m| qmisc::twin(m, a[0], a[1])).map(|v| format!("ok {v:x}")),
            "h" => common::run(&mut m, |m| qmisc::hand_over(m, &mut h, a[0], a[1])).map(|_| "ok".into()),
            "i" => common::run(&mut m, |m| qmisc::item_icon(m, a[0], a[1], a[2], a[3])).map(|_| "ok".into()),
            "p" => common::run(&mut m, |m| qmisc::pickpocket(m, &mut h, a[0], a[1], a[2])).map(|_| "ok".into()),
            "m" => common::run(&mut m, |m| qmisc::move_to_place(m, &mut h, a[0])).map(|_| "ok".into()),
            _ => common::run(&mut m, |m| Some(quests::offer(m, &mut h, a[0]))).map(|v| format!("ok {v:x}")),
        };
        *seen.entry(format!("{} {}", op[0], if p[3] == "fault" { "fault" } else { "ok" })).or_insert(0) += 1;
        if p[3] == "hang" {
            // out of budget anywhere: result only
            assert_eq!((got, m.exit_code), (None, None), "case {}", head[0]);
            continue;
        }
        if p[3] == "fault" {
            // compared like an ok line up to the faulting access
            assert_eq!((got.as_deref(), m.exit_code), (None, None), "case {}", head[0]);
            assert!(m.latched(), "a None that isn't a latched fault, case {}", head[0]);
        } else {
            assert_eq!(got.as_deref(), Some(p[3]), "result, case {}", head[0]);
        }
        assert_eq!(h.at, h.log.len(), "calls missing, case {}", head[0]);
        let mut ds = vec![format!("{:08x}", common::fnv(&m.mem[IMAGE.0..IMAGE.0 + IMAGE.1]))];
        ds.extend(BUFS.iter().map(|&(a, s)| format!("{:08x}", common::fnv(&m.mem[a as usize..a as usize + s]))));
        ds.push(format!("{:08x}", common::fnv(&m.mem[ARENA..m.dpmi_top as usize])));
        let want: Vec<&str> = p[5].split(' ').collect();
        assert_eq!(ds.join(" "), want[..9].join(" "), "memory, case {}", head[0]);
        assert_eq!(m.r32(SEED), hex(want[9]), "seed, case {}", head[0]);
    }
    eprintln!("{seen:?}");
    let synthetic: i32 = seen.iter().filter(|(k, _)| !k.starts_with("R ")).map(|(_, v)| v).sum();
    assert_eq!(synthetic, 2000);
    assert!(seen.iter().filter(|(k, _)| k.starts_with("R ")).map(|(_, v)| v).sum::<i32>() >= 150);
}
