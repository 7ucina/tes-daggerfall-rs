//! crime.c against the original (harness/gen_crime.py).
use daggerfall::crime::*;
use daggerfall::damage::{HitHooks, ScreenHooks, YieldHooks};
use daggerfall::time::TimeHooks;
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
use std::collections::VecDeque;
mod common;
use common::hex;

const P: u32 = 0x30_0000;
const IMG: u32 = 0x31_0000;
const SCR: u32 = 0x33_0000;
const WORLD_BUF: u32 = 0x30_1000;
const PRIS: u32 = 0x34_0000;
const AIM: u32 = 0x36_0000;
/// hitblack.txt's attacker (harness/gen_crime.py ATT, inside AIM).
const ATT: u32 = 0x36_3C00;
const PSIZE: usize = 0x400;
const PRIS_SIZE: usize = 0xFD00;
/// Zeroed every case, digested after GLOBALS (harness/gen_crime.py MORE).
const MORE: [(u32, usize); 13] = [
    (0x18_DC00, 0x40),
    (0x19_03A0, 0x40),
    (0x19_5D00, 0x50),
    (0x19_9780, 4),
    (0x19_5F68, 0x20),
    (0x1A_3F30, 0x30),
    (0x1A_51E8, 0x40),
    (0x14_294C, 2),
    (WORLD_BUF, 0x1000),
    (0x30_5000, 0x1000),
    (0x30_6000, 0x20),
    (AIM, 0x4000),
    (0x18_8A90, 0x40),
];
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
    img: VecDeque<u32>,
    tlog: Vec<String>,
    /// The clock C9F08 answers: the next value, then the steps (the last
    /// repeats).
    clk: Vec<u32>,
    /// hitblack.txt: 5B772's answer.
    has: u32,
}

impl Rec {
    fn log(&mut self, m: &Machine, s: String) {
        if m.stopped() {
            return; // no calls past the fault (Machine::stopped)
        }
        self.calls.push(s);
    }
}

impl TimeHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if m.stopped() {
            return 0; // no time passing logged past a fault (every stub answers 0)
        }
        let v = common::time_call(&mut self.tlog, addr, args);
        if addr == 0x3_42E3 {
            // the keeper runs for real (noted in the time log first)
            return daggerfall::quest::building_keeper(m, args[0]);
        }
        v
    }
    // gen_crime runs without the game's files: the rumours are stubs
    fn real_rumours(&self) -> bool {
        false
    }
}

impl ScreenHooks for Rec {
    fn screen(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let mut line = format!("s{addr:x}");
        for a in args {
            line += &format!(" {a:x}");
        }
        if addr == 0xC_D53C {
            line += &format!(" {:x}", m.r16(0x14_294C));
        }
        let ret = match addr {
            0x1_1870 => Some(0x5150),
            0xA_277F => Some(0x277F),
            0xC_9F08 => {
                let v = self.clk[0];
                self.clk[0] = v.wrapping_add(self.clk[1]);
                if self.clk.len() > 2 {
                    self.clk.remove(1);
                }
                Some(v)
            }
            _ => None,
        };
        if let Some(v) = ret {
            line += &format!(" ={v:x}");
        }
        self.log(m, line);
        ret.unwrap_or(0)
    }
}

impl YieldHooks for Rec {
    fn die(&mut self, m: &mut Machine, obj: u32) -> Option<()> {
        self.log(m, format!("die {obj:x}"));
        Some(())
    }
    fn open_case(&mut self, m: &mut Machine, crime: u32) -> Option<()> {
        open_case(m, self, crime).map(|_| ())
    }
}

/// hitblack.txt: monster_hit's callees as gen_crime stubs them; the
/// black-out 2F369 is HitHooks' real default, its time passing and screen
/// answered as the crime cases answer them.
impl HitHooks for Rec {
    fn disease(&mut self, m: &mut Machine, target: u32, table: u32) {
        self.log(m, format!("dis {target:x} {table:x}"));
    }
    fn has_effect(&mut self, m: &mut Machine, target: u32, effect: u32) -> u32 {
        let v = self.has;
        self.log(m, format!("has {target:x} {effect:x} {v:x}"));
        v
    }
    fn add_effect(&mut self, m: &mut Machine, attacker: u32, target: u32, effect: u32) {
        self.log(m, format!("add {attacker:x} {target:x} {effect:x}"));
    }
    fn hit_time(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        TimeHooks::call(self, m, addr, args)
    }
    fn hit_real_rumours(&self) -> bool {
        TimeHooks::real_rumours(self)
    }
    fn hit_screen(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        ScreenHooks::screen(self, m, addr, args)
    }
}

impl CrimeHooks for Rec {
    fn leave_building(&mut self, m: &mut Machine, a: u32, b: u32, c: u32, d: u32) -> Option<()> {
        // gen_crime stubs 876AD whole
        self.log(m, format!("leave {a:x} {b:x} {c:x} {d:x}"));
        Some(())
    }
    fn load_image(&mut self, m: &mut Machine, name: u32, b: u32) -> u32 {
        let v = self.img.pop_front().unwrap();
        self.log(m, format!("img {name:x} {b:x} {v:x}"));
        v
    }
    fn show(&mut self, m: &mut Machine, a: u32) {
        self.log(m, format!("show {a:x}"));
    }
    fn message(&mut self, m: &mut Machine, id: u32, a: u32) {
        self.log(m, format!("msg {id:x} {a:x}"));
    }
    fn after_walk(&mut self, m: &mut Machine) {
        self.log(m, "after".into());
    }
    fn ask(&mut self, m: &mut Machine, a: [u32; 7]) {
        let t: Vec<String> = a.iter().map(|v| format!("{v:x}")).collect();
        self.log(m, format!("ask {}", t.join(" ")));
    }
    fn faction_event(&mut self, m: &mut Machine, f: u32, d: u32) {
        self.log(m, format!("event {f:x} {d:x}"));
    }
    fn release(&mut self, m: &mut Machine, p: u32, f: u32, l: u32) {
        self.log(m, format!("free {p:x} {f:x} {l:x}"));
    }
    fn delete_object(&mut self, m: &mut Machine, o: u32) {
        self.log(m, format!("del {o:x}"));
    }
}

fn digest(m: &Machine, a: u32, n: usize) -> String {
    format!("{:08x}", common::fnv(&m.mem[a as usize..a as usize + n]))
}

#[test]
fn matches_original() {
    run("crime.txt", 5600, true);
}

/// A monster's hit 2F02C whose fatigue drain runs the black-out 2F369 for
/// real (HitHooks' default; gen_hitblack.py).
#[test]
fn hit_black_out() {
    run("hitblack.txt", 160, false);
}

fn run(file: &str, expect: usize, need_faults: bool) {
    let Some(mut m) = common::machine() else { return };
    let dgroup = m.mem[0x17_0000..0x1B_6000].to_vec();
    let mut cases = 0;
    let mut faults = 0;
    for line in common::vectors(file).lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let (kind, n, seed, arg) = (head[0], head[1].parse::<u64>().unwrap(), hex(head[2]), hex(head[3]));
        m.mem[0x17_0000..0x1B_6000].copy_from_slice(&dgroup);
        m.mem[P as usize..P as usize + PSIZE].copy_from_slice(&common::fill(n * 8, PSIZE));
        m.mem[SCR as usize..SCR as usize + 64000].fill(0);
        let tile = common::fill(n * 8 + 7, 256);
        for k in 0..250 {
            let at = IMG as usize + 256 * k;
            m.mem[at..at + 256].copy_from_slice(&tile);
        }
        for (a, k) in GLOBALS.iter().chain(MORE.iter()) {
            m.mem[*a as usize..*a as usize + k].fill(0);
        }
        m.mem[PRIS as usize..PRIS as usize + PRIS_SIZE].copy_from_slice(&common::fill(n * 8 + 9, PRIS_SIZE));
        let mut region_rec = 0;
        for s in p[1].split(' ') {
            let f: Vec<u32> = s.split(':').map(hex).collect();
            let (a, size, v) = (f[0], f[1] as usize, f[2]);
            m.mem[a as usize..a as usize + size].copy_from_slice(&v.to_le_bytes()[..size]);
            if a == REGION {
                region_rec = REGIONS + v * 0x50;
            }
        }
        common::faction_tree(&mut m, p[5]);
        let mut img = if kind == "step" || kind == "serve" { vec![PRIS] } else { vec![IMG, PRIS] };
        if let Some(c) = p[2].split(' ').find_map(|t| t.strip_prefix("img:")) {
            img = c.split(':').map(hex).collect();
        }
        let mut clk = vec![0, 1];
        if let Some(c) = p[2].split(' ').find_map(|t| t.strip_prefix("clk:")) {
            clk = c.split(':').map(hex).collect();
        }
        let has = p[2].split(' ').find_map(|t| t.strip_prefix("has:")).map_or(0, hex);
        let mut h = Rec {
            img: VecDeque::from(img),
            clk,
            has,
            ..Default::default()
        };
        m.w32(SEED, seed);
        let res = match kind {
            "open" | "opensong" | "openesc" => open_case(&mut m, &mut h, arg),
            "step" => court_step(&mut m, &mut h).map(|_| 0),
            "persona" => {
                persona(&mut m, arg);
                Some(0)
            }
            "restore" => {
                restore(&mut m);
                Some(0)
            }
            "convict" => convict(&mut m, &mut h).map(|_| 0),
            "offence" => offence(&mut m, &mut h).map(|_| 0),
            "end" => end_court(&mut m, &mut h).map(|_| 0),
            "clear" => {
                clear_people(&mut m, &mut h);
                Some(0)
            }
            "guards" => Some(daggerfall::damage::guards_near(&mut m)),
            "yield" => daggerfall::damage::surrender(&mut m, &mut h, arg).map(|_| 0),
            "flash" => {
                daggerfall::damage::hurt_flash(&mut m, &mut h, arg as i32);
                Some(0)
            }
            "black" => daggerfall::damage::black_out(&mut m, &mut h).map(|_| 0),
            "hitblack" => common::run(&mut m, |m| {
                daggerfall::damage::monster_hit(m, &mut h, ATT, P);
                Some(0)
            }),
            "keeper" => Some(daggerfall::quest::building_keeper(&mut m, AIM + 0x40)),
            "putout" => put_out(&mut m, WORLD_BUF, arg),
            "song" => {
                daggerfall::sound::play_music(&mut m, &mut h, AIM + 0x60);
                Some(0)
            }
            "serve" => serve(&mut m, &mut h, arg).map(|_| 0),
            "walk" => clear_guards(&mut m, WORLD_BUF).map(|_| 0),
            o => panic!("{o}"),
        };
        // where the original faults (time passing over the random world)
        // nothing else is compared
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        let Some(res) = res else {
            assert_eq!(m.exit_code, None, "the port ended the game where the original faulted");
            if p[3] == "hang" || !m.latched() {
                // a hang, or a modelled stop: the result only
                assert!(p[3] == "hang" || p[3].starts_with("fault "), "{kind} case {n}");
                cases += 1;
                continue;
            }
            // the calls, time passing and state up to the fault
            assert_eq!(format!("fault {calls} {}", common::time_digest(&h.tlog)), p[3], "{kind} case {n}");
            faults += 1;
            let mut ds = vec![digest(&m, P, PSIZE), digest(&m, region_rec, 0x50), digest(&m, SCR, 64000)];
            ds.extend(GLOBALS.iter().chain(MORE.iter()).map(|&(a, k)| digest(&m, a, k)));
            ds.push(digest(&m, PRIS, PRIS_SIZE));
            ds.push(format!("{:x}", m.r32(SEED)));
            assert_eq!(ds.join(" "), p[4], "state at the fault, {kind} case {n}");
            cases += 1;
            continue;
        };
        assert!(!p[3].starts_with("fault") && p[3] != "hang", "{kind} case {n}: the original faulted");
        assert_eq!(format!("{res:x} {calls} {}", common::time_digest(&h.tlog)), p[3], "{kind} case {n}");
        let mut ds = vec![digest(&m, P, PSIZE), digest(&m, region_rec, 0x50), digest(&m, SCR, 64000)];
        ds.extend(GLOBALS.iter().chain(MORE.iter()).map(|&(a, k)| digest(&m, a, k)));
        ds.push(digest(&m, PRIS, PRIS_SIZE));
        ds.push(format!("{:x}", m.r32(SEED)));
        assert_eq!(ds.join(" "), p[4], "{kind} case {n}: {}", p[3]);
        cases += 1;
    }
    assert_eq!(cases, expect);
    eprintln!("fault lines compared: {faults}");
    assert!(!need_faults || faults > 0, "no fault line latched");
}
