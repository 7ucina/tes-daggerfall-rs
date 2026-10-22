//! bank.c against the original (harness/gen_bank.py).
use daggerfall::bank::*;
use daggerfall::machine::Machine;
mod common;
use common::hex;

const ACC: u32 = 0x30_0000;
const NEW: u32 = 0x30_0400;
const TOWN: u32 = 0x30_2000;
const REGIONS: [(u32, usize); 10] = [
    (ACC, 0x40),
    (0x30_0100, 0x100),
    (NEW, 0x100),
    (0x30_1000, 0x1000),
    (TOWN, 0x40),
    (0x30_2100, 0x80),
    (0x1A_3F00, 0x300),
    (0x19_5900, 0x500),
    (0x18_DD80, 0x60),
    (0x18_8A40, 0x90),
];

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
    fn can_carry(&mut self, _: &mut Machine, gold: u32) -> u32 {
        let v = self.answer();
        self.calls.push(format!("K {gold:x} {v:x}"));
        v
    }
    fn wealth(&mut self, _: &mut Machine) -> u32 {
        let v = self.answer();
        self.calls.push(format!("W {v:x}"));
        v
    }
    fn take_gold(&mut self, _: &mut Machine, gold: u32) {
        self.calls.push(format!("T {gold:x}"));
    }
    fn create_object(&mut self, _: &mut Machine, parent: u32, size: u32) -> u32 {
        self.calls.push(format!("O {parent:x} 0 {size:x} {NEW:x}"));
        NEW
    }
    fn make_item(&mut self, _: &mut Machine, group: u32, kind: u32, block: u32) {
        self.calls.push(format!("I {group:x} {kind:x} {block:x}"));
    }
    fn free_object(&mut self, _: &mut Machine, obj: u32) {
        self.calls.push(format!("F {obj:x}"));
    }
    fn ship_model(&mut self, _: &mut Machine, model: u32, variant: u32, climate: u32) -> u32 {
        let v = self.answer();
        self.calls.push(format!("S {model:x} {variant:x} {climate:x} {v:x}"));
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
    let Some(mut m) = common::machine() else { return };
    let mut cases = 0;
    for line in include_str!("vectors/bank.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let (op, n) = p[0].split_once(' ').unwrap();
        let n: u64 = n.parse().unwrap();
        for (k, &(a, size)) in REGIONS[..6].iter().enumerate() {
            m.mem[a as usize..a as usize + size].copy_from_slice(&common::fill(n * 16 + k as u64, size));
        }
        m.mem[0x1A_3F00..0x1A_4200].copy_from_slice(&common::fill(n * 16 + 6, 0x300));
        m.mem[0x18_8A40..0x18_8AD0].fill(0);
        for kv in p[1].split(' ') {
            let (k, v) = kv.split_once('=').unwrap();
            if k == "t" {
                for (i, j) in (0..v.len()).step_by(2).enumerate() {
                    m.w8(TOWN + i as u32, u8::from_str_radix(&v[j..j + 2], 16).unwrap());
                }
                m.w8(TOWN + v.len() as u32 / 2, 0);
            } else {
                set(&mut m, k, hex(v));
            }
        }
        let mut h = Script { answers: p[2].split(' ').map(hex).collect(), calls: Vec::new() };
        match op {
            "deposit" => deposit(&mut m, &mut h),
            "withdraw" => withdraw(&mut m, &mut h),
            "cash" => cash_letters(&mut m, &mut h),
            "letter" => buy_letter(&mut m, &mut h),
            "repay" => repay(&mut m, &mut h),
            "loan" => loan(&mut m, &mut h),
            "houses" => houses_page(&mut m, &mut h),
            "sellhouse" => sell_house(&mut m, &mut h),
            "ships" => ships_page(&mut m, &mut h),
            "sellship" => sell_ship(&mut m, &mut h),
            "pickhouse" => pick_house(&mut m),
            "up" => scroll_up(&mut m),
            "down" => scroll_down(&mut m),
            "pickship" => pick_ship(&mut m),
            "buyhouse" => buy_house(&mut m, &mut h),
            "buyship" => buy_ship(&mut m, &mut h),
            "back" => back(&mut m),
            "offer" => offer_ships(&mut m, &mut h),
            o => panic!("{o}"),
        }
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, p[3], "{op} case {n}");
        let ds: Vec<String> = REGIONS
            .iter()
            .map(|&(a, s)| format!("{:08x}", common::fnv(&m.mem[a as usize..a as usize + s])))
            .collect();
        assert_eq!(ds.join(" "), p[4], "{op} case {n}");
        cases += 1;
    }
    assert_eq!(cases, 6000);
}
