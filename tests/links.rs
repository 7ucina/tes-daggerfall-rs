//! links.c's saving side against the original (harness/gen_links.py).
use daggerfall::clib::{close, open};
use daggerfall::dos::{Dos, root_for};
use daggerfall::links;
use daggerfall::machine::Machine;
use daggerfall::object::{create_child, delete_tree, init};
mod common;
use common::{fill, fnv, hex};

const WORK: u32 = 0x32_0000;
const NAME: u32 = 0x33_F000;
const AREA: (usize, usize) = (0x19_9D78, 0x1A_3A80);

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn with_file(m: &mut Machine, mode: u32, f: fn(&mut Machine, u32)) {
    put(m, NAME, b"LINKS.DAT\0");
    let fd = open(m, NAME, mode, 0x180);
    f(m, fd);
    close(m, fd);
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    init(&mut m).unwrap();
    m.w32(0x14_7954, WORK);
    let top = m.dpmi_top;
    let snap = (m.mem[0x17_0000..0x1B_6000].to_vec(), m.mem[0x100_0000..top as usize].to_vec());
    let root = img.path.as_deref().and_then(root_for);
    let mut cases = 0;
    for line in common::vectors("links.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        m.mem[0x17_0000..0x1B_6000].copy_from_slice(&snap.0);
        m.mem[0x100_0000..top as usize].copy_from_slice(&snap.1);
        m.dpmi_top = top;
        m.dos = Dos::new(root.clone());
        put(&mut m, WORK, &[0; 0x10000]);
        let seed = hex(p[0].split(' ').nth(1).unwrap()) as u64;
        let (world, maps) = (m.r32(0x19_5AC4), m.r32(0x19_59A8));
        let mut objs: Vec<u32> = Vec::new();
        for (i, parent) in p[1].split(' ').enumerate() {
            let under = match parent {
                "w" => world,
                "q" => maps,
                j => objs[j.parse::<usize>().unwrap()],
            };
            let o = create_child(&mut m, under, 0, 0x20).unwrap();
            put(&mut m, o + 0x47, &fill(seed * 100 + i as u64, 0x20));
            objs.push(o);
        }
        let cnt = hex(p[2].split(' ').next().unwrap());
        put(&mut m, links::LINKS, &fill(seed * 100 + 99, cnt as usize * 0x27));
        for op in p[3].split(' ') {
            let (k, v) = op.split_once('=').unwrap();
            let v = match v.strip_prefix('@') {
                Some(j) => objs[j.parse::<usize>().unwrap()],
                None => hex(v),
            };
            match k.strip_prefix('b') {
                Some(a) => m.w8(hex(a), v as u8),
                None => m.w32(hex(k), v),
            }
        }
        let answers: Vec<String> = p[4]
            .split(' ')
            .map(|t| {
                let a = hex(t.split(':').next().unwrap());
                format!("{a:x}:{:x}", links::linked(&m, a))
            })
            .collect();
        assert_eq!(answers.join(" "), p[4], "case {}", p[0]);
        with_file(&mut m, 0x222, links::save);
        let file = m.dos.written_files().into_iter().find(|(k, _)| k.ends_with("LINKS.DAT")).map(|(_, d)| d);
        let saved = format!(
            "{:08x} {:08x} {:08x}",
            fnv(file.unwrap_or(&[])),
            fnv(&m.mem[WORK as usize..WORK as usize + 0x10000]),
            fnv(&m.mem[AREA.0..AREA.1])
        );
        match p[5] {
            "-" => {}
            "fill" => {
                put(&mut m, links::LINKS, &fill(seed * 100 + 98, 0x400));
                put(&mut m, links::ACTIVE, &fill(seed * 100 + 97, 0x100));
            }
            j => {
                delete_tree(&mut m, objs[j.parse::<usize>().unwrap()]).unwrap();
            }
        }
        with_file(&mut m, 0x200, links::load);
        let ds = format!(
            "{saved} {:08x} {:08x} {:08x}",
            fnv(&m.mem[AREA.0..AREA.1]),
            fnv(&m.mem[0x17_0000..0x1B_4000]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize])
        );
        assert_eq!(ds, p[6], "case {}", p[0]);
        cases += 1;
    }
    assert_eq!(cases, 400);
}
