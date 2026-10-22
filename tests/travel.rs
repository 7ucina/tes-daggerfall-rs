//! travel.c rules against the original (harness/gen_travel.py).
use daggerfall::machine::Machine;
use daggerfall::travel::*;
mod common;
use common::{fill, hex};
use std::collections::VecDeque;

const PLY: u32 = 0x30_0000;
const CLS: u32 = 0x30_1000;
const OBJS: u32 = 0x30_2000;
const POS: u32 = 0x30_3000;
const LOCS: u32 = 0x30_4000;
const NAMES: u32 = 0x30_5000;
const QUERY: u32 = 0x30_6000;
const SCREEN: u32 = 0x31_0000;
const ITEM: u32 = 0x32_0000;
const DG: (usize, usize) = (0x17_0000, 0x4_6000);
const ARENA: (usize, usize) = (0x100_0000, 0x2_0000);
const WATCH: [(u32, usize); 7] = [
    (PLY, 0x300),
    (CLS, 0x40),
    (0x19_0CE0, 0x90),
    (0x1A_A660, 0x50),
    (0x17_8A0E, 2),
    (0x18_8A40, 0x90),
    (ARENA.0 as u32, ARENA.1),
];

struct Rec {
    calls: Vec<String>,
    terrain: u32,
    item: VecDeque<u32>,
    member: VecDeque<u32>,
    afford: VecDeque<u32>,
}

impl TravelHooks for Rec {
    fn terrain(&mut self, _: &mut Machine, x: u32, z: u32) -> u32 {
        self.terrain += 1;
        ((x >> 12) ^ (z >> 11)) % 9
    }
    fn terrain_here(&mut self, _: &mut Machine) {
        self.calls.push("H".into());
    }
    fn pass_time(&mut self, _: &mut Machine, minutes: u32) {
        self.calls.push(format!("T {minutes:x}"));
    }
    fn find_item(&mut self, _: &mut Machine, kind: u32) -> u32 {
        let v = self.item.pop_front().unwrap_or(0);
        self.calls.push(format!("I {kind:x} {v:x}"));
        v
    }
    fn membership(&mut self, _: &mut Machine, kind: u32) -> u32 {
        let v = self.member.pop_front().unwrap_or(0);
        self.calls.push(format!("M {kind:x} {v:x}"));
        v
    }
    fn can_afford(&mut self, _: &mut Machine, gold: u32) -> u32 {
        let v = self.afford.pop_front().unwrap_or(0);
        self.calls.push(format!("A {gold:x} {v:x}"));
        v
    }
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

/// gen_travel.inventory from its spec "kind:group:sub:nest,...".
fn inventory(m: &mut Machine, n: u64, spec: &str) {
    put(m, OBJS, &[0; 0x1000]);
    m.w32(PLAYER_OBJECT, OBJS);
    let items: Vec<(u32, bool)> = if spec == "-" {
        vec![]
    } else {
        spec.split(',')
            .enumerate()
            .map(|(k, it)| {
                let f: Vec<u32> = it.split(':').map(hex).collect();
                let o = OBJS + 0x100 * (k as u32 + 1);
                put(m, o, &fill(n * 16 + 8 + k as u64, 0x80));
                m.w8(o, f[0] as u8);
                m.w32(o + 0x37, 0);
                m.w32(o + 0x3F, 0);
                m.w16(o + 0x47 + 0x20, f[1] as u16);
                m.w16(o + 0x47 + 0x22, f[2] as u16);
                (o, f[3] == 1)
            })
            .collect()
    };
    let mut first = 0;
    for (k, &(o, nest)) in items.iter().enumerate() {
        if nest {
            let parent = items[k - 1].0;
            let c = m.r32(parent + 0x3F);
            m.w32(o + 0x37, c);
            m.w32(parent + 0x3F, o);
        } else {
            m.w32(o + 0x37, first);
            first = o;
        }
    }
    m.w32(OBJS + 0x3F, first);
}

/// gen_travel.locations from "mapflags;name:flag,...".
fn locations(m: &mut Machine, n: u64, spec: &str) {
    let (mf, list) = spec.split_once(';').unwrap();
    let items: Vec<&str> = if list == "-" { vec![] } else { list.split(',').collect() };
    m.w32(LOCATION_COUNT, items.len() as u32);
    m.w32(LOCATIONS, LOCS);
    m.w32(LOCATION_NAMES, NAMES);
    put(m, LOCS, &fill(n * 16 + 3, 0x11 * 12));
    put(m, NAMES, &[0; 0x20 * 12]);
    for (i, it) in items.iter().enumerate() {
        let (w, f) = it.split_once(':').unwrap();
        let mut name = unhex(w);
        name.push(0);
        put(m, NAMES + 0x20 * i as u32 + 4, &name);
        m.w8(LOCS + 0x11 * i as u32 + 7, hex(f) as u8);
    }
    m.w8(MAP_FLAGS, hex(mf) as u8);
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let snap: Vec<(usize, Vec<u8>)> =
        [DG, ARENA].iter().map(|&(a, n)| (a, m.mem[a..a + n].to_vec())).collect();
    let mut cases = 0;
    for line in include_str!("vectors/travel.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = a[1].parse().unwrap();
        for (at, b) in &snap {
            m.mem[*at..*at + b.len()].copy_from_slice(b);
        }
        // common()
        let o: Vec<&str> = p[1].split(' ').collect();
        let v = |i: usize| hex(o[i]);
        put(&mut m, PLY, &fill(n * 16, 0x300));
        put(&mut m, CLS, &fill(n * 16 + 1, 0x40));
        m.w32(PLAYER, PLY);
        m.w32(CLASS, CLS);
        inventory(&mut m, n, o[16]);
        m.w16(OPTIONS, v(0) as u16);
        m.w32(PLY + 0x78, v(1));
        m.w8(AT_SEA, v(2) as u8);
        m.w32(SPEED, v(3));
        m.w32(SEA_PIXELS, v(4));
        m.w32(JOURNEY, v(5));
        m.w8(0x19_0CE8, v(6) as u8);
        m.w16(0x12_AC04, v(7) as u16);
        m.w16(0x12_AC06, v(8) as u16);
        m.w8(0x1A_A6A6, v(9) as u8);
        m.w32(0x1A_A698, v(10));
        m.w32(0x14_3550, SCREEN);
        put(&mut m, SCREEN, &fill(n * 16 + 2, 0xFA00));
        m.w8(ITEM, v(11) as u8);
        let mut h = Rec {
            calls: Vec::new(),
            terrain: 0,
            item: VecDeque::from([v(12)]),
            member: VecDeque::from([v(13), v(14)]),
            afford: VecDeque::from([v(15)]),
        };
        let res = match a[0] {
            "cost" => pixel_cost(&mut m, &mut h, hex(a[2]), hex(a[3])),
            "transport" => {
                find_transport(&mut m);
                0
            }
            "time" => {
                let c: Vec<u32> = a[2..7].iter().map(|s| hex(s)).collect();
                travel_time(&mut m, &mut h, c[0], c[1], c[2], c[3], c[4])
            }
            "fare" => journey_fare(&mut m, &mut h),
            "plan" => {
                locations(&mut m, n, a[5]);
                m.w32(SELECTED, hex(a[2]));
                m.w32(POSITION, POS);
                put(&mut m, POS, &fill(n * 16 + 4, 0x20));
                m.w32(POS + 7, hex(a[3]));
                m.w32(POS + 0xF, hex(a[4]));
                plan_journey(&mut m, &mut h);
                0
            }
            _ => {
                locations(&mut m, n, a[3]);
                let mut q = if a[2] == "-" { vec![] } else { unhex(a[2]) };
                q.push(0);
                put(&mut m, QUERY, &q);
                find_location(&mut m, QUERY)
            }
        };
        let r: Vec<&str> = p[2].split(' ').collect();
        if !matches!(a[0], "transport" | "plan") {
            assert_eq!(res, hex(r[0]), "result: {line:.200}");
        }
        assert_eq!(h.terrain, r[1].parse::<u32>().unwrap(), "terrain calls: {line:.200}");
        let calls = if h.calls.is_empty() { "-".into() } else { h.calls.join(" ; ") };
        assert_eq!(calls, p[3], "calls: {line:.200}");
        let ds: Vec<String> = WATCH
            .iter()
            .map(|&(at, k)| format!("{:08x}", common::fnv(&m.mem[at as usize..at as usize + k])))
            .collect();
        assert_eq!(ds.join(" "), p[4], "memory: {line:.200}");
        cases += 1;
    }
    assert_eq!(cases, 4000);
}
