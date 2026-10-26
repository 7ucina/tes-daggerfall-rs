//! damage.c's damage, death and strike effects against the original
//! (harness/gen_death.py).
use daggerfall::damage::{BreakSide, DamageHooks, RealBreak, apply_damage, die, special, strike_effects};
use daggerfall::machine::Machine;
use daggerfall::object::{create_child, init};
use daggerfall::random::SEED;
mod common;
use common::hex;

const CMP: [(u32, usize); 15] = [
    (0x19_5A00, 0x100),
    (0x19_5BE0, 0x20),
    (0x19_6260, 0x60),
    (0x19_40D0, 8),
    (0x19_70C0, 8),
    (0x19_5D70, 0x10),
    (0x19_5C70, 8),
    (0x19_5DA0, 4),
    (0x19_6D60, 8),
    (0x12_B508, 1),
    (0x19_6030, 8),
    (0x19_6088, 0x10),
    (0x18_8A40, 0x90),
    (0x18_DC00, 0x2C),
    (0x14_294C, 2),
];

struct Rec {
    calls: Vec<String>,
    infected: u32,
    /// the yes/no box's answer (aim lines' third answer)
    yes: u32,
    player: u32,
    /// aim block 2: 5A9F8 runs for real (the answers' fourth field)
    real_cast: bool,
}

/// The item breaking runs for real (RealBreak); these are its own calls.
impl BreakSide for Rec {
    fn soul_creature(&mut self, m: &mut Machine, id: u32) -> u32 {
        common::log(m, &mut self.calls, format!("soul {id:x} {:x}", self.player));
        self.player
    }
    fn weapons_redrawn(&mut self, m: &mut Machine) {
        common::log(m, &mut self.calls, "wpics".to_string());
    }
    fn screen_refreshed(&mut self, m: &mut Machine) {
        common::log(m, &mut self.calls, "refresh".to_string());
    }
    fn remove_effect(&mut self, m: &mut Machine, effect: u32) {
        common::log(m, &mut self.calls, format!("endfx {effect:x}"));
    }
}

impl DamageHooks for Rec {
    fn open_case(&mut self, m: &mut Machine, crime: u32) -> Option<()> {
        common::log(m, &mut self.calls, format!("case {crime:x}"));
        Some(())
    }
    fn screen(&mut self, m: &mut Machine, addr: u32, _: &[u32]) -> u32 {
        assert_eq!(addr, 0xC_D53C, "the hurt flash's XnGine call");
        common::log(m, &mut self.calls, format!("cd53c {:x}", m.r16(0x14_294C)));
        0
    }
    fn faction_event(&mut self, m: &mut Machine, faction: u32, delta: u32) {
        common::log(m, &mut self.calls, format!("fevent {faction:x} {delta:x}"));
    }
    fn message_id(&mut self, m: &mut Machine, id: u32, flag: u32) {
        common::log(m, &mut self.calls, format!("msgid {id:x} {flag:x}"));
        if flag == 5 && self.yes != 0 {
            m.w8(0x19_6271, 1);
        }
    }
    fn hurt_effect(&mut self, m: &mut Machine, obj: u32) {
        common::log(m, &mut self.calls, format!("hurt {obj:x} 0 2"));
    }
    fn transform(&mut self, m: &mut Machine, item: u32, obj: u32) {
        common::log(m, &mut self.calls, format!("transform {item:x} {obj:x}"));
    }
    fn quest_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let tag = if addr == 0x3_EDF4 { "qmsg" } else { "qtext" };
        common::log(m, &mut self.calls, format!("{tag} {}", args.iter().map(|a| format!("{a:x}")).collect::<Vec<_>>().join(" ")));
        0
    }
    fn sound(&mut self, m: &mut Machine, id: u32, obj: u32, vol: u32) {
        common::log(m, &mut self.calls, format!("sound {id:x} {obj:x} {vol:x}"));
    }
    fn message(&mut self, m: &mut Machine, text: u32) {
        common::log(m, &mut self.calls, format!("msg {text:x}"));
    }
    fn loot(&mut self, m: &mut Machine, obj: u32, place: u32) {
        let d = common::fnv(&m.mem[place as usize..place as usize + 0x1C]);
        common::log(m, &mut self.calls, format!("loot {obj:x} 0 {d:08x} 0"));
    }
    fn break_item(&mut self, m: &mut Machine, item: u32) -> Option<()> {
        common::log(m, &mut self.calls, format!("break {item:x}"));
        Some(())
    }
    fn infected(&mut self, m: &mut Machine) -> u32 {
        common::log(m, &mut self.calls, format!("infected {:x}", self.infected));
        self.infected
    }
    fn strike_cast(&mut self, m: &mut Machine, spell: u32, target: u32) {
        if self.real_cast {
            let _ = daggerfall::damage::strike_cast_real(m, self, spell, target);
        } else {
            common::log(m, &mut self.calls, format!("cast {spell:x} {target:x}"));
        }
    }
    fn strike_effect(&mut self, m: &mut Machine, attacker: u32, target: u32, spell: u32) {
        common::log(m, &mut self.calls, format!("effect {attacker:x} {target:x} {spell:x}"));
    }
}

fn write(m: &mut Machine, a: u32, size: u32, v: u32) {
    match size {
        1 => m.w8(a, v as u8),
        2 => m.w16(a, v as u16),
        _ => m.w32(a, v),
    }
}

fn triples(s: &str) -> Vec<(u32, u32, u32)> {
    s.split(',')
        .map(|t| {
            let f: Vec<u32> = t.split('.').map(hex).collect();
            (f[0], f[1], f[2])
        })
        .collect()
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut cases = 0;
    let mut faults = 0;
    for line in common::vectors("death.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = head[0].parse().unwrap();
        let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
        init(&mut m).unwrap();
        let world = m.r32(0x19_5AC4);
        let mut objs: Vec<u32> = Vec::new();
        let mut overs = Vec::new();
        for (i, node) in p[1].split(" ; ").enumerate() {
            let f: Vec<&str> = node.split(' ').collect();
            let parent = if f[0] == "-" { world } else { objs[f[0].parse::<usize>().unwrap()] };
            let size = hex(f[1]);
            let o = create_child(&mut m, parent, 0, size).unwrap();
            objs.push(o);
            let h = common::fill(n * 64 + 2 * i as u64, 0x1E);
            m.mem[o as usize + 1..o as usize + 0x1F].copy_from_slice(&h);
            let b = common::fill(n * 64 + 2 * i as u64 + 1, size as usize);
            m.mem[(o + 0x47) as usize..(o + 0x47 + size) as usize].copy_from_slice(&b);
            overs.push(triples(f[3]));
        }
        for (o, ov) in objs.iter().zip(&overs) {
            for &(off, size, v) in ov {
                write(&mut m, o + off, size, v);
            }
        }
        for (a, size, v) in triples(p[2]) {
            write(&mut m, a, size, v);
        }
        let ans: Vec<u32> = p[3].split(' ').map(hex).collect();
        common::faction_tree(&mut m, p[7]);
        let mut rec = Rec {
            calls: Vec::new(),
            infected: ans[1],
            yes: ans.get(2).copied().unwrap_or(0),
            player: objs[0],
            real_cast: ans.get(3) == Some(&1),
        };
        let mut h = RealBreak(&mut rec);
        m.w32(SEED, hex(head[1]));
        let op: Vec<&str> = p[4].split(' ').collect();
        let a: Vec<u32> = op[1..].iter().map(|s| hex(s)).collect();
        let res: Option<u32> = common::run(&mut m, |m| match op[0] {
            "dmg" => {
                let src = if a[2] == 0 { 0 } else { objs[a[2] as usize - 1] };
                apply_damage(m, &mut h, objs[a[0] as usize], a[1] as i32, src).map(|v| v as u32)
            }
            "die" => die(m, &mut h, objs[a[0] as usize]).map(|_| 0),
            "strike" => strike_effects(
                m,
                &mut h,
                objs[a[0] as usize] + 0x47,
                objs[a[1] as usize],
                objs[a[2] as usize],
                a[3] as i32,
            )
            .map(|_| 0),
            _ => special(m, &mut h, objs[a[0] as usize], objs[a[1] as usize], a[2] as i32).map(|v| v as u32),
        });
        let r: Vec<&str> = p[5].splitn(2, ' ').collect();
        if r[0] == "hang" {
            // out of budget anywhere in the original: result only
            assert_eq!(res, None, "case {n}");
            assert_eq!(m.exit_code, None, "case {n}");
            faults += 1;
        } else {
            if r[0] == "bound" {
                // the drain round for ever, stopped at the 100001st round
                // on both sides: compared like a fault line
                assert_eq!(res, None, "case {n}");
                assert!(m.bounded(), "not stopped at the round bound, case {n}");
            } else if r[0] == "fault" {
                // the port must reach the original's faulting access with
                // the same writes and calls: compared like an ok line
                assert_eq!(res, None, "case {n}");
                assert!(m.latched(), "a None that isn't a latched fault, case {n}");
                assert_eq!(m.exit_code, None, "the port ended the game where the original faulted");
                faults += 1;
            } else {
                let got = res.unwrap_or_else(|| panic!("None where the original ran: case {n}"));
                // die and strike return what EAX held: not compared
                if op[0] == "dmg" || op[0] == "special" {
                    assert_eq!(format!("{got:x}"), r[0], "result, case {n}");
                }
            }
            let calls = if h.0.calls.is_empty() { "-".to_string() } else { h.0.calls.join(" ; ") };
            assert_eq!(calls, r[1], "calls, case {n}");
            if std::env::var("DUMP").ok() == Some(n.to_string()) {
                for &(a, k) in &CMP {
                    let hexed: String = m.mem[a as usize..a as usize + k].iter().map(|b| format!("{b:02x}")).collect();
                    eprintln!("{a:x} {hexed}");
                }
            }
            let cmp: Vec<u8> =CMP.iter().flat_map(|&(a, k)| m.mem[a as usize..a as usize + k].to_vec()).collect();
            let digs = format!(
                "{:08x} {:08x} {:08x} {:08x} {:x}",
                common::fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
                common::fnv(&cmp),
                common::fnv(&m.mem[0x18_F08C..0x18_F08C + 0x50 * 64]),
                common::fnv(&m.mem[0x19_03A4..0x19_03A4 + 0x100]),
                m.r32(SEED)
            );
            assert_eq!(digs, p[6], "digests, case {n} ({})", p[4]);
        }
        cases += 1;
    }
    assert_eq!(cases, 2500); // 2000 random cases, 300 aimed at surrender, 200 weapon casts
    assert!(faults < 200);
}
