//! Magic items, artifacts and books against the original
//! (harness/gen_magicitem.py).
use daggerfall::exe::Image;
use daggerfall::machine::Machine;
use daggerfall::magicitem::{RealItems, artifact, book, magic_item};
use daggerfall::random::SEED;
mod common;
use common::hex;

const PLAYER: u32 = 0x30_2000;
const DUNGEON: u32 = 0x30_3000;
const ITEM: u32 = 0x30_4000;
const SBOOK: u32 = 0x30_8000;
const RBUF: u32 = 0x30_C000;
const NAME: u32 = 0x30_E000;
const DIRS_AREA: u32 = 0x30_F000;
const FILES_AREA: u32 = 0x30_F800;
const DGROUP: (usize, usize) = (0x17_0000, 0x4_6000);
const GLOBALS: [(usize, usize); 7] =
    [(0x19_0CF2, 1), (0x19_626D, 2), (0x19_5F28, 2), (0x19_62AB, 1), (0x18_8A40, 0x90), (0x19_03A4, 0x40), (0x1A_41F4, 0x60)];

/// The spell-cost hook, answering from the recorded calls.
struct Rec {
    calls: Vec<String>,
    answers: Vec<u32>,
    /// 60430's stale group words (category above 2), in call order
    stale: std::collections::VecDeque<u32>,
}

impl daggerfall::item::ItemHooks for Rec {
    fn spell_cost(&mut self, m: &mut Machine, spell: u32, caster: u32) -> u32 {
        let v = if self.answers.is_empty() { 0 } else { self.answers.remove(0) };
        common::log(m, &mut self.calls, format!("S {spell:x} {caster:x} {v:x}"));
        v
    }
    fn group_stale(&mut self, _: &mut Machine) -> Option<u32> {
        Some(self.stale.pop_front().expect("the port took more stale group words than the original"))
    }
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn session(img: &Image) -> (Machine, Vec<u8>) {
    let mut m = daggerfall::boot::boot(img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    put(&mut m, 0x19_17E4, b"c:\\dagger\\arena2\\\0");
    put(&mut m, 0x19_1834, b"d:\\dagger\\arena2\\\0");
    m.w32(0x1A_49FC, DIRS_AREA);
    m.w32(0x1A_49F8, DIRS_AREA);
    m.w32(0x1A_49F4, FILES_AREA);
    m.w32(0x1A_4A00, FILES_AREA);
    m.w32(0x1A_4A08, 0);
    put(&mut m, NAME, b"dummy\0");
    daggerfall::disk::add_dir(&mut m, NAME);
    let snap = m.mem[DGROUP.0..DGROUP.0 + DGROUP.1].to_vec();
    (m, snap)
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let (mut m, mut snap) = session(&img);
    let mut cases = 0;
    let mut faults = 0;
    for line in common::vectors("magicitem.txt").lines() {
        common::fresh_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = a[0].parse().unwrap();
        m.mem[DGROUP.0..DGROUP.0 + DGROUP.1].copy_from_slice(&snap);
        put(&mut m, PLAYER, &common::fill(n * 5, 0x200));
        put(&mut m, DUNGEON, &common::fill(n * 5 + 1, 0x40));
        put(&mut m, ITEM, &common::fill(n * 5 + 2, 0x80));
        put(&mut m, SBOOK, &common::fill(n * 5 + 3, 0x4000));
        put(&mut m, RBUF, &[0; 0x100]);
        // the table's records start as fill() before their fields are set:
        // the records' addresses come from the world entries at +20h
        for w in p[1].split(' ') {
            let f: Vec<&str> = w.split(':').collect();
            let (at, width, v) = (hex(f[0]), f[1].parse::<u32>().unwrap(), hex(f[2]));
            if (0x30_5000..0x30_8000).contains(&at) && (at - 0x30_5000) % 0x3E == 0x20 {
                let i = ((at - 0x30_5000) / 0x3E) as u64;
                put(&mut m, at - 0x20, &common::fill(n * 1000 + 50000 + i, 0x3E));
            }
            match width {
                1 => m.w8(at, v as u8),
                2 => m.w16(at, v as u16),
                _ => m.w32(at, v),
            }
        }
        m.w32(SEED, hex(a[3]));
        m.w32(0x1A_D404, 0);
        let answers: Vec<u32> = p[3]
            .split(" ; ")
            .filter(|c| c.starts_with("S "))
            .map(|c| hex(c.rsplit(' ').next().unwrap()))
            .collect();
        let stale = match p.get(5) {
            Some(f) => f.strip_prefix("stale ").unwrap().split(',').map(hex).collect(),
            None => std::collections::VecDeque::new(),
        };
        let mut h = RealItems(Rec { calls: Vec::new(), answers, stale });
        let which = hex(a[2]);
        // guarded as a whole: a stale group can send the item's list, or a
        // nested magic item, past memory, where the original faults
        let res = m
            .guard(|m| match a[1] {
                "magic" => magic_item(m, &mut h, ITEM, which),
                "artifact" => artifact(m, &mut h, ITEM, which),
                _ => book(m, ITEM, which),
            })
            .flatten();
        assert!(h.0.stale.is_empty(), "the port took fewer stale group words than the original: {line:.200}");
        let latched = m.latched();
        if p[2] == "hang" || (p[2] == "fault" && !latched) {
            // a hang, or a modelled stop: the result only
            assert_eq!(res, None, "{line:.200}");
            assert_eq!(m.exit_code, None, "the port ended the game where the original faulted");
            let s = session(&img);
            m = s.0;
            snap = s.1;
        } else {
            if p[2] == "fault" {
                // the calls and state up to the fault
                assert_eq!(res, None, "{line:.200}");
                assert_eq!(m.exit_code, None, "the port ended the game where the original faulted");
                faults += 1;
            } else {
                assert_eq!(res, Some(()), "{line:.200}");
            }
            let calls = if h.0.calls.is_empty() { "-".to_string() } else { h.0.calls.join(" ; ") };
            assert_eq!(calls, p[3], "calls: {line:.200}");
            let g: Vec<u8> = GLOBALS.iter().flat_map(|&(at, k)| m.mem[at..at + k].to_vec()).collect();
            let got = format!(
                "{:08x} {:08x} {:08x} {:x} {:x}",
                common::fnv(&m.mem[ITEM as usize..ITEM as usize + 0x80]),
                common::fnv(&g),
                common::fnv(&m.mem[RBUF as usize..RBUF as usize + 0x100]),
                m.r32(SEED),
                m.r32(0x1A_D404)
            );
            assert_eq!(got, p[4], "{line:.200}");
            if p[2] == "fault" {
                // a fresh session after a fault, as the generator's
                let s = session(&img);
                m = s.0;
                snap = s.1;
            }
        }
        cases += 1;
    }
    assert_eq!(cases, 3500);
    eprintln!("fault lines compared: {faults}");
    assert!(faults > 0, "no fault line latched");
}
