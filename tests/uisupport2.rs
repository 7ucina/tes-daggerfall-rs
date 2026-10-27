//! More small interface routines against the original
//! (harness/gen_uisupport2.py): the list popup 7D3CA / 7D5D9, a building's
//! byte 7E350, the nearest marker 7E441, the hot boxes' texts 7EC8F, the
//! icons' clicks 5D2DE, the view's scale 80727, a table's entry 45E45, the
//! nearest kind 20h object 46114, the place dispatch 77960, a container
//! opened 7567B, the item count 757C9, the click passed on 76503, and the
//! letters of credit 7F394 / 7F41F / 7F4DB / 7F558; the calls by address
//! (with their stack arguments), the answer, DGROUP and the areas they
//! touch compared, faults included.
use daggerfall::machine::Machine;
use daggerfall::uisupport::{self, SupportHooks};
use daggerfall::money;
mod common;
use common::{fill, fnv, hex};

const OBJ: u32 = 0x32_0000;
const REC: u32 = 0x32_8000;
const LISTS: u32 = 0x32_C000;
const TOP: u32 = 0x1FF_F000;

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
}

/// Logs each call as the generator's stubs do; the answering ones take
/// the case's answers in turn.
struct Rec {
    calls: Vec<String>,
    answers: Vec<u32>,
    stale: u32,
}

const ANSWERING: [u32; 6] = [0x6_CB53, 0x7_D53F, 0x7_6FF2, 0x7_716B, 0x7_7412, 0x7_77B8];

impl SupportHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let mut s = format!("{addr:x}");
        for a in args {
            s += &format!(" {a:x}");
        }
        common::log(m, &mut self.calls, s);
        if ANSWERING.contains(&addr) && !self.answers.is_empty() {
            self.answers.remove(0)
        } else {
            0
        }
    }
    fn stale(&mut self, _m: &mut Machine) -> u32 {
        self.stale
    }
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    // what the routines write outside the filled areas, put back each case
    let keep: Vec<(usize, Vec<u8>)> = [(0x17_0000usize, 0x4_0000usize), (0x12_AC00, 0x10), (0xC_5400, 4)]
        .iter()
        .map(|&(a, k)| (a, m.mem[a..a + k].to_vec()))
        .collect();
    let mut cases = 0;
    for line in common::vectors("uisupport2.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let seed = hex(head[2]) as u64;
        for (a, b) in &keep {
            m.mem[*a..*a + b.len()].copy_from_slice(b);
        }
        for (a, k, s) in [(OBJ, 0x2000, 1), (REC, 0x1000, 2), (LISTS, 0x1000, 3), (TOP, 0x1000, 4)] {
            put(&mut m, a, &fill(seed ^ s, k));
        }
        for wr in p[2].split(' ').filter(|s| !s.is_empty()) {
            let f: Vec<&str> = wr.split(':').collect();
            let (wa, size, v) = (hex(f[0]), f[1].parse::<u32>().unwrap(), hex(f[2]));
            for k in 0..size {
                m.w8(wa + k, (v >> (8 * k)) as u8);
            }
        }
        let args: Vec<u32> = if p[1] == "-" { Vec::new() } else { p[1].split(' ').map(hex).collect() };
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        let answers: Vec<u32> = if p[3] == "-" { Vec::new() } else { p[3].split(' ').map(hex).collect() };
        let mut h = Rec { calls: Vec::new(), answers, stale: hex(p[4]) };
        let got = common::run(&mut m, |m| {
            let v = match head[0] {
                "popup" => {
                    uisupport::popup(m, &mut h, a(0));
                    None
                }
                "run" => Some(uisupport::popup_run(m, &mut h)),
                "bbyte" => Some(uisupport::building_byte(m, a(0))),
                "marker" => Some(uisupport::nearest_marker(m, a(0))),
                "hot" => {
                    uisupport::hot_texts(m, &mut h, a(0), a(1), a(2), a(3), a(4));
                    None
                }
                "icons" => {
                    uisupport::icon_click(m, &mut h, a(0));
                    None
                }
                "scale" => {
                    uisupport::scale_view(m);
                    None
                }
                "find" => Some(uisupport::find_entry(m, a(0))),
                "near20" => {
                    uisupport::nearer_20(m, a(0));
                    None
                }
                "place" => Some(uisupport::place(m, &mut h, a(0), a(1), a(2))),
                "open" => {
                    uisupport::open_container(m, &mut h, a(0), a(1));
                    None
                }
                "count" => {
                    uisupport::count_items(m, a(0));
                    None
                }
                "pass" => {
                    uisupport::click_low_modes(m, &mut h, a(0), a(1));
                    None
                }
                "covers" => Some(money::covers(m, a(0))),
                "pay" => Some(money::pay(m, a(0))),
                "letter" => Some(money::letter_for(m, a(0))),
                "wealth" => Some(money::wealth(m)),
                op => panic!("op {op}"),
            };
            Some(v)
        });
        let res = match got {
            None => "fault".to_string(),
            Some(None) => "ok".to_string(),
            Some(Some(v)) => format!("ok {v:x}"),
        };
        assert_eq!(res, p[5], "result: {}", p[0]);
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, p[6], "calls: {}", p[0]);
        let dig = [
            fnv(&m.mem[0x17_0000..0x1B_0000]),
            fnv(&m.mem[OBJ as usize..OBJ as usize + 0x2000]),
            fnv(&m.mem[REC as usize..REC as usize + 0x1000]),
            fnv(&m.mem[LISTS as usize..LISTS as usize + 0x1000]),
            fnv(&m.mem[0x12_AC00..0x12_AC10]),
            fnv(&m.mem[0xC_5400..0xC_5404]),
        ];
        let want: Vec<&str> = p[7].split(' ').collect();
        for (i, (g, w)) in dig.iter().zip(want.iter()).enumerate() {
            assert_eq!(&format!("{g:08x}"), w, "digest {i}: {}", p[0]);
        }
        cases += 1;
    }
    assert_eq!(cases, 1800);
}
