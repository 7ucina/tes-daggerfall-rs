//! support.c's money against the original (harness/gen_money.py).
use daggerfall::machine::Machine;
use daggerfall::money::*;
use daggerfall::object::{create_child, init};
mod common;
use common::hex;

const PLAYER_SIZE: u32 = 0x200;
const GLOBALS: [(u32, usize); 5] = [(0x19_5B84, 4), (0x19_5AF4, 4), (0x19_5D68, 4), (0x1A_51E8, 0x40), (0x19_5B54, 4)];

fn digest(m: &Machine, a: u32, n: usize) -> String {
    format!("{:08x}", common::fnv(&m.mem[a as usize..a as usize + n]))
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut cases = 0;
    for line in common::vectors("money.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
        init(&mut m).unwrap();
        let world = m.r32(0x19_5AC4);
        let player = create_child(&mut m, world, 0, PLAYER_SIZE).unwrap();
        let mut objs = vec![player];
        let mut nodes = Vec::new();
        if p[2] != "-" {
            for node in p[2].split(" ; ") {
                let f: Vec<&str> = node.split(' ').collect();
                let parent = objs[hex(f[0]) as usize];
                let o = create_child(&mut m, parent, 0, hex(f[1])).unwrap();
                objs.push(o);
                nodes.push(f);
            }
        }
        for (f, &o) in nodes.iter().zip(&objs[1..]) {
            let b = o + 0x47;
            m.w8(o, hex(f[2]) as u8);
            m.w16(b + 0x20, hex(f[3]) as u16);
            m.w16(b + 0x22, hex(f[4]) as u16);
            m.w32(b + 0x24, hex(f[5]));
            m.w32(b + 0x39, hex(f[6]));
            m.w8(b + 0x31, hex(f[7]) as u8);
            let ench: Vec<(u32, u32)> = if f[8] == "-" {
                vec![]
            } else {
                f[8].split(',').map(|x| x.split_once('.').map(|(a, b)| (hex(a), hex(b))).unwrap()).collect()
            };
            for i in 0..10 {
                let (t, q) = ench.get(i).copied().unwrap_or((0xFFFF, 0));
                m.w16(b + 0x43 + 4 * i as u32, t as u16);
                m.w16(b + 0x45 + 4 * i as u32, q as u16);
            }
            if hex(f[2]) == 0x12 {
                m.w8(b + 0x43, hex(f[9]) as u8);
                m.w16(b + 0x40, hex(f[10]) as u16);
            }
        }
        let g: Vec<&str> = p[1].split(' ').collect();
        let pb = player + 0x47;
        m.w32(pb + 0x85, hex(g[0]));
        m.w16(pb + 0x20, hex(g[1]) as u16);
        for (s, i) in g[2].split(',').enumerate() {
            let i = hex(i) as usize;
            m.w32(pb + 0x16F + 4 * s as u32, if i == 0 { 0 } else { objs[i] });
        }
        for (k, i) in g[3].split(',').enumerate() {
            let i = hex(i) as usize;
            m.w32(0x19_59EC + 4 * k as u32, if i == 0 { 0 } else { objs[i] });
        }
        let w = hex(g[4]) as usize;
        m.w32(0x19_59E8, if w == 0 { 0 } else { objs[w] });
        m.w8(0x19_62AE, hex(g[5]) as u8);
        m.w32(PLAYER_OBJ, player);
        m.w32(PLAYER, pb);
        let op: Vec<&str> = p[3].split(' ').collect();
        let arg = hex(op[1]);
        let got = common::run(&mut m, |m| match op[0] {
            "wealth" | "wealth2" => Some(wealth(m)),
            "afford" => Some(can_afford(m, arg)),
            "take" => take_gold(m, arg).map(|_| 0),
            "lose" => lose_all(m).map(|_| 0),
            "weight" => Some(carried_weight(m, objs[arg as usize])),
            "limit" => Some(carry_limit(m) as u32),
            "carry" => Some(can_carry(m, arg)),
            o => panic!("{o}"),
        });
        let r: Vec<&str> = p[4].split(' ').collect();
        if r[0] == "hang" {
            // out of budget anywhere: result only
            assert_eq!(got, None, "{line:.200}");
            assert_eq!(m.exit_code, None, "{line:.200}");
        } else {
            if r[0] == "fault" {
                // compared like an ok line up to the faulting access
                assert_eq!(got, None, "{line:.200}");
                assert!(m.latched(), "a None that isn't a latched fault: {line:.200}");
                assert_eq!(m.exit_code, None, "the port ended the game where the original faulted");
            } else {
                let want = hex(r[0]);
                match op[0] {
                    "take" | "lose" => assert!(got.is_some(), "{line:.200}"),
                    _ => assert_eq!(got, Some(want), "{line:.200}"),
                }
            }
            let globals: Vec<u8> =
                GLOBALS.iter().flat_map(|&(a, k)| m.mem[a as usize..a as usize + k].to_vec()).collect();
            let ds = format!(
                "{} {:08x} {}",
                digest(&m, pb, PLAYER_SIZE as usize),
                common::fnv(&globals),
                digest(&m, 0x100_0000, (m.dpmi_top - 0x100_0000) as usize)
            );
            assert_eq!(ds, r[1..].join(" "), "{line:.200}");
        }
        cases += 1;
    }
    assert!(cases > 0);
}
