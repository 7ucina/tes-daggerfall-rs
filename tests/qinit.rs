//! qinit.c's quest set-up 332F7 with its place, item, foe and record-object
//! initialisers, and the quest file loader 4BDB7 (and 4C242) on real
//! quests, against the original (harness/gen_qinit.py).
use daggerfall::archive::ArchiveHooks;
use daggerfall::creature::{CreatureHooks, MONSTER_BSA};
use daggerfall::disk;
use daggerfall::itemgen::ItemHooks;
use daggerfall::machine::Machine;
use daggerfall::monster::MonsterHooks;
use daggerfall::object::create_child;
use daggerfall::qcom::QcomHooks;
use daggerfall::qinit::{self, QinitHooks};
use daggerfall::quest;
use daggerfall::random::SEED;
mod common;
use common::hex;

const NAME_BUF: u32 = 0x3F_0000;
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
/// The region whose real locations 87F76 / 1E3D3 read (gen_qinit's).
const REGION: u32 = 17;

struct Rec {
    calls: Vec<String>,
    stales: Vec<u32>,
    answer: u32,
    /// aim blocks 3 and 4: gen_qinit's scripted 1E3D3 / 86397, B for an
    /// index of K - 1 modulo K (0: the real routines)
    script: u32,
    /// qcomload.txt: the terrain 20057 is QcomHooks' real default (the
    /// session has CLIMATE); qinit.txt answers gen_qinit's formula
    real_terrain: bool,
}

impl QcomHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if addr == 0x7_8566 {
            // qcom's Loader asks 78566's stale class word as a call
            return self.foe_stale(m);
        }
        let a: Vec<String> = args.iter().map(|v| format!("{v:x}")).collect();
        let (tag, ret) = match addr {
            // qcom's Loader passes the set-up's creature/item hooks on by
            // address (the same lines gen_qinit's stubs log)
            0x13_5D00 => ("T", Some(TEX)),
            0x13_5E39 => ("W", None),
            0xC_DC99 => ("X", None),
            0x6_2700 => ("A", None),
            0x6_14FB => ("E", None),
            0x4_D195 => ("O", None),
            0x6_0430 => ("M", None),
            0x6_077F => ("R", None),
            0x5_F75B => ("B", None),
            0x7_7960 => ("P", Some(1)),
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
    fn terrain(&mut self, m: &mut Machine, x: u32, z: u32) -> u32 {
        if self.real_terrain {
            return daggerfall::map::terrain_at(m, x, z);
        }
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

// the area hooks run the real 86397, 1E3D3 and 87F76 (their defaults)
// 1DD39's 1DC12 and C2D81 (regionworld stubs them: nothing, 0)
impl daggerfall::map::MapHooks for Rec {
    fn save_bits(&mut self, _: &mut Machine, _: u32) {}
    fn location_id(&mut self, _: &mut Machine, _: u32, _: u32) -> u32 {
        0
    }
}

impl QinitHooks for Rec {
    fn foe_stale(&mut self, _: &mut Machine) -> u32 {
        if self.stales.is_empty() { 0 } else { self.stales.remove(0) }
    }
    // aim blocks 3 and 4 (gen_qinit's area_index / area_go): location B
    // (LOCS+1000) for an index of K - 1 modulo K, else A (LOCS+800); the
    // area only cleared when let go
    fn area_index(&mut self, m: &mut Machine, area: u32, index: u32) -> Option<()> {
        if self.script == 0 {
            return daggerfall::area::town(m, self, area, index);
        }
        self.calls.push(format!("G {index:x}"));
        let k = self.script;
        let lst = LOCS + if index % k == k - 1 { 0x1000 } else { 0x800 };
        let count = m.r32(lst + 0x7FC);
        for (at, v) in [(4, count), (8, lst), (0xC, lst + 0x300), (0x10, lst + 0x400)] {
            m.w32(area + at, v);
        }
        Some(())
    }
    fn area_free(&mut self, m: &mut Machine, area: u32) -> Option<()> {
        if self.script == 0 {
            daggerfall::area::free(m, area);
        } else {
            put(m, area, &[0; 0x14]);
        }
        Some(())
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
    run("qinit.txt", 831);
}

/// qcom's quest loader: the interpreter 29958 on a quest of one type-8
/// action loading a real S quest, the set-up's area loads 87F76 / 1E3D3 /
/// 86397 real through qcom's Loader (gen_qcomload.py).
#[test]
fn qcom_loader() {
    run("qcomload.txt", 60);
}

fn run(file_name: &str, expect: usize) {
    if common::image().is_none() {
        return;
    }
    // gen_qinit's session: regionworld's (region 17's real locations),
    // then MONSTER.BSA and the class files
    let real_terrain = file_name == "qcomload.txt";
    let mut m = if real_terrain {
        // gen_qcomload's session also has the region tables (CLIMATE)
        common::RegionWorld::with_tables(REGION)
    } else {
        common::RegionWorld::new(REGION)
    }
    .unwrap()
    .pw
    .m;
    let files: Vec<String> =
        std::iter::once("MONSTER.BSA".to_string()).chain((0..19).map(|i| format!("CLASS{i:02}.CFG"))).collect();
    for f in &files {
        put(&mut m, NAME_BUF, &[f.as_bytes(), &[0]].concat());
        disk::add_file(&mut m, NAME_BUF);
    }
    put(&mut m, NAME_BUF, b"MONSTER.BSA\0");
    let bsa = daggerfall::archive::open(&mut m, NAME_BUF, 0, false).unwrap();
    m.w32(MONSTER_BSA, bsa);
    m.w32(0x19_5C44, MSG);
    let top = m.dpmi_top;
    let base = m.mem[0x1_0000..0x40_0000].to_vec();
    let arena = m.mem[0x100_0000..top as usize].to_vec();
    let dos = m.dos.clone();
    let (mut cases, mut hangs, mut bounds) = (0, 0, 0);
    for line in common::vectors(file_name).lines() {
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
        let mut file = p[2].split_once(':');
        if file.is_none() {
            put(&mut m, QB, &unhex(p[2]));
        }
        let qcom = file.and_then(|(via, b)| (via == "qcom").then_some(b));
        if let Some(b) = qcom {
            put(&mut m, QB, &unhex(b));
            file = None;
        }
        let r: Vec<&str> = p[4].splitn(2, ' ').collect();
        if r[0] == "hang" {
            // a spent budget that is no counted draw loop: result only
            hangs += 1;
            continue;
        }
        let stales = if p[5] == "-" { Vec::new() } else { p[5].split(' ').map(hex).collect() };
        let mut h = Rec { calls: Vec::new(), stales, answer: 0, script: match p[3] {
            "script" => 2,
            t => t.strip_prefix("script:").map_or(0, |k| k.parse().unwrap()),
        }, real_terrain };
        if let Some(reg) = p[3].strip_prefix("region:") {
            // aim block 2: the region changed by the real 1DD39 after the set-up
            m.w8(0x19_6268, hex(reg) as u8);
            daggerfall::map::load_region(&mut m, &mut h, hex(reg)).unwrap();
        }
        m.w32(SEED, hex(head[1]));
        let answer = ((hex(head[1]) >> 5) & 3 != 0) as u32;
        h.answer = answer;
        let (res, qa, qsize) = match file {
            None if qcom.is_some() => {
                // the interpreter returns nothing: 'ok' (0 here) or a stop
                (daggerfall::qcom::run(&mut m, &mut h, QB).map(|()| 0), QB, QBSIZE)
            }
            None => (qinit::init(&mut m, &mut h, QB), QB, QBSIZE),
            Some((via, name)) => {
                put(&mut m, NAME, &[name.as_bytes(), &[0]].concat());
                let qa = if via == "map" {
                    daggerfall::area::map_location(&mut m, &mut h, 0x3F_0100).map(|()| 0x3F_0100)
                } else if via == "starts" {
                    daggerfall::quests::load_starts(&mut m, &mut h).map(|()| 0)
                } else if via == "pick" {
                    put(&mut m, daggerfall::quests::PICKED, &[name.as_bytes(), &[0]].concat());
                    qinit::start_picked(&mut m, &mut h).map(|_| {
                        if h.calls.iter().any(|c| c.starts_with("L ")) { m.r32(0x19_9764) } else { 0 }
                    })
                } else {
                    qinit::load(&mut m, &mut h, NAME)
                };
                let size = match qa {
                    Some(_) if via == "map" => 0x14,
                    Some(q) if q != 0 => {
                        // the name as the case gives it (DOS names ignore case)
                        let dir = daggerfall::exe::Image::path().parent().unwrap().join("ARENA2");
                        let path = std::fs::read_dir(&dir)
                            .unwrap()
                            .map(|f| f.unwrap().path())
                            .find(|f| f.file_name().unwrap().to_str().unwrap().eq_ignore_ascii_case(name))
                            .unwrap();
                        std::fs::metadata(path).unwrap().len() as u32
                    }
                    _ => 0,
                };
                // (a fault leaves the generator's quest at its default; the
                // fatal box clears it)
                match qa {
                    Some(q) => (qa, q, size),
                    None if m.exit_code.is_none() => (None, QB, QBSIZE),
                    None => (None, 0, 0),
                }
            }
        };
        if r[0] == "fault" {
            // the calls and state up to the fault are compared below
            assert_eq!((res, m.exit_code), (None, None), "case {n}");
        } else if r[0] == "bound" {
            // a place fitting no location: the original draws for ever; both
            // stop at the run's 301st draw (area::DRAW_LIMIT), compared
            // like a fault line
            assert_eq!((res, m.exit_code), (None, None), "case {n}");
            assert!(m.bounded(), "case {n}: not stopped at the draw bound");
            bounds += 1;
        } else if r[0] == "exit" {
            // the fatal error box ended the game: the state is where it stopped
            assert_eq!((res, m.exit_code.take()), (None, Some(10)), "case {n}");
        } else if qcom.is_some() {
            assert_eq!(r[0], "ok", "case {n}");
            assert!(res.is_some(), "case {n}: None; calls {:?}", h.calls);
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
    assert_eq!(cases + hangs, expect);
    // places fitting no real location of region 17 (57 on the old scripted
    // two-location maps; now 'bound' lines, compared)
    eprintln!("qinit: {bounds} bound, {hangs} hang");
    assert!(hangs == 0, "{hangs} hangs");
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
