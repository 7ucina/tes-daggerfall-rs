//! rest.c's rest screen against the original (harness/gen_restloop.py).
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
use daggerfall::rest::{self, RestHooks};
use daggerfall::screen;
use daggerfall::time::TimeHooks;
use std::collections::HashMap;
mod common;
use common::{hex, PoolWorld};

const BUFS: [(u32, usize); 4] = [(0x30_0000, 0x80), (0x30_1000, 0x40), (0x30_2000, 0x40), (0x30_3000, 0x80)];
const PROMPT: (u32, usize) = (0x31_0000 + 55000, 0x80);
/// Bytes outside DGROUP the screen writes (gen_restloop's LOW).
const LOW: [u32; 4] = [0x12_B508, 0x14_2309, 0x14_2324, 0x12_AC00];
/// Time passing's callees as harness/timestubs.py stubs them (but 3EC2A
/// and rest.c's own 72360): logged apart.
const TIME: [u32; 23] = [
    0x8_A9A3, 0x2_78E4, 0x2_8940, 0x9_D986, 0x5_A72F, 0x7_CBA1, 0x5_8E15, 0x7_28D2, 0x3_4F3F, 0x4_B9A1,
    0x4_BAE2, 0x4_BA0F, 0x2_6565, 0x6_76A4, 0x8_B3EA, 0x2_CE9E, 0x3_42E3, 0x1_D113, 0x1_D176, 0x1_D8AD,
    0x1_CF3E, 0x5_0069, 0x4_C274,
];

struct Rec {
    calls: Vec<String>,
    tlog: Vec<String>,
    queues: HashMap<u32, Vec<u32>>,
    /// gen_restscreen: the screen's drawing runs (src/screen.rs), unlogged.
    screen: bool,
}

/// gen_restscreen's drawn callees: the clear, XnGine's copies, the hours.
fn drawn(m: &mut Machine, addr: u32, a: &[u32]) -> bool {
    let i = |v: u32| v as i32;
    let _ = match addr {
        0x14_3914 => screen::clear(m, a[0]),
        0x14_4F68 => screen::blit(m, i(a[0]), i(a[1]), i(a[2]), i(a[3]), a[4]),
        0x14_4FB4 => screen::picture(m, i(a[0]), i(a[1]), i(a[2]), i(a[3]), a[4]),
        0x14_4ED8 => screen::blit_stride(m, i(a[0]), i(a[1]), i(a[2]), i(a[3]), a[4], i(a[5])),
        0x7_CA85 => screen::text_centred_in(m, a[0], i(a[1]), i(a[2]), a[3] as u8, a[4] as u8),
        _ => return false,
    };
    true
}

const SCR: u32 = 0x1D0_0000;
const SCRN: usize = 320 * 200;
const FONTBASE: u32 = 0x1C0_0000;

/// gen_restloop.screen_setup.
fn screen_setup(m: &mut Machine, n: u64, fonts: &[Vec<u8>]) {
    let at = (SCR - 0x800) as usize;
    m.mem[at..at + SCRN + 0x1000].copy_from_slice(&common::fill(n * 8 + 7, SCRN + 0x1000));
    for i in 0..200 {
        m.w32(screen::ROWS + 4 * i, 320 * i);
    }
    m.w32(screen::PITCH, 320);
    for (i, v) in [0u32, 0, 319, 199].into_iter().enumerate() {
        m.w32(screen::CLIP + 4 * i as u32, v);
    }
    m.w32(screen::SCREEN, SCR);
    m.w32(screen::DRIVER, 0);
    for i in 0..256 {
        m.w32(screen::FILLS + 4 * i, i * 0x0101_0101);
    }
    screen::font_reset(m);
    for (i, f) in fonts.iter().enumerate() {
        let a = (FONTBASE + i as u32 * 0x4000) as usize;
        m.mem[a..a + f.len()].copy_from_slice(f);
        m.w32(screen::FONTS + 4 * i as u32, a as u32);
    }
    assert!(screen::font_select(m, 4));
}

impl Rec {
    fn log(&mut self, m: &Machine, addr: u32, args: &[u32]) {
        // past the fault the original made no more calls (the port's
        // run-on is discarded with its writes: Machine::stopped)
        if m.stopped() {
            return;
        }
        let mut s = format!("{addr:x}");
        for a in args {
            s.push_str(&format!(" {a:x}"));
        }
        self.calls.push(s);
    }
    fn answer(&mut self, addr: u32) -> u32 {
        match self.queues.get_mut(&addr) {
            Some(q) if !q.is_empty() => q.remove(0),
            _ => 0,
        }
    }
}

impl TimeHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        // past a fault or the port's bound the original made no more calls
        if m.stopped() {
            return 0;
        }
        if addr == 0x7_2360 {
            let _ = rest::tick_fatigue(m, self);
            return 0;
        }
        // the keyboard interrupt letting the key go (gen_restloop's hooks)
        if addr == rest::KEY_PROMPT || addr == rest::KEY_LOITER {
            self.log(m, addr, args);
            m.w8(0x14_2324, 0);
            return 0;
        }
        if TIME.contains(&addr) {
            return common::time_call(&mut self.tlog, addr, args);
        }
        if self.screen && drawn(m, addr, args) {
            return 0;
        }
        self.log(m, addr, args);
        if addr == 0x12_B136 {
            m.w8(0x12_AC00, 0);
        }
        self.answer(addr)
    }
    fn real_rumours(&self) -> bool {
        false
    }
}

impl RestHooks for Rec {
    fn message(&mut self, m: &mut Machine, id: u32) {
        self.log(m, 0x3_F09F, &[id, 1]);
    }
    fn notice(&mut self, m: &mut Machine, text: u32, kind: u32) {
        self.log(m, 0x3_EC2A, &[text, kind]);
    }
    fn sound(&mut self, m: &mut Machine, id: u32, obj: u32, vol: u32) {
        self.log(m, 0x6_9938, &[id, obj, vol]);
    }
    fn draw_breath(&mut self, m: &mut Machine, x: u32, y: u32, w: u32, h: u32) {
        self.log(m, 0x14_4D00, &[x, y, w, h]);
    }
    fn building(&mut self, m: &mut Machine, object: u32) -> u32 {
        self.log(m, 0x7_DF35, &[object]);
        self.answer(0x7_DF35)
    }
    fn warn(&mut self, m: &mut Machine, n: u32) {
        self.log(m, 0x4_0C87, &[n]);
    }
    fn load_image(&mut self, m: &mut Machine, name: u32) -> u32 {
        self.log(m, 0x6_CB53, &[name, 0]);
        self.answer(0x6_CB53)
    }
}

fn over(pw: &mut PoolWorld, ops: &str) {
    for t in ops.split(' ').filter(|t| !t.is_empty()) {
        let f: Vec<&str> = t.split(':').collect();
        let a = hex(f[0]);
        if f[1] == "a" {
            let n = hex(f[2]);
            let p = daggerfall::heap::alloc(&mut pw.m, n, 0x17_60D6, 1);
            let n = n as usize;
            pw.m.mem[p as usize..p as usize + n].copy_from_slice(&common::fill(hex(f[3]) as u64, n));
            pw.m.w32(a, p);
        } else {
            let n: usize = f[1].parse().unwrap();
            pw.m.mem[a as usize..a as usize + n].copy_from_slice(&hex(f[2]).to_le_bytes()[..n]);
        }
    }
}

#[test]
fn matches_original() {
    run("restloop.txt", false);
}

/// The rest screen drawn for real (harness/gen_restscreen.py): the frame's
/// digest ends the line.
#[test]
fn screen_matches_original() {
    run("restscreen.txt", true);
}

fn run(file: &str, screen: bool) {
    let Some(mut pw) = PoolWorld::new() else { return };
    let dir = daggerfall::exe::Image::path().parent().unwrap().join("ARENA2");
    let fonts: Vec<Vec<u8>> =
        (0..5).map(|i| std::fs::read(dir.join(format!("FONT{i:04}.FNT"))).unwrap()).collect();
    let mut cases = 0;
    let mut drew = 0;
    let mut seen: HashMap<String, u32> = HashMap::new();
    let prompt0 = pw.m.mem[PROMPT.0 as usize..PROMPT.0 as usize + PROMPT.1].to_vec();
    for line in common::vectors(file).lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let (n, op): (u64, &str) = (head[0].parse().unwrap(), head[1]);
        pw.restore();
        pw.player_sized(0x300);
        for (k, &(a, size)) in BUFS.iter().enumerate() {
            pw.m.mem[a as usize..a as usize + size].copy_from_slice(&common::fill(n * 8 + k as u64, size));
        }
        // the digested prompt buffer back to the session's bytes (gen_restloop)
        pw.m.mem[PROMPT.0 as usize..PROMPT.0 as usize + PROMPT.1].copy_from_slice(&prompt0);
        if screen {
            screen_setup(&mut pw.m, n, &fonts);
        }
        over(&mut pw, p[1]);
        let mut h = Rec { calls: vec![], tlog: vec![], queues: HashMap::new(), screen };
        for kv in p[2].split(' ') {
            let (a, v) = kv.split_once('=').unwrap();
            h.queues.insert(hex(a), v.split(',').map(hex).collect());
        }
        pw.m.w32(SEED, hex(head[2]));
        // one guard around the frames: a fault or the port's bound stops the
        // run (its later writes undone, no more calls)
        let got = common::run(&mut pw.m, |m| if op == "end" {
            rest::end_rest(m, &mut h);
            Some(())
        } else {
            let mut r = rest::rest_frame(m, &mut h);
            for f in p[3].split(' ').filter(|f| *f != "-") {
                if r.is_none() {
                    break;
                }
                let v: Vec<u32> = f.split('.').map(hex).collect();
                m.w32(0x46C, m.r32(0x46C).wrapping_add(v[0]));
                m.w8(0x12_AC00, v[1] as u8);
                m.w16(0x12_AC04, v[2] as u16);
                m.w16(0x12_AC06, v[3] as u16);
                r = rest::rest_frame(m, &mut h);
            }
            r
        });
        let res = p[4];
        let ok = res == "0";
        *seen.entry(format!("{op} {res}")).or_insert(0) += 1;
        if !ok {
            assert!(got.is_none(), "{n} {op}: the original gives {res}, the port {got:?}");
            if res == "exit" {
                assert_eq!(pw.m.exit_code, Some(10), "{n} {op}: exit");
            } else {
                assert_eq!(pw.m.exit_code, None, "{n} {op}: the port ended the game where the original stopped");
            }
            if res == "bound" {
                assert!(pw.m.bounded() && !pw.m.latched(), "{n} {op}: the port must give up here");
            }
            // a fault's calls and state up to it are compared below, and a
            // bound's up to where the port gives up (the pass-out recursion);
            // a hang ran out the generator's budget anywhere: result only
            if res != "fault" && res != "bound" {
                cases += 1;
                continue;
            }
        } else {
            assert!(got.is_some(), "{n} {op}: the port stops, the original carries on");
        }
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, p[5], "{n} {op}: calls");
        let mut ds: Vec<String> =
            BUFS.iter().map(|&(a, s)| format!("{:08x}", common::fnv(&pw.m.mem[a as usize..a as usize + s]))).collect();
        ds.push(format!("{:08x}", common::fnv(&pw.m.mem[PROMPT.0 as usize..PROMPT.0 as usize + PROMPT.1])));
        ds.push(LOW.iter().map(|&a| format!("{:02x}", pw.m.r8(a))).collect());
        ds.push(pw.digests());
        ds.push(format!("{:x}", pw.m.r32(SEED)));
        ds.push(common::time_digest(&h.tlog));
        if screen {
            let at = (SCR - 0x800) as usize;
            let d = common::fnv(&pw.m.mem[at..at + SCRN + 0x1000]);
            if d != common::fnv(&common::fill(n * 8 + 7, SCRN + 0x1000)) {
                drew += 1;
            }
            ds.push(format!("{d:08x}"));
        }
        assert_eq!(ds.join(" "), p[6], "{n} {op}: digests");
        cases += 1;
    }
    eprintln!("{seen:?} {drew} drew");
    assert!(cases >= 300, "{cases} cases");
    assert!(!screen || drew > 300, "{drew} frames drawn");
}
