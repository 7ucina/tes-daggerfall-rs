//! disk.c's hard-disk tables built by walking real directories, and
//! lookups through them, against the original (harness/gen_disktables.py).
use daggerfall::disk;
use daggerfall::machine::Machine;
mod common;
use common::hex;

const NAME: u32 = 0x3F_0000;
const REGIONS: [(u32, u32); 4] = [(0x18_8A40, 0x90), (0x18_D750, 0x20), (0x1A_41F4, 0x80), (0x1A_D400, 8)];

fn crc32(b: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &x in b {
        c ^= x as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
        }
    }
    !c
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut cases = 0;
    for line in include_str!("vectors/disktables.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
        put(&mut m, disk::HD_PATH, &[unhex(p[0]), vec![0]].concat());
        put(&mut m, disk::CD_PATH, b"d:\\dagger\\arena2\\\0");
        disk::build_tables(&mut m).unwrap();
        for op in p[1].split(' ') {
            let (n, want) = op.split_once('=').unwrap();
            put(&mut m, NAME, &[unhex(n), vec![0]].concat());
            let at = disk::path(&mut m, NAME).unwrap();
            let len = (0..).take_while(|&i| m.r8(at + i) != 0).count();
            assert_eq!(&m.mem[at as usize..at as usize + len], &unhex(want)[..], "{op} under {}", p[0]);
        }
        let o: Vec<&str> = p[2].split(' ').collect();
        for (k, a) in [0x1A_49F4u32, 0x1A_49F8, 0x1A_49FC, 0x1A_4A00, 0x1A_4A04, 0x1A_4A08, 0x1A_D404].iter().enumerate() {
            assert_eq!(m.r32(*a), hex(o[k]), "{a:x} under {}", p[0]);
        }
        assert_eq!(m.dpmi_top, hex(o[7]), "arena top under {}", p[0]);
        for (k, &(a, n)) in REGIONS.iter().enumerate() {
            assert_eq!(format!("{:08x}", crc32(&m.mem[a as usize..(a + n) as usize])), o[8 + k], "{a:x} under {}", p[0]);
        }
        let arena = &m.mem[0x100_0000..m.dpmi_top as usize];
        assert_eq!(format!("{:08x}", crc32(arena)), o[12], "arena under {}", p[0]);
        cases += 1;
    }
    assert_eq!(cases, 9);
}
