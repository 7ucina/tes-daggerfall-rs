//! A shelf's stock (5EE0C, 5F0E8) against the original
//! (harness/gen_stock.py): each case on a pool-backed world restored
//! first, with the player, a camera object and a shelf object made in
//! the generator's order.
use daggerfall::itemgen::{self, ItemHooks};
use daggerfall::machine::Machine;
mod common;
use common::{hex, PoolWorld};

struct Rec(Vec<String>);

impl ItemHooks for Rec {
    fn magic_item(&mut self, _: &mut Machine, item: u32, arg: u32) {
        self.0.push(format!("MAG {item:x} {arg:x}"));
    }
    fn artifact(&mut self, _: &mut Machine, item: u32, arg: u32) {
        self.0.push(format!("ART {item:x} {arg:x}"));
    }
    fn book(&mut self, _: &mut Machine, item: u32, kind: u32) {
        self.0.push(format!("BOOK {item:x} {kind:x}"));
    }
}

#[test]
fn matches_original() {
    let Some(mut pw) = PoolWorld::new() else { return };
    let mut seen = std::collections::BTreeMap::new();
    for line in common::vectors("stock.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let (op, kind, q) = (head[2], hex(head[3]), hex(head[4]));
        let s: Vec<u32> = p[1].split(' ').map(hex).collect();
        pw.restore();
        pw.player();
        let player = pw.m.r32(0x19_5BE0);
        pw.m.w16(player + 0x40, s[0] as u16);
        pw.m.w8(0x19_40D7, s[1] as u8);
        let world = pw.m.r32(common::WORLD);
        pw.m.w32(world + 0x1F, s[3] << 16 | 0x1234);
        let cam = pw.child(world, 0x60);
        pw.m.w32(cam + 7, s[4]);
        pw.m.w32(cam + 0xB, s[5]);
        pw.m.w32(cam + 0xF, s[6]);
        pw.m.w32(0x19_5AA4, cam);
        let shelf = pw.child(world, 0x60);
        pw.m.w32(daggerfall::random::SEED, s[2]);
        // the aimed block's writes: 'w ADDR HEX' entries
        if let Some(w) = p.get(5) {
            let t: Vec<&str> = w.split(' ').collect();
            for c in t.chunks(3) {
                let at = hex(c[1]) as usize;
                let b: Vec<u8> = (0..c[2].len() / 2).map(|i| u8::from_str_radix(&c[2][2 * i..2 * i + 2], 16).unwrap()).collect();
                pw.m.mem[at..at + b.len()].copy_from_slice(&b);
            }
        }
        let mut h = Rec(Vec::new());
        let m = &mut pw.m;
        let r = m
            .guard(|m| match op {
                "shelf" => itemgen::stock_shelf(m, &mut h, shelf, kind, q),
                _ => itemgen::stock_books(m, &mut h, shelf, q),
            })
            .flatten();
        let res = match r {
            Some(()) => "ok",
            None if m.exit_code == Some(10) => {
                h.0.push("X".to_string());
                "exit"
            }
            None => "fault",
        };
        *seen.entry(format!("{op} {res}")).or_insert(0) += 1;
        let calls = if h.0.is_empty() { "-".to_string() } else { h.0.join(" ; ") };
        assert_eq!(res, p[2], "result: {line:.300}");
        assert_eq!(calls, p[3], "calls: {line:.300}");
        // the state, up to the fault on a fault line
        assert_eq!(pw.digests(), p[4], "digests: {line:.300}");
    }
    eprintln!("{seen:?}");
    assert!(seen.values().sum::<i32>() >= 1800);
}
