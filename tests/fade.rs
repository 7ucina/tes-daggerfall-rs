//! XnGine's palette fade 12D8BD (enginedraw::fade) and the dying's end
//! 2FA97 (damage::death_ending) against the original
//! (harness/gen_fade.py).
use daggerfall::damage::ScreenHooks;
use daggerfall::machine::{Machine, MEM_TOP};
mod common;
use common::hex;

const LOW: u32 = MEM_TOP - 0x2_0000;
const DG: std::ops::Range<usize> = 0x17_0000..0x1B_6000;
const MOVIE: u32 = 0x3_1234;

/// gen_fade's stubs: logged, 6D13E answering MOVIE, 12B136 letting the
/// mouse go after `held` reads.
struct Log {
    calls: Vec<String>,
    held: u32,
    reads: u32,
}

impl ScreenHooks for Log {
    fn screen(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let k = match addr {
            0x12_D8BD => 2,
            0x6_D13E => 1,
            0xC_1500 => 4,
            0xA_0040 => 6,
            _ => 0,
        };
        let mut s = format!("{addr:x}");
        for a in &args[..k] {
            s += &format!(" {a:x}");
        }
        common::log(m, &mut self.calls, s);
        match addr {
            0x6_D13E => MOVIE,
            0xA_0040 => args[0],
            0x12_B136 => {
                self.reads += 1;
                if self.reads >= self.held {
                    m.w8(0x12_AC00, 0);
                    self.reads = 0;
                }
                0
            }
            _ => 0,
        }
    }
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let data = common::fill(0, (MEM_TOP - LOW) as usize);
    let mut seen = std::collections::BTreeMap::new();
    for line in common::vectors("fade.txt").lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        common::fresh_case(&mut m);
        m.mem[LOW as usize..MEM_TOP as usize].copy_from_slice(&data);
        m.mem[0x12_BB78..0x12_BB78 + 0x1800].fill(0);
        if let Some(a) = f[0].strip_prefix("fade ") {
            let v: Vec<u32> = a.split(' ').map(hex).collect();
            m.w32(0x12_B500, v[0]);
            let mut dac = Vec::new();
            let r = common::run(&mut m, |m| {
                daggerfall::enginedraw::fade(m, &mut dac, v[1], v[2]);
                Some(())
            });
            let res = if r.is_some() { "ok" } else { "fault" };
            let got = format!(
                "{res} | sent {:x} | {:08x}",
                m.r32(0x12_B500),
                common::fnv(&m.mem[0x12_BB78..0x12_BB78 + 0x1800])
            );
            assert_eq!(got, f[1..].join(" | "), "{line}");
            *seen.entry(format!("fade {res}")).or_insert(0) += 1;
            continue;
        }
        let v: Vec<u32> = f[0].trim_start_matches("end ").split(' ').map(hex).collect();
        m.w8(0x12_AC00, (v[1] != 0) as u8);
        m.w32(0x14_3550, v[0]);
        let mut h = Log { calls: Vec::new(), held: v[1], reads: 0 };
        let r = common::run(&mut m, |m| {
            daggerfall::damage::death_ending(m, &mut h);
            Some(())
        });
        let res = if r.is_some() { "ok" } else { "fault" };
        let got = format!(
            "calls {} | {res} | dg {:08x} | {:08x}",
            h.calls.join(", "),
            common::fnv(&m.mem[DG]),
            common::fnv(&m.mem[LOW as usize..MEM_TOP as usize])
        );
        assert_eq!(got, f[1..].join(" | "), "{line}");
        *seen.entry(format!("end {res}")).or_insert(0) += 1;
    }
    eprintln!("{seen:?}");
    assert_eq!(seen.len(), 4, "{seen:?}");
}
