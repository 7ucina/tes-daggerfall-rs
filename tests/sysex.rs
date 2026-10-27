//! SOS's sysex arm (src/sos.rs's event, A77EB's F0h with A6CB3 and A609F)
//! against the original (harness/gen_sysex.py): a song set up as
//! tests/audioseq.rs does, `k` timer interrupts, one playing track's
//! stream moved to a buffer holding one or two sysex events and then its
//! own stream, 300 more interrupts.
use daggerfall::exe::Image;
use daggerfall::sos;
use std::cell::RefCell;
mod common;
mod sosrun;
use common::fnv;
use sosrun::hex;

const SCRATCH: u32 = 0x32_0000;
const COPY: u32 = 0x8000;

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let bsa = std::fs::read(Image::path().parent().unwrap().join("ARENA2").join("MIDI.BSA")).unwrap();
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let fresh = m.mem.clone();
    let mut n = 0;
    for line in common::vectors("sysex.txt").lines() {
        m.mem.copy_from_slice(&fresh);
        let p: Vec<&str> = line.split(" | ").collect();
        let case = p[1];
        let msgs = RefCell::new(Vec::new());
        let mut h = sosrun::Hooks::new(|msg| msgs.borrow_mut().push(msg));
        // the start state is the line's fifth field in audioseq's layout
        let shifted = [p[0], p[1], p[2], p[3], p[5]].join(" | ");
        let (song, size, _) = sosrun::start(&mut m, &mut h, &shifted, &bsa);
        let chan = hex(sosrun::state(&shifted)["chan"]);
        let k: u32 = case.split(' ').nth(1).unwrap().parse().unwrap();
        for _ in 0..k {
            sos::irq(&mut m, &mut h);
        }
        let t = m.r32(m.r32(song + 0xE8) + 4 * hex(p[2]));
        let old = m.r32(t + 0x5B);
        // hex, a run of one byte as COUNT*BYTE between '+'s
        let mut pre = Vec::new();
        for part in p[4].split('+') {
            match part.split_once('*') {
                Some((count, b)) => pre.extend(std::iter::repeat_n(hex(b) as u8, hex(count) as usize)),
                None => pre.extend((0..part.len() / 2).map(|i| hex(&part[2 * i..2 * i + 2]) as u8)),
            }
        }
        let s = SCRATCH as usize;
        m.mem[s..s + pre.len()].copy_from_slice(&pre);
        let rest = m.mem[old as usize..(old + COPY) as usize].to_vec();
        m.mem[s + pre.len()..s + pre.len() + COPY as usize].copy_from_slice(&rest);
        m.w32(t + 0x5B, SCRATCH);
        m.w32(t + 0x53, hex(p[3]));
        msgs.borrow_mut().clear();
        h.lens.clear();
        for _ in 0..300 {
            sos::irq(&mut m, &mut h);
        }
        let ms = msgs.borrow();
        assert_eq!(format!("{:x}:{:08x}", ms.len(), fnv(&ms.concat())), p[6], "case {case}: the messages");
        assert_eq!(format!("{:08x}", fnv(&h.lens)), p[7], "case {case}: their lengths");
        let rd = |a: u32, k: u32| m.mem[a as usize..(a + k) as usize].to_vec();
        let mut b = rd(song, size);
        b.extend(rd(m.r32(song + 0xDE), m.r16(song + 0xE2) as u32 * 0x12));
        b.extend(rd(m.r32(song + 0xF8), m.r16(song + 0xE6) as u32 * 5 + 1));
        b.extend(rd(chan, m.r8(chan) as u32 * 0x24 + 1));
        b.extend(rd(sos::TIMER_FLAGS, 0x18C));
        assert_eq!(format!("{:08x}", fnv(&b)), p[8], "case {case}: the state after");
        assert!(h.calls.is_empty(), "case {case}: unported calls {:x?}", h.calls);
        n += 1;
    }
    assert_eq!(n, 60);
}
