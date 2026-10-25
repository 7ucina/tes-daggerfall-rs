//! disease.c progression against the original (harness/gen_diseaseday.py).
use daggerfall::damage::DamageHooks;
use daggerfall::disease::*;
use daggerfall::effect::{self, EffectHooks};
use daggerfall::itemgen::ItemHooks;
use daggerfall::machine::Machine;
use daggerfall::missile::MissileHooks;
use daggerfall::object;
use daggerfall::random::SEED;
use daggerfall::spell::SpellHooks;
mod common;
use common::{MissileAnswers, fill, fnv, hex};

const REC: u32 = 0x30_0000;
const PB: u32 = 0x30_1000;
const VOBJ: u32 = 0x30_2000;
const TREE: u32 = 0x31_0000;
const CLS: u32 = 0x32_0000;
const SPB: u32 = 0x33_0000;
const MC: (usize, usize) = (0x18_8A40, 0x90);

/// The calls made, and becoming a vampire's scripted answers: the
/// location's word, the world flag; time passing's log; the aimed cures'
/// stale words; the held spells' state (diseasespell.txt).
#[derive(Default)]
struct Rec(Vec<String>, u32, u32, Vec<String>, Option<std::collections::VecDeque<[u32; 3]>>, Option<Held>);

/// gen_diseaseday's block 3: the held spells start for real (5AFD5) on a
/// session stubbed as gen_effect's, so the equipment's own messages and
/// quest calls take dmgstubs' tags; 5B408's stale word.
struct Held {
    dmg: common::DmgAnswers,
    ans: MissileAnswers,
    stale: u32,
}

/// The effect runtime's hooks for a held spell's start: logging into the
/// curse case's calls as gen_effect's stubs do.
struct Fx<'a> {
    calls: &'a mut Vec<String>,
    dmg: common::DmgAnswers,
    ans: &'a mut MissileAnswers,
    stale: u32,
}

damage_hooks!(Fx<'_>);

impl MissileHooks for Fx<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if let Some(v) = self.ans.call(m, addr, args, self.calls) {
            return v;
        }
        match addr {
            0x6_9938 => DamageHooks::sound(self, m, args[0], args[1], args[2]),
            0x5_ABE6 => {
                let stale = self.stale;
                if effect::cast(m, self, args[0], args[1], args[2], stale).is_none() {
                    // the original faulted inside: so does the caller
                    let _ = m.r8(daggerfall::machine::MEM_TOP);
                }
            }
            _ => {
                let args: Vec<String> = args.iter().map(|a| format!("{a:x}")).collect();
                common::log(m, self.calls, format!("{addr:x} {}", args.join(" ")));
            }
        }
        0
    }
}

impl SpellHooks for Fx<'_> {
    fn message(&mut self, m: &mut Machine, text: u32) {
        common::log(m, self.calls, format!("msg {text:x}"));
    }
}

impl ItemHooks for Fx<'_> {
    fn magic_item(&mut self, m: &mut Machine, item: u32, arg: u32) {
        common::log(m, self.calls, format!("mitem {item:x} {arg:x}"));
    }
    fn artifact(&mut self, m: &mut Machine, item: u32, arg: u32) {
        common::log(m, self.calls, format!("art {item:x} {arg:x}"));
    }
    fn book(&mut self, m: &mut Machine, item: u32, kind: u32) {
        common::log(m, self.calls, format!("book {item:x} {kind:x}"));
    }
}

impl EffectHooks for Fx<'_> {
    fn notice(&mut self, m: &mut Machine, text: u32, flag: u32) {
        common::log(m, self.calls, format!("notice {text:x} {flag:x}"));
    }
    fn paper_doll(&mut self, m: &mut Machine) {
        common::log(m, self.calls, "doll".into());
    }
    fn hands(&mut self, m: &mut Machine) {
        common::log(m, self.calls, "hands".into());
    }
    fn pick_list(&mut self, m: &mut Machine, list: u32) {
        common::log(m, self.calls, format!("pick {list:x}"));
    }
    fn release_channel(&mut self, m: &mut Machine) {
        common::log(m, self.calls, "chan".into());
    }
    fn ask(&mut self, m: &mut Machine, args: [u32; 7]) {
        let args: Vec<String> = args.iter().map(|a| format!("{a:x}")).collect();
        common::log(m, self.calls, format!("ask {}", args.join(" ")));
    }
    fn stray_text(&mut self, m: &mut Machine) {
        common::log(m, self.calls, "stray".into());
    }
    fn equip_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        // the item window's drawing and input read (type 28h opens it)
        match addr {
            0x9_2349 => common::log(m, self.calls, "win".into()),
            0x12_B136 => {
                common::log(m, self.calls, "input".into());
                m.w8(0x12_AC00, 0);
            }
            _ => unreachable!("equip_call {addr:x} {args:x?}"),
        }
        0
    }
}

const LOC: u32 = 0x34_0000;
/// gen_diseaseday's LISTEN and NAMES (the held spells' listener and dispel
/// name buffer).
const HELD_LISTEN: u32 = 0x39_0000;
const HELD_NAMES: u32 = 0x3A_0000;
const OTHER: u32 = 0x37_0000;
const ITEMS: u32 = 0x35_0000;
const CRE: u32 = 0x36_0000;
const PO2: u32 = 0x36_8000;
/// gen_diseaseday.PLANTS: spells planted at spellbook slots 40h..
const PLANTS: [u8; 15] = [4, 0x5A, 0x5B, 0x55, 0x14, 0x21, 0x40, 0x17, 6, 0xA, 0x32, 0x11, 0xB, 0xC, 0xD];

/// The daily tick's calls: damage runs ported, its callees recorded as
/// harness/dmgstubs.py's.
#[derive(Default)]
struct TickRec {
    calls: Vec<String>,
    dmg: common::DmgAnswers,
}

damage_hooks!(TickRec);

impl TickHooks for TickRec {
    fn fatigue(&mut self, m: &mut Machine, amount: u32) {
        common::log(m, &mut self.calls, format!("F {amount:x}"));
    }
}

/// Becoming a vampire passes time for real (time.rs): its callees logged
/// apart as gen_diseaseday's timestubs log them, but the message line
/// and the paper doll, which are the curse's own (M, R).
impl daggerfall::time::TimeHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            0x7_CBA1 => common::log(m, &mut self.0, format!("M {:x}", args[0])),
            0x5_8E15 => common::log(m, &mut self.0, "R".into()),
            // no time passing logged past a fault (every stub answers 0)
            _ if m.stopped() => return 0,
            _ => return common::time_call(&mut self.3, addr, args),
        }
        0
    }
    // the world update's rumours are stubs (timestubs' default)
    fn real_rumours(&self) -> bool {
        false
    }
}

impl CurseHooks for Rec {
    fn redraw(&mut self, m: &mut Machine) {
        common::log(m, &mut self.0, "R".into());
    }
    fn message(&mut self, m: &mut Machine, id: u32, flag: u32) {
        let tag = if self.5.is_some() { "msgid" } else { "G" };
        common::log(m, &mut self.0, format!("{tag} {id:x} {flag:x}"));
    }
    fn load_location(&mut self, m: &mut Machine, area: u32, index: u32) -> Option<()> {
        // the generator's 1E34D stub: the area's +0Ch is LOC, its +1Bh the word
        common::log(m, &mut self.0, format!("L {index:x}"));
        m.w32(area + 0xC, LOC);
        m.w16(LOC + 0x1B, self.1 as u16);
        Some(())
    }
    fn place(&mut self, m: &mut Machine, region: u32, kind: u32, word: u32, zero: u32) -> Option<()> {
        common::log(m, &mut self.0, format!("P {region:x} {kind:x} {word:x} {zero:x}"));
        Some(())
    }
    fn place_flag(&mut self, m: &mut Machine, obj: u32, n: u32, zero: u32) -> u32 {
        common::log(m, &mut self.0, format!("Q {obj:x} {n:x} {zero:x} {:x}", self.2));
        self.2
    }
    fn clear_place_flag(&mut self, m: &mut Machine, obj: u32, n: u32) {
        common::log(m, &mut self.0, format!("C {obj:x} {n:x}"));
    }
    fn free_location(&mut self, m: &mut Machine, _: u32) {
        common::log(m, &mut self.0, "X".into());
    }
    fn equip_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let held = self.5.is_some();
        let tag = match addr {
            0x3_EDF4 if held => "qmsg",
            0x7_DE23 if held => "qtext",
            0x6_9938 if held => "sound",
            0x9_6F95 if held => "break",
            0x9_6F95 => "B",
            0x3_EDF4 => "qP",
            0x7_DE23 => "qT",
            0x5_AFD5 => "qS",
            _ => "qY",
        };
        let args: Vec<String> = args.iter().map(|a| format!("{a:x}")).collect();
        common::log(m, &mut self.0, format!("{tag} {}", args.join(" ")));
        0
    }
    /// The held lines start the spell for real; the others record it.
    fn start_spell(&mut self, m: &mut Machine, spell: u32) -> Option<()> {
        let Some(h) = self.5.as_mut() else {
            self.equip_call(m, 0x5_AFD5, &[spell]);
            return Some(());
        };
        let mut fx = Fx { calls: &mut self.0, dmg: h.dmg, ans: &mut h.ans, stale: h.stale };
        effect::start_held(m, &mut fx, spell, h.stale)
    }
    /// The aimed lines' stale words, one triple per cure call; the other
    /// lines (no field) keep the default, as they were made.
    fn cure_stale(&mut self, _: &mut Machine) -> Option<[u32; 3]> {
        let q = self.4.as_mut()?;
        Some(q.pop_front().expect("the port made more cure calls than the original"))
    }
}

/// The wear cases' hooks: only the item breaking is reached.
#[derive(Default)]
struct Wear(Vec<String>);

impl daggerfall::inventory::InvHooks for Wear {
    fn break_item(&mut self, m: &mut Machine, item: u32) -> Option<()> {
        common::log(m, &mut self.0, format!("B {item:x}"));
        Some(())
    }
    fn message(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!()
    }
    fn quest_call(&mut self, _: &mut Machine, _: u32, _: &[u32]) -> u32 {
        unreachable!()
    }
    fn remove_effect(&mut self, _: &mut Machine, _: u32) {
        unreachable!()
    }
    fn start_spell(&mut self, _: &mut Machine, _: u32) {
        unreachable!()
    }
}

fn wear_case(m: &mut Machine, p: &[&str]) {
    let h: Vec<&str> = p[0].split(' ').collect();
    let n: u64 = h[1].parse().unwrap();
    let (arg, amount) = (hex(h[2]), hex(h[3]));
    let mut pb = fill(n * 32, 0x240);
    pb[0x16F..0x16F + 4 * 0x1B].fill(0);
    let items: Vec<Vec<u32>> =
        if p[1] == "-" { vec![] } else { p[1].split(' ').map(|s| s.split(':').map(hex).collect()).collect() };
    // the six item blocks start clear: the digest covers all of them
    put(m, ITEMS, &[0; 0x600]);
    for (i, it) in items.iter().enumerate() {
        let o = ITEMS + 0x100 * i as u32;
        let mut b = fill(n * 32 + 1 + i as u64, 0x100);
        b[0x47 + 0x43..0x47 + 0x45].copy_from_slice(&(it[1] as u16).to_le_bytes());
        b[0x47 + 0x45..0x47 + 0x47].copy_from_slice(&(it[2] as u16).to_le_bytes());
        b[0x47 + 0x2C..0x47 + 0x2E].copy_from_slice(&(it[3] as u16).to_le_bytes());
        put(m, o, &b);
        let s = 0x16F + 4 * it[0] as usize;
        pb[s..s + 4].copy_from_slice(&o.to_le_bytes());
    }
    put(m, PB, &pb);
    m.w32(PLAYER, PB);
    let mut w = Wear::default();
    let has = wears_enchantment(m, arg);
    wear_enchanted(m, &mut w, arg, amount);
    let calls = if w.0.is_empty() { "-".to_string() } else { w.0.join(" ; ") };
    assert_eq!(format!("{has:x} {calls}"), p[2], "{}", p.join(" | "));
    assert_eq!(digest(m, ITEMS, 0x600), p[3], "{}", p.join(" | "));
}

fn cond_case(m: &mut Machine, p: &[&str]) {
    let h: Vec<u32> = p[0].split(' ').skip(2).map(hex).collect();
    let n: u64 = p[0].split(' ').nth(1).unwrap().parse().unwrap();
    let (kind, month, a, b) = (h[0], h[1], h[2], h[3]);
    m.w32(0x19_5B38, month);
    m.w8(0x19_5F24, a as u8);
    m.w8(0x19_5F25, b as u8);
    let cres: Vec<u32> = if p[1] == "-" { vec![] } else { p[1].split(' ').map(hex).collect() };
    let mut dist: Vec<u32> = if p[2] == "-" { vec![] } else { p[2].split(' ').map(hex).collect() };
    dist.reverse();
    m.w32(0x19_5B14, cres.len() as u32);
    put(m, PO2, &fill(n * 32 + 20, 0x100));
    m.w32(PLAYER_OBJECT, PO2);
    for (i, &c) in cres.iter().enumerate() {
        let o = CRE + 0x100 * i as u32;
        put(m, o, &fill(n * 32 + 21 + i as u64, 0x100));
        m.w8(o + 0x47 + 0x43, c as u8);
        m.w32(0x19_0504 + 4 * i as u32, o);
    }
    let mut calls = Vec::new();
    let got = condition(m, kind, &mut |_, px, pz, ox, oz| {
        calls.push(format!("Z {px:x} {pz:x} {ox:x} {oz:x}"));
        dist.pop().unwrap_or(0) as i32
    });
    let calls = if calls.is_empty() { "-".to_string() } else { calls.join(" ; ") };
    assert_eq!(format!("{got:x} {calls}"), p[3], "{}", p.join(" | "));
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn digest(m: &Machine, at: u32, n: usize) -> String {
    format!("{:08x}", fnv(&m.mem[at as usize..at as usize + n]))
}

fn calls(r: &Rec) -> String {
    if r.0.is_empty() { "-".into() } else { r.0.join(" ; ") }
}

fn tick(m: &mut Machine, p: &[&str]) {
    let h: Vec<&str> = p[0].split(' ').collect();
    let n: u64 = h[1].parse().unwrap();
    let o: Vec<u32> = p[1].split(' ').map(hex).collect();
    let mut rec = fill(n * 4, 0x30);
    let mut pb = fill(n * 4 + 1, 0x240);
    let mut vo = fill(n * 4 + 2, 0x100);
    rec[0] = o[0] as u8;
    rec[0x17..0x19].copy_from_slice(&(o[1] as u16).to_le_bytes());
    rec[0x1B..0x1D].copy_from_slice(&(o[2] as u16).to_le_bytes());
    rec[0x1D..0x1F].copy_from_slice(&(o[3] as u16).to_le_bytes());
    let a: Vec<u32> = p[2].split(' ').map(hex).collect();
    for i in 0..8 {
        pb[0x20 + 2 * i..0x22 + 2 * i].copy_from_slice(&(a[i] as u16).to_le_bytes());
    }
    vo[0x47 + 0x8D..0x47 + 0x8F].copy_from_slice(&(a[8] as u16).to_le_bytes());
    vo[0x47 + 0x8F..0x47 + 0x91].copy_from_slice(&(a[9] as u16).to_le_bytes());
    pb[0x16F..0x16F + 4 * 0x1B].fill(0);
    vo[0x37..0x47].fill(0);
    vo[0xC3..0xC5].copy_from_slice(&(hex(h[4]) as u16).to_le_bytes());
    put(m, REC, &rec);
    put(m, PB, &pb);
    put(m, VOBJ, &vo);
    m.w32(PLAYER, PB);
    m.w32(VICTIM, VOBJ);
    m.w8(0x19_6290, 0);
    m.w8(0x19_628D, 0);
    m.w8(0x19_70C4, 0);
    m.w32(SEED, hex(h[2]));
    let a: Vec<u32> = h[3].split('.').map(hex).collect();
    let mut r = TickRec { dmg: common::DmgAnswers { guards: a[0], infected: a[1] }, ..Default::default() };
    let res = daily_tick(m, &mut r, REC).expect("the vectors' ticks return");
    let log = if r.calls.is_empty() { "-".to_string() } else { r.calls.join(" ; ") };
    assert_eq!(log, p[3], "{}", p.join(" | "));
    let got = format!(
        "{res:x} {} {} {} {:x} {:x}",
        digest(m, REC, 0x30),
        digest(m, PB, 0x240),
        digest(m, VOBJ, 0x100),
        m.r8(0x19_6290),
        m.r32(SEED)
    );
    assert_eq!(got, p[4], "{}", p.join(" | "));
}

fn tree(m: &mut Machine, p: &[&str]) {
    let h: Vec<&str> = p[0].split(' ').collect();
    let n: u64 = h[1].parse().unwrap();
    let element = hex(h[2]);
    let mut last: std::collections::HashMap<i32, u32> = Default::default();
    let objs: Vec<(i32, u8, u8, &str)> = p[1]
        .split(' ')
        .map(|s| {
            let f: Vec<&str> = s.split(':').collect();
            (f[0].parse().unwrap(), hex(f[1]) as u8, hex(f[2]) as u8, f[3])
        })
        .collect();
    for (i, &(_, kind, number, pairs)) in objs.iter().enumerate() {
        let o = TREE + 0x100 * i as u32;
        let mut b = fill(n * 16 + i as u64, 0x100);
        b[0] = kind;
        for k in [0x37, 0x3B, 0x3F, 0x43] {
            b[k..k + 4].fill(0);
        }
        b[0x47] = number;
        if kind == 2 {
            let mut ps: Vec<(u16, u16)> = if pairs == "-" {
                vec![]
            } else {
                pairs
                    .split(',')
                    .map(|q| {
                        let (t, a) = q.split_once('.').unwrap();
                        (hex(t) as u16, hex(a) as u16)
                    })
                    .collect()
            };
            if ps.len() < 10 {
                ps.push((0xFFFF, 0xFFFF));
            }
            for (j, (t, a)) in ps.iter().enumerate() {
                b[0x8A + 4 * j..0x8C + 4 * j].copy_from_slice(&t.to_le_bytes());
                b[0x8C + 4 * j..0x8E + 4 * j].copy_from_slice(&a.to_le_bytes());
            }
        }
        put(m, o, &b);
    }
    for (i, &(parent, ..)) in objs.iter().enumerate() {
        if parent < 0 {
            continue;
        }
        let (o, po) = (TREE + 0x100 * i as u32, TREE + 0x100 * parent as u32);
        m.w32(o + 0x43, po);
        if let Some(&prev) = last.get(&parent) {
            m.w32(prev + 0x37, o);
            m.w32(o + 0x3B, prev);
        } else {
            m.w32(po + 0x3F, o);
        }
        last.insert(parent, o);
    }
    put(m, PB, &fill(n * 16 + 15, 0x240));
    m.w32(PLAYER_OBJECT, TREE);
    m.w32(PLAYER, PB);
    let were = is_werebeast(m) as u32;
    let res = resistance(m, element);
    assert_eq!(format!("{were:x} {res:x} {:x}", m.r32(0x19_5B84)), p[2], "{}", p.join(" | "));
}

fn session(img: &daggerfall::exe::Image) -> Machine {
    let mut m = daggerfall::boot::boot(img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    object::init(&mut m).unwrap();
    m
}

fn size(c: &str) -> u32 {
    match &c[..1] {
        "d" => 0x2F,
        "c" => 0x4A,
        "b" => 0x80,
        "s" | "h" => 0x59,
        "e" => 0x6B,
        _ => 0x20,
    }
}

/// One curse case; false where the original faulted (a fresh session
/// follows).
static FAULTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn curse(m: &mut Machine, p: &[&str]) -> bool {
    let h: Vec<&str> = p[0].split(' ').collect();
    let n: u64 = h[1].parse().unwrap();
    let (op, arg) = (h[3], hex(h[4]));
    let o: Vec<u32> = p[1].split(' ').map(hex).collect();
    let world = m.r32(object::WORLD);
    assert_eq!(world, o[6], "world root moved: {}", p.join(" | "));
    let po = object::create_child(m, world, 0, 0x300).unwrap();
    let blk = po + 0x47;
    let mut pb = fill(n * 8, 0x300);
    pb[0x81] = o[0] as u8;
    pb[0x43] = o[1] as u8;
    pb[0x1F3..0x1F7].copy_from_slice(&o[2].to_le_bytes());
    pb[0x6C..0x6E].copy_from_slice(&(o[3] as u16).to_le_bytes());
    pb[0x16F..0x16F + 4 * 0x1B].fill(0);
    // the attribute values are not in the line: the generator drew them
    // from its own random stream after the overrides above, so they come
    // from the next line field
    let attrs: Vec<u32> = p[2].split(' ').map(hex).collect();
    for i in 0..8 {
        pb[0x20 + 2 * i..0x22 + 2 * i].copy_from_slice(&(attrs[i] as u16).to_le_bytes());
        pb[0x30 + 2 * i..0x32 + 2 * i].copy_from_slice(&(attrs[8 + i] as u16).to_le_bytes());
    }
    put(m, blk, &pb);
    m.w32(PLAYER_OBJECT, po);
    m.w32(PLAYER, blk);
    m.w32(VICTIM, po);
    m.w32(CLASS, CLS);
    put(m, CLS, &fill(n * 8 + 1, 0x60));
    m.w32(0x19_5B04, SPB);
    let mut spb = fill(n * 8 + 2, 0x80 * 0x59);
    let k = o[5] as usize;
    spb[k * 0x59 + 0x2F] = 1;
    spb[k * 0x59 + 0x49] = 0x5C;
    for (j, &sid) in PLANTS.iter().enumerate() {
        spb[(0x40 + j) * 0x59 + 0x2F] = 1;
        spb[(0x40 + j) * 0x59 + 0x49] = sid;
    }
    for j in 0..0x80 {
        spb[j * 0x59 + 0x50] = 0;
    }
    put(m, SPB, &spb);
    m.w32(0x19_6A30, o[7]);
    m.w8(0x19_6268, o[8] as u8);
    m.w8(0x19_6294, (n % 3) as u8);
    put(m, OTHER, &fill(n * 8 + 7, 0x60));
    m.w32(0x19_5BF4, o[4]);
    m.mem[MC.0..MC.0 + MC.1].fill(0);
    m.mem[0x1A_A460..0x1A_A460 + 0xD8].fill(0);
    let mut book = 0;
    let mut worn = Vec::new();
    let mut made = Vec::new();
    let kids: Vec<&str> = if p[3] == "-" { vec![] } else { p[3].split(' ').collect() };
    for (j, c) in kids.iter().enumerate() {
        let sz = size(c);
        let parent = if c.starts_with('s') && book != 0 { book } else { po };
        let ob = object::create_child(m, parent, 0, sz).unwrap();
        made.push(ob);
        put(m, ob + 0x47, &fill(n * 8 + 3 + j as u64 * 100, sz as usize));
        match &c[..1] {
            "d" => {
                m.w8(ob, 0xB);
                m.w8(ob + 0x47, hex(&c[1..]) as u8);
            }
            "c" => m.w8(ob, 0x1C),
            "b" => {
                m.w8(ob, 2);
                m.w16(ob + 0x67, 0x1B);
                m.w16(ob + 0x69, 0);
                book = ob;
            }
            "s" => {
                let f: Vec<&str> = c[1..].split('.').collect();
                let ln: u32 = f[1].parse().unwrap();
                m.w8(ob, 9);
                m.w8(ob + 0x90, hex(f[0]) as u8);
                m.w8(ob + 0x76 + ln, 0);
                m.w8(ob + 0x77 + ln, if f[2] == "1" { 0x24 } else { 0x41 });
            }
            "e" => {
                let f: Vec<u32> = c[1..].split('.').map(hex).collect();
                m.w8(ob, 2);
                m.w16(ob + 0x67, f[1] as u16);
                m.w16(ob + 0x69, f[2] as u16);
                m.w16(ob + 0x8A, f[3] as u16);
                m.w16(ob + 0x8C, f[4] as u16);
                m.w16(ob + 0x8E, 0xFFFF);
                m.w32(blk + 0x16F + 4 * f[0], ob);
                worn.push(ob);
            }
            "h" => {
                // a held spell already on (kind 9, C8h + slot, its id)
                let f: Vec<u32> = c[1..].split('.').map(hex).collect();
                m.w8(ob, 9);
                m.w8(ob + 0x8F, 0xC8 + f[0] as u8);
                m.w8(ob + 0x90, f[1] as u8);
            }
            "a" => m.w8(ob, 0xA),
            _ => m.w8(ob, 0x1D),
        }
    }
    // the faction tree 191DA searches, every node carrying the clan
    common::faction_tree(m, p[4]);
    for i in 0..=p[4].matches(';').count() as u32 {
        m.w16(common::FACTREE_BASE + i * common::FACTREE_SIZE + 0x23, o[11] as u16);
    }
    m.w32(SEED, hex(h[2]));
    // the aimed lines end with the cures' stale words (record, saved
    // class, disease per call, '.'-joined)
    let stale = p.last().and_then(|f| f.strip_prefix("stale ")).map(|f| {
        f.split(' ')
            .filter(|t| *t != "-")
            .map(|t| {
                let v: Vec<u32> = t.split('.').map(hex).collect();
                [v[0], v[1], v[2]]
            })
            .collect::<std::collections::VecDeque<_>>()
    });
    // the held spells' lines end with the effect runtime's state:
    // 'held STALE GUARDS.INFECTED sight:.. way:.. col:.. met:.. I=RECORD..'
    let held = p.last().and_then(|f| f.strip_prefix("held ")).map(|f| {
        let w: Vec<&str> = f.split(' ').collect();
        let (g, i) = w[1].split_once('.').unwrap();
        let ans: std::collections::HashMap<&str, &str> = w[2..6].iter().filter_map(|kv| kv.split_once(':')).collect();
        for rec in &w[6..] {
            // '@dOFF:V': a dword of the player's block set (the change of
            // shape's clock)
            if let Some(pk) = rec.strip_prefix("@d") {
                let (off, v) = pk.split_once(':').unwrap();
                m.w32(blk + hex(off), hex(v));
                continue;
            }
            // '@kJ+OFF:V': a byte relative to child J, once all are made
            if let Some(pk) = rec.strip_prefix("@k") {
                let (at, v) = pk.split_once(':').unwrap();
                let (j, off) = at.split_once('+').unwrap();
                m.w8(made[j.parse::<usize>().unwrap()] + hex(off), hex(v) as u8);
                continue;
            }
            // '@aADDR:V': a byte at an address, set at the same point
            // (block 5: where the own-record landing reads its flags)
            if let Some(pk) = rec.strip_prefix("@a") {
                let (at, v) = pk.split_once(':').unwrap();
                m.w8(hex(at), hex(v) as u8);
                continue;
            }
            let (i, b) = rec.split_once('=').unwrap();
            let at = SPB as usize + 0x59 * i.parse::<usize>().unwrap();
            for k in 0..b.len() / 2 {
                m.mem[at + k] = u8::from_str_radix(&b[2 * k..2 * k + 2], 16).unwrap();
            }
        }
        put(m, HELD_LISTEN, &fill(n * 8 + 6, 0x40));
        m.mem[HELD_NAMES as usize..HELD_NAMES as usize + 0x400].fill(0);
        m.w32(0x19_5AA4, HELD_LISTEN);
        m.w32(0x19_5C44, HELD_NAMES);
        m.w32(0x19_5B14, 0);
        Held {
            dmg: common::DmgAnswers { guards: hex(g), infected: hex(i) },
            ans: MissileAnswers::new(&ans, HELD_NAMES),
            stale: hex(w[0]),
        }
    });
    let mut r = Rec(Vec::new(), o[9], o[10], Vec::new(), stale, held);
    if std::env::var_os("DD_DEBUG").is_some() {
        eprintln!("{}", p[0]);
    }
    // one guard around the case: a fault inside any of its calls is the
    // original's stop (Machine::stopped: later writes undone, no calls)
    let ok = common::run(m, |m| {
    let mut ok = Some(());
    if op == "were" || op == "werecure" {
        ok = ok.and_then(|_| become_werebeast(m, arg));
    }
    if op == "curew" || op == "werecure" {
        // guarded: a stale record or object can point anywhere
        ok = ok.and_then(|_| m.guard(|m| cure_werebeast(m, &mut r)).flatten());
    }
    if op == "vampcure" {
        ok = become_vampire(m, &mut r);
    }
    if op == "curev" || op == "vampcure" {
        ok = ok.and_then(|_| m.guard(|m| cure_vampire(m, &mut r)).flatten());
    }
    if op == "hold" {
        ok = curse_takes_hold(m, &mut r);
    }
    if op == "vamp" {
        ok = become_vampire(m, &mut r);
    }
    if op == "skoff" {
        ok = skill_bonuses_off(m, &mut r);
    }
    if op == "skon" {
        ok = skill_bonuses_on(m, &mut r);
    }
    if op == "cured" {
        ok = cure_diseases(m, &mut r, po, blk);
    }
    if op == "curedo" {
        ok = cure_diseases(m, &mut r, po, OTHER);
    }
    ok
    });
    if p[5] == "hang" || p[5] == "garbage" || (p[5] == "fault" && !m.latched()) {
        // garbage: a held spell's type outside the cost formulas or past
        // the appliers' table - the original runs on through unrelated
        // code, the port gives None (as tests/effect); a hang or a
        // modelled stop: the result only
        assert_eq!((ok, m.exit_code), (None, None), "{}", p.join(" | "));
        return false;
    }
    if p[5] == "fault" {
        // the calls and state at the original's faulting instruction (no
        // tree shape, no 8DA91 after it)
        assert_eq!((ok, m.exit_code), (None, None), "{}", p.join(" | "));
        assert_eq!(calls(&r), p[6], "calls: {}", p.join(" | "));
        let mut seen = m.mem[blk as usize..blk as usize + 0x300].to_vec();
        seen.extend_from_slice(&m.mem[0x1A_A460..0x1A_A460 + 0xD8]);
        for &o in &worn {
            seen.extend_from_slice(&m.mem[o as usize..o as usize + 0xB2]);
        }
        let top = m.dpmi_top;
        let got = format!(
            "{:08x} {} {} {:08x} {top:x} {:x} {} {:x} {:x}",
            fnv(&seen),
            digest(m, CLS, 0x60),
            digest(m, MC.0 as u32, MC.1),
            fnv(&m.mem[0x100_0000..top as usize]),
            m.r8(0x19_40D8),
            digest(m, OTHER, 0x60),
            m.r8(0x19_6294),
            m.r32(SEED)
        );
        assert_eq!(got, p[7], "state at the fault: {}", p.join(" | "));
        assert_eq!(common::time_digest(&r.3), p[8], "time passing: {}", p.join(" | "));
        FAULTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        return false;
    }
    if p[5] == "exit" {
        // a stale object handed to 8DA91: the bad-pointer box ends the game
        assert_eq!((ok, m.exit_code), (None, Some(10)), "{}", p.join(" | "));
        if let Some(msg) = m.unhooked_fatal.take() {
            r.0.push(format!("E {msg:x}"));
        }
        assert_eq!(calls(&r), p[6], "{}", p.join(" | "));
        return false;
    }
    if let Some(q) = &r.4 {
        assert!(q.is_empty(), "the port made fewer cure calls than the original: {}", p.join(" | "));
    }
    assert_eq!(ok, Some(()), "{}", p.join(" | "));
    assert_eq!(calls(&r), p[5], "{}", p.join(" | "));
    let shape = subtree(m, po);
    let shape = if shape.is_empty() { "-".to_string() } else { shape.join(" ") };
    assert_eq!(shape, p[6], "tree shape: {}", p.join(" | "));
    // the block, 94E25's record and the equipped items (their conditions)
    let mut seen = m.mem[blk as usize..blk as usize + 0x300].to_vec();
    seen.extend_from_slice(&m.mem[0x1A_A460..0x1A_A460 + 0xD8]);
    for &o in &worn {
        seen.extend_from_slice(&m.mem[o as usize..o as usize + 0xB2]);
    }
    let block = format!("{:08x}", fnv(&seen));
    object::delete_tree(m, po).unwrap();
    let top = m.dpmi_top;
    let got = format!(
        "{block} {} {} {:08x} {top:x} {:x} {} {:x} {:x}",
        digest(m, CLS, 0x60),
        digest(m, MC.0 as u32, MC.1),
        fnv(&m.mem[0x100_0000..top as usize]),
        m.r8(0x19_40D8),
        digest(m, OTHER, 0x60),
        m.r8(0x19_6294),
        m.r32(SEED)
    );
    assert_eq!(common::time_digest(&r.3), p[8], "time passing: {}", p.join(" | "));
    if got != p[7] {
        std::fs::write("scratch/port_arena.bin", &m.mem[0x100_0000..top as usize]).unwrap();
    }
    assert_eq!(got, p[7], "{}", p.join(" | "));
    true
}

/// gen_diseaseday.subtree: pre-order kinds and record bytes under `o`.
fn subtree(m: &Machine, o: u32) -> Vec<String> {
    let mut out = Vec::new();
    let mut c = m.r32(o + 0x3F);
    while c != 0 {
        out.push(format!("{:x}.{:x}", m.r8(c), m.r8(c + 0x47)));
        out.extend(subtree(m, c));
        c = m.r32(c + 0x37);
    }
    out
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = Machine::new(&img);
    let mut s = session(&img);
    let mut cases = 0;
    for line in common::vectors("diseaseday.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        match &line[..4] {
            "tick" => tick(&mut m, &p),
            "tree" => tree(&mut m, &p),
            "wear" => wear_case(&mut m, &p),
            "cond" => cond_case(&mut m, &p),
            _ => {
                // every curse case from the session as set up (the
                // generator's leakcheck.fresh)
                common::fresh_case(&mut s);
                if !curse(&mut s, &p) {
                    s = session(&img);
                }
            }
        }
        cases += 1;
    }
    assert_eq!(cases, 8100);
    let f = FAULTS.load(std::sync::atomic::Ordering::Relaxed);
    eprintln!("fault lines compared: {f}");
    assert!(f > 0, "no fault line latched");
}

/// gen_diseasespell's lines (gen_diseaseday's block 3): the equipment off
/// and back on with held spells started for real, each on a fresh session.
#[test]
fn held_spells() {
    let Some(img) = common::image() else { return };
    let mut cases = 0;
    for line in common::vectors("diseasespell.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        assert!(p.last().unwrap().starts_with("held "), "{line}");
        let mut s = session(&img);
        curse(&mut s, &p);
        cases += 1;
    }
    assert_eq!(cases, 360);
}
