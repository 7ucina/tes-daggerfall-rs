//! runspell.c's effect runtime against the original (harness/gen_effect.py).
use daggerfall::effect::*;
use daggerfall::inventory::{InvHooks, equip_effects, unequip_effects};
use daggerfall::itemgen::ItemHooks;
use daggerfall::damage::DamageHooks;
use daggerfall::machine::Machine;
use daggerfall::missile::MissileHooks;
use daggerfall::object::{create_child, init};
use daggerfall::spell::SpellHooks;
mod common;
use common::{MissileAnswers, hex};

const BOOK: u32 = 0x38_0000;
const LISTEN: u32 = 0x39_0000;
const REC: u32 = 0x39_2000;
const NAMES: u32 = 0x3A_0000;
const BOOK_N: usize = 6;

struct Rec {
    calls: Vec<String>,
    dmg: common::DmgAnswers,
    ans: MissileAnswers,
    /// 5B408's stale word, for the casts the hit queue makes.
    stale: u32,
}

damage_hooks!(Rec);

// the missiles' callees as harness/missilestubs.py stubs them; the sound
// as dmgstubs records it, and the queued hits cast for real (5ABE6)
impl MissileHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if let Some(v) = self.ans.call(m, addr, args, &mut self.calls) {
            return v;
        }
        match addr {
            0x6_9938 => DamageHooks::sound(self, m, args[0], args[1], args[2]),
            0x5_ABE6 => {
                let stale = self.stale;
                if cast(m, self, args[0], args[1], args[2], stale).is_none() {
                    // the original faulted inside: so does the caller
                    let _ = m.r8(daggerfall::machine::MEM_TOP);
                }
            }
            _ => {
                let args: Vec<String> = args.iter().map(|a| format!("{a:x}")).collect();
                common::log(m, &mut self.calls, format!("{addr:x} {}", args.join(" ")));
            }
        }
        0
    }
}

impl SpellHooks for Rec {
    fn message(&mut self, m: &mut Machine, text: u32) {
        common::log(m, &mut self.calls, format!("msg {text:x}"));
    }
}

impl ItemHooks for Rec {
    fn magic_item(&mut self, m: &mut Machine, item: u32, arg: u32) {
        common::log(m, &mut self.calls, format!("mitem {item:x} {arg:x}"));
    }
    fn artifact(&mut self, m: &mut Machine, item: u32, arg: u32) {
        common::log(m, &mut self.calls, format!("art {item:x} {arg:x}"));
    }
    fn book(&mut self, m: &mut Machine, item: u32, kind: u32) {
        common::log(m, &mut self.calls, format!("book {item:x} {kind:x}"));
    }
}

impl EffectHooks for Rec {
    fn notice(&mut self, m: &mut Machine, text: u32, flag: u32) {
        common::log(m, &mut self.calls, format!("notice {text:x} {flag:x}"));
    }
    fn paper_doll(&mut self, m: &mut Machine) {
        common::log(m, &mut self.calls, "doll".into());
    }
    fn hands(&mut self, m: &mut Machine) {
        common::log(m, &mut self.calls, "hands".into());
    }
    fn pick_list(&mut self, m: &mut Machine, list: u32) {
        common::log(m, &mut self.calls, format!("pick {list:x}"));
    }
    fn release_channel(&mut self, m: &mut Machine) {
        common::log(m, &mut self.calls, "chan".into());
    }
    fn ask(&mut self, m: &mut Machine, args: [u32; 7]) {
        let args: Vec<String> = args.iter().map(|a| format!("{a:x}")).collect();
        common::log(m, &mut self.calls, format!("ask {}", args.join(" ")));
    }
    fn stray_text(&mut self, m: &mut Machine) {
        common::log(m, &mut self.calls, "stray".into());
    }
    fn equip_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        // the item window's drawing and input read (type 28h opens it); the
        // cure on the player (94E25/94F31) is not among the cases
        match addr {
            0x9_2349 => common::log(m, &mut self.calls, "win".into()),
            0x12_B136 => {
                common::log(m, &mut self.calls, "input".into());
                m.w8(0x12_AC00, 0);
            }
            _ => unreachable!("equip_call {addr:x} {args:x?}"),
        }
        0
    }
}

// inventory's own callees as harness/dmgstubs.py logs them
impl InvHooks for Rec {
    fn break_item(&mut self, m: &mut Machine, item: u32) -> Option<()> {
        common::log(m, &mut self.calls, format!("break {item:x}"));
        Some(())
    }
    fn message(&mut self, m: &mut Machine, id: u32, flag: u32) {
        common::log(m, &mut self.calls, format!("msgid {id:x} {flag:x}"));
    }
    fn quest_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let tag = if addr == 0x3_EDF4 { "qmsg" } else { "qtext" };
        let args: Vec<String> = args.iter().map(|a| format!("{a:x}")).collect();
        common::log(m, &mut self.calls, format!("{tag} {}", args.join(" ")));
        0
    }
    // done by RealInv, never reached
    fn remove_effect(&mut self, _: &mut Machine, _: u32) {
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
    let mut faults = 0;
    for line in common::vectors("effect.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        m.mem.copy_from_slice(&base.mem);
        m.dpmi_top = base.dpmi_top;
        let mut objs: Vec<u32> = Vec::new();
        let mut dmg = common::DmgAnswers::default();
        let mut ans = MissileAnswers::default();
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
                "A" => dmg = common::DmgAnswers { guards: hex(w[1]), infected: hex(w[2]) },
                "M" => ans = MissileAnswers::new(&w[1..].iter().filter_map(|kv| kv.split_once(':')).collect(), NAMES),
                o => panic!("setup {o}"),
            }
        }
        let a: Vec<&str> = p[2].split(' ').collect();
        // the stale word is the last argument of the ops that pass it
        let stale = match a[0] {
            "add" | "cast" => hex(a[4]),
            "start" | "fx" | "unfx" | "strike" => hex(a[3]),
            _ => 0,
        };
        let mut h = Rec { calls: Vec::new(), dmg, ans, stale };
        // one guard around the whole call: a fault in a nested guard the
        // port's caller steps past is still the original's stop
        let got: Option<u32> = common::run(&mut m, |m| match a[0] {
            "apply" => apply(m, &mut h, obj(&objs, a[1]), hex(a[2]), obj(&objs, a[3])).map(|_| 0),
            "dpick" => dispel_pick(m, &mut h, hex(a[1])).map(|_| 0),
            "cpick" => create_pick(m, &mut h, hex(a[1])).map(|_| 0),
            "add" => add_effect(m, &mut h, obj(&objs, a[1]), obj(&objs, a[2]), hex(a[3]), hex(a[4])).map(|v| v as u32),
            "cast" => cast(m, &mut h, obj(&objs, a[1]), obj(&objs, a[2]), hex(a[3]), hex(a[4])).map(|_| 0),
            "start" => start(m, &mut h, obj(&objs, a[1]), obj(&objs, a[2]), hex(a[3])),
            "strike" => strike_cast(m, &mut h, hex(a[2]), obj(&objs, a[1]), hex(a[3])).map(|v| v as u32),
            "tick" => tick_effects(m, &mut h, obj(&objs, a[1])).map(|_| 0),
            "end" => end_effect(m, obj(&objs, a[1])).map(|_| 0),
            "scale" => scale(m, REC, hex(a[1]), hex(a[2]) as i32).map(|_| 0),
            "stack" => Some(stack(m, obj(&objs, a[1]), REC, hex(a[2]))),
            "drain" => Some(drain_drift(m, REC)),
            "fx" | "unfx" => {
                let mut real = RealInv { h: &mut h, stale: hex(a[3]), faulted: false };
                let (item, slot) = (obj(&objs, a[1]), hex(a[2]));
                // (a garbage world tree faults in the original: guarded)
                let done = m
                    .guard(|m| {
                        if a[0] == "fx" {
                            equip_effects(m, &mut real, item, slot)
                        } else {
                            unequip_effects(m, &mut real, item, slot);
                            Some(())
                        }
                    })
                    .flatten();
                if real.faulted { None } else { done.map(|_| 0) }
            }
            "none" => Some(0),
            o => panic!("op {o}"),
        });
        let r: Vec<&str> = p[3].splitn(3, ' ').collect();
        // garbage: the original prices a type outside the cost formulas and
        // runs unrelated code past XnGine's dispatch table; the port gives None
        if r[0] == "garbage" || (r[0] == "fault" && !m.latched()) {
            // garbage, or a modelled stop: the result only
            assert_eq!((got, m.exit_code), (None, None), "case {}: {}", p[0], p[2]);
        } else {
            if r[0] == "fault" {
                // the calls and state up to the fault are compared below
                faults += 1;
                assert_eq!((got, m.exit_code), (None, None), "case {}: {}", p[0], p[2]);
            } else {
                assert_eq!(got, Some(hex(r[1])), "case {}: {}", p[0], p[2]);
            }
            let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
            assert_eq!(calls, r[2], "calls, case {}: {}", p[0], p[2]);
            let digs = [
                digest(&m, 0x17_0000, 0x4_4000),
                digest(&m, 0x100_0000, (m.dpmi_top - 0x100_0000) as usize),
                digest(&m, BOOK, 0x59 * BOOK_N),
                digest(&m, REC, 0x80),
                digest(&m, LISTEN, 0x40),
                digest(&m, NAMES, 0x400),
            ];
            assert_eq!(format!("{} {:x}", digs.join(" "), m.dpmi_top), p[4], "state, case {}: {}", p[0], p[2]);
        }
        cases += 1;
    }
    assert!(cases > 0);
    eprintln!("fault lines compared: {faults}");
    assert!(faults > 0, "no fault line latched");
}
