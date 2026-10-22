//! SAVEVARS.DAT round trip against the original (harness/gen_loadvars.py):
//! written by the port's save_vars, loaded back by its load_vars.
use daggerfall::dos::{Dos, root_for};
use daggerfall::machine::Machine;
use daggerfall::save::*;
mod common;
use common::{fill, fnv, hex};

struct Rec(Vec<String>);

impl LoadHooks for Rec {
    fn load_factions(&mut self, _: &mut Machine, fd: u32) {
        self.0.push(format!("F {fd:x}"));
    }
}

fn fill_vars(m: &mut Machine, seed: u64) {
    for (i, (at, n)) in VARS.iter().enumerate() {
        let b = fill(seed * 100 + i as u64, *n as usize);
        m.mem[*at as usize..*at as usize + b.len()].copy_from_slice(&b);
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let dgroup = m.mem[0x17_0000..0x1B_4000].to_vec();
    let root = img.path.as_deref().and_then(root_for);
    let mut cases = 0;
    for line in include_str!("vectors/loadvars.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let a: Vec<u32> = p[0].split(' ').map(hex).collect();
        m.mem[0x17_0000..0x1B_4000].copy_from_slice(&dgroup);
        m.dos = Dos::new(root.clone());
        let dir = format!("save{}\\\0", a[3]);
        m.mem[SAVE_DIR as usize..SAVE_DIR as usize + dir.len()].copy_from_slice(dir.as_bytes());
        fill_vars(&mut m, a[1] as u64);
        m.w32(0x19_6710, 0);
        m.w32(0x19_672C, 0);
        save_vars(&mut m).unwrap();
        if a[5] != 0 {
            m.dos = Dos::new(root.clone());
        }
        fill_vars(&mut m, a[2] as u64);
        m.w32(VERSION, a[4]);
        let mut h = Rec(Vec::new());
        load_vars(&mut m, &mut h, a[3]).unwrap();
        let calls = if h.0.is_empty() { "-".to_string() } else { h.0.join(" ; ") };
        assert_eq!(calls, p[1], "{line}");
        let got = format!("{:x} {:08x}", m.r32(0x1A_D404), fnv(&m.mem[0x17_0000..0x1B_4000]));
        assert_eq!(got, p[2], "{line}");
        cases += 1;
    }
    assert_eq!(cases, 300);
}
