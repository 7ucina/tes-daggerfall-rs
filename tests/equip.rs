//! The equip dispatcher 95F82 against the original
//! (harness/gen_equip.py).
use daggerfall::inventory::*;
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
mod common;
use common::hex;

const SIZES: [usize; 8] = [0x400, 0x40, 0x100, 0x100, 0x100, 0x200, 0x100, 0x100];
const MC: [(u32, usize); 4] = [(0x18_8A9B, 9), (0x18_8ABA, 4), (0x18_8AA3, 1), (0x18_8ACC, 1)];
const GLOBALS: [(u32, usize); 8] = [
    (0x19_5BF4, 4),
    (0x19_5B84, 4),
    (0x19_5DBC, 4),
    (0x19_5B44, 4),
    (0x19_6274, 1),
    (0x19_40D8, 1),
    (0x1A_A454, 4),
    (0x19_5AA4, 4),
];

struct Rec(Vec<String>);

impl InvHooks for Rec {
    fn break_item(&mut self, _: &mut Machine, item: u32) -> Option<()> {
        self.0.push(format!("B {item:x}"));
        Some(())
    }
    fn message(&mut self, _: &mut Machine, id: u32, flag: u32) {
        self.0.push(format!("M {id:x} {flag:x}"));
    }
    fn quest_call(&mut self, _: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let tag = if addr == 0x3_EDF4 { "P" } else { "T" };
        let args: Vec<String> = args.iter().map(|a| format!("{a:x}")).collect();
        self.0.push(format!("{tag} {}", args.join(" ")));
        0
    }
    fn remove_effect(&mut self, _: &mut Machine, effect: u32) {
        self.0.push(format!("X {effect:x}"));
    }
    fn start_spell(&mut self, _: &mut Machine, obj: u32) {
        self.0.push(format!("S {obj:x}"));
    }
}

impl EquipHooks for Rec {
    fn sound(&mut self, _: &mut Machine, id: u32, at: u32, volume: u32) {
        self.0.push(format!("Y {id:x} {at:x} {volume:x}"));
    }
}

#[test]
fn matches_original() {
    let Some(mut pw) = common::PoolWorld::new() else { return };
    let (mut cases, mut deleted) = (0, 0);
    for line in common::vectors("equip.txt").lines() {
        // the item equipped is a pool object (a world child, 0x100 bytes
        // in all) filled from its buffer, then given back its real links
        pw.restore();
        let world = pw.m.r32(WORLD);
        let item = pw.child(world, 0xB9);
        let n: u64 = line.split(' ').nth(1).unwrap().parse().unwrap();
        if n % 3 == 0 {
            pw.child(item, 0x10);
        }
        let at = [0x30_0000, 0x30_1000, item, 0x30_3000, 0x30_4000, 0x30_5000, 0x30_6000, 0x30_7000];
        let m = &mut pw.m;
        let links = m.mem[item as usize + 0x33..item as usize + 0x47].to_vec();
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = head[1].parse().unwrap();
        let args: Vec<u32> = head[3..].iter().map(|s| hex(s)).collect();
        let b = common::bufs(n * 16, &SIZES, p[1]);
        common::place(m, &at, &b);
        m.mem[item as usize + 0x33..item as usize + 0x47].copy_from_slice(&links);
        for ((a, size), v) in GLOBALS.iter().zip(p[2].split(' ').map(hex)) {
            m.mem[*a as usize..*a as usize + size].copy_from_slice(&v.to_le_bytes()[..*size]);
        }
        m.w32(PLAYER, at[0]);
        m.w32(CLASS, at[1]);
        m.w32(PLAYER_ENTITY, at[6]);
        m.w32(SPELLBOOK, at[5]);
        let left = m.r32(daggerfall::object::POOL_LEFT);
        for (a, s) in MC {
            m.mem[a as usize..a as usize + s].fill(0);
        }
        m.w32(SEED, hex(head[2]));
        let mut h = Rec(Vec::new());
        assert_eq!(head[0], "equip");
        let res: Option<u32> = equip(m, &mut h, args[0]).map(|_| u32::MAX);
        if p[3] == "fault" {
            assert_eq!(res, None, "case {n}: {}", p[0]);
            assert_eq!(pw.m.exit_code, None, "the port ended the game where the original faulted");
            cases += 1;
            continue;
        }
        let res = res.unwrap_or_else(|| panic!("case {n}: port gave None, original {}", p[3]));
        let r: Vec<&str> = p[3].splitn(2, ' ').collect();
        // the routines without a result leave EAX as it happens to be
        if res != u32::MAX {
            assert_eq!(res, hex(r[0]), "result, case {n}: {}", p[0]);
        }
        let calls = if h.0.is_empty() { "-".to_string() } else { h.0.join(" ; ") };
        assert_eq!(calls, r[1], "calls, case {n}: {}", p[0]);
        if m.r32(daggerfall::object::POOL_LEFT) > left {
            deleted += 1;
        }
        let mut ds = common::digests(m, &at, &SIZES);
        let mc: Vec<u8> = MC.iter().flat_map(|&(a, s)| m.mem[a as usize..a as usize + s].to_vec()).collect();
        ds.push_str(&format!(" {:08x}", common::fnv(&mc)));
        for (a, s) in GLOBALS {
            let v: String = m.mem[a as usize..a as usize + s].iter().rev().map(|b| format!("{b:02x}")).collect();
            ds.push_str(&format!(" {v}"));
        }
        ds.push_str(&format!(" {:x} {}", m.r32(SEED), pw.digests()));
        assert_eq!(ds, p[4], "state, case {n}: {}", p[0]);
        cases += 1;
    }
    assert_eq!(cases, 5000);
    assert!(deleted > 20, "{deleted} gold items deleted");
}
