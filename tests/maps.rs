//! maploads.c's region tables against the original (harness/gen_maps.py):
//! one session replayed line by line.
use daggerfall::archive::{self, ArchiveHooks};
use daggerfall::disk;
use daggerfall::machine::Machine;
use daggerfall::map::*;
mod common;
use common::hex;

const NAME: u32 = 0x3F_0000;
const FILES_AREA: u32 = 0x36_0000;
const DIRS_AREA: u32 = 0x36_8000;
const PLAYER: u32 = 0x33_0000;
const WORK: u32 = 0x34_0000;
const NAMEBUF: u32 = 0x35_0000;
const GLOBALS: [(u32, usize); 10] = [
    (0x19_6A9C, 4),
    (0x19_6A28, 4),
    (0x19_6ABA, 2),
    (0x19_6734, 0x80),
    (0x19_6A30, 0x50),
    (0x19_6A84, 4),
    (0x19_6A80, 4),
    (0x19_6A7C, 4),
    (0x19_03A4, 0x20),
    (0x18_8A40, 0x90),
];

struct Rec {
    calls: Vec<String>,
    answer: u32,
}

impl ArchiveHooks for Rec {
    fn error(&mut self, _: &mut Machine, msg: u32) {
        self.calls.push(format!("E {msg:x}"));
    }
}

impl MapHooks for Rec {
    fn save_bits(&mut self, _: &mut Machine, region: u32) {
        self.calls.push(format!("S {region:x}"));
    }
    fn location_id(&mut self, _: &mut Machine, x: u32, z: u32) -> u32 {
        self.calls.push(format!("C {x:x} {z:x} {:x}", self.answer));
        self.answer
    }
}

fn put(m: &mut Machine, at: u32, s: &str) {
    for (i, b) in s.bytes().chain([0]).enumerate() {
        m.w8(at + i as u32, b);
    }
}

fn globals(m: &Machine) -> String {
    let g: Vec<u8> = GLOBALS.iter().flat_map(|&(a, n)| m.mem[a as usize..a as usize + n].to_vec()).collect();
    format!("{:08x}", common::fnv(&g))
}

fn digests(m: &Machine) -> String {
    format!(
        "{} {:x} {:08x} {:08x}",
        globals(m),
        m.dpmi_top,
        common::fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
        common::fnv(&m.mem[WORK as usize..WORK as usize + 0x1000])
    )
}

fn zero(m: &mut Machine, at: u32, n: usize) {
    m.mem[at as usize..at as usize + n].fill(0);
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    put(&mut m, 0x19_17E4, "c:\\dagger\\arena2\\");
    put(&mut m, 0x19_1834, "d:\\dagger\\arena2\\");
    m.w32(0x1A_49FC, DIRS_AREA);
    m.w32(0x1A_49F8, DIRS_AREA);
    m.w32(0x1A_49F4, FILES_AREA);
    m.w32(0x1A_4A00, FILES_AREA);
    m.w32(0x1A_4A08, 0);
    put(&mut m, NAME, "MAPS.BSA");
    disk::add_file(&mut m, NAME);
    put(&mut m, NAME, "dummy");
    disk::add_dir(&mut m, NAME);
    put(&mut m, 0x1A_5B88, "MAPSAVE.SAV");
    m.w32(0x19_5C44, WORK);
    m.w32(0x14_7954, NAMEBUF);
    m.w32(PLAYER_OBJ, PLAYER);
    let mut h = Rec { calls: Vec::new(), answer: 0 };
    let mut lines = 0;
    for line in common::vectors("maps.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let w: Vec<&str> = p[0].split(' ').collect();
        h.calls.clear();
        let calls = |h: &Rec| if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        match w[0] {
            "save" => {
                // the synthetic MAPSAVE.SAV: region:seed:length records
                let saved: Vec<Vec<u32>> = if w[1] == "-" {
                    vec![]
                } else {
                    w[1].split(',').map(|s| s.split(':').map(hex).collect()).collect()
                };
                let mut file = Vec::new();
                file.extend((saved.len() as u16).to_le_bytes());
                file.extend(0x100u16.to_le_bytes());
                for s in &saved {
                    file.extend(common::fill(s[1] as u64, s[2] as usize));
                }
                for s in &saved {
                    let mut name = format!("MAPSAVE.{:03}", s[0]).into_bytes();
                    name.resize(14, 0);
                    file.extend(name);
                    file.extend(s[2].to_le_bytes());
                }
                let f = m.dos.create("C:\\DAGGER\\ARENA2\\MAPSAVE.SAV").unwrap();
                m.dos.write(f, &file).unwrap();
                m.dos.close(f).unwrap();
            }
            "bsa" => {
                put(&mut m, NAME, "MAPS.BSA");
                let bsa = archive::open(&mut m, NAME, 0, false).unwrap();
                assert_eq!(bsa, hex(w[1]), "{line}");
                m.w32(MAPS_BSA, bsa);
            }
            "region" => {
                m.w32(PLAYER + 7, hex(w[2]));
                m.w32(PLAYER + 0xF, hex(w[3]));
                h.answer = hex(w[4]);
                zero(&mut m, WORK, 0x1000);
                let got = load_region(&mut m, &mut h, hex(w[1]));
                assert_eq!(calls(&h), p[1], "calls: {line:.200}");
                if p[2] == "exit" {
                    // the fatal error box: the game (the session) ends here
                    assert_eq!((got, m.exit_code), (None, Some(10)), "{line:.200}");
                    lines += 1;
                    break;
                }
                assert_eq!(got, Some(()), "{line:.200}");
                assert_eq!(digests(&m), p[2], "{line:.200}");
            }
            "names" => {
                zero(&mut m, NAMEBUF, 0x10000);
                let got = load_names(&mut m, &mut h, hex(w[1]));
                assert_eq!(calls(&h), p[1], "calls: {line:.200}");
                if p[2] == "exit" {
                    assert_eq!((got, m.exit_code), (None, Some(10)), "{line:.200}");
                    lines += 1;
                    break;
                }
                assert_eq!(got, Some(()), "{line:.200}");
                let got = format!("{:08x} {}", common::fnv(&m.mem[NAMEBUF as usize..NAMEBUF as usize + 0x10000]), globals(&m));
                assert_eq!(got, p[2], "{line:.200}");
            }
            "find" => assert_eq!(format!("{:x}", find_location(&m, hex(w[1]))), p[1], "{line}"),
            "inside" => {
                let rec = m.r32(LOCATIONS) + 0x11 * hex(w[3]);
                m.w32(CURRENT_LOCATION, rec);
                assert_eq!(format!("{:x}", in_location(&m, hex(w[1]), hex(w[2]))), p[1], "{line}");
            }
            "drop" => {
                drop_names(&mut m);
                assert_eq!(format!("{:08x}", common::fnv(&m.mem[0x19_6A7C..0x19_6A80])), p[1], "{line}");
            }
            o => panic!("{o}"),
        }
        lines += 1;
    }
    assert!(lines > 1000);
    assert_eq!(m.exit_code, Some(10), "the session ends at the fatal error box");
}
