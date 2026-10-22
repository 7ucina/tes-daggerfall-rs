//! talk.c against the original (harness/gen_talk.py).
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
use daggerfall::talk::*;
mod common;
use common::hex;

const BUFS: [(u32, usize); 13] = [
    (0x30_0000, 0x400),
    (0x30_1000, 0x400),
    (0x30_2000, 0x400),
    (0x30_3000, 0x60),
    (0x30_4000, 0x2000),
    (0x30_6000, 0x100),
    (0x30_7000, 0x10),
    (0x30_8000, 0x100),
    (0x30_9000, 0x60),
    (0x30_A000, 0x60),
    (0x30_B000, 0x40),
    (0x30_C000, 0x100),
    (0x30_D000, 0x400),
];
const OBJ: u32 = 0x30_1000;

/// Replays the original's call log: each call must be the next one logged,
/// and gets the answer the log recorded.
struct Replay {
    want: Vec<Vec<u32>>,
    tags: Vec<String>,
    at: usize,
    case: String,
}

impl Replay {
    fn call(&mut self, tag: &str, args: &[u32], returns: bool) -> u32 {
        let i = self.at;
        assert!(i < self.want.len(), "extra call {tag} {args:x?} in {}", self.case);
        assert_eq!(self.tags[i], tag, "call {i} in {}", self.case);
        let w = &self.want[i];
        assert_eq!(&w[..args.len()], args, "call {i} {tag} in {}", self.case);
        self.at += 1;
        if returns { w[args.len()] } else { 0 }
    }
}

impl TalkHooks for Replay {
    fn message(&mut self, _: &mut Machine, id: u32) {
        self.call("M", &[id], false);
    }
    fn notice(&mut self, _: &mut Machine, text: u32) {
        self.call("N", &[text], false);
    }
    fn person_block(&mut self, _: &mut Machine, obj: u32) -> u32 {
        self.call("P", &[obj], true)
    }
    fn load_face(&mut self, _: &mut Machine, face: u32) {
        self.call("F", &[face], false);
    }
    fn converse(&mut self, _: &mut Machine, obj: u32) {
        self.call("C", &[obj], false);
    }
    fn question(&mut self, _: &mut Machine, id: u32) {
        self.call("Q", &[id], false);
    }
    fn pass_time(&mut self, _: &mut Machine, minutes: u32) {
        self.call("T", &[minutes], false);
    }
    fn word(&mut self, _: &mut Machine, tongue: u32) -> u32 {
        self.call("W", &[tongue], true)
    }
    fn place_known(&mut self, _: &mut Machine, place: u32) -> u32 {
        self.call("K", &[place], true)
    }
    fn reveal(&mut self, _: &mut Machine, obj: u32, record: u32) {
        self.call("R", &[obj, record], false);
    }
    fn distance(&mut self, _: &mut Machine, x1: u32, z1: u32, x2: u32, z2: u32) -> u32 {
        self.call("D", &[x1, z1, x2, z2], true)
    }
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut cases = 0;
    for line in common::vectors("talk.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        // restore the booted machine (as harness dos.Snapshot)
        for (a, n) in [(0x1_0000usize, 0x1B_6000 - 0x1_0000), (0x3E_0000, 0x2_0000)] {
            m.mem[a..a + n].copy_from_slice(&base.mem[a..a + n]);
        }
        let top = m.dpmi_top.max(base.dpmi_top) as usize;
        m.mem[0x100_0000..top].copy_from_slice(&base.mem[0x100_0000..top]);
        m.dpmi_top = base.dpmi_top;
        for f in p[1].split(',') {
            let v: Vec<&str> = f.split(':').collect();
            let (a, n, s) = (hex(v[0]) as usize, hex(v[1]) as usize, v[2].parse::<u64>().unwrap());
            m.mem[a..a + n].copy_from_slice(&common::fill(s, n));
        }
        for w in p[2].split(',') {
            let (a, b) = w.split_once(':').unwrap();
            let b = unhex(b);
            let a = hex(a) as usize;
            m.mem[a..a + b.len()].copy_from_slice(&b);
        }
        let (res, log) = p[4].split_once(' ').unwrap();
        let mut h = Replay { want: vec![], tags: vec![], at: 0, case: format!("{} {}", head[0], head[1]) };
        if log != "-" {
            for c in log.split(" ; ") {
                let mut it = c.split(' ');
                h.tags.push(it.next().unwrap().to_string());
                h.want.push(it.map(hex).collect());
            }
        }
        let got = match head[0] {
            "start" => {
                start(&mut m, &mut h, OBJ);
                "-".to_string()
            }
            "fee" => p[3]
                .split(' ')
                .map(|a| {
                    m.w8(ANSWER, hex(a) as u8);
                    format!("{:x}", fee_step(&mut m, &mut h))
                })
                .collect::<Vec<_>>()
                .join(","),
            "garble" => format!("{:x}", garble(&mut m, &mut h, 0x31337)),
            "answer" => format!("{:x}", answer(&mut m, &mut h, hex(p[3]))),
            "dist" => format!("{:x}", distance_to(&mut m, &mut h, 0x30_B020)),
            "event" | "endevent" => {
                let a: Vec<u32> = p[3].split(' ').map(hex).collect();
                if head[0] == "event" {
                    match start_event(&mut m, a[0], a[1]) {
                        Some(()) => "ok".to_string(),
                        None => "fault".to_string(),
                    }
                } else {
                    end_event(&mut m, a[0], a[1]);
                    "ok".to_string()
                }
            }
            "rumour" | "rumclear" => {
                let a: Vec<&str> = p[3].split(' ').collect();
                let block = match a[0] {
                    "alloc" => daggerfall::heap::alloc(&mut m, hex(a[1]), 0x17_02CC, 0x10),
                    "freed" => 0x9797_9797,
                    _ => 0,
                };
                m.w32(RUMOUR_BLOCK, block);
                if head[0] == "rumour" {
                    set_rumour(&mut m, 0x31337);
                } else {
                    clear_rumour(&mut m);
                }
                "ok".to_string()
            }
            o => panic!("{o}"),
        };
        if res == "fault" {
            assert_eq!(got, "fault", "{}", h.case);
            cases += 1;
            continue;
        }
        assert_eq!(got, res, "result: {}", h.case);
        assert_eq!(h.at, h.want.len(), "calls missing in {}", h.case);
        let mut ds = vec![
            // DGROUP below the start-up stack (boot's residue there is not modelled)
            format!("{:08x}", common::fnv(&m.mem[0x17_0000..0x1B_4000])),
            format!("{:08x}", common::fnv(&m.mem[0x100_0000..m.dpmi_top as usize])),
        ];
        for (a, n) in BUFS {
            ds.push(format!("{:08x}", common::fnv(&m.mem[a as usize..a as usize + n])));
        }
        ds.push(format!("{:x}", m.r32(SEED)));
        assert_eq!(ds.join(" "), p[5], "digests: {}", h.case);
        cases += 1;
    }
    assert!(cases > 0);
}
