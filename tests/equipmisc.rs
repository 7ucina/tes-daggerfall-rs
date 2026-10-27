//! What equip.c and inven.c had left, and 77960's dungeon placer 777B8,
//! against the original (harness/gen_equipmisc.py): each case on a
//! pool-backed world restored first, its objects made and its writes
//! made in the generator's order.
use std::collections::VecDeque;

use daggerfall::equipmisc::{self, EquipHooks};
use daggerfall::itemgen::ItemHooks;
use daggerfall::machine::Machine;
use daggerfall::uisupport::SupportHooks;
mod common;
use common::{hex, PoolWorld};

const FRAMES: u32 = 6;
/// Where the port's stand-in object and move go (the stack's area, out of
/// the digests, as the original's frames are).
const FAKE: u32 = 0x3E_F000;
const MOVE: u32 = 0x3E_F100;

#[derive(Default)]
struct Rec {
    calls: Vec<String>,
    pics: VecDeque<u32>,
    rec: Vec<u8>,
    mouse: VecDeque<(u8, u32, u32)>,
    sight: VecDeque<u32>,
    flags: VecDeque<u32>,
    ys: VecDeque<u32>,
    frames: u32,
}

impl Rec {
    fn log(&mut self, tag: &str, v: &[u32]) {
        let mut s = tag.to_string();
        for x in v {
            s += &format!(" {x:x}");
        }
        self.calls.push(s);
    }
}

impl ItemHooks for Rec {
    fn magic_item(&mut self, _: &mut Machine, item: u32, arg: u32) {
        self.log("MAG", &[item, arg]);
    }
    fn artifact(&mut self, _: &mut Machine, item: u32, arg: u32) {
        self.log("ART", &[item, arg]);
    }
    fn book(&mut self, _: &mut Machine, item: u32, kind: u32) {
        self.log("BOOK", &[item, kind]);
    }
}

impl SupportHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, a: &[u32]) -> u32 {
        let arg = |i: usize| a.get(i).copied().unwrap_or(0);
        match addr {
            0x6_CB53 => {
                let p = self.pics.pop_front().unwrap_or(0);
                self.log("L", &[arg(0), arg(1), p]);
                p
            }
            0x6_CD6E => {
                self.log("O", &[arg(0), 7]);
                7
            }
            0xA_006E => {
                self.log("S", &[arg(0), arg(1), arg(2), 0]);
                0
            }
            0xA_00CB => {
                let n = arg(2) as usize;
                let b = self.rec[..n.min(self.rec.len())].to_vec();
                m.mem[arg(1) as usize..arg(1) as usize + b.len()].copy_from_slice(&b);
                self.log("R", &[arg(0), arg(1), arg(2), arg(2)]);
                arg(2)
            }
            0x9_DEA7 => {
                self.log("C", &[arg(0), 0]);
                0
            }
            0xA_0024 => {
                self.log("F", &[arg(0), arg(1), arg(2)]);
                0
            }
            0x14_4F68 => {
                self.log("P", &[arg(0), arg(1), arg(2), arg(3), arg(4)]);
                0
            }
            0x3_F09F => {
                self.log("B", &[arg(0), arg(1)]);
                0
            }
            0x7_CBA1 => {
                self.log("M", &[arg(0)]);
                0
            }
            0x8_76AD => {
                self.log("E", &[arg(0), arg(1), arg(2), arg(3)]);
                0
            }
            0x9_A6D0 => {
                self.log("J", &[arg(0), arg(1)]);
                0
            }
            0x8_2487 => {
                self.log("H", &[]);
                0
            }
            0x8_059B => {
                self.log("D", &[arg(0)]);
                0
            }
            0x12_B136 => {
                let (b, x, y) = self.mouse.pop_front().unwrap_or((0, 0, 0));
                m.w8(0x12_AC00, b);
                m.w16(0x12_AC04, x as u16);
                m.w16(0x12_AC06, y as u16);
                self.log("K", &[]);
                0
            }
            0xC_DD81 => {
                self.frames += 1;
                self.log("V", &[arg(0)]);
                if self.frames >= FRAMES {
                    m.bound_stop();
                }
                0
            }
            0x2_3C72 => {
                let v = self.sight.pop_front().unwrap_or(0);
                let o = arg(1);
                let at = if o >= 0x3E_0000 {
                    format!("stack {:x} {:x} {:x}", m.r32(o + 7), m.r32(o + 0xB), m.r32(o + 0xF))
                } else {
                    format!("{o:x}")
                };
                self.calls.push(format!("G {:x} {at} {v:x}", arg(0)));
                v
            }
            0x2_257C => {
                let mv = arg(2);
                let f = self.flags.pop_front().unwrap_or(0);
                let mut s = format!("W {:x} {:x} {:x}", arg(0), arg(1), arg(3));
                for k in [0, 4, 8, 0xC, 0x10, 0x14, 0x18, 0x20, 0x24, 0x28] {
                    s += &format!(" {:x}", m.r32(mv + k));
                }
                s += &format!(" {f:x}");
                m.w16(0x19_6D64, f as u16);
                // (as the real routine does) the values 76F3D puts back
                m.w8(0x19_6277, m.r8(0x19_6277) ^ 0x55);
                m.w32(0x19_5C74, m.r32(0x19_5C74).wrapping_add(1));
                self.calls.push(s);
                0
            }
            0x9_8941 => {
                equipmisc::choose_transport(m, self, arg(0));
                0
            }
            _ => panic!("unexpected call {addr:x}"),
        }
    }
}

impl EquipHooks for Rec {
    fn fake_object(&mut self, m: &mut Machine) -> u32 {
        let y = self.ys.pop_front().unwrap_or(0);
        m.w16(FAKE + 3, y as u16);
        self.log("Y", &[y]);
        FAKE
    }
    fn move_buffer(&mut self, _: &mut Machine) -> u32 {
        MOVE
    }
}

fn list(s: &str) -> VecDeque<u32> {
    if s.is_empty() || s == "-" {
        return VecDeque::new();
    }
    s.split(',').map(hex).collect()
}

#[test]
fn matches_original() {
    let Some(mut pw) = PoolWorld::new() else { return };
    let mut seen = std::collections::BTreeMap::new();
    for line in common::vectors("equipmisc.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let op = head[2];
        let args: Vec<u32> = head[3..].iter().filter(|s| **s != "-").map(|s| hex(s)).collect();
        pw.restore();
        pw.player();
        for wr in p[1].split(' ').filter(|s| !s.is_empty()) {
            let f: Vec<&str> = wr.split(':').collect();
            match f[0] {
                "c" => {
                    let c = pw.child(hex(f[1]), hex(f[2]));
                    assert_eq!(c, hex(f[3]), "child: {line:.200}");
                }
                "i" => {
                    let c = pw.item(&mut daggerfall::itemgen::NoItemHooks, hex(f[1]), hex(f[2]), hex(f[3]));
                    assert_eq!(c, hex(f[4]), "item: {line:.200}");
                }
                _ => {
                    let (a, size, v) = (hex(f[0]), hex(f[1]), hex(f[2]));
                    for i in 0..size {
                        pw.m.w8(a + i, (v >> (8 * i)) as u8);
                    }
                }
            }
        }
        let mut h = Rec::default();
        for part in p[2].split(' ') {
            let (k, v) = part.split_once(':').unwrap();
            match k {
                "sight" => h.sight = list(v),
                "flags" => h.flags = list(v),
                "pics" => h.pics = list(v),
                "rec" => h.rec = (0..v.len() / 2).map(|i| u8::from_str_radix(&v[2 * i..2 * i + 2], 16).unwrap()).collect(),
                "mouse" if v != "-" => {
                    h.mouse = v
                        .split(',')
                        .map(|t| {
                            let q: Vec<u32> = t.split('.').map(hex).collect();
                            (q[0] as u8, q[1], q[2])
                        })
                        .collect()
                }
                _ => {}
            }
        }
        // 77639's stand-in object's +3 word, as the original's stack held it
        h.ys = p[4].split(" ; ").filter_map(|c| c.strip_prefix("Y ")).map(hex).collect();
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        let m = &mut pw.m;
        let r: Option<Option<u32>> = m.guard(|m| match op {
            "guild" => equipmisc::guild_stock(m, &mut h, a(0), a(1), a(2)).map(|_| 0),
            "recharge" => equipmisc::recharges(m, &mut h, a(0)).map(|_| 0),
            "ingredient" => equipmisc::ingredient(m, a(0)).map(|_| 0),
            "content" => equipmisc::random_content(m, &mut h, a(0)).map(|_| 0),
            "maps" => equipmisc::map_stock(m, &mut h, a(0)).map(|_| 0),
            "painting" => equipmisc::describe_painting(m, &mut h, a(0)).map(|_| 0),
            "show" => equipmisc::show_painting(m, &mut h).map(|_| 0),
            "invload" => equipmisc::load_inventory(m, &mut h).map(|_| 0),
            "invfree" => {
                equipmisc::free_inventory(m, &mut h);
                Some(0)
            }
            "choose" => {
                equipmisc::choose_transport(m, &mut h, a(0));
                Some(0)
            }
            "ship" => {
                equipmisc::ship(m, &mut h);
                Some(0)
            }
            "onship" => Some(equipmisc::on_ship(m)),
            "menu" => {
                equipmisc::transport_menu(m, &mut h);
                Some(0)
            }
            "dungeon" => equipmisc::place_in_dungeon(m, &mut h, a(0), a(1), a(2)),
            "row" => equipmisc::on_map_row(m, &mut h, a(0), a(1), a(2), a(3)),
            "crowded" => equipmisc::crowded(m, a(0)),
            "fits" => Some(equipmisc::fits(m, &mut h, a(0))),
            _ => panic!("op {op}"),
        });
        let keep = matches!(op, "onship" | "row" | "crowded" | "fits" | "dungeon");
        let res = match r.flatten() {
            _ if m.bounded() => "bound".to_string(),
            Some(v) if keep => format!("ok {v:x}"),
            Some(_) => "ok".to_string(),
            None if m.exit_code == Some(10) => {
                h.calls.push("X".into());
                "exit".to_string()
            }
            None => "fault".to_string(),
        };
        *seen.entry(format!("{op} {}", res.split(' ').next().unwrap())).or_insert(0) += 1;
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(res, p[3], "result: {line:.300}");
        assert_eq!(calls, p[4], "calls: {line:.400}");
        assert_eq!(pw.digests(), p[5], "digests: {line:.300}");
    }
    eprintln!("{seen:?}");
    assert!(seen.values().sum::<i32>() >= 1000);
}
