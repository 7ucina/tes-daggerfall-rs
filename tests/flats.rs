//! XnGine's flats queue 12A814 - the view set-up 155415, the lights into
//! view space 136BD8, the sort and the walk - against the original
//! (harness/gen_flats.py).
use daggerfall::flats::{self, FlatHooks};
use daggerfall::machine::Machine;
mod common;
use common::{fill, fnv, hex};

const QUEUE: (u32, usize) = (0x15_3C44, 0x400);
const SCRATCH: (u32, usize) = (0x3A_0000, 0x10000);
const TOP: (u32, usize) = (0x1FF_0000, 0x10000);
const DIGESTS: [(u32, usize); 8] = [
    (0x15_4C40, 0x80),
    (0x15_5100, 0x80),
    (0x15_5360, 0x10),
    (0x13_6540, 0x400),
    (0x13_7190, 0x20),
    QUEUE,
    SCRATCH,
    TOP,
];

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
}

/// gen_flats's 154E20 stub: the carry on the `stop`-th call.
struct Rec {
    calls: Vec<String>,
    stop: usize,
}

impl FlatHooks for Rec {
    fn flat(&mut self, m: &mut Machine, entry: u32, flat: u32) -> bool {
        common::log(m, &mut self.calls, format!("f {entry:x} {flat:x}"));
        self.calls.len() == self.stop
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let text = common::vectors("flats.txt");
    let mut m = Machine::new(&img);
    let mut seen = std::collections::HashMap::<String, u32>::new();
    for line in text.lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let (case, seed) = (head[0], hex(head[1]));
        m.mem.copy_from_slice(&base.mem);
        m.dpmi_top = base.dpmi_top;
        m.dos = base.dos.clone();
        put(&mut m, QUEUE.0, &fill((seed ^ 0x66) as u64, QUEUE.1));
        put(&mut m, SCRATCH.0, &fill((seed ^ 0x5A5A_5A5A) as u64, SCRATCH.1));
        put(&mut m, TOP.0, &fill((seed ^ 0x3C3C_3C3C) as u64, TOP.1));
        let mut stop = 0;
        for w in p[1].split(' ') {
            let (a, v) = w.split_once('=').unwrap();
            let (a, v) = (hex(a), hex(v));
            match a {
                1 => stop = v as usize,
                _ => m.w32(a, v),
            }
        }
        let mut h = Rec { calls: Vec::new(), stop };
        let res = common::run(&mut m, |m| flats::queue(m, &mut h)).map(|c| format!("ok:{}", c as u8));
        let ctx = format!("case {case}: {}", &line[..line.len().min(300)]);
        match p[2] {
            "hang" => {
                assert_eq!(res, None, "{ctx}");
                continue;
            }
            "fault" => {
                assert_eq!(res, None, "{ctx}");
                assert!(m.latched(), "{ctx}: not stopped at a fault");
            }
            out => assert_eq!(res.as_deref(), Some(out), "{ctx}"),
        }
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, p[3], "calls, {ctx}");
        let digs: Vec<String> =
            DIGESTS.iter().map(|(a, n)| format!("{:08x}", fnv(&m.mem[*a as usize..*a as usize + n]))).collect();
        assert_eq!(digs.join(" "), p[4], "state, {ctx}");
        *seen.entry(p[2].to_string()).or_default() += 1;
    }
    eprintln!("{seen:?}");
}
