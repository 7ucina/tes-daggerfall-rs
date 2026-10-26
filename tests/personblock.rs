//! char.c's person block 59973 against the original
//! (harness/gen_personblock.py): one session as tests/names.rs's, cases in
//! sequence, a fresh session after each fault.
use daggerfall::disk;
use daggerfall::exe::Image;
use daggerfall::machine::Machine;
use daggerfall::person;
use daggerfall::random::SEED;
mod common;
use common::hex;

const NAME_BUF: u32 = 0x3F_0000;
const FILES_AREA: u32 = 0x36_0000;
const DIRS_AREA: u32 = 0x36_8000;
const OBJ: u32 = 0x34_0000;

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn session(img: &Image) -> Machine {
    let mut m = daggerfall::boot::boot(img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    put(&mut m, disk::HD_PATH, b"c:\\dagger\\arena2\\\0");
    put(&mut m, disk::CD_PATH, b"d:\\dagger\\arena2\\\0");
    m.w32(disk::DIRS_END, DIRS_AREA);
    m.w32(disk::DIRS, DIRS_AREA);
    m.w32(disk::FILES_END, FILES_AREA);
    m.w32(disk::FILES, FILES_AREA);
    m.w32(disk::FILE_COUNT, 0);
    put(&mut m, NAME_BUF, b"NAMEGEN.DAT\0");
    disk::add_file(&mut m, NAME_BUF);
    put(&mut m, NAME_BUF, b"dummy\0");
    disk::add_dir(&mut m, NAME_BUF);
    m
}

fn digest(m: &Machine, a: usize, n: usize) -> String {
    format!("{:08x}", common::fnv(&m.mem[a..a + n]))
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = session(&img);
    let mut cases = 0;
    for line in common::vectors("personblock.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let n: u64 = p[0].parse().unwrap();
        common::faction_tree(&mut m, p[1]);
        put(&mut m, OBJ, &common::fill(n, 0x100));
        for w in p[2].split(' ') {
            let f: Vec<&str> = w.split(':').collect();
            let (a, s, v) = (hex(f[0]), f[1].parse::<usize>().unwrap(), hex(f[2]));
            put(&mut m, a, &v.to_le_bytes()[..s]);
        }
        let got = m.guard(|m| person::block(m, OBJ)).flatten();
        let res = got.map(|v| format!("{v:x}")).unwrap_or("fault".into());
        let out = format!(
            "{res} {} {} {:x} {:x} {}",
            digest(&m, 0x19_991C, 0x230),
            digest(&m, 0x1A_9A08, 0x98),
            m.r32(SEED),
            m.r32(0x1A_D404),
            digest(&m, 0x18_8A40, 0x90)
        );
        assert_eq!(out, p[3], "{line}");
        if got.is_none() {
            m = session(&img);
        }
        cases += 1;
    }
    assert_eq!(cases, 1500);
}
