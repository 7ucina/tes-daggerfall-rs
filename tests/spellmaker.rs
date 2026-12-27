//! The spellmaker's rules (spells.c) against the original
//! (harness/gen_spellmaker.py).
use daggerfall::archive::ArchiveHooks;
use daggerfall::disk::load_file;
use daggerfall::machine::Machine;
use daggerfall::object::{create_child, init};
use daggerfall::random::SEED;
use daggerfall::spellmaker::*;
mod common;
use common::{fill, fnv, hex};

const DG: (u32, usize) = (0x17_0000, 0x1B_4000 - 0x17_0000);
const WORK_AREA: (u32, usize) = (0x34_0000, 0x8000);
const LIB: (u32, usize) = (0x36_0000, 0x2C80);
const IDS: u32 = 0x38_0000;
const READBACK: u32 = 0x39_0000;
const SPELLS_STD: u32 = 0x17_0B69;

#[derive(Default)]
struct Rec {
    calls: Vec<String>,
    pick: u32,
    list: u32,
    /// 7D5D9's answers (the pickrun lines' last field); out of them, -2.
    answers: Vec<u32>,
}

impl PickHooks for Rec {
    fn popup(&mut self, m: &mut Machine, list: u32) {
        common::log(m, &mut self.calls, format!("Q {list:x}"));
    }
    fn input(&mut self, m: &mut Machine) {
        common::log(m, &mut self.calls, "W".into());
    }
    fn mouse(&mut self, m: &mut Machine) {
        common::log(m, &mut self.calls, "O".into());
    }
    fn answer(&mut self, m: &mut Machine) -> u32 {
        let a = if self.answers.is_empty() { 0xFFFE } else { self.answers.remove(0) };
        common::log(m, &mut self.calls, format!("A {a:x}"));
        a
    }
    fn pointer(&mut self, m: &mut Machine, x: u32, y: u32) {
        common::log(m, &mut self.calls, format!("V {x:x} {y:x}"));
    }
    fn present(&mut self, m: &mut Machine, a: [u32; 4]) {
        common::log(m, &mut self.calls, format!("S {:x} {:x} {:x} {:x}", a[0], a[1], a[2], a[3]));
    }
}

impl ArchiveHooks for Rec {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        common::log(m, &mut self.calls, format!("E {msg:x}"));
    }
}

impl SpellmakerHooks for Rec {
    fn release_key(&mut self, m: &mut Machine) {
        common::log(m, &mut self.calls, "K".into());
        m.w8(0x14_2309, 0);
    }
    fn message(&mut self, m: &mut Machine, id: u32, arg: u32) {
        common::log(m, &mut self.calls, format!("M {id:x} {arg:x}"));
    }
    fn notice(&mut self, m: &mut Machine, text: u32, arg: u32) {
        common::log(m, &mut self.calls, format!("N {text:x} {arg:x}"));
    }
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32) {
        common::log(m, &mut self.calls, format!("D {sound:x} {source:x} {volume:x}"));
    }
    fn list(&mut self, m: &mut Machine, items: u32) {
        common::log(m, &mut self.calls, format!("L {items:x}"));
    }
    fn pick(&mut self, m: &mut Machine) -> u32 {
        common::log(m, &mut self.calls, format!("P {:x}", self.pick));
        self.pick
    }
    fn help_text(&mut self, m: &mut Machine, id: u32) {
        common::log(m, &mut self.calls, format!("H {id:x}"));
    }
    fn blit(&mut self, m: &mut Machine, pic: u32) {
        common::log(m, &mut self.calls, format!("G {pic:x}"));
    }
    fn redraw(&mut self, m: &mut Machine) {
        common::log(m, &mut self.calls, "R".to_string());
    }
    fn cursor(&mut self, m: &mut Machine, x: u32, y: u32) {
        common::log(m, &mut self.calls, format!("C {x:x} {y:x}"));
    }
    fn text(&mut self, m: &mut Machine, text: u32, x: u32, y: u32, a: u32, b: u32) {
        common::log(m, &mut self.calls, format!("T {text:x} {x:x} {y:x} {a:x} {b:x}"));
    }
    fn number(&mut self, m: &mut Machine, r: [u32; 4], value: u32) {
        common::log(m, &mut self.calls, format!("U {:x} {:x} {:x} {:x} {value:x}", r[0], r[1], r[2], r[3]));
    }
    fn font(&mut self, m: &mut Machine, n: u32) {
        common::log(m, &mut self.calls, format!("F {n:x}"));
    }
    fn image(&mut self, m: &mut Machine, src: u32, dst: u32, w: u32, h: u32) {
        common::log(m, &mut self.calls, format!("I {src:x} {dst:x} {w:x} {h:x}"));
    }
    fn icon(&mut self, m: &mut Machine, x: u32, y: u32, icon: u32) {
        common::log(m, &mut self.calls, format!("J {x:x} {y:x} {icon:x}"));
    }
    fn label(&mut self, m: &mut Machine, text: u32, w: u32, y: u32) {
        common::log(m, &mut self.calls, format!("K {text:x} {w:x} {y:x}"));
    }
    fn tips(&mut self, m: &mut Machine) {
        common::log(m, &mut self.calls, "X 5 16 12 17b23f".into());
    }
    fn poll_list(&mut self, m: &mut Machine) -> u32 {
        common::log(m, &mut self.calls, format!("Z {:x}", self.list));
        self.list
    }
    fn menu(&mut self, m: &mut Machine, id: u32) {
        common::log(m, &mut self.calls, format!("Y {id:x}"));
    }
    fn button(&mut self, m: &mut Machine, handler: u32, arg: u32) {
        common::log(m, &mut self.calls, format!("B {handler:x} {arg:x}"));
    }
}

/// gen_spellmaker.put_frame.
fn put_frame(m: &mut Machine, v: &[u32]) {
    m.w8(0x19_6274, v[0] as u8);
    m.w8(0x19_626F, v[1] as u8);
    m.w8(0x19_6271, v[2] as u8);
    m.w16(0x19_962C, v[3] as u16);
    m.w8(0x19_40D4, v[4] as u8);
    m.w16(0x12_DA44, v[5] as u16);
    m.w32(0x19_5B7C, v[7]);
}

/// gen_spellmaker.put_page.
fn put_page(m: &mut Machine, s: &str) {
    let v: Vec<u32> = s.split(' ').map(hex).collect();
    m.w8(0x19_962E, v[0] as u8);
    m.w8(0x19_6270, v[1] as u8);
    m.w8(0x19_6279, v[2] as u8);
    m.w8(0x19_40D5, v[3] as u8);
    m.w16(0x19_962A, v[4] as u16);
    m.w16(0x19_9628, v[5] as u16);
    m.w16(0x19_5F66, v[6] as u16);
    m.w16(0x12_AC04, v[7] as u16);
    m.w16(0x12_AC06, v[8] as u16);
    m.w16(0x19_5F54, v[9] as u16);
    m.w16(0x19_5F52, v[10] as u16);
}

fn bytes(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    for (i, &x) in b.iter().enumerate() {
        m.w8(a + i as u32, x);
    }
}

fn digest(m: &Machine, a: u32, n: usize) -> String {
    format!("{:08x}", fnv(&m.mem[a as usize..a as usize + n]))
}

/// gen_spellmaker.build: the player, the book and its spells, the library,
/// the work buffer and the id list.
fn build(m: &mut Machine, seed: u32, gold: u32, book: &str, lib: &[&str], ids: &[u8]) {
    let world = m.r32(0x19_5AC4);
    let player = create_child(m, world, 0, 0x200).unwrap();
    put(m, player + 0x47, &fill(seed as u64, 0x200));
    m.w32(player + 0x47 + 0x85, gold);
    m.w32(0x19_5AA0, player);
    m.w32(0x19_5BE0, player + 0x47);
    m.w32(0x19_5AA4, player);
    if book != "-" {
        let b = create_child(m, player, 0, 0x6B).unwrap();
        m.w8(b, 2);
        m.w16(b + 0x67, 0x1B);
        m.w16(b + 0x69, 0);
        if book != "empty" {
            for id in book.split(',') {
                let o = create_child(m, b, 0, 0x59).unwrap();
                m.w8(o, 9);
                m.w8(o + 0x90, id.parse().unwrap());
            }
        }
    }
    let (density, range) = (hex(lib[1]) as u8, hex(lib[2]));
    let mut l = fill(hex(lib[0]) as u64, LIB.1);
    for s in 0..0x80 {
        if l[s * 0x59 + 0x2F] < density {
            l[s * 0x59 + 0x2F] = 0;
        }
        l[s * 0x59 + 0x49] = (l[s * 0x59 + 0x49] as u32 % range) as u8;
    }
    put(m, LIB.0, &l);
    m.w32(LIBRARY, LIB.0);
    put(m, WORK_AREA.0, &fill(hex(lib[3]) as u64, WORK_AREA.1));
    m.w32(WORK, WORK_AREA.0);
    let mut id_list = ids.to_vec();
    id_list.resize(0x100, 0);
    put(m, IDS, &id_list);
}

/// Run op `name` with `arg`: what it returned (EAX for the routines with a
/// value), None where the original faults or the game exits.
fn run(m: &mut Machine, h: &mut Rec, name: &str, arg: u32) -> Option<Option<u32>> {
    let v = |x: u32| Some(Some(x));
    let done = |r: Option<()>| r.map(|_| None);
    match name {
        "open" => open(m, h, arg).map(Some),
        "close" => close(m, h).map(Some),
        "eclass" => v(element_class(m)),
        "tclass" => v(target_class(m)),
        "slot" => v(slot_of(m, arg) as u32),
        "text" => v(effect_text(m, arg)),
        "inbook" => v(in_book(m, arg as u8)),
        "libnames" => library_names(m, h, arg).map(Some),
        "libids" => library_names_by_id(m, h, arg).map(Some),
        "pickrun" => pick_library(m, h).map(Some),
        "buy" => done(buy(m, h)),
        "new" => done(new_spell(m, h)),
        "page" => done(setting_page(m, h)),
        "frame" => done(frame(m, h)),
        "sub" => {
            choose_subtype(m, arg);
            Some(None)
        }
        "effect" => {
            choose_effect(m, h, arg);
            Some(None)
        }
        "menu" => {
            effect_menu(m, h);
            Some(None)
        }
        "icon" => {
            icon_button(m);
            Some(None)
        }
        "iconup" => {
            cycle_icon(m, 1);
            Some(None)
        }
        "icondown" => {
            cycle_icon(m, -1);
            Some(None)
        }
        "id" => done(assign_id(m)),
        "libdel" => done(delete_from_library(m, h)),
        "libload" => done(load_from_library(m, h)),
        "libsave" => done(save_to_library(m, h)),
        "practice" => {
            practice(m, WORK_RECORD, arg);
            Some(None)
        }
        _ => {
            if let Some(k) = name.strip_prefix("elem") {
                set_element(m, h, k.parse().unwrap());
            } else if let Some(k) = name.strip_prefix("tgt") {
                set_target(m, h, k.parse().unwrap());
            } else if let Some(k) = name.strip_prefix("set") {
                adjust_setting(m, k.parse().unwrap(), arg);
            } else {
                panic!("op {name}");
            }
            Some(None)
        }
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    init(&mut base).unwrap();
    put(&mut base, 0x19_17E4, b"c:\\dagger\\arena2\\\0");
    put(&mut base, 0x19_1834, b"d:\\dagger\\arena2\\\0");
    let mut m = Machine::new(&img);
    // the effect types with a name and a cost formula
    let costed: Vec<u8> = (0..0x33u32)
        .filter(|&t| base.r32(0x18_2686 + 4 * t) != 0 && (1..=7).contains(&base.r8(0x17_B202 + t)))
        .map(|t| t as u8)
        .collect();
    let (mut cases, mut bought, mut saved, mut listed, mut pages, mut frames) = (0, 0, 0, 0, 0, 0);
    for line in common::vectors("spellmaker.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        m.mem.copy_from_slice(&base.mem);
        m.dpmi_top = base.dpmi_top;
        m.dos = base.dos.clone();
        m.exit_code = None;
        let head: Vec<&str> = p[0].split(' ').collect();
        let (case, name, arg) = (head[0], head[1], hex(head[2]));
        let seed = hex(head[3]);
        m.w32(SEED, seed);
        m.w8(BUTTONS, hex(head[4]) as u8);
        m.w8(LIBRARY_ALLOWED, hex(head[5]) as u8);
        m.w16(0x19_5F30, hex(head[6]) as u16);
        put(&mut m, WORK_RECORD, &bytes(p[1]));
        m.w32(0x17_8A0A, WORK_RECORD);
        put_page(&mut m, p[8]);
        let fs: Vec<u32> = p[9].split(' ').map(hex).collect();
        put_frame(&mut m, &fs);
        m.w8(0x14_2309, fs[8] as u8);
        let lib: Vec<&str> = p[3].split(' ').collect();
        let ids = if p[4] == "-" { vec![] } else { bytes(p[4]) };
        build(&mut m, seed, hex(head[7]), p[2], &lib, &ids);
        for k in 0..0x40 {
            m.w8(WORK_AREA.0 + 0x7D00 + k as u32, costed[k % costed.len()]);
        }
        let pk = hex(head[8]);
        let answers = match p.get(10) {
            Some(&"-") | None => Vec::new(),
            Some(s) => s.split(' ').map(hex).collect(),
        };
        let mut h = Rec { calls: Vec::new(), pick: if pk == 0 { 0 } else { WORK_AREA.0 + pk * 0x59 }, list: fs[6], answers };
        let res = common::run(&mut m, |m| run(m, &mut h, name, arg));
        let (out, eax) = p[5].split_once(' ').unwrap();
        match out {
            "ok" => {
                let r = res.unwrap_or_else(|| panic!("case {case} {name}: None"));
                if let Some(x) = r {
                    assert_eq!(format!("{x:x}"), eax, "return, case {case} {name}");
                }
            }
            "exit" => {
                assert_eq!(res, None, "case {case} {name}");
                assert_eq!(m.exit_code, Some(10), "case {case} {name}");
            }
            "hang" => {
                // out of budget anywhere: result only
                assert_eq!((res, m.exit_code), (None, None), "case {case} {name}");
                cases += 1;
                continue;
            }
            _ => {
                // a fault: compared like an ok line up to the faulting access
                assert_eq!((res, m.exit_code), (None, None), "case {case} {name}");
                assert!(m.latched(), "a None that isn't a latched fault, case {case} {name}");
            }
        }
        let got = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(got, p[6], "calls, case {case} {name}");
        let mut ds = format!(
            "{} {} {:x} {} {}",
            digest(&m, DG.0, DG.1),
            digest(&m, 0x100_0000, (m.dpmi_top - 0x100_0000) as usize),
            m.dpmi_top,
            digest(&m, WORK_AREA.0, WORK_AREA.1 + 0x1_8000),
            digest(&m, LIB.0, LIB.1)
        );
        if out == "ok" {
            put(&mut m, READBACK, &[0; 0x2C80]);
            load_file(&mut m, &mut h, SPELLS_STD, READBACK).unwrap();
            ds += &format!(" {}", digest(&m, READBACK, 0x2C80));
        }
        assert_eq!(ds, p[7], "state, case {case} {name}");
        match (name, p[6]) {
            ("buy", c) if c.contains("M 6a9") => bought += 1,
            ("libsave" | "buy", c) if c.contains("M 6aa") => saved += 1,
            ("menu" | "effect", c) if c.contains("L ") => listed += 1,
            ("page", c) if c.contains("U ") => pages += 1,
            ("frame", c) if c.contains("K ") => frames += 1,
            _ => {}
        }
        cases += 1;
    }
    assert_eq!(cases, 3300);
    assert!(
        bought > 15 && saved > 50 && listed > 50 && pages > 200 && frames > 100,
        "{bought} bought, {saved} saved, {listed} lists, {pages} setting pages, {frames} frames"
    );
}
