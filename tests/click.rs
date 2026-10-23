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
const DG: usize = 0x17_0000;
const DGEND: usize = 0x1B_4000;

struct Rec {
    calls: Vec<String>,
    npc: u32,
    name: u32,
    building: u32,
    quest: u32,
    closed: u32,
    yes: u32,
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
    fn give(&mut self, _: &mut Machine, o: u32) {
        self.log("G", &[o]);
    }
    fn open_window(&mut self, _: &mut Machine, o: u32, a: u32, k: u32) {
        self.log("W", &[o, a, k]);
    }
    fn npc_id(&mut self, _: &mut Machine, n: u32) -> u32 {
        let v = self.npc;
        self.log("D", &[n, v]);
        v
    }
    fn npc_click(&mut self, _: &mut Machine, n: u32) {
        self.log("T", &[n]);
    }
    fn person_name(&mut self, _: &mut Machine, n: u32) -> u32 {
        let v = self.name;
        self.log("P", &[n, v]);
        v
    }
    fn cast(&mut self, _: &mut Machine, s: u32, t: u32, f: u32) {
        self.log("K", &[s, t, f]);
    }
    fn delete(&mut self, _: &mut Machine, o: u32) {
        self.log("X", &[o]);
    }
    fn steal(&mut self, _: &mut Machine, o: u32) {
        self.log("A", &[o]);
    }
    fn switch(&mut self, _: &mut Machine, o: u32, s: u32) {
        self.log("V", &[o, s]);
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
    fn person_click(&mut self, _: &mut Machine, o: u32) {
        self.log("Z", &[o]);
    }
    fn fill_chest(&mut self, _: &mut Machine, o: u32) {
        self.log("J", &[o]);
    }
    fn chest_opened(&mut self, _: &mut Machine, o: u32) {
        self.log("j", &[o]);
    }
    fn enter_shop(&mut self, _: &mut Machine, a: u32, r: u32, b: u32) {
        self.log("p", &[a, r, b]);
    }
    fn enter(&mut self, _: &mut Machine, a: u32, r: u32, b: u32) {
        self.log("q", &[a, r, b]);
    }
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let dgroup = m.mem[DG..DGEND].to_vec();
    let mut cases = 0;
    for line in common::vectors("click.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let h: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = h[0].parse().unwrap();
        let op = h[1];
        m.mem[DG..DGEND].copy_from_slice(&dgroup);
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
        let mut r = Rec { calls: Vec::new(), npc: ans[0], name: ans[1], building: ans[2], quest: ans[3], closed: ans[4], yes: ans[5] };
        let stale = ans[6];
        m.w32(SEED, hex(h[2]));
        let a1 = hex(h[3]);
        let res: Option<u32> = match op {
            "lock" => Some(pick_lock(&mut m, &mut r, OBJ)),
            "pickup" => {
                pick_up(&mut m, &mut r, OBJ).unwrap();
                None
            }
            "treasure" => Some(treasure_count(&mut m, OBJ)),
            "item" => {
                click_item(&mut m, &mut r, OBJ).unwrap();
                None
            }
            "npc" => {
                click_npc(&mut m, &mut r, OBJ).unwrap();
                None
            }
            "creature" => {
                click_creature(&mut m, &mut r, OBJ);
                None
            }
            "switch" => {
                click_switch(&mut m, &mut r, OBJ);
                None
            }
            "door" => {
                click_door(&mut m, &mut r, a1, OBJ, stale);
                None
            }
            "corpse" => {
                click_corpse(&mut m, &mut r, OBJ).unwrap();
                None
            }
            "person" => {
                click_person(&mut m, &mut r, OBJ);
                None
            }
            "chest" => {
                click_chest(&mut m, &mut r, OBJ);
                None
            }
            "enter" => {
                enter_building(&mut m, &mut r, a1, REC, a1 ^ 0x5555);
                None
            }
            "hasid" => Some(has_id(&m, ans[7])),
            "feature" => Some(region_feature(&mut m)),
            o => panic!("{o}"),
        };
        if let Some(v) = res {
            assert_eq!(format!("{v:x}"), p[3], "result: {line:.200}");
        }
        let calls = if r.calls.is_empty() { "-".to_string() } else { r.calls.join(" ; ") };
        assert_eq!(calls, p[4], "calls: {line:.200}");
        let mut ds: Vec<String> = BUFS
            .iter()
            .map(|&(a, s)| format!("{:08x}", common::fnv(&m.mem[a as usize..a as usize + s])))
            .collect();
        ds.push(format!("{:08x}", common::fnv(&m.mem[DG..DGEND])));
        ds.push(format!("{:x}", m.r32(SEED)));
        assert_eq!(ds.join(" "), p[5], "digests ({op} case {n})");
        cases += 1;
    }
    assert_eq!(cases, 6000);
}
