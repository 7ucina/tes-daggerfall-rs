//! Giving an item (97101) and an item breaking (96F95) against the
//! original (harness/gen_giveitem.py).
use daggerfall::inventory::{BreakHooks, InvHooks, break_item, give_item};
use daggerfall::machine::Machine;
use daggerfall::object::{create_child, init};
use daggerfall::random::SEED;
use daggerfall::text::TextHooks;
mod common;
use common::hex;

const PLAYER_SIZE: u32 = 0x200;
const ITEM_SIZE: u32 = 0x6B;
const SOUL: u32 = 0x33_0000;

struct Rec(Vec<String>);

impl TextHooks for Rec {
    fn quest_symbol(&mut self, _: &mut Machine, _: u32, _: u32, _: u32) -> Option<u32> {
        panic!("no quest symbols in item names")
    }
    fn building_npc(&mut self, _: &mut Machine, _: u32) -> u32 {
        panic!("no building codes in item names")
    }
}

impl InvHooks for Rec {
    fn break_item(&mut self, _: &mut Machine, _: u32) -> Option<()> {
        panic!("96F95 is the routine under test")
    }
    fn message(&mut self, _: &mut Machine, id: u32, flag: u32) {
        self.0.push(format!("M {id:x} {flag:x}"));
    }
    fn quest_call(&mut self, _: &mut Machine, _: u32, _: &[u32]) -> u32 {
        panic!("nothing equips")
    }
    fn remove_effect(&mut self, _: &mut Machine, effect: u32) {
        self.0.push(format!("X {effect:x}"));
    }
    fn new_object(&mut self, _: &mut Machine, _: u32, _: u32) -> u32 {
        panic!("nothing is created")
    }
    fn start_spell(&mut self, _: &mut Machine, _: u32) {
        panic!("nothing starts")
    }
}

impl BreakHooks for Rec {
    fn show(&mut self, _: &mut Machine, text: u32) {
        self.0.push(format!("S {text:x}"));
    }
    fn soul_creature(&mut self, _: &mut Machine, id: u32) -> u32 {
        self.0.push(format!("C {id:x} {SOUL:x}"));
        SOUL
    }
    fn weapons_redrawn(&mut self, _: &mut Machine) {
        self.0.push("W".into());
    }
    fn screen_refreshed(&mut self, _: &mut Machine) {
        self.0.push("R".into());
    }
}

fn digest(m: &Machine, a: u32, n: usize) -> String {
    format!("{:08x}", common::fnv(&m.mem[a as usize..a as usize + n]))
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let base = {
        let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
        init(&mut m).unwrap();
        m
    };
    let mut m = daggerfall::machine::Machine::new(&img);
    let (mut cases, mut breaks, mut deleted) = (0, 0, 0);
    for line in common::vectors("giveitem.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        m.mem.copy_from_slice(&base.mem);
        m.dpmi_top = base.dpmi_top;
        let head: Vec<&str> = p[0].split(' ').collect();
        m.w32(SEED, hex(head[1]));
        let world = m.r32(0x19_5AC4);
        let player = create_child(&mut m, world, 0, PLAYER_SIZE).unwrap();
        let mut owners = vec![world, player];
        for k in 0..4 {
            let c = create_child(&mut m, world, 0, 0x10).unwrap();
            m.w32(0x19_59D8 + 4 * k, c);
            owners.push(c);
        }
        m.w32(0x19_5AA0, player);
        m.w32(0x19_5BE0, player + 0x47);
        let items: Vec<Vec<&str>> = p[1].split(" ; ").map(|s| s.split(' ').collect()).collect();
        let mut objs: Vec<u32> = Vec::new();
        for f in &items {
            let all: Vec<u32> = owners.iter().chain(objs.iter()).copied().collect();
            let parent = all[f[0].parse::<usize>().unwrap()];
            let o = create_child(&mut m, parent, 0, ITEM_SIZE).unwrap();
            m.w8(o, 2);
            let b = o + 0x47;
            let name: Vec<u8> = (0..f[4].len()).step_by(2).map(|i| u8::from_str_radix(&f[4][i..i + 2], 16).unwrap()).collect();
            for (i, &c) in name.iter().chain([0u8].iter()).enumerate() {
                m.w8(b + i as u32, c);
            }
            m.w16(b + 0x20, hex(f[1]) as u16);
            m.w16(b + 0x22, hex(f[2]) as u16);
            m.w16(b + 0x2C, hex(f[7]) as u16);
            let ench: Vec<(u32, u32)> = if f[3] == "-" {
                vec![]
            } else {
                f[3].split(',').map(|t| t.split_once(':').unwrap()).map(|(a, b)| (hex(a), hex(b))).collect()
            };
            for i in 0..10u32 {
                let (t, prm) = ench.get(i as usize).copied().unwrap_or((0xFFFF, 0));
                m.w16(b + 0x43 + 4 * i, t as u16);
                m.w16(b + 0x45 + 4 * i, prm as u16);
            }
            objs.push(o);
        }
        for (i, f) in items.iter().enumerate() {
            let pa: i32 = f[5].parse().unwrap();
            if pa >= 0 {
                m.w32(objs[i] + 0x33, objs[pa as usize]);
            }
        }
        let pb = player + 0x47;
        for (i, f) in items.iter().enumerate() {
            if f[6] != "-" {
                for s in f[6].split(',') {
                    m.w32(pb + 0x16F + 4 * s.parse::<u32>().unwrap(), objs[i]);
                }
            }
        }
        if p[2] != "-" {
            for sp in p[2].split(',') {
                let (id, sl) = sp.split_once(':').unwrap();
                let so = create_child(&mut m, player, 0, 0x60).unwrap();
                m.w8(so, 9);
                m.w8(so + 0x90, id.parse::<u8>().unwrap());
                m.w8(so + 0x8F, (sl.parse::<u32>().unwrap() + 0xC8) as u8);
            }
        }
        m.mem[SOUL as usize..SOUL as usize + 0x300].fill(0);
        let (op, target) = p[3].split_once(' ').unwrap();
        let obj = objs[target.parse::<usize>().unwrap()];
        let mut h = Rec(Vec::new());
        let res = if op == "give" {
            give_item(&mut m, obj);
            Some(())
        } else {
            breaks += 1;
            if m.r16(obj + 0x47 + 0x43) as i16 != -1 {
                deleted += 1;
            }
            break_item(&mut m, &mut h, obj)
        };
        let (out, calls) = p[4].split_once(' ').unwrap();
        if out == "fault" {
            assert_eq!(res, None, "{line}");
        } else {
            assert_eq!(res, Some(()), "{line}");
            let got = if h.0.is_empty() { "-".to_string() } else { h.0.join(" ; ") };
            assert_eq!(got, calls, "case {}", head[0]);
            let ds = format!(
                "{} {} {} {} {:x}",
                digest(&m, pb, PLAYER_SIZE as usize),
                digest(&m, 0x17_0000, 0x1B_4000 - 0x17_0000),
                digest(&m, 0x100_0000, (m.dpmi_top - 0x100_0000) as usize),
                digest(&m, SOUL, 0x300),
                m.dpmi_top
            );
            assert_eq!(ds, p[5], "case {}", head[0]);
        }
        cases += 1;
    }
    assert_eq!(cases, 2000);
    assert!(breaks > 900 && deleted > 300, "{breaks} breaks, {deleted} deleting");
}
