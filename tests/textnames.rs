//! The expander's name handlers and the building names 8BD50 against the
//! original (harness/gen_textnames.py): one session, DGROUP restored per
//! case, a fresh session after each fault.
use daggerfall::disk;
use daggerfall::exe::Image;
use daggerfall::machine::Machine;
use daggerfall::names::building_name;
use daggerfall::random::SEED;
use daggerfall::text::{TextHooks, expand};
mod common;
use common::hex;

const NAME_BUF: u32 = 0x3F_0000;
const FILES_AREA: u32 = 0x36_0000;
const DIRS_AREA: u32 = 0x36_8000;
const SRC: u32 = 0x30_0000;
const DST: u32 = 0x31_0000;
const QSTR: u32 = 0x32_0000;
const BUFS: u32 = 0x33_0000;
const FAC0: u32 = 0x34_0000;
const FAC1: u32 = 0x34_0100;
const OBJ: u32 = 0x34_0200;
const REC: u32 = 0x34_0400;
const TOWN: u32 = 0x34_0500;
const NPC: u32 = 0x34_0800;
const DGROUP: (usize, usize) = (0x17_0000, 0x4_6000);
const REGIONS: [(u32, usize); 5] =
    [(0x19_0FE4, 0x100), (0x19_0B44, 0x100), (0x19_03A4, 0x100), (0x1A_9A08, 0x98), (0x18_8A40, 0x90)];

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn session(img: &Image) -> (Machine, Vec<u8>) {
    let mut m = daggerfall::boot::boot(img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    put(&mut m, disk::HD_PATH, b"c:\\dagger\\arena2\\\0");
    put(&mut m, disk::CD_PATH, b"d:\\dagger\\arena2\\\0");
    m.w32(disk::DIRS_END, DIRS_AREA);
    m.w32(disk::DIRS, DIRS_AREA);
    m.w32(disk::FILES_END, FILES_AREA);
    m.w32(disk::FILES, FILES_AREA);
    m.w32(disk::FILE_COUNT, 0);
    put(&mut m, NAME_BUF, b"NAMEGEN.DAT\0");
    disk::add_file(&mut m, NAME_BUF);
    put(&mut m, NAME_BUF, b"dummy\0");
    disk::add_dir(&mut m, NAME_BUF);
    let snap = m.mem[DGROUP.0..DGROUP.0 + DGROUP.1].to_vec();
    (m, snap)
}

struct Rec {
    keeper: Vec<String>,
    quest: Vec<String>,
    answer: u32,
}

impl TextHooks for Rec {
    fn quest_symbol(&mut self, _: &mut Machine, name: u32, kind: u32, other: u32) -> Option<u32> {
        self.quest.push(format!("{name:x},{kind:x},{other:x}"));
        Some(QSTR)
    }
    fn building_npc(&mut self, _: &mut Machine, building: u32) -> u32 {
        self.keeper.push(format!("{building:x}"));
        self.answer
    }
}

/// gen_textnames.world: the same writes in the same order.
fn world(m: &mut Machine, n: u64, over: &[u32]) -> u32 {
    for k in 0..8u64 {
        put(m, BUFS + 0x400 * k as u32, &common::fill(n * 8 + k, 0x400));
    }
    let mut it = over.iter().copied();
    let mut set = |m: &mut Machine, at: u32, w: u8| {
        let v = it.next().unwrap();
        match w {
            1 => m.w8(at, v as u8),
            2 => m.w16(at, v as u16),
            _ => m.w32(at, v),
        }
    };
    set(m, 0x19_5BE0, 4);
    for i in 0..9 {
        set(m, BUFS + i, 1);
    }
    set(m, BUFS + 0x43, 1);
    set(m, BUFS + 0x74, 4);
    set(m, 0x19_5AA0, 4);
    put(m, OBJ, &[0; 0x100]);
    for (a, w) in [(0x19_0C78, 1), (0x19_6267, 1), (0x19_6268, 1), (0x19_40D7, 1), (0x19_5A84, 4), (0x19_5F5C, 2)] {
        set(m, a, w);
    }
    for k in 0..3 {
        set(m, 0x19_0CD4 + 4 * k, 4);
        set(m, 0x19_0D20 + k, 1);
    }
    set(m, 0x19_0D1F, 1);
    for (a, w) in [(0x19_671C, 4), (0x19_670C, 4)] {
        set(m, a, w);
    }
    put(m, FAC0, &common::fill(n + 7000, 0x5C));
    put(m, FAC1, &common::fill(n + 9000, 0x5C));
    for (a, w) in [(FAC0, 1), (FAC0 + 0x54, 4), (FAC1, 1), (FAC0 + 0x21, 2), (FAC1 + 0x21, 2), (FAC0 + 0x50, 4),
                   (FAC1 + 0x50, 4), (FAC1 + 0x54, 4), (0x19_672C, 4), (0x19_5B30, 4)] {
        set(m, a, w);
    }
    put(m, NPC, &common::fill(n + 5000, 0x100));
    for (a, w) in [(0x19_5D50, 4), (NPC, 1), (NPC + 0x47, 2), (NPC + 0x33, 4)] {
        set(m, a, w);
    }
    put(m, REC, &common::fill(n + 3000, 0x1A));
    for (a, w) in [(REC, 2), (REC + 0x12, 2), (REC + 0x14, 4), (REC + 0x18, 1), (0x19_5A9C, 4), (0x19_5D28, 4),
                   (BUFS + 0x1000 - 0x40 + 0x12, 4), (0x19_5AC4, 4), (BUFS + 0x1400 + 0x1F, 4),
                   (0x19_5BDC, 4)] {
        set(m, a, w);
    }
    put(m, TOWN, &[0; 0x40]);
    set(m, TOWN + 0x29, 2);
    set(m, TOWN + 0x2B, 4);
    // %brd and %dnc's low memory (4A8B6 gives 0)
    set(m, 0x1B, 2);
    set(m, 0x1F, 4);
    // the building-kind table 504D8 reads (empty at boot)
    set(m, 0x19_5C90, 4);
    for i in 0..6 {
        set(m, 0x19_18D4 + 0x28 * i, 2);
        set(m, 0x19_18D4 + 0x28 * i + 6, 1);
    }
    let answer = over[over.len() - 3];
    let (a, b) = (over[over.len() - 2], over[over.len() - 1]);
    m.w32(0x19_0BE4, a);
    m.w32(0x19_5BF4, b);
    answer
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let (mut m, mut snap) = session(&img);
    let (mut cases, mut compared) = (0, 0);
    for line in common::vectors("textnames.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = head[1].parse().unwrap();
        m.mem[DGROUP.0..DGROUP.0 + DGROUP.1].copy_from_slice(&snap);
        let over: Vec<u32> = p[2].split(' ').map(hex).collect();
        let answer = world(&mut m, n, &over);
        if p[5] != "-" {
            common::faction_tree(&mut m, p[5]);
        }
        m.w32(SEED, hex(head[3]));
        put(&mut m, DST, &[0; 0x400]);
        for (a, k) in REGIONS {
            if a != 0x1A_9A08 {
                m.mem[a as usize..a as usize + k].fill(0);
            }
        }
        m.w32(0x19_0BE4, over[over.len() - 2]); // %qdt's clock lies in 190B44's buffer
        let mut h = Rec { keeper: Vec::new(), quest: Vec::new(), answer };
        let (got, out) = if head[0] == "b" || head[0] == "h" {
            let r = if head[0] == "h" {
                daggerfall::text::code_handler(&mut m, &mut h, hex(p[1]))
            } else {
                building_name(&mut m, &mut h, hex(p[1]))
            };
            let out = r.filter(|&r| r >= 1000).map(|r| {
                let s = &m.mem[r as usize..r as usize + 0x100];
                s[..s.iter().position(|&c| c == 0).unwrap_or(0x100)].to_vec()
            });
            (r, out.unwrap_or_default())
        } else {
            let t: Vec<u8> = (0..p[1].len() / 2).map(|i| u8::from_str_radix(&p[1][2 * i..2 * i + 2], 16).unwrap()).collect();
            put(&mut m, SRC, &[t.as_slice(), &[0]].concat());
            let r = expand(&mut m, &mut h, SRC, DST);
            let out = r.filter(|&r| (DST..DST + 0x400).contains(&r)).map(|r| m.mem[DST as usize..r as usize].to_vec());
            (r, out.unwrap_or_default())
        };
        let want: Vec<&str> = p[3].split(' ').collect();
        if want[0] == "fault" {
            assert_eq!(got, None, "the original faults: {line}");
            assert_eq!(m.exit_code, None, "the port ended the game where the original faulted: {line:.200}");
            // the state and calls at the fault (no text came out)
            let mut ds: Vec<String> = vec!["fault".into(), "0".into(), format!("{:08x}", common::fnv(&[]))];
            for (a, k) in REGIONS {
                ds.push(format!("{:08x}", common::fnv(&m.mem[a as usize..a as usize + k])));
            }
            ds.push(format!("{:x}", m.r32(SEED)));
            ds.push(format!("{:x}", m.r32(0x19_972C)));
            assert_eq!(ds.join(" "), want.join(" "), "state at the fault: {line}");
            let calls: Vec<String> = h.keeper.iter().chain(h.quest.iter()).cloned().collect();
            let calls = if calls.is_empty() { "-".to_string() } else { calls.join(";") };
            assert_eq!(calls, p[4], "calls up to the fault: {line}");
            (m, snap) = session(&img);
        } else if want[0] == "exit" {
            // the fatal error box: a handler gave no text (a fresh session, as the generator)
            assert_eq!((got, m.exit_code), (None, Some(10)), "{line:.200}");
            (m, snap) = session(&img);
        } else if got.is_none() {
            assert_eq!(m.exit_code, None, "the port ended the game where the original carried on: {line:.200}");
            assert_eq!(head[2], "U", "None where the original ran only ported handlers: {line}");
        } else {
            let mut ds: Vec<String> = vec![format!("{:x}", got.unwrap()), format!("{:x}", out.len()),
                                           format!("{:08x}", common::fnv(&out))];
            for (a, k) in REGIONS {
                ds.push(format!("{:08x}", common::fnv(&m.mem[a as usize..a as usize + k])));
            }
            ds.push(format!("{:x}", m.r32(SEED)));
            ds.push(format!("{:x}", m.r32(0x19_972C)));
            assert_eq!(ds.join(" "), want.join(" "), "{line}");
            let calls: Vec<String> = h.keeper.into_iter().chain(h.quest).collect();
            let calls = if calls.is_empty() { "-".to_string() } else { calls.join(";") };
            assert_eq!(calls, p[4], "{line}");
            compared += 1;
        }
        cases += 1;
    }
    assert_eq!(cases, 2500);
    assert!(compared > 2000, "only {compared} compared");
}
