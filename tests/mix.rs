//! Mixing a potion (8EEBC) against the original (harness/gen_mix.py).
use daggerfall::itemgen::ItemHooks;
use daggerfall::machine::Machine;
use daggerfall::object::{create_child, init};
use daggerfall::potion::{RecipeHooks, mix};
use daggerfall::random::SEED;
mod common;
use common::hex;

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
    fn show(&mut self, _: &mut Machine, _: u32) {
        panic!("mixing shows no recipe")
    }
    fn list(&mut self, _: &mut Machine, _: u32) {
        panic!("mixing lists no recipes")
    }
    fn sound(&mut self, _: &mut Machine, sound: u32, source: u32, volume: u32) {
        self.0.push(format!("D {sound:x} {source:x} {volume:x}"));
    }
}

fn digest(m: &Machine, a: u32, n: usize) -> String {
    format!("{:08x}", common::fnv(&m.mem[a as usize..a as usize + n]))
}

fn bytes(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn indices(s: &str) -> Vec<usize> {
    if s == "-" { vec![] } else { s.split(',').map(|x| x.parse().unwrap()).collect() }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let base = {
        let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
        init(&mut m).unwrap();
        m
    };
    let mut m = Machine::new(&img);
    let (mut cases, mut mixed, mut overrun, mut bounded) = (0, 0, 0, 0);
    for line in common::vectors("mix.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        m.mem.copy_from_slice(&base.mem);
        m.dpmi_top = base.dpmi_top;
        let head: Vec<&str> = p[0].split(' ').collect();
        m.w32(SEED, hex(head[1]));
        m.w32(0x19_5AA4, hex(head[2]));
        let world = m.r32(0x19_5AC4);
        let player = create_child(&mut m, world, 0, 0x200).unwrap();
        for k in 0..4 {
            let c = create_child(&mut m, world, 0, 0x10).unwrap();
            m.w32(0x19_59D8 + 4 * k, c);
        }
        m.w32(0x19_5AA0, player);
        m.w32(0x19_5BE0, player + 0x47);
        let owners = [world, player];
        let mut objs = Vec::new();
        for f in p[1].split(" ; ") {
            let f: Vec<&str> = f.split(' ').collect();
            let o = create_child(&mut m, owners[f[0].parse::<usize>().unwrap()], 0, 0x6B).unwrap();
            m.w8(o, 2);
            m.w16(o + 0x67, hex(f[1]) as u16);
            m.w16(o + 0x69, hex(f[2]) as u16);
            for _ in 0..f[3].parse::<u32>().unwrap() {
                create_child(&mut m, o, 0, 0x20).unwrap();
            }
            objs.push(o);
        }
        let chosen = indices(p[2]);
        let offered = indices(p[3]);
        for i in 0..8 {
            m.w32(0x1A_9BBC + 4 * i as u32, chosen.get(i).map_or(0, |&k| objs[k]));
        }
        for i in 0..0x200 {
            m.w32(0x1A_9BDC + 4 * i as u32, offered.get(i).map_or(0, |&k| objs[k]));
        }
        let s: Vec<&str> = p[4].split(' ').collect();
        for (a, v) in [(0x1A_9BB4u32, s[1]), (0x1A_9BAC, s[2]), (0x1A_9B8C, s[3]), (0x1A_9B94, s[4])] {
            for (i, b) in bytes(v).into_iter().enumerate() {
                m.w8(a + i as u32, b);
            }
        }
        m.w16(0x1A_A3EC, hex(s[0]) as u16);
        let mut h = Rec(Vec::new());
        let res = mix(&mut m, &mut h);
        let (out, calls) = p[5].split_once(' ').unwrap();
        if out != "ok" {
            assert_eq!(res, None, "case {}", head[0]);
        } else {
            assert_eq!(res, Some(()), "case {}", head[0]);
            let got = if h.0.is_empty() { "-".to_string() } else { h.0.join(" ; ") };
            assert_eq!(got, calls, "calls, case {}", head[0]);
            let ds = format!(
                "{} {} {:x}",
                digest(&m, 0x17_0000, 0x1B_4000 - 0x17_0000),
                digest(&m, 0x100_0000, (m.dpmi_top - 0x100_0000) as usize),
                m.dpmi_top
            );
            assert_eq!(ds, p[6], "state, case {}", head[0]);
            if calls != "-" {
                mixed += 1;
                // with the offered list behind a full chosen one, the recipe
                // path clears it and the custom path (bounded at 8) not
                if !offered.is_empty() && chosen.len() == 8 {
                    if m.r32(0x1A_9BDC) == 0 {
                        overrun += 1;
                    } else {
                        bounded += 1;
                    }
                }
            }
        }
        cases += 1;
    }
    assert_eq!(cases, 1500);
    assert!(
        mixed > 600 && overrun > 20 && bounded > 20,
        "{mixed} mixed, {overrun} ran into the offered list, {bounded} stopped at 8"
    );
}
