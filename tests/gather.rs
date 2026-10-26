//! The logbook's entries gathered (6ABA8, with the copy page's 6AD60:
//! logbook::gather) against the original (harness/gen_gather.py).
use daggerfall::dos::{Dos, root_for};
use daggerfall::logbook::{self, GatherHooks};
use daggerfall::machine::Machine;
use daggerfall::text::TextHooks;
mod common;
use common::{fnv, hex};

const WORK: u32 = 0x28_0000;
const PLAYER: u32 = 0x3A_0000;
const QROOT: u32 = 0x3B_0000;
const QSTR: u32 = 0x3F_0200;
const NAME: u32 = 0x3F_0000;
const WORKN: usize = 0x4E20 + 0x88C0;
const HD: &[u8] = b"c:\\dagger\\arena2\\\0";
const CD: &[u8] = b"d:\\dagger\\arena2\\\0";

struct Rec {
    log: Vec<String>,
}

impl TextHooks for Rec {
    fn quest_symbol(&mut self, m: &mut Machine, name: u32, kind: u32, other: u32) -> Option<u32> {
        common::log(m, &mut self.log, format!("Q {name:x} {kind:x} {other:x}"));
        Some(QSTR)
    }
    fn building_npc(&mut self, m: &mut Machine, building: u32) -> u32 {
        common::log(m, &mut self.log, format!("B {building:x}"));
        0
    }
    fn error(&mut self, m: &mut Machine, msg: u32) {
        common::log(m, &mut self.log, format!("E {msg:x}"));
    }
}

impl daggerfall::archive::ArchiveHooks for Rec {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        TextHooks::error(self, m, msg);
    }
}

impl GatherHooks for Rec {
    fn load_into(&mut self, m: &mut Machine, name: u32, dest: u32) -> Option<u32> {
        daggerfall::disk::load_file(m, self, name, dest)
    }
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    put(&mut m, 0x19_17E4, HD);
    put(&mut m, 0x19_1834, CD);
    let low = m.mem[0..0x1_0000].to_vec();
    let image = m.mem[0x1_0000..0x1B_6000].to_vec();
    let stack = m.mem[0x3E_0000..0x40_0000].to_vec();
    let top = m.dpmi_top;
    let arena = m.mem[0x100_0000..top as usize].to_vec();
    let root = img.path.as_deref().and_then(root_for);
    let mut seen = std::collections::BTreeMap::new();
    for line in common::vectors("gather.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = p[0].split(' ').collect();
        m.mem[0..0x1_0000].copy_from_slice(&low);
        m.mem[0x1_0000..0x1B_6000].copy_from_slice(&image);
        m.mem[0x3E_0000..0x40_0000].copy_from_slice(&stack);
        if m.dpmi_top > top {
            m.mem[top as usize..m.dpmi_top as usize].fill(0);
        }
        m.dpmi_top = top;
        m.mem[0x100_0000..top as usize].copy_from_slice(&arena);
        m.dos = Dos::new(root.clone());
        m.exit_code = None;
        let seed = hex(a[2]) as u64;
        put(&mut m, WORK, &common::fill(seed, WORKN));
        put(&mut m, PLAYER, &common::fill(seed + 1, 0x900));
        put(&mut m, QROOT, &common::fill(seed + 2, 0x800));
        put(&mut m, QSTR, b"Tom\0");
        put(&mut m, NAME, b"ARENA2\\TEXT.RSC\0");
        let fd = daggerfall::clib::open(&mut m, NAME, 0x200, 0);
        m.w32(daggerfall::text::TEXT_RSC, fd);
        m.w32(0x19_5C44, WORK);
        m.w32(0x19_59B0, PLAYER);
        m.w32(0x19_5A00, QROOT);
        for poke in p[1].split(' ') {
            let (at, b) = poke.split_once(':').unwrap();
            put(&mut m, hex(at), &unhex(b));
        }
        if a[3] != "-" {
            let f = m.dos.create("c:\\dagger\\arena2\\copyfile.dat").unwrap();
            m.dos.write(f, &unhex(a[3])).unwrap();
            m.dos.close(f).unwrap();
        }
        let mut h = Rec { log: Vec::new() };
        let r = common::run(&mut m, |m| logbook::gather(m, &mut h));
        let res = match (r, m.exit_code) {
            (Some(_), _) => "ok".to_string(),
            (None, Some(c)) => format!("exit {c}"),
            (None, None) if m.bounded() => "bound".to_string(),
            (None, None) => "fault".to_string(),
        };
        let got = format!(
            "{} | {res} | {:x} | {:08x} {:08x} {:08x} {:08x}",
            if h.log.is_empty() { "-".to_string() } else { h.log.join(",") },
            m.r32(logbook::COUNT),
            fnv(&m.mem[WORK as usize + 0x4E20..WORK as usize + WORKN]),
            fnv(&m.mem[PLAYER as usize..PLAYER as usize + 0x900]),
            fnv(&m.mem[QSTR as usize..QSTR as usize + 0x10]),
            fnv(&[&m.mem[0x17_0000..0x1B_53D8], &m.mem[0x1B_5520..0x1B_6000]].concat())
        );
        assert_eq!(got, p[2..].join(" | "), "case {}", a[1]);
        *seen.entry(res.split(' ').next().unwrap().to_string()).or_insert(0) += 1;
    }
    eprintln!("{seen:?}");
    assert!(seen.len() >= 3, "{seen:?}");
}
