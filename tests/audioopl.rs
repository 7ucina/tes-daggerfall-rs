//! The original's music as OPL writes (harness/gen_audioopl.py), checked
//! as far as the port reaches: the driver's init and sosez's controller
//! resets before a song plays, against each song's first OPL writes.
//!
//! The song itself (HMI's SOS sequencer: song parse, timer events, the
//! event handler A77EB) is not ported yet; its target at the driver
//! boundary is tests/vectors/audioseq.txt, and the driver half is checked
//! on its own by tests/audiodrv.rs. Once the sequencer lands, this test
//! replays each song's 2000 ticks and compares the per-500-tick digests.
use daggerfall::exe::Image;
use daggerfall::opl3drv::Opl3Driver;
mod common;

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
