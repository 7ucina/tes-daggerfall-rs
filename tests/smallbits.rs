//! The Engine's last small defaults against the original
//! (harness/gen_smallbits.py): the left-behind notice 3C4DE, an action's
//! binding held 42F0F, today's holiday told 4B796, the riding sound let
//! go 82487, a quest's logbook line 6AED1, the axis split 42E8C, the counter offer 687C5, the number field 8C4E4, a recipe ready 9046D and
//! XnGine's table marks CDC99; the result, the calls by address, DGROUP
//! and the work areas compared, faults included.
use daggerfall::machine::Machine;
use daggerfall::smallbits::{self, SmallHooks};
mod common;
use common::{fill, fnv, hex};

const ITEMS: u32 = 0x30_2000;
const TABLE: u32 = 0x31_0000;
const TOP: u32 = 0x1FF_F000;

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
}

/// 3C6F1 answers the case's planned value; the boxes are logged.
struct Rec(Vec<String>, u32);

impl SmallHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let mut s = format!("{addr:x}");
        for a in args {
            s += &format!(" {a:x}");
        }
        let planned = addr == 0x3_C6F1 || addr == 0x6_96F9;
        let r = if planned { self.1 } else { 0 };
        if planned {
            s += &format!(" {r:x}");
        }
        common::log(m, &mut self.0, s);
        r
    }
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let keep: Vec<(usize, Vec<u8>)> = [
        (0x17_0000usize, 0x4_0000usize),
        (0x13_2F00, 0x100),
        (0x14_2300, 0x100),
        (0x15_2A00, 0x40),
        (0x12_AC00, 0x10),
        (0x12_B500, 0x10),
        (0x12_DA40, 0x20),
    ]
    .iter()
    .map(|&(a, k)| (a, m.mem[a..a + k].to_vec()))
    .collect();
    let mut cases = 0;
    for line in common::vectors("smallbits.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let seed = hex(head[2]) as u64;
        for (a, b) in &keep {
            m.mem[*a..*a + b.len()].copy_from_slice(b);
        }
        for (a, k, s) in [(ITEMS, 0x4000, 1), (TABLE, 0x4000, 2), (TOP, 0x1000, 3)] {
            put(&mut m, a, &fill(seed ^ s, k));
        }
        for wr in p[2].split(' ').filter(|s| !s.is_empty() && *s != "-") {
            if let Some(name) = wr.strip_prefix("name:") {
                // the place name at ITEMS + 3000h, 0-terminated
                let b: Vec<u8> = if name == "-" {
                    Vec::new()
                } else {
                    (0..name.len() / 2).map(|i| u8::from_str_radix(&name[2 * i..2 * i + 2], 16).unwrap()).collect()
                };
                put(&mut m, ITEMS + 0x3000, &b);
                m.w8(ITEMS + 0x3000 + b.len() as u32, 0);
                continue;
            }
            let f: Vec<&str> = wr.split(':').collect();
            let (wa, size, v) = (hex(f[0]), f[1].parse::<u32>().unwrap(), hex(f[2]));
            for k in 0..size {
                m.w8(wa + k, (v >> (8 * k)) as u8);
            }
        }
        let args: Vec<u32> = p[1].split(' ').map(hex).collect();
        let arg = args[0];
        let mut h = Rec(Vec::new(), arg);
        let got = common::run(&mut m, |m| {
            let v = match head[0] {
                "left" => {
                    smallbits::left_notice(m, &mut h);
                    None
                }
                "binding" => Some(smallbits::binding_held(m, arg)),
                "axis" => {
                    smallbits::axis_split(m, arg);
                    None
                }
                "recipe" => Some(smallbits::recipe_ready(m, arg)),
                "marks" => Some(smallbits::mark_table(m, arg)),
                "number" => {
                    smallbits::number_field(m, arg);
                    None
                }
                "offer" => {
                    smallbits::counter_offer(m, &mut h)?;
                    None
                }
                "holiday" => {
                    smallbits::holiday_notice(m, &mut h);
                    None
                }
                "ride" => {
                    smallbits::ride_sound_release(m, &mut h);
                    None
                }
                "logadd" => {
                    daggerfall::logbook::add_entry(m, args[0], args[1], args[2]);
                    None
                }
                "range" => {
                    daggerfall::arrive::people_range(m);
                    None
                }
                "zero" => Some(daggerfall::text::no_building()),
                "holname" => Some(daggerfall::calendar::holiday_name(m, args[0], args[1])),
                op => panic!("op {op}"),
            };
            Some(v)
        });
        let res = match got {
            None => "fault".to_string(),
            Some(None) => "ok".to_string(),
            Some(Some(v)) => format!("{v:x}"),
        };
        assert_eq!(res, p[3], "result: {}", p[0]);
        let calls = if h.0.is_empty() { "-".to_string() } else { h.0.join(" ; ") };
        assert_eq!(calls, p[4], "calls: {}", p[0]);
        let dig = [
            fnv(&m.mem[0x17_0000..0x1B_0000]),
            fnv(&m.mem[ITEMS as usize..ITEMS as usize + 0x4000]),
            fnv(&m.mem[TABLE as usize..TABLE as usize + 0x4000]),
            fnv(&m.mem[TOP as usize..TOP as usize + 0x1000]),
            fnv(&m.mem[0x12_B500..0x12_B510]),
            fnv(&m.mem[0x14_2300..0x14_2400]),
        ];
        let want: Vec<&str> = p[5].split(' ').collect();
        for (i, (g, w)) in dig.iter().zip(want.iter()).enumerate() {
            assert_eq!(&format!("{g:08x}"), w, "digest {i}: {}", p[0]);
        }
        cases += 1;
    }
    assert_eq!(cases, 2700);
}
