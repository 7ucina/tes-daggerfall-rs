//! career.c's background questionnaire 245EF against the original
//! (harness/gen_story.py), on a pool-backed session.
use daggerfall::character::{CareerHooks, StoryHooks, questionnaire};
use daggerfall::machine::Machine;
use daggerfall::text::{self, TextHooks};
mod common;
use common::{fill, fnv, hex, PoolWorld};

const PLAYER: u32 = 0x30_2000;
const FACTION: u32 = 0x30_3000;
const CLASS: u32 = 0x30_5000;
const TEXTBUF: u32 = 0x31_0000;
const WORK: u32 = 0x33_0000;
const SCREEN: u32 = 0x34_0000;
const NAME: u32 = 0x3B_0000;
const QSTR: u32 = 0x3B_8000;
const PSIZE: usize = 0x400;
const SEED: u32 = 0x18_89F0;

struct Rec {
    calls: Vec<String>,
    qtext: Vec<u8>,
    picks: Vec<u16>,
    factions: Vec<u32>,
}

fn cstr(m: &Machine, a: u32) -> String {
    let b = &m.mem[a as usize..];
    b[..b.iter().position(|&c| c == 0).unwrap()].iter().map(|&c| c as char).collect()
}

impl daggerfall::itemgen::ItemHooks for Rec {
    fn magic_item(&mut self, m: &mut Machine, item: u32, arg: u32) {
        common::log(m, &mut self.calls, format!("I {item:x} {arg:x}"));
    }
    fn artifact(&mut self, m: &mut Machine, item: u32, arg: u32) {
        common::log(m, &mut self.calls, format!("A {item:x} {arg:x}"));
    }
    fn book(&mut self, m: &mut Machine, item: u32, kind: u32) {
        common::log(m, &mut self.calls, format!("B {item:x} {kind:x}"));
    }
}

impl CareerHooks for Rec {
    fn load_file(&mut self, m: &mut Machine, name: u32, dest: u32) {
        let n = cstr(m, name);
        common::log(m, &mut self.calls, format!("L {n} {dest:x}"));
        let u = n.to_uppercase();
        if u.starts_with("BIOG") && u.ends_with(".TXT") {
            m.mem[dest as usize..dest as usize + self.qtext.len()].copy_from_slice(&self.qtext);
        }
    }
    fn faction(&mut self, m: &mut Machine, id: i32) -> u32 {
        let v = if self.factions.is_empty() { 0 } else { self.factions.remove(0) };
        common::log(m, &mut self.calls, format!("F {:x} {v:x}", id as u32));
        v
    }
    fn expand(&mut self, m: &mut Machine, fmt: u32, dest: u32) {
        // 4633F runs ported (the original's runs for real)
        text::expand(m, self, fmt, dest);
    }
}

impl TextHooks for Rec {
    fn quest_symbol(&mut self, m: &mut Machine, name: u32, _: u32, _: u32) -> Option<u32> {
        common::log(m, &mut self.calls, format!("Q {name:x}"));
        Some(QSTR)
    }
    fn building_npc(&mut self, _: &mut Machine, _: u32) -> u32 {
        unreachable!()
    }
    fn error(&mut self, m: &mut Machine, msg: u32) {
        common::log(m, &mut self.calls, format!("E {msg:x}"));
    }
}

impl StoryHooks for Rec {
    fn draw(&mut self, m: &mut Machine, t: u32, x: i32, y: i32) {
        common::log(m, &mut self.calls, format!("D {t:x} {:x} {:x}", x as u32, y as u32));
    }
    fn choose(&mut self, m: &mut Machine) -> u16 {
        let a = self.picks.remove(0);
        common::log(m, &mut self.calls, format!("C {a:x}"));
        a
    }
    fn message(&mut self, m: &mut Machine, id: u32, flag: u32) {
        common::log(m, &mut self.calls, format!("M {id:x} {flag:x}"));
    }
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn open(m: &mut Machine, name: &[u8]) -> u32 {
    put(m, NAME, name);
    daggerfall::clib::open(m, NAME, 0x200, 0)
}

/// Each case set up from the seeds and choices its line holds (gen_story).
#[test]
fn matches_original() {
    let Some(mut pw) = PoolWorld::new() else { return };
    let (mut n, mut unported) = (0, 0);
    let mut faults = 0;
    let mut kinds = std::collections::BTreeMap::new();
    for line in common::vectors("story.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = p[0].split(' ').collect();
        pw.restore();
        pw.m.mem[0..0x1_0000].fill(0);
        pw.m.mem[PLAYER as usize..PLAYER as usize + 0x5_0000].fill(0);
        pw.m.mem[NAME as usize..NAME as usize + 0x1_0000].fill(0);
        pw.player();
        let m = &mut pw.m;
        let (class, shown, seed) = (hex(a[3]), hex(a[4]), hex(a[5]));
        let picks: Vec<u16> = a[6].chars().map(|c| c.to_digit(16).unwrap() as u16).collect();
        let factions: Vec<u32> = a[7].chars().map(|c| if c == '1' { FACTION } else { 0 }).collect();
        let hd = unhex(a[8]);
        let (md, quiet, pkind) = (hex(a[9]) as u8, hex(a[10]) as u8, a[11]);
        let (pseed, fseed, rseed, cseed) = (hex(a[12]), hex(a[13]), hex(a[14]), hex(a[15]));
        let (enemies, allies, flag) = (hex(a[16]), hex(a[17]), hex(a[18]));
        m.w32(SEED, seed);
        let rec = if pkind == "p" { plausible(pseed) } else { fill(pseed as u64, PSIZE) };
        put(m, PLAYER, &rec);
        put(m, FACTION, &fill(fseed as u64, 0x40));
        m.w32(0x19_5BE0, PLAYER);
        m.w32(0x14_7954, WORK);
        m.w32(0x14_3550, SCREEN);
        m.w32(0x19_66FC, enemies);
        m.w32(0x19_6700, allies);
        let (recs, ccls) = nearest_recs(rseed, cseed, md);
        put(m, TEXTBUF, &fill((rseed ^ 0x55) as u64, 64000));
        put(m, WORK, &fill((cseed ^ 0x55) as u64, 64000));
        m.w8(0x14_7964, flag as u8);
        put(m, TEXTBUF, &recs);
        put(m, CLASS, &ccls);
        m.w32(0x19_5C44, TEXTBUF);
        m.w32(0x19_5BEC, CLASS);
        put(m, 0x19_17E4, &hd);
        m.w8(0x19_17E4 + hd.len() as u32, 0);
        let text_fd = open(m, b"ARENA2\\TEXT.RSC\0");
        m.w32(text::TEXT_RSC, text_fd);
        let fd = if p[2] != "-" {
            let f = m.dos.create("\\DAGGER\\SYN.RSC").unwrap();
            m.dos.write(f, &unhex(p[2])).unwrap();
            m.dos.close(f).unwrap();
            open(m, b"SYN.RSC\0")
        } else {
            text_fd
        };
        m.w32(text::RSC_HANDLE, fd);
        m.w8(text::QUIET, quiet);
        let mut h = Rec { calls: Vec::new(), qtext: unhex(p[1]), picks, factions };
        let got = common::run(m, |m| questionnaire(m, &mut h, class as i32, shown != 0));
        *kinds.entry(format!("{} {}", a[2], p[4])).or_insert(0) += 1;
        n += 1;
        if a[2] == "U" && got.is_none() {
            // the original ran an expander handler the port lacks
            unported += 1;
            continue;
        }
        if p[4] == "hang" || (p[4] == "fault" && !m.latched()) {
            // a hang, or a modelled stop: the result only
            assert_eq!((got, m.exit_code), (None, None), "{:.300}", p[0]);
            continue;
        }
        if p[4] == "fault" {
            // the calls and state up to the fault are compared below
            assert_eq!((got, m.exit_code), (None, None), "{:.300}", p[0]);
            faults += 1;
        }
        // a question not there: the walk stopped where the port gives up,
        // compared like a fault line
        if p[4] == "bound" {
            assert!(got.is_none() && m.bounded(), "not stopped at the walk's bound: {:.300}", p[0]);
        }
        let res = match got {
            Some(()) => "-",
            None if pw.m.exit_code == Some(10) => "exit",
            None if pw.m.bounded() => "bound",
            None => "fault",
        };
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, p[3], "calls: {:.300}", p[0]);
        assert_eq!(res, p[4], "{:.300}", p[0]);
        if p[5] == "-" {
            // the item maker's box: its message is not modelled
            continue;
        }
        let m = &pw.m;
        let path = format!("{}bio.dat", String::from_utf8_lossy(&hd));
        let bio = match m.dos.written(&path) {
            Some(b) => format!("{:x}:{:08x}", b.len(), fnv(b)),
            None => "-".to_string(),
        };
        let d = format!(
            "{} {:08x} {:08x} {:08x} {:08x} {:x} {bio}",
            pw.digests(),
            fnv(&m.mem[PLAYER as usize..PLAYER as usize + 0x5_0000]),
            fnv(&m.mem[0..0x1_0000]),
            fnv(&m.mem[QSTR as usize..QSTR as usize + 0x100]),
            m.r32(SEED),
            m.r8(0x14_7964)
        );
        assert_eq!(d, p[5], "{:.300}", p[0]);
    }
    eprintln!("{kinds:?}");
    assert!(n >= 600, "{n}");
    assert!(unported * 4 < n, "{unported} of {n} unported");
    eprintln!("fault lines compared: {faults}");
    assert!(faults > 0, "no fault line latched");
}

/// gen_story.plausible: a player record from fill(seed).
fn plausible(seed: u32) -> Vec<u8> {
    let f = fill(seed as u64, 0x40);
    let mut rec = vec![0u8; PSIZE];
    for i in 0..8 {
        let v = 1 + (f[i] as u16) % 100;
        rec[0x20 + 2 * i..0x22 + 2 * i].copy_from_slice(&v.to_le_bytes());
    }
    rec[0x40] = f[8] & 1;
    for i in 0..10 {
        rec[0x91 + i] = ((f[9 + i] as i32 % 41) - 20) as u8;
    }
    for i in 0..0x23 {
        let v = (f[(19 + i) % 0x40] as u16) % 101;
        rec[0x9D + 6 * i..0x9F + 6 * i].copy_from_slice(&v.to_le_bytes());
    }
    rec[0x43] = f[0x3C] % 8;
    let g = ((f[0x3D] as u32) | (f[0x3E] as u32) << 8) % 2000;
    rec[0x85..0x89].copy_from_slice(&g.to_le_bytes());
    rec
}

/// gen_story.nearest_recs: the class records and the custom class.
fn nearest_recs(rseed: u32, cseed: u32, md: u8) -> (Vec<u8>, Vec<u8>) {
    let mut recs = fill(rseed as u64, 18 * 0x4A);
    let mut cls = fill(cseed as u64, 0x4A);
    if md != 0 {
        for c in 0..18 {
            for i in 0..12 {
                recs[c * 0x4A + 0x10 + i] %= md;
            }
        }
        for i in 0..12 {
            cls[0x10 + i] %= md;
        }
    }
    (recs, cls)
}
