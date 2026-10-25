//! click.c's handlers and the lockpick roll against the original
//! (harness/gen_click.py).
use daggerfall::click::*;
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
mod common;
use common::hex;

const BUFS: [(u32, usize); 11] = [
    (0x30_0000, 0x400),
    (0x30_1000, 0x200),
    (0x30_2000, 0x300),
    (0x30_3000, 0x400),
    (0x30_4000, 0x200),
    (0x30_5000, 0x40),
    (0x30_6000, 0x10),
    (0x30_7000, 0x300),
    (0x30_8000, 0x20),
    (0x30_9000, 0x100),
    (0x30_A000, 0x100),
];
const OBJ: u32 = 0x30_2000;
const REC: u32 = 0x30_5000;

struct Rec {
    calls: Vec<String>,
    npc: u32,
    name: u32,
    building: u32,
    quest: u32,
    closed: u32,
    yes: u32,
    /// 41347's and 6328F's answers (the attack's stealing and doors)
    seen: u32,
    hears: u32,
}

impl Rec {
    fn log(&mut self, tag: &str, regs: &[u32]) {
        let mut s = tag.to_string();
        for r in regs {
            s.push_str(&format!(" {r:x}"));
        }
        self.calls.push(s);
    }
}

/// The building flows' callees: those gen_click records under a tag of its
/// own (the click's hooks) in that form, the rest as 'addr regs'.
impl daggerfall::building::BuildingHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            0x7_CBA1 => self.message(m, args[0]),
            0x3_EC2A => self.notice(m, args[0], args[1]),
            0x6_9938 => self.sound(m, args[0], args[1], args[2]),
            0x6_4589 => self.lock_sound(m, args[0], args[1]),
            0x5_9973 => return self.npc_id(m, args[0]),
            0x3_F09F => return self.quest_call(m, addr, args),
            _ => {
                self.log(&format!("{addr:x}"), args);
                if addr == 0x12_B136 {
                    m.w8(0x12_AC00, 0);
                }
            }
        }
        0
    }
}

impl ClickHooks for Rec {
    fn message(&mut self, _: &mut Machine, t: u32) {
        self.log("M", &[t]);
    }
    fn far(&mut self, _: &mut Machine, t: u32) {
        self.log("F", &[t]);
    }
    fn notice(&mut self, _: &mut Machine, t: u32, f: u32) {
        self.log("N", &[t, f]);
    }
    fn lock_sound(&mut self, _: &mut Machine, o: u32, k: u32) {
        self.log("L", &[o, k]);
    }
    fn sound(&mut self, _: &mut Machine, id: u32, o: u32, v: u32) {
        self.log("S", &[id, o, v]);
    }
    fn describe_item(&mut self, _: &mut Machine, b: u32) {
        self.log("I", &[b]);
    }
    fn describe_creature(&mut self, _: &mut Machine, b: u32, r: u32) {
        self.log("C", &[b, r]);
    }
    fn quest_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.log(&format!("E{addr:x}"), args);
        // the question box answers into [196271]
        if addr == 0x3_F09F && args[1] == 5 {
            m.w8(0x19_6271, self.yes as u8);
        }
        0
    }
    fn npc_id(&mut self, _: &mut Machine, n: u32) -> u32 {
        let v = self.npc;
        self.log("D", &[n, v]);
        v
    }
    fn person_name(&mut self, _: &mut Machine, n: u32) -> u32 {
        let v = self.name;
        self.log("P", &[n, v]);
        v
    }
    fn cast(&mut self, _: &mut Machine, s: u32, t: u32, f: u32) {
        self.log("K", &[s, t, f]);
    }
    fn attack_call(&mut self, _: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            0x4_1347 => {
                let v = self.seen;
                self.log("G", &[v]);
                v
            }
            0x6_328F => {
                let v = self.hears;
                let mut a = args.to_vec();
                a.push(v);
                self.log("h", &a);
                v
            }
            0x4_01F1 => {
                self.log("a", args);
                0
            }
            _ => panic!("attack_call {addr:x}"),
        }
    }
    fn building(&mut self, _: &mut Machine, o: u32) -> u32 {
        let v = self.building;
        self.log("B", &[o, v]);
        v
    }
    fn quest_building(&mut self, _: &mut Machine, c: u32) -> u32 {
        let v = self.quest;
        self.log("Q", &[c, v]);
        v
    }
    fn closed(&mut self, _: &mut Machine) -> u32 {
        let v = self.closed;
        self.log("O", &[v]);
        v
    }
    fn guards(&mut self, _: &mut Machine, n: u32) {
        self.log("U", &[n]);
    }
    fn ship(&mut self, _: &mut Machine) {
        self.log("H", &[]);
    }
    fn door(&mut self, _: &mut Machine, a: u32, o: u32) {
        self.log("Y", &[a, o]);
    }
    fn fill_chest(&mut self, _: &mut Machine, o: u32) {
        self.log("J", &[o]);
    }
    fn chest_opened(&mut self, _: &mut Machine, o: u32) {
        self.log("j", &[o]);
    }
}

#[test]
fn matches_original() {
    let Some(mut pw) = common::PoolWorld::new() else { return };
    let (mut cases, mut given, mut deleted) = (0, 0, 0);
    for line in common::vectors("click.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let h: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = h[0].parse().unwrap();
        let op = h[1];
        // the pool world: the player's containers, and a held spell
        // object (every fourth with a child)
        pw.restore();
        pw.player();
        let world = pw.m.r32(common::WORLD);
        let held = pw.child(world, 0x59);
        if n % 4 == 0 {
            pw.child(held, 0x10);
        }
        let m = &mut pw.m;
        for (k, &(a, size)) in BUFS.iter().enumerate() {
            m.mem[a as usize..a as usize + size].copy_from_slice(&common::fill(n * 16 + k as u64, size));
        }
        for o in p[1].split(' ') {
            let f: Vec<&str> = o.split(':').collect();
            let a = hex(f[0]);
            match f[1] {
                "z" => m.mem[a as usize..(a + hex(f[2])) as usize].fill(0),
                "1" => m.w8(a, hex(f[2]) as u8),
                "2" => m.w16(a, hex(f[2]) as u16),
                _ => m.w32(a, hex(f[2])),
            }
        }
        let ans: Vec<u32> = p[2].split(' ').map(hex).collect();
        let mut r = Rec {
            calls: Vec::new(),
            npc: ans[0],
            name: ans[1],
            building: ans[2],
            quest: ans[3],
            closed: ans[4],
            yes: ans[5],
            seen: ans[7],
            hears: ans[8],
        };
        let stale = ans[6];
        m.w32(SEED, hex(h[2]));
        let a1 = hex(h[3]);
        let left = m.r32(daggerfall::object::POOL_LEFT);
        let res: Option<u32> = match op {
            "lock" => Some(pick_lock(m, &mut r, OBJ)),
            "pickup" => {
                if pick_up(m, &mut r, OBJ).is_none() {
                    assert_eq!(p[3], "fault", "{line:.200}");
                    assert_eq!(pw.m.exit_code, None, "the port ended the game where the original faulted");
                    cases += 1;
                    continue;
                }
                None
            }
            "treasure" => Some(treasure_count(m, OBJ)),
            "item" => {
                if click_item(m, &mut r, OBJ).is_none() {
                    assert_eq!(p[3], "fault", "{line:.200}");
                    assert_eq!(pw.m.exit_code, None, "the port ended the game where the original faulted");
                    cases += 1;
                    continue;
                }
                None
            }
            "npc" => {
                if click_npc(m, &mut r, OBJ).is_none() {
                    assert_eq!(p[3], "fault", "{line:.200}");
                    assert_eq!(pw.m.exit_code, None, "the port ended the game where the original faulted");
                    cases += 1;
                    continue;
                }
                None
            }
            "creature" => {
                if click_creature(m, &mut r, OBJ).is_none() {
                    assert_eq!(p[3], "fault", "{line:.200}");
                    assert_eq!(pw.m.exit_code, None, "the port ended the game where the original faulted");
                    cases += 1;
                    continue;
                }
                None
            }
            "switch" => {
                if click_switch(m, &mut r, OBJ).is_none() {
                    assert_eq!(p[3], "fault", "{line:.200}");
                    assert_eq!(m.exit_code, None, "the port ended the game where the original faulted");
                    cases += 1;
                    continue;
                }
                None
            }
            "door" => {
                if click_door(m, &mut r, a1, OBJ, stale).is_none() {
                    assert_eq!(p[3], "fault", "{line:.200}");
                    assert_eq!(m.exit_code, None, "the port ended the game where the original faulted");
                    cases += 1;
                    continue;
                }
                None
            }
            "corpse" => {
                if click_corpse(m, &mut r, OBJ).is_none() {
                    assert_eq!(p[3], "fault", "{line:.200}");
                    assert_eq!(m.exit_code, None, "the port ended the game where the original faulted");
                    cases += 1;
                    continue;
                }
                None
            }
            "person" => {
                if click_person(m, &mut r, OBJ).is_none() {
                    assert_eq!(p[3], "fault", "{line:.200}");
                    assert_eq!(m.exit_code, None, "the port ended the game where the original faulted");
                    cases += 1;
                    continue;
                }
                None
            }
            "chest" => {
                if click_chest(m, &mut r, OBJ).is_none() {
                    assert_eq!(p[3], "fault", "{line:.200}");
                    assert_eq!(m.exit_code, None, "the port ended the game where the original faulted");
                    cases += 1;
                    continue;
                }
                None
            }
            "enter" => {
                if enter_building(m, &mut r, OBJ, REC, a1 ^ 0x5555).is_none() {
                    assert_eq!(p[3], "fault", "{line:.200}");
                    assert_eq!(m.exit_code, None, "the port ended the game where the original faulted");
                    cases += 1;
                    continue;
                }
                None
            }
            "hasid" => Some(has_id(m, ans[9])),
            "feature" => Some(region_feature(m)),
            o => panic!("{o}"),
        };
        // the port carried on: the original must not have faulted (the ops
        // without a result value would otherwise pass on calls and digests)
        assert_ne!(p[3], "fault", "the port carried on where the original faulted: {line:.200}");
        if let Some(v) = res {
            assert_eq!(format!("{v:x}"), p[3], "result: {line:.200}");
        }
        let calls = if r.calls.is_empty() { "-".to_string() } else { r.calls.join(" ; ") };
        assert_eq!(calls, p[4], "calls: {line:.200}");
        let mut ds: Vec<String> = BUFS
            .iter()
            .map(|&(a, s)| format!("{:08x}", common::fnv(&m.mem[a as usize..a as usize + s])))
            .collect();
        if m.r32(OBJ + 0x43) != 0 {
            given += 1;
        }
        if m.r32(daggerfall::object::POOL_LEFT) > left {
            deleted += 1;
        }
        let seed = m.r32(SEED);
        ds.push(pw.digests());
        ds.push(format!("{seed:x}"));
        assert_eq!(ds.join(" "), p[5], "digests ({op} case {n})");
        cases += 1;
    }
    assert_eq!(cases, 6520); // 6000 random, 280 + 240 aimed
    assert!(given > 100 && deleted > 30, "{given} items given, {deleted} held spells deleted");
}
