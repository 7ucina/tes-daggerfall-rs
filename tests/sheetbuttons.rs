//! sheet.c's table-reached buttons against the original
//! (harness/gen_sheetbuttons.py): the name box, the inventory, the
//! factions' list, the spellbook, the skill lists, the class's help, the
//! logbook, the empty button, an attribute's button, a trainer's offer
//! and TEXT.RSC closed; the result, the calls by address (the stubs'
//! planned answers, the mouse reads letting the button go), DGROUP and
//! the work areas compared, faults included.
use daggerfall::machine::Machine;
use daggerfall::sheetbuttons::{self as sb, SheetHooks};
mod common;
use common::{fill, fnv, hex};

const ITEMS: u32 = 0x30_2000;
const TABLE: u32 = 0x31_0000;
const TOP: u32 = 0x1FF_F000;

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
}

/// The stubs: logged, 55748 and 6CB53 answering from the case's queue;
/// the mouse read lets the button go after the planned count.
struct Rec(Vec<String>, Vec<u32>, u32);

impl SheetHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if addr == 0x12_B136 {
            common::log(m, &mut self.0, "12b136".to_string());
            self.2 = self.2.wrapping_sub(1);
            if self.2 as i32 <= 0 {
                m.w8(0x12_AC00, 0);
            }
            return 0;
        }
        let mut s = format!("{addr:x}");
        for a in args {
            s += &format!(" {a:x}");
        }
        let r = if matches!(addr, 0x5_5748 | 0x6_CB53) {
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
    for line in common::vectors("sheetbuttons.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let seed = hex(head[2]) as u64;
        m.mem[0x17_0000..0x1B_0000].copy_from_slice(&base);
        for (a, k, s) in [(ITEMS, 0x4000, 1), (TABLE, 0x4000, 2), (TOP, 0x1000, 3)] {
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
        let args: Vec<u32> = p[1].split(' ').filter(|s| !s.is_empty()).map(hex).collect();
        let arg = args[0];
        let mut h = Rec(Vec::new(), args[2..].to_vec(), args[1]);
        let got = common::run(&mut m, |m| {
            match head[0] {
                "name" => sb::name_box(m, &mut h)?,
                "inv" => sb::inventory(m, &mut h)?,
                "factions" => sb::factions(m, &mut h)?,
                "book" => sb::spellbook(m, &mut h)?,
                "primary" => sb::primary_skills(m, &mut h),
                "major" => sb::major_skills(m, &mut h),
                "minor" => sb::minor_skills(m, &mut h),
                "help" => sb::class_help(m, &mut h)?,
                "log" => sb::logbook(m, &mut h)?,
                "empty" => sb::nothing(),
                "attr" => sb::attribute(m, &mut h, arg),
                "trainer" => sb::trainer(m, &mut h, arg),
                "close" => sb::close_text(m, &mut h),
                op => panic!("op {op}"),
            }
            Some(())
        });
        let res = if got.is_some() { "ok" } else { "fault" };
        assert_eq!(res, p[3], "result: {}", p[0]);
        let calls = if h.0.is_empty() { "-".to_string() } else { h.0.join(" ; ") };
        assert_eq!(calls, p[4], "calls: {}", p[0]);
        let dig = [
            fnv(&m.mem[0x17_0000..0x1B_0000]),
            fnv(&m.mem[ITEMS as usize..ITEMS as usize + 0x4000]),
            fnv(&m.mem[TABLE as usize..TABLE as usize + 0x4000]),
            fnv(&m.mem[TOP as usize..TOP as usize + 0x1000]),
        ];
        let want: Vec<&str> = p[5].split(' ').collect();
        for (i, (g, w)) in dig.iter().zip(want.iter()).enumerate() {
            assert_eq!(&format!("{g:08x}"), w, "digest {i}: {}", p[0]);
        }
        cases += 1;
    }
    assert_eq!(cases, 1200);
}
