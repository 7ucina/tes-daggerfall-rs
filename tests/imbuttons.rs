//! itemmakr.c's buttons and pick handlers against the original
//! (harness/gen_imbuttons.py, src/enchanting.rs): choosing the item, the
//! enchantment lists and their parameters, dropping a choice, a soul's
//! presets, naming and making the item; DGROUP, the heap arena, the work
//! buffer and the case region compared, with the calls by address.
use daggerfall::enchanting;
use daggerfall::item::ItemHooks;
use daggerfall::itemmaker::MakerHooks;
use daggerfall::machine::Machine;
use daggerfall::object::create_child;
mod common;
use common::{fnv, hex};

const FONTBASE: u32 = 0x1E4_0000;
const PICK: u32 = 0x1EA_0000;
const WORK: u32 = 0x1E7_0000;
const SPELLNAMES: u32 = 0x1EC_0000;
const CASE: (u32, u32) = (0x1E4_0000, 0xA_0000);

struct Rec {
    calls: Vec<String>,
}

impl ItemHooks for Rec {
    fn spell_cost(&mut self, m: &mut Machine, spell: u32, caster: u32) -> u32 {
        let v = spell.wrapping_mul(0x9E37_79B1) >> 22;
        common::log(m, &mut self.calls, format!("3a0c0 {spell:x} {caster:x}={v:x}"));
        v
    }
}

impl MakerHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let answer = match addr {
            0x6_CE0D => Some(7),
            0x3_9E5F => Some(SPELLNAMES),
            0x6_CB53 => Some(PICK),
            _ => None,
        };
        if let Some(v) = answer {
            common::log(m, &mut self.calls, format!("{addr:x} {:x}", args[0]));
            return v;
        }
        let mut s = format!("{addr:x}");
        for a in args {
            s += &format!(" {a:x}");
        }
        common::log(m, &mut self.calls, s);
        0
    }
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

#[test]
fn matches_original() {
    let Some(mut pw) = common::PoolWorld::new() else { return };
    let dir = daggerfall::exe::Image::path().parent().unwrap().join("ARENA2");
    let fonts: Vec<Vec<u8>> = (0..5).map(|i| std::fs::read(dir.join(format!("FONT{i:04}.FNT"))).unwrap()).collect();
    let pick_pic = std::fs::read(dir.join("PICK00I0.IMG")).unwrap();
    let mut cases = 0;
    for line in common::vectors("imbuttons.txt").lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = f[0].split(' ').collect();
        let (n, seed): (u32, u64) = (a[1].parse().unwrap(), hex(a[2]) as u64);
        pw.restore();
        let m = &mut pw.m;
        put(m, CASE.0, &common::fill(seed, CASE.1 as usize));
        for (i, font) in fonts.iter().enumerate() {
            put(m, FONTBASE + i as u32 * 0x4000, font);
        }
        put(m, PICK, &pick_pic);
        let world = m.r32(0x19_5AC4);
        let mut objs = vec![create_child(m, world, 0, 0x200).unwrap()];
        if f[1] != "-" {
            for node in f[1].split(" ; ") {
                let p: Vec<u32> = node.split(' ').map(hex).collect();
                let o = create_child(m, objs[p[0] as usize], 0, p[1]).unwrap();
                objs.push(o);
            }
        }
        for wr in f[2].split(' ') {
            let p: Vec<&str> = wr.split(':').collect();
            let (wa, size, v) = (hex(p[0]), p[1].parse::<u32>().unwrap(), hex(p[2]));
            for k in 0..size {
                m.w8(wa + k, (v >> (8 * k)) as u8);
            }
        }
        let op: Vec<&str> = f[3].split(' ').collect();
        let addr = match op[0] {
            "droprow" => 0x5_68B1,
            "dropright" => 0x5_6B88,
            "positive" => 0x5_6B40,
            "negative" => 0x5_6E5C,
            "dropitem" => 0x5_6EA7,
            "make" => 0x5_6EF0,
            "next" => 0x5_8679,
            "item" => 0x5_86AF,
            "name" => 0x5_681F,
            "psub" => enchanting::POSITIVE_SUB,
            "ptype" => enchanting::POSITIVE_TYPE,
            "nsub" => enchanting::NEGATIVE_SUB,
            "ntype" => enchanting::NEGATIVE_TYPE,
            o => panic!("{o}"),
        };
        let arg = hex(op[1]);
        let mut h = Rec { calls: Vec::new() };
        let got = common::run(m, |m| enchanting::run(m, &mut h, addr, arg));
        let result = match got {
            Some(()) => "ok",
            None if m.latched() => "fault",
            None => "stop",
        };
        assert_eq!(result, f[5], "result, case {n}: {}", f[3]);
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, f[4], "calls, case {n}: {}", f[3]);
        let dig = [
            format!("{:08x}", fnv(&[&m.mem[0x17_0000..0x1B_4000], &m.mem[0x14_7964..0x14_7965]].concat())),
            format!("{:08x}", fnv(&m.mem[0x100_0000..m.dpmi_top as usize])),
            format!("{:08x}", fnv(&m.mem[WORK as usize..WORK as usize + 0x1_0000])),
            format!("{:08x}", fnv(&m.mem[CASE.0 as usize..(CASE.0 + CASE.1) as usize])),
            format!("{:x}", m.dpmi_top),
        ];
        let want: Vec<&str> = f[6].split(' ').collect();
        let names = ["DGROUP", "arena", "work", "case", "top"];
        for (i, (g, w)) in dig.iter().zip(want.iter()).enumerate() {
            assert_eq!(g, w, "{} digest, case {n}: {}", names[i], f[3]);
        }
        cases += 1;
    }
    assert_eq!(cases, 1650);
}
