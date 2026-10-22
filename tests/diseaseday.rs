//! disease.c progression against the original (harness/gen_diseaseday.py).
use daggerfall::disease::*;
use daggerfall::machine::Machine;
use daggerfall::object;
use daggerfall::random::SEED;
mod common;
use common::{fill, fnv, hex};

const REC: u32 = 0x30_0000;
const PB: u32 = 0x30_1000;
const VOBJ: u32 = 0x30_2000;
const TREE: u32 = 0x31_0000;
const CLS: u32 = 0x32_0000;
const SPB: u32 = 0x33_0000;
const MC: (usize, usize) = (0x18_8A40, 0x90);

#[derive(Default)]
struct Rec(Vec<String>);

impl TickHooks for Rec {
    fn damage(&mut self, _: &mut Machine, obj: u32, amount: u32) {
        self.0.push(format!("D {obj:x} {amount:x}"));
    }
    fn fatigue(&mut self, _: &mut Machine, amount: u32) {
        self.0.push(format!("F {amount:x}"));
    }
    fn message(&mut self, _: &mut Machine, text: u32) {
        self.0.push(format!("M {text:x}"));
    }
}

impl CurseHooks for Rec {
    fn redraw(&mut self, _: &mut Machine) {
        self.0.push("R".into());
    }
    fn become_vampire(&mut self, _: &mut Machine) {
        self.0.push("V".into());
    }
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
    put(m, REC, &rec);
    put(m, PB, &pb);
    put(m, VOBJ, &vo);
    m.w32(PLAYER, PB);
    m.w32(VICTIM, VOBJ);
    m.w8(0x19_6290, 0);
    m.w32(SEED, hex(h[2]));
    let mut r = Rec::default();
    let res = daily_tick(m, &mut r, REC);
    assert_eq!(calls(&r), p[3], "{}", p.join(" | "));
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
        "s" => 0x59,
        _ => 0x20,
    }
}

/// One curse case; false where the original faulted (a fresh session
/// follows).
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
    put(m, SPB, &spb);
    m.w32(0x19_5BF4, o[4]);
    m.mem[MC.0..MC.0 + MC.1].fill(0);
    let mut book = 0;
    let kids: Vec<&str> = if p[3] == "-" { vec![] } else { p[3].split(' ').collect() };
    for (j, c) in kids.iter().enumerate() {
        let sz = size(c);
        let parent = if c.starts_with('s') && book != 0 { book } else { po };
        let ob = object::create_child(m, parent, 0, sz).unwrap();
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
            "a" => m.w8(ob, 0xA),
            _ => m.w8(ob, 0x1D),
        }
    }
    m.w32(SEED, hex(h[2]));
    let mut r = Rec::default();
    let mut ok = Some(());
    if op == "were" || op == "werecure" {
        ok = ok.and_then(|_| become_werebeast(m, arg));
    }
    if op == "curew" || op == "werecure" {
        ok = ok.and_then(|_| cure_werebeast(m, &mut r));
    }
    if op == "curev" {
        ok = cure_vampire(m, &mut r);
    }
    if op == "hold" {
        ok = curse_takes_hold(m, &mut r);
    }
    if p[4] == "fault" {
        assert_eq!(ok, None, "{}", p.join(" | "));
        return false;
    }
    assert_eq!(ok, Some(()), "{}", p.join(" | "));
    assert_eq!(calls(&r), p[4], "{}", p.join(" | "));
    let shape = subtree(m, po);
    let shape = if shape.is_empty() { "-".to_string() } else { shape.join(" ") };
    assert_eq!(shape, p[5], "tree shape: {}", p.join(" | "));
    let block = digest(m, blk, 0x300);
    object::delete_tree(m, po).unwrap();
    let top = m.dpmi_top;
    let got = format!(
        "{block} {} {} {:08x} {top:x} {:x}",
        digest(m, CLS, 0x60),
        digest(m, MC.0 as u32, MC.1),
        fnv(&m.mem[0x100_0000..top as usize]),
        m.r8(0x19_40D8)
    );
    assert_eq!(got, p[6], "{}", p.join(" | "));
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
    for line in include_str!("vectors/diseaseday.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        match &line[..4] {
            "tick" => tick(&mut m, &p),
            "tree" => tree(&mut m, &p),
            _ => {
                if !curse(&mut s, &p) {
                    s = session(&img);
                }
            }
        }
        cases += 1;
    }
    assert_eq!(cases, 5300);
}
