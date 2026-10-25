//! Region factions and politics against the original (harness/gen_politics.py).
use daggerfall::politics::*;
use daggerfall::random::SEED;
mod common;
use common::{FACTREE_BASE, FACTREE_MAX, FACTREE_SIZE, hex};

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let image = m.mem[0x17_0000..0x1B_6000].to_vec();
    let mut cases = 0;
    for line in common::vectors("politics.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        m.mem[0x17_0000..0x1B_6000].copy_from_slice(&image);
        common::faction_tree(&mut m, p[1]);
        for (k, reg) in p[2].split(' ').enumerate() {
            let (legal, stand) = reg.split_once('.').unwrap();
            m.w16(REGIONS + k as u32 * 0x50 + 2, hex(legal) as u16);
            m.w16(REGIONS + k as u32 * 0x50 + 6, hex(stand) as u16);
        }
        m.w32(SEED, hex(head[2]));
        let args: Vec<u32> = p[3].split(' ').map(hex).collect();
        let res = match head[0] {
            "rf" => region_faction(&mut m, args[0], args[1]),
            "pol" => rulers_standing(&mut m).map(|_| 0),
            _ => {
                m.w8(NO_PARDON_DECAY, args[0] as u8);
                reputations_fade(&mut m);
                Some(0)
            }
        };
        let want: Vec<&str> = p[4].split(' ').collect();
        if want[0] == "fault" {
            assert_eq!(res, None, "{line:.120}");
            assert_eq!(m.exit_code, None, "the port ended the game where the original faulted");
        } else {
            if head[0] == "rf" {
                assert_eq!(res, Some(hex(want[0])), "{line:.120}");
            } else {
                assert!(res.is_some(), "{line:.120}");
            }
            let tree = &m.mem[FACTREE_BASE as usize..(FACTREE_BASE + FACTREE_SIZE * FACTREE_MAX) as usize];
            let regions = &m.mem[REGIONS as usize..(REGIONS + 0x50 * 62) as usize];
            let got = format!(
                "{:x} {:08x} {:08x} {:x}",
                m.r32(0x19_671C),
                common::fnv(tree),
                common::fnv(regions),
                m.r32(SEED)
            );
            assert_eq!(got, want[1..].join(" "), "{} case {}", head[0], head[1]);
        }
        cases += 1;
    }
    assert_eq!(cases, 3000);
}
