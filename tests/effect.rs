//! runspell.c's effect runtime against the original (harness/gen_effect.py).
use daggerfall::effect::*;
use daggerfall::inventory::{InvHooks, equip_effects, unequip_effects};
use daggerfall::machine::Machine;
use daggerfall::object::{create_child, init};
use daggerfall::spell::SpellHooks;
mod common;
use common::hex;

const BOOK: u32 = 0x38_0000;
const LISTEN: u32 = 0x39_0000;
const REC: u32 = 0x39_2000;
const BOOK_N: usize = 6;

struct Rec(Vec<String>);

impl SpellHooks for Rec {
    fn message(&mut self, _: &mut Machine, text: u32) {
        self.0.push(format!("G {text:x}"));
    }
}

impl EffectHooks for Rec {
    fn sound(&mut self, _: &mut Machine, sound: u32, source: u32, volume: u32) {
        self.0.push(format!("S {sound:x} {source:x} {volume:x}"));
    }
    fn cast_picture(&mut self, _: &mut Machine, element: u32) {
        self.0.push(format!("P {element:x}"));
    }
    fn flash(&mut self, _: &mut Machine, creature: u32) {
        self.0.push(format!("F {creature:x} 3 3"));
    }
    fn apply(&mut self, _: &mut Machine, spell: u32, n: u32, target: u32) {
        self.0.push(format!("A {spell:x} {n:x} {target:x}"));
    }
    fn missile(&mut self, _: &mut Machine, spell: u32, caster: u32, target: u32) {
        self.0.push(format!("M {spell:x} {caster:x} {target:x}"));
    }
    fn special(&mut self, _: &mut Machine) {
        self.0.push("X 0".into());
    }
    fn area(&mut self, _: &mut Machine, spell: u32) {
        self.0.push(format!("R {spell:x}"));
    }
    fn after_area(&mut self, _: &mut Machine) {
        self.0.push("Q".into());
    }
    fn tick_type1(&mut self, _: &mut Machine, spell: u32, n: u32, creature: u32) {
        self.0.push(format!("T {spell:x} {n:x} {creature:x}"));
    }
    fn tick_type12(&mut self, _: &mut Machine, spell: u32, n: u32, creature: u32) {
        self.0.push(format!("U {spell:x} {n:x} {creature:x}"));
    }
}

impl InvHooks for Rec {
    fn break_item(&mut self, _: &mut Machine, item: u32) -> Option<()> {
        self.0.push(format!("K {item:x}"));
        Some(())
    }
    fn message(&mut self, _: &mut Machine, id: u32, flag: u32) {
        self.0.push(format!("L {id:x} {flag:x}"));
    }
    fn quest_call(&mut self, _: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let tag = if addr == 0x3_EDF4 { "E" } else { "W" };
        let args: Vec<String> = args.iter().map(|a| format!("{a:x}")).collect();
        self.0.push(format!("{tag} {}", args.join(" ")));
        0
    }
    // done by RealInv, never reached
    fn remove_effect(&mut self, _: &mut Machine, _: u32) {
        unreachable!()
    }
    fn new_object(&mut self, _: &mut Machine, _: u32, _: u32) -> u32 {
        unreachable!()
    }
    fn start_spell(&mut self, _: &mut Machine, _: u32) {
        unreachable!()
    }
}

fn digest(m: &Machine, a: u32, n: usize) -> String {
    format!("{:08x}", common::fnv(&m.mem[a as usize..a as usize + n]))
}

/// An address expression: oN+X or hex.
fn addr(objs: &[u32], t: &str) -> u32 {
    match t.strip_prefix('o') {
        Some(r) => {
            let (n, x) = r.split_once('+').unwrap();
            objs[n.parse::<usize>().unwrap()] + hex(x)
        }
        None => hex(t),
    }
}

fn obj(objs: &[u32], t: &str) -> u32 {
    objs[t.strip_prefix('o').unwrap().parse::<usize>().unwrap()]
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    init(&mut base).unwrap();
    let mut m = daggerfall::machine::Machine::new(&img);
    let mut cases = 0;
    for line in common::vectors("effect.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        m.mem.copy_from_slice(&base.mem);
        m.dpmi_top = base.dpmi_top;
        let mut objs: Vec<u32> = Vec::new();
        for op in p[1].split(" ; ") {
            let w: Vec<&str> = op.split(' ').collect();
            match w[0] {
                "C" => {
                    let parent = if w[1] == "W" { m.r32(WORLD) } else { objs[w[1].parse::<usize>().unwrap()] };
                    let o = create_child(&mut m, parent, 0, hex(w[2])).unwrap();
                    objs.push(o);
                }
                "F" => {
                    let a = addr(&objs, w[1]) as usize;
                    let b = common::fill(hex(w[2]) as u64, hex(w[3]) as usize);
                    m.mem[a..a + b.len()].copy_from_slice(&b);
                }
                "X" => {
                    let a = addr(&objs, w[1]) as usize;
                    for (i, k) in (0..w[2].len()).step_by(2).enumerate() {
                        m.mem[a + i] = u8::from_str_radix(&w[2][k..k + 2], 16).unwrap();
                    }
                }
                "Z" => {
                    let a = addr(&objs, w[1]) as usize;
                    m.mem[a..a + hex(w[2]) as usize].fill(0);
                }
                "b" => m.w8(addr(&objs, w[1]), addr(&objs, w[2]) as u8),
                "h" => m.w16(addr(&objs, w[1]), addr(&objs, w[2]) as u16),
                "d" => m.w32(addr(&objs, w[1]), addr(&objs, w[2])),
                o => panic!("setup {o}"),
            }
        }
        let a: Vec<&str> = p[2].split(' ').collect();
        let mut h = Rec(Vec::new());
        let got: Option<u32> = match a[0] {
            "add" => add_effect(&mut m, &mut h, obj(&objs, a[1]), obj(&objs, a[2]), hex(a[3]), hex(a[4])).map(|v| v as u32),
            "cast" => cast(&mut m, &mut h, obj(&objs, a[1]), obj(&objs, a[2]), hex(a[3]), hex(a[4])).map(|_| 0),
            "start" => start(&mut m, &mut h, obj(&objs, a[1]), obj(&objs, a[2]), hex(a[3])),
            "tick" => tick_effects(&mut m, &mut h, obj(&objs, a[1])).map(|_| 0),
            "end" => end_effect(&mut m, obj(&objs, a[1])).map(|_| 0),
            "scale" => scale(&mut m, REC, hex(a[1]), hex(a[2]) as i32).map(|_| 0),
            "stack" => Some(stack(&mut m, obj(&objs, a[1]), REC, hex(a[2]))),
            "drain" => Some(drain_drift(&mut m, REC)),
            "fx" | "unfx" => {
                let mut real = RealInv { h: &mut h, stale: hex(a[3]), faulted: false };
                let (item, slot) = (obj(&objs, a[1]), hex(a[2]));
                let done = if a[0] == "fx" {
                    equip_effects(&mut m, &mut real, item, slot)
                } else {
                    unequip_effects(&mut m, &mut real, item, slot);
                    Some(())
                };
                if real.faulted { None } else { done.map(|_| 0) }
            }
            "none" => Some(0),
            o => panic!("op {o}"),
        };
        let r: Vec<&str> = p[3].splitn(3, ' ').collect();
        // garbage: the original prices a type outside the cost formulas and
        // runs unrelated code past XnGine's dispatch table; the port gives None
        if r[0] == "fault" || r[0] == "garbage" {
            assert_eq!(got, None, "case {}: {}", p[0], p[2]);
        } else {
            assert_eq!(got, Some(hex(r[1])), "case {}: {}", p[0], p[2]);
            let calls = if h.0.is_empty() { "-".to_string() } else { h.0.join(" ; ") };
            assert_eq!(calls, r[2], "calls, case {}: {}", p[0], p[2]);
            let digs = [
                digest(&m, 0x17_0000, 0x4_4000),
                digest(&m, 0x100_0000, (m.dpmi_top - 0x100_0000) as usize),
                digest(&m, BOOK, 0x59 * BOOK_N),
                digest(&m, REC, 0x80),
                digest(&m, LISTEN, 0x40),
            ];
            assert_eq!(format!("{} {:x}", digs.join(" "), m.dpmi_top), p[4], "state, case {}: {}", p[0], p[2]);
        }
        cases += 1;
    }
    assert!(cases > 0);
}
