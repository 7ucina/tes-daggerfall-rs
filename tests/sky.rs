//! sky.c's sky 3478D (src/sky.rs), after the frame's rain speeds C9C70
//! and fog 50C23 (src/fog.rs), against the original's (harness/gen_sky.py): the scene session (Engine::scene_at) at each
//! block's start, each case's inputs set and its buffers filled the same
//! way on both sides, then the sky with the Engine's own hooks (the DAC
//! through CD33A). The screen, the work buffer, both sky pictures, the
//! ground picture, the sky's palette entries, the palette last sent, the
//! DAC, 3533F's rain or snow call and the sky's and the fog's globals (with the fog's patches in
//! XnGine's span code) are compared.
mod common;

use daggerfall::engine::{Defaults, Engine};
use daggerfall::machine::Machine;

/// The Engine's hooks, with 3533F's rain C9A89 and snow C9CB9 noted (and
/// the bottom row [14294C] they're called with) instead of run.
struct Fall<'a> {
    h: &'a mut Defaults,
    log: Vec<String>,
}

impl daggerfall::picture::PictureHooks for Fall<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if addr == 0xC_9A89 || addr == 0xC_9CB9 {
            self.log.push(format!("{addr:x}:{:x}", m.r16(0x14_294C)));
            return 0;
        }
        self.h.answer(m, addr, args)
    }
}

impl daggerfall::archive::ArchiveHooks for Fall<'_> {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        daggerfall::archive::ArchiveHooks::error(self.h, m, msg)
    }
}

const CASE_PAL: u32 = 0x30_0000;
const KEEP: u32 = 0xFFFF_FFFE;
const STATE: [(u32, u32); 31] = [
    (0x13_6911, 4),
    (0x19_857C, 4),
    (0x19_9808, 4),
    (0x19_629B, 1),
    (0x19_5D48, 4),
    (0xC_23B8, 12),
    (0x13_6E00, 0x48),
    (0x19_85C8, 12),
    (0x19_03A4, 16),
    (0x18_89F0, 4),
    (0x12_DE00, 4),
    (0x19_62A1, 1),
    (0x18_8A9B, 8),
    (0x18_8AA3, 1),
    (0x18_8ACC, 1),
    (0xC_EA24, 4),
    (0x14_CC0C, 16),
    (0xC_EA58, 4),
    (0x19_6283, 1),
    (0x15_0056, 4),
    (0x15_0071, 4),
    (0x15_009B, 4),
    (0x15_00BC, 4),
    (0x15_00D7, 4),
    (0x15_00DF, 4),
    (0x15_00FA, 4),
    (0x15_0103, 4),
    (0x15_010A, 4),
    (0x15_011C, 4),
    (0xC_7DE3, 14),
    (0x14_294C, 2),
];
const BUFFERS: [(u32, u32); 6] = [
    (0x14_3550, 64000),
    (0x14_7954, 64000),
    (0x19_70E0, 0x1_B800),
    (0x19_70E4, 0x1_B800),
    (0x19_5CF4, 0x4000),
    (0x19_5C44, 0x310),
];
const NAMES: [&str; 6] = ["scr", "work", "a", "b", "ground", "pal"];

/// gen_sky.py's `setup`.
fn setup(e: &mut Engine, c: &[u32]) {
    let m = &mut e.m;
    let cam = m.r32(0x19_5AA4);
    m.w32(cam + 7, m.r32(cam + 7).wrapping_add(c[26]));
    m.w32(cam + 0xF, m.r32(cam + 0xF).wrapping_add(c[27]));
    m.w8(0x17_89FA, c[0] as u8);
    m.w32(0x19_5BF4, c[1]);
    m.w32(0x19_59B8, c[2]);
    m.w32(0x19_59BC, c[3]);
    let p = m.r32(0x19_5BF8);
    m.w16(p, (m.r16(p) & 0xFE) | c[4] as u16);
    if c[5] != 0xFFFF_FFFF {
        m.w8(0x19_627B, c[5] as u8);
    }
    for (i, &w) in c[6..12].iter().enumerate() {
        m.w8(0x19_5E2A + i as u32, w as u8);
    }
    m.w8(0x18_F08C + m.r8(0x19_6268) as u32 * 0x50, c[12] as u8);
    if c[13] != KEEP {
        m.w32(0x19_5D48, c[13]);
    }
    m.w8(0x19_629B, c[14] as u8);
    m.w32(0x18_89F0, c[15]);
    m.w32(0x13_6911, c[16]);
    m.w32(0x19_5AB0, c[17]);
    let y = m.r32(m.r32(0x19_5AA4) + 0xB);
    m.w32(0x12_DE00, if c[25] == 0x2710 { 0x2710 } else { y.wrapping_sub(0x4C).wrapping_add(c[25]) });
    for (i, &v) in c[18..24].iter().enumerate() {
        let base = if i < 3 { 0x19_85B4 } else { 0x19_85A8 };
        m.w32(base + 4 * (i as u32 % 3), v);
    }
    m.w32(0x12_B500, CASE_PAL);
    refill(&mut e.m, c[24] as u64);
    e.h.dac = vec![0; 768];
}

/// gen_sky.py's `refill`: the palette last sent and the buffers.
fn refill(m: &mut Machine, seed: u64) {
    let at = CASE_PAL as usize;
    m.mem[at..at + 0x300].copy_from_slice(&common::fill(seed, 0x300));
    for (i, &(p, n)) in BUFFERS.iter().enumerate() {
        let at = m.r32(p) as usize;
        m.mem[at..at + n as usize].copy_from_slice(&common::fill(seed + i as u64 + 1, n as usize));
    }
}

fn digests(e: &Engine) -> String {
    let m = &e.m;
    let mut out = Vec::new();
    for (name, &(p, n)) in NAMES.iter().zip(BUFFERS.iter()) {
        let at = m.r32(p) as usize;
        out.push(format!("{name} {:08x}", common::fnv(&m.mem[at..at + n as usize])));
    }
    let at = CASE_PAL as usize;
    out.push(format!("sent {:08x}", common::fnv(&m.mem[at..at + 0x300])));
    out.push(format!("dac {:08x}", common::fnv(&e.h.dac)));
    let mut st = Vec::new();
    for &(a, n) in STATE.iter() {
        st.extend_from_slice(&m.mem[a as usize..(a + n) as usize]);
    }
    for pic in [0x19_8500, 0x19_8504] {
        let p = m.r32(pic) as usize + 6;
        st.extend_from_slice(&m.mem[p..p + 4]);
    }
    out.push(format!("st {:08x}", common::fnv(&st)));
    out.join(" ")
}

#[test]
fn sky_matches_the_original() {
    let Some(img) = common::image() else { return };
    let mut bad = Vec::new();
    let mut n = 0;
    let mut session: Option<(Engine, Vec<u8>, u32)> = None;
    for line in common::vectors("sky.txt").lines() {
        if let Some(s) = line.strip_prefix("start") {
            let w: Vec<&str> = s.split_whitespace().collect();
            let start = (w.len() == 3).then(|| (w[0].parse::<u8>().unwrap(), w[1].parse::<u32>().unwrap(), w[2].as_bytes()[0]));
            let e = Engine::scene_at(&img, start).expect("scene");
            let mem = e.m.mem.clone();
            let top = e.m.dpmi_top;
            session = Some((e, mem, top));
            continue;
        }
        let f: Vec<&str> = line.split(" | ").collect();
        let c: Vec<u32> = f[1].split(' ').map(common::hex).collect();
        let (e, mem, top) = session.as_mut().expect("a start line first");
        e.m.mem.copy_from_slice(mem);
        e.m.dpmi_top = *top;
        e.m.exit_code = None;
        setup(e, &c);
        let (r, fall) = {
            let Engine { m, h, .. } = e;
            let mut hk = Fall { h, log: Vec::new() };
            let r = m
                .guard(|m| {
                    daggerfall::sky::rain_speeds(m);
                    daggerfall::fog::fog(m);
                    let mut r = daggerfall::sky::sky(m, &mut hk);
                    if c[28] != 0 && r.is_some() && !m.faulted() {
                        refill(m, c[24] as u64 + 100);
                        r = daggerfall::sky::sky(m, &mut hk);
                    }
                    hk.log.clear();
                    daggerfall::sky::weather_fall(m, &mut hk);
                    r
                })
                .flatten();
            (r, hk.log)
        };
        let got = if e.m.exit_code.is_some() {
            "exit".to_string()
        } else if r.is_none() || e.m.faulted() {
            "fault".to_string()
        } else {
            format!("ok | {} fall {}", digests(e), if fall.is_empty() { "-".to_string() } else { fall.join(",") })
        };
        let want = f[2..].join(" | ");
        let want = if want.starts_with("exit") { "exit".to_string() } else if want.starts_with("fault") { "fault".to_string() } else { want };
        if got != want {
            bad.push(format!("{}: want {want}, got {got}", f[0]));
        }
        n += 1;
    }
    assert!(n > 0, "no cases");
    assert!(bad.is_empty(), "{} of {n} differ:\n{}", bad.len(), bad.join("\n"));
}
