//! The screens' small table-reached routines against the original
//! (harness/gen_screenbits.py): icons.c's buttons, logbook.c's page
//! buttons and entry cleared, pickbook.c's picks, click.c's buttons and
//! book.c's 5A54A; the result, the calls by address, DGROUP, the item area
//! and the top page compared, faults included.
use daggerfall::machine::Machine;
use daggerfall::screenbits::{self as sb, ScreenHooks};
mod common;
use common::{fill, fnv, hex};

const ITEMS: u32 = 0x30_2000;
const TOP: u32 = 0x1FF_F000;

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
}

struct Rec(Vec<String>);

impl ScreenHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let mut s = format!("{addr:x}");
        for a in args {
            s += &format!(" {a:x}");
        }
        common::log(m, &mut self.0, s);
        0
    }
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let base = m.mem[0x17_0000..0x1B_0000].to_vec();
    let mut cases = 0;
    for line in common::vectors("screenbits.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let seed = hex(head[2]) as u64;
        m.mem[0x17_0000..0x1B_0000].copy_from_slice(&base);
        for (a, k, s) in [(ITEMS, 0x4000, 1), (TOP, 0x1000, 3)] {
            put(&mut m, a, &fill(seed ^ s, k));
        }
        for wr in p[2].split(' ').filter(|s| !s.is_empty() && *s != "-") {
            let f: Vec<&str> = wr.split(':').collect();
            let (wa, size, v) = (hex(f[0]), f[1].parse::<u32>().unwrap(), hex(f[2]));
            for k in 0..size {
                m.w8(wa + k, (v >> (8 * k)) as u8);
            }
        }
        let r: Vec<u32> = p[1].split(' ').map(hex).collect();
        let mut h = Rec(Vec::new());
        let got = common::run(&mut m, |m| {
            let h = &mut h;
            match head[0] {
                "sheet" => sb::icon_sheet(m, h),
                "spellbook" => sb::icon_spellbook(m, h),
                "use" => sb::icon_use(m, h),
                "inventory" => sb::icon_inventory(m, h),
                "i4259c" => sb::icon_4259c(m, h),
                "i98651" => sb::icon_98651(m, h),
                "map" => sb::icon_map(m, h, r[0]),
                "i717ec" => sb::icon_717ec(m, h),
                "i4330a" => sb::icon_4330a(m, h),
                "logback" => sb::log_back(m, h),
                "logon" => sb::log_on(m, h),
                "logclear" => sb::log_clear(m, r[0], r[1]),
                "pick0" => sb::pick(m, h, 0),
                "pick1" => sb::pick(m, h, 1),
                "pick2" => sb::pick(m, h, 2),
                "c75ae9" => sb::click_75ae9(m, h),
                "c75b18" => sb::click_75b18(m, h),
                "c75b3f" => sb::click_75b3f(m, h),
                "c75d73" => sb::click_75d73(m, h),
                "c75d9a" => sb::click_75d9a(m, h),
                "c75dc1" => sb::click_75dc1(m, h),
                "c75e7b" => sb::click_75e7b(m, h, r[0], r[1]),
                "c7606c" => sb::click_7606c(),
                "b5a54a" => sb::book_5a54a(m, h, r[0], r[1], r[2]),
                op => panic!("op {op}"),
            }
            if m.stopped() { None } else { Some(()) }
        });
        let res = if got.is_some() { "ok" } else { "fault" };
        assert_eq!(res, p[3], "result: {}", p[0]);
        let calls = if h.0.is_empty() { "-".to_string() } else { h.0.join(" ; ") };
        assert_eq!(calls, p[4], "calls: {}", p[0]);
        let dig = [
            fnv(&m.mem[0x17_0000..0x1B_0000]),
            fnv(&m.mem[ITEMS as usize..ITEMS as usize + 0x4000]),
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
