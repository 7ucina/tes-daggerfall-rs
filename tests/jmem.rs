//! jmem.c's check 6A319 against the original (harness/gen_jmem.py): a
//! booted machine, the scratch area cleared and the planted trees, quests
//! and pool chain, then the check; the scratch area, DGROUP and the log of
//! the calls by address and the boxes compared.
use daggerfall::jmem::{self, JmemHooks};
use daggerfall::machine::Machine;
mod common;
use common::{fnv, hex};

const SCRATCH: usize = 0x80_0000;

struct Rec {
    log: Vec<String>,
    video: u32,
}

impl JmemHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        common::log(m, &mut self.log, format!("c {addr:x} {:x}", args[0]));
        if addr == 0xA_29BA { self.video } else { 0 }
    }
    fn fatal(&mut self, m: &mut Machine, msg: u32) -> bool {
        let log = &mut self.log;
        m.fatal_box(|m| common::log(m, log, format!("box {msg:x}")))
    }
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn digests(m: &Machine) -> String {
    let sc = &m.mem[SCRATCH..SCRATCH + 0x2_0000];
    let mut dg = m.mem[0x17_0000..0x1B_6000].to_vec();
    dg[0x1B_5000 - 0x17_0000..0x1B_6000 - 0x17_0000].fill(0);
    format!("{:08x} {:08x}", fnv(sc), fnv(&dg))
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let b = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap();
    let mut m = b.m;
    let mem = m.mem.clone();
    let (top, dos) = (m.dpmi_top, m.dos.clone());
    let mut n = 0;
    for (k, line) in common::vectors("jmem.txt").lines().enumerate() {
        let p: Vec<&str> = line.split(" | ").collect();
        m.mem.copy_from_slice(&mem);
        m.dpmi_top = top;
        m.dos = dos.clone();
        m.exit_code = None;
        m.mem[SCRATCH..SCRATCH + 0x2_0000].fill(0);
        for w in p[1].split(' ') {
            let (a, b) = w.split_once(':').unwrap();
            let a = hex(a) as usize;
            let b = unhex(b);
            m.mem[a..a + b.len()].copy_from_slice(&b);
        }
        let mut h = Rec { log: vec![], video: hex(p[2]) };
        let ctx = format!("case {k}: {}", &line[..line.len().min(120)]);
        let r = common::run(&mut m, |m| jmem::check(m, &mut h, hex(p[0])));
        let out = match (r, m.exit_code) {
            (_, Some(c)) => format!("exit {c}"),
            (Some(()), None) => "ok".into(),
            (None, None) if m.bounded() => "bound".into(),
            (None, None) => "fault".into(),
        };
        assert_eq!(out, p[3], "{ctx}: {:?}", h.log);
        let logged = format!("{} {:08x}", h.log.len(), fnv(h.log.join("\n").as_bytes()));
        assert_eq!(logged, p[4], "log, {ctx}: {:?}", h.log);
        assert_eq!(digests(&m), p[5], "memory, {ctx}");
        n += 1;
    }
    assert!(n > 0);
}
