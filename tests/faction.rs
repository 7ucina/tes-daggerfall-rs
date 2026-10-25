//! Faction rules against the original (harness/gen_faction.py).
use daggerfall::faction::*;
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
mod common;
use common::hex;

const FACS: u32 = 0x30_0000;
const REC: u32 = 0x5C;
const MEMB: u32 = 0x31_0000;
const PO: u32 = 0x31_1000;
const GLOBALS: [u32; 4] = [0x19_5B84, 0x19_0BE4, 0x19_670C, 0x19_671C];

struct Rec {
    calls: Vec<String>,
}

impl FactionHooks for Rec {
    fn rumour(&mut self, _: &mut Machine, a: u32, b: u32, amount: u32, kind: u32, text: u32) -> Option<()> {
        self.calls.push(format!("R {a:x} {b:x} {amount:x} {kind:x} {text:x}"));
        Some(())
    }
}

struct Fac {
    parent: i64,
    ty: u8,
    region: u8,
    id: u16,
    rep: i64,
    power: i64,
    allies: Vec<i64>,
    enemies: Vec<i64>,
}

fn parse(s: &str) -> Fac {
    let p: Vec<&str> = s.split('.').collect();
    let n = |x: &str| x.parse::<i64>().unwrap();
    let list = |x: &str| x.split(',').map(n).collect();
    Fac {
        parent: n(p[0]),
        ty: n(p[1]) as u8,
        region: n(p[2]) as u8,
        id: n(p[3]) as u16,
        rep: n(p[4]),
        power: n(p[5]),
        allies: list(p[6]),
        enemies: list(p[7]),
    }
}

/// gen_faction.place: fill, then the structure and links.
fn place(m: &mut Machine, n: u64, facs: &[Fac]) {
    let k = facs.len();
    let bytes = common::fill(n, REC as usize * k);
    m.mem[FACS as usize..FACS as usize + bytes.len()].copy_from_slice(&bytes);
    let addr = |i: i64| if i >= 0 { FACS + REC * i as u32 } else { 0 };
    let kids = |p: i64| -> Vec<i64> { (0..k as i64).filter(|&j| facs[j as usize].parent == p).collect() };
    for (i, f) in facs.iter().enumerate() {
        let a = addr(i as i64);
        m.w8(a, f.ty);
        m.w8(a + 1, f.region);
        m.w16(a + 0x1D, f.rep as u16);
        m.w16(a + 0x1F, f.power as u16);
        m.w16(a + 0x21, f.id);
        for s in 0..3 {
            m.w32(a + 0x38 + 4 * s, addr(f.allies[s as usize]));
            m.w32(a + 0x44 + 4 * s, addr(f.enemies[s as usize]));
        }
        let sib = kids(f.parent);
        let at = sib.iter().position(|&x| x == i as i64).unwrap();
        m.w32(a + 0x50, addr(*sib.get(at + 1).unwrap_or(&-1)));
        let mine = kids(i as i64);
        m.w32(a + 0x54, addr(*mine.first().unwrap_or(&-1)));
        m.w32(a + 0x58, addr(f.parent));
    }
    m.w32(TREE, addr(kids(-1)[0]));
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let mut cases = 0;
    for line in common::vectors("faction.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let h0: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = h0[0].parse().unwrap();
        let facs: Vec<Fac> = p[1].split(' ').map(parse).collect();
        place(&mut m, n, &facs);
        m.w32(COUNT, hex(h0[2]));
        for (g, v) in GLOBALS.iter().zip(h0[4].split('.')) {
            m.w32(*g, hex(v));
        }
        // the player's memberships (guild.faction), walked by 70308
        let memb = common::fill(n + 77777, 0x180);
        m.mem[MEMB as usize..MEMB as usize + 0x180].copy_from_slice(&memb);
        let membs: Vec<&str> = if h0[3] == "-" { Vec::new() } else { h0[3].split(',').collect() };
        m.w32(0x19_5AA0, PO);
        m.w32(PO + 0x3F, if membs.is_empty() { 0 } else { MEMB });
        for (i, mb) in membs.iter().enumerate() {
            let (g, fid) = mb.split_once('.').unwrap();
            let o = MEMB + 0x80 * i as u32;
            m.w8(o, 0xA);
            m.w32(o + 0x37, if i + 1 < membs.len() { o + 0x80 } else { 0 });
            m.w32(o + 0x3F, 0);
            m.w8(o + 0x49, hex(g) as u8);
            m.w16(o + 0x4A, hex(fid) as u16);
        }
        m.w32(SEED, hex(h0[1]));
        let mut h = Rec { calls: Vec::new() };
        let op: Vec<&str> = p[2].split(' ').collect();
        let a: Vec<u32> = op[1..].iter().filter(|s| **s != "-").map(|s| hex(s)).collect();
        let res = match op[0] {
            "find" => format!("{:x}", find_in(&m, a[0], a[1])),
            "add_rep" => {
                add_rep(&mut m, a[0], a[1]);
                "v".into()
            }
            "add_power" => {
                add_power(&mut m, a[0], a[1]);
                "v".into()
            }
            "power" => format!("{:x}", power(&m, a[0])),
            "spread" => {
                spread_rep(&mut m, a[0], a[1], a[2]);
                "v".into()
            }
            "change" => {
                change_rep(&mut m, a[0], a[1]);
                "v".into()
            }
            "event" => {
                rep_event(&mut m, a[0], a[1]);
                "v".into()
            }
            "enemy" => format!("{:x}", is_enemy(&m, a[0], a[1])),
            "ally" => format!("{:x}", is_ally(&m, a[0], a[1])),
            "regional" => format!("{:x}", is_regional(&m, a[0])),
            "borders" => format!("{:x}", borders(&m, a[0], a[1])),
            "war" => format!("{:x}", at_war(&mut m, a[0], a[1])),
            "relation" => format!("{:x}", relation(&mut m, a[0], a[1])),
            "mentioned" => format!("{:x}", mentioned(&mut m, a[0], a[1])),
            "random" => random_faction(&mut m).map_or("fault".into(), |v| format!("{v:x}")),
            "random_kind" => random_of_kind(&mut m, a[0]).map_or("fault".into(), |v| format!("{v:x}")),
            "strongest" => format!("{:x}", strongest_below(&mut m, a[0])),
            "counts" => format!("{:x},{:x}", ally_count(&m, a[0]), enemy_count(&m, a[0])),
            "make_ally" => format!("{:x}", make_ally(&mut m, &mut h, a[0], a[1], a[2]).unwrap()),
            "make_enemy" => format!("{:x}", make_enemy(&mut m, &mut h, a[0], a[1], a[2]).unwrap()),
            "break_ally" => {
                break_ally(&mut m, &mut h, a[0], a[1]);
                "v".into()
            }
            "break_enemy" => {
                break_enemy(&mut m, &mut h, a[0], a[1]);
                "v".into()
            }
            o => panic!("{o}"),
        };
        let r: Vec<&str> = p[3].splitn(2, ' ').collect();
        assert_eq!(res, r[0], "{line}");
        if res == "fault" {
            assert_eq!(m.exit_code, None, "the port ended the game where the original faulted");
            cases += 1;
            continue;
        }
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, r[1], "{line}");
        let k = facs.len() as u32;
        let tree = &m.mem[FACS as usize..(FACS + REC * k) as usize];
        let mut ds = vec![format!("{:08x}", common::fnv(tree))];
        ds.extend(GLOBALS.iter().map(|&g| format!("{:x}", m.r32(g))));
        ds.push(format!("{:x}", m.r32(SEED)));
        assert_eq!(ds.join(" "), p[4], "{line}");
        cases += 1;
    }
    assert_eq!(cases, 8000);
}
