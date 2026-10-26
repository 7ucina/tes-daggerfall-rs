//! The original's music as OPL writes (harness/gen_audioopl.py), checked
//! end to end: the driver's init and sosez's controller resets against
//! each song's first OPL writes, then each whole song: the sequencer
//! (src/sos.rs, set up from tests/vectors/audioseq.txt's start state)
//! feeding the driver (src/opl3drv.rs) for 2000 timer interrupts, the OPL
//! writes digested per 500 as the original's.
use daggerfall::exe::Image;
use daggerfall::opl3drv::Opl3Driver;
use std::cell::RefCell;
mod common;
mod sosrun;

#[test]
fn driver_init_matches_every_song() {
    if common::image().is_none() {
        return;
    }
    let dir = Image::path().parent().unwrap().to_path_buf();
    let read = |n: &str| std::fs::read(dir.join(n)).unwrap_or_else(|e| panic!("{n}: {e}"));
    let mut d = Opl3Driver::from_file(&read("HMIMDRV.386")).expect("no OPL3 driver");
    d.init();
    for ch in (0..16u8).filter(|&c| c != 9) {
        for ctl in [0x7B, 0x07, 0x79] {
            d.send([0xB0 | ch, ctl, 0]);
        }
    }
    d.set_bank(read("MELODIC.BNK"));
    d.set_bank(read("DRUM.BNK"));
    let got: Vec<String> = d.writes.iter().map(|&(p, v)| format!("{p:x}.{v:02x}")).collect();
    let mut n = 0;
    for line in common::vectors("audioopl.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let first: Vec<&str> = p[3].split_whitespace().collect();
        assert!(first.len() >= got.len(), "{}", p[0]);
        assert_eq!(&first[..got.len()], &got[..], "{}: the writes before the song", p[0]);
        n += 1;
    }
    assert_eq!(n, 24);
}

#[test]
fn songs_match_every_song() {
    let Some(img) = common::image() else { return };
    let dir = Image::path().parent().unwrap().to_path_buf();
    let read = |n: &str| std::fs::read(dir.join(n)).unwrap_or_else(|e| panic!("{n}: {e}"));
    let (drv, mel, drum, bsa) = (read("HMIMDRV.386"), read("MELODIC.BNK"), read("DRUM.BNK"), read("ARENA2/MIDI.BSA"));
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let fresh = m.mem.clone();
    let seq = common::vectors("audioseq.txt").lines();
    let mut n = 0;
    for (line, start) in common::vectors("audioopl.txt").lines().zip(seq) {
        m.mem.copy_from_slice(&fresh);
        let p: Vec<&str> = line.split(" | ").collect();
        let d = RefCell::new(Opl3Driver::from_file(&drv).expect("no OPL3 driver"));
        d.borrow_mut().init();
        let mut h = sosrun::Hooks { sink: |msg| d.borrow_mut().send(msg), allocs: Vec::new(), calls: Vec::new() };
        sosrun::start(&mut m, &mut h, start, &bsa);
        d.borrow_mut().set_bank(mel.clone());
        d.borrow_mut().set_bank(drum.clone());
        let mut blocks = Vec::new();
        let mut from = d.borrow().writes.len();
        for i in 0..2000 {
            daggerfall::sos::irq(&mut m, &mut h);
            if (i + 1) % 500 == 0 {
                let w = &d.borrow().writes;
                let b: Vec<u8> = w[from..].iter().flat_map(|&(port, v)| {
                    let [a, b] = (0x388 + port as u16).to_le_bytes();
                    [a, b, v]
                }).collect();
                blocks.push(format!("{:x}:{:08x}", w.len() - from, common::fnv(&b)));
                from = w.len();
            }
        }
        assert_eq!(blocks.join(" "), p[4], "{}: the OPL writes", p[0]);
        let counts: Vec<&str> = p[2].split(' ').collect();
        assert_eq!(format!("{:x}", d.borrow().writes.len()), counts[1], "{}: all OPL writes", p[0]);
        assert!(h.calls.is_empty(), "{}: unported calls {:x?}", p[0], h.calls);
        n += 1;
    }
    assert_eq!(n, 24);
}
