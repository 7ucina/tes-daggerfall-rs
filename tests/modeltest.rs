//! XnGine's model tests - 14A300 (a segment), 14AA92 (a sphere set) and
//! 14B1C7 (a creature's box) - against the original
//! (harness/gen_modeltest.py).
use daggerfall::machine::Machine;
use daggerfall::modeltest::*;
mod common;
use common::{fill, fnv, hex};

const SCRATCH: (u32, usize) = (0x3A_0000, 0x4000);
const WORK: (u32, usize) = (0x3B_0000, 0x3000);
const TOP: (u32, usize) = (0x1FF_0000, 0x10000);
const GLOBS: [(u32, usize); 10] = [
    (0x13_719F, 12),
    (0x14_A100, 0xF0),
    (0x14_A68F, 0x24),
    (0x14_AF0C, 0x24),
    (0x14_B453, 8),
    (0x14_BB3C, 0x24),
    (0x15_C500, 0x24),
    (0x15_CC2E, 8),
    (0x15_CED6, 8),
    (0x15_D1E9, 12),
];
const REC: u32 = 0x3B_2400;

fn regions() -> Vec<(u32, usize)> {
    let mut v = vec![SCRATCH, WORK, TOP];
    v.extend(GLOBS);
    v
}

/// The generator's 135DE4: logged, answering REC.
struct Hooks(Vec<String>);

impl ModelHooks for Hooks {
    fn picture(&mut self, m: &mut Machine, archive: u32, record: u32) -> u32 {
        common::log(m, &mut self.0, format!("135de4 {archive:x} {record:x} 0"));
        REC
    }
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut m = Machine::new(&img);
    let regions = regions();
    let mut counts = std::collections::BTreeMap::new();
    for line in common::vectors("modeltest.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        m.mem.copy_from_slice(&base.mem);
        m.dpmi_top = base.dpmi_top;
        m.dos = base.dos.clone();
        common::leak_case(&mut m);
        let head: Vec<&str> = p[0].split(' ').collect();
        let (case, op, seed) = (head[0], head[1], hex(head[2]) as u64);
        let args: Vec<u32> = head[3..].iter().map(|s| hex(s)).collect();
        for (k, &(a, n)) in regions.iter().enumerate() {
            let b = fill(seed * 16 + k as u64, n);
            m.mem[a as usize..a as usize + n].copy_from_slice(&b);
        }
        for w in p[1].split(' ') {
            let (a, b) = w.split_once(':').unwrap();
            let (a, b) = (hex(a) as usize, unhex(b));
            m.mem[a..a + b.len()].copy_from_slice(&b);
        }
        let mut h = Hooks(Vec::new());
        let r = common::run(&mut m, |m| match op {
            "seg" => segment(m, args[0], args[1], args[2], args[3]),
            "sph" => sphere(m, args[0], args[1], args[2]),
            _ => body(m, &mut h, args[0], args[1], args[2], args[3], args[4], args[5], args[6]),
        });
        let (out, res) = p[2].split_once(' ').unwrap();
        match out {
            "ok" => assert_eq!(r, Some(hex(res)), "case {case} ({op})"),
            "fault" => {
                assert_eq!(r, None, "case {case} ({op}): the original faults");
                assert!(m.latched(), "case {case} ({op}): not stopped at a fault");
            }
            _ => panic!("case {case}: {out}"),
        }
        assert_eq!(h.0.join(" ; "), if p[3] == "-" { String::new() } else { p[3].to_string() }, "case {case} calls");
        let digests: Vec<String> =
            regions.iter().map(|&(a, n)| format!("{:08x}", fnv(&m.mem[a as usize..a as usize + n]))).collect();
        assert_eq!(digests.join(" "), p[4], "case {case} ({op}) digests: scratch work top globals");
        let kind = if out == "fault" { "fault" } else if res == "ffffffff" { "miss" } else if res == "0" { "quick" } else { "hit" };
        *counts.entry(format!("{op} {kind}")).or_insert(0) += 1;
    }
    println!("{counts:?}");
}
