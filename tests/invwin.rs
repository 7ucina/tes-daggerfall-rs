//! The inventory window (src/invwin.rs) against the original
//! (harness/gen_invwin.py): frames with a click, opening, closing,
//! drawing, the clicks and buttons, on a pool-backed world.
use daggerfall::inventory::{EquipHooks, InvHooks};
use daggerfall::invuse::{ActionHooks, MAP_SCRATCH};
use daggerfall::invwin::*;
use daggerfall::itemgen::ItemHooks;
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
use std::collections::VecDeque;
mod common;
use common::hex;

const SCRATCH: u32 = 0x60_0000;
const MAPREC: u32 = 0x62_3000;
const PICS: u32 = 0x71_0000;
const BUFS: [(u32, usize); 12] = [
    (SCRATCH + 0xD6D8, 0x200),
    (SCRATCH + 0xF618, 0x100),
    (0x62_0000, 0x80),
    (0x62_1000, 0x20),
    (0x62_2000, 0x100),
    (MAPREC, 0x40),
    (0x62_4000, 0x40),
    (0x62_4100, 0x10),
    (0x62_4200, 0x40),
    (0x62_4300, 0x10),
    (0x62_5000, 0x7D * 0xD0),
    (0x70_0000, 64000),
];

struct Rec {
    log: Vec<String>,
    spawned: u32,
    key: u32,
    typed: u32,
    stale: VecDeque<(u32, u32)>,
    failed: bool,
}

fn args(a: &[u32]) -> String {
    a.iter().map(|v| format!(" {v:x}")).collect()
}

impl InvHooks for Rec {
    fn break_item(&mut self, m: &mut Machine, item: u32) -> Option<()> {
        common::log(m, &mut self.log, format!("96f95 {item:x}"));
        Some(())
    }
    fn message(&mut self, m: &mut Machine, id: u32, flag: u32) {
        common::log(m, &mut self.log, format!("3f09f {id:x} {flag:x}"));
    }
    fn quest_call(&mut self, m: &mut Machine, addr: u32, a: &[u32]) -> u32 {
        common::log(m, &mut self.log, format!("{addr:x}{}", args(a)));
        0
    }
    fn remove_effect(&mut self, m: &mut Machine, effect: u32) {
        common::log(m, &mut self.log, format!("8a4e4 {effect:x}"));
    }
    fn start_spell(&mut self, m: &mut Machine, obj: u32) {
        common::log(m, &mut self.log, format!("5afd5 {obj:x}"));
    }
}

impl EquipHooks for Rec {
    fn sound(&mut self, m: &mut Machine, id: u32, at: u32, volume: u32) {
        common::log(m, &mut self.log, format!("69938 {id:x} {at:x} {volume:x}"));
    }
}

impl ItemHooks for Rec {
    fn magic_item(&mut self, m: &mut Machine, item: u32, arg: u32) {
        common::log(m, &mut self.log, format!("60430 {item:x} {arg:x}"));
    }
    fn artifact(&mut self, m: &mut Machine, item: u32, arg: u32) {
        common::log(m, &mut self.log, format!("6077f {item:x} {arg:x}"));
    }
    fn book(&mut self, m: &mut Machine, item: u32, kind: u32) {
        common::log(m, &mut self.log, format!("5f75b {item:x} {kind:x}"));
    }
}

impl ActionHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, a: &[u32]) -> u32 {
        match addr {
            0x12_B136 => {
                m.w8(0x12_AC00, 0);
                common::log(m, &mut self.log, "12b136".to_string());
            }
            0x8_80F8 => {
                m.w32(a[0] + 0xC, MAPREC);
                common::log(m, &mut self.log, "880f8 F".to_string());
            }
            0x8_6397 => {
                let f = if a[0] == MAP_SCRATCH { "F".to_string() } else { format!("{:x}", a[0]) };
                common::log(m, &mut self.log, format!("86397 {f}"));
            }
            0x6_3495 => {
                common::log(m, &mut self.log, format!("63495{} {:x}", args(a), self.spawned));
                return self.spawned;
            }
            0x4_2F0F => {
                common::log(m, &mut self.log, format!("42f0f{} {:x}", args(a), self.key));
                return self.key;
            }
            0x8_C4E4 => {
                m.w32(0x19_5B8C, self.typed);
                common::log(m, &mut self.log, format!("8c4e4{}", args(a)));
            }
            0x9_830F => {
                let (l, i) = self.stale.front().copied().unwrap_or((0, 0));
                if a[0] == 0 {
                    return l;
                }
                self.stale.pop_front();
                common::log(m, &mut self.log, format!("9830f {l:x} {i:x}"));
                return i;
            }
            0x9_2BF7 => {
                if close(m, self).is_none() {
                    self.failed = true;
                }
            }
            _ => common::log(m, &mut self.log, format!("{addr:x}{}", args(a))),
        }
        0
    }
}

#[test]
fn matches_original() {
    let Some(mut pw) = common::PoolWorld::new() else { return };
    let mut seen = std::collections::BTreeMap::<String, u32>::new();
    let low = pw.m.mem[..0x1_0000].to_vec();
    for line in common::vectors("invwin.txt").lines() {
        pw.restore();
        pw.m.mem[..0x1_0000].copy_from_slice(&low);
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let (op, n) = (head[0], head[1]);
        if std::env::var_os("INVWIN_TRACE").is_some() {
            eprintln!("case {n} {op}");
        }
        let a: Vec<u32> = if head[3] == "-" { vec![] } else { head[3..].iter().map(|s| hex(s)).collect() };
        pw.m.w32(SEED, hex(head[2]));
        let stale: VecDeque<(u32, u32)> = if p.len() > 3 {
            p[2].split(" ; ")
                .filter_map(|c| c.find("9830f ").map(|i| &c[i + 6..]))
                .map(|c| {
                    let (l, i) = c.split_once(' ').unwrap();
                    (hex(l), hex(i))
                })
                .collect()
        } else {
            VecDeque::new()
        };
        let mut h = Rec { log: vec![], spawned: 0, key: 0, typed: 0, stale, failed: false };
        let player = pw.player();
        let world = pw.m.r32(common::WORLD);
        let wagon = pw.child(world, 0x10);
        let pile = pw.child(world, 0x10);
        let bag = pw.child(player, 0x10);
        // the category containers as made (a case may clear their slots)
        let cats: Vec<u32> = (0..4).map(|k| pw.m.r32(common::CONTAINERS + 4 * k)).collect();
        pw.m.w32(0x19_59E8, wagon);
        let n64: u64 = n.parse().unwrap();
        for (k, (b, s)) in BUFS.into_iter().enumerate() {
            pw.m.mem[b as usize..b as usize + s].copy_from_slice(&common::fill(n64 * 32 + k as u64, s));
        }
        for k in 0..9u32 {
            let b = (PICS + k * 0x1_0000) as usize;
            pw.m.mem[b..b + 0x1_0000].copy_from_slice(&common::fill(n64 * 32 + 12 + k as u64, 0x1_0000));
        }
        let mut objs = vec![];
        for t in p[1].split(' ') {
            if let Some(k) = t.strip_prefix(">r") {
                // an item moved under the repairer's container (8DD46)
                daggerfall::object::move_to(&mut pw.m, 0x19_6120, objs[k.parse::<usize>().unwrap()]);
            } else if t == "+g" {
                // an empty ground pile
                pw.child(world, 0x10);
            } else if let Some(it) = t.strip_prefix('+') {
                let f: Vec<&str> = it.split('/').collect();
                let parent = match f[0] {
                    "p" => pile,
                    "w" => wagon,
                    "b" => bag,
                    c if c.starts_with('c') => cats[c[1..].parse::<usize>().unwrap()],
                    i => objs[i[1..].parse::<usize>().unwrap()],
                };
                objs.push(pw.item(&mut h, parent, hex(f[1]), hex(f[2])));
            } else if let Some(v) = t.strip_prefix("k=") {
                h.key = hex(v);
            } else if let Some(v) = t.strip_prefix("t=") {
                h.typed = hex(v);
            } else {
                let (addr, rest) = t.split_once('=').unwrap();
                let (size, v) = rest.split_once(':').unwrap();
                let (addr, size, v) = (hex(addr) as usize, size.parse::<usize>().unwrap(), hex(v));
                pw.m.mem[addr..addr + size].copy_from_slice(&v.to_le_bytes()[..size]);
            }
        }
        h.log.clear();
        let m = &mut pw.m;
        let res: Option<Option<u32>> = common::run(m, |m| match op {
            "frame" => frame(m, &mut h).map(|_| None),
            "sdown" => {
                scroll_down(m, LEFT_TOP, 0x1A_A58A);
                Some(None)
            }
            "sdown2" => {
                scroll_down(m, RIGHT_TOP, 0x1A_A584);
                Some(None)
            }
            "open" => open(m, &mut h, a[0], a[1], a[2]).map(|v| Some(v & 0xFF)),
            "over" => open_over(m, &mut h, a[0], a[1], a[2]).map(|_| None),
            "close" => close(m, &mut h).map(|_| None),
            "draw" => draw(m, &mut h).map(|_| None),
            "slot" => slot_click(m, &mut h, a[0]).map(|_| None),
            "row" => row_click(m, &mut h, a[0], a[1]).map(|_| None),
            "doll" => doll_click(m, &mut h).map(|_| None),
            "own" => own_click(m, &mut h, a[0]).map(|_| None),
            "pilec" => pile_click(m, &mut h, a[0]).map(|_| None),
            "hide" => {
                hide(m, &mut h);
                Some(None)
            }
            "steal" => steal(m, &mut h).map(|_| None),
            "identify" => identify(m, &mut h).map(|_| None),
            "giveback" => give_back(m, &mut h).map(|_| None),
            "gold" => {
                drop_gold(m, &mut h);
                Some(None)
            }
            "weapons" => {
                weapons_held(m, a[0]);
                Some(None)
            }
            "values" => {
                refresh_values(m);
                Some(None)
            }
            "nohorse" => drop_wagon_unless_horse(m).map(|_| None),
            "wagon" => make_wagon(m).map(|_| None),
            "arrows" => add_arrows(m, &mut h, a[0], a[1]).map(|_| None),
            "share" => {
                hidden_share(m);
                Some(None)
            }
            "room" => Some(Some(hiding_room(m, a[0]) as u32)),
            "tab" => {
                pick_tab(m, a[0]);
                Some(None)
            }
            "showwagon" => {
                show_wagon(m);
                Some(None)
            }
            _ => panic!("{op}"),
        });
        let res = if h.failed { None } else { res };
        *seen.entry(op.to_string()).or_default() += 1;
        if p[2] == "hang" {
            // out of budget anywhere: result only
            assert_eq!(res, None, "case {n}: {}", p[0]);
            assert_eq!(m.exit_code, None, "case {n}: {}", p[0]);
            continue;
        }
        let r: Vec<&str> = p[2].splitn(2, ' ').collect();
        if r[0] == "fault" {
            // compared like an ok line up to the faulting access
            assert_eq!(res, None, "case {n}: {}", p[0]);
            assert!(m.latched(), "a None that isn't a latched fault, case {n}: {}", p[0]);
            assert_eq!(m.exit_code, None, "the port ended the game where the original faulted");
        } else if r[0] == "bound" {
            // stopped where the port gives up (a pile met twice in 92BF7's
            // walk): compared like a fault line up to there
            assert_eq!(res, None, "case {n}: {}", p[0]);
            assert!(m.bounded() && !m.latched(), "the port must give up here, case {n}: {}", p[0]);
            assert_eq!(m.exit_code, None, "case {n}: {}", p[0]);
        } else {
            let res = res.unwrap_or_else(|| panic!("case {n}: port gave None, original {}", &p[2][..p[2].len().min(300)]));
            if let Some(v) = res {
                let want = if op == "open" { hex(r[0]) & 0xFF } else { hex(r[0]) };
                assert_eq!(v, want, "result, case {n}: {}", p[0]);
            }
        }
        let calls = if h.log.is_empty() { "-".to_string() } else { h.log.join(" ; ") };
        assert_eq!(calls, r[1], "calls, case {n}: {}", p[0]);
        if m.r32(0x19_0EAC) == MAP_SCRATCH {
            m.w32(0x19_0EAC, 0);
        }
        if std::env::var("INVWIN_DUMP").ok().as_deref() == Some(n) {
            std::fs::write(std::env::var("INVWIN_DUMP_TO").unwrap(), &m.mem[0x17_0000..0x180_0000]).unwrap();
        }
        let mut ds: Vec<String> = BUFS
            .iter()
            .map(|&(b, s)| format!("{:08x}", common::fnv(&m.mem[b as usize..b as usize + s])))
            .collect();
        ds.push(format!("{:x}", m.r32(SEED)));
        ds.push(pw.digests());
        assert_eq!(ds.join(" "), p[3], "state, case {n}: {}", p[0]);
    }
    assert!(seen.values().sum::<u32>() >= 2000, "{seen:?}");
}
