//! qmisc.c's accessors and item-list slots against the original
//! (harness/gen_questmisc.py). The slot routines' EAX on return is a
//! leftover nobody reads; only the list is compared for them.
use daggerfall::quest::{item_slot_free, item_slot_replace, item_slots_end, record, section};
mod common;
use common::hex;

const Q: u32 = 0x30_0000;
const LIST: u32 = 0x19_5A14;
const SIZES: u32 = 0x19_9788;

fn put(m: &mut daggerfall::machine::Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let mut cases = 0;
    for line in common::vectors("questmisc.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = head[1].parse().unwrap();
        let a: Vec<u32> = head[2..].iter().map(|s| hex(s)).collect();
        put(&mut m, Q, &common::fill(n * 2, 0x40));
        put(&mut m, SIZES, &common::fill(n * 2 + 1, 0x20));
        let before: Vec<u8> = (0..p[2].len()).step_by(2).map(|i| u8::from_str_radix(&p[2][i..i + 2], 16).unwrap()).collect();
        put(&mut m, LIST, &before);
        match head[0] {
            "section" => assert_eq!(section(&m, Q, a[0]), hex(p[1]), "{line}"),
            "record" => assert_eq!(record(&m, Q, a[0], a[1]), hex(p[1]), "{line}"),
            "free" => item_slot_free(&mut m, a[0]),
            "replace" => item_slot_replace(&mut m, a[0], a[1]),
            _ => item_slots_end(&mut m, a[0]),
        }
        let list = &m.mem[LIST as usize..LIST as usize + 100];
        assert_eq!(format!("{:08x}", common::fnv(list)), p[3], "{line:.100}");
        cases += 1;
    }
    assert_eq!(cases, 4000);
}
