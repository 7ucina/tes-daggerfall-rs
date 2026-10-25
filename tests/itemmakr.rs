//! itemmakr.c's enchantment rules against the original
//! (harness/gen_itemmakr.py; case memory as its case_memory()).
use daggerfall::item::*;
use daggerfall::machine::Machine;
mod common;
use common::{fill, hex};

const BOOK: u32 = 0x31_0000;
const ITEM: u32 = 0x30_0000;
const SIDES: [i8; 6] = [-1, 0, 1, 2, -2, 0x7F];

struct Hooks {
    key: u32,
    calls: Vec<String>,
}

impl ItemHooks for Hooks {
    fn spell_cost(&mut self, _: &mut Machine, spell: u32, caster: u32) -> u32 {
        let v = ((spell ^ self.key).wrapping_mul(0x9E37_79B1)) >> 22;
        self.calls.push(format!("{spell:x} {caster:x}={v:x}"));
        v
    }
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn case_memory(m: &mut Machine, n: u64) {
    let mut book = fill(n * 5, 128 * 0x59);
    for i in 0..128 {
        let e = i * 0x59;
        if book[e + 0x2F] < 0x40 {
            book[e + 0x2F] = 0;
        }
        book[e + 0x49] %= 24;
    }
    let mut item = fill(n * 5 + 1, 0x80);
    for i in 0..10 {
        let t = (item[0x43 + 4 * i] % 18) as i16 - 1;
        let p = (item[0x45 + 4 * i] % 48) as u16;
        item[0x43 + 4 * i..0x45 + 4 * i].copy_from_slice(&t.to_le_bytes());
        item[0x45 + 4 * i..0x47 + 4 * i].copy_from_slice(&p.to_le_bytes());
    }
    let s = fill(n * 5 + 2, 64);
    let sides: Vec<i8> = (0..10).map(|i| SIDES[s[i] as usize % 6]).collect();
    let preset: Vec<u8> = (0..10).map(|i| (s[10 + i] < 0x30) as u8).collect();
    let mut pairs = Vec::new();
    for i in 0..10 {
        let t = (s[20 + i] % if sides[i] == 0 { 16 } else { 12 }) as i16 - 1;
        pairs.extend_from_slice(&t.to_le_bytes());
        pairs.extend_from_slice(&((s[40 + i] % 48) as u16).to_le_bytes());
    }
    put(m, BOOK, &book);
    put(m, ITEM, &item);
    put(m, SIDE, &sides.iter().map(|&x| x as u8).collect::<Vec<_>>());
    put(m, PRESET, &preset);
    put(m, PAIRS, &pairs);
    put(m, CASTER, &[0; 0x1B4]);
    m.w32(SPELLBOOK, BOOK);
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let mut cases = 0;
    for line in common::vectors("itemmakr.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = a[0].parse().unwrap();
        let x: Vec<u32> = a[1..].iter().map(|s| hex(s)).collect();
        let (v, prm, whole, t, kind, q, kind2) = (x[1], x[2] as u8, x[3] as u8, x[4] as i32, x[5] as i32, x[6] as i32, x[7] as i32);
        case_memory(&mut m, n);
        let mut h = Hooks { key: x[0], calls: Vec::new() };
        let out = [
            class_points(&mut m, &mut h, v, prm, whole),
            type_points(&mut m, &mut h, v, prm, whole, t),
            item_points(&mut m, &mut h, ITEM),
            selection_points(&mut m, &mut h),
            selection_gold(&mut m, &mut h),
            has_negative(&m, 0) as u32,
            has_negative(&m, 6) as u32,
            clashes(&mut m, kind, q) as u32,
            has_all(&mut m, kind2) as u32,
        ];
        let got: Vec<String> = out.iter().map(|o| format!("{o:x}")).collect();
        assert_eq!(got.join(" "), p[1], "case {n}");
        assert_eq!(h.calls.join(" ; "), p[2], "calls, case {n}");
        let sel = [&m.mem[SIDE as usize..SIDE as usize + 10], &m.mem[PRESET as usize..PRESET as usize + 10], &m.mem[PAIRS as usize..PAIRS as usize + 40]].concat();
        let rest = [&m.mem[ITEM as usize..ITEM as usize + 0x80], &m.mem[BOOK as usize..BOOK as usize + 128 * 0x59]].concat();
        let dig = [common::fnv(&sel), common::fnv(&m.mem[CASTER as usize..CASTER as usize + 0x1B4]), common::fnv(&rest)];
        let dig: Vec<String> = dig.iter().map(|d| format!("{d:08x}")).collect();
        assert_eq!(dig.join(" "), p[3], "digests, case {n}");
        cases += 1;
    }
    assert_eq!(cases, 4000);
}
