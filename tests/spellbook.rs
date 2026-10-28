//! Casting from the spellbook (pickbook.c 4193C, 42380, runspell.c 5AE5F,
//! 5B24C, 5CB47) against the original (harness/gen_spellbook.py).
use daggerfall::heap::alloc;
use daggerfall::machine::Machine;
use daggerfall::object::{create_child, init};
use daggerfall::random::SEED;
use daggerfall::spellbook::*;
mod common;
use common::{fill, fnv, hex};

const DG: (u32, usize) = (0x17_0000, 0x1B_4000 - 0x17_0000);
const SCREEN: (u32, usize) = (0x3B_0000, 0xFA00);
const SAVED: (u32, usize) = (0, 0xFA00);
const ITEMS: (u32, usize) = (0x3A_0000, 0x400);

struct Rec {
    calls: Vec<String>,
    open: u32,
    choice: u32,
}

impl Rec {
    /// through common::log: no calls after the machine stopped at a fault
    fn log(&mut self, m: &Machine, s: String) {
        common::log(m, &mut self.calls, s);
    }
}

impl daggerfall::disease::ScheduleHooks for Rec {
    fn message(&mut self, m: &mut Machine, text: u32) {
        self.log(m, format!("Y {text:x}"));
    }
    fn notice(&mut self, m: &mut Machine, text: u32, flag: u32) {
        self.log(m, format!("N {text:x} {flag:x}"));
    }
    fn paper_doll(&mut self, m: &mut Machine) {
        self.log(m, "P 0 0".into());
    }
    fn hands(&mut self, m: &mut Machine) {
        self.log(m, "H".into());
    }
}

impl BookHooks for Rec {
    fn open(&mut self, m: &mut Machine, forced: u32) -> u32 {
        self.log(m, format!("O {forced:x} {:x}", self.open));
        self.open
    }
    fn picture(&mut self, m: &mut Machine, _: u32) {
        self.log(m, "G".into());
    }
    fn text(&mut self, m: &mut Machine, text: u32, x: u32, y: u32, a: u32, _: u32) {
        self.log(m, format!("T {text:x} {x:x} {y:x} {a:x}"));
    }
    fn font(&mut self, m: &mut Machine, n: u32) {
        self.log(m, format!("F {n:x}"));
    }
    fn poll(&mut self, m: &mut Machine, list: u32) -> u32 {
        self.log(m, format!("Q {list:x} {:x}", self.choice));
        self.choice
    }
    fn show(&mut self, m: &mut Machine, record: u32) {
        self.log(m, format!("S {record:x}"));
    }
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32) {
        self.log(m, format!("D {sound:x} {source:x} {volume:x}"));
    }
    fn say(&mut self, m: &mut Machine, text: u32) {
        self.log(m, format!("Y {text:x}"));
    }
    fn broadcast(&mut self, m: &mut Machine, kind: u32, obj: u32) {
        self.log(m, format!("V {kind:x} {obj:x}"));
    }
    fn cast(&mut self, m: &mut Machine, spell: u32, target: u32, forced: u32) {
        self.log(m, format!("K {spell:x} {target:x} {forced:x}"));
    }
}

impl IconHooks for Rec {
    fn icon(&mut self, m: &mut Machine, x: u32, y: u32, frame: u32) {
        self.log(m, format!("I {x:x} {y:x} {frame:x}"));
    }
}

impl daggerfall::picklist::PickHooks for Rec {
    fn blit(&mut self, _: &mut Machine, _: u32, _: u32, _: u32, _: u32, _: u32) {
        unreachable!("the book's list is not drawn")
    }
}

impl ShelfHooks for Rec {
    fn button(&mut self, m: &mut Machine, handler: u32) {
        self.log(m, format!("B {handler:x}"));
    }
    fn help(&mut self, m: &mut Machine, id: u32, flag: u32) {
        self.log(m, format!("X {id:x} {flag:x}"));
    }
    fn key(&mut self, _: &mut Machine, _: u32) -> u32 {
        unreachable!("the frame opens through BookHooks::open")
    }
    fn not_ready(&mut self, _: &mut Machine, _: u32) {
        unreachable!("the frame opens through BookHooks::open")
    }
    fn load(&mut self, _: &mut Machine, _: u32) -> u32 {
        unreachable!("the frame opens through BookHooks::open")
    }
    fn release_key(&mut self, m: &mut Machine) {
        m.w8(0x14_2309, 0);
    }
    fn mouse(&mut self, m: &mut Machine) {
        self.log(m, "M".into());
        m.w8(0x12_AC00, 0);
    }
    fn back(&mut self, m: &mut Machine, addr: u32, args: &[u32]) {
        // 3B1F3 back to the spellmaker; else the item window's callees
        let tag = if addr == 0x3_B1F3 { "U".to_string() } else { format!("{addr:x}") };
        let a: String = args.iter().map(|v| format!(" {v:x}")).collect();
        self.log(m, format!("{tag}{a}"));
    }
}

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    for (i, &x) in b.iter().enumerate() {
        m.w8(a + i as u32, x);
    }
}

fn digest(m: &Machine, a: u32, n: usize) -> String {
    format!("{:08x}", fnv(&m.mem[a as usize..a as usize + n]))
}

fn nums(s: &str) -> Vec<u32> {
    s.split(' ').map(hex).collect()
}

/// gen_spellbook.build.
fn build(m: &mut Machine, seed: u32, ui: &[u32], st: &[u32], slots: &str, enchant: &str, spells: &str) {
    let world = m.r32(0x19_5AC4);
    let player = create_child(m, world, 0, 0x200).unwrap();
    let block = player + 0x47;
    put(m, block, &fill(seed as u64, 0x200));
    m.w8(block + 0x8A, (m.r8(block + 0x8A) & 0xFE) | st[1] as u8);
    m.w16(block + 0x8D, st[2] as u16);
    m.w16(block + 0x8F, st[3] as u16);
    m.w16(block + 0x22, st[8] as u16);
    for (i, c) in slots.bytes().enumerate() {
        m.w32(block + 0x16F + 4 * i as u32, (c - b'0') as u32);
    }
    for j in 0..10 {
        m.w32(block + 0x173 + 0x43 + 4 * j, 0xFFFF_FFFF);
    }
    if enchant != "-" {
        for (j, ks) in enchant.split(' ').enumerate() {
            let (k, s) = ks.split_once(',').unwrap();
            m.w16(block + 0x173 + 0x43 + 4 * j as u32, hex(k) as u16);
            m.w16(block + 0x173 + 0x45 + 4 * j as u32, hex(s) as u16);
        }
    }
    m.w32(0x19_5AA0, player);
    m.w32(0x19_5BE0, block);
    m.w32(0x19_5AA4, player);
    m.w8(0x19_40D4, st[0] as u8);
    m.w32(FREE_POINTS, st[4]);
    m.w32(0x19_5BF4, st[5]);
    m.w32(0x19_5B14, st[6]);
    m.w8(0x19_629A, st[7] as u8);
    for (i, sp) in spells.split(" ; ").enumerate() {
        let f: Vec<&str> = sp.split(' ').collect();
        let o = create_child(m, player, 0, 0x59).unwrap();
        m.w8(o, 9);
        let mut rec = fill(hex(f[3]) as u64, 0x59);
        let ty: Vec<u8> = (0..3).map(|k| u8::from_str_radix(&f[4][2 * k..2 * k + 2], 16).unwrap()).collect();
        for k in 0..3 {
            rec[2 * k] = ty[k];
            rec[2 * k + 1] = 0xFF;
        }
        rec[7] = hex(f[1]) as u8;
        rec[0x2F..0x37].copy_from_slice(format!("Spell{i:02}\0").as_bytes());
        rec[0x37] = hex(f[2]) as u8;
        rec[0x49] = hex(f[0]) as u8;
        put(m, o + 0x47, &rec);
        m.w32(LISTED + 4 * i as u32, o);
    }
    m.w16(CURRENT, ui[2] as u16);
    m.w8(0x19_6270, ui[3] as u8);
    m.w8(0x14_2309, ui[4] as u8);
    m.w8(0x12_AC00, ui[5] as u8);
    m.w8(0x19_6279, ui[6] as u8);
    m.w16(0x12_AC04, ui[7] as u16);
    m.w16(0x12_AC06, ui[8] as u16);
    m.w32(0x14_3550, SCREEN.0);
    let saved = alloc(m, SAVED.1 as u32, 0x17_0DE4, 1);
    m.w32(0x19_96F8, saved);
    put(m, saved, &fill((seed ^ 0x5A5A) as u64, SAVED.1));
    put(m, SCREEN.0, &vec![0; SCREEN.1]);
    let items = alloc(m, ITEMS.1 as u32, 0x17_0DE4, 2);
    m.w32(LIST_ITEMS, items);
    put(m, items, &[0; ITEMS.1]);
    let pic = alloc(m, 0x40, 0x17_0DE4, 3);
    m.w32(0x19_5BE8, pic);
    if st[9] != 0xFF {
        m.w8(block + 0x43, st[9] as u8);
    }
    if st[10] != 0xFFFF_FFFF {
        let last = m.r32(block + 0x201);
        m.w32(0x19_5BF4, last.wrapping_add(st[10]));
    }
}

const VIEW_FLAGS: u32 = 0x3A_8000;
const VIEW: u32 = 0x3A_8100;

/// gen_spellbook.extra: the runspell block's own set-up.
fn extra(m: &mut Machine, x: &str) {
    let (head, list) = x.split_once(" / ").unwrap();
    let (tag, rest) = head.split_once(' ').unwrap();
    let f = nums(rest);
    let player = m.r32(0x19_5AA0);
    if tag == "R2" {
        extra(m, &format!("R {:x} {:x} {:x} {:x} {:x} / {list}", f[0], f[1], f[2], f[3], f[4]));
        m.w32(FREE_POINTS, f[6]);
        if f[5] == 1 {
            m.w32(FOUND, m.r32(LISTED));
        } else if f[5] == 2 && f[4] != 0 {
            let first = m.r32(m.r32(player + 0x3F) + 0x3F);
            m.w32(FOUND, if first != 0 { first } else { m.r32(LISTED) });
        }
        return;
    }
    if tag == "I2" {
        extra(m, &format!("I {:x} {:x} {:x} {:x} / {list}", f[0], f[1], f[2], f[3]));
        m.w32(ICONS, f[4]);
        for i in 0..f[5] {
            let o = create_child(m, player, 0, 0x59).unwrap();
            m.w8(o, 9);
            let own = [true, false, i % 2 == 0, true][f[6] as usize];
            m.w32(o + 0x2F, if own { player } else { player + 0x47 });
            m.w8(o + 0x47, 0x10);
            m.w8(o + 0x49, 0xFF);
            m.w8(o + 0x47 + 0x48, i as u8);
            for k in 0..3 {
                m.w16(o + 0x47 + 2 * k + 0x4A, if f[6] == 3 { 1 } else { 5 });
            }
        }
        if f[7] != 0 {
            let mut o = m.r32(player + 0x3F);
            while m.r32(o + 0x37) != 0 {
                o = m.r32(o + 0x37);
            }
            m.w32(o + 0x37, 0xFFFF_FF00);
        }
        return;
    }
    if tag == "R" {
        m.w32(HELD_AIMED, f[0]);
        m.w32(HELD_TOUCH, f[1]);
        m.w16(LAST_SPELL, f[2] as u16);
        m.w16(OWED, f[3] as u16);
        if f[4] != 0 {
            let b = create_child(m, player, 0, 0x80).unwrap();
            m.w8(b, if f[4] != 3 { 2 } else { 3 });
            m.w16(b + 0x67, 0x1B);
            m.w16(b + 0x69, (f[4] == 2) as u16);
            let mut prev = b;
            if list != "-" {
                for o in list.split(" ; ") {
                    let g = nums(o);
                    let o = create_child(m, if g[3] != 0 { prev } else { b }, 0, 0x59).unwrap();
                    put(m, o + 0x47, &fill(g[2] as u64, 0x59));
                    m.w8(o, g[0] as u8);
                    m.w8(o + 0x90, g[1] as u8);
                    prev = o;
                }
            }
        }
    } else {
        m.w8(0x46C, f[0] as u8);
        m.w32(0x19_5BF8, VIEW_FLAGS);
        m.w16(VIEW_FLAGS, f[1] as u16);
        m.w32(0x19_5B68, VIEW);
        m.w16(VIEW + 2, f[2] as u16);
        let block = m.r32(0x19_5BE0);
        m.w32(block + 0x219, f[3]);
        let mut o = m.r32(player + 0x3F);
        for sp in list.split(" ; ") {
            let g: Vec<&str> = sp.split(' ').collect();
            m.w8(o, hex(g[0]) as u8);
            let caster = match g[1] {
                "p" => player,
                "o" => player + 0x47,
                _ => 0,
            };
            m.w32(o + 0x2F, caster);
            m.w8(o + 0x47, hex(g[2]) as u8);
            m.w8(o + 0x49, hex(g[3]) as u8);
            m.w8(o + 0x47 + 0x48, hex(g[4]) as u8);
            for (i, d) in g[5].split(',').enumerate() {
                m.w16(o + 0x47 + 2 * i as u32 + 0x4A, hex(d) as u16);
            }
            o = m.r32(o + 0x37);
        }
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    init(&mut base).unwrap();
    let mut m = Machine::new(&img);
    let (mut cases, mut cast, mut held, mut refused) = (0, 0, 0, 0);
    let (mut recast_cast, mut drawn, mut ended, mut clamped) = (0, 0, 0, 0);
    for line in common::vectors("spellbook.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        m.mem.copy_from_slice(&base.mem);
        m.dpmi_top = base.dpmi_top;
        m.dos = base.dos.clone();
        m.exit_code = None;
        let head: Vec<&str> = p[0].split(' ').collect();
        let (case, op, seed) = (head[0], head[1], hex(head[2]));
        m.w32(SEED, seed);
        let ui = nums(p[1]);
        build(&mut m, seed, &ui, &nums(p[2]), p[3], p[4], p[5]);
        if p.len() > 9 {
            extra(&mut m, p[9]);
        }
        let attrs: Vec<u16> = (0..8).map(|i| m.r16(m.r32(0x19_5BE0) + 0x20 + 2 * i)).collect();
        let effects = |m: &Machine| {
            let mut n = 0;
            let mut o = m.r32(m.r32(0x19_5AA0) + 0x3F);
            // (aim block 2's broken link points past the memory)
            while o != 0 && (o as usize) < m.mem.len() - 0x100 {
                n += 1;
                o = m.r32(o + 0x37);
            }
            n
        };
        let before = effects(&m);
        let mut h = Rec { calls: Vec::new(), open: ui[0], choice: ui[1] };
        let res = match op {
            "frame" => frame(&mut m, &mut h).map(|_| None),
            "percent" => cost_percent(&m).map(Some),
            "recast" => recast(&mut m, &mut h).map(Some),
            "icons" => effect_icons(&mut m, &mut h).map(|_| None),
            _ => {
                let spell = m.r32(LISTED + 4 * ui[2]);
                ready(&mut m, &mut h, spell).map(Some)
            }
        };
        let (out, eax) = p[6].split_once(' ').unwrap();
        if out == "ok" {
            let r = res.unwrap_or_else(|| panic!("case {case} {op}: None"));
            if let Some(x) = r {
                assert_eq!(format!("{x:x}"), eax, "return, case {case} {op}");
            }
        } else {
            assert_eq!(res, None, "case {case} {op}");
        }
        let got = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(got, p[7], "calls, case {case} {op}");
        let ds = format!(
            "{} {} {:x} {} {}",
            digest(&m, DG.0, DG.1),
            digest(&m, 0x100_0000, (m.dpmi_top - 0x100_0000) as usize),
            m.dpmi_top,
            digest(&m, SCREEN.0, SCREEN.1),
            digest(&m, ITEMS.0, ITEMS.1)
        );
        assert_eq!(ds, p[8], "state, case {case} {op}");
        if op == "frame" {
            if p[7].contains("V 49") {
                cast += 1;
            }
            if p[7].contains("Y 170e17") || p[7].contains("Y 18") && !p[7].contains("V 49") {
                refused += 1;
            }
        }
        if op == "recast" && eax == "1" {
            recast_cast += 1;
        }
        if op == "icons" && out == "ok" {
            drawn += p[7].contains("I ") as u32;
            ended += (effects(&m) < before) as u32;
            let block = m.r32(0x19_5BE0);
            clamped += (0..8).any(|i| m.r16(block + 0x20 + 2 * i) != attrs[i as usize]) as u32;
        }
        if m.r32(HELD_TOUCH) != 0 || m.r32(HELD_AIMED) != 0 {
            held += 1;
        }
        cases += 1;
    }
    assert_eq!(cases, 2440);
    assert!(cast > 75 && held > 75 && refused > 35, "{cast} cast, {held} held, {refused} refused");
    assert!(
        recast_cast > 30 && drawn > 150 && ended > 10 && clamped > 10,
        "{recast_cast} recast, {drawn} drawn, {ended} ended, {clamped} clamped"
    );
}

/// fixes::RECAST_MISSING_SPELL on the original's own recast cases: every
/// case whose book search ran and met no spell with the last id (the
/// original then readies a copy made from address 47h: case 1514's
/// `V 49 10015c6`) is run again with the fix on and refuses - 0, the last
/// spell forgotten (FFFFh), nothing readied or held, the spell points
/// untouched. The other recasts run as the original's with the fix on.
#[test]
fn recast_missing_spell_fixed() {
    let Some(img) = common::image() else { return };
    let mut base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    init(&mut base).unwrap();
    let mut m = Machine::new(&img);
    let (mut missing, mut others) = (0, 0);
    for line in common::vectors("spellbook.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        if head[1] != "recast" {
            continue;
        }
        // the case on `fixes`: its answer, its calls and the spell points
        // before and after
        let run = |m: &mut Machine, fixes: u64| {
            m.mem.copy_from_slice(&base.mem);
            m.dpmi_top = base.dpmi_top;
            m.dos = base.dos.clone();
            m.exit_code = None;
            m.fixes = fixes;
            m.w32(SEED, hex(head[2]));
            let ui = nums(p[1]);
            build(m, hex(head[2]), &ui, &nums(p[2]), p[3], p[4], p[5]);
            if p.len() > 9 {
                extra(m, p[9]);
            }
            m.w32(FOUND, 0xDEAD_BEEF);
            let points = m.r16(m.r32(0x19_5BE0) + 0x8D);
            let mut h = Rec { calls: Vec::new(), open: ui[0], choice: ui[1] };
            let r = recast(m, &mut h);
            (r, h.calls, points, m.r16(m.r32(0x19_5BE0) + 0x8D))
        };
        let (off, off_calls, ..) = run(&mut m, 0);
        let searched_none = m.r32(FOUND) == 0;
        let (on, on_calls, before, after) = run(&mut m, 1 << daggerfall::fixes::RECAST_MISSING_SPELL.bit);
        // off: the original's answer (matches_original checks the rest)
        let (out, eax) = p[6].split_once(' ').unwrap();
        if out == "ok" {
            assert_eq!(format!("{:x}", off.unwrap()), eax, "case {}", head[0]);
        }
        if searched_none {
            missing += 1;
            assert_eq!(on, Some(0), "case {}: refused", head[0]);
            assert_eq!(m.r16(LAST_SPELL), 0xFFFF, "case {}: forgotten", head[0]);
            assert!(!on_calls.iter().any(|c| c.starts_with("V ")), "case {}: readied {on_calls:?}", head[0]);
            assert_eq!(m.r32(HELD_AIMED) | m.r32(HELD_TOUCH), 0, "case {}: held", head[0]);
            assert_eq!(after, before, "case {}: points", head[0]);
        } else {
            others += 1;
            assert_eq!((on, &on_calls), (off, &off_calls), "case {}: only a missing spell changes", head[0]);
        }
    }
    eprintln!("{missing} recasts of a missing spell, {others} others");
    assert_eq!((missing, others), (136, 314));
}

impl daggerfall::input::InputHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let tag = if addr == 0x7_CBA1 { "Y".to_string() } else { format!("{addr:x}") };
        let a: String = args.iter().map(|v| format!(" {v:x}")).collect();
        self.log(m, format!("{tag}{a}"));
        0
    }
}

/// gen_spellbook.apply_input: the input case's held spells, pokes,
/// dungeon markers, paralysis, gold and hands.
fn input_setup(m: &mut Machine, seed: u32, x: &str) {
    let f: Vec<&str> = x.split(" / ").collect();
    let head: Vec<&str> = f[0].split(' ').collect();
    let held = head[1];
    extra(m, &format!("R 0 0 {} {} {} / {}", head[2], head[3], head[4], f[1]));
    let player = m.r32(0x19_5AA0);
    let block = m.r32(0x19_5BE0);
    for (i, kind) in ["aimed", "touch"].iter().enumerate() {
        if held == *kind || held == "both" {
            let o = create_child(m, player, 0, 0x59).unwrap();
            m.w8(o, 9);
            put(m, o + 0x47, &fill((seed ^ (i as u32 + 1)) as u64, 0x59));
            m.w32(if i == 0 { HELD_AIMED } else { HELD_TOUCH }, o);
        }
    }
    for p in f[2].split(' ') {
        let v: Vec<&str> = p.split(':').collect();
        let (a, val) = (hex(v[1]), hex(v[2]));
        match v[0] {
            "1" => m.w8(a, val as u8),
            "2" => m.w16(a, val as u16),
            _ => m.w32(a, val),
        }
    }
    let world = m.r32(0x19_5AC4);
    if f[3] != "-" {
        for k in f[3].split(" ; ") {
            let k = nums(k);
            let o = create_child(m, world, 0, 0).unwrap();
            m.w8(o, 0x22);
            m.w16(o + 0x1B, ((0xC7 << 7) | k[0]) as u16);
            m.w32(o + 7, k[1]);
            m.w32(o + 0xB, k[2]);
            m.w32(o + 0xF, k[3]);
            m.w16(o + 1, k[4] as u16);
            m.w16(o + 3, k[5] as u16);
            m.w16(o + 5, k[6] as u16);
        }
    }
    let pl: Vec<&str> = f[4].split(' ').collect();
    m.w16(block + 0x40, (m.r16(block + 0x40) & !0x600) | hex(pl[0]) as u16);
    m.w32(block + 0x85, hex(pl[1]));
    for (slot, how) in [(0x13u32, pl[2]), (0x15, pl[3])] {
        if how == "0" {
            m.w32(block + 0x16F + 4 * slot, 0);
        } else {
            let it = create_child(m, player, 0, 0x30).unwrap();
            let v = match how {
                "t" => 3,
                "w" => 1,
                _ => hex(&how[1..]) as u16,
            };
            m.w16(it + 0x67, v);
            m.w32(block + 0x16F + 4 * slot, it);
        }
    }
    let (cam1, cam3) = (hex(pl[4]) as u16, hex(pl[5]) as u16);
    if cam1 != 0 || cam3 != 0 {
        let cam = m.r32(0x19_5AA4);
        m.w16(cam + 1, cam1);
        m.w16(cam + 3, cam3);
    }
    m.w32(0x19_5A98, 0x3A_9000);
    put(m, 0x3A_9000, &fill((seed ^ 0x98) as u64, 0x40));
    put(m, 0x13_3F6C, &fill((seed ^ 0x135) as u64, 0x400));
    put(m, 0x13_4BFA, &fill((seed ^ 0x136) as u64, 8));
}

// gen_input.py (gen_spellbook.py with PART = 'input'): per-frame input
// 425F2 on the book's world
#[test]
fn input_matches_original() {
    let Some(img) = common::image() else { return };
    let mut base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    init(&mut base).unwrap();
    let mut m = Machine::new(&img);
    let mut cases = 0;
    for line in common::vectors("input.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        m.mem.copy_from_slice(&base.mem);
        m.dpmi_top = base.dpmi_top;
        m.dos = base.dos.clone();
        m.exit_code = None;
        let head: Vec<&str> = p[0].split(' ').collect();
        let (case, seed) = (head[0], hex(head[2]));
        m.w32(SEED, seed);
        let ui = nums(p[1]);
        build(&mut m, seed, &ui, &nums(p[2]), p[3], p[4], p[5]);
        input_setup(&mut m, seed, p[9]);
        let mut h = Rec { calls: Vec::new(), open: 0, choice: 0 };
        let res = common::run(&mut m, |m| daggerfall::input::frame_input(m, &mut h));
        match p[6].split(' ').next().unwrap() {
            "ok" => assert!(res.is_some(), "case {case}: None"),
            "exit" => {
                assert_eq!(res, None, "case {case}");
                assert_eq!(m.exit_code, Some(10), "case {case}: exit code");
            }
            "hang" => {
                // out of budget anywhere: result only
                assert_eq!((res, m.exit_code), (None, None), "case {case}");
                cases += 1;
                continue;
            }
            _ => {
                assert_eq!(res, None, "case {case}");
                assert_eq!(m.exit_code, None, "case {case}: the original faulted, the port ended the game");
                assert!(m.latched(), "case {case}: a None that isn't a latched fault");
            }
        }
        let got = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(got, p[7], "calls, case {case}");
        let ds = format!(
            "{} {} {:x} {} {} {} {} {} {}",
            digest(&m, DG.0, DG.1),
            digest(&m, 0x100_0000, (m.dpmi_top - 0x100_0000) as usize),
            m.dpmi_top,
            digest(&m, SCREEN.0, SCREEN.1),
            digest(&m, ITEMS.0, ITEMS.1),
            digest(&m, 0x14_2308, 0x300),
            digest(&m, 0x12_AC00, 0x1000),
            digest(&m, 0x13_3F6C, 0x13_4C02 - 0x13_3F6C),
            digest(&m, 0x3A_9000, 0x40)
        );
        // a fault compares the state too: the original stopped at its
        // faulting instruction, and the port writes nothing past its fault
        assert_eq!(ds, p[8], "state, case {case}");
        cases += 1;
    }
    assert_eq!(cases, 1800);
}
