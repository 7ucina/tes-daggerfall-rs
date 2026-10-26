//! The rarely reached routines against the original (harness/gen_rare.py):
//! a creature's armour values 4D195, the treasure extra 614FB, a
//! climbable floor 82609, the screen shake's sine CE6D4 and the point
//! ahead CE70D.
use daggerfall::itemgen::ItemHooks;
use daggerfall::machine::{MEM_TOP, Machine};
use daggerfall::object::{create_child, init};
use daggerfall::random::SEED;
mod common;
use common::hex;

const MSG: u32 = 0x37_2000;
const PT: u32 = 0x3E_0000;
const CSIZE: u32 = 0x300;
const PSIZE: u32 = 0x200;
const ISIZE: u32 = 0x100;

#[derive(Default)]
struct Rec {
    calls: Vec<String>,
}

impl ItemHooks for Rec {
    fn magic_item(&mut self, _: &mut Machine, item: u32, arg: u32) {
        self.calls.push(format!("M {item:x} {arg:x}"));
    }
    fn artifact(&mut self, _: &mut Machine, item: u32, arg: u32) {
        self.calls.push(format!("R {item:x} {arg:x}"));
    }
    fn book(&mut self, _: &mut Machine, item: u32, kind: u32) {
        self.calls.push(format!("B {item:x} {kind:x}"));
    }
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn digest(m: &Machine, a: u32, n: u32) -> String {
    format!("{:08x}", common::fnv(&m.mem[a as usize..(a + n) as usize]))
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    init(&mut m).unwrap();
    m.w32(0x19_5C44, MSG);
    let top = m.dpmi_top;
    let base = m.mem[0x1_0000..0x40_0000].to_vec();
    let arena = m.mem[0x100_0000..top as usize].to_vec();
    let dos = m.dos.clone();
    let (mut cases, mut faults) = (0, 0);
    let mut kinds = std::collections::BTreeMap::new();
    for line in common::vectors("rare.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        m.mem[0x1_0000..0x40_0000].copy_from_slice(&base);
        let grown = m.dpmi_top as usize;
        m.mem[top as usize..grown].fill(0);
        m.mem[0x100_0000..top as usize].copy_from_slice(&arena);
        m.dpmi_top = top;
        m.dos = dos.clone();
        m.mem[MEM_TOP as usize - 0x10..MEM_TOP as usize].fill(0);
        let head: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = head[0].parse().unwrap();
        let world = m.r32(0x19_5AC4);
        let player = create_child(&mut m, world, 0, PSIZE).unwrap();
        let cre = create_child(&mut m, world, 0, CSIZE).unwrap();
        let pb = player + 0x47;
        put(&mut m, cre + 0x47, &common::fill(n * 2, (CSIZE - 0x47) as usize));
        put(&mut m, pb, &common::fill(n * 2 + 1, (PSIZE - 0x47) as usize));
        for f in p[1].split(' ').filter(|&f| f != "-") {
            if f == "i" {
                create_child(&mut m, world, 0, ISIZE).unwrap();
                continue;
            }
            let v: Vec<&str> = f.split(':').collect();
            let (a, w, x) = (hex(v[0]), v[1].parse::<u32>().unwrap(), hex(v[2]));
            match w {
                1 => m.w8(a, x as u8),
                2 => m.w16(a, x as u16),
                _ => m.w32(a, x),
            }
        }
        m.w32(SEED, hex(head[1]));
        let op: Vec<&str> = p[2].split(' ').collect();
        let x: Vec<u32> = op[1..].iter().map(|s| hex(s)).collect();
        let mut h = Rec::default();
        // results of void routines are whatever EAX held: only 82609's and
        // CE6D4's are answers
        let res = match op[0] {
            "armour" => daggerfall::armour::refresh(&mut m, cre).map(|_| None),
            "extra" => daggerfall::creature::treasure_extra(&mut m, &mut h, cre).map(|_| None),
            "climb" => Some(Some(daggerfall::walk::climbable(x[0]) as u32)),
            "sine" => m.guard(|m| daggerfall::xnvec::sine_times(m, x[0], x[1])).map(Some),
            "ahead" => m.guard(|m| daggerfall::missile::ahead(m, x[0], x[1], x[2], x[3])).map(|_| None),
            o => panic!("{o}"),
        };
        *kinds.entry(op[0].to_string()).or_insert(0) += 1;
        let r: Vec<&str> = p[3].splitn(2, ' ').collect();
        if r[0] == "fault" {
            assert_eq!(res, None, "case {n}: {}", p[2]);
            assert!(m.latched(), "case {n}: a None that isn't a fault");
            faults += 1;
        } else {
            let res = res.unwrap_or_else(|| panic!("case {n}: None for {}", p[2]));
            if let Some(v) = res {
                assert_eq!(format!("{v:x}"), r[0], "case {n}: {}", p[2]);
            }
        }
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, r.get(1).copied().unwrap_or("-"), "case {n}: {}", p[2]);
        let ds = [
            digest(&m, cre, CSIZE),
            digest(&m, pb, PSIZE - 0x47),
            digest(&m, PT, 0x40),
            digest(&m, MSG, 0x80),
            // the memory checker's call-site note (A1023's file and line)
            digest(&m, 0x18_8A40, 0x90),
            digest(&m, 0x100_0000, m.dpmi_top - 0x100_0000),
        ]
        .join(" ");
        let tail = [1, 2, 3].map(|i| format!("{:x}", m.r32(MEM_TOP - 4 * i))).join(" ");
        assert_eq!(format!("{ds} {tail} {:x}", m.r32(SEED)), p[4], "case {n}: {}", p[2]);
        cases += 1;
    }
    assert!(cases >= 2000 && faults > 10, "{cases} cases, {faults} faults, {kinds:?}");
}
