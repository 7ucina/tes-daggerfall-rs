//! What a journey would leave behind (3C6F1 with 3C610:
//! leftbehind::left_behind) against the original
//! (harness/gen_leftbehind.py).
use daggerfall::dos::{Dos, root_for};
use daggerfall::machine::{MEM_TOP, Machine};
use daggerfall::text::{self, TextHooks};
mod common;
use common::{fnv, hex};

const WORK: u32 = 0x28_0000;
const WROOT: u32 = 0x3A_0000;
const QSTR: u32 = 0x3F_0200;
const FONT: u32 = 0x35_0000;
const NAME: u32 = 0x3F_0000;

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
    m.w32(0x12_DA74, FONT + 0x100);
    for i in -0x21i32..0xDF {
        m.w16((FONT + 0x100 + 6) as i32 as u32 + (4 * i) as u32, ((i * 7).rem_euclid(11) + 1) as u16);
    }
    let low = m.mem[0..0x1_0000].to_vec();
    let image = m.mem[0x1_0000..0x1B_6000].to_vec();
    let stack = m.mem[0x3E_0000..0x40_0000].to_vec();
    let top = m.dpmi_top;
    let arena = m.mem[0x100_0000..top as usize].to_vec();
    let root = img.path.as_deref().and_then(root_for);
    let mut seen = std::collections::BTreeMap::new();
    for line in common::vectors("leftbehind.txt").lines() {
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
        put(&mut m, WORK, &common::fill(seed, 0x1_0000));
        put(&mut m, WROOT, &common::fill(seed + 1, 0x1000));
        put(&mut m, QSTR, b"Tom\0");
        put(&mut m, NAME, b"ARENA2\\TEXT.RSC\0");
        let fd = daggerfall::clib::open(&mut m, NAME, 0x200, 0);
        m.w32(text::TEXT_RSC, fd);
        m.w32(text::RSC_HANDLE, fd);
        m.w32(0x19_5AA0, WROOT);
        put(&mut m, MEM_TOP - 0x1_0000, &common::fill(seed + 3, 0x1_0000));
        for poke in p[1].split(' ') {
            let (at, b) = poke.split_once(':').unwrap();
            put(&mut m, hex(at), &unhex(b));
        }
        let mut h = Rec { log: Vec::new() };
        let r = common::run(&mut m, |m| daggerfall::leftbehind::left_behind(m, &mut h));
        let res = match (r, m.exit_code) {
            (Some(v), _) => format!("ok {v:x}"),
            (None, Some(c)) => format!("exit {c}"),
            (None, None) if m.bounded() => "bound".to_string(),
            (None, None) => "fault".to_string(),
        };
        let got = format!(
            "{} | {res} | {:x} {:x} {:x} | {:08x} {:08x} {:08x} {:08x}",
            if h.log.is_empty() { "-".to_string() } else { h.log.join(",") },
            m.r32(0x19_5B84),
            m.r8(0x19_62A2),
            m.r8(0x19_62A7),
            fnv(&m.mem[WORK as usize..WORK as usize + 0x1_0000]),
            fnv(&m.mem[WROOT as usize..WROOT as usize + 0x1000]),
            fnv(&[&m.mem[0x17_0000..0x1B_53D8], &m.mem[0x1B_5520..0x1B_6000]].concat()),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize])
        );
        assert_eq!(got, p[2..].join(" | "), "case {}", a[1]);
        *seen.entry(res.split(' ').next().unwrap().to_string()).or_insert(0) += 1;
    }
    eprintln!("{seen:?}");
    assert!(seen.len() >= 2, "{seen:?}");
}
