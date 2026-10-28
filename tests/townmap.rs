//! The town map 27A10 (src/townmap.rs) and the map files' pruning 28940
//! against the original's (harness/gen_townmap.py): the town scene session
//! (Engine::scene_at, region 23 location 0, then Daggerfall city), the
//! camera placed, the
//! location's kind, the clocks and the notes file set as the case says,
//! then the screen run whole with the Engine's routes for what it reaches
//! (the automap's buttons through automap.rs, its pan and click here) but
//! the stubs the generator logs (the cursor, the screenshot key, the
//! sounds, the message, the editor). Every frame's screen digest (CDD81),
//! the stubs' calls, DGROUP (without the C runtime's start-up stack), the
//! notes buffer, the notes file written, the text colour [12B508] and the
//! memory checker's call site (147960..147970) are compared.
mod common;

use daggerfall::automap::AutomapHooks;
use daggerfall::engine::{Defaults, Engine};
use daggerfall::machine::Machine;
use daggerfall::townmap;

const CAMERA: u32 = 0x19_5AA4;
const LOCATION: u32 = 0x19_5BDC;
const SCREEN: u32 = 0x14_3550;
const KEYS: u32 = 0x14_2308;
const NOTES: u32 = 0x19_5C44;
const ARROWS: [u32; 4] = [0x4B, 0x4D, 0x48, 0x50];
const LIMIT: u32 = 5;

struct Run<'a> {
    d: &'a mut Defaults,
    calls: Vec<String>,
    events: Vec<[u32; 5]>,
    mouse: (u8, u16, u16),
    text: Vec<u8>,
    frames: u32,
}

impl AutomapHooks for Run<'_> {
    type View = Defaults;
    fn view(&mut self) -> &mut Defaults {
        self.d
    }
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        let tag = match addr {
            0x12_B2EB => Some(("H", 0)),
            0x12_B3ED => Some(("S", 0)),
            0x12_B2D3 => Some(("C", 2)),
            0x1_3A52 => Some(("K", 0)),
            0x6_9938 => Some(("snd", 3)),
            0x7_CBA1 => Some(("msg", 1)),
            _ => None,
        };
        if let Some((t, n)) = tag {
            let mut s = t.to_string();
            for i in 0..n {
                s += &format!(" {:x}", a(i));
            }
            common::log(m, &mut self.calls, s);
            return 0;
        }
        match addr {
            0x2_814E => {
                townmap::pan(m, a(0));
                0
            }
            0x2_8547 => {
                townmap::click(m, self);
                0
            }
            0x8_C2D7 => {
                let s = format!("E {:x} {:x} {:x} {:x} {:x} {:x}", a(0), a(1), a(2), a(3), a(4), a(5));
                common::log(m, &mut self.calls, s);
                for (i, &b) in self.text.iter().chain([0u8].iter()).enumerate() {
                    m.w8(a(0) + i as u32, b);
                }
                0
            }
            0x12_B136 => {
                let (b, x, y) = self.mouse;
                m.w8(0x12_AC00, b);
                m.w16(0x12_AC04, x);
                m.w16(0x12_AC06, y);
                0
            }
            0xC_DD81 => {
                self.frames += 1;
                let scr = m.r32(SCREEN) as usize;
                common::log(m, &mut self.calls, format!("F {:08x}", common::fnv(&m.mem[scr..scr + 64000])));
                let ev = if self.events.is_empty() { [0; 5] } else { self.events.remove(0) };
                let esc = if self.frames >= LIMIT { 1 } else { ev[4] };
                self.mouse = (ev[0] as u8, ev[1] as u16, ev[2] as u16);
                for (i, c) in ARROWS.iter().enumerate() {
                    m.w8(KEYS + c, (ev[3] == i as u32 + 1) as u8);
                }
                m.w8(KEYS + 1, esc as u8);
                0
            }
            _ => self.d.answer(m, addr, args),
        }
    }
    fn stale_pick(&mut self, _m: &mut Machine, _buf: u32) {}
    fn release_key(&mut self, m: &mut Machine) {
        common::log(m, &mut self.calls, "release".into());
        m.w8(0x14_2309, 0);
    }
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

/// A file planted in the DOS model as written this run.
fn plant(m: &mut Machine, name: &str, data: &[u8]) {
    let h = m.dos.create(name).unwrap();
    m.dos.write(h, data).unwrap();
    m.dos.close(h).unwrap();
}

fn dg(m: &Machine) -> u32 {
    let mut x = m.mem[0x17_0000..0x1B_6000].to_vec();
    x[0x4_53D8..0x4_5520].fill(0);
    common::fnv(&x)
}

fn outcome(m: &Machine, r: Option<Option<()>>) -> &'static str {
    match r.flatten() {
        Some(()) => "ok",
        None if m.bounded() => "hang",
        None => "fault",
    }
}

fn written(m: &Machine, name: &str) -> String {
    match m.dos.written(name) {
        Some(d) => format!("{:08x}", common::fnv(d)),
        None => "-".into(),
    }
}

#[test]
fn town_map_matches_the_original() {
    let Some(img) = common::image() else { return };
    let mut bad = Vec::new();
    let mut n = 0;
    let mut start = None;
    for line in common::vectors("townmap.txt").lines() {
        if let Some(s) = line.strip_prefix("start ") {
            let w: Vec<&str> = s.split(' ').collect();
            start = Some((w[0].parse::<u8>().unwrap(), w[1].parse::<u32>().unwrap(), w[2].as_bytes()[0]));
            continue;
        }
        let f: Vec<&str> = line.split(" | ").collect();
        let mut e = Engine::scene_at(&img, start).expect("scene");
        let m = &mut e.m;
        if let Some(case) = f[0].strip_prefix("prune ") {
            let clock = common::hex(f[2].trim_start_matches("clock "));
            m.w32(0x19_5BF4, clock);
            let mut names = vec![];
            if f[1] != "-" {
                for p in f[1].split(';') {
                    let (nm, d) = p.split_once(',').unwrap();
                    plant(m, nm, &unhex(d));
                    names.push(nm.to_string());
                }
            }
            let r = m.guard(townmap::prune);
            let out = outcome(m, r);
            let files = if names.is_empty() {
                "-".to_string()
            } else {
                names.iter().map(|nm| format!("{nm},{}", written(m, nm))).collect::<Vec<_>>().join(";")
            };
            let got = format!(" | {} | dg {:08x} files {}", out, dg(m), files);
            let want = f[3..].join(" | ");
            if got != want {
                bad.push(format!("prune {case}:\n  want {want}\n  got  {got}"));
            }
            n += 1;
            continue;
        }
        let case = f[0].trim_start_matches("case ");
        let o: Vec<&str> = f[1].split(' ').collect();
        let (cx, cz) = (common::hex(o[0]), common::hex(o[1]));
        let (kind, clock, blink) = (common::hex(o[2]), common::hex(o[3]), common::hex(o[4]));
        let fw: Vec<&str> = f[2].trim_start_matches("file ").split(' ').collect();
        let name = fw[0].to_string();
        let text = f[3].trim_start_matches("text ");
        let events: Vec<[u32; 5]> = f[4]
            .trim_start_matches("events ")
            .split(';')
            .map(|e| {
                let v: Vec<u32> = e.split(',').map(|x| x.parse().unwrap()).collect();
                [v[0], v[1], v[2], v[3], v[4]]
            })
            .collect();
        let cam = m.r32(CAMERA);
        m.w32(cam + 7, cx);
        m.w32(cam + 0xF, cz);
        let loc = m.r32(LOCATION);
        m.w8(loc + 0x22, kind as u8);
        m.w32(0x19_5BF4, clock);
        m.w32(0x46C, m.r32(0x46C) & !8 | blink);
        if fw[1] != "-" {
            plant(m, &name, &unhex(fw[1]));
        }
        for c in ARROWS.iter().chain([1].iter()) {
            m.w8(KEYS + c, 0);
        }
        m.w8(0x12_AC00, common::hex(o[5]) as u8);
        m.w32(0x19_6D94, common::hex(o[6]));
        let mut run = Run {
            d: &mut e.h,
            calls: vec![],
            events,
            mouse: o.get(7).map_or((0, 0, 0), |v| {
                let v: Vec<u32> = v.split(',').map(common::hex).collect();
                (v[0] as u8, v[1] as u16, v[2] as u16)
            }),
            text: if text == "-" { vec![] } else { text.as_bytes().to_vec() },
            frames: 0,
        };
        let r = e.m.guard(|m| townmap::screen(m, &mut run));
        let m = &e.m;
        let out = outcome(m, r);
        let nd = common::fnv(&m.mem[m.r32(NOTES) as usize..m.r32(NOTES) as usize + 50000]);
        let got = format!(
            "{} | {} | dg {:08x} notes {:08x} file {} x {:02x}{}",
            run.calls.join(" "),
            out,
            dg(m),
            nd,
            written(m, &name),
            m.r8(0x12_B508),
            m.mem[0x14_7960..0x14_7970].iter().map(|b| format!("{b:02x}")).collect::<String>()
        );
        let want = f[5..].join(" | ");
        if got != want {
            bad.push(format!("case {case}:\n  want {want}\n  got  {got}"));
        }
        n += 1;
    }
    assert!(n > 0);
    assert!(bad.is_empty(), "{} of {n} differ:\n{}", bad.len(), bad.join("\n"));
}
