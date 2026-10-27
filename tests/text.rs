//! The text expander against the original (harness/gen_text.py).
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
use daggerfall::text::{TextHooks, Z_NUMBER, expand};
mod common;
use common::hex;

const SRC: u32 = 0x30_0000;
const DST: u32 = 0x31_0000;
const QSTR: u32 = 0x32_0000;
const BUFS: u32 = 0x33_0000;
const MC: (usize, usize) = (0x18_8A40, 0x90);
const WORK: (usize, usize) = (0x19_0FE4, 0x100);
/// %mpw's lines (58B76), with the NUL written one past their end.
const POWERS: (usize, usize) = (0x19_13E4, 0x400);

const PTRS: [u32; 23] = [
    0x19_5BE0, 0x19_5A80, 0x19_5AA8, 0x19_5AC4, 0x19_5BDC, 0x19_6728, 0x19_6720, 0x19_671C, 0x19_670C,
    0x19_6724, 0x19_6714, 0x19_0DE4, 0x19_0DE8, 0x19_0DEC, 0x19_0DF0, 0x19_0DF4, 0x19_0DF8, 0x19_0DFC,
    0x19_5D28, 0x19_5AC0, 0x19_5AD4, 0x19_0EAC, 0x19_5AF0,
];
const SMALL: [(u32, u32); 9] = [
    (0x19_6268, 1),
    (0x19_6269, 1),
    (0x19_6266, 1),
    (0x19_6267, 1),
    (0x19_626C, 1),
    (0x19_628F, 1),
    (0x19_0D17, 1),
    (0x19_9640, 4),
    (0x19_5F30, 4),
];
const WORDS: [u32; 7] = [0x19_6D7C, 0x19_6D7E, 0x19_6D80, 0x19_6D82, 0x19_6D84, 0x19_0DC8, 0x19_0DCA];
const DWORDS: [u32; 5] = [0x19_5D30, 0x19_5D2C, 0x19_0CAC, 0x19_0BEC, 0x19_5BF4];

struct Rec(Vec<String>, Vec<u16>);

/// %sp's text field (8C566) and box (3EC2A) as gen_text stubs them: logged
/// with the quest calls, the box answering QSTR.
struct Box37856<'a>(&'a mut Vec<String>);

impl daggerfall::smallbits::SmallHooks for Box37856<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let tag = if addr == 0x8_C566 { 'f' } else { 'b' };
        common::log(m, self.0, format!("{tag}{:x},{:x}", args[0], args[1]));
        if addr == 0x3_EC2A { QSTR } else { 0 }
    }
}

impl TextHooks for Rec {
    fn quest_symbol(&mut self, m: &mut Machine, name: u32, kind: u32, other: u32) -> Option<u32> {
        common::log(m, &mut self.0, format!("{name:x},{kind:x},{other:x}"));
        Some(QSTR)
    }
    fn building_npc(&mut self, _: &mut Machine, _: u32) -> u32 {
        unreachable!("building names are not in these templates")
    }
    fn spell_name(&mut self, m: &mut Machine) -> Option<u32> {
        daggerfall::spellmaker::name_entry(m, &mut Box37856(&mut self.0))
    }
    fn dir_stale(&mut self, m: &mut Machine) -> u16 {
        if self.1.is_empty() { m.r16(daggerfall::text::DIR_SIZE) } else { self.1.remove(0) }
    }
}

/// Replays the generator's writes, in its order.
fn setup(m: &mut Machine, n: u64, over: &[u32]) {
    for k in 0..16u64 {
        let at = (BUFS + 0x400 * k as u32) as usize;
        m.mem[at..at + 0x400].copy_from_slice(&common::fill(n * 16 + k, 0x400));
    }
    let q = format!("quest{n}\0");
    m.mem[QSTR as usize..QSTR as usize + q.len()].copy_from_slice(q.as_bytes());
    m.mem[MC.0..MC.0 + MC.1].fill(0);
    m.mem[WORK.0..WORK.0 + WORK.1].fill(0);
    m.mem[POWERS.0..POWERS.0 + POWERS.1].fill(0xAA);
    m.w32(Z_NUMBER, 0);
    let mut it = over.iter().copied();
    let mut next = || it.next().unwrap();
    for a in PTRS {
        m.w32(a, next());
    }
    m.w32(0x19_5D94, next());
    let lev = next();
    m.w32(0x1A_4A14, lev);
    let (b0, b2) = (next(), next());
    if lev != 0 {
        m.w8(lev, b0 as u8);
        m.w8(lev + 2, b2 as u8);
    }
    for (a, w) in SMALL {
        let v = next();
        if w == 1 { m.w8(a, v as u8) } else { m.w32(a, v) }
    }
    for a in WORDS {
        m.w16(a, next() as u16);
    }
    for a in DWORDS {
        m.w32(a, next());
    }
    let p = m.r32(0x19_5BE0);
    m.w8(p + 0x43, next() as u8);
    m.w8(p + 0x1F2, next() as u8);
    for off in (0x20..0x30).step_by(2) {
        m.w16(p + off, next() as u16);
    }
    let r = m.r32(0x19_5D28) + 7;
    m.w8(r, next() as u8);
    let mp = m.r32(0x19_0EAC) + 0x10;
    m.w32(mp, next());
    m.w32(0x19_5DB0, next());
    for k in 0..5 {
        m.w16(0x19_6D7C + 2 * k, next() as u16);
    }
    let o = m.r32(0x19_5AA8);
    let c = next();
    m.w32(o + 0x3F, c);
    let (w, b) = (next(), next());
    if c != 0 {
        m.w16(c + 0x1B, w as u16);
        m.w8(c + 0x47, b as u8);
    }
    let c2 = next();
    let f = m.r32(0x19_6720) + 0x54;
    m.w32(f, c2);
    let a = m.r32(0x19_5AC4) + 0x1B;
    m.w16(a, next() as u16);
    let a = m.r32(0x19_5BDC) + 0x22;
    m.w8(a, next() as u8);
    // the aimed writes: (address, width, value) after their count
    for _ in 0..next() {
        let (a, w, v) = (next(), next(), next());
        match w {
            1 => m.w8(a, v as u8),
            2 => m.w16(a, v as u16),
            _ => m.w32(a, v),
        }
    }
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    // each case starts from the image's DGROUP (as the generator does)
    let image = m.mem[0x17_0000..0x1B_6000].to_vec();
    let (mut cases, mut compared) = (0, 0);
    for line in common::vectors("text.txt").lines() {
        common::fresh_case(&mut m);
        m.mem[0x17_0000..0x1B_6000].copy_from_slice(&image);
        m.exit_code = None;
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = head[0].parse().unwrap();
        let over: Vec<u32> = p[2].split(' ').map(hex).collect();
        // (the tree before the overrides: the aimed ones name its factions)
        common::faction_tree(&mut m, p[4]);
        setup(&mut m, n, &over);
        let tmpl: Vec<u8> = (0..p[1].len() / 2).map(|i| u8::from_str_radix(&p[1][2 * i..2 * i + 2], 16).unwrap()).collect();
        m.mem[SRC as usize..SRC as usize + tmpl.len() + 1].copy_from_slice(&[tmpl.as_slice(), &[0]].concat());
        m.mem[DST as usize..DST as usize + 0x2000].fill(0);
        m.w32(SEED, hex(head[2]));
        // 3D412's stale directory-size words, where the original read TEXT.RSC
        let dstale: Vec<u16> = p
            .iter()
            .find_map(|f| f.strip_prefix("dstale:"))
            .map(|l| l.split(',').map(|x| hex(x) as u16).collect())
            .unwrap_or_default();
        let mut h = Rec(Vec::new(), dstale);
        let got = common::run(&mut m, |m| expand(m, &mut h, SRC, DST));
        let want: Vec<&str> = p[3].split(' ').collect();
        let text = String::from_utf8_lossy(&tmpl).into_owned();
        if want[0] == "fault" {
            assert_eq!(got, None, "the original faults, case {n}: {text:?}");
            assert_eq!(m.exit_code, None, "the port ended the game where the original faulted, case {n}: {text:?}");
            // the state up to the fault: everything but the result. Only
            // where the port's None is a latched fault (Machine::latched):
            // on a U line it stops at the unported code, and other modelled
            // stops need not be at the original's faulting instruction.
            if head[1] != "U" && m.latched() {
                let d = |a: usize, s: usize| format!("{:08x}", common::fnv(&m.mem[a..a + s]));
                let calls = if h.0.is_empty() { "-".to_string() } else { h.0.join(";") };
                let got_f = [d(DST as usize, 0x2000), d(WORK.0, WORK.1), d(MC.0, MC.1), calls,
                    format!("{:x}", m.r32(SEED)), format!("{:x}", m.r32(daggerfall::text::SEED)),
                    format!("{:x}", m.r32(Z_NUMBER)), d(POWERS.0, POWERS.1)];
                assert_eq!(got_f.join(" "), want[1..9].join(" "), "state at the fault, case {n}: {text:?}");
            }
        } else if want[0] == "exit" {
            // the fatal error box: a handler gave no text
            assert_eq!((got, m.exit_code), (None, Some(10)), "case {n}: {text:?}");
        } else if got.is_none() {
            assert_eq!(m.exit_code, None, "the port ended the game where the original carried on, case {n}: {text:?}");
            // only where the template names an unported code (the U flag
            // is the generator's reading: %z can swallow a code, so a U line
            // may also finish - then it is compared like any other)
            // (a %z near the end takes its three characters past the NUL
            // and goes on through stale text, unported codes and all)
            assert!(head[1] == "U" || text.contains("%z"), "case {n}: {text:?}");
        } else {
            assert_eq!(got, Some(hex(want[0])), "case {n}: {text:?}");
            let d = |a: usize, s: usize| format!("{:08x}", common::fnv(&m.mem[a..a + s]));
            assert_eq!(d(DST as usize, 0x2000), want[1], "output, case {n}: {text:?}");
            assert_eq!(d(WORK.0, WORK.1), want[2], "work buffer, case {n}: {text:?}");
            assert_eq!(d(MC.0, MC.1), want[3], "checker, case {n}: {text:?}");
            let calls = if h.0.is_empty() { "-".to_string() } else { h.0.join(";") };
            assert_eq!(calls, want[4], "quest calls, case {n}: {text:?}");
            assert_eq!(
                (m.r32(SEED), m.r32(daggerfall::text::SEED), m.r32(Z_NUMBER)),
                (hex(want[5]), hex(want[6]), hex(want[7])),
                "seeds, case {n}: {text:?}"
            );
            assert_eq!(d(POWERS.0, POWERS.1), want[8], "powers, case {n}: {text:?}");
            compared += 1;
        }
        cases += 1;
    }
    assert_eq!(cases, 3300);
    assert!(compared > 2000, "{compared}");
}
