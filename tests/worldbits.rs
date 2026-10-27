//! World leftovers against the original (harness/gen_worldbits.py): the
//! night's spawns 26508, the sky's buffers freed 3503D, the object pool
//! freed 8D9B9, any pool freed 69F39 and haggling's offer settled 686DA;
//! the result, the calls by address, DGROUP and the work areas compared,
//! faults included.
use daggerfall::machine::Machine;
use daggerfall::worldbits::{self, WorldHooks};
mod common;
use common::{fill, fnv, hex};

const ITEMS: u32 = 0x30_2000;
const TOP: u32 = 0x1FF_F000;

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
}

/// Every call by address logged with its arguments.
struct Rec(Vec<String>);

impl WorldHooks for Rec {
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
    let dg = m.mem[0x17_0000..0x1B_0000].to_vec();
    let mut cases = 0;
    for line in common::vectors("worldbits.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let seed = hex(head[2]) as u64;
        put(&mut m, 0x17_0000, &dg);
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
        let arg = hex(p[1]);
        let mut h = Rec(Vec::new());
        let got = common::run(&mut m, |m| {
            match head[0] {
                "night" => worldbits::night_spawns(m, &mut h),
                "sky" => worldbits::sky_free(m, &mut h),
                "objects" => worldbits::objects_done(m, &mut h),
                "pool" => worldbits::pool_done(m, &mut h, arg),
                "offer" => worldbits::offer_settled(m, &mut h, arg),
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
