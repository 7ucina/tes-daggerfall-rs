//! The Engine's text field (the travel map's find prompt, a riddle's
//! answer): set up through its route 8C566, then frames of 8C5C9 with
//! keys as XnGine's keyboard handler leaves them, through the Engine's own
//! key tables.
mod common;

use daggerfall::engine::Engine;

const BUF: u32 = 0x30_0000;

/// One frame of the field with the key `scan` just pressed.
fn frame(e: &mut Engine, scan: u8) -> u32 {
    e.m.w8(0x14_2307, scan);
    e.h.answer(&mut e.m, 0x8_C5C9, &[])
}

fn text(e: &Engine) -> String {
    let at = BUF as usize;
    let end = e.m.mem[at..at + 0x40].iter().position(|&b| b == 0).unwrap();
    String::from_utf8_lossy(&e.m.mem[at..at + end]).into_owned()
}

#[test]
fn typing_into_the_field() {
    let Some(img) = common::image() else { return };
    let mut e = Engine::scene_at(&img, None).expect("scene");
    e.m.w8(BUF, 0);
    e.h.answer(&mut e.m, 0x8_C566, &[BUF, 0x20]);
    // "da", a backspace, "ggerfall": each key read once
    for &k in &[0x20u8, 0x1E, 0x0E, 0x1E, 0x22, 0x22, 0x12, 0x13, 0x21, 0x1E, 0x26, 0x26] {
        assert_eq!(frame(&mut e, k), 0, "still typing");
        assert_eq!(e.m.r8(0x14_2307), 0, "the key taken");
    }
    assert_eq!(text(&e), "daggerfall");
    // no key: nothing changes
    assert_eq!(frame(&mut e, 0), 0);
    assert_eq!(text(&e), "daggerfall");
    // left shift held: capitals; home then a letter goes in first
    e.m.w32(0x14_2388, 1);
    e.m.w8(0x14_2308 + 0x47, 1);
    assert_eq!(frame(&mut e, 0), 0);
    e.m.w8(0x14_2308 + 0x47, 0);
    assert_eq!(e.m.r16(0x1A_9AAE), 0, "home");
    assert_eq!(frame(&mut e, 0x20), 0);
    assert_eq!(text(&e), "Ddaggerfall");
    e.m.w32(0x14_2388, 0);
    // escape: the text as it was when the field opened, answer 2
    assert_eq!(frame(&mut e, 0x01), 2);
    assert_eq!(text(&e), "");
    // digits and enter: the number answered (1) and kept in [195B8C]
    e.h.answer(&mut e.m, 0x8_C566, &[BUF, 0x20]);
    for &k in &[0x02u8, 0x03, 0x04] {
        frame(&mut e, k);
    }
    assert_eq!(text(&e), "123");
    assert_eq!(frame(&mut e, 0x1C), 1);
    assert_eq!(e.m.r32(daggerfall::textfield::NUMBER), 123);
}
