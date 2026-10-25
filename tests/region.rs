//! region.c against the original (harness/gen_region.py): one session
//! replayed line by line.
use daggerfall::archive::ArchiveHooks;
use daggerfall::machine::Machine;
use daggerfall::map::*;
use daggerfall::{disk, object};
mod common;
use common::hex;

const NAME: u32 = 0x3F_0000;
const FILES_AREA: u32 = 0x36_0000;
const DIRS_AREA: u32 = 0x36_8000;
const PLAYER: u32 = 0x33_0000;
const GLOBALS: [(u32, usize); 8] = [
    (0x19_6B00, 8),
    (0x0C_0BA8, 4),
    (0x19_627B, 1),
    (0x19_6285, 1),
    (0x19_6268, 2),
    (0x19_5B30, 4),
    (0x19_6ABC, 4),
    (0x18_8A40, 0x90),
];

struct Rec(Vec<String>);

impl ArchiveHooks for Rec {
    fn error(&mut self, _: &mut Machine, msg: u32) {
        self.0.push(format!("E {msg:x}"));
    }
}

impl RegionHooks for Rec {
    fn leave_area(&mut self, _: &mut Machine) {
        self.0.push("L".into());
    }
    fn load_region(&mut self, _: &mut Machine, region: u32) {
        self.0.push(format!("R {region:x}"));
    }
}

fn put(m: &mut Machine, at: u32, s: &str) {
    for (i, b) in s.bytes().chain([0]).enumerate() {
        m.w8(at + i as u32, b);
    }
}

fn digests(m: &Machine) -> String {
    let g: Vec<u8> = GLOBALS.iter().flat_map(|&(a, n)| m.mem[a as usize..a as usize + n].to_vec()).collect();
    let arena = &m.mem[0x100_0000..m.dpmi_top as usize];
    format!(
        "{:08x} {:x} {:08x} {:08x}",
        common::fnv(&g),
        m.dpmi_top,
        common::fnv(arena),
        common::fnv(&m.mem[0x1A_94D4..0x1A_94D4 + 0x600])
    )
}

fn calls(h: &Rec) -> String {
    if h.0.is_empty() { "-".into() } else { h.0.join(" ; ") }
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
    for name in ["POLITIC.PAK", "CLIMATE.PAK", "REGFLAT.BIN"] {
        put(&mut m, NAME, name);
        disk::add_file(&mut m, NAME);
    }
    put(&mut m, NAME, "dummy");
    disk::add_dir(&mut m, NAME);
    object::init(&mut m).unwrap();
    let mut h = Rec(Vec::new());
    let mut lines = 0;
    for line in common::vectors("region.txt").lines() {
        if !["load ", "free ", "missing "].iter().any(|h| line.starts_with(h)) {
            // the cases between the tables' load (the first line) and the
            // free and missing-file lines run after the generator's loop
            common::fresh_case(&mut m);
        }
        let (head, want) = line.split_once(" | ").unwrap();
        let w: Vec<&str> = head.split(' ').collect();
        h.0.clear();
        let got = match w[0] {
            "load" => {
                load_tables(&mut m, &mut h).unwrap();
                format!("{} {}", digests(&m), calls(&h))
            }
            "terrain" => {
                let (x, z) = (hex(w[1]), hex(w[2]));
                let kind = terrain_at(&mut m, x, z);
                let reg = region_at(&m, x, z);
                let ck = climate_kind(&m);
                format!("{kind:x} {reg:x} {ck:x} {:x} {:x}", m.r8(CLIMATE_NOW), m.r8(CLIMATE_DF))
            }
            "cost" => {
                use daggerfall::travel::{self, TravelHooks};
                struct NoHooks;
                impl TravelHooks for NoHooks {
                    fn terrain(&mut self, _: &mut Machine, _: u32, _: u32) -> u32 {
                        unreachable!()
                    }
                    fn terrain_here(&mut self, _: &mut Machine) {
                        unreachable!()
                    }
                }
                impl daggerfall::time::TimeHooks for NoHooks {
                    fn call(&mut self, _: &mut Machine, _: u32, _: &[u32]) -> u32 {
                        unreachable!()
                    }
                }
                m.w32(travel::SPEED, hex(w[3]));
                m.w16(travel::OPTIONS, hex(w[4]) as u16);
                m.w32(travel::PLAYER, PLAYER + 0x100);
                m.w32(PLAYER + 0x100 + 0x78, hex(w[5]));
                m.w32(travel::SEA_PIXELS, 0);
                let cost = travel::pixel_cost(&mut m, &mut RealTerrain(NoHooks), hex(w[1]), hex(w[2]));
                format!("{cost:x} {:x} {:x}", m.r32(travel::SEA_PIXELS), m.r8(travel::AT_SEA))
            }
            "here" => {
                m.w32(PLAYER_OBJ, PLAYER);
                m.w32(PLAYER + 7, hex(w[1]));
                m.w32(PLAYER + 0xF, hex(w[2]));
                let kind = terrain_here(&mut m);
                format!("{kind:x} {:x} {:x}", m.r8(CLIMATE_NOW), m.r8(CLIMATE_DF))
            }
            "check" => {
                m.w32(PLAYER_OBJ, PLAYER);
                m.w32(PLAYER + 7, hex(w[1]));
                m.w32(PLAYER + 0xF, hex(w[2]));
                m.w8(REGION, hex(w[3]) as u8);
                let res = check_region(&mut m, &mut h);
                format!(
                    "{res:x} {} {:x} {:x} {:x}",
                    calls(&h),
                    m.r8(REGION),
                    m.r8(REGION_PREV),
                    m.r32(REGION_RECORD)
                )
            }
            "expire" => {
                m.w32(CLOCK, hex(w[1]));
                let mut objs = vec![m.r32(QUEST_ROOT)];
                if w[2] != "-" {
                    for node in w[2].split(';') {
                        let f: Vec<&str> = node.split(':').collect();
                        let parent = objs[f[0].parse::<usize>().unwrap()];
                        let o = object::create_child(&mut m, parent, 0, hex(f[2])).unwrap();
                        m.w8(o, hex(f[1]) as u8);
                        let dues: Vec<u32> = if f[4] == "-" { vec![] } else { f[4].split(',').map(hex).collect() };
                        m.w16(o + 0x17, dues.len() as u16);
                        m.w32(o + 0x2B, hex(f[3]));
                        for (i, t) in dues.iter().enumerate() {
                            m.w32(o + 0x47 + 0x1A * i as u32 + 2, *t);
                        }
                        objs.push(o);
                    }
                }
                // a fatal box in the port is not the original's fault
                let res = if expire_quest_objects(&mut m).is_some() {
                    "ok"
                } else if m.exit_code.is_some() {
                    "exit"
                } else {
                    "fault"
                };
                format!("{res} {}", digests(&m))
            }
            "free" => {
                free_tables(&mut m);
                digests(&m)
            }
            "missing" => {
                put(&mut m, NAME, "NOFILE.PAK");
                let res = match disk::load_file(&mut m, &mut h, NAME, 0x32_0000) {
                    Some(_) => "ok",
                    None if m.exit_code == Some(10) => "exit",
                    None => "fault",
                };
                format!("{res} {}", calls(&h))
            }
            o => panic!("{o}"),
        };
        assert_eq!(got, want, "{line:.200}");
        lines += 1;
    }
    assert!(lines > 1000);
}
