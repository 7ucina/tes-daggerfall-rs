//! The town guards 40C87, 40E9D, 401F1, 40F7F and 40B83 against the
//! original (harness/gen_guards.py).
use daggerfall::archive::ArchiveHooks;
use daggerfall::creature::*;
use daggerfall::disk;
use daggerfall::guards::*;
use daggerfall::itemgen::ItemHooks;
use daggerfall::machine::Machine;
use daggerfall::monster::MonsterHooks;
use daggerfall::object::{create_child, init};
use daggerfall::random::SEED;
mod common;
use common::hex;

const NAME_BUF: u32 = 0x3F_0000;
const FILES_AREA: u32 = 0x36_0000;
const DIRS_AREA: u32 = 0x36_8000;
const BOOK: u32 = 0x33_0000;
const TEX: u32 = 0x37_0000;
const MSG: u32 = 0x37_2000;
const REGREC: u32 = 0x37_3000;
const IMAGE: (u32, u32) = (0x1_0000, 0x1B_4000 - 0x1_0000);

struct Rec {
    calls: Vec<String>,
    free: Vec<u32>,
    place: u32,
    /// The aimed blocks: 410D7 and 4083A run for real.
    real: bool,
}

fn pop(v: &mut Vec<u32>, default: u32) -> u32 {
    if v.is_empty() { default } else { v.remove(0) }
}

impl ItemHooks for Rec {
    fn magic_item(&mut self, m: &mut Machine, item: u32, arg: u32) {
        common::log(m, &mut self.calls, format!("M {item:x} {arg:x}"));
    }
    fn artifact(&mut self, m: &mut Machine, item: u32, arg: u32) {
        common::log(m, &mut self.calls, format!("R {item:x} {arg:x}"));
    }
    fn book(&mut self, m: &mut Machine, item: u32, kind: u32) {
        common::log(m, &mut self.calls, format!("B {item:x} {kind:x}"));
    }
}

impl MonsterHooks for Rec {
    fn outfitted(&mut self, m: &mut Machine, creature: u32) {
        common::log(m, &mut self.calls, format!("O {creature:x}"));
    }
}

impl ArchiveHooks for Rec {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        common::log(m, &mut self.calls, format!("Err {msg:x}"));
    }
}

impl CreatureHooks for Rec {
    fn texture(&mut self, m: &mut Machine, id: u32) -> u32 {
        common::log(m, &mut self.calls, format!("T {id:x} 5 0 {TEX:x}"));
        TEX
    }
    fn texture_wait(&mut self, m: &mut Machine) {
        common::log(m, &mut self.calls, "W".into());
    }
    fn extra_pictures(&mut self, m: &mut Machine, id: u32) {
        common::log(m, &mut self.calls, format!("X {id:x}"));
    }
    fn animation(&mut self, m: &mut Machine, creature: u32) {
        common::log(m, &mut self.calls, format!("A {creature:x} 0 30"));
    }
    fn treasure_extra(&mut self, m: &mut Machine, creature: u32) {
        common::log(m, &mut self.calls, format!("E {creature:x}"));
    }
    fn place(&mut self, m: &mut Machine, creature: u32) -> u32 {
        common::log(m, &mut self.calls, format!("P {creature:x} 60 12c {:x}", self.place));
        self.place
    }
}

impl GuardHooks for Rec {
    fn heading(&mut self, m: &mut Machine, x0: u32, z0: u32, x1: u32, z1: u32) -> u32 {
        let v = (x0 ^ z0 ^ x1 ^ z1) & 0x7FF;
        common::log(m, &mut self.calls, format!("H {x0:x} {z0:x} {x1:x} {z1:x} {v:x}"));
        v
    }
    fn place_guard(&mut self, m: &mut Machine, guard: u32) -> u32 {
        common::log(m, &mut self.calls, format!("P {guard:x} 200 800 {:x}", self.place));
        self.place
    }
    fn dress(&mut self, m: &mut Machine, person: u32) {
        if self.real {
            return dress(m, person);
        }
        common::log(m, &mut self.calls, format!("D {person:x}"));
    }
    fn polar(&mut self, m: &mut Machine, angle: u32, radius: u32, x: u32, z: u32) {
        common::log(m, &mut self.calls, format!("C {angle:x} {radius:x} {x:x} {z:x}"));
        m.w32(x, angle.wrapping_sub(0x400));
        m.w32(z, radius.wrapping_sub(angle));
    }
    fn ground(&mut self, m: &mut Machine, x: u32, z: u32) -> u32 {
        let v = x.wrapping_add(z) & 0xFFFF;
        common::log(m, &mut self.calls, format!("G {x:x} {z:x} {v:x}"));
        v
    }
    fn free_spot(&mut self, m: &mut Machine, person: u32, x: u32, z: u32) -> u32 {
        if self.real {
            return free_spot(m, self, person, x, z);
        }
        let v = pop(&mut self.free, 0);
        common::log(m, &mut self.calls, format!("S {person:x} {x:x} {z:x} {v:x}"));
        v
    }
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn digest(m: &Machine, a: u32, n: u32) -> String {
    format!("{:08x}", common::fnv(&m.mem[a as usize..(a + n) as usize]))
}

/// gen_guards.py's aimed maps: the town's cells (fill with LO..HI
/// cleared) and XnGine's terrain map (fill & MASK).
const CELLS: u32 = 0x3A_0400;
const CMARGIN: u32 = 0x400;
const KMAP: u32 = 0x3C_0000;

fn list(s: &str) -> Vec<u32> {
    if s == "-" { Vec::new() } else { s.split(',').map(hex).collect() }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    init(&mut m).unwrap();
    put(&mut m, disk::HD_PATH, b"c:\\dagger\\arena2\\\0");
    put(&mut m, disk::CD_PATH, b"d:\\dagger\\arena2\\\0");
    m.w32(disk::DIRS_END, DIRS_AREA);
    m.w32(disk::DIRS, DIRS_AREA);
    m.w32(disk::FILES_END, FILES_AREA);
    m.w32(disk::FILES, FILES_AREA);
    m.w32(disk::FILE_COUNT, 0);
    let files: Vec<String> = std::iter::once("MONSTER.BSA".to_string()).chain((0..19).map(|i| format!("CLASS{i:02}.CFG"))).collect();
    for f in &files {
        put(&mut m, NAME_BUF, &[f.as_bytes(), &[0]].concat());
        disk::add_file(&mut m, NAME_BUF);
    }
    put(&mut m, NAME_BUF, b"dummy\0");
    disk::add_dir(&mut m, NAME_BUF);
    put(&mut m, NAME_BUF, b"MONSTER.BSA\0");
    let bsa = daggerfall::archive::open(&mut m, NAME_BUF, 0, false).unwrap();
    m.w32(MONSTER_BSA, bsa);
    m.w32(0x19_5C44, MSG);
    let world = m.r32(0x19_5AC4);
    let player = create_child(&mut m, world, 0, 0x200).unwrap();
    let cam = create_child(&mut m, world, 0, 0x80).unwrap();
    for _ in 0..12 {
        create_child(&mut m, world, 0, 0x100).unwrap();
    }
    let top = m.dpmi_top;
    let base = m.mem[0x1_0000..0x40_0000].to_vec();
    let arena = m.mem[0x100_0000..top as usize].to_vec();
    let dos = m.dos.clone();
    let mut cases = 0;
    let mut sent = 0;
    for line in common::vectors("guards.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        m.mem[0x1_0000..0x40_0000].copy_from_slice(&base);
        let grown = m.dpmi_top as usize;
        m.mem[top as usize..grown].fill(0);
        m.mem[0x100_0000..top as usize].copy_from_slice(&arena);
        m.dpmi_top = top;
        m.dos = dos.clone();
        let n: u64 = p[0].parse().unwrap();
        put(&mut m, BOOK, &common::fill(n + 900_000, 256 * 0x59));
        let mut facing = None;
        let mut h = Rec { calls: Vec::new(), free: Vec::new(), place: 0, real: false };
        let mut maps = None;
        for f in p[1].split(' ') {
            let (k, v) = f.split_once(':').unwrap();
            match k {
                "cam" => facing = Some(hex(v)),
                "free" => h.free = list(v),
                "place" => h.place = hex(v),
                "tree" => common::faction_tree(&mut m, if v == "-" { "" } else { v }),
                "real" => h.real = true,
                "cells" | "kinds" | "set" => maps.get_or_insert_with(Vec::new).push((k, v)),
                _ => {
                    let v: Vec<&str> = f.split(':').collect();
                    let (a, w, x) = (hex(v[0]), v[1].parse::<u32>().unwrap(), hex(v[2]));
                    match w {
                        1 => m.w8(a, x as u8),
                        2 => m.w16(a, x as u16),
                        _ => m.w32(a, x),
                    }
                }
            }
        }
        for (k, v) in maps.unwrap_or_default() {
            let a: Vec<u32> = v.split(':').map(hex).collect();
            if k == "set" {
                m.w8(a[0], a[1] as u8);
            } else if k == "cells" {
                let r = m.r32(0x19_5BDC);
                let n = (m.r8(r + 0x20) as usize * m.r8(r + 0x21) as usize) << 12;
                put(&mut m, CELLS - CMARGIN, &vec![0; 0x1_0000 + 2 * CMARGIN as usize]);
                let b: Vec<u8> = common::fill(a[0] as u64, n).iter().map(|&x| if (x as u32) < a[1] || x as u32 >= a[2] { x } else { 0 }).collect();
                put(&mut m, CELLS, &b);
            } else {
                let b: Vec<u8> = common::fill(a[0] as u64, 0x1_0000).iter().map(|&x| x & a[1] as u8).collect();
                put(&mut m, KMAP, &b);
            }
        }
        if let Some(c) = facing {
            let a = m.r32(0x19_5AA4);
            m.w16(a + 3, c as u16);
        }
        let op: Vec<&str> = p[2].split(' ').collect();
        let mut spot = None;
        // one guard around the call (common::run): a nested fault stops it
        let res = common::run(&mut m, |m| match op[0] {
            "send" => {
                sent += 1;
                send(m, &mut h, hex(op[1]))
            }
            "count" => countdown(m, &mut h),
            "make" => make_guard(m, &mut h, hex(op[1])),
            "aside" => step_aside(m, &mut h, hex(op[1])),
            "free" => {
                let (p, x, z) = (hex(op[1]), hex(op[2]), hex(op[3]));
                spot = Some(free_spot(m, &mut h, p, x, z));
                Some(())
            }
            "dress" => {
                dress(m, hex(op[1]));
                Some(())
            }
            "walk" => {
                let (p, d, step) = (hex(op[1]), hex(op[2]), hex(op[3]));
                spot = Some(wander(m, &mut h, p, d, step));
                Some(())
            }
            _ => Some(()),
        });
        let r: Vec<&str> = p[3].splitn(2, ' ').collect();
        match r[0] {
            "fault" => {
                // compared like an ok line up to the faulting access (HARNESS.md)
                assert_eq!((res, m.exit_code), (None, None), "case {n}: {}", p[2]);
                assert!(m.latched(), "case {n}: a None that isn't a latched fault: {}", p[2]);
            }
            "hang" => {
                // the original ran out of its budget: the result only
                assert_eq!(res, None, "case {n}: {}", p[2]);
                cases += 1;
                continue;
            }
            "exit" => assert_eq!((res, m.exit_code.take()), (None, Some(10)), "case {n}: {}", p[2]),
            v => {
                assert!(res.is_some(), "case {n}: None for {}", p[2]);
                if op[0] == "is" {
                    assert_eq!(is_guard(&m, hex(op[1])) as u32, hex(v), "case {n}");
                }
                if let Some(s) = spot {
                    assert_eq!(s, hex(v), "case {n}: {}", p[2]);
                }
            }
        }
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, r.get(1).copied().unwrap_or("-"), "case {n}: {}", p[2]);
        let ds = [
            digest(&m, IMAGE.0, IMAGE.1),
            digest(&m, player, 0x200),
            digest(&m, cam, 0x80),
            digest(&m, MSG, 0x80),
            digest(&m, REGREC, 0x40),
            digest(&m, 0x100_0000, m.dpmi_top - 0x100_0000),
        ]
        .join(" ");
        assert_eq!(format!("{ds} {:x}", m.r32(SEED)), p[4], "case {n}: {}", p[2]);
        cases += 1;
    }
    assert_eq!(cases, 2600);
    assert!(sent > 500);
}
