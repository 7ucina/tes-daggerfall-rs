//! bank.c against the original (harness/gen_bank.py).
use daggerfall::bank::*;
use daggerfall::machine::Machine;
mod common;
use common::hex;

const ACC: u32 = 0x30_0000;
const TOWN: u32 = 0x30_2000;
const REGIONS: [(u32, usize); 3] = [(ACC, 0x40), (0x30_0100, 0x100), (TOWN, 0x40)];

struct Script {
    answers: Vec<u32>,
    calls: Vec<String>,
}

impl Script {
    fn answer(&mut self) -> u32 {
        if self.answers.is_empty() { 0 } else { self.answers.remove(0) }
    }
}

impl BankHooks for Script {
    fn message(&mut self, _: &mut Machine, id: u32, wait: u32) {
        self.calls.push(format!("M {id:x} {wait:x}"));
    }
    fn notice(&mut self, _: &mut Machine, text: u32, wait: u32) {
        self.calls.push(format!("N {text:x} {wait:x}"));
    }
    fn ask_amount(&mut self, _: &mut Machine) -> u32 {
        let v = self.answer();
        self.calls.push(format!("A {v:x}"));
        v
    }
    fn confirm(&mut self, _: &mut Machine, id: u32) -> u32 {
        let v = self.answer();
        self.calls.push(format!("C {id:x} {v:x}"));
        v
    }
    fn load_model(&mut self, _: &mut Machine, id: u32) -> u32 {
        let v = self.answer();
        self.calls.push(format!("S {id:x} {v:x}"));
        v
    }
}

fn set(m: &mut Machine, key: &str, v: u32) {
    let a = hex(&key[1..]);
    match &key[..1] {
        "b" => m.w8(a, v as u8),
        "w" => m.w16(a, v as u16),
        _ => m.w32(a, v),
    }
}

#[test]
fn matches_original() {
    let Some(mut pw) = common::PoolWorld::new() else { return };
    let (mut cases, mut made, mut cashed) = (0, 0, 0);
    for line in common::vectors("bank.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let (op, n) = p[0].split_once(' ').unwrap();
        let n: u64 = n.parse().unwrap();
        pw.restore();
        let player = pw.player();
        let m = &mut pw.m;
        for (k, &(a, size)) in REGIONS.iter().enumerate() {
            m.mem[a as usize..a as usize + size].copy_from_slice(&common::fill(n * 16 + k as u64, size));
        }
        m.mem[0x1A_3F00..0x1A_4200].copy_from_slice(&common::fill(n * 16 + 6, 0x300));
        m.mem[0x18_8A40..0x18_8AD0].fill(0);
        for kv in p[1].split(' ') {
            let (k, v) = kv.split_once('=').unwrap();
            if k == "t" {
                continue;
            }
            if k == "s" {
                for (i, j) in (0..v.len()).step_by(2).enumerate() {
                    m.w8(TOWN + i as u32, u8::from_str_radix(&v[j..j + 2], 16).unwrap());
                }
                m.w8(TOWN + v.len() as u32 / 2, 0);
            } else {
                set(m, k, hex(v));
            }
        }
        let mut objs: Vec<u32> = Vec::new();
        for kv in p[1].split(' ').filter(|kv| kv.starts_with("t=")) {
            let f: Vec<&str> = kv[2..].split(':').collect();
            let pi: i32 = f[0].parse().unwrap();
            let o = pw.child(if pi < 0 { player } else { objs[pi as usize] }, 0x6B);
            pw.m.w8(o, hex(f[1]) as u8);
            pw.m.w16(o + 0x67, hex(f[2]) as u16);
            pw.m.w16(o + 0x69, hex(f[3]) as u16);
            pw.m.w32(o + 0x6B, hex(f[4]));
            objs.push(o);
        }
        let mut h = Script { answers: p[2].split(' ').map(hex).collect(), calls: Vec::new() };
        let m = &mut pw.m;
        let before = m.dpmi_top;
        let left = m.r32(daggerfall::object::POOL_LEFT);
        match op {
            "deposit" => deposit(m, &mut h),
            "withdraw" => withdraw(m, &mut h),
            "cash" => cash_letters(m, &mut h).expect("the letters' pool is sound"),
            "letter" => buy_letter(m, &mut h).expect("the pool has room"),
            "repay" => repay(m, &mut h).expect("no letters to fault on"),
            "loan" => loan(m, &mut h),
            "houses" => houses_page(m, &mut h),
            "sellhouse" => sell_house(m, &mut h),
            "ships" => ships_page(m, &mut h),
            "sellship" => sell_ship(m, &mut h),
            "pickhouse" => pick_house(m),
            "up" => scroll_up(m),
            "down" => scroll_down(m),
            "pickship" => pick_ship(m),
            "buyhouse" => buy_house(m, &mut h),
            "buyship" => buy_ship(m, &mut h),
            "back" => back(m),
            "offer" => offer_ships(m, &mut h),
            "model" => {
                let (a, b, c) = (m.r32(0x3F_0000), m.r32(0x3F_0004), m.r32(0x3F_0008));
                ship_model(m, &mut h, a, b, c);
            }
            o => panic!("{o}"),
        }
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, p[3], "{op} case {n}");
        let left_now = m.r32(daggerfall::object::POOL_LEFT);
        if op == "letter" && left_now < left {
            made += 1;
        }
        if op == "cash" && left_now > left {
            cashed += 1;
        }
        assert_eq!(m.dpmi_top, before, "the pool doesn't grow the arena");
        let mut ds: Vec<String> = REGIONS
            .iter()
            .map(|&(a, s)| format!("{:08x}", common::fnv(&m.mem[a as usize..a as usize + s])))
            .collect();
        ds.push(pw.digests());
        assert_eq!(ds.join(" "), p[4], "{op} case {n}");
        cases += 1;
    }
    assert_eq!(cases, 6000);
    assert!(made > 40 && cashed > 40, "{made} letters made, {cashed} cash-ins deleted letters");
}
