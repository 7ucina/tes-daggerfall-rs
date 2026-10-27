//! The text field's frame 8C5C9 (src/textfield.rs `frame`) against the
//! original's (harness/gen_typing.py): the scene session (Engine::scene),
//! the field set up on the case's text with 8C566 and the case's inputs
//! set, then its frames run with each frame's key; the answers, the mouse
//! shown (12B3ED, noted), the screen, the text, the kept text and the
//! field's and XnGine's state compared.
mod common;

use daggerfall::engine::{Defaults, Engine};
use daggerfall::machine::Machine;

const CASE_TEXT: u32 = 0x30_0000;
const STATE: [(u32, u32); 10] = [
    (0x1A_9AAC, 6),
    (0x19_5B94, 4),
    (0x19_5B8C, 4),
    (0x14_2307, 1),
    (0x12_B508, 1),
    (0x14_2928, 2),
    (0x14_292C, 2),
    (0x18_8A9B, 8),
    (0x18_8AA3, 1),
    (0x18_8ACC, 1),
];

/// The Engine's hooks with 12B3ED (the mouse shown) counted, not run.
struct Mouse<'a> {
    h: &'a mut Defaults,
    shown: u32,
}

impl daggerfall::picture::PictureHooks for Mouse<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if addr == 0x12_B3ED {
            self.shown += 1;
            return 0;
        }
        self.h.answer(m, addr, args)
    }
}

fn hex(s: &str) -> u32 {
    u32::from_str_radix(s, 16).unwrap()
}

#[test]
fn typing_matches_the_original() {
    let Some(img) = common::image() else { return };
    let mut e = Engine::scene_at(&img, None).expect("scene");
    let mem = e.m.mem.clone();
    let top = e.m.dpmi_top;
    let mut bad = Vec::new();
    let mut n = 0;
    let mut editors = 0;
    for line in common::vectors("typing.txt").lines() {
        if line.starts_with("editor ") {
            editors += 1;
            if let Some(b) = editor(&mut e, &mem, top, line) {
                bad.push(b);
            }
            continue;
        }
        let f: Vec<&str> = line.split(" | ").collect();
        let w: Vec<&str> = f[1].split(' ').collect();
        e.m.mem.copy_from_slice(&mem);
        e.m.dpmi_top = top;
        let text: Vec<u8> = (0..w[0].len() / 2).map(|i| hex(&w[0][2 * i..2 * i + 2]) as u8).collect();
        let m = &mut e.m;
        let scr = m.r32(0x14_3550) as usize;
        m.mem[scr..scr + 64000].copy_from_slice(&common::fill(hex(w[10]) as u64, 64000));
        let at = CASE_TEXT as usize;
        m.mem[at..at + 0x100].fill(0);
        m.mem[at..at + text.len()].copy_from_slice(&text);
        daggerfall::textfield::open(m, CASE_TEXT, hex(w[1]));
        m.w16(0x19_5F36, hex(w[2]) as u16);
        m.w16(0x19_5F38, hex(w[3]) as u16);
        if w[4] != "-" {
            m.w16(0x1A_9AAE, hex(w[4]) as u16);
        }
        if w[5] != "-" {
            m.w16(0x1A_9AAC, hex(w[5]) as u16);
        }
        m.w8(0x1A_9AB0, hex(w[6]) as u8);
        m.w8(0x12_B508, hex(w[7]) as u8);
        m.w8(0x46C, (m.r8(0x46C) & !4) | (hex(w[8]) as u8) << 2);
        m.w32(0x14_2388, hex(w[9]));
        let frames: Vec<Vec<u32>> = w[12].split(',').map(|f| f.split(':').map(hex).collect()).collect();
        let Engine { m, h, .. } = &mut e;
        let mut hk = Mouse { h, shown: 0 };
        // the answers so far are kept: a fault's line carries them too
        let mut answers = Vec::new();
        let r = m.guard(|m| {
            for fr in &frames {
                m.w8(0x14_2307, fr[0] as u8);
                for (a, &v) in [0x14_2353, 0x14_2355, 0x14_234F, 0x14_2357].iter().zip(&fr[1..]) {
                    m.w8(*a, v as u8);
                }
                answers.push(format!("{:x}", daggerfall::textfield::frame(m, &mut hk)?));
            }
            Some(())
        });
        let shown = hk.shown;
        let m = &e.m;
        // ok and a fault (memory as the fault left it) both carry the
        // state; a hang only its outcome
        let outcome = match r.flatten() {
            Some(()) if !m.faulted() => Some("ok"),
            _ if m.faulted() || m.latched() => Some("fault"),
            _ => None,
        };
        let got = match outcome {
            Some(o) => {
                let mut st = Vec::new();
                for &(a, k) in STATE.iter() {
                    st.extend_from_slice(&m.mem[a as usize..(a + k) as usize]);
                }
                format!(
                    "{o} | answers {} mouse {shown} | scr {:08x} text {:08x} kept {:08x} st {:08x}",
                    answers.join(","),
                    common::fnv(&m.mem[scr..scr + 64000]),
                    common::fnv(&m.mem[at..at + 0x100]),
                    common::fnv(&m.mem[0x19_0B44..0x19_0BE4]),
                    common::fnv(&st)
                )
            }
            None => "hang".to_string(),
        };
        let want = f[2..].join(" | ");
        let want = if want.starts_with("hang") { "hang".to_string() } else { want };
        if got != want {
            bad.push(format!("{}: want {want}, got {got}", f[0]));
        }
        n += 1;
    }
    assert!(n > 0 && editors > 0, "no cases");
    assert!(bad.is_empty(), "{} of {n} differ:\n{}", bad.len(), bad.join("\n"));
}

/// The editor's loop 8C2D7's calls: logged, doing nothing; the frame's
/// end CD31A plants the next key (none left: escape's).
struct Ed<'a> {
    h: &'a mut Defaults,
    calls: Vec<String>,
    keys: Vec<u8>,
    esc: u8,
}

impl daggerfall::picture::PictureHooks for Ed<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            0x12_B2EB | 0x12_B3ED | 0x14_4D00 | 0xC_DD81 | 0xC_D308 | 0xC_D31A => {
                self.calls.push(match addr {
                    0x14_4D00 => format!("144d00 {:x} {:x} {:x} {:x}", args[0], args[1], args[2], args[3]),
                    0xC_DD81 => format!("cdd81 {:x}", args[0]),
                    _ => format!("{addr:x}"),
                });
                if addr == 0xC_D31A {
                    let k = if self.keys.is_empty() { self.esc } else { self.keys.remove(0) };
                    m.w8(0x14_2307, k);
                }
                0
            }
            _ => self.h.answer(m, addr, args),
        }
    }
}

/// One editor line (gen_typing.py's second and third streams); a mismatch's message.
fn editor(e: &mut Engine, mem: &[u8], top: u32, line: &str) -> Option<String> {
    let f: Vec<&str> = line.split(" | ").collect();
    let w: Vec<&str> = f[1].split(' ').collect();
    e.m.mem.copy_from_slice(mem);
    e.m.dpmi_top = top;
    let text: Vec<u8> = (0..w[0].len() / 2).map(|i| hex(&w[0][2 * i..2 * i + 2]) as u8).collect();
    let v: Vec<u32> = w[1..11].iter().map(|s| hex(s)).collect();
    let (x, y, wd, ht, room) = (v[0], v[1], v[2], v[3], v[4]);
    let keys: Vec<u8> = if w[12] == "-" { Vec::new() } else { w[12].split(',').map(|k| hex(k) as u8).collect() };
    let m = &mut e.m;
    let scr = m.r32(0x14_3550) as usize;
    m.mem[scr..scr + 64000].copy_from_slice(&common::fill(v[9] as u64, 64000));
    let at = CASE_TEXT as usize;
    m.mem[at..at + 0x100].fill(0);
    m.mem[at..at + text.len()].copy_from_slice(&text);
    m.w8(0x1A_9AB0, v[5] as u8);
    m.w8(0x12_B508, v[6] as u8);
    m.w8(0x46C, (m.r8(0x46C) & !0x20) | (v[7] as u8) << 5);
    m.w32(0x14_2388, v[8]);
    // the third stream's memory checker noting byte
    let mc = w.get(13) == Some(&"mc");
    if mc {
        m.w8(0x18_8AAD, hex(w[14]) as u8);
    }
    // escape's scan code: the one the unshifted key table gives 1Bh for
    let tables = m.r32(0x14_2393);
    let esc = (0..0x80).find(|&k| m.r8(tables + k) == 0x1B).unwrap() as u8 + 1;
    let mut keys = keys.into_iter();
    m.w8(0x14_2307, keys.next().unwrap_or(0));
    let Engine { m, h, .. } = e;
    let mut hk = Ed { h, calls: Vec::new(), keys: keys.collect(), esc };
    let r = m.guard(|m| daggerfall::textfield::editor(m, &mut hk, CASE_TEXT, x, y, wd, ht, room)).flatten();
    let m = &e.m;
    let outcome = match r {
        Some(r) if !m.faulted() => format!("ok {r:x}"),
        _ => "fault -".to_string(),
    };
    let mut st = Vec::new();
    for &(a, k) in STATE.iter() {
        st.extend_from_slice(&m.mem[a as usize..(a + k) as usize]);
    }
    let mut got = format!(
        "{outcome} | {} | scr {:08x} text {:08x} kept {:08x} st {:08x}",
        if hk.calls.is_empty() { "-".to_string() } else { hk.calls.join(",") },
        common::fnv(&m.mem[scr..scr + 64000]),
        common::fnv(&m.mem[at..at + 0x100]),
        common::fnv(&m.mem[0x19_0B44..0x19_0BE4]),
        common::fnv(&st)
    );
    if mc {
        got += &format!(" mc {:08x}", common::fnv(&m.mem[0x18_8AB0..0x18_8AC0]));
    }
    let want = f[2..].join(" | ");
    if got != want { Some(format!("{}: want {want}, got {got}", f[0])) } else { None }
}
