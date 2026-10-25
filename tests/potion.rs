//! potions.c against the original (harness/gen_potion.py).
use daggerfall::itemgen::ItemHooks;
use daggerfall::machine::Machine;
use daggerfall::potion::*;
use daggerfall::random::SEED;
mod common;
use common::{fill, fnv, hex};

const PLAYER: u32 = 0x30_2000;
const DUNGEON: u32 = 0x30_3000;
const IDS: u32 = 0x30_5000;
const RAR: u32 = 0x30_5010;
const OUT: u32 = 0x30_5020;
const REC: u32 = 0x30_6000;
const SORT: u32 = 0x30_7000;
const OBJS: u32 = 0x30_8000;
const HOLDER: u32 = 0x30_9000;
const NODES: u32 = 0x30_A000;
const NODE: u32 = 0x80;
const GLOBALS: [(u32, usize); 9] = [
    (0x19_0CF2, 1),
    (0x19_626D, 2),
    (0x19_5F28, 2),
    (0x19_62AB, 1),
    (0x18_8A40, 0x90),
    (0x1A_9B8C, 0x864),
    (0x19_5B84, 4),
    (0x19_0BE4, 0x200),
    (0x19_0DE4, 0x200),
];

struct Rec(Vec<String>);

impl ItemHooks for Rec {
    fn magic_item(&mut self, _: &mut Machine, item: u32, arg: u32) {
        self.0.push(format!("M {item:x} {arg:x}"));
    }
    fn artifact(&mut self, _: &mut Machine, item: u32, arg: u32) {
        self.0.push(format!("A {item:x} {arg:x}"));
    }
    fn book(&mut self, _: &mut Machine, item: u32, kind: u32) {
        self.0.push(format!("B {item:x} {kind:x}"));
    }
}

impl RecipeHooks for Rec {
    fn notice(&mut self, _: &mut Machine, text: u32, arg: u32) {
        self.0.push(format!("N {text:x} {arg:x}"));
    }
    fn show(&mut self, _: &mut Machine, recipe: u32) {
        self.0.push(format!("S {recipe:x}"));
    }
    fn list(&mut self, _: &mut Machine, names: u32) {
        self.0.push(format!("L {names:x}"));
    }
    fn sound(&mut self, _: &mut Machine, sound: u32, source: u32, volume: u32) {
        self.0.push(format!("D {sound:x} {source:x} {volume:x}"));
    }
}

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
}

fn bytes(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

/// gen_potion.tree: nodes "kind.f15.w1.w2.b78.next.child".
fn tree(m: &mut Machine, n: u64, spec: &[&str]) -> u32 {
    let addr = |i: &str| if i == "-" { 0 } else { NODES + hex(i) * NODE };
    let nodes: Vec<Vec<&str>> = spec.iter().map(|s| s.split('.').collect()).collect();
    for (i, f) in nodes.iter().enumerate() {
        let a = NODES + i as u32 * NODE;
        put(m, a, &fill(n * 4 + 2 + i as u64 * 7, NODE as usize));
        m.w8(a, hex(f[0]) as u8);
        m.w16(a + 0x15, hex(f[1]) as u16);
        m.w16(a + 0x47 + 0x2A, hex(f[2]) as u16);
        m.w16(a + 0x67, hex(f[2]) as u16);
        m.w16(a + 0x69, hex(f[3]) as u16);
        m.w8(a + 0x78, hex(f[4]) as u8);
        m.w32(a + 0x37, addr(f[5]));
        m.w32(a + 0x3F, addr(f[6]));
    }
    // the first top-level node: one no other node links to
    let linked: Vec<u32> = nodes.iter().flat_map(|f| [f[5], f[6]]).filter(|x| *x != "-").map(hex).collect();
    (0..nodes.len() as u32).find(|i| !linked.contains(i)).map_or(0, |i| NODES + i * NODE)
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let mut cases = 0;
    for line in common::vectors("potion.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = head[1].parse().unwrap();
        put(&mut m, PLAYER, &fill(n * 4, 0x200));
        put(&mut m, DUNGEON, &fill(n * 4 + 1, 0x40));
        m.w32(0x19_5BE0, PLAYER);
        m.w32(0x19_5A9C, DUNGEON);
        for (a, k) in GLOBALS {
            m.mem[a as usize..a as usize + k].fill(0);
        }
        m.w8(0x17_89FA, hex(head[3]) as u8);
        m.w32(SEED, hex(head[2]));
        let a: Vec<&str> = p[1].split(' ').collect();
        let mut h = Rec(Vec::new());
        let res = match head[0] {
            "match" => {
                put(&mut m, IDS, &bytes(a[1]));
                put(&mut m, RAR, &bytes(a[2]));
                let got = recipe_match(&mut m, &mut h, RECIPES + hex(a[0]) * 0x6D, IDS, RAR, OUT).unwrap();
                format!("{got:x} {:x}", m.r32(OUT))
            }
            "custom" => {
                m.w16(CHOSEN_COUNT, hex(a[0]) as u16);
                put(&mut m, EFFECT, &bytes(a[1]));
                put(&mut m, RARITY, &bytes(a[2]));
                put(&mut m, EFFECT2, &bytes(a[3]));
                put(&mut m, REC, &fill(n * 4 + 3, 0x80));
                let got = custom(&mut m, REC).unwrap();
                format!("{got:x} {:08x}", fnv(&m.mem[REC as usize..REC as usize + 0x80]))
            }
            "sort" => {
                for i in 0..3 {
                    put(&mut m, SORT + 0x10 * i, &bytes(a[1 + i as usize]));
                }
                let got = sort3(&mut m, SORT, SORT + 0x10, SORT + 0x20, hex(a[0]));
                format!("{got:x} {:08x}", fnv(&m.mem[SORT as usize..SORT as usize + 0x30]))
            }
            "chosen" => {
                for (i, s) in a[2..].iter().enumerate() {
                    if *s != "-" {
                        let o = OBJS + i as u32 * 0x100;
                        put(&mut m, o, &fill(n * 4 + 3 + i as u64, 0x100));
                        let (g, k) = s.split_once('.').unwrap();
                        m.w16(o + 0x47 + 0x20, hex(g) as u16);
                        m.w16(o + 0x47 + 0x22, hex(k) as u16);
                        m.w32(CHOSEN + 4 * i as u32, o);
                    }
                }
                format!("{:x}", chosen(&m, hex(a[0]), hex(a[1])))
            }
            "choose" => {
                for i in 0..hex(a[0]) {
                    m.w32(CHOSEN + 4 * i, 0x30_FF00);
                }
                for (i, s) in a[2..].iter().enumerate() {
                    let o = OBJS + i as u32 * 0x100;
                    put(&mut m, o, &fill(n * 4 + 3 + i as u64, 0x100));
                    let (g, k) = s.split_once('.').unwrap();
                    m.w16(o + 0x67, hex(g) as u16);
                    m.w16(o + 0x69, hex(k) as u16);
                    m.w32(OFFERED + 4 * i as u32, o);
                }
                choose(&mut m, &mut h, hex(a[1])).unwrap();
                "ok".into()
            }
            "scroll" => {
                m.w32(FIRST_SHOWN, hex(a[1]));
                m.w32(OFFERED_COUNT, hex(a[2]));
                if a[0] == "up" { scroll_up(&mut m) } else { scroll_down(&mut m) }
                "ok".into()
            }
            "has" | "recipes" => {
                put(&mut m, HOLDER, &fill(n * 4 + 3, 0x80));
                let spec: Vec<&str> = if a[1] == "-" { vec![] } else { a[1..].to_vec() };
                let first = tree(&mut m, n, &spec);
                m.w32(HOLDER + 0x3F, first);
                if head[0] == "has" {
                    m.w32(0x19_59E4, HOLDER);
                    m.w32(OFFERED_COUNT, hex(a[0]));
                    format!("{:x}", has_ingredients(&mut m))
                } else {
                    m.w32(0x19_5AA0, HOLDER);
                    m.w32(0x19_5AA4, hex(a[0]));
                    recipe_list(&mut m, &mut h);
                    "ok".into()
                }
            }
            o => panic!("{o}"),
        };
        assert_eq!(res, p[2], "{line}");
        let calls = if h.0.is_empty() { "-".to_string() } else { h.0.join(" ; ") };
        assert_eq!(calls, p[3], "{line}");
        let mut ds: Vec<String> = GLOBALS.iter().map(|&(a, k)| format!("{:08x}", fnv(&m.mem[a as usize..a as usize + k]))).collect();
        ds.push(format!("{:08x}", fnv(&m.mem[PLAYER as usize..PLAYER as usize + 0x200])));
        ds.push(format!("{:x}", m.r32(SEED)));
        assert_eq!(ds.join(" "), p[4], "{line}");
        cases += 1;
    }
    assert_eq!(cases, 4000);
}
