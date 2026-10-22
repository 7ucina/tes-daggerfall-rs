//! loadsave.c's writers against the original (harness/gen_save.py).
use daggerfall::dos::{Dos, root_for};
use daggerfall::machine::Machine;
use daggerfall::save::*;
mod common;
use common::{fill, fnv, hex};

const FAC: u32 = 0x31_0000;
const FSIZE: u32 = 0x60;
const THUMB: u32 = 0x30_0000;
const NAME: u32 = 0x30_8000;

struct Rec(Vec<String>);

impl SaveHooks for Rec {
    fn error(&mut self, _: &mut Machine, text: u32) {
        self.0.push(format!("E {text:x}"));
    }
    fn linked(&mut self, _: &mut Machine, _: u32) -> u32 {
        unreachable!("the vars, name and image writers walk no objects")
    }
    fn before_trees(&mut self, _: &mut Machine, _: u32) {}
    fn after_trees(&mut self, _: &mut Machine, _: u32) {}
    fn save_links(&mut self, _: &mut Machine, _: u32) {}
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

/// gen_save.place: the faction tree at FAC from its description.
fn place(m: &mut Machine, seed: u64, desc: &str) -> u32 {
    let facs: Vec<(i32, u32, Vec<i32>)> = if desc == "-" {
        vec![]
    } else {
        desc.split(' ')
            .map(|f| {
                let v: Vec<&str> = f.split(',').collect();
                (v[0].parse().unwrap(), hex(v[1]), v[2..].iter().map(|x| x.parse().unwrap()).collect())
            })
            .collect()
    };
    let addr = |i: i32| if i < 0 { 0 } else { FAC + FSIZE * i as u32 };
    let n = facs.len() as i32;
    let kids: Vec<Vec<i32>> = (0..n).map(|i| (0..n).filter(|&j| facs[j as usize].0 == i).collect()).collect();
    let tops: Vec<i32> = (0..n).filter(|&j| facs[j as usize].0 == -1).collect();
    for (i, (parent, fid, links)) in facs.iter().enumerate() {
        let a = addr(i as i32);
        put(m, a, &fill(seed * 100 + 80 + (i % 18) as u64, 0x5C));
        m.w16(a + 0x21, *fid as u16);
        for s in 0..3 {
            m.w32(a + 0x38 + 4 * s, addr(links[s as usize]));
            m.w32(a + 0x44 + 4 * s, addr(links[3 + s as usize]));
        }
        let sibs = if *parent >= 0 { &kids[*parent as usize] } else { &tops };
        let k = sibs.iter().position(|&x| x == i as i32).unwrap();
        m.w32(a + 0x50, sibs.get(k + 1).map_or(0, |&x| addr(x)));
        m.w32(a + 0x54, kids[i].first().map_or(0, |&x| addr(x)));
        m.w32(a + 0x58, addr(*parent));
    }
    m.w32(0x19_672C, tops.first().map_or(0, |&x| addr(x)));
    n as u32
}

fn unescape(s: &str) -> String {
    s.replace("\\\\", "\\")
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let dgroup = m.mem[0x17_0000..0x1B_4000].to_vec();
    let root = img.path.as_deref().and_then(root_for);
    let mut cases = 0;
    for line in include_str!("vectors/save.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = p[0].split(' ').collect();
        m.mem[0x17_0000..0x1B_4000].copy_from_slice(&dgroup);
        m.dos = Dos::new(root.clone());
        let seed = hex(a[2]) as u64;
        let dir = unescape(a[3]);
        put(&mut m, SAVE_DIR, &[dir.as_bytes(), &[0]].concat());
        for (i, (at, n)) in VARS.iter().enumerate() {
            put(&mut m, *at, &fill(seed * 100 + i as u64, *n as usize));
        }
        let nf = place(&mut m, seed, p[1]);
        m.w32(0x19_6710, hex(a[4]));
        m.w32(0x14_7954, THUMB);
        put(&mut m, THUMB + 0x5DC0, &fill(seed * 100 + 98, 0xFA0));
        put(&mut m, NAME, &fill(seed * 100 + 99, 0x20));
        let mut h = Rec(Vec::new());
        let ret = match a[0] {
            "vars" => save_vars(&mut m).map(|()| 0),
            "name" => save_name(&mut m, NAME),
            _ => save_image(&mut m, &mut h).map(|()| 0),
        }
        .unwrap();
        let errors = if h.0.is_empty() { "-".to_string() } else { h.0.join(" ") };
        assert_eq!(format!("{ret:x} {errors}"), p[2], "{line:.100}");
        let files: Vec<String> =
            m.dos.written_files().iter().map(|(k, d)| format!("{k}:{:x}:{:08x}", d.len(), fnv(d))).collect();
        let files = if files.is_empty() { "-".to_string() } else { files.join(" ") };
        assert_eq!(files, p[3], "files: {line:.100}");
        let facs = &m.mem[FAC as usize..(FAC + FSIZE * nf.max(1)) as usize];
        let dg = &m.mem[0x17_0000..0x1B_4000];
        assert_eq!(format!("{:08x} {:08x}", fnv(facs), fnv(dg)), p[4], "memory: {line:.100}");
        cases += 1;
    }
    assert_eq!(cases, 600);
}
