//! objlib.c's model cache against the original (harness/gen_model.py).
use daggerfall::archive::{self, ArchiveHooks};
use daggerfall::disk;
use daggerfall::machine::Machine;
use daggerfall::model;
use daggerfall::object;
use daggerfall::xnmodel::PrepHooks;
mod common;
use common::{fnv, hex};

const NAME: u32 = 0x3F_0000;
const FILES_AREA: u32 = 0x36_0000;
const DIRS_AREA: u32 = 0x36_8000;
const MSG: u32 = 0x37_2000;
const LIST: u32 = 0x37_4000;
const NODE_BYTES: u32 = 0x14 * 0x201;
const GLOBALS: [(u32, u32); 9] = [
    (0x1A_942C, 4),
    (0x1A_9430, 4),
    (0x1A_944C, 8),
    (0x1A_949D, 1),
    (0x19_59AC, 4),
    (0x18_89F0, 4),
    (0x19_0CE4, 2),
    (0x19_0DE4, 4),
    (0x18_7CAD, 4),
];

#[derive(Default)]
struct Rec {
    calls: Vec<String>,
}

impl ArchiveHooks for Rec {
    fn error(&mut self, _: &mut Machine, msg: u32) {
        self.calls.push(format!("E {msg:x}"));
    }
}

impl PrepHooks for Rec {
    fn shutdown(&mut self, _: &mut Machine, addr: u32) {
        self.calls.push(format!("C {addr:x}"));
    }
    fn dos_print(&mut self, _: &mut Machine, msg: u32) {
        self.calls.push(format!("M {msg:x}"));
    }
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn dig(m: &Machine, a: u32, n: u32) -> u32 {
    fnv(&m.mem[a as usize..(a + n) as usize])
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    object::init(&mut m).unwrap();
    put(&mut m, disk::HD_PATH, b"c:\\dagger\\arena2\\\0");
    put(&mut m, disk::CD_PATH, b"d:\\dagger\\arena2\\\0");
    m.w32(disk::DIRS_END, DIRS_AREA);
    m.w32(disk::DIRS, DIRS_AREA);
    m.w32(disk::FILES_END, FILES_AREA);
    m.w32(disk::FILES, FILES_AREA);
    m.w32(disk::FILE_COUNT, 0);
    put(&mut m, NAME, b"ARCH3D.BSA\0");
    disk::add_file(&mut m, NAME);
    put(&mut m, NAME, b"dummy\0");
    disk::add_dir(&mut m, NAME);
    put(&mut m, NAME, b"ARCH3D.BSA\0");
    let bsa = archive::open(&mut m, NAME, 0, false).unwrap();
    m.w32(model::ARCHIVE, bsa);
    m.w32(0x19_5C44, MSG);
    let top = m.dpmi_top;
    let base = m.mem[0..0x40_0000].to_vec();
    let arena = m.mem[0x100_0000..top as usize].to_vec();
    let dos = m.dos.clone();
    let mut kinds = std::collections::BTreeMap::new();
    for line in common::vectors("model.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        m.mem[0..0x40_0000].copy_from_slice(&base);
        let grown = m.dpmi_top as usize;
        m.mem[top as usize..grown].fill(0);
        m.mem[0x100_0000..top as usize].copy_from_slice(&arena);
        m.dpmi_top = top;
        m.dos = dos.clone();
        m.exit_code = None;
        let mut h = Rec::default();
        let setup: Vec<&str> = p[1].split(' ').collect();
        let size = hex(setup[0]);
        for s in &setup[1..] {
            let f: Vec<&str> = s.split(':').collect();
            let (a, w, v) = (hex(f[0]), f[1].parse::<u32>().unwrap(), hex(f[2]));
            match w {
                1 => m.w8(a, v as u8),
                2 => m.w16(a, v as u16),
                _ => m.w32(a, v),
            }
        }
        let world = m.r32(0x19_5AC4);
        let mut res = Vec::new();
        let mut objs = Vec::new();
        let mut end = None;
        if common::run(&mut m, |m| model::init(m, size)).is_none() {
            end = Some(if m.exit_code.is_some() { "exit" } else { "fault" });
        }
        for op in p[2].split(';') {
            if end.is_some() {
                break;
            }
            let w: Vec<&str> = op.split(' ').collect();
            let a: Vec<u32> = w[1..].iter().filter(|t| !t.starts_with('n')).map(|t| hex(t)).collect();
            *kinds.entry(w[0].to_string()).or_insert(0) += 1;
            let got = match w[0] {
                "l" => common::run(&mut m, |m| model::lookup(m, &mut h, a[0])).map(|v| format!("{v:x}")),
                "p" => common::run(&mut m, |m| model::lookup_parts(m, &mut h, a[0], a[1], a[2])).map(|v| format!("{v:x}")),
                "t" => {
                    m.w32(model::TICK, m.r32(model::TICK).wrapping_add(a[0]));
                    Some("-".into())
                }
                "o" => common::run(&mut m, |m| object::create_child(m, world, 0, 0x200)).map(|o| {
                    objs.push(o);
                    let kind = hex(w[1]);
                    let vals: Vec<u32> = w[2..]
                        .iter()
                        .map(|t| match t.strip_prefix('n') {
                            Some(k) => m.r32(model::NODES + 0x14 * hex(k) + 0x10),
                            None => hex(t),
                        })
                        .collect();
                    m.w8(o, kind as u8);
                    match kind {
                        0x2B => {
                            let lst = LIST + 0x200 * (objs.len() as u32 - 1);
                            m.w8(o + 0x47, vals.len() as u8);
                            m.w32(o + 0x4C, lst);
                            for (i, v) in vals.iter().enumerate() {
                                m.w32(lst + 0x42 * i as u32 + 4, *v);
                            }
                        }
                        0x38 => {
                            m.w16(o + 0x1B, vals.len() as u16);
                            for (i, v) in vals.iter().enumerate() {
                                m.w32(o + 0x47 + 0x42 * i as u32 + 4, *v);
                            }
                        }
                        _ => m.w32(o + 0x47, vals[0]),
                    }
                    format!("{o:x}")
                }),
                "a" => common::run(&mut m, |m| model::pass_age(m, &mut h, m.r32(model::ROOT))).map(|_| "-".into()),
                "x" => common::run(&mut m, |m| model::pass_all(m, &mut h, m.r32(model::ROOT))).map(|_| "-".into()),
                "f" => {
                    model::done(&mut m);
                    Some("-".into())
                }
                o => panic!("{o}"),
            };
            match got {
                Some(s) => res.push(s),
                None if m.exit_code == Some(10) => end = Some("exit"),
                // 13FE15's DOS exit (its message, then AX=4C00h)
                None if m.exit_code == Some(0) => {
                    h.calls.push("X 0".into());
                    end = Some("exit")
                }
                // the lookup walking a loop the full eviction closed
                None if m.bounded() => end = Some("hang"),
                None => end = Some("fault"),
            }
        }
        if let Some(e) = end {
            res.push(e.into());
            *kinds.entry(e.to_string()).or_insert(0) += 1;
        }
        assert_eq!(res.join(" "), p[3], "results: {line:.400}");
        let calls = format!("{} {:08x}", h.calls.len(), fnv(h.calls.join("\n").as_bytes()));
        assert_eq!(calls, p[4], "calls {:?}: {line:.400}", h.calls);
        let mut d = vec![dig(&m, model::NODES, NODE_BYTES)];
        d.extend(GLOBALS.iter().map(|&(a, n)| dig(&m, a, n)));
        let blk = m.r32(model::POOL + 4);
        d.push(if (0x10_0000..0x200_0000).contains(&blk) { dig(&m, blk, size.min(0x200_0000 - blk)) } else { 0 });
        d.extend(objs.iter().map(|&o| dig(&m, o, 0x200)));
        d.push(dig(&m, LIST, 0x1000));
        d.push(dig(&m, MSG, 0x100));
        let d: Vec<String> = d.iter().map(|x| format!("{x:08x}")).collect();
        assert_eq!(d.join(" "), p[5], "digests: {line:.400}");
    }
    eprintln!("{kinds:?}");
    assert!(kinds.len() > 5);
}
