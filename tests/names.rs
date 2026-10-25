//! names.c against the original (harness/gen_names.py): one session, cases
//! in sequence, a fresh session after each fault.
use daggerfall::disk;
use daggerfall::exe::Image;
use daggerfall::machine::Machine;
use daggerfall::names::*;
use daggerfall::random::SEED;
mod common;
use common::hex;

const NAME_BUF: u32 = 0x3F_0000;
const FILES_AREA: u32 = 0x36_0000;
const DIRS_AREA: u32 = 0x36_8000;
const OBJ: u32 = 0x34_0000;
const FAC: u32 = 0x35_0000;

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
    put(&mut m, FAC, &[0; 0x5C]);
    m.w32(daggerfall::faction::TREE, FAC);
    m
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = session(&img);
    let mut cases = 0;
    for line in common::vectors("names.txt").lines() {
        let (head, want) = line.split_once(" | ").unwrap();
        let a: Vec<&str> = head.split(' ').collect();
        let got = match a[0] {
            "make" => {
                m.w32(SEED, hex(a[3]));
                make_name(&mut m, hex(a[1]) as u8, hex(a[2]) as u8)
            }
            "seeded" => {
                m.w32(SEED, hex(a[4]));
                seeded_name(&mut m, hex(a[1]) as u8, hex(a[2]) as u8, hex(a[3]))
            }
            _ => {
                let n: u64 = a[1].parse().unwrap();
                m.w32(SEED, hex(a[7]));
                put(&mut m, OBJ, &common::fill(n, 0x100));
                m.w8(OBJ, hex(a[2]) as u8);
                m.w16(OBJ + 0x47, hex(a[3]) as u16);
                m.w32(OBJ + 0x33, hex(a[6]));
                m.w8(FAC, hex(a[4]) as u8);
                m.w16(FAC + 0x21, 0x21);
                m.w8(0x19_6268, hex(a[5]) as u8);
                person_name(&mut m, OBJ)
            }
        };
        // a fatal box in the port is not the original's fault
        let res = got.map(|v| format!("{v:x}")).unwrap_or(if m.exit_code.is_some() { "exit" } else { "fault" }.into());
        let state = common::fnv(&m.mem[HEADER as usize..HEADER as usize + 0x98]);
        let mc = common::fnv(&m.mem[0x18_8A40..0x18_8AD0]);
        let line_out = format!("{res} {state:08x} {:x} {:x} {mc:08x}", m.r32(SEED), m.r32(0x1A_D404));
        assert_eq!(line_out, want, "{line}");
        if got.is_none() {
            m = session(&img);
        }
        cases += 1;
    }
    assert_eq!(cases, 4000);
}
