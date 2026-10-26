//! Passing time's random encounters 26565, 266C7 and 2675D against the
//! original (harness/gen_spawn.py).
use daggerfall::archive::ArchiveHooks;
use daggerfall::creature::*;
use daggerfall::disk;
use daggerfall::guards::GuardHooks;
use daggerfall::itemgen::ItemHooks;
use daggerfall::machine::Machine;
use daggerfall::monster::MonsterHooks;
use daggerfall::object::{create_child, init};
use daggerfall::random::SEED;
use daggerfall::spawn::*;
mod common;
use common::hex;

const NAME_BUF: u32 = 0x3F_0000;
const FILES_AREA: u32 = 0x36_0000;
const DIRS_AREA: u32 = 0x36_8000;
const TEX: u32 = 0x37_0000;
const MSG: u32 = 0x37_2000;
const REGREC: u32 = 0x37_3000;
const LOCREC: u32 = 0x37_4000;
const IMAGE: (u32, u32) = (0x1_0000, 0x1B_4000 - 0x1_0000);

struct Rec {
    calls: Vec<String>,
    place: u32,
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
    fn place(&mut self, _: &mut Machine, _: u32) -> u32 {
        unreachable!("the encounters place by 77960(180h, 300h)")
    }
}

impl GuardHooks for Rec {
    fn heading(&mut self, _: &mut Machine, _: u32, _: u32, _: u32, _: u32) -> u32 {
        unreachable!("no heading in the encounters")
    }
    fn place_guard(&mut self, _: &mut Machine, _: u32) -> u32 {
        unreachable!("no guards in the encounters")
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
}

impl SpawnHooks for Rec {
    fn place_near(&mut self, m: &mut Machine, creature: u32) -> u32 {
        common::log(m, &mut self.calls, format!("P {creature:x} 180 300 {:x}", self.place));
        self.place
    }
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn digest(m: &Machine, a: u32, n: u32) -> String {
    format!("{:08x}", common::fnv(&m.mem[a as usize..(a + n) as usize]))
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
    let files: Vec<String> =
        std::iter::once("MONSTER.BSA".to_string()).chain((0..19).map(|i| format!("CLASS{i:02}.CFG"))).collect();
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
    let top = m.dpmi_top;
    let base = m.mem[0x1_0000..0x40_0000].to_vec();
    let arena = m.mem[0x100_0000..top as usize].to_vec();
    let dos = m.dos.clone();
    let (mut cases, mut spawned, mut faults) = (0, 0, 0);
    for line in common::vectors("spawn.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        m.mem[0x1_0000..0x40_0000].copy_from_slice(&base);
        let grown = m.dpmi_top as usize;
        m.mem[top as usize..grown].fill(0);
        m.mem[0x100_0000..top as usize].copy_from_slice(&arena);
        m.dpmi_top = top;
        m.dos = dos.clone();
        let n: u64 = p[0].parse().unwrap();
        for (a, s) in [(TEX, 0x100), (MSG, 0x100), (REGREC, 0x400), (LOCREC, 0x200)] {
            put(&mut m, a, &vec![0; s]);
        }
        let mut h = Rec { calls: Vec::new(), place: 0 };
        for f in p[1].split(' ') {
            let v: Vec<&str> = f.split(':').collect();
            if v[0] == "place" {
                h.place = hex(v[1]);
                continue;
            }
            let (a, w, x) = (hex(v[0]), v[1].parse::<u32>().unwrap(), hex(v[2]));
            match w {
                1 => m.w8(a, x as u8),
                2 => m.w16(a, x as u16),
                _ => m.w32(a, x),
            }
        }
        let op: Vec<&str> = p[2].split(' ').collect();
        let res = common::run(&mut m, |m| match op[0] {
            "roll" => roll(m, &mut h, hex(op[1]), hex(op[2])),
            "placed" => spawn_placed(m, &mut h, hex(op[1])),
            _ => spawn_ahead(m, &mut h, hex(op[1])),
        });
        let r: Vec<&str> = p[3].splitn(2, ' ').collect();
        match r[0] {
            "fault" => {
                // compared like an ok line up to the faulting access (HARNESS.md)
                assert_eq!((res, m.exit_code), (None, None), "case {n}: {}", p[2]);
                assert!(m.latched(), "case {n}: a None that isn't a latched fault: {}", p[2]);
                faults += 1;
            }
            "bound" => {
                assert_eq!(res, None, "case {n}: {}", p[2]);
                assert!(m.bounded(), "case {n}: not bounded: {}", p[2]);
            }
            "hang" => {
                // the original ran out of its budget: the result only
                assert_eq!(res, None, "case {n}: {}", p[2]);
                cases += 1;
                continue;
            }
            "exit" => assert_eq!((res, m.exit_code.take()), (None, Some(10)), "case {n}: {}", p[2]),
            _ => assert!(res.is_some(), "case {n}: None for {}", p[2]),
        }
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        if calls.contains(" 180 300 1") || calls.contains("G ") {
            spawned += 1;
        }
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
    assert!(cases >= 1500 && spawned > 300, "{cases} cases, {spawned} spawned, {faults} faults");
}
