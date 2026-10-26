//! Time passing's smaller callees against the original
//! (harness/gen_passing.py, src/passing.rs).
use daggerfall::machine::Machine;
use daggerfall::object::create_child;
use daggerfall::passing::{self, PassHooks};
mod common;
use common::hex;

const PLAYER_SIZE: u32 = 0x200;
const LOCREC: u32 = 0x32_0000;
const SEED: u32 = 0x18_89F0;

/// The stubs as the generator logs them ("tag regs..."); the walk's other
/// callback (8AC9B) runs its port.
struct Log(Vec<String>);

impl PassHooks for Log {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let tag = match addr {
            0x8_AC9B => return daggerfall::effect::drain_drift(m, args[0]),
            0x2_ECBE => "D",
            0x7_242F => "F",
            0x7_CBA1 => "M",
            0x4_0C87 => "G",
            0x7_28D2 => "H",
            0x6_A319 => "C",
            0x6_A54B => "P",
            a => panic!("unexpected call {a:x}"),
        };
        let mut s = tag.to_string();
        for a in args {
            s.push_str(&format!(" {a:x}"));
        }
        common::log(m, &mut self.0, s);
        0
    }
}

#[test]
fn matches_original() {
    let Some(mut pw) = common::PoolWorld::new() else { return };
    let mut cases = 0;
    for line in common::vectors("passing.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        pw.restore();
        let m = &mut pw.m;
        let world = m.r32(0x19_5AC4);
        let player = create_child(m, world, 0, PLAYER_SIZE).unwrap();
        // the player entity [195AA4]
        let ent = create_child(m, world, 0, 0x70).unwrap();
        let mut objs = vec![player, ent];
        let mut nodes = Vec::new();
        if p[2] != "-" {
            for node in p[2].split(" ; ") {
                let f: Vec<&str> = node.split(' ').collect();
                let o = create_child(m, objs[hex(f[0]) as usize], 0, hex(f[1])).unwrap();
                objs.push(o);
                nodes.push(f);
            }
        }
        for (f, &o) in nodes.iter().zip(&objs[2..]) {
            m.w8(o, hex(f[2]) as u8);
            m.w16(o + 0x15, hex(f[3]) as u16);
            m.w32(o + 0x2B, hex(f[4]));
            let rec: Vec<u32> = f[5].split(',').map(hex).collect();
            let b = o + 0x47;
            m.w8(b, rec[0] as u8);
            for (i, &v) in rec[1..].iter().enumerate() {
                m.w16(b + 1 + 2 * i as u32, v as u16);
            }
        }
        let g: Vec<&str> = p[1].split(' ').collect();
        let pb = player + 0x47;
        m.w32(0x19_5AA0, player);
        m.w32(0x19_5BE0, pb);
        m.w32(0x19_5AA4, ent);
        m.w32(SEED, hex(g[0]));
        let now = hex(g[1]);
        m.w32(0x19_5BF4, now);
        m.w8(0x17_89FA, hex(g[2]) as u8);
        m.w8(pb + 0x43, hex(g[3]) as u8);
        for (i, a) in g[7].split(',').enumerate() {
            m.w16(pb + 0x20 + 2 * i as u32, hex(a) as u16);
        }
        for (i, a) in g[8].split(',').enumerate() {
            m.w16(pb + 0x30 + 2 * i as u32, hex(a) as u16);
        }
        m.w16(pb + 0x7C, hex(g[4]) as u16);
        m.w16(pb + 0x8D, hex(g[5]) as u16);
        for (s, i) in g[11].split(',').enumerate() {
            let i = hex(i) as usize;
            m.w32(pb + 0x16F + 4 * s as u32, if i == 0 { 0 } else { objs[i] });
        }
        m.w32(0x19_6A80, LOCREC);
        m.w32(LOCREC + 4, hex(g[12]));
        m.w32(LOCREC + 8, hex(g[13]));
        m.w32(ent + 7, hex(g[14]));
        m.w32(ent + 0xF, hex(g[15]));
        let ruler = objs[hex(g[9]) as usize];
        m.w32(0x19_5A04, ruler);
        m.w32(ruler + 0x47 + 8, hex(g[10]));
        m.w8(0x19_6290, hex(g[6]) as u8);
        m.w32(0x18_7CAD, hex(g[16]));
        m.w32(0x19_5B84, hex(g[17]));
        let queue: Vec<u32> = if g[18] == "-" { vec![] } else { g[18].split(',').map(hex).collect() };
        m.w32(0x19_5D68, queue.len() as u32);
        for (i, &q) in queue.iter().enumerate() {
            m.w32(0x1A_51E8 + 4 * i as u32, objs[q as usize]);
        }
        let op: Vec<&str> = p[3].split(' ').collect();
        let mut h = Log(Vec::new());
        let got = common::run(m, |m| match op[0] {
            "walk" => {
                let i = hex(op[1]) as usize;
                let first = if i == 0xFF { m.r32(player + 0x3F) } else { objs[i] };
                passing::walk_records(m, &mut h, first, hex(op[2])).map(|_| 0)
            }
            "poison" => passing::poison_day(m, &mut h, objs[hex(op[1]) as usize] + 0x47),
            "letters" => passing::old_letters(m).map(|_| 0),
            "famous" => {
                passing::guards_for_the_famous(m, &mut h);
                Some(0)
            }
            "rulers" => {
                passing::rulers_due(m);
                Some(0)
            }
            "expire" => passing::expire_items(m, &mut h).map(|_| 0),
            "checked" => {
                passing::checked(m, &mut h, hex(op[1]));
                Some(0)
            }
            "hands" => {
                passing::hands_and_poll(m, &mut h);
                Some(0)
            }
            o => panic!("{o}"),
        });
        let r: Vec<&str> = p[5].split(' ').collect();
        let want_calls = p[4];
        let calls = if h.0.is_empty() { "-".to_string() } else { h.0.join(" ; ") };
        match r[0] {
            "hang" => {
                assert_eq!(got, None, "{line:.300}");
                cases += 1;
                continue;
            }
            "fault" => {
                assert_eq!(got, None, "{line:.300}");
                assert!(m.latched(), "a None that isn't a latched fault: {line:.300}");
            }
            v => assert_eq!(got, Some(hex(v)), "{line:.300}"),
        }
        assert_eq!(calls, want_calls, "{line:.300}");
        let top = m.dpmi_top;
        let ds = format!(
            "{:08x} {:08x} {:x} {:x}",
            common::fnv(&m.mem[0x17_0000..0x1B_4000]),
            common::fnv(&m.mem[0x100_0000..top as usize]),
            top,
            m.r32(SEED)
        );
        assert_eq!(ds, r[1..].join(" "), "{line:.300}");
        cases += 1;
    }
    assert!(cases > 0);
}
