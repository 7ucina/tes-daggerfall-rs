//! qinit.c's quest set-up 332F7 with its item, foe and record-object
//! initialisers, against the original (harness/gen_qinit.py).
use daggerfall::archive::ArchiveHooks;
use daggerfall::creature::{CreatureHooks, MONSTER_BSA};
use daggerfall::disk;
use daggerfall::itemgen::ItemHooks;
use daggerfall::machine::Machine;
use daggerfall::monster::MonsterHooks;
use daggerfall::object::{create_child, init};
use daggerfall::qinit::{self, QinitHooks};
use daggerfall::random::SEED;
mod common;
use common::hex;

const NAME_BUF: u32 = 0x3F_0000;
const FILES_AREA: u32 = 0x36_0000;
const DIRS_AREA: u32 = 0x36_8000;
const BOOK: u32 = 0x33_0000;
const TEX: u32 = 0x37_0000;
const MSG: u32 = 0x37_2000;
const QB: u32 = 0x34_0000;
const QBSIZE: u32 = 0x800;
const QITEMS: u32 = 0x34_C000;
const TEXT: u32 = 0x34_E000;
const PSIZE: u32 = 0x200;
const LOCS: u32 = 0x35_0000;
const QR: u32 = 0x3A_0000;
const QRSIZE: u32 = 0x4000;

struct Rec {
    calls: Vec<String>,
    answers: Vec<(u32, u32, u32)>,
    areas: Vec<u32>,
    stales: Vec<u32>,
}

impl ItemHooks for Rec {
    fn magic_item(&mut self, _: &mut Machine, item: u32, arg: u32) {
        self.calls.push(format!("M {item:x} {arg:x}"));
    }
    fn artifact(&mut self, _: &mut Machine, item: u32, arg: u32) {
        self.calls.push(format!("R {item:x} {arg:x}"));
    }
    fn book(&mut self, _: &mut Machine, item: u32, kind: u32) {
        self.calls.push(format!("B {item:x} {kind:x}"));
    }
}

impl MonsterHooks for Rec {
    fn outfitted(&mut self, _: &mut Machine, creature: u32) {
        self.calls.push(format!("O {creature:x}"));
    }
}

impl ArchiveHooks for Rec {
    fn error(&mut self, _: &mut Machine, msg: u32) {
        self.calls.push(format!("Err {msg:x}"));
    }
}

impl CreatureHooks for Rec {
    fn texture(&mut self, _: &mut Machine, id: u32) -> u32 {
        self.calls.push(format!("T {id:x} 5 0 {TEX:x}"));
        TEX
    }
    fn texture_wait(&mut self, _: &mut Machine) {
        self.calls.push("W".into());
    }
    fn extra_pictures(&mut self, _: &mut Machine, id: u32) {
        self.calls.push(format!("X {id:x}"));
    }
    fn animation(&mut self, _: &mut Machine, creature: u32) {
        self.calls.push(format!("A {creature:x} 0 30"));
    }
    fn treasure_extra(&mut self, _: &mut Machine, creature: u32) {
        self.calls.push(format!("E {creature:x}"));
    }
    fn treasure_quest(&mut self, _: &mut Machine, creature: u32) {
        self.calls.push(format!("Q {creature:x} 1b 4 0"));
    }
    fn place(&mut self, _: &mut Machine, creature: u32) -> u32 {
        self.calls.push(format!("P {creature:x} 60 12c 1"));
        1
    }
}

impl Rec {
    fn scripted(&mut self, m: &mut Machine, tag: &str, rec: u32, at: u32) -> u32 {
        let (ret, obj, bump) = if self.answers.is_empty() { (1, 0, 0) } else { self.answers.remove(0) };
        if obj != 0 {
            m.w32(rec + at, obj);
        }
        if bump != 0 {
            m.w8(qinit::PASSES, m.r8(qinit::PASSES).wrapping_add(1));
        }
        self.calls.push(format!("{tag} {rec:x} {ret:x}"));
        ret
    }
}

impl QinitHooks for Rec {
    fn quest_place(&mut self, m: &mut Machine, rec: u32) -> u32 {
        self.scripted(m, "L", rec, 0xC)
    }
    fn area_free(&mut self, _: &mut Machine, area: u32) {
        self.calls.push(format!("F {area:x}"));
    }
    fn area_load(&mut self, m: &mut Machine, area: u32, region: u32, location: u32, kind: u32) {
        let i = if self.areas.is_empty() { 0 } else { self.areas.remove(0) };
        self.calls.push(format!("G {area:x} {region:x} {location:x} {kind:x} {i:x}"));
        let base = LOCS + 0x800 * (i + 1);
        m.w16(area, 0x40 + i as u16);
        m.w32(area + 4, m.r32(base + 0x7FC));
        m.w32(area + 8, base);
        m.w32(area + 0xC, base + 0x300);
        m.w32(area + 0x10, base + 0x400);
    }
    fn foe_stale(&mut self, _: &mut Machine) -> u32 {
        if self.stales.is_empty() { 0 } else { self.stales.remove(0) }
    }
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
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
    let top = m.dpmi_top;
    let base = m.mem[0x1_0000..0x40_0000].to_vec();
    let arena = m.mem[0x100_0000..top as usize].to_vec();
    let dos = m.dos.clone();
    let mut cases = 0;
    for line in common::vectors("qinit.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        m.mem[0x1_0000..0x40_0000].copy_from_slice(&base);
        let grown = m.dpmi_top as usize;
        m.mem[top as usize..grown].fill(0);
        m.mem[0x100_0000..top as usize].copy_from_slice(&arena);
        m.dpmi_top = top;
        m.dos = dos.clone();
        let head: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = head[0].parse().unwrap();
        let world = m.r32(0x19_5AC4);
        let player = create_child(&mut m, world, 0, PSIZE).unwrap();
        let pb = player + 0x47;
        put(&mut m, pb, &common::fill(n * 3, (PSIZE - 0x47) as usize));
        let toks: Vec<&str> = p[1].split(' ').collect();
        let tree = toks.iter().find_map(|t| t.strip_prefix("tree:")).unwrap();
        common::faction_tree(&mut m, tree);
        put(&mut m, LOCS, &common::fill(n * 3 + 7, 0x1800));
        let mut mems = Vec::new();
        for t in &toks {
            if let Some(rest) = t.strip_prefix("m:") {
                let v: Vec<&str> = rest.split(':').collect();
                mems.push((hex(v[0]), hex(v[1])));
            } else if t.starts_with("text:") || t.starts_with("tree:") || t.starts_with("book:") {
            } else {
                let v: Vec<&str> = t.split(':').collect();
                let (a, w, x) = (hex(v[0]), v[1].parse::<u32>().unwrap(), hex(v[2]));
                match w {
                    1 => m.w8(a, x as u8),
                    2 => m.w16(a, x as u16),
                    _ => m.w32(a, x),
                }
            }
        }
        for i in 0..4u64 {
            put(&mut m, QITEMS + 0x20 * i as u32, &common::fill(n * 3 + 2 + i * 1_000_003, 0x13));
        }
        let text = toks.iter().find_map(|t| t.strip_prefix("text:")).unwrap();
        put(&mut m, TEXT, &unhex(text));
        put(&mut m, BOOK, &[0; 256 * 0x59]);
        let nbook = hex(toks.iter().find_map(|t| t.strip_prefix("book:")).unwrap());
        for i in 0..nbook {
            m.w8(BOOK + i * 0x59 + 0x49, i as u8);
        }
        for (fid, rank) in mems {
            let o = create_child(&mut m, player, 0, 0x20).unwrap();
            m.w8(o, 0xA);
            m.w16(o + 0x4A, fid as u16);
            m.w8(o + 0x47, rank as u8);
        }
        let (qa, qsize) = if let Some(f) = p[2].strip_prefix("file:") {
            // a real quest: the file with the loader's header
            let (name, num) = f.split_once(':').unwrap();
            let path = daggerfall::exe::Image::path().parent().unwrap().join("ARENA2").join(name);
            let mut b = std::fs::read(&path).unwrap();
            b[0..2].copy_from_slice(&(hex(num) as u16).to_le_bytes());
            let mut nm = name.as_bytes()[..8].to_vec();
            nm.resize(8, 0);
            b[6..14].copy_from_slice(&nm);
            put(&mut m, QR, &[0; QRSIZE as usize]);
            put(&mut m, QR, &b);
            (QR, QRSIZE)
        } else {
            put(&mut m, QB, &unhex(p[2]));
            (QB, QBSIZE)
        };
        let (script, aseq) = p[3].rsplit_once(' ').unwrap();
        let areas = if aseq == "-" { Vec::new() } else { aseq.split(',').map(hex).collect() };
        let answers = if script == "-" {
            Vec::new()
        } else {
            script.split(' ').map(|a| {
                let v: Vec<u32> = a.split(':').map(hex).collect();
                (v[0], v[1], v[2])
            }).collect()
        };
        let stales = if p[5] == "-" { Vec::new() } else { p[5].split(' ').map(hex).collect() };
        m.w32(SEED, hex(head[1]));
        let mut h = Rec { calls: Vec::new(), answers, areas, stales };
        let res = qinit::init(&mut m, &mut h, qa);
        let r: Vec<&str> = p[4].splitn(2, ' ').collect();
        if r[0] == "fault" {
            assert_eq!(res, None, "case {n}");
            cases += 1;
            continue;
        }
        let res = res.unwrap_or_else(|| panic!("case {n}: None; calls {:?}", h.calls));
        assert_eq!(format!("{res:x}"), r[0], "case {n}");
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, r.get(1).copied().unwrap_or("-"), "case {n}");
        let ds = [
            digest(&m, qa, qsize),
            digest(&m, pb, PSIZE - 0x47),
            digest(&m, QITEMS, 0x200),
            digest(&m, 0x18_8A40, 0x90),
            digest(&m, MSG, 0x80),
            digest(&m, 0x19_70C8, 0x20),
            digest(&m, LOCS, 0x1800),
            digest(&m, 0x17_8A10, 4),
            digest(&m, 0x1A_4A14, 4),
            digest(&m, 0x19_5B84, 4),
            digest(&m, 0x19_671C, 4),
            digest(&m, 0x19_9764, 4),
            digest(&m, 0x100_0000, m.dpmi_top - 0x100_0000),
        ]
        .join(" ");
        assert_eq!(format!("{ds} {:x}", m.r32(SEED)), p[6], "case {n}");
        cases += 1;
    }
    assert_eq!(cases, 620);
}
