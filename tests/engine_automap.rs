//! The Engine opens the automap (26904, src/automap.rs) on the game's key
//! (action 1Ah) in the new game's dungeon: its frames go to the front
//! end's feed with the map's art and the 3D map drawn, escape closes it,
//! and its pictures are freed. Without a feed it stays a default.
mod common;

use std::cell::RefCell;
use std::rc::Rc;

use daggerfall::engine::{Engine, Input, Options};

const SCREEN: u32 = 0x14_3550;
const FREED: u32 = 0x9797_9797;

#[test]
fn the_automap_opens_draws_and_closes() {
    let Some(img) = common::image() else { return };
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    e.turn(&Input::default()).expect("a turn in the world");
    assert_eq!(e.m.r8(0x17_89FA), 3, "the new game starts in a dungeon");
    let (m, h) = (&mut e.m, &mut e.h);
    h.answer(m, 0x2_6904, &[]);
    assert_eq!(e.defaulted().get(&0x2_6904), Some(&1), "no feed: a default");
    // everything shown (the cheat), and the frame's view left the redraw flag clear
    e.m.w8(0x19_5AE8, e.m.r8(0x19_5AE8) | 0x10);
    let frames: Rc<RefCell<Vec<Vec<u8>>>> = Rc::default();
    let seen = frames.clone();
    e.h.feed = Some(Box::new(move |m| {
        let at = m.r32(SCREEN) as usize;
        let mut f = seen.borrow_mut();
        f.push(m.mem[at..at + 64000].to_vec());
        // the left arrow on the second frame, escape on the third
        let keys = match f.len() {
            2 => vec![0x4B],
            3 => vec![0x01],
            _ => vec![],
        };
        Input { keys, ..Input::default() }
    }));
    let before = e.m.r32(0x19_0DE4);
    let (m, h) = (&mut e.m, &mut e.h);
    h.answer(m, 0x2_6904, &[]);
    let f = frames.borrow();
    assert!(f.len() >= 4, "frames until escape: {}", f.len());
    // the panel's buttons (AMAP01I0) at the bottom of every frame
    let panel = std::fs::read(daggerfall::exe::Image::path().parent().unwrap().join("ARENA2").join("AMAP01I0.IMG"))
        .expect("AMAP01I0.IMG");
    let w16 = |i: usize| u16::from_le_bytes([panel[i], panel[i + 1]]) as usize;
    let (x0, y0, w) = (w16(0), w16(2), w16(4));
    let row = &panel[0xC + 10 * w..0xC + 11 * w];
    assert_eq!(&f[0][(y0 + 10) * 320 + x0..(y0 + 10) * 320 + x0 + w], row, "the panel is drawn");
    // the 3D map: the view's window (A0h, 54h half-sizes about the middle)
    // isn't the plain background any more
    let bg = std::fs::read(daggerfall::exe::Image::path().parent().unwrap().join("ARENA2").join("AMAP00I0.IMG"))
        .expect("AMAP00I0.IMG");
    let differ = (0..0xA8 * 320).filter(|&i| f[0][i] != bg[i]).count();
    assert!(differ > 1000, "the 3D map drawn over the background ({differ} pixels)");
    assert_ne!(f[1], f[2], "the arrow panned the map");
    assert_eq!(e.m.r8(0x14_2309), 0, "escape let go");
    assert_eq!(e.m.r32(0x19_0DE4), FREED, "the background freed (was {before:x})");
    assert_eq!(e.m.r32(0x19_0E18), FREED, "the panel freed");
    assert_eq!(e.m.r8(0x1A_5C25), 0, "the markers back off");
}
