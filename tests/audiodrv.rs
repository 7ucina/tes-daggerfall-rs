//! HMI's OPL3 MIDI driver against the original (harness/gen_audiodrv.py):
//! the init's writes, then each case's synthetic messages from the
//! post-init state.
use daggerfall::exe::Image;
use daggerfall::opl3drv::{Opl3Driver, Write};
mod common;

fn digest(w: &[Write]) -> String {
    let b: Vec<u8> = w.iter().flat_map(|&(p, v)| [p, v]).collect();
    format!("{:x} {:08x}", w.len(), common::fnv(&b))
}

/// The driver as sosez.c's init 11016 leaves it: loaded, initialised,
/// the controller resets SOS sends (7Bh, 07h, 79h on channels 0..15 but
/// 9) and both banks.
pub fn booted() -> Option<(Opl3Driver, String)> {
    common::image()?;
    let dir = Image::path().parent().unwrap().to_path_buf();
    let read = |n: &str| std::fs::read(dir.join(n)).unwrap_or_else(|e| panic!("{n}: {e}"));
    let mut d = Opl3Driver::from_file(&read("HMIMDRV.386")).expect("no OPL3 driver in HMIMDRV.386");
    d.init();
    for ch in (0..16u8).filter(|&c| c != 9) {
        for ctl in [0x7B, 0x07, 0x79] {
            d.send([0xB0 | ch, ctl, 0]);
        }
    }
    d.set_bank(read("MELODIC.BNK"));
    d.set_bank(read("DRUM.BNK"));
    let init = digest(&d.writes);
    d.writes.clear();
    Some((d, init))
}

fn hex(s: &str) -> u32 {
    u32::from_str_radix(s, 16).unwrap()
}

#[test]
fn matches_original() {
    let Some((base, init)) = booted() else { return };
    let text = common::vectors("audiodrv.txt");
    let mut lines = text.lines();
    let first = lines.next().unwrap();
    assert_eq!(first.split(" | ").nth(1).unwrap(), init, "init");
    let mut n = 0;
    for line in lines {
        let p: Vec<&str> = line.split(" | ").collect();
        let mut d = base.clone();
        for m in p[1].split_whitespace() {
            let v = hex(m);
            d.send([(v >> 16) as u8, (v >> 8) as u8, v as u8]);
        }
        assert_eq!(digest(&d.writes), p[2], "case {}: {}", p[0], p[1]);
        n += 1;
    }
    assert!(n >= 1000, "{n} cases");
}
