//! qinit.c's quest set-up 332F7 with its place, item, foe and record-object
//! initialisers, and the quest file loader 4BDB7 (and 4C242) on real
//! quests, against the original (harness/gen_qinit.py).
use daggerfall::archive::ArchiveHooks;
use daggerfall::creature::{CreatureHooks, MONSTER_BSA};
use daggerfall::disk;
use daggerfall::itemgen::ItemHooks;
use daggerfall::machine::Machine;
use daggerfall::monster::MonsterHooks;
use daggerfall::object::{create_child, init};
use daggerfall::qcom::QcomHooks;
use daggerfall::qinit::{self, QinitHooks};
use daggerfall::quest;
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
const NAME: u32 = 0x3F_0000;
const LOG: u32 = 0x3B_0000;
const MAPL: u32 = 0x3B_1000;

struct Rec {
    calls: Vec<String>,
    areas: Vec<u32>,
    stales: Vec<u32>,
    answer: u32,
}

impl QcomHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let a: Vec<String> = args.iter().map(|v| format!("{v:x}")).collect();
        let (tag, ret) = match addr {
            0x2_001F => ("H2", None),
            0x5_1DCF => ("Y", Some(self.answer)),
            0xA_0040 => ("Z", None),
            0x4_FF2E => ("Q", None),
            0x7_DE23 => {
                m.w8(0x19_6274, 8);
                m.w8(0x19_6271, if self.answer != 0 { 1 } else { 2 });
                ("U", None)
            }
            0x7_CD98 => ("C", None),
            0x3_F358 => ("D", None),
            0x8_1425 => ("I", None),
            0xC_DD81 => {
                m.w8(0x19_6274, 0);
                ("N", None)
            }
            0x3_EDF4 => ("M3", None),
            0x4_A748 => {
                // the quest message (gen_qinit's stub writes the same text)
                let t = format!("Q{:x} news\0", args[1] & 0xFFFF);
                m.mem[0x19_0FE4..0x19_0FE4 + t.len()].copy_from_slice(t.as_bytes());
                ("L", None)
            }
            0x3_F09F => ("S", None),
            0x4_5E45 => ("V", Some(0)),
            0x5_0069 => ("Err", None),
            _ => panic!("unexpected call {addr:x}"),
        };
        let mut parts = vec![tag.to_string()];
        parts.extend(a);
        if let Some(v) = ret {
            parts.push(format!("{v:x}"));
        }
        self.calls.push(parts.join(" "));
        ret.unwrap_or(0)
    }
    fn terrain(&mut self, _: &mut Machine, x: u32, z: u32) -> u32 {
        // gen_qinit.py writes this answer as code over 20057
        ((x >> 12) ^ (z >> 11)) % 9
    }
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
    fn place(&mut self, _: &mut Machine, creature: u32) -> u32 {
        self.calls.push(format!("P {creature:x} 60 12c 1"));
        1
    }
}

impl Rec {
    fn next_area(&mut self) -> u32 {
        if self.areas.is_empty() { 0 } else { self.areas.remove(0) }
    }
}

/// The scripted location `i` into `area` (as 87F76 / 1E3D3 would).
fn fill_area(m: &mut Machine, area: u32, i: u32) {
    let base = LOCS + 0x800 * (i + 1);
    m.w16(area, 0x40 + i as u16);
    m.w32(area + 4, m.r32(base + 0x7FC));
    m.w32(area + 8, base);
    m.w32(area + 0xC, base + 0x300);
    m.w32(area + 0x10, base + 0x400);
}

impl QinitHooks for Rec {
    fn area_free(&mut self, _: &mut Machine, area: u32) {
        self.calls.push(format!("F {area:x}"));
    }
    fn area_load(&mut self, m: &mut Machine, area: u32, region: u32, location: u32, kind: u32) {
        let i = self.next_area();
        self.calls.push(format!("G {area:x} {region:x} {location:x} {kind:x} {i:x}"));
        fill_area(m, area, i);
    }
    fn area_index(&mut self, m: &mut Machine, area: u32, index: u32) {
        let i = self.next_area();
        self.calls.push(format!("H {area:x} {index:x} {i:x}"));
        fill_area(m, area, i);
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
    let (mut cases, mut hangs) = (0, 0);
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
        put(&mut m, MAPL, &common::fill(n * 3 + 9, 0x400));
        put(&mut m, LOG, &common::fill(n * 3 + 10, 0x300));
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
            m.w32(QITEMS + 0x20 * i as u32 + 0xB, 0);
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
        // a real quest by name (through the loader), or a synthetic block
        let file = p[2].split_once(':');
        if file.is_none() {
            put(&mut m, QB, &unhex(p[2]));
        }
        let r: Vec<&str> = p[4].splitn(2, ' ').collect();
        if r[0] == "hang" {
            // a place fitting no location: the original draws locations
            // forever, and so would the port
            hangs += 1;
            continue;
        }
        let areas = if p[3] == "-" { Vec::new() } else { p[3].split(',').map(hex).collect() };
        let stales = if p[5] == "-" { Vec::new() } else { p[5].split(' ').map(hex).collect() };
        m.w32(SEED, hex(head[1]));
        let answer = ((hex(head[1]) >> 5) & 3 != 0) as u32;
        let mut h = Rec { calls: Vec::new(), areas, stales, answer };
        let (res, qa, qsize) = match file {
            None => (qinit::init(&mut m, &mut h, QB), QB, QBSIZE),
            Some((via, name)) => {
                put(&mut m, NAME, &[name.as_bytes(), &[0]].concat());
                let qa = if via == "pick" {
                    put(&mut m, daggerfall::quests::PICKED, &[name.as_bytes(), &[0]].concat());
                    qinit::start_picked(&mut m, &mut h).map(|_| {
                        if h.calls.iter().any(|c| c.starts_with("L ")) { m.r32(0x19_9764) } else { 0 }
                    })
                } else {
                    qinit::load(&mut m, &mut h, NAME)
                };
                let size = match qa {
                    Some(q) if q != 0 => {
                        let path = daggerfall::exe::Image::path().parent().unwrap().join("ARENA2").join(name);
                        std::fs::metadata(path).unwrap().len() as u32
                    }
                    _ => 0,
                };
                (qa, qa.unwrap_or(0), size)
            }
        };
        if r[0] == "fault" {
            assert_eq!(res, None, "case {n}");
            cases += 1;
            continue;
        }
        if r[0] == "exit" {
            // the fatal error box ended the game: the state is where it stopped
            assert_eq!((res, m.exit_code.take()), (None, Some(10)), "case {n}");
        } else {
            let res = res.unwrap_or_else(|| panic!("case {n}: None; calls {:?}", h.calls));
            assert_eq!(format!("{res:x}"), r[0], "case {n}");
        }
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
            digest(&m, LOG, 0x300),
            digest(&m, 0x19_61F5, 13),
            digest(&m, 0x19_5D00, 4),
            digest(&m, 0x19_976C, 4),
            digest(&m, 0x19_5F68, 2),
            digest(&m, 0x100_0000, m.dpmi_top - 0x100_0000),
        ]
        .join(" ");
        assert_eq!(format!("{ds} {:x}", m.r32(SEED)), p[6], "case {n}");
        if p[7] != "-" {
            swizzle(&mut m, qa, qsize, p[7], n);
        }
        cases += 1;
    }
    assert_eq!(cases + hangs, 664);
    assert!(hangs < 62, "{hangs} hangs");
}

/// The save's quest data swizzle (2BC80 to ids, 2BCCF back) on the quest
/// just set up, alone under the quests' parent (as harness/gen_qinit.py's
/// `swizzle`): 'id' flips bits of the block's number first, 'del' deletes
/// a child of the quest maps in between. A fault's state is not compared.
fn swizzle(m: &mut Machine, qa: u32, qsize: u32, line: &str, n: impl std::fmt::Display) {
    let t: Vec<&str> = line.split(' ').collect();
    let (obj, root) = (qa - 0x47, m.r32(0x19_5A00));
    m.w8(obj, 0xE);
    m.w32(root + 0x3F, obj);
    m.w32(obj + 0x37, 0);
    if let Some(flip) = t[0].strip_prefix("id") {
        m.w16(qa, m.r16(qa) ^ hex(flip) as u16);
    }
    let mut at = 1;
    for save in [true, false] {
        if !save && t[0] == "del" {
            let j: i32 = t[at].parse().unwrap();
            at += 1;
            let mut kids = Vec::new();
            let mut o = m.r32(m.r32(0x19_59A8) + 0x3F);
            while o != 0 {
                kids.push(o);
                o = m.r32(o + 0x37);
            }
            if j >= 0 {
                daggerfall::object::delete_tree(m, kids[j as usize]).unwrap();
            }
        }
        let mut calls = Vec::new();
        let res = quest::swizzle_all(m, &mut |_, msg| calls.push(format!("Err:{msg:x}")), root, save);
        let got = match res {
            Some(()) => "ok",
            None if m.exit_code.take() == Some(10) => "exit",
            None => "fault",
        };
        let calls = if calls.is_empty() { "-".to_string() } else { calls.join(",") };
        let ds = if got == "fault" {
            "- - -".to_string()
        } else {
            let arena = m.dpmi_top - 0x100_0000;
            format!("{} {} {}", digest(m, qa, qsize), digest(m, 0x1A_9B14, 8), digest(m, 0x100_0000, arena))
        };
        assert_eq!(format!("{got} {calls} {ds}"), t[at..at + 5].join(" "), "case {n}, swizzle {save}");
        at += 5;
        if got != "ok" {
            break;
        }
    }
}
