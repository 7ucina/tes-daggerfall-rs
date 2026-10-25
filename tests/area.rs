//! A location's area read from MAPS.BSA against the original
//! (harness/gen_area.py): one session replayed line by line.
use daggerfall::archive::{self, ArchiveHooks};
use daggerfall::area::*;
use daggerfall::disk;
use daggerfall::machine::Machine;
use daggerfall::map::{self, MapHooks, MAPS_BSA, PLAYER_OBJ, REGION};
mod common;
use common::hex;

const NAME: u32 = 0x3F_0000;
const FILES_AREA: u32 = 0x36_0000;
const DIRS_AREA: u32 = 0x36_8000;
const PLAYER: u32 = 0x33_0000;
const WORK: u32 = 0x34_0000;
const NAMEBUF: u32 = 0x35_0000;
const OTHER: u32 = 0x3A_0000;
const WORLD_OBJ: u32 = 0x3B_0000;
const FLAGS: u32 = 0x3C_0000;
const GLOBALS: [(u32, usize); 15] = [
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
    (CURRENT, 0x14),
    (TOWN_EXTRA, 0x19C),
    (DUNGEON_HEAD, 10),
    (DUNGEON_BLOCKS, 0x80),
    (OTHER, 0x14),
];

struct Rec {
    calls: Vec<String>,
    answer: u32,
}

impl ArchiveHooks for Rec {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        common::log(m, &mut self.calls, format!("E {msg:x}"));
    }
}

impl MapHooks for Rec {
    fn save_bits(&mut self, m: &mut Machine, region: u32) {
        common::log(m, &mut self.calls, format!("S {region:x}"));
    }
    fn location_id(&mut self, m: &mut Machine, x: u32, z: u32) -> u32 {
        common::log(m, &mut self.calls, format!("C {x:x} {z:x} {:x}", self.answer));
        self.answer
    }
}

fn put(m: &mut Machine, at: u32, s: &str) {
    for (i, b) in s.bytes().chain([0]).enumerate() {
        m.w8(at + i as u32, b);
    }
}

fn digests(m: &Machine) -> String {
    let g: Vec<u8> = GLOBALS.iter().flat_map(|&(a, n)| m.mem[a as usize..a as usize + n].to_vec()).collect();
    format!(
        "{:08x} {:x} {:08x} {:08x} {:04x}",
        common::fnv(&g),
        m.dpmi_top,
        common::fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
        common::fnv(&m.mem[WORK as usize..WORK as usize + 0x2000]),
        m.r16(WORLD_OBJ + 0x1B)
    )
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
    m.w32(WORLD, WORLD_OBJ);
    let mut h = Rec { calls: Vec::new(), answer: 0 };
    let mut lines = 0;
    let mut kinds = std::collections::HashMap::new();
    let (mut ended, mut wild) = (false, 0);
    for line in common::vectors("area.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let w: Vec<&str> = p[0].split(' ').collect();
        h.calls.clear();
        let a = |i: usize| hex(w[i]);
        let got = match w[0] {
            "save" => {
                let saved: Vec<Vec<u32>> = w[1].split(',').map(|s| s.split(':').map(hex).collect()).collect();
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
                lines += 1;
                continue;
            }
            "bsa" => {
                put(&mut m, NAME, "MAPS.BSA");
                let bsa = archive::open(&mut m, NAME, 0, false).unwrap();
                assert_eq!(bsa, a(1), "{line}");
                m.w32(MAPS_BSA, bsa);
                lines += 1;
                continue;
            }
            "offers" => {
                let b = common::fill(a(1) as u64, 4);
                m.mem[FLAGS as usize..FLAGS as usize + 4].copy_from_slice(&b);
                let got = offers(&m, FLAGS, a(2), a(3) as i32);
                assert_eq!(format!("{got:x}"), p[1], "{line}");
                *kinds.entry(a(2).min(0x28)).or_insert(0) += 1;
                lines += 1;
                continue;
            }
            "free" => {
                free(&mut m, a(1));
                Some(())
            }
            "region" => {
                m.w32(PLAYER + 7, a(2));
                m.w32(PLAYER + 0xF, a(3));
                h.answer = a(4);
                m.mem[WORK as usize..WORK as usize + 0x2000].fill(0);
                m.w8(REGION, a(1) as u8);
                map::load_region(&mut m, &mut h, a(1))
            }
            "town" => town(&mut m, &mut h, a(1), a(2)),
            "dungeon" => dungeon(&mut m, &mut h, a(1), a(2)),
            "byid" => {
                m.w8(0x19_62AA, a(3) as u8);
                let got = dungeon_by_id(&mut m, &mut h, a(1), a(2));
                m.w8(0x19_62AA, 0);
                got
            }
            "wild" => {
                // after the session's end: 1E1F1 with the work buffer off
                // memory. The original faults; the port's guarded reads give
                // 0 and reach the 'not in the list' box with the fault
                // already latched, which must not end the game
                m.exit_code = None;
                m.w8(REGION, a(3) as u8);
                m.w32(0x19_5C44, 0x7FFF_F000);
                let got = common::run(&mut m, |m| dungeon_by_id(m, &mut h, a(1), a(2)));
                let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
                assert_eq!(calls, p[1], "calls: {line:.200}");
                // compared like an ok line up to the faulting access
                let (out, state) = p[2].split_once(' ').unwrap_or((p[2], ""));
                assert_eq!(out, "fault", "{line:.200}");
                assert_eq!((got, m.exit_code), (None, None), "{line:.200}");
                assert!(m.latched(), "a None that isn't a latched fault: {line:.200}");
                assert_eq!(digests(&m), state, "state at the fault: {line:.200}");
                wild += 1;
                lines += 1;
                continue;
            }
            "dkind" => dungeon_of_kind(&mut m, &mut h, a(1), a(2), a(3)),
            "lkind" => town_of_kind(&mut m, &mut h, a(1), a(2), a(3)),
            "offering" => town_offering(&mut m, &mut h, a(1), a(2), a(3) as i32),
            "random" => town_random(&mut m, &mut h, a(1)),
            "load" => {
                m.w16(WORLD_OBJ + 0x1B, a(5) as u16);
                load(&mut m, &mut h, a(1), a(2), a(3) as i32, a(4))
            }
            "known" => {
                // talk.c's 17DE3: the answer, then the name copied to 19572C
                let b = common::fill(a(2) as u64, 0x20);
                m.mem[0x19_572C..0x19_574C].copy_from_slice(&b);
                let got = daggerfall::talk::place_known(&mut m, &mut h, a(1), daggerfall::talk::PLACE_AREA);
                let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
                assert_eq!(calls, p[1], "calls: {line:.200}");
                if p[2] == "exit" {
                    assert_eq!((got, m.exit_code), (None, Some(10)), "{line:.200}");
                    lines += 1;
                    break;
                }
                let name = common::fnv(&m.mem[0x19_572C..0x19_574C]);
                let res = got.unwrap_or_else(|| panic!("None: {line:.200}"));
                assert_eq!(format!("{res:x} {name:08x} {}", digests(&m)), p[2], "{line:.200}");
                lines += 1;
                continue;
            }
            o => panic!("{o}"),
        };
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, p[1], "calls: {line:.200}");
        match p[2] {
            "exit" => {
                assert_eq!((got, m.exit_code), (None, Some(10)), "{line:.200}");
                ended = true;
                lines += 1;
                continue;
            }
            "fault" | "hang" => panic!("the generator ends no session so: {line:.200}"),
            _ => {
                assert_eq!(got, Some(()), "{line:.200}");
                assert_eq!(digests(&m), p[2], "{line:.200}");
            }
        }
        lines += 1;
    }
    assert!(lines > 500, "{lines}");
    assert!(kinds.len() > 30, "8795D kinds covered: {}", kinds.len());
    assert!(ended, "the session ends at the fatal error box");
    assert_eq!(wild, 3, "the work buffer off memory, after the session");
}
