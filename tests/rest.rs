//! rest.c against the original (harness/gen_rest.py).
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
use daggerfall::rest::*;
use daggerfall::time::TimeHooks;
mod common;
use common::hex;

const BUFS: [u32; 4] = [0x30_0000, 0x30_1000, 0x30_2000, 0x30_3000];
const ITEM: u32 = 0x30_4000;
const BLD: u32 = 0x30_3000;
const SIZE: usize = 0x400;
const GLOBALS: [(u32, u32); 19] = [
    (0x12_B508, 1), (0x19_62A4, 1), (0x19_5CDC, 4), (0x1A_4A24, 4), (0x19_627E, 1), (0x19_5AF0, 4),
    (0x1A_4A2C, 1), (0x1A_4A28, 4), (0x19_6274, 1), (0x19_6272, 1), (0x19_0D1A, 1), (0x19_0DD0, 2),
    (0x19_0CBC, 4), (0x18_7CA8, 1), (0x19_6299, 1), (0x19_5F6A, 0x47), (0x19_5B84, 4), (0x1A_A644, 4),
    (0x1A_A648, 4),
];

/// Scripted answers, and the calls in emu.record's format.
struct Rec {
    calls: Vec<String>,
    tlog: Vec<String>,
    building: u32,
    image: u32,
}

impl TimeHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        // past a fault or the port's bound the original made no more calls
        if m.stopped() {
            return 0;
        }
        // 72360 is rest.c's own (run for real); gen_rest's own stub of
        // 3EC2A takes the time code's call too
        if addr == 0x7_2360 {
            let _ = tick_fatigue(m, self);
            return 0;
        }
        if addr == 0x3_EC2A {
            self.calls.push(format!("N {:x} {:x}", args[0], args[1]));
            return 0;
        }
        common::time_call(&mut self.tlog, addr, args)
    }
    // gen_rest runs without the game's files: the rumours are stubs
    fn real_rumours(&self) -> bool {
        false
    }
}

impl RestHooks for Rec {
    fn message(&mut self, m: &mut Machine, id: u32) {
        common::log(m, &mut self.calls, format!("M {id:x} 1"));
    }
    fn notice(&mut self, m: &mut Machine, text: u32, kind: u32) {
        common::log(m, &mut self.calls, format!("N {text:x} {kind:x}"));
    }
    fn sound(&mut self, m: &mut Machine, id: u32, obj: u32, vol: u32) {
        common::log(m, &mut self.calls, format!("S {id:x} {obj:x} {vol:x}"));
    }
    fn draw_breath(&mut self, m: &mut Machine, x: u32, y: u32, w: u32, h: u32) {
        common::log(m, &mut self.calls, format!("B {x:x} {y:x} {w:x} {h:x}"));
    }
    fn building(&mut self, m: &mut Machine, object: u32) -> u32 {
        common::log(m, &mut self.calls, format!("G {object:x} {:x}", self.building));
        self.building
    }
    fn warn(&mut self, m: &mut Machine, n: u32) {
        common::log(m, &mut self.calls, format!("W {n:x}"));
    }
    fn load_image(&mut self, m: &mut Machine, name: u32) -> u32 {
        common::log(m, &mut self.calls, format!("I {name:x} 0 {:x}", self.image));
        self.image
    }
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let dgroup = m.mem[0x17_0000..0x1B_6000].to_vec();
    let mut cases = 0;
    for line in common::vectors("rest.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = a[1].parse().unwrap();
        m.mem[0x17_0000..0x1B_6000].copy_from_slice(&dgroup);
        for (k, &at) in BUFS.iter().enumerate() {
            m.mem[at as usize..at as usize + SIZE].copy_from_slice(&common::fill(n * 4 + k as u64, SIZE));
        }
        for &(at, size) in &GLOBALS {
            for i in 0..size {
                m.w8(at + i, 0);
            }
        }
        for o in p[1].split(' ') {
            let v: Vec<&str> = o.split(':').collect();
            let (at, size, val) = (hex(v[0]), v[1].parse::<usize>().unwrap(), hex(v[2]));
            m.mem[at as usize..at as usize + size].copy_from_slice(&val.to_le_bytes()[..size]);
        }
        m.w32(SEED, hex(a[2]));
        // the scripted answers are the ones the calls recorded
        let recorded = p[2].split_once(' ').map(|x| x.1).unwrap_or("");
        let answer = |tag: &str| {
            recorded
                .split(" ; ")
                .find_map(|c| c.strip_prefix(tag))
                .map(|c| hex(c.split(' ').next_back().unwrap()))
        };
        let mut h = Rec {
            calls: Vec::new(),
            tlog: Vec::new(),
            building: answer("G ").unwrap_or(0),
            image: answer("I ").unwrap_or(0),
        };
        // one guard around the call: a fault or the port's bound stops the
        // run (its later writes undone, no more calls)
        let res = common::run(&mut m, |m| match a[0] {
            "recover" => recover_hour(m, &mut h, hex(a[3])).map(|_| 0),
            "fatigue" => change_fatigue(m, &mut h, hex(a[3]) as i32).map(|_| 0),
            "tick" => tick_fatigue(m, &mut h).map(|_| 0),
            "breath" => {
                breath(m, &mut h);
                Some(0)
            }
            "canrest" => can_rest(m, &mut h),
            "expired" => Some(room_expired(m, &mut h)),
            "start" => {
                start_rest(m, &mut h);
                Some(0)
            }
            o => panic!("{o}"),
        });
        let r: Vec<&str> = p[2].splitn(2, ' ').collect();
        if r[0] == "fault" || r[0] == "hang" || r[0] == "bound" {
            assert_eq!(res, None, "{line:.200}");
            assert_eq!(m.exit_code, None, "the port ended the game where the original faulted");
            // bound: the generator stopped the original where the port
            // gives up on the endless pass-out recursion (not a fault)
            if r[0] == "bound" {
                assert!(m.bounded() && !m.latched(), "the port must give up here: {line:.200}");
            }
        } else if matches!(a[0], "canrest" | "expired") {
            // routines without a result return whatever EAX held: only
            // the ones with a result are compared
            assert_eq!(res, Some(hex(r[0])), "{line:.200}");
        } else {
            assert!(res.is_some(), "{line:.200}");
        }
        // the calls and state - up to the fault on a fault line, up to the
        // port's bound on a bound line (a hang ran out the budget anywhere:
        // result only)
        if r[0] != "hang" {
            let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
            assert_eq!(calls, r[1], "{line:.300}");
            let mut ds: Vec<String> = BUFS
                .iter()
                .map(|&at| format!("{:08x}", common::fnv(&m.mem[at as usize..at as usize + SIZE])))
                .collect();
            let gl: String = GLOBALS
                .iter()
                .flat_map(|&(at, s)| (0..s).map(move |i| at + i))
                .map(|at| format!("{:02x}", m.r8(at)))
                .collect();
            ds.push(gl);
            ds.push(format!("{:x}", m.r32(SEED)));
            ds.push(common::time_digest(&h.tlog));
            assert_eq!(ds.join(" "), p[3], "{line:.300}");
        }
        cases += 1;
    }
    assert_eq!(cases, 6000);
    let _ = (ITEM, BLD);
}
