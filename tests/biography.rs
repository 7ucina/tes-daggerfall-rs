//! career.c's biography viewer against the original
//! (harness/gen_biography.py): the screen 255B7, a page drawn 2576B, page
//! down 254E2 and up 25539, the lines counted 2581C, 24BD9's pick and
//! 24AB1's click on an answer (its own block of 200 at the end); the
//! result, the calls by address (the stubs' planned answers, the mouse's
//! script), DGROUP, the item area, the top page and the screen compared,
//! faults included.
use daggerfall::biography::{self as bio, BioHooks};
use daggerfall::machine::Machine;
mod common;
use common::{fill, fnv, hex};

const ITEMS: u32 = 0x30_2000;
const TOP: u32 = 0x1FF_F000;
const SCREEN: u32 = 0x1E0_0000;
const PIC: u32 = 0x1E1_0000;

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
}

/// The stubs: logged, 6CB53 answering from the case's queue; the mouse
/// read plays the script, then lets go and clicks the third button (the
/// click cases: presses and lets go at (50h, 50h), in answer 0's box).
struct Rec(Vec<String>, Vec<u32>, Vec<(u8, u16, u16)>, bool);

impl BioHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if addr == 0x12_B136 {
            common::log(m, &mut self.0, "12b136".to_string());
            let (b, x, y) = if !self.2.is_empty() {
                self.2.remove(0)
            } else if self.3 {
                (u8::from(m.r8(0x12_AC00) == 0), 0x50, 0x50)
            } else if m.r8(0x19_6279) & 1 != 0 {
                (0, 0x120, 0xC0)
            } else {
                (1, 0x120, 0xC0)
            };
            m.w8(0x12_AC00, b);
            m.w16(0x12_AC04, x);
            m.w16(0x12_AC06, y);
            return 0;
        }
        let mut s = format!("{addr:x}");
        for a in args {
            s += &format!(" {a:x}");
        }
        let r = if addr == 0x6_CB53 {
            let v = if self.1.is_empty() { 0 } else { self.1.remove(0) };
            s += &format!(" {v:x}");
            v
        } else {
            0
        };
        common::log(m, &mut self.0, s);
        r
    }
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let base = m.mem[0x17_0000..0x1B_0000].to_vec();
    let mut cases = 0;
    for line in common::vectors("biography.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let seed = hex(head[2]) as u64;
        m.mem[0x17_0000..0x1B_0000].copy_from_slice(&base);
        for (a, k, s) in [(ITEMS, 0x4000, 1), (TOP, 0x1000, 3), (SCREEN, 0xFA00, 4), (PIC, 0xFA00, 5)] {
            put(&mut m, a, &fill(seed ^ s, k));
        }
        for wr in p[2].split(' ').filter(|s| !s.is_empty() && *s != "-") {
            if let Some(rest) = wr.strip_prefix('s') {
                let (a, b) = rest.split_once(':').unwrap();
                let bytes: Vec<u8> = (0..b.len() / 2).map(|i| u8::from_str_radix(&b[2 * i..2 * i + 2], 16).unwrap()).collect();
                put(&mut m, hex(a), &bytes);
                continue;
            }
            let f: Vec<&str> = wr.split(':').collect();
            let (wa, size, v) = (hex(f[0]), f[1].parse::<u32>().unwrap(), hex(f[2]));
            for k in 0..size {
                m.w8(wa + k, (v >> (8 * k)) as u8);
            }
        }
        let (q, sc) = p[1].split_once(" / ").unwrap();
        let answers: Vec<u32> = q.split(' ').filter(|s| !s.is_empty()).map(hex).collect();
        let script = sc
            .split(' ')
            .filter(|s| !s.is_empty())
            .map(|t| {
                let v: Vec<u32> = t.split(',').map(hex).collect();
                (v[0] as u8, v[1] as u16, v[2] as u16)
            })
            .collect();
        let mut h = Rec(Vec::new(), answers, script, head[0] == "click");
        let got = common::run(&mut m, |m| {
            let v = match head[0] {
                "show" => {
                    bio::show(m, &mut h)?;
                    None
                }
                "down" => {
                    bio::page_down(m)?;
                    None
                }
                "up" => {
                    bio::page_up(m)?;
                    None
                }
                "count" => Some(bio::count_lines(m)?),
                "draw" => {
                    bio::draw(m, &mut h)?;
                    None
                }
                "pick" => {
                    bio::pick_answer(m);
                    None
                }
                "click" => {
                    bio::click_answer(m, &mut h)?;
                    None
                }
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
            fnv(&m.mem[TOP as usize..TOP as usize + 0x1000]),
            fnv(&m.mem[SCREEN as usize..SCREEN as usize + 0xFA00]),
        ];
        let want: Vec<&str> = p[5].split(' ').collect();
        for (i, (g, w)) in dig.iter().zip(want.iter()).enumerate() {
            assert_eq!(&format!("{g:08x}"), w, "digest {i}: {}", p[0]);
        }
        cases += 1;
    }
    assert_eq!(cases, 1400);
}
