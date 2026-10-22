//! guilds.c against the original (harness/gen_guild.py).
use daggerfall::guild::*;
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
mod common;
use common::hex;

const REC: u32 = 0x30_0000;
const FAC: u32 = 0x30_2000;
const PO: u32 = 0x30_3000;
const OBJS: u32 = 0x30_4000;
const RSIZE: usize = 0x400;
const OSIZE: u32 = 0x60;
const GLOBALS: [(u32, usize); 5] = [(0x19_5AF4, 4), (0x19_0D20, 1), (0x19_0DDC, 2), (0x19_61F5, 16), (0x18_8A40, 0x90)];

struct Hooks {
    calls: Vec<String>,
    answer: u32,
}

impl GuildHooks for Hooks {
    fn infected(&mut self, _: &mut Machine) -> u32 {
        self.calls.push(format!("I {:x}", self.answer));
        self.answer
    }
}

fn put(m: &mut Machine, a: u32, b: &[u8]) {
    m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
}

fn digests(m: &Machine) -> String {
    let mut out: Vec<String> = [(REC, RSIZE), (FAC, 0x60), (PO, OSIZE as usize)]
        .iter()
        .map(|&(a, n)| format!("{:08x}", common::fnv(&m.mem[a as usize..a as usize + n])))
        .collect();
    let g: Vec<u8> = GLOBALS.iter().flat_map(|&(a, n)| m.mem[a as usize..a as usize + n].to_vec()).collect();
    out.push(format!("{:08x}", common::fnv(&g)));
    out.push(format!("{:x}", m.r32(SEED)));
    out.join(" ")
}

fn plain_case(m: &mut Machine, line: &str) {
    let p: Vec<&str> = line.split(" | ").collect();
    let h: Vec<&str> = p[0].split(' ').collect();
    let n: u64 = h[1].parse().unwrap();
    put(m, REC, &common::fill(n * 8, RSIZE));
    put(m, FAC, &common::fill(n * 8 + 1, 0x60));
    put(m, PO, &common::fill(n * 8 + 2, OSIZE as usize));
    for (a, k) in GLOBALS {
        m.mem[a as usize..a as usize + k].fill(0);
    }
    let tree: Vec<Vec<u32>> =
        if p[1] == "-" { vec![] } else { p[1].split(' ').map(|t| t.split('.').map(hex).collect()).collect() };
    put(m, OBJS, &common::fill(n * 8 + 3, tree.len().max(1) * OSIZE as usize));
    m.w32(PO + 0x3F, 0);
    let mut last = std::collections::HashMap::new();
    for (i, t) in tree.iter().enumerate() {
        let o = OBJS + OSIZE * i as u32;
        let pa = if t[3] == 0xFF { PO } else { OBJS + OSIZE * t[3] };
        m.w8(o, t[0] as u8);
        m.w8(o + 0x47, t[4] as u8);
        m.w8(o + 0x49, t[1] as u8);
        m.w16(o + 0x4A, t[2] as u16);
        m.w32(o + 0x37, 0);
        m.w32(o + 0x3F, 0);
        m.w32(o + 0x43, pa);
        let prev = last.get(&pa).copied().unwrap_or(0);
        m.w32(o + 0x3B, prev);
        if prev != 0 {
            m.w32(prev + 0x37, o);
        } else {
            m.w32(pa + 0x3F, o);
        }
        last.insert(pa, o);
    }
    let o: Vec<&str> = p[2].split(' ').collect();
    let v: Vec<u32> = o[..12].iter().map(|s| hex(s)).collect();
    m.w16(FAC + 0x1D, v[0] as u16);
    for sv in o[12].split(',') {
        let (s, val) = sv.split_once('.').unwrap();
        m.w16(REC + 0x9D + 6 * hex(s), hex(val) as u16);
    }
    m.w32(REC + 0x5C, v[2]);
    m.w32(REC + 0x211, v[3]);
    m.w32(REC + 0x215, v[4]);
    m.w8(REC + 0x21F, v[5] as u8);
    m.w8(REC + 0x222, v[6] as u8);
    m.w32(0x19_5BF4, v[7]);
    m.w8(0x17_89FA, v[8] as u8);
    m.w32(PLAYER, REC);
    m.w32(PLAYER_OBJECT, PO);
    m.w32(FACTION, FAC);
    m.w32(SEED, hex(h[2]));
    let mut hk = Hooks { calls: Vec::new(), answer: v[9] };
    let arg = hex(h[3]);
    let res = match h[0] {
        "m" => membership(m, arg),
        "f" => membership_of_faction(m, arg),
        "b" => membership_bits(m, arg),
        "s" => service_odds(m, arg),
        "j" => join_check(m, arg).expect("skills set to qualify"),
        "r" => rank_for(m, arg).expect("skills set to qualify") as u32,
        "c" => {
            count_toward(m, &mut hk, arg >> 8, arg & 0xFF);
            0
        }
        "d" => {
            invitations_due(m);
            0
        }
        x => panic!("{x}"),
    };
    let r: Vec<&str> = p[3].splitn(2, ' ').collect();
    if !matches!(h[0], "c" | "d") {
        assert_eq!(res, hex(r[0]), "{line}");
    }
    let calls = if hk.calls.is_empty() { "-".to_string() } else { hk.calls.join(" ; ") };
    assert_eq!(calls, r[1], "{line}");
    assert_eq!(digests(m), p[4], "{line}");
}

fn join_case(img: &daggerfall::exe::Image, line: &str) {
    let p: Vec<&str> = line.split(" | ").collect();
    let h: Vec<&str> = p[0].split(' ').collect();
    let mut m = daggerfall::boot::boot(img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    daggerfall::object::init(&mut m).unwrap();
    let world = m.r32(daggerfall::object::WORLD);
    let po = daggerfall::object::create_child(&mut m, world, 0, 0x100).unwrap();
    m.w32(PLAYER_OBJECT, po);
    m.w32(0x19_5BF4, hex(h[2]));
    let mut out = Vec::new();
    for j in p[1].split(' ') {
        let (fid, g) = j.split_once('.').unwrap();
        out.push(format!("{:x}", join(&mut m, hex(fid), hex(g)).unwrap()));
    }
    assert_eq!(out.join(" "), p[2], "{line}");
    let arena = &m.mem[0x100_0000..m.dpmi_top as usize];
    let d = format!("{:x} {:08x} {:x}", m.dpmi_top, common::fnv(arena), m.r32(NEW_MEMBERSHIP));
    assert_eq!(d, p[3], "{line}");
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = Machine::new(&img);
    let mut cases = 0;
    for line in include_str!("vectors/guild.txt").lines() {
        if line.starts_with("J ") {
            join_case(&img, line);
        } else {
            plain_case(&mut m, line);
        }
        cases += 1;
    }
    assert_eq!(cases, 6200);
}
