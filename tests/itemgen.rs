//! equip.c item making against the original (harness/gen_itemgen.py).
use daggerfall::itemgen::*;
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
mod common;
use common::hex;

const PLAYER: u32 = 0x30_2000;
const DUNGEON: u32 = 0x30_3000;
const ITEM: u32 = 0x30_4000;
const GLOBALS: [(u32, usize); 5] = [(0x19_0CF2, 1), (0x19_626D, 2), (0x19_5F28, 2), (0x19_62AB, 1), (0x18_8A40, 0x90)];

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

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let (mut cases, mut nones, mut hangs) = (0, 0, 0);
    for line in common::vectors("itemgen.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let i: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = i[0].parse().unwrap();
        let args: Vec<u32> = i[2..i.len() - 3].iter().map(|s| hex(s)).collect();
        let (seed, loc, forced) = (hex(i[i.len() - 3]), hex(i[i.len() - 2]), hex(i[i.len() - 1]));
        let mut player = common::fill(n * 3, 0x200);
        for kv in p[1].split(' ') {
            let (k, v) = kv.split_once('=').unwrap();
            player[hex(k) as usize] = hex(v) as u8;
        }
        put(&mut m, PLAYER, &player);
        put(&mut m, DUNGEON, &common::fill(n * 3 + 1, 0x40));
        put(&mut m, ITEM, &common::fill(n * 3 + 2, 0x80));
        for (a, k) in GLOBALS {
            m.mem[a as usize..a as usize + k].fill(0);
        }
        m.w32(0x19_5BE0, PLAYER);
        m.w32(0x19_5A9C, DUNGEON);
        m.w8(0x17_89FA, loc as u8);
        m.w8(0x19_62AB, forced as u8);
        m.w32(SEED, seed);
        let mut h = Rec(Vec::new());
        let got = match i[1] {
            "make" => make_item(&mut m, &mut h, args[0], args[1], args[2], args[3]),
            "range" => item_in_range(&mut m, &mut h, args[0], args[1], args[2], args[3]),
            "random" => random_item(&mut m, &mut h, args[0], args[1]),
            "kind" => item_of_kind(&mut m, &mut h, args[0], args[1], args[2]),
            o => panic!("{o}"),
        };
        // the original's error report (a template past the table) or a
        // fault: the port stops there
        // a walk that never ends in the original (result only; the
        // line shares its case number with the next case)
        if p[2] == "hang" {
            assert_eq!((got, m.exit_code), (None, None), "{line}");
            hangs += 1;
            continue;
        }
        if p[2] == "fault" || p[2] == "exit" {
            assert_eq!(got, None, "{line}");
            let want = if p[2] == "exit" { Some(10) } else { None };
            assert_eq!(m.exit_code.take(), want, "{line}");
            nones += 1;
            cases += 1;
            continue;
        }
        assert_eq!(got, Some(()), "{line}");
        assert_eq!(h.0.join(" ; "), p[3], "{line}");
        let g: Vec<u8> = GLOBALS.iter().flat_map(|&(a, k)| m.mem[a as usize..a as usize + k].to_vec()).collect();
        let want: Vec<&str> = p[4].split(' ').collect();
        let item = &m.mem[ITEM as usize..ITEM as usize + 0x80];
        assert_eq!(format!("{:08x}", common::fnv(item)), want[0], "item: {line}");
        assert_eq!(format!("{:08x}", common::fnv(&g)), want[1], "globals: {line}");
        assert_eq!(m.r32(SEED), hex(want[2]), "seed: {line}");
        cases += 1;
    }
    assert_eq!(cases, 6000);
    assert!(nones > 0);
    // none at seed 1: the material walk always ends (218 of the 256
    // bytes from 186591h are nonzero and r is at most 256)
    let _ = hangs;
}
