//! crime.c against the original (harness/gen_crime.py).
use daggerfall::crime::*;
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
use std::collections::VecDeque;
mod common;
use common::hex;

const P: u32 = 0x30_0000;
const IMG: u32 = 0x31_0000;
const SCR: u32 = 0x33_0000;
const PSIZE: usize = 0x400;
const GLOBALS: [(u32, usize); 11] = [
    (0x18_7CA8, 1),
    (0x19_0500, 0x20),
    (0x19_0C80, 0x180),
    (0x19_40D0, 8),
    (0x19_5AA0, 4),
    (0x19_5B10, 0xF0),
    (0x19_5D60, 0x20),
    (0x19_5F30, 8),
    (0x19_6260, 0x60),
    (0x19_6B00, 0x10),
    (0x1A_4A70, 8),
];

#[derive(Default)]
struct Rec {
    calls: Vec<String>,
    gold: VecDeque<u32>,
    img: VecDeque<u32>,
    item: VecDeque<u32>,
    afford: VecDeque<u32>,
    wealth: VecDeque<u32>,
    faction: VecDeque<u32>,
}

impl Rec {
    fn log(&mut self, s: String) {
        self.calls.push(s);
    }
}

impl CrimeHooks for Rec {
    fn sound(&mut self, _: &mut Machine, s: u32) {
        self.log(format!("snd {s:x}"));
    }
    fn leave_building(&mut self, _: &mut Machine, a: u32, b: u32, c: u32, d: u32) {
        self.log(format!("leave {a:x} {b:x} {c:x} {d:x}"));
    }
    fn gold(&mut self, _: &mut Machine) -> u32 {
        let v = self.gold.pop_front().unwrap();
        self.log(format!("gold {v:x}"));
        v
    }
    fn load_image(&mut self, _: &mut Machine, name: u32, b: u32) -> u32 {
        let v = self.img.pop_front().unwrap();
        self.log(format!("img {name:x} {b:x} {v:x}"));
        v
    }
    fn show(&mut self, _: &mut Machine, a: u32) {
        self.log(format!("show {a:x}"));
    }
    fn find_item(&mut self, _: &mut Machine, kind: u32) -> u32 {
        let v = self.item.pop_front().unwrap();
        self.log(format!("item {kind:x} {v:x}"));
        v
    }
    fn message(&mut self, _: &mut Machine, id: u32, a: u32) {
        self.log(format!("msg {id:x} {a:x}"));
    }
    fn walk(&mut self, _: &mut Machine, root: u32, cb: u32) {
        self.log(format!("walk {root:x} {cb:x}"));
    }
    fn after_walk(&mut self, _: &mut Machine) {
        self.log("after".into());
    }
    fn ask(&mut self, _: &mut Machine, a: [u32; 7]) {
        let t: Vec<String> = a.iter().map(|v| format!("{v:x}")).collect();
        self.log(format!("ask {}", t.join(" ")));
    }
    fn can_afford(&mut self, _: &mut Machine, g: u32) -> u32 {
        let v = self.afford.pop_front().unwrap();
        self.log(format!("afford {g:x} {v:x}"));
        v
    }
    fn wealth(&mut self, _: &mut Machine) -> u32 {
        let v = self.wealth.pop_front().unwrap();
        self.log(format!("wealth {v:x}"));
        v
    }
    fn take_gold(&mut self, _: &mut Machine, g: u32) {
        self.log(format!("take {g:x}"));
    }
    fn owe(&mut self, _: &mut Machine, d: u32, r: u32) {
        self.log(format!("owe {d:x} {r:x}"));
    }
    fn put_out(&mut self, _: &mut Machine, w: u32, k: u32) {
        self.log(format!("out {w:x} {k:x}"));
    }
    fn serve(&mut self, _: &mut Machine, d: u32) {
        self.log(format!("serve {d:x}"));
    }
    fn region_faction(&mut self, _: &mut Machine, r: u32, k: u32) -> u32 {
        let v = self.faction.pop_front().unwrap();
        self.log(format!("faction {r:x} {k:x} {v:x}"));
        v
    }
    fn faction_event(&mut self, _: &mut Machine, f: u32, d: u32) {
        self.log(format!("event {f:x} {d:x}"));
    }
    fn pass_time(&mut self, _: &mut Machine, t: u32) {
        self.log(format!("time {t:x}"));
    }
    fn release(&mut self, _: &mut Machine, p: u32, f: u32, l: u32) {
        self.log(format!("free {p:x} {f:x} {l:x}"));
    }
    fn delete_object(&mut self, _: &mut Machine, o: u32) {
        self.log(format!("del {o:x}"));
    }
}

fn digest(m: &Machine, a: u32, n: usize) -> String {
    format!("{:08x}", common::fnv(&m.mem[a as usize..a as usize + n]))
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let mut cases = 0;
    for line in include_str!("vectors/crime.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let (kind, n, seed, arg) = (head[0], head[1].parse::<u64>().unwrap(), hex(head[2]), hex(head[3]));
        m.mem[P as usize..P as usize + PSIZE].copy_from_slice(&common::fill(n * 8, PSIZE));
        m.mem[SCR as usize..SCR as usize + 64000].fill(0);
        let tile = common::fill(n * 8 + 7, 256);
        for k in 0..250 {
            let at = IMG as usize + 256 * k;
            m.mem[at..at + 256].copy_from_slice(&tile);
        }
        for (a, k) in GLOBALS {
            m.mem[a as usize..a as usize + k].fill(0);
        }
        let mut region_rec = 0;
        for s in p[1].split(' ') {
            let f: Vec<u32> = s.split(':').map(hex).collect();
            let (a, size, v) = (f[0], f[1] as usize, f[2]);
            m.mem[a as usize..a as usize + size].copy_from_slice(&v.to_le_bytes()[..size]);
            if a == REGION {
                region_rec = REGIONS + v * 0x50;
            }
        }
        let a: Vec<u32> = p[2].split(' ').map(hex).collect();
        let mut h = Rec {
            gold: VecDeque::from(vec![a[0], a[0]]),
            img: VecDeque::from(vec![IMG]),
            item: VecDeque::from(vec![a[1], a[2]]),
            afford: VecDeque::from(vec![a[3]]),
            wealth: VecDeque::from(vec![a[4]]),
            faction: VecDeque::from(vec![a[5]]),
            ..Default::default()
        };
        m.w32(SEED, seed);
        let res = match kind {
            "open" => open_case(&mut m, &mut h, arg),
            "step" => {
                court_step(&mut m, &mut h);
                0
            }
            "persona" => {
                persona(&mut m, arg);
                0
            }
            "restore" => {
                restore(&mut m);
                0
            }
            "convict" => {
                convict(&mut m, &mut h);
                0
            }
            "offence" => {
                offence(&mut m, &mut h);
                0
            }
            "end" => {
                end_court(&mut m, &mut h);
                0
            }
            "clear" => {
                clear_people(&mut m, &mut h);
                0
            }
            o => panic!("{o}"),
        };
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(format!("{res:x} {calls}"), p[3], "{kind} case {n}");
        let mut ds = vec![digest(&m, P, PSIZE), digest(&m, region_rec, 0x50), digest(&m, SCR, 64000)];
        ds.extend(GLOBALS.iter().map(|&(a, k)| digest(&m, a, k)));
        ds.push(format!("{:x}", m.r32(SEED)));
        assert_eq!(ds.join(" "), p[4], "{kind} case {n}: {}", p[3]);
        cases += 1;
    }
    assert_eq!(cases, 6000);
}
