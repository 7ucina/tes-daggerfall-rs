//! The C library's file layer against the original (harness/gen_fileio.py).
use daggerfall::boot::boot;
use daggerfall::clib::{DOSERRNO, ERRNO, close, lseek, open, read, write};
mod common;
use common::hex;

const BUF: u32 = 0x30_0000;
const BUFLEN: usize = 0x2_0000;
const NAME: u32 = 0x3F_0000;

fn path(s: &str) -> String {
    s.replace('_', " ").replace("\\\\", "\\")
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut cases = 0;
    for line in include_str!("vectors/fileio.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let mut m = boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
        m.w32(0x18_9291, hex(p[0].split(' ').nth(1).unwrap())); // _fmode
        let pattern = b"abc\nde\n\nfghij klm\n".repeat(BUFLEN / 18 + 1);
        m.mem[BUF as usize..BUF as usize + BUFLEN].copy_from_slice(&pattern[..BUFLEN]);
        for op in p[1].split(" ; ") {
            let (call, want) = op.rsplit_once('=').unwrap();
            let w: Vec<&str> = call.split(' ').collect();
            let got = match w[0] {
                "o" => {
                    let name = path(w[1]);
                    for (i, b) in name.bytes().chain([0]).enumerate() {
                        m.w8(NAME + i as u32, b);
                    }
                    open(&mut m, NAME, hex(w[2]), hex(w[3]))
                }
                "r" => read(&mut m, hex(w[1]), BUF + hex(w[2]), hex(w[3])),
                "w" => write(&mut m, hex(w[1]), BUF + hex(w[2]), hex(w[3])),
                "s" => lseek(&mut m, hex(w[1]), hex(w[2]), hex(w[3])),
                "c" => close(&mut m, hex(w[1])),
                _ => unreachable!(),
            };
            assert_eq!(got, hex(want), "{op} in case {}", p[0]);
        }
        let o: Vec<&str> = p[2].split(' ').collect();
        assert_eq!((m.r32(ERRNO), m.r32(DOSERRNO)), (hex(o[0]), hex(o[1])), "errno, case {}", p[0]);
        let table = &m.mem[0x18_9350..0x18_9350 + 80];
        assert_eq!(format!("{:08x}", common::fnv(table)), o[2], "mode table, case {}", p[0]);
        let buf = &m.mem[BUF as usize..BUF as usize + BUFLEN];
        assert_eq!(format!("{:08x}", common::fnv(buf)), o[3], "buffer, case {}", p[0]);
        cases += 1;
    }
    assert_eq!(cases, 1500);
}
