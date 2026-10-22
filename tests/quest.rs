//! The quest symbol lookup against the original (harness/gen_quest.py).
use daggerfall::machine::Machine;
use daggerfall::quest::{QuestHooks, symbol};
use daggerfall::random::SEED;
use daggerfall::text::TextHooks;
mod common;
use common::hex;

const NAME: u32 = 0x3F_0000;
const FILES_AREA: u32 = 0x36_0000;
const DIRS_AREA: u32 = 0x36_8000;
const Q: u32 = 0x30_0000;
const OBJS: u32 = 0x31_0000;
const KINDREC: u32 = 0x33_0000;
const FAC0: u32 = 0x34_0000;
const FAC1: u32 = 0x34_0100;
const OBJSIZE: usize = 0x300;
const NOBJ: u64 = 12;
const DGROUP: (usize, usize) = (0x17_0000, 0x4_6000);
const REGIONS: [(u32, usize); 5] =
    [(0x19_0FE4, 0x100), (0x19_0B44, 0x100), (0x19_03A4, 0x100), (0x18_8A40, 0x90), (0x19_6280, 0x20)];

struct Rec(Vec<String>);

impl TextHooks for Rec {
    fn quest_symbol(&mut self, m: &mut Machine, name: u32, kind: u32, other: u32) -> Option<u32> {
        symbol(m, self, name, kind, other)
    }
    fn building_npc(&mut self, _: &mut Machine, building: u32) -> u32 {
        self.0.push(format!("K {building:x} 0"));
        0
    }
}

impl QuestHooks for Rec {
    fn building_kind(&mut self, _: &mut Machine, kind: u32) -> u32 {
        self.0.push(format!("B {kind:x} {KINDREC:x}"));
        KINDREC
    }
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn session(img: &daggerfall::exe::Image) -> (Machine, Vec<u8>) {
    let mut m = daggerfall::boot::boot(img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    put(&mut m, 0x19_17E4, b"c:\\dagger\\arena2\\\0");
    put(&mut m, 0x19_1834, b"d:\\dagger\\arena2\\\0");
    m.w32(0x1A_49FC, DIRS_AREA);
    m.w32(0x1A_49F8, DIRS_AREA);
    m.w32(0x1A_49F4, FILES_AREA);
    m.w32(0x1A_4A00, FILES_AREA);
    m.w32(0x1A_4A08, 0);
    put(&mut m, NAME, b"NAMEGEN.DAT\0");
    daggerfall::disk::add_file(&mut m, NAME);
    put(&mut m, NAME, b"dummy\0");
    daggerfall::disk::add_dir(&mut m, NAME);
    let snap = m.mem[DGROUP.0..DGROUP.0 + DGROUP.1].to_vec();
    (m, snap)
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let (mut m, mut snap) = session(&img);
    let (mut cases, mut compared) = (0, 0);
    for line in include_str!("vectors/quest.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = head[0].parse().unwrap();
        m.mem[DGROUP.0..DGROUP.0 + DGROUP.1].copy_from_slice(&snap);
        for (a, sz) in REGIONS {
            m.mem[a as usize..a as usize + sz].fill(0);
        }
        for (f, id, kind) in [(FAC0, 0x10u16, 4u8), (FAC1, 0x11, 1)] {
            m.mem[f as usize..f as usize + 0x5C].fill(0);
            m.w8(f, kind);
            put(&mut m, f + 3, format!("Fac{id:x}\0").as_bytes());
            m.w16(f + 0x21, id);
        }
        m.w32(FAC0 + 0x50, FAC1);
        m.w32(0x19_672C, FAC0);
        m.mem[KINDREC as usize..KINDREC as usize + 0x20].fill(0);
        put(&mut m, KINDREC + 9, b"Kind\0");
        let a: Vec<u32> = p[1].split(' ').map(hex).collect();
        let blk = unhex(p[2]);
        put(&mut m, Q, &blk);
        m.w32(daggerfall::quest::CURRENT, a[4]);
        for k in 0..NOBJ {
            let o = OBJS + (OBJSIZE as u32) * k as u32;
            put(&mut m, o, &common::fill(n * 16 + k, OBJSIZE));
        }
        for o in p[3].split(' ').filter(|s| !s.is_empty()) {
            let f: Vec<u32> = o.split(':').map(hex).collect();
            let v = f[2].to_le_bytes();
            put(&mut m, f[0], &v[..f[1] as usize]);
        }
        m.w32(SEED, hex(head[2]));
        let mut h = Rec(Vec::new());
        let got = symbol(&mut m, &mut h, a[0], a[1], a[2]);
        let r: Vec<&str> = p[4].split(' ').collect();
        if r[0] == "fault" {
            assert_eq!(got, None, "{line:.120}");
            let s = session(&img);
            let _ = &s;
            m = s.0;
            snap = s.1;
        } else if got.is_none() && head[1] == "U" {
            // the expander reached a %code the port lacks
        } else {
            let res = got.unwrap_or_else(|| panic!("None: {line:.160}"));
            let text: Vec<u8> = if res < 0x200_0000 - 256 {
                m.mem[res as usize..res as usize + 256].iter().take_while(|&&b| b != 0).copied().collect()
            } else {
                Vec::new()
            };
            assert_eq!(
                format!("{res:x} {:x} {:08x}", text.len(), common::fnv(&text)),
                format!("{} {} {}", r[0], r[1], r[2]),
                "{line:.160}"
            );
            let mut ds: Vec<String> = REGIONS
                .iter()
                .map(|&(a, sz)| format!("{:08x}", common::fnv(&m.mem[a as usize..a as usize + sz])))
                .collect();
            ds.push(format!("{:08x}", common::fnv(&m.mem[Q as usize..Q as usize + blk.len()])));
            assert_eq!(ds.join(" "), r[3..9].join(" "), "{line:.160}");
            assert_eq!(m.r32(SEED), hex(r[9]), "seed: {line:.160}");
            let calls = if h.0.is_empty() { "-".to_string() } else { h.0.join(" ; ") };
            assert_eq!(calls, p[5], "{line:.160}");
            compared += 1;
        }
        cases += 1;
    }
    assert_eq!(cases, 3000);
    assert!(compared > 2600, "{compared}");
}
