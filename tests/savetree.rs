//! SAVETREE.DAT against the original (harness/gen_savetree.py).
use daggerfall::dos::{Dos, root_for};
use daggerfall::machine::Machine;
use daggerfall::object::{create_child, init};
use daggerfall::save::*;
mod common;
use common::{fill, fnv, hex};

const COPYBUF: u32 = 0x32_0000;
const HEADBUF: u32 = 0x32_8000;
const RECBUF: u32 = 0x32_9000;
const ARRAY: u32 = 0x32_A000;

struct Rec {
    calls: Vec<String>,
    answers: Vec<u32>,
}

impl SaveHooks for Rec {
    fn error(&mut self, _: &mut Machine, text: u32) {
        self.calls.push(format!("E {text:x}"));
    }
    fn linked(&mut self, _: &mut Machine, o: u32) -> u32 {
        let v = if self.answers.is_empty() { 0 } else { self.answers.remove(0) };
        self.calls.push(format!("L {o:x} {v:x}"));
        v
    }
    fn before_trees(&mut self, _: &mut Machine, x: u32) {
        self.calls.push(format!("B {x:x}"));
    }
    fn after_trees(&mut self, _: &mut Machine, x: u32) {
        self.calls.push(format!("A {x:x}"));
    }
    fn save_links(&mut self, _: &mut Machine, fd: u32) {
        self.calls.push(format!("K {fd:x}"));
    }
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn idx(s: &str) -> i32 {
    s.parse().unwrap_or_else(|_| hex(s) as i32)
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    init(&mut m).unwrap();
    let top = m.dpmi_top;
    let snap = (m.mem[0x17_0000..0x1B_6000].to_vec(), m.mem[0x100_0000..top as usize].to_vec());
    let root = img.path.as_deref().and_then(root_for);
    let mut cases = 0;
    for line in include_str!("vectors/savetree.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        m.mem[0x17_0000..0x1B_6000].copy_from_slice(&snap.0);
        m.mem[0x100_0000..top as usize].copy_from_slice(&snap.1);
        m.dpmi_top = top;
        m.dos = Dos::new(root.clone());
        let seed = hex(p[0].split(' ').nth(1).unwrap()) as u64;
        put(&mut m, SAVE_DIR, b"save2\\\0");
        let roots = [m.r32(0x19_5AC4), m.r32(0x19_59A8)];
        let desc: Vec<Vec<&str>> =
            if p[1] == "-" { vec![] } else { p[1].split(" ; ").map(|d| d.split(' ').collect()).collect() };
        let mut objs: Vec<u32> = Vec::new();
        for (i, d) in desc.iter().enumerate() {
            let (rt, parent, size) = (idx(d[0]) as usize, idx(d[1]), hex(d[2]));
            let under = if parent < 0 { roots[rt] } else { objs[parent as usize] };
            let o = create_child(&mut m, under, 0, size).unwrap();
            objs.push(o);
            put(&mut m, o + 0x47, &fill(seed * 1000 + i as u64, size as usize));
        }
        let ptr = |objs: &Vec<u32>, j: i32| if j < 0 { 0 } else { objs[j as usize] };
        for (i, d) in desc.iter().enumerate() {
            let o = objs[i];
            let kind = hex(d[3]) as u8;
            m.w8(o, kind);
            m.w8(o + 0x26, hex(d[4]) as u8);
            m.w16(o + 0x15, hex(d[5]) as u16);
            m.w16(o + 0x19, hex(d[6]) as u16);
            m.w16(o + 0x1B, hex(d[7]) as u16);
            m.w32(o + 0x33, ptr(&objs, idx(d[8])));
            if kind == 9 {
                m.w32(o + 0x2F, ptr(&objs, idx(d[9])));
            }
            if d[10] != "-" {
                for (s, j) in d[10].split(',').enumerate() {
                    m.w32(o + 0x47 + 0x16F + 4 * s as u32, ptr(&objs, idx(j)));
                }
            }
            if matches!(kind, 3 | 0x12 | 0x2C) {
                m.w32(o + 0xB7, ptr(&objs, idx(d[11])));
            }
        }
        let g: Vec<u32> = p[2].split(' ').map(hex).collect();
        m.w32(0x18_7B38, g[0]);
        put(&mut m, HEADBUF, &fill(seed * 1000 + 900, 0x20));
        m.w32(0x19_5AA4, HEADBUF);
        m.w16(roots[0] + 0x1B, g[1] as u16);
        m.w8(0x17_89FA, g[2] as u8);
        put(&mut m, RECBUF, &[0; 0x40]);
        m.w16(RECBUF + 0x29, g[3] as u16);
        m.w32(RECBUF + 0x2B, ARRAY);
        put(&mut m, ARRAY, &fill(seed * 1000 + 901, 0x1A * g[3] as usize));
        m.w32(0x19_5BDC, RECBUF);
        m.w32(0x19_5A00, g[4]);
        m.w32(0x19_5C44, COPYBUF);
        put(&mut m, COPYBUF, &[0; 0x400]);
        let mut h = Rec { calls: Vec::new(), answers: p[3].bytes().map(|b| (b - b'0') as u32).collect() };
        let res = if save_trees(&mut m, &mut h).is_some() { "ok" } else { "fault" };
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(format!("{res} {calls}"), p[4], "case {}", p[0]);
        let files: Vec<String> =
            m.dos.written_files().iter().map(|(k, d)| format!("{k}:{:x}:{:08x}", d.len(), fnv(d))).collect();
        assert_eq!(files.join(" "), p[5], "files, case {}", p[0]);
        let ds = format!(
            "{:08x} {:08x} {:08x}",
            fnv(&m.mem[COPYBUF as usize..COPYBUF as usize + 0x400]),
            fnv(&m.mem[0x17_0000..0x1B_4000]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize])
        );
        assert_eq!(ds, p[6], "memory, case {}", p[0]);
        cases += 1;
    }
    assert_eq!(cases, 300);
}
