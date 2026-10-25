//! The world's update against the original (harness/gen_world.py).
use daggerfall::faction::FactionHooks;
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
use daggerfall::world::*;
mod common;
use common::{FACTREE_BASE, FACTREE_MAX, FACTREE_SIZE, hex};

const EVENTS: u32 = 0x18_F044;
const PLAYER: u32 = 0x3A_0000;
const LOW: usize = 0x400;

#[derive(Default)]
struct Rec {
    log: Vec<String>,
}

impl FactionHooks for Rec {
    fn rumour(&mut self, m: &mut Machine, a: u32, b: u32, amount: u32, kind: u32, text: u32) -> Option<()> {
        // nothing past the stop: the original never got there
        if m.stopped() {
            return Some(());
        }
        self.log.push(format!("R {a:x} {b:x} {amount:x} {kind:x} {text:x}"));
        Some(())
    }
}

impl WorldHooks for Rec {
    fn rumours_compact(&mut self, m: &mut Machine) {
        if m.stopped() {
            return;
        }
        self.log.push("P".into());
    }
    fn rumours_open(&mut self, m: &mut Machine) {
        if m.stopped() {
            return;
        }
        self.log.push("O".into());
    }
    fn rumours_close(&mut self, m: &mut Machine) {
        if m.stopped() {
            return;
        }
        self.log.push("C".into());
    }
}

/// Runs the vectors of one part (the cases built to reach it); returns
/// how many there were.
fn check(part: &str) -> u32 {
    let Some(mut m) = common::machine() else { return u32::MAX };
    let image = m.mem[0x17_0000..0x1B_6000].to_vec();
    let mut cases = 0;
    for line in common::vectors("world.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        if head[0] != part {
            continue;
        }
        m.mem[0x17_0000..0x1B_6000].copy_from_slice(&image);
        m.mem[..LOW].fill(0);
        common::faction_tree(&mut m, p[1]);
        for (i, x) in p[2].split(' ').enumerate() {
            let x: Vec<u32> = x.split('.').map(hex).collect();
            let a = FACTREE_BASE + FACTREE_SIZE * i as u32;
            for (s, &n) in x[..6].iter().enumerate() {
                let to = if n != 0 { FACTREE_BASE + FACTREE_SIZE * (n - 1) } else { 0 };
                m.w32(a + 0x38 + 4 * s as u32, to);
            }
            m.w32(a + 0x2B, x[6]);
            m.w16(a + 0x25, x[7] as u16);
            m.w32(a + 0x27, x[8]);
        }
        for ev in p[3].split(' ').filter(|s| *s != "-") {
            let (off, v) = ev.split_once('.').unwrap();
            m.w8(EVENTS + hex(off), hex(v) as u8);
        }
        m.mem[PLAYER as usize..PLAYER as usize + 0x80 * 12].fill(0);
        let mut prev = 0;
        for (i, mb) in p[4].split(' ').filter(|s| *s != "-").enumerate() {
            let (kind, id) = mb.split_once('.').unwrap();
            let o = PLAYER + 0x80 * (i as u32 + 1);
            m.w8(o, hex(kind) as u8);
            m.w16(o + 0x4A, hex(id) as u16);
            m.w32(if prev != 0 { prev + 0x37 } else { PLAYER + 0x3F }, o);
            prev = o;
        }
        let g: Vec<u32> = p[5].split(' ').map(hex).collect();
        m.w8(0x19_62A5, g[0] as u8);
        m.w8(0x19_6268, g[1] as u8);
        m.w32(0x19_5B84, g[2]);
        m.w32(0x19_5AA0, g[3]);
        m.w32(SEED, hex(head[2]));
        let mut h = Rec::default();
        // 'boot': main's twelve updates before its loop (kind unused)
        let res = common::run(&mut m, |m| {
            if part == "boot" {
                daggerfall::mainloop::world_updates(m, &mut h)
            } else {
                update(m, &mut h, hex(head[3]))
            }
        });
        let want: Vec<&str> = p[6].split(' ').collect();
        let ctx = format!("{} case {}", head[0], head[1]);
        // a faction made its own enemy closed a cycle in the tree: the
        // original loops or overruns its stack, the port stops (None)
        if want[0] == "hang" {
            assert_eq!((res, m.exit_code), (None, None), "{ctx}");
        } else {
            // 'bound': stopped where the port bounds the walk round the
            // cycle; 'fault': stopped at the original's faulting access.
            // Both compare the calls and state at the stop like an ok
            // line's end (the port's later writes are rolled back).
            let want = if want[0] == "bound" {
                assert_eq!((res, m.exit_code), (None, None), "{ctx}");
                assert!(m.bounded(), "{ctx}: not stopped at a walk bound");
                &want[1..]
            } else if want[0] == "fault" {
                assert_eq!((res, m.exit_code), (None, None), "{ctx}");
                assert!(m.latched(), "{ctx}: not stopped at a fault");
                &want[1..]
            } else {
                assert!(res.is_some(), "{ctx}");
                &want[..]
            };
            let calls = format!("{:x} {:08x}", h.log.len(), common::fnv(h.log.join("\n").as_bytes()));
            assert_eq!(calls, want[..2].join(" "), "{ctx}: {:?}", h.log);
            let tree = &m.mem[FACTREE_BASE as usize..(FACTREE_BASE + FACTREE_SIZE * FACTREE_MAX) as usize];
            let got = format!(
                "{:08x} {:08x} {:08x} {:08x} {:x}",
                common::fnv(&m.mem[0x17_0000..0x1B_6000]),
                common::fnv(tree),
                common::fnv(&m.mem[PLAYER as usize..PLAYER as usize + 0x80 * 12]),
                common::fnv(&m.mem[..LOW]),
                m.r32(SEED)
            );
            assert_eq!(got, want[2..].join(" "), "{ctx}");
        }
        cases += 1;
    }
    cases
}

#[test]
fn drift() {
    assert!(check("drift") >= 50);
}

#[test]
fn pacts() {
    assert!(check("pacts") >= 200);
}

#[test]
fn war() {
    assert!(check("war") >= 300);
}

#[test]
fn battle() {
    assert!(check("battle") >= 200);
}

#[test]
fn ruler() {
    assert!(check("ruler") >= 150);
}

#[test]
fn region_events() {
    assert!(check("region") >= 300);
}

#[test]
fn world_tallies() {
    assert!(check("world") >= 150);
}

#[test]
fn boot() {
    assert!(check("boot") >= 150);
}
