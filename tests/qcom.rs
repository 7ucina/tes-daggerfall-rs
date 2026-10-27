//! The quest interpreter 29958 against the original (harness/gen_qcom.py).
use daggerfall::machine::Machine;
use daggerfall::object::{create_child, init};
use daggerfall::qcom::{QcomHooks, run};
use daggerfall::random::SEED;
mod common;
use common::hex;

const QB: u32 = 0x30_0000;
const BUFS: [(u32, usize); 9] = [
    (0x30_0000, 0x2000),
    (0x31_0000, 0x100),
    (0x33_0000, 0x400),
    (0x34_0000, 0x100),
    (0x35_0000, 0x100),
    (0x36_0000, 0x40),
    (0x36_1000, 0x40),
    (0x36_2000, 0x40),
    (0x36_3000, 0x40),
];
/// The image's objects (the C runtime and the game's data live there).
const IMAGE: (usize, usize) = (0x1_0000, 0x1B_4000 - 0x1_0000); // the stack above: boot residue
const ARENA: usize = 0x100_0000;

/// Replays the original's logged calls: each call must match the next
/// entry, and gets its recorded answer.
struct Replay {
    log: Vec<(u32, Vec<u32>, u32)>,
    at: usize,
}

impl QcomHooks for Replay {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if m.stopped() {
            return 0; // the original made no calls past its fault
        }
        let (want, wargs, ret) = self.log.get(self.at).unwrap_or_else(|| panic!("extra call {addr:x} {args:x?}"));
        assert_eq!((addr, args), (*want, wargs.as_slice()), "call {} differs", self.at);
        self.at += 1;
        if addr == 0x12_B136 {
            m.w8(0x12_AC00, 0); // the input event taken (gen_qcom's stub)
        }
        *ret
    }
    fn terrain(&mut self, _: &mut Machine, x: u32, z: u32) -> u32 {
        ((x >> 12) ^ (z >> 11)) % 9
    }
    // gen_qcom stubs the region and area loads: by address
    fn region_table(&mut self, m: &mut Machine, region: u32) -> Option<()> {
        self.call(m, 0x1_DD39, &[region]);
        Some(())
    }
    fn relocate(&mut self, m: &mut Machine, region: u32, outdoors: u32, loc: u32, door: u32) -> Option<()> {
        self.call(m, 0x8_76AD, &[region, outdoors, loc, door]);
        Some(())
    }
    fn load_dungeon(&mut self, m: &mut Machine, n: u32) -> Option<()> {
        self.call(m, 0x8_6794, &[n]);
        Some(())
    }
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    // the session every case starts from, as gen_qcom.py builds it: the
    // object system, then the player, a container, 8 quest objects, a
    // membership's place under the player and the inventory containers
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    init(&mut m).unwrap();
    let world = m.r32(0x19_5AC4);
    let player = create_child(&mut m, world, 0, 0x300).unwrap();
    create_child(&mut m, world, 0, 0x40).unwrap();
    for _ in 0..8 {
        create_child(&mut m, world, 0, 0x80).unwrap();
    }
    create_child(&mut m, player, 0, 0x0D).unwrap();
    // the four inventory containers 97101 sorts items into
    for k in 0..4 {
        let c = create_child(&mut m, world, 0, 0x10).unwrap();
        m.w32(0x19_59D8 + 4 * k, c);
    }
    // gen_qcom.py writes the terrain's answer as code over 20057
    let patch = unhex("525189d1c1e90bc1e80c31c831d2b909000000f7f189d0ff050000 7f00595ac3".replace(' ', "").as_str());
    m.mem[0x2_0057..0x2_0057 + patch.len()].copy_from_slice(&patch);
    let image = m.mem[IMAGE.0..IMAGE.0 + IMAGE.1].to_vec();
    // low memory too, as dos.Snapshot restores it (null-pointer writes)
    let low = m.mem[..0x1_0000].to_vec();
    let top = m.dpmi_top;
    let arena = m.mem[ARENA..top as usize].to_vec();
    let mut cases = 0;
    let mut faults = 0;
    for line in common::vectors("qcom.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        m.mem[..0x1_0000].copy_from_slice(&low);
        m.mem[IMAGE.0..IMAGE.0 + IMAGE.1].copy_from_slice(&image);
        m.mem[ARENA..top as usize].copy_from_slice(&arena);
        m.dpmi_top = top;
        for &(a, s) in &BUFS {
            m.mem[a as usize..a as usize + s].fill(0);
        }
        // gen_qcom's GAP: cleared per case
        m.mem[0x31_0100..0x33_0000].fill(0);
        for op in p[1].split(" ; ") {
            let w: Vec<&str> = op.split(' ').collect();
            let at = hex(w[1]) as usize;
            if w[0] == "f" {
                let n = hex(w[2]) as usize;
                m.mem[at..at + n].copy_from_slice(&common::fill(w[3].parse().unwrap(), n));
            } else {
                let b = unhex(w[2]);
                m.mem[at..at + b.len()].copy_from_slice(&b);
            }
        }
        m.w32(SEED, hex(head[1]));
        let log = if p[3] == "-" {
            Vec::new()
        } else {
            p[3].split(" ; ")
                .map(|e| {
                    let (call, ret) = e.rsplit_once('=').unwrap();
                    let (addr, args) = call.split_once(' ').unwrap();
                    let args = args.split(',').filter(|s| !s.is_empty()).map(hex).collect();
                    (hex(addr), args, hex(ret))
                })
                .collect()
        };
        let mut h = Replay { log, at: 0 };
        // one guard around the call: a nested fault is the original's stop
        let got = common::run(&mut m, |m| run(m, &mut h, QB));
        if p[2] == "hang" || (p[2] == "fault" && !m.latched()) {
            // a hang, or a modelled stop: the result only
            assert_eq!(got, None, "case {}", head[0]);
            assert_eq!(m.exit_code, None, "the port ended the game where the original faulted");
        } else {
            if p[2] == "fault" {
                // the calls and memory up to the fault
                assert_eq!(got, None, "case {}", head[0]);
                assert_eq!(m.exit_code, None, "the port ended the game where the original faulted");
                faults += 1;
            } else {
                assert_eq!(got, Some(()), "case {}", head[0]);
            }
            assert_eq!(h.at, h.log.len(), "calls missing, case {}", head[0]);
            let mut ds = vec![format!("{:08x}", common::fnv(&m.mem[IMAGE.0..IMAGE.0 + IMAGE.1]))];
            ds.extend(BUFS.iter().map(|&(a, s)| format!("{:08x}", common::fnv(&m.mem[a as usize..a as usize + s]))));
            ds.push(format!("{:08x}", common::fnv(&m.mem[ARENA..m.dpmi_top as usize])));
            let want: Vec<&str> = p[4].split(' ').collect();
            assert_eq!(ds.join(" "), want[..11].join(" "), "memory, case {}", head[0]);
            assert_eq!(m.r32(SEED), hex(want[11]), "seed, case {}", head[0]);
        }
        cases += 1;
    }
    assert_eq!(cases, 2100);   // 1500 random, 300 aimed (gen_qcom.aimed), 300 more (aimed2)
    eprintln!("fault lines compared: {faults}");
    assert!(faults > 0, "no fault line latched");
}
