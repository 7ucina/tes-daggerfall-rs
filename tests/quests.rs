//! quests.c's event side against the original (harness/gen_quests.py):
//! the trigger 4BBD8, the broadcast 4BC43, one delivery 2B26B, ending the current quest 4BCA6,
//! a new quest number 4C787, the name list 4C4A0, picking a quest file 4C274,
//! relinking the quest maps 4C759, a person of a faction talked to 2C406 and
//! a faction's person's event 31843.
use daggerfall::machine::Machine;
use daggerfall::object::{create_child, init};
use daggerfall::qcom::QcomHooks;
use daggerfall::quests::{
    EVENT_KIND, EVENT_OBJ, EVENT_OTHER, add_name, broadcast, deliver, end_current, faction_event, new_id, person_spoken,
    pick, relink, trigger,
};
mod common;
use common::hex;

const BUFS: [(u32, usize); 5] = [
    (0x34_0000, 0x800),
    (0x34_2000, 0x100),
    (0x37_0000, 0x1000),
    (0x37_1000, 0x40),
    (0x37_2000, 0x10),
];
const NAMES: u32 = 0x37_1000;
/// The image's objects (the C runtime and the game's data live there).
const IMAGE: (usize, usize) = (0x1_0000, 0x1B_4000 - 0x1_0000);
const ARENA: usize = 0x100_0000;

/// Replays the original's logged calls: each call must match the next
/// entry, and gets its recorded answer.
struct Replay {
    log: Vec<(u32, Vec<u32>, u32)>,
    at: usize,
}

impl QcomHooks for Replay {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        // the original made no call past its faulting access
        if m.stopped() {
            return 0;
        }
        let (want, wargs, ret) = self.log.get(self.at).unwrap_or_else(|| panic!("extra call {addr:x} {args:x?}"));
        assert_eq!((addr, args), (*want, wargs.as_slice()), "call {} differs", self.at);
        self.at += 1;
        *ret
    }
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    // the session, as gen_quests.py builds it: the player, the quest root
    // and its 4 quests, 2 places, 8 event objects, a shadow in each place,
    // and 8 items (3 the player's, one in each place, one loose, one in
    // each shadow)
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    init(&mut m).unwrap();
    let world = m.r32(0x19_5AC4);
    let player = create_child(&mut m, world, 0, 0x300).unwrap();
    let root = create_child(&mut m, world, 0, 0x40).unwrap();
    let quests: Vec<u32> = (0..4).map(|_| create_child(&mut m, root, 0, 0x1000).unwrap()).collect();
    let places: Vec<u32> = (0..2).map(|_| create_child(&mut m, world, 0, 0x40).unwrap()).collect();
    for _ in 0..8 {
        create_child(&mut m, world, 0, 0x100).unwrap();
    }
    let shadows: Vec<u32> = places.iter().map(|&p| create_child(&mut m, p, 0, 0x40).unwrap()).collect();
    for _ in 0..3 {
        create_child(&mut m, player, 0, 0x80).unwrap();
    }
    for p in [places[0], places[1], world] {
        create_child(&mut m, p, 0, 0x80).unwrap();
    }
    for &s in &shadows {
        create_child(&mut m, s, 0, 0x80).unwrap();
    }
    let image = m.mem[IMAGE.0..IMAGE.0 + IMAGE.1].to_vec();
    // low memory too, as dos.Snapshot restores it (null-pointer writes)
    let low = m.mem[..0x1_0000].to_vec();
    let top = m.dpmi_top;
    let arena = m.mem[ARENA..top as usize].to_vec();
    let (mut cases, mut hangs) = (0, 0);
    for line in common::vectors("quests.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        m.mem[..0x1_0000].copy_from_slice(&low);
        m.mem[IMAGE.0..IMAGE.0 + IMAGE.1].copy_from_slice(&image);
        m.mem[ARENA..top as usize].copy_from_slice(&arena);
        m.dpmi_top = top;
        for &(a, s) in &BUFS {
            m.mem[a as usize..a as usize + s].fill(0);
        }
        for op in p[1].split(" ; ") {
            let w: Vec<&str> = op.split(' ').collect();
            let at = hex(w[1]) as usize;
            if w[0] == "f" {
                let n = hex(w[2]) as usize;
                m.mem[at..at + n].copy_from_slice(&common::fill(w[3].parse().unwrap(), n));
            } else {
                let b = unhex(w[2]);
                m.mem[at..at + b.len()].copy_from_slice(&b);
            }
        }
        let log = if p[4] == "-" {
            Vec::new()
        } else {
            p[4].split(" ; ")
                .map(|e| {
                    let (call, ret) = e.rsplit_once('=').unwrap();
                    let (addr, args) = call.split_once(' ').unwrap();
                    let args = args.split(',').filter(|s| !s.is_empty()).map(hex).collect();
                    (hex(addr), args, hex(ret))
                })
                .collect()
        };
        if p[3] == "hang" {
            hangs += 1;
            continue;
        }
        let mut h = Replay { log, at: 0 };
        let op: Vec<&str> = p[2].split(' ').collect();
        let got = common::run(&mut m, |m| match op[0] {
            "t" => trigger(m, &mut h, hex(op[1]), hex(op[2]), hex(op[3])).map(|_| None),
            "b" => broadcast(m, &mut h, hex(op[1]), hex(op[2])).map(|_| None),
            "d" => {
                m.w16(EVENT_KIND, hex(op[1]) as u16);
                m.w32(EVENT_OBJ, hex(op[2]));
                m.w32(EVENT_OTHER, hex(op[3]));
                let q = quests[hex(op[4]) as usize] + 0x47;
                m.guard(|m| deliver(m, &mut h, q)).flatten().map(Some)
            }
            "e" => end_current(m, &mut h).map(|_| None),
            "n" => new_id(m, &mut h).map(Some),
            "p" => {
                let l = |i: usize| hex(op[i]) as u8;
                pick(m, [l(1), l(2), l(3), l(4)], l(5)).map(Some)
            }
            "r" => relink(m, &mut h).map(|_| None),
            "s" => person_spoken(m, hex(op[1])).map(Some),
            "f" => faction_event(m, &mut h, hex(op[1]), hex(op[2]), hex(op[3])).map(Some),
            "o" => daggerfall::building::offer(m, hex(op[1])).map(|_| None),
            _ => Some(Some(add_name(m, NAMES, hex(op[1])))),
        });
        if p[3] == "exit" {
            assert_eq!(got, None, "case {}", p[0]);
            // a fault and the fatal box are different endings
            assert_eq!(m.exit_code.take().map(|_| "exit").unwrap_or("fault"), p[3], "case {}", p[0]);
        } else {
            if p[3] == "fault" {
                // compared like an ok line up to the faulting access
                assert_eq!(got, None, "case {}", p[0]);
                assert_eq!(m.exit_code.take(), None, "the port ended the game where the original faulted, case {}", p[0]);
                assert!(m.latched(), "a None that isn't a latched fault, case {}", p[0]);
            } else {
                let got = got.unwrap_or_else(|| panic!("fault, case {}", p[0]));
                if let Some(v) = got {
                    assert_eq!(format!("ok {v:x}"), p[3], "result, case {}", p[0]);
                }
            }
            assert_eq!(h.at, h.log.len(), "calls missing, case {}", p[0]);
            let mut ds = vec![format!("{:08x}", common::fnv(&m.mem[IMAGE.0..IMAGE.0 + IMAGE.1]))];
            ds.extend(BUFS.iter().map(|&(a, s)| format!("{:08x}", common::fnv(&m.mem[a as usize..a as usize + s]))));
            ds.push(format!("{:08x}", common::fnv(&m.mem[ARENA..m.dpmi_top as usize])));
            assert_eq!(ds.join(" "), p[5], "memory, case {}", p[0]);
        }
        cases += 1;
    }
    // the hangs: relinks growing the tree they walk (gen_quests.py)
    assert!(hangs < 30, "{hangs} hangs");
    assert_eq!(cases + hangs, 3900);
}
