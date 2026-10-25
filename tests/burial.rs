//! Becoming a vampire's burial (disease.rs's burial: 1E34D, 876AD, 9A0A0
//! and 86397 for real) against the original's 663CC..6643F on real
//! regions (harness/gen_burial.py).
use daggerfall::disease::{CurseHooks, burial};
use daggerfall::factiontxt::FactionLoadHooks;
use daggerfall::save::{TreeLoadHooks, load_header};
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

impl FactionLoadHooks for Replay {
    // the tree part's box ("Invalid object data."): the logged 50069
    fn error(&mut self, m: &mut Machine, text: u32) {
        self.call(m, 0x5_0069, &[text]);
    }
}

/// The save loader's header part: 20057 and C2FF5 replayed, 876AD for
/// real (load_area's default) with its callees replayed.
impl TreeLoadHooks for Replay {
    fn place_player(&mut self, m: &mut Machine, x: u32, z: u32) {
        self.call(m, 0x2_0057, &[x, z]);
    }
    fn reset_camera(&mut self, m: &mut Machine) {
        self.call(m, 0xC_2FF5, &[]);
    }
    fn area_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.call(m, addr, args)
    }
    fn area_town_blocks(&mut self, m: &mut Machine) -> Option<()> {
        self.call(m, 0x1_EC32, &[]);
        Some(())
    }
    fn area_dungeon_block(&mut self, m: &mut Machine, rec: u32) -> Option<()> {
        self.call(m, 0x3_5D6D, &[rec]);
        Some(())
    }
}

impl daggerfall::damage::ScreenHooks for Replay {
    fn screen(&mut self, _: &mut Machine, addr: u32, _: &[u32]) -> u32 {
        unreachable!("the way out draws nothing ({addr:x})")
    }
}

/// The court's way out of a building: 876AD for real (leave_building's
/// default) with its callees replayed; nothing else of the court.
impl daggerfall::crime::CrimeHooks for Replay {
    fn load_image(&mut self, _: &mut Machine, _: u32, _: u32) -> u32 {
        unreachable!()
    }
    fn show(&mut self, _: &mut Machine, _: u32) {
        unreachable!()
    }
    fn message(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!()
    }
    fn after_walk(&mut self, _: &mut Machine) {
        unreachable!()
    }
    fn ask(&mut self, _: &mut Machine, _: [u32; 7]) {
        unreachable!()
    }
    fn faction_event(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!()
    }
    fn release(&mut self, _: &mut Machine, _: u32, _: u32, _: u32) {
        unreachable!()
    }
    fn delete_object(&mut self, _: &mut Machine, _: u32) {
        unreachable!()
    }
    fn court_town_blocks(&mut self, m: &mut Machine) -> Option<()> {
        self.call(m, 0x1_EC32, &[]);
        Some(())
    }
    fn court_dungeon_block(&mut self, m: &mut Machine, rec: u32) -> Option<()> {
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

/// gen_burial.py's PART 'load': the directory string at FRAME - 440h.
const FRAME: u32 = 0x3D_0000;
const DIR: u32 = FRAME - 0x440;

fn load_case(rw: &mut common::RegionWorld, line: &str, seen: &mut std::collections::BTreeMap<String, i32>) {
    let p: Vec<&str> = line.split(" | ").collect();
    let head: Vec<&str> = p[0].split(' ').collect();
    let hd: Vec<u32> = p[2].split(' ').map(hex).collect();
    rw.restore();
    let m = &mut rw.m;
    m.mem[0..0x100].fill(0);
    m.mem[R_WORK as usize..R_WORK as usize + 0x4_0000].fill(0);
    m.mem[R_TERRAIN as usize..R_TERRAIN as usize + 0x4_0000].fill(0);
    let world = m.r32(0x19_5AC4);
    let mut objs = vec![world];
    common::build_steps(rw, p[1], &mut objs);
    let m = &mut rw.m;
    for (i, b) in b"save2\\\0".iter().enumerate() {
        m.w8(DIR + i as u32, *b);
    }
    // the header the generator wrote: version, x y z, location, outdoors
    let mut hdr = hd[6].to_le_bytes().to_vec();
    for v in &hd[3..6] {
        hdr.extend(v.to_le_bytes());
    }
    hdr.extend((hd[2] as u16).to_le_bytes());
    hdr.push(hd[1] as u8);
    let f = m.dos.create("save2\\SAVETREE.DAT").unwrap();
    m.dos.write(f, &hdr).unwrap();
    m.dos.close(f).unwrap();
    m.w32(SEED, hex(head[2]));
    let mut h = Replay { log: parse_log(p[4]), at: 0 };
    let got = common::run(m, |m| load_header(m, &mut h, DIR));
    *seen.entry(format!("load {}", p[3])).or_insert(0) += 1;
    check(rw, &p, got, &h, head[1]);
}

fn check(rw: &mut common::RegionWorld, p: &[&str], got: Option<()>, h: &Replay, n: &str) {
    if p[3] == "hang" {
        // out of budget: result only
        assert_eq!((got, rw.m.exit_code), (None, None), "case {n}");
        return;
    }
    let m = &mut rw.m;
    if p[3] == "fault" {
        // compared like an ok line up to the faulting access
        assert!(m.latched(), "a None that isn't a latched fault, case {n}");
    }
    let res = match got {
        Some(()) => "ok",
        None if m.exit_code == Some(10) => "exit",
        None => "fault",
    };
    assert_eq!(res, p[3], "result, case {n}");
    assert_eq!(h.at, h.log.len(), "calls missing, case {n}");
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
    assert_eq!(d, p[5], "memory, case {n}");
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
    check(rw, &p, got, &h, head[1]);
}

fn court_case(rw: &mut common::RegionWorld, line: &str, seen: &mut std::collections::BTreeMap<String, i32>) {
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
    let got = common::run(m, |m| daggerfall::crime::to_court(m, &mut h));
    *seen.entry(format!("court {}", p[3])).or_insert(0) += 1;
    check(rw, &p, got, &h, head[1]);
}

/// The save side's error box: silent (gen_burial's PART 'tree' doesn't
/// compare the save).
struct Save;

impl daggerfall::save::SaveHooks for Save {
    fn error(&mut self, _: &mut Machine, _: u32) {}
}

/// gen_burial.py's PART 'tree': the area records' array, cleared before
/// the load.
const RARRAY: u32 = 0x5F_1000;

fn tree_case(rw: &mut common::RegionWorld, line: &str, seen: &mut std::collections::BTreeMap<String, i32>) {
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
    // the world saved by the port's tree saver (as the original's 7A71E..)
    let _ = daggerfall::save::save_trees(m, &mut Save);
    m.w8(0x19_6268, hex(p[2]) as u8);
    m.mem[RARRAY as usize..RARRAY as usize + 0x1A * 4].fill(0);
    for (i, b) in b"save2\\\0".iter().enumerate() {
        m.w8(DIR + i as u32, *b);
    }
    m.w32(SEED, hex(head[2]));
    let mut h = Replay { log: parse_log(p[4]), at: 0 };
    let got = common::run(m, |m| daggerfall::save::load_trees(m, &mut h, DIR));
    *seen.entry(format!("tree {}", p[3])).or_insert(0) += 1;
    check(rw, &p, got, &h, head[1]);
}

/// The save loader's whole tree section with 876AD for real (load_area's
/// default), on a world the port's tree saver wrote (gen_loadtreearea.py).
#[test]
fn load_tree_area_matches_original() {
    if common::image().is_none() {
        return;
    }
    let mut seen = std::collections::BTreeMap::new();
    let mut region: Option<common::RegionWorld> = None;
    for line in common::vectors("loadtreearea.txt").lines() {
        if let Some(r) = line.strip_prefix("region ") {
            region = common::RegionWorld::with_tables(hex(r.split(' ').next().unwrap()));
            continue;
        }
        tree_case(region.as_mut().unwrap(), line, &mut seen);
    }
    eprintln!("{seen:?}");
}

#[test]
fn court_matches_original() {
    if common::image().is_none() {
        return;
    }
    let mut seen = std::collections::BTreeMap::new();
    let mut region: Option<common::RegionWorld> = None;
    for line in common::vectors("court.txt").lines() {
        if let Some(r) = line.strip_prefix("region ") {
            region = common::RegionWorld::with_tables(hex(r.split(' ').next().unwrap()));
            continue;
        }
        court_case(region.as_mut().unwrap(), line, &mut seen);
    }
    eprintln!("{seen:?}");
}

#[test]
fn load_area_matches_original() {
    if common::image().is_none() {
        return;
    }
    let mut seen = std::collections::BTreeMap::new();
    let mut region: Option<common::RegionWorld> = None;
    for line in common::vectors("loadarea.txt").lines() {
        if let Some(r) = line.strip_prefix("region ") {
            region = common::RegionWorld::with_tables(hex(r.split(' ').next().unwrap()));
            continue;
        }
        load_case(region.as_mut().unwrap(), line, &mut seen);
    }
    eprintln!("{seen:?}");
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
