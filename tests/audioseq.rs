//! HMI SOS's sequencer (src/sos.rs) against the original
//! (harness/gen_audioseq.py): per song, from the recorded start state
//! (tests/sosrun), the channel records' 45 resets, the state after the
//! load and start, then 2000 timer interrupts (more for a song whose
//! first song-level jump, B1437, comes later: past it), the messages the
//! device gets digested per 500.
use daggerfall::exe::Image;
use daggerfall::sos;
use std::cell::{Cell, RefCell};
mod common;
mod sosrun;
use common::fnv;

fn digest(msgs: &[(u32, [u8; 3])]) -> String {
    let mut b = Vec::new();
    for (t, m) in msgs {
        b.extend_from_slice(&(*t as u16).to_le_bytes());
        b.extend_from_slice(m);
    }
    format!("{:x}:{:08x}", msgs.len(), fnv(&b))
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let bsa = std::fs::read(Image::path().parent().unwrap().join("ARENA2").join("MIDI.BSA")).unwrap();
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let fresh = m.mem.clone();
    let mut n = 0;
    for line in common::vectors("audioseq.txt").lines() {
        m.mem.copy_from_slice(&fresh);
        let p: Vec<&str> = line.split(" | ").collect();
        let name = p[0];
        let msgs = RefCell::new(Vec::new());
        let tick = Cell::new(0u32);
        let mut h = sosrun::Hooks::new(|msg| msgs.borrow_mut().push((tick.get(), msg)));
        let (song, size, slot) = sosrun::start(&mut m, &mut h, line, &bsa);
        assert_eq!(digest(&msgs.borrow()), p[2], "{name}: the resets");
        let head: Vec<u32> = p[1].split(' ').map(sosrun::hex).collect();
        assert_eq!(slot, head[1], "{name}: the handle");
        // the state after the start: the song, its note list and channel
        // table, the channel records, the timer's arrays
        let chan = sosrun::hex(sosrun::state(line)["chan"]);
        let state = |m: &daggerfall::machine::Machine| {
            let rd = |a: u32, k: u32| m.mem[a as usize..(a + k) as usize].to_vec();
            let mut b = rd(song, size);
            b.extend(rd(m.r32(song + 0xDE), m.r16(song + 0xE2) as u32 * 0x12));
            b.extend(rd(m.r32(song + 0xF8), m.r16(song + 0xE6) as u32 * 5 + 1));
            b.extend(rd(chan, m.r8(chan) as u32 * 0x24 + 1));
            b.extend(rd(sos::TIMER_FLAGS, 0x18C));
            b
        };
        assert_eq!(format!("{:08x}", fnv(&state(&m))), p[5], "{name}: the state after the start");
        let mut blocks = Vec::new();
        let mut from = msgs.borrow().len();
        let ticks = p[3].split(' ').count() as u32 * 500;
        for i in 0..ticks {
            tick.set(i);
            sos::irq(&mut m, &mut h);
            if (i + 1) % 500 == 0 {
                let all = msgs.borrow();
                blocks.push(digest(&all[from..]));
                from = all.len();
            }
        }
        assert_eq!(blocks.join(" "), p[3], "{name}: the messages");
        // the state after the last tick, with the device entry's flags and id
        let mut b = state(&m);
        b.extend_from_slice(&m.mem[sos::DEVICES as usize - 3..sos::DEVICES as usize + 4]);
        assert_eq!(format!("{:08x}", fnv(&b)), p[6], "{name}: the state after the last tick");
        assert_eq!(format!("{:08x}", fnv(&h.lens)), p[7], "{name}: the messages' lengths");
        assert!(h.calls.is_empty(), "{name}: unported calls {:x?}", h.calls);
        n += 1;
    }
    assert_eq!(n, 24);
}
