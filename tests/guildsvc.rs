//! guilds.c's services and daedra.c's summoning against the original
//! (harness/gen_guildsvc.py), on a pool-backed world.
use daggerfall::guildsvc::*;
use daggerfall::itemgen::NoItemHooks;
use daggerfall::machine::Machine;
mod common;
use common::{CONTAINERS, PLAYER, PLAYER_OBJECT, PoolWorld, hex};

const SHOPR: u32 = 0x30_0000;
const FT: u32 = 0x30_1000;
const BUFS: u32 = 0x30_2000;
const SPELLS: u32 = 0x30_3000;
const LIST: u32 = 0x30_4000;
const CRE: u32 = 0x30_9000;
const PLAIN: [(u32, usize); 6] =
    [(SHOPR, 0x40), (FT, 0x1000), (BUFS, 0x400), (SPELLS, 0x800), (LIST + 20000, 0x40), (CRE, 0x280)];

struct Rec {
    log: Vec<String>,
    choice: u32,
    img: u32,
    ans: u32,
    amt: u32,
    cnt: u32,
    cre: u32,
}

impl ServiceHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let mut s = format!("{addr:x}");
        for a in args {
            s += &format!(" {a:x}");
        }
        let ret = match addr {
            0x3_F09F => {
                if args[1] == 5 {
                    m.w8(0x19_6271, self.ans as u8);
                }
                None
            }
            0x7_110F => Some(self.choice),
            0x6_CB53 => Some(self.img),
            0x7_DE82 => {
                m.w32(0x19_5B8C, self.amt);
                None
            }
            0x8_E3F7 => {
                m.w8(0x1A_41F3, self.cnt as u8);
                None
            }
            0x6_3495 => Some(self.cre),
            0x12_B136 => {
                // the input event taken (gen_guildsvc's stub)
                m.w8(0x12_AC00, 0);
                None
            }
            _ => None,
        };
        if let Some(v) = ret {
            s += &format!(" {v:x}");
        }
        // no calls after the original's faulting instruction
        common::log(m, &mut self.log, s);
        ret.unwrap_or(0)
    }
}

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
}

/// The setup tokens: scalars, lists ('.'-joined) and repeated records.
struct Setup {
    one: std::collections::HashMap<String, u32>,
    many: std::collections::HashMap<String, Vec<Vec<u32>>>,
}

impl Setup {
    fn parse(s: &str) -> Setup {
        let mut one = std::collections::HashMap::new();
        let mut many: std::collections::HashMap<String, Vec<Vec<u32>>> = std::collections::HashMap::new();
        for kv in s.split(' ') {
            let (k, v) = kv.split_once('=').unwrap();
            match k {
                "f" | "mb" | "d" | "b" | "x" | "at" | "names" | "sk" | "eff" => {
                    let items = if v == "-" { vec![] } else { v.split('.').map(hex).collect() };
                    many.entry(k.to_string()).or_default().push(items);
                }
                _ => {
                    one.insert(k.to_string(), hex(v));
                }
            }
        }
        Setup { one, many }
    }
    fn get(&self, k: &str) -> u32 {
        self.one[k]
    }
    fn list(&self, k: &str) -> Vec<u32> {
        self.many.get(k).map(|v| v[0].clone()).unwrap_or_default()
    }
    fn records(&self, k: &str) -> Vec<Vec<u32>> {
        self.many.get(k).cloned().unwrap_or_default()
    }
}

/// gen_guildsvc.setup.
fn setup(pw: &mut PoolWorld, n: u64, s: &Setup) -> u32 {
    pw.restore();
    let world = pw.m.r32(common::WORLD);
    let po = pw.child(world, 0x300);
    for k in 0..4 {
        let c = pw.child(world, 0x10);
        pw.m.w32(CONTAINERS + 4 * k, c);
    }
    let m = &mut pw.m;
    m.w32(PLAYER_OBJECT, po);
    let p = po + 0x47;
    m.w32(PLAYER, p);
    put(m, p, &common::fill(n * 16 + 1, 0x300));
    put(m, p + 0x16F, &[0; 27 * 4]);
    if let Some(&v) = s.one.get("b43") {
        // gen_guildsvc's aim block: the player's +43h (the item window
        // opens at most 8)
        m.w8(p + 0x43, v as u8);
    }
    for (k, v) in s.list("at").iter().enumerate() {
        m.w16(p + 0x20 + 2 * k as u32, *v as u16);
    }
    for (k, v) in s.list("sk").iter().enumerate() {
        m.w16(p + 0x9D + 6 * k as u32, *v as u16);
    }
    for (off, size, key) in [
        (0x81, 1, "lvl"),
        (0x74, 4, "k74"),
        (0x1F3, 4, "cur"),
        (0x7C, 2, "f7c"),
        (0x7E, 2, "f7e"),
        (0x8D, 2, "v8d"),
        (0x8F, 2, "v8f"),
        (0x85, 4, "gold"),
        (0x21F, 1, "i21f"),
        (0x222, 1, "i222"),
        (0x89, 4, "v89"),
    ] {
        let v = s.get(key);
        match size {
            1 => m.w8(p + off, v as u8),
            2 => m.w16(p + off, v as u16),
            _ => m.w32(p + off, v),
        }
    }
    let mut blocks = Vec::new();
    for r in s.records("mb") {
        let o = pw.child(po, 0xD);
        let m = &mut pw.m;
        m.w8(o, 0xA);
        m.w16(o + 0x15, 3);
        let b = o + 0x47;
        m.w8(b, r[2] as u8);
        m.w8(b + 2, r[0] as u8);
        m.w16(b + 3, r[1] as u16);
        m.w32(b + 5, r[3]);
        m.w32(b + 9, r[4]);
        blocks.push(b);
    }
    for (i, r) in s.records("d").iter().enumerate() {
        let o = pw.child(po, 0x40);
        let m = &mut pw.m;
        m.w8(o, 0xB);
        m.w16(o + 0x15, r[1] as u16);
        put(m, o + 0x47, &common::fill(n * 16 + 8 + i as u64, 0x40));
        m.w8(o + 0x47, r[0] as u8);
    }
    for r in s.records("b") {
        let o = pw.child(po, 7);
        let m = &mut pw.m;
        m.w8(o, 0x1E);
        m.w8(o + 0x47, r[0] as u8);
        m.w8(o + 0x48, r[1] as u8);
        m.w32(o + 0x49, r[2]);
    }
    if s.get("book") != 0 {
        pw.item(&mut NoItemHooks, po, 0x1B, 0);
    }
    for r in s.records("x") {
        let kind = r[0];
        let q = pw.child(world, 0x10);
        pw.m.w8(q, kind as u8);
        let x = pw.child(q, 0x10);
        pw.m.w8(x, if kind == 0xB { 0xB } else { 9 });
    }
    let npc = pw.child(world, 0x60);
    let m = &mut pw.m;
    m.w8(npc + 0x26, s.get("n26") as u8);
    m.w16(npc + 0x47, s.get("svc") as u16);
    for (a, size) in PLAIN {
        m.mem[a as usize..a as usize + size].fill(0);
    }
    put(m, SHOPR, &common::fill(n * 16 + 4, 0x40));
    m.w16(SHOPR + 0x12, s.get("fid") as u16);
    m.w32(SHOPR + 0x14, s.get("seed"));
    m.w8(SHOPR + 0x19, s.get("q") as u8);
    m.w32(0x19_5A9C, SHOPR);
    let recs = s.records("f");
    put(m, FT, &common::fill(n * 16 + 5, 0x5C * recs.len().max(1)));
    let mut last: std::collections::HashMap<u32, u32> = std::collections::HashMap::new();
    for (i, r) in recs.iter().enumerate() {
        let a = FT + 0x5C * i as u32;
        m.w8(a, r[3] as u8);
        m.w8(a + 1, r[4] as u8);
        m.w16(a + 0x1D, r[1] as u16);
        m.w16(a + 0x21, r[0] as u16);
        m.w16(a + 0x25, r[2] as u16);
        for k in 0..3 {
            let e = r[6 + k as usize];
            m.w32(a + 0x44 + 4 * k, if e == 0xFF { 0 } else { FT + 0x5C * e });
        }
        m.w32(a + 0x50, 0);
        m.w32(a + 0x54, 0);
        let par = if r[5] == 0xFF { 0 } else { FT + 0x5C * r[5] };
        m.w32(a + 0x58, par);
        if let Some(&prev) = last.get(&par) {
            m.w32(prev + 0x50, a);
        } else if par != 0 {
            m.w32(par + 0x54, a);
        }
        last.insert(par, a);
    }
    m.w32(0x19_672C, if recs.is_empty() { 0 } else { FT });
    put(m, BUFS, &common::fill(n * 16 + 6, 0x400));
    m.w16(BUFS + 4, s.get("fl4") as u16);
    m.w8(BUFS + 0x100, s.get("fl8") as u8);
    m.w8(BUFS + 0x310, 0);
    m.w32(0x19_5BEC, BUFS);
    m.w32(0x19_5BF8, BUFS + 0x100);
    m.w32(0x19_5AA4, BUFS + 0x200);
    m.w32(0x19_5BDC, BUFS + 0x300);
    m.w32(0x19_5BF4, s.get("clock"));
    m.w8(0x19_6268, s.get("rg") as u8);
    m.w8(0x1A_4A1D, s.get("asked") as u8);
    m.w32(0x17_88DF, s.get("fac"));
    m.w8(0x19_627B, s.get("clim") as u8);
    let kind = m.r8(0x17_9D74 + s.get("clim")) as u32;
    m.w8(0x19_5E2A + kind, s.get("cv") as u8);
    put(m, 0x19_17E4, b"c:\\dagger\\arena2\\\0");
    put(m, 0x19_1834, b"d:\\dagger\\arena2\\\0");
    m.w16(0x18_F092 + 0x50 * s.get("rg"), s.get("pf") as u16);
    put(m, SPELLS, &common::fill(n * 16 + 7, 0x800));
    let names = s.list("names");
    for (k, c) in names.iter().enumerate() {
        m.w8(SPELLS + 0x59 * k as u32 + 0x2F, *c as u8);
    }
    for (k, eff) in s.list("eff").iter().enumerate() {
        let k = k as u32;
        m.w16(SPELLS + 0x59 * (k / 3) + 2 * (k % 3), *eff as u16);
        if k % 3 == 0 {
            m.w8(SPELLS + 0x59 * (k / 3) + 7, 0);
        }
    }
    m.w32(0x19_5B04, SPELLS);
    m.w32(0x19_5D98, names.len() as u32);
    m.w32(0x19_5C44, LIST);
    m.mem[0x18_8A40..0x18_8AD0].fill(0);
    let fid = s.get("fid");
    let f = recs.iter().position(|r| r[0] == fid).map_or(0, |i| FT + 0x5C * i as u32);
    m.w32(0x19_671C, f);
    m.w32(0x1A_4A14, blocks.first().copied().unwrap_or(0));
    m.w32(0x19_5B50, npc);
    m.w8(CRE + 0x200, s.get("rw") as u8);
    let at = blessed(m, s.get("rw"), s.get("rg"));
    m.w16(at, s.get("rv") as u16);
    m.w32(daggerfall::random::SEED, s.get("rs"));
    npc
}

/// gen_guildsvc.blessed.
fn blessed(m: &Machine, what: u32, region: u32) -> u32 {
    let p = m.r32(PLAYER);
    if what == 0xFF {
        0x18_F08E + region * 0x50
    } else if what & 0x80 == 0 {
        p + what * 6 + 0x9D
    } else {
        p + (what & 0x7F) * 2 + 0x20
    }
}

fn digests(pw: &PoolWorld) -> String {
    let m = &pw.m;
    let plain: Vec<u8> = PLAIN.iter().flat_map(|&(a, n)| m.mem[a as usize..a as usize + n].to_vec()).collect();
    format!("{:08x} {}", common::fnv(&plain), pw.digests())
}

#[test]
fn matches_original() {
    let Some(mut pw) = PoolWorld::new() else { return };
    let mut cases = 0;
    let mut ops = std::collections::HashMap::new();
    for line in common::vectors("guildsvc.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let h: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = h[1].parse().unwrap();
        let s = Setup::parse(p[1]);
        let npc = setup(&mut pw, n, &s);
        let mut hk = Rec {
            log: Vec::new(),
            choice: s.get("choice"),
            img: s.get("img"),
            ans: s.get("ans"),
            amt: s.get("amt"),
            cnt: s.get("cnt"),
            cre: s.get("cre"),
        };
        let m = &mut pw.m;
        let (arg, join) = (hex(h[2]), hex(h[3]));
        // one guard around the call (common::run): a fault inside any
        // nested guard stops the run, as the original stops at its fault
        let res = common::run(m, |m| match h[0] {
            "d" | "g" => services(m, &mut hk, npc).map(|_| None),
            "p" => shop(m, &mut hk).map(|_| None),
            "r" => Some(Some(raise(m, CRE + 0x200, arg))),
            "s" => standing(m, &mut hk, arg, join).map(|_| None),
            "o" => spells_offered(m, &mut hk).map(Some),
            "m" => summon(m, &mut hk, npc).map(|_| None),
            "c" => cure(m, &mut hk).map(|_| None),
            "b" => bless(m, &mut hk).map(|_| None),
            "h" => heal(m, &mut hk).map(|_| None),
            "n" => donate(m, &mut hk).map(|_| None),
            "x" => blessing_ends(m).map(|_| None),
            "k" => Some(Some(brotherhood_here(m))),
            o => panic!("{o}"),
        });
        let res: Option<Option<u32>> = res;
        let r: Vec<&str> = p[3].splitn(2, ' ').collect();
        if r[0] == "hang" {
            // the original ran out of its budget: the result only
            assert!(res.is_none(), "the original hangs: {line}");
        } else if r[0] == "fault" {
            // compared like an ok line up to the faulting access: the calls
            // made before it and the state at it (HARNESS.md)
            assert!(res.is_none(), "the original faults: {line}");
            assert!(pw.m.latched(), "a None that isn't a latched fault: {line:.200}");
            assert_eq!(pw.m.exit_code, None, "the port ended the game where the original faulted");
            let calls = if hk.log.is_empty() { "-".to_string() } else { hk.log.join(" ; ") };
            assert_eq!(calls, p[2], "{line}");
            assert_eq!(digests(&pw), r[1], "{line}");
        } else {
            let res = res.unwrap_or_else(|| panic!("the port fails: {line}"));
            let calls = if hk.log.is_empty() { "-".to_string() } else { hk.log.join(" ; ") };
            assert_eq!(calls, p[2], "{line}");
            let shown = res.map_or("-".to_string(), |v| format!("{v:x}"));
            assert_eq!(shown, r[0], "{line}");
            assert_eq!(digests(&pw), r[1], "{line}");
        }
        *ops.entry(h[0].to_string()).or_insert(0) += 1;
        cases += 1;
    }
    assert!(cases > 1650, "{cases}");
    assert!(ops.len() == 13, "{ops:?}");
}
