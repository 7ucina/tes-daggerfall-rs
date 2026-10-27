//! text.c's records (3D412, 3D9B1, 5A442) and what reads TEXT.RSC through
//! 4A6B5 - the quest lists q1..q12b, %n, 8BD50's named records - against
//! the original (harness/gen_textrsc.py).
use daggerfall::dos::{Dos, root_for};
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
use daggerfall::text::{self, TextHooks};
mod common;
use common::{fnv, hex};

const NAME: u32 = 0x3F_0000;
const DIRBUF: u32 = 0x34_0000;
const FONT: u32 = 0x35_0000;
const SRC: u32 = 0x30_0000;
const DST: u32 = 0x31_0000;
const QSTR: u32 = 0x32_0000;
const PLAYER: u32 = 0x33_0000;
const REC: u32 = 0x33_0400;
const ITEM: u32 = 0x33_0800;

struct Rec(Vec<String>);

impl TextHooks for Rec {
    fn quest_symbol(&mut self, m: &mut Machine, name: u32, _: u32, _: u32) -> Option<u32> {
        common::log(m, &mut self.0, format!("{name:x}"));
        Some(QSTR)
    }
    fn building_npc(&mut self, _: &mut Machine, _: u32) -> u32 {
        unreachable!()
    }
    fn error(&mut self, m: &mut Machine, msg: u32) {
        common::log(m, &mut self.0, format!("E:{msg:x}"));
    }
    /// 1664A, stubbed by the generator (tests/talk.rs has it): the quest text
    fn hint(&mut self, m: &mut Machine, alt: u32) -> Option<u32> {
        common::log(m, &mut self.0, format!("H:{alt:x}"));
        Some(QSTR)
    }
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn open(m: &mut Machine, name: &[u8]) -> u32 {
    put(m, NAME, name);
    daggerfall::clib::open(m, NAME, 0x200, 0)
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let image = m.mem[0x1_0000..0x1B_6000].to_vec();
    let top = m.dpmi_top;
    let arena = m.mem[0x100_0000..top as usize].to_vec();
    let root = img.path.as_deref().and_then(root_for);
    let (mut cases, mut kinds, mut unported) = (0, [0; 5], 0);
    for line in common::vectors("textrsc.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = p[0].split(' ').collect();
        m.mem[0x1_0000..0x1B_6000].copy_from_slice(&image);
        if m.dpmi_top > top {
            m.mem[top as usize..m.dpmi_top as usize].fill(0);
        }
        m.dpmi_top = top;
        m.mem[0x100_0000..top as usize].copy_from_slice(&arena);
        m.dos = Dos::new(root.clone());
        m.exit_code = None;
        m.mem[0..0x1_0000].fill(0);
        m.mem[DIRBUF as usize..DIRBUF as usize + 0x1_0000].fill(0);
        m.mem[DST as usize..DST as usize + 0x1000].fill(0);
        // the synthetic font (gen_textrsc.font)
        m.w32(0x12_DA74, FONT + 0x100);
        for i in -0x21i32..0xDF {
            m.w16((FONT + 0x100 + 6) as i32 as u32 + (4 * i) as u32, ((i * 7).rem_euclid(11) + 1) as u16);
        }
        m.w32(SEED, hex(a[3]));
        let text_fd = open(&mut m, b"ARENA2\\TEXT.RSC\0");
        m.w32(text::TEXT_RSC, text_fd);
        m.w32(text::DIRECTORY, DIRBUF);
        let g: Vec<&str> = p[2].split(' ').collect();
        m.w16(0x12_DA40, hex(g[0]) as u16);
        m.w16(0x12_DA48, hex(g[1]) as u16);
        m.w8(text::QUIET, hex(g[2]) as u8);
        let mut h = Rec(Vec::new());
        let res = match a[0] {
            "syn" | "real" => {
                let fd = if a[0] == "syn" {
                    let f = m.dos.create("\\DAGGER\\SYN.RSC").unwrap();
                    m.dos.write(f, &unhex(p[1])).unwrap();
                    m.dos.close(f).unwrap();
                    open(&mut m, b"SYN.RSC\0")
                } else {
                    text_fd
                };
                m.w32(text::RSC_HANDLE, fd);
                common::run(&mut m, |m| text::load_record(m, &mut h, hex(g[3]), hex(g[4]), hex(g[5])))
            }
            "t" => {
                m.w32(text::RSC_HANDLE, hex(g[3]));
                m.w16(0x19_5F5C, hex(g[4]) as u16);
                let ids = unhex(g[5]);
                for i in 0..0x24 {
                    m.w16(0x19_0BE4 + 4 * i as u32, u16::from_be_bytes([ids[2 * i], ids[2 * i + 1]]));
                }
                // the records %sub, %adj, %pp1 and %pp2 name
                for i in 0..4 {
                    m.w16(0x19_5DC6 + 2 * i as u32, u16::from_be_bytes([ids[2 * i], ids[2 * i + 1]]));
                }
                let id = |i: usize| u16::from_be_bytes([ids[2 * i], ids[2 * i + 1]]);
                m.w16(0x19_5F30, id(4) & 0x3F);
                m.w16(0x19_66AA, id(5));
                m.w8(0x19_66B2, (id(6) & 3) as u8);
                m.w32(0x19_5D34, (id(7) & 1) as u32);
                // the class's advancement bytes, and %mpw's item (gen_textrsc)
                let cls = m.r32(0x17_8A0A) + 5 * (id(4) & 0x3F) as u32;
                for j in 0..4u32 {
                    m.w8(cls + 0x20 + j, (id(8 + j as usize) as u32 + 0x11 * j) as u8);
                }
                put(&mut m, ITEM, &[0; 0x80]);
                m.w32(0x19_5A80, ITEM);
                m.w16(ITEM + 0x2A, 0x800);
                m.w16(ITEM + 0x69, id(12).wrapping_sub(0x21FC));
                put(&mut m, SRC, &[unhex(g[6]), vec![0]].concat());
                common::run(&mut m, |m| text::expand(m, &mut h, SRC, DST))
            }
            "into" => {
                m.w32(text::RSC_HANDLE, hex(g[3]));
                common::run(&mut m, |m| text::text_record_into(m, &mut h, hex(g[4]), 0x19_1400))
            }
            _ => {
                m.w32(text::RSC_HANDLE, hex(g[3]));
                let n: u64 = a[1].parse().unwrap();
                put(&mut m, PLAYER, &common::fill(n, 0x100));
                m.w32(0x19_5BE0, PLAYER);
                put(&mut m, REC, &common::fill(n + 1, 0x1A));
                m.w16(REC, hex(g[4]) as u16);
                common::run(&mut m, |m| daggerfall::names::building_name(m, &mut h, REC))
            }
        };
        kinds[["syn", "real", "t", "b", "into"].iter().position(|k| *k == a[0]).unwrap()] += 1;
        cases += 1;
        let r: Vec<&str> = p[3].split(' ').collect();
        if a[2] == "U" && res.is_none() {
            // the original ran a handler the port lacks
            unported += 1;
            continue;
        }
        match r[0] {
            // a scan that goes round forever: result only
            "hang" => {
                assert_eq!((res, m.exit_code), (None, None), "case {}", a[1]);
                continue;
            }
            // the scan that goes round forever, stopped where the port
            // gives up (its index back at 0): compared like a fault line
            "bound" => {
                assert_eq!((res, m.exit_code), (None, None), "case {}", a[1]);
                assert!(m.bounded() && !m.latched(), "the port must give up here, case {}", a[1]);
            }
            // a fault: compared like an ok line up to the faulting access
            "fault" => {
                assert_eq!((res, m.exit_code), (None, None), "case {}", a[1]);
                assert!(m.latched(), "a None that isn't a latched fault, case {}", a[1]);
            }
            // the fatal error box ended the game: the state is where it stopped
            "exit" => assert_eq!((res, m.exit_code), (None, Some(10)), "case {}", a[1]),
            _ => assert_eq!(res.map(|v| format!("{v:x}")).as_deref(), Some(r[0]), "case {} ({})", a[1], a[0]),
        }
        let calls = if h.0.is_empty() { "-".to_string() } else { h.0.join(";") };
        assert_eq!(calls, r[1], "case {}", a[1]);
        let got = format!(
            "{:08x} {:08x} {:08x} {:08x} {:08x} {:x}",
            fnv(&m.mem[0x17_0000..0x1B_4000]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
            fnv(&m.mem[0x19_0FE4..0x19_17E4]),
            fnv(&m.mem[DIRBUF as usize..DIRBUF as usize + 0x1_0000]),
            fnv(&m.mem[0..0x1_0000]),
            m.r32(SEED)
        );
        assert_eq!(got, r[2..].join(" "), "case {} ({})", a[1], a[0]);
    }
    assert!(kinds.iter().all(|&k| k > 0), "{kinds:?}");
    assert!(unported * 10 < cases, "{unported} of {cases} unported");
    // 1000 random, 40 aimed (gen_textrsc aim block 1), 200 of 4A82A (aim block 2)
    assert_eq!(cases, 1240);
}
