//! The player's ongoing effects 67D4F / 680DD, the room notice 80051, a
//! footstep 76B50 and a step of the trail 76DB9 against the original
//! (harness/gen_ongoing.py).
use daggerfall::ambient::{self, AmbientHooks};
use daggerfall::machine::{MEM_TOP, Machine};
use daggerfall::ongoing::{self, OngoingHooks};
mod common;
use common::hex;

const BUF: u32 = 0x30_0000;
const WORK: u32 = 0x1800;
const TRAILS: (u32, u32) = (0x1A_4CA0, 0x1A_4FE0);
const TEXT: u32 = 0x19_03A4;
const NAME: u32 = BUF + 0x1400;
/// The globals in the state, in the generator's order.
const GLOBALS: [(u32, u32); 14] = [
    (0x1A_3AA8, 4),
    (0x1A_3AA4, 4),
    (0x19_5B08, 4),
    (0x19_5B44, 4),
    (0x19_5AA8, 4),
    (0x19_5B84, 4),
    (0x1A_59D4, 4),
    (0x19_5AF0, 4),
    (0x18_8A9B, 0xC),
    (0x18_89F0, 4),
    (0x19_40D7, 1),
    (0x1A_4FBC, 4),
    (0x1A_4FC4, 4),
    (TEXT, 0x50),
];

struct Asked {
    answers: Vec<u32>,
    calls: Vec<String>,
}

impl Asked {
    fn ask(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let shown: Vec<String> = std::iter::once(format!("{addr:x}")).chain(args.iter().map(|a| format!("{a:x}"))).collect();
        self.calls.push(shown.join(" "));
        match addr {
            0x6_7A1D => {
                let v = if self.answers.is_empty() { 0 } else { self.answers.remove(0) };
                m.w32(0x1A_3AA4, m.r32(0x1A_3AA4).wrapping_add(v));
                0
            }
            0x8_BD50 => NAME,
            0x2_E914 | 0x6_0270 | 0x9_6F95 | 0x8_E3F7 | 0x4_B796 | 0x7_CBA1 | 0x6_9938 => 0,
            _ => panic!("{addr:x}"),
        }
    }
}

impl OngoingHooks for Asked {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.ask(m, addr, args)
    }
}

impl AmbientHooks for Asked {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.ask(m, addr, args)
    }
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let mut seen = std::collections::BTreeMap::new();
    for line in common::vectors("ongoing.txt").lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = f[0].split(' ').collect();
        common::fresh_case(&mut m);
        m.mem[BUF as usize..(BUF + WORK) as usize].fill(0);
        m.mem[TRAILS.0 as usize..TRAILS.1 as usize].fill(0);
        m.mem[TEXT as usize..TEXT as usize + 0x50].fill(0);
        m.mem[0x18_8A9B..0x18_8AA7].fill(0);
        m.mem[(MEM_TOP - 0x200) as usize..MEM_TOP as usize].fill(0);
        for p in f[1].split(',') {
            let v: Vec<u32> = p.split(':').map(hex).collect();
            for i in 0..v[1] {
                if v[0] + i < MEM_TOP {
                    m.w8(v[0] + i, (v[2] >> (8 * i)) as u8);
                }
            }
        }
        let mut h = Asked { answers: f[2].split(',').map(hex).collect(), calls: Vec::new() };
        let r = common::run(&mut m, |m| match head[0] {
            "minute" => ongoing::minute(m, &mut h),
            "effect" => ongoing::effect(m, &mut h, hex(head[1]), hex(head[2]), hex(head[3])),
            "notice" => ongoing::room_notice(m, &mut h),
            "step" => {
                ambient::footstep(m, &mut h, 0);
                Some(())
            }
            "trail" => {
                ambient::trail_step(m);
                Some(())
            }
            op => panic!("{op}"),
        });
        let res = if r.is_some() { "ok" } else { "fault" };
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(";") };
        let g: String = GLOBALS
            .iter()
            .flat_map(|&(a, n)| (a..a + n).map(|x| format!("{:02x}", m.r8(x))).collect::<Vec<_>>())
            .collect();
        let state = format!(
            "{g} {:08x} {:08x}",
            common::fnv(&m.mem[BUF as usize..(BUF + WORK) as usize]),
            common::fnv(&m.mem[TRAILS.0 as usize..TRAILS.1 as usize])
        );
        assert_eq!(format!("{calls} | {res} | {state}"), f[3..].join(" | "), "{line}");
        let called = calls != "-";
        *seen.entry((head[0], res, called)).or_insert(0) += 1;
    }
    eprintln!("{seen:?}");
    assert!(seen.len() >= 12, "{seen:?}");
}
