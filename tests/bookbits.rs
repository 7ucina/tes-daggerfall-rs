//! Book.c's and spells.c's prompt routines and the persona's name against
//! the original (harness/gen_bookbits.py): a page's picture loaded
//! 5A1C8, the jump to a page 5A3BC, the spellmaker's name entry 37856
//! and the text code 1hn 49DD4; the result, the calls by address,
//! DGROUP and the work areas compared, faults included.
use daggerfall::machine::Machine;
use daggerfall::smallbits::SmallHooks;
mod common;
use common::{fill, fnv, hex};

const ITEMS: u32 = 0x30_2000;
const TOP: u32 = 0x1FF_F000;

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
}

/// 6CB53 and 8B43B answer the case's planned value; the rest is logged.
struct Rec(Vec<String>, u32);

impl Rec {
    fn log(&mut self, m: &Machine, addr: u32, args: &[u32]) -> u32 {
        let mut s = format!("{addr:x}");
        for a in args {
            s += &format!(" {a:x}");
        }
        let planned = addr == 0x6_CB53 || addr == 0x8_B43B;
        let r = if planned { self.1 } else { 0 };
        if planned {
            s += &format!(" {r:x}");
        }
        common::log(m, &mut self.0, s);
        r
    }
}

impl SmallHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.log(m, addr, args)
    }
}

impl daggerfall::book::BookOpenHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.log(m, addr, args)
    }
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let keep: Vec<(usize, Vec<u8>)> =
        [(0x17_0000usize, 0x4_0000usize), (0x12_B500, 0x10)].iter().map(|&(a, k)| (a, m.mem[a..a + k].to_vec())).collect();
    let mut cases = 0;
    for line in common::vectors("bookbits.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let seed = hex(head[2]) as u64;
        for (a, b) in &keep {
            m.mem[*a..*a + b.len()].copy_from_slice(b);
        }
        for (a, k, s) in [(ITEMS, 0x4000, 1), (TOP, 0x1000, 3)] {
            put(&mut m, a, &fill(seed ^ s, k));
        }
        let args: Vec<u32> = p[1].split(' ').map(hex).collect();
        let (arg, planned) = (args[0], args[1]);
        for wr in p[2].split(' ').filter(|s| !s.is_empty() && *s != "-") {
            if let Some(st) = wr.strip_prefix('s') {
                let (a, b) = st.split_once(':').unwrap();
                let b: Vec<u8> =
                    if b == "-" { Vec::new() } else { (0..b.len() / 2).map(|i| u8::from_str_radix(&b[2 * i..2 * i + 2], 16).unwrap()).collect() };
                put(&mut m, hex(a), &b);
                m.w8(hex(a) + b.len() as u32, 0);
                continue;
            }
            let f: Vec<&str> = wr.split(':').collect();
            let (wa, size, v) = (hex(f[0]), f[1].parse::<u32>().unwrap(), hex(f[2]));
            for k in 0..size {
                m.w8(wa + k, (v >> (8 * k)) as u8);
            }
        }
        let mut h = Rec(Vec::new(), planned);
        let got = common::run(&mut m, |m| match head[0] {
            "pic" => daggerfall::book::picture(m, &mut h, arg).map(|_| None),
            "jump" => daggerfall::book::jump(m, &mut h).map(|_| None),
            "spname" => daggerfall::spellmaker::name_entry(m, &mut h).map(|_| None),
            "persona" => {
                let h = &mut h;
                daggerfall::text::persona_name(m, |m, set, gender, seed| Some(h.log(m, 0x8_B43B, &[set as u32, gender as u32, seed])))
                    .map(Some)
            }
            op => panic!("op {op}"),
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
            fnv(&m.mem[0x12_B500..0x12_B510]),
        ];
        let want: Vec<&str> = p[5].split(' ').collect();
        for (i, (g, w)) in dig.iter().zip(want.iter()).enumerate() {
            assert_eq!(&format!("{g:08x}"), w, "digest {i}: {}", p[0]);
        }
        cases += 1;
    }
    assert_eq!(cases, 1200);
}
