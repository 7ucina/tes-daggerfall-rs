//! disk.c paths and opens, archive.c BSAs, against the original
//! (harness/gen_archive.py).
use daggerfall::archive::{self, ArchiveHooks};
use daggerfall::disk;
use daggerfall::machine::Machine;
mod common;
use common::hex;

const FILES_AREA: u32 = 0x36_0000;
const DIRS_AREA: u32 = 0x36_8000;
const NAME: u32 = 0x3F_0000;
const MSG: u32 = 0x3A_0000;
const DIRBUF: u32 = 0x38_0000;
const LOADBUF: u32 = 0x39_0000;
const REGIONS: [(u32, u32); 8] = [
    (0x18_8A40, 0x90),
    (0x18_D750, 0x20),
    (0x19_62B4, 0x19_6354 + 13 * 20 - 0x19_62B4),
    (0x1A_41F4, 0x80),
    (MSG, 0x100),
    (DIRBUF, 0x1_0000),
    (LOADBUF, 0x1_0000),
    (0x1A_D400, 8),
];

/// zlib's crc32, as the generator digests with.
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

fn name(m: &mut Machine, h: &str) {
    put(m, NAME, &[unhex(h), vec![0]].concat());
}

struct Rec(Vec<String>);

impl ArchiveHooks for Rec {
    fn error(&mut self, _: &mut Machine, msg: u32) {
        self.0.push(format!("E {msg:x}"));
    }
}

/// A port call's result, or - where the original's fatal error box ended
/// the game - the end of the session (the vector says "=exit").
macro_rules! or_exit {
    ($m:expr, $e:expr, $want:expr, $op:expr) => {
        match $e {
            Some(v) => v,
            None => {
                assert_eq!($want, Some("exit"), "{} ended the game in the port only", $op);
                assert_eq!($m.exit_code, Some(10), "{}", $op);
                break;
            }
        }
    };
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut cases = 0;
    for line in common::vectors("archive.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
        put(&mut m, disk::HD_PATH, b"c:\\dagger\\arena2\\\0");
        put(&mut m, disk::CD_PATH, b"d:\\dagger\\arena2\\\0");
        let last: Vec<&str> = p[5].split(' ').collect();
        m.w32(archive::MESSAGE, hex(last[0]));
        m.w32(disk::DIRS_END, DIRS_AREA);
        m.w32(disk::DIRS, DIRS_AREA);
        m.w32(disk::FILES_END, FILES_AREA);
        m.w32(disk::FILES, FILES_AREA);
        m.w32(disk::FILE_COUNT, 0);
        let (root, dirs) = p[1].split_once(';').unwrap();
        for f in root.split(',').filter(|s| !s.is_empty()) {
            name(&mut m, f);
            disk::add_file(&mut m, NAME);
        }
        for d in dirs.split(';').filter(|s| !s.is_empty()) {
            let (dn, fs) = d.split_once(':').unwrap();
            name(&mut m, dn);
            disk::add_dir(&mut m, NAME);
            for f in fs.split(',').filter(|s| !s.is_empty()) {
                name(&mut m, f);
                disk::add_file(&mut m, NAME);
            }
        }
        put(&mut m, NAME, b"dummy\0");
        disk::add_dir(&mut m, NAME);

        let mut rec = Rec(Vec::new());
        for op in p[2].split(" ; ") {
            let w: Vec<&str> = op.split(' ').collect();
            let want = op.rsplit_once('=').map(|(_, v)| v);
            let got = match w[0] {
                "p" => {
                    let (n, _) = w[1].split_once('=').unwrap();
                    name(&mut m, n);
                    let at = or_exit!(m, disk::path(&mut m, NAME), want, op);
                    let len = (0..).take_while(|&i| m.r8(at + i) != 0).count();
                    Some(m.mem[at as usize..at as usize + len].iter().map(|b| format!("{b:02x}")).collect())
                }
                "d" => {
                    let (n, _) = w[1].split_once('=').unwrap();
                    name(&mut m, n);
                    Some(format!("{:x}", or_exit!(m, disk::open(&mut m, NAME), want, op)))
                }
                "x" => {
                    daggerfall::clib::close(&mut m, hex(w[1]));
                    None
                }
                "o" => {
                    name(&mut m, w[1]);
                    let hd = w[3].split_once('=').unwrap().0 == "1";
                    Some(format!("{:x}", or_exit!(m, archive::open(&mut m, NAME, hex(w[2]), hd), want, op)))
                }
                "f" => {
                    name(&mut m, w[2]);
                    let n = hex(w[3].split_once('=').unwrap().0);
                    Some(format!("{:x}", or_exit!(m, archive::find(&mut m, &mut rec, hex(w[1]), NAME, n), want, op)))
                }
                "i" => {
                    let id = hex(w[2].split_once('=').unwrap().0);
                    Some(format!("{:x}", or_exit!(m, archive::find(&mut m, &mut rec, hex(w[1]), NAME, id), want, op)))
                }
                "z" => Some(format!("{:x}", archive::size(&m, hex(w[1]), hex(w[2].split_once('=').unwrap().0)))),
                "q" => Some(format!("{:x}", archive::offset(&m, hex(w[1]), hex(w[2].split_once('=').unwrap().0)))),
                "l" => {
                    let buf = hex(w[3].split_once('=').unwrap().0);
                    Some(format!("{:x}", archive::load(&mut m, hex(w[1]), hex(w[2]), buf)))
                }
                "c" => {
                    archive::close(&mut m, hex(w[1]));
                    None
                }
                _ => unreachable!(),
            };
            if let Some(g) = got {
                assert_eq!(Some(g.as_str()), want, "{op} in case {}", p[0]);
            }
        }
        assert_eq!(rec.0.join(" ; "), p[3], "error calls, case {}", p[0]);
        let o: Vec<&str> = p[4].split(' ').collect();
        assert_eq!(m.r32(0x1A_D404), hex(o[0]), "errno, case {}", p[0]);
        assert_eq!(m.dpmi_top, hex(o[1]), "arena top, case {}", p[0]);
        for (k, &(a, n)) in REGIONS.iter().enumerate() {
            let got = crc32(&m.mem[a as usize..(a + n) as usize]);
            assert_eq!(format!("{got:08x}"), o[2 + k], "region {a:x}, case {}", p[0]);
        }
        let arena = &m.mem[0x100_0000..m.dpmi_top as usize];
        assert_eq!(format!("{:08x}", crc32(arena)), o[10], "arena, case {}", p[0]);
        assert_eq!(format!("{:08x}", crc32(&m.mem[0..0x100])), last[1], "low memory, case {}", p[0]);
        let files: Vec<String> = m.dos.written_files().iter().map(|(k, v)| format!("{k}:{:x}:{:08x}", v.len(), crc32(v))).collect();
        assert_eq!(if files.is_empty() { "-".to_string() } else { files.join(" ") }, last[2..].join(" "), "files, case {}", p[0]);
        cases += 1;
    }
    assert_eq!(cases, 300);
}
