//! A whole save (7A638) and load (7A983) against the original
//! (harness/gen_saveload.py): the world, globals and files of each line
//! rebuilt, saved, then loaded fresh, over the world, or without its
//! SAVETREE.DAT; the calls, results and digests compared at both stops.
use daggerfall::dos::Dos;
use daggerfall::factiontxt::FactionLoadHooks;
use daggerfall::machine::Machine;
use daggerfall::object::create_child;
use daggerfall::qcom::QcomHooks;
use daggerfall::save::*;
mod common;
use common::{fill, fnv, hex};

const COPYBUF: u32 = 0x32_0000;
const RECBUF: u32 = 0x32_9000;
const ARRAY: u32 = 0x32_A000;
const LOCS: u32 = 0x33_0000;
const AUTOMAPBUF: u32 = 0x33_4000;
const PTRBUF: u32 = 0x33_8000;
const NAME: u32 = 0x33_F000;
const WORKBUF: u32 = 0x60_0000;
const ARENA2: &str = "DAGGER\\ARENA2\\";
const FACTEXT: &[u8] = b"#1\r\n\t#2\r\n\t\t#3\r\n#4\r\n";

#[derive(Default)]
struct Rec {
    log: Vec<String>,
    poll: u32,
}

impl Rec {
    fn push(&mut self, tag: &str, args: &[u32]) {
        let mut s = tag.to_string();
        for a in args {
            s += &format!(" {a:x}");
        }
        self.log.push(s);
    }
}

impl FactionLoadHooks for Rec {
    fn error(&mut self, _: &mut Machine, text: u32) {
        self.push("E", &[text]);
    }
}

impl TreeLoadHooks for Rec {
    fn place_player(&mut self, _: &mut Machine, x: u32, z: u32) {
        self.push("P", &[x, z]);
    }
    fn load_area(&mut self, _: &mut Machine, region: u32, outdoors: u32, location: u32) {
        self.push("R", &[region, outdoors, location, 0]);
    }
    fn reset_camera(&mut self, _: &mut Machine) {
        self.push("C", &[]);
    }
    fn load_links(&mut self, _: &mut Machine, fd: u32) {
        self.push("N", &[fd]);
    }
}

impl SaveHooks for Rec {
    fn error(&mut self, _: &mut Machine, text: u32) {
        self.push("E", &[text]);
    }
    fn linked(&mut self, _: &mut Machine, o: u32) -> u32 {
        self.push("L", &[o, 0]);
        0
    }
    fn before_trees(&mut self, _: &mut Machine, x: u32) {
        self.push("B", &[x]);
    }
    fn after_trees(&mut self, _: &mut Machine, x: u32) {
        self.push("A", &[x]);
    }
    fn save_links(&mut self, _: &mut Machine, fd: u32) {
        self.push("K", &[fd]);
    }
}

impl QcomHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let tag = match addr {
            0x6_A654 => "G",
            0x8_6D37 => "M",
            0x7_8C79 => "O",
            0x7_2AA0 => "W",
            0x4_F3F6 => "S",
            0x2_8F56 => "U",
            0x12_A2D0 => "V",
            0x12_A274 => "T",
            0x6_98AF => "D",
            0x6_9D36 => "F",
            0xC_010F => "X",
            0x3_10E1 => "Q",
            0x2_BCCF => "A",
            0x5_0069 => {
                self.push("E", &args[..1]);
                return 0;
            }
            0x12_B136 => {
                self.poll += 1;
                m.w8(0x12_AC00, (self.poll % 3 == 1) as u8);
                self.push("I", &[]);
                return 0;
            }
            _ => panic!("unexpected call {addr:x}"),
        };
        self.push(tag, args);
        0
    }
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

struct Snap {
    image: Vec<u8>,
    top: u32,
    arena: Vec<u8>,
}

fn restore(m: &mut Machine, s: &Snap) {
    m.mem[0x1_0000..0x1B_6000].copy_from_slice(&s.image);
    if m.dpmi_top > s.top {
        m.mem[s.top as usize..m.dpmi_top as usize].fill(0);
    }
    m.dpmi_top = s.top;
    m.mem[0x100_0000..s.top as usize].copy_from_slice(&s.arena);
}

/// A poke's value: hex, @j[+off] (object j's address), #j (its id).
fn value(m: &Machine, addrs: &[u32], tok: &str) -> u32 {
    if let Some(t) = tok.strip_prefix('@') {
        let (j, off) = t.split_once('+').unwrap_or((t, "0"));
        addrs[j.parse::<usize>().unwrap()].wrapping_add(hex(off))
    } else if let Some(j) = tok.strip_prefix('#') {
        m.r32(addrs[j.parse::<usize>().unwrap()] + 0x1F)
    } else {
        hex(tok)
    }
}

fn poke(m: &mut Machine, base: u32, tok: &str, addrs: &[u32]) {
    let (k, v) = tok.split_once('=').unwrap();
    let at = base.wrapping_add(hex(&k[1..]));
    match &k[..1] {
        "s" => {
            put(m, at, v.as_bytes());
            m.w8(at + v.len() as u32, 0);
        }
        "b" => m.w8(at, value(m, addrs, v) as u8),
        "w" => m.w16(at, value(m, addrs, v) as u16),
        _ => m.w32(at, value(m, addrs, v)),
    }
}

fn files_digest(m: &Machine) -> u32 {
    let lines: Vec<String> =
        m.dos.written_files().iter().map(|(k, v)| format!("{k}:{:x}:{:08x}", v.len(), fnv(v))).collect();
    fnv(lines.join("\n").as_bytes())
}

fn state_digest(m: &Machine) -> String {
    format!(
        "{:08x} {:08x} {:08x}",
        files_digest(m),
        fnv(&m.mem[0x17_0000..0x1B_4000]),
        fnv(&m.mem[0x100_0000..m.dpmi_top as usize])
    )
}

fn put_file(m: &mut Machine, key: &str, bytes: &[u8]) {
    let h = m.dos.create(&format!("C:\\{key}")).unwrap();
    m.dos.write(h, bytes).unwrap();
    m.dos.close(h).unwrap();
}

/// The map save archive of gen_saveload's mapsave().
fn mapsave(sizes: &[u32]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    out.extend_from_slice(&0x100u16.to_le_bytes());
    for (i, &n) in sizes.iter().enumerate() {
        out.extend(fill(7000 + i as u64, n as usize));
    }
    for (i, &n) in sizes.iter().enumerate() {
        let mut name = format!("MAPSAVE.{i:03}").into_bytes();
        name.resize(0xE, 0);
        out.extend(name);
        out.extend_from_slice(&n.to_le_bytes());
    }
    out
}

fn result(r: Option<u32>, m: &mut Machine) -> String {
    match r {
        Some(v) => format!("{v:x}"),
        None if m.exit_code.take() == Some(10) => "exit".into(),
        None => "fault".into(),
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    daggerfall::object::init(&mut m).unwrap();
    put(&mut m, 0x19_17E4, b"c:\\dagger\\arena2\\\0");
    put(&mut m, 0x19_1834, b"d:\\dagger\\arena2\\\0");
    m.w32(0x14_7954, WORKBUF);
    put(&mut m, 0x1A_5B88, b"MAPSAVE.SAV\0");
    m.w32(0x19_5BDC, RECBUF);
    m.w32(0x19_5C44, COPYBUF);
    let snap = Snap {
        image: m.mem[0x1_0000..0x1B_6000].to_vec(),
        top: m.dpmi_top,
        arena: m.mem[0x100_0000..m.dpmi_top as usize].to_vec(),
    };
    let root = img.path.as_deref().and_then(daggerfall::dos::root_for);
    let mut seen = std::collections::BTreeMap::new();
    let mut cases = 0;
    for line in common::vectors("saveload.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = p[0].split(' ').collect();
        let (seed, mode, slot) = (hex(a[1]) as u64, a[2], a[3].parse::<u32>().unwrap());
        restore(&mut m, &snap);
        m.dos = Dos::new(root.clone());
        let roots = [m.r32(0x19_5AC4), m.r32(0x19_59A8)];
        let objs: Vec<Vec<&str>> = if p[1].is_empty() { vec![] } else { p[1].split(" ; ").map(|o| o.split(' ').collect()).collect() };
        let mut addrs = Vec::new();
        for (i, o) in objs.iter().enumerate() {
            let parent = match o[0] {
                "w" => roots[0],
                "q" => roots[1],
                j => addrs[hex(j) as usize],
            };
            let size = hex(o[2]);
            let at = create_child(&mut m, parent, 0, size).unwrap();
            put(&mut m, at + 0x47, &fill(seed * 1000 + i as u64, size as usize));
            m.w8(at, hex(o[1]) as u8);
            addrs.push(at);
        }
        for (i, (at, k)) in VARS.iter().enumerate() {
            put(&mut m, *at, &fill(seed * 100 + i as u64, *k as usize));
        }
        let glob: Vec<&str> = p[2].split(' ').collect();
        let files: Vec<&str> = p[3].split(' ').collect();
        let sizes: Vec<u32> = p[4].split(' ').map(hex).collect();
        let (save_r, save_calls) = p[5].split_once(' ').unwrap();
        let (load_r, load_calls) = p[6].split_once(' ').unwrap();
        let count = hex(a[4]);
        put(&mut m, RECBUF, &[0; 0x40]);
        m.w16(RECBUF + 0x29, count as u16);
        m.w32(RECBUF + 0x2B, ARRAY);
        put(&mut m, ARRAY, &fill(seed * 1000 + 901, 0x1A * count as usize));
        put(&mut m, LOCS, &fill(seed * 1000 + 902, 0x11 * 0x20));
        put(&mut m, AUTOMAPBUF, &fill(seed * 1000 + 903, 0x2800));
        put(&mut m, PTRBUF, &[0; 0x400]);
        put(&mut m, COPYBUF, &[0; 0x4000]);
        put(&mut m, NAME, &fill(seed * 1000 + 904, 0x20));
        put(&mut m, WORKBUF, &fill(seed * 1000 + 905, 0x1A000));
        for (i, o) in objs.iter().enumerate() {
            for tok in &o[3..] {
                poke(&mut m, addrs[i], tok, &addrs);
            }
        }
        for tok in &glob {
            poke(&mut m, 0, tok, &addrs);
        }
        for f in &files {
            let v: Vec<&str> = f.split(':').collect();
            let bytes = if v[0].ends_with("FACTION.TXT") { FACTEXT.to_vec() } else { fill(hex(v[2]) as u64, hex(v[1]) as usize) };
            put_file(&mut m, v[0], &bytes);
        }
        put_file(&mut m, &format!("{ARENA2}MAPSAVE.SAV"), &mapsave(&sizes));
        let mut h = Rec::default();
        let r = save_game(&mut m, &mut h, slot, NAME);
        assert_eq!(result(r, &mut m), save_r, "case {} save", a[0]);
        assert_eq!(h.log.join(" ; "), if save_calls == "-" { "" } else { save_calls }, "case {} save", a[0]);
        assert_eq!(state_digest(&m), p[7], "case {} after the save", a[0]);
        if save_r == "0" && glob.contains(&"d187b38=125") {
            // a version-125h save lacks the last three globals
            let path = format!("C:\\DAGGER\\SAVE{slot}\\SAVEVARS.DAT");
            let mut file = m.dos.written(&path).unwrap().to_vec();
            let cut: u32 = VARS[..VARS.len() - 3].iter().map(|v| v.1).sum();
            let tail: u32 = VARS[VARS.len() - 3..].iter().map(|v| v.1).sum();
            file.drain(cut as usize..(cut + tail) as usize);
            put_file(&mut m, &path[3..], &file);
        }
        if save_r == "0" {
            if mode == "fresh" {
                restore(&mut m, &snap);
                let world = m.r32(0x19_5AC4);
                let area = create_child(&mut m, world, 0, 0x20).unwrap();
                m.w8(area, 4);
                put(&mut m, area + 0x47, &fill(seed * 1000 + 999, 0x20));
                m.w32(0x19_5AA4, area);
            } else if mode == "gone" {
                m.dos.remove(&format!("C:\\DAGGER\\SAVE{slot}\\SAVETREE.DAT")).unwrap();
            }
            let mut h = Rec::default();
            let r = load_game(&mut m, &mut h, slot);
            assert_eq!(result(r, &mut m), load_r, "case {} load", a[0]);
            assert_eq!(h.log.join(" ; "), if load_calls == "-" { "" } else { load_calls }, "case {} load", a[0]);
            *seen.entry(format!("{mode} {load_r}")).or_insert(0) += 1;
        }
        let got = format!("{} {:08x}", state_digest(&m), fnv(&m.mem[COPYBUF as usize..COPYBUF as usize + 0x4000]));
        assert_eq!(got, p[8], "case {} ({mode}) after the load", a[0]);
        cases += 1;
    }
    eprintln!("{seen:?}");
    assert_eq!(cases, 200);
}
