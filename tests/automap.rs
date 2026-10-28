//! The automap 26904 (src/automap.rs) against the original's
//! (harness/gen_automap.py): the scene session (Engine::scene_at), the
//! camera moved and the map's state set as the case says, then the
//! screen run whole with the Engine's routes for everything it reaches,
//! but the stubs the generator logs (the cursor, the screenshot key, the
//! sounds, the note's text and editor, the town map). Every frame's
//! screen digest (CDD81), the stubs' calls, DGROUP, XnGine's state
//! C0000..160000 and the notes are compared (DGROUP without the C
//! runtime's start-up stack and 13F4B's pointer to its caller's buffer,
//! XnGine's without the DOS model's last read length and 132F64, which
//! Engine::scene_at's town set-up leaves otherwise).
mod common;

use daggerfall::automap::{self, AutomapHooks};
use daggerfall::engine::{Defaults, Engine};
use daggerfall::machine::Machine;

const CAMERA: u32 = 0x19_5AA4;
const SCREEN: u32 = 0x14_3550;
const KEYS: u32 = 0x14_2308;
const ARROWS: [u32; 4] = [0x4B, 0x4D, 0x48, 0x50];
const LIMIT: u32 = 4;

struct Run<'a> {
    d: &'a mut Defaults,
    calls: Vec<String>,
    events: Vec<[u32; 5]>,
    mouse: (u8, u16, u16),
    text: Vec<u8>,
    frames: u32,
    stale: Vec<Vec<u8>>,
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
            0x2_7A10 => Some(("town", 0)),
            0x2_814E => Some(("tpan", 1)),
            0x2_8547 => Some(("tclick", 0)),
            0x7_CA1F => Some(("T", 5)),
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
            0x8_C2D7 => {
                common::log(m, &mut self.calls, format!("E {:x}", a(0)));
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
                let s = format!("F {:08x}", common::fnv(&m.mem[scr..scr + 64000]));
                if let Ok(p) = std::env::var("AM_RAW") {
                    std::fs::write(format!("{p}.{}.raw", self.frames), &m.mem[scr..scr + 64000]).unwrap();
                }
                common::log(m, &mut self.calls, s);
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
    fn stale_pick(&mut self, m: &mut Machine, buf: u32) {
        let b = if self.stale.is_empty() { vec![0; 0x12] } else { self.stale.remove(0) };
        common::log(m, &mut self.calls, format!("B {}", b.iter().map(|x| format!("{x:02x}")).collect::<String>()));
        for (i, x) in b.iter().enumerate() {
            m.w8(buf + i as u32, *x);
        }
    }
    fn release_key(&mut self, m: &mut Machine) {
        common::log(m, &mut self.calls, "release".into());
        m.w8(0x14_2309, 0);
    }
}

fn digest(m: &Machine, a: u32, n: u32) -> u32 {
    common::fnv(&m.mem[a as usize..(a + n) as usize])
}

/// The world's objects' first 47h bytes (their headers), pre-order from
/// [195AC4] (+3Fh the first child, +37h the next), as the generator walks
/// them: 16 deep, at most 4000 headers.
fn objects(m: &Machine) -> Vec<u8> {
    fn walk(m: &Machine, mut o: u32, depth: u32, out: &mut Vec<u8>) {
        while o != 0 && depth < 16 && out.len() < 0x47 * 4000 {
            out.extend_from_slice(&m.mem[o as usize..o as usize + 0x47]);
            walk(m, m.r32(o + 0x3F), depth + 1, out);
            o = m.r32(o + 0x37);
        }
    }
    let mut out = vec![];
    walk(m, m.r32(0x19_5AC4), 0, &mut out);
    out
}

/// The world's objects, pre-order (as `objects` walks them).
fn world(m: &Machine) -> Vec<u32> {
    fn walk(m: &Machine, mut o: u32, depth: u32, out: &mut Vec<u32>) {
        while o != 0 && depth < 16 && out.len() < 4000 {
            out.push(o);
            walk(m, m.r32(o + 0x3F), depth + 1, out);
            o = m.r32(o + 0x37);
        }
    }
    let mut out = vec![];
    walk(m, m.r32(0x19_5AC4), 0, &mut out);
    out
}

/// Each object's +2Fh dword from fill(seed) (6 bytes each), and a kind
/// 6's +24h word from the next two when its byte +23h is FFh.
fn perturb(m: &mut Machine, seed: u32) {
    let objs = world(m);
    let f = common::fill(seed as u64, 6 * objs.len());
    for (i, &o) in objs.iter().enumerate() {
        m.w32(o + 0x2F, u32::from_le_bytes([f[6 * i], f[6 * i + 1], f[6 * i + 2], f[6 * i + 3]]));
        if m.r8(o) == 6 && m.r8(o + 0x23) == 0xFF {
            m.w16(o + 0x24, u16::from_le_bytes([f[6 * i + 4], f[6 * i + 5]]));
        }
    }
}

#[test]
fn automap_matches_the_original() {
    let Some(img) = common::image() else { return };
    let mut bad = Vec::new();
    let mut n = 0;
    let mut start = None;
    let mut building = false;
    for line in common::vectors("automap.txt").lines() {
        // an aimed block runs in the dungeon's scene (the slice's edges:
        // a town's automap is its town map, with no slice buttons)
        if line == "aimed" {
            start = None;
            continue;
        }
        // a building's map: the dungeon's scene with the objects the
        // generator made and wrote (`bld`), compared whole (`recs`)
        if line == "building" {
            start = None;
            building = true;
            continue;
        }
        if let Some(s) = line.strip_prefix("start ") {
            let w: Vec<&str> = s.split(' ').collect();
            start = Some((w[0].parse::<u8>().unwrap(), w[1].parse::<u32>().unwrap(), w[2].as_bytes()[0]));
            continue;
        }
        let f: Vec<&str> = line.split(" | ").collect();
        let case = f[0].trim_start_matches("case ");
        let o: Vec<&str> = f[1].split(' ').collect();
        let (dx, dz) = (o[0].parse::<i32>().unwrap(), o[1].parse::<i32>().unwrap());
        let first: u8 = o[2].parse().unwrap();
        let (eye, pitch, heading) = (common::hex(o[3]), common::hex(o[4]), common::hex(o[5]));
        let (bob, cheat): (u8, u8) = (o[6].parse().unwrap(), o[7].parse().unwrap());
        let notes = f[2].trim_start_matches("notes ");
        let pick = common::hex(f[3].trim_start_matches("pick "));
        let hide: Vec<(u32, u16)> = match f[4].trim_start_matches("hide ") {
            "-" => vec![],
            s => s
                .split(';')
                .map(|h| {
                    let (o, v) = h.split_once(',').unwrap();
                    (common::hex(o), common::hex(v) as u16)
                })
                .collect(),
        };
        let ys: Vec<(u32, u32)> = match f[5].trim_start_matches("ys ") {
            "-" => vec![],
            s => s
                .split(';')
                .map(|h| {
                    let (o, v) = h.split_once(',').unwrap();
                    (common::hex(o), common::hex(v))
                })
                .collect(),
        };
        let text = f[6].trim_start_matches("text ");
        let events: Vec<[u32; 5]> = match f[7].trim_start_matches("events ") {
            "-" => vec![],
            s => s
                .split(';')
                .map(|e| {
                    let v: Vec<u32> = e.split(',').map(|x| x.parse().unwrap()).collect();
                    [v[0], v[1], v[2], v[3], v[4]]
                })
                .collect(),
        };
        let mut e = Engine::scene_at(&img, start).expect("scene");
        let m = &mut e.m;
        let cam = m.r32(CAMERA);
        if o[11] != "-" {
            m.w32(cam + 0xB, common::hex(o[11]));
        }
        let (initnote, tail, clock): (u8, u8, u32) = (o[12].parse().unwrap(), common::hex(o[13]) as u8, common::hex(o[14]));
        m.w32(cam + 7, m.r32(cam + 7).wrapping_add(dx as u32));
        m.w32(cam + 0xF, m.r32(cam + 0xF).wrapping_add(dz as u32));
        m.w8(0x17_A11D, first);
        if first != 0 {
            m.w32(0x19_0BFC, 0);
            m.w32(0x19_0C00, eye);
            m.w32(0x19_0C04, 0);
            m.w32(0x19_0BF0, pitch);
            m.w32(0x19_0BF4, heading);
            m.w8(0x19_6DB8, bob);
        }
        m.w8(0x19_5AE8, m.r8(0x19_5AE8) & !0x10 | if cheat != 0 { 0x10 } else { 0 });
        let redraw: u8 = o[8].parse().unwrap();
        let (mseed, mmask) = (common::hex(o[9]), common::hex(o[10]) as u8);
        m.w8(0x1A_949D, redraw);
        daggerfall::keep::automap_object(m);
        if mseed != 0 {
            let at = m.r32(0x19_6DA0) + 0x847;
            for (i, b) in common::fill(mseed as u64, 0x2800 - 0x847).iter().enumerate() {
                m.w8(at + i as u32, b & mmask);
            }
        }
        let data = m.r32(0x19_6DB4);
        let mut nb = if notes == "-" { vec![] } else { (0..notes.len()).step_by(2).map(|i| u8::from_str_radix(&notes[i..i + 2], 16).unwrap()).collect() };
        nb.extend([0, 0, 0]);
        for (i, b) in nb.iter().enumerate() {
            m.w8(data + i as u32, *b);
        }
        m.w8(data + 0x7FF, tail);
        m.w32(0x19_6DB0, pick);
        m.w32(0x19_6DAC, if initnote != 0 { data + 2 } else { 0 });
        for &(o, v) in &hide {
            m.w16(o + 0x15, v);
        }
        for &(o, v) in &ys {
            m.w32(o + 0xB, v);
        }
        m.w32(0x19_5CB8, common::hex(o[17]));
        if o[19] == "1" {
            m.w32(0x19_0DE8, m.r32(0x19_6DB4));
        }
        let ohs = common::hex(o[18]);
        if ohs != 0 {
            perturb(m, ohs);
        }
        m.w32(0x46C, clock);
        for c in ARROWS.iter().chain([1].iter()) {
            m.w8(KEYS + c, 0);
        }
        m.w8(0x12_AC00, 0);
        let mut made = vec![];
        let tail_at = if building {
            let spec: Vec<&str> = f[8].trim_start_matches("bld ").split(' ').collect();
            let mut i = 0;
            while i < spec.len() {
                match spec[i] {
                    "c" => {
                        let (parent, size, want) = (common::hex(spec[i + 1]), common::hex(spec[i + 2]), common::hex(spec[i + 3]));
                        let got = daggerfall::object::create_child(m, parent, 0, size).expect("create_child");
                        assert_eq!(got, want, "case {case}: the object made");
                        made.push((got, size));
                        i += 4;
                    }
                    _ => {
                        let at = common::hex(spec[i + 1]);
                        let h = spec[i + 2];
                        for k in (0..h.len()).step_by(2) {
                            m.w8(at + k as u32 / 2, u8::from_str_radix(&h[k..k + 2], 16).unwrap());
                        }
                        i += 3;
                    }
                }
            }
            9
        } else {
            8
        };
        m.w32(0xC_5404, common::hex(o[15]));
        m.w32(0x13_6911, common::hex(o[16]));
        let mut run = Run {
            d: &mut e.h,
            calls: vec![],
            events,
            mouse: (0, 0, 0),
            text: if text == "-" { vec![] } else { text.as_bytes().to_vec() },
            frames: 0,
            stale: f[tail_at]
                .split(' ')
                .collect::<Vec<_>>()
                .windows(2)
                .filter(|w| w[0] == "B")
                .map(|w| (0..w[1].len()).step_by(2).map(|i| u8::from_str_radix(&w[1][i..i + 2], 16).unwrap()).collect())
                .collect(),
        };
        let r = e.m.guard(|m| automap::screen(m, &mut run)).flatten();
        let m = &e.m;
        let out = match r {
            Some(()) => "ok",
            None if m.bounded() => "hang",
            None => "fault",
        };
        let xn = {
            let mut x = m.mem[0xC_0000..0x16_0000].to_vec();
            x[0xBA8..0xBAC].fill(0);
            x[0x7_2F64..0x7_2F68].fill(0);
            common::fnv(&x)
        };
        let dg = {
            let mut x = m.mem[0x17_0000..0x1B_6000].to_vec();
            x[0x4_53D8..0x4_5520].fill(0);
            x[0x2_6484..0x2_6488].fill(0);
            common::fnv(&x)
        };
        if let Ok(p) = std::env::var("AM_DUMP") {
            std::fs::write(format!("{p}.{case}.mem"), &m.mem[0xC_0000..0x1B_6000]).unwrap();
        }
        let nd = if m.r32(0x19_6DB4) != 0 { digest(m, m.r32(0x19_6DB4), 0x800) } else { 0 };
        let od = common::fnv(&objects(m));
        let got = format!(
            "{} | {} | dg {:08x} xn {:08x} notes {:08x} objs {:08x}",
            run.calls.join(" "),
            out,
            dg,
            xn,
            nd,
            od
        );
        let mut got = got;
        if building {
            let whole: Vec<u8> = made.iter().flat_map(|&(o, size)| m.mem[o as usize..(o + 0x47 + size) as usize].to_vec()).collect();
            got += &format!(" recs {:08x}", common::fnv(&whole));
        }
        let want = f[tail_at..].join(" | ");
        if got != want {
            bad.push(format!("case {case}:\n  want {want}\n  got  {got}"));
        }
        n += 1;
    }
    assert!(n > 0);
    assert!(bad.is_empty(), "{} of {n} differ:\n{}", bad.len(), bad.join("\n"));
}
