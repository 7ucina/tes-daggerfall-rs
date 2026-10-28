//! The town map's note editor under a front end's feed: the automap's key
//! outdoors in a town opens the town map (27A10, townmap.rs), a click on
//! a cell (28547) opens the editor 8C2D7 (textfield.rs) on the note's
//! buffer, and each frame the editor shows (CDD81) takes the front end's
//! next input, so the keys typed reach the field, enter ends it and the
//! note is added; escape then closes the map. Before, the editor's frame
//! was answered by default and took no input: it looped for ever.
mod common;

use std::cell::RefCell;
use std::rc::Rc;

use daggerfall::engine::{Engine, Input};

const AREA: u32 = 0x17_89FA;
/// The field's buffer pointer (textfield.rs's BUFFER) and the note's text
/// (townmap.rs's NAME).
const BUFFER: u32 = 0x19_5B94;
const NAME: u32 = 0x19_03A4;
const NOTE_X: u32 = 0x19_0D68;
const NOTE_Y: u32 = 0x19_0D6A;
/// The town map's notes changed (keep.rs's NOTES_CHANGED) and its notes
/// buffer (townmap.rs's NOTES).
const NOTES_CHANGED_ANY: u32 = 0x19_0CE5;
const NOTES: u32 = 0x19_5C44;

fn cstr(e: &Engine, at: u32) -> String {
    (0..).map(|i| e.m.r8(at + i)).take_while(|&c| c != 0).map(|c| c as char).collect()
}

#[test]
fn a_town_map_note_is_typed_under_a_feed() {
    let Some(img) = common::image() else { return };
    let mut e = Engine::scene_at(&img, Some((0x11, 0xB3, b't'))).expect("outdoors in a town");
    e.turn(&Input::default()).expect("a turn outdoors");
    assert_eq!(e.m.r8(AREA), 1, "outdoors");
    // the player inside the town's rectangle (arrive.rs's in_area): the
    // camera put a block in from the world record's corner
    let (cam, world) = (e.m.r32(0x19_5AA4), e.m.r32(0x19_5AC4));
    let (wx, wz) = (e.m.r32(world + 7), e.m.r32(world + 0xF));
    e.m.w32(cam + 7, wx + 0x800);
    e.m.w32(cam + 0xF, wz + 0x800);
    assert!(daggerfall::arrive::in_area(&e.m, e.m.r32(cam + 7), e.m.r32(cam + 0xF)), "in the town");
    // the scene's place is of kind 4, which has no town map ("Automap not
    // available here."): taken as a town's (kind 0) for the map
    let loc = e.m.r32(0x19_5BDC);
    assert_eq!(e.m.r8(loc + 0x22), 4, "the scene's place kind");
    e.m.w8(loc + 0x22, 0);
    e.m.w32(BUFFER, 0);
    e.m.w8(NAME, 0);
    // a cell on the map left of its labels; the button held until the
    // editor has the note's buffer, then the keys one frame down and one
    // up each (XnGine's handler notes a key as it goes down), enter, then
    // escape held three frames and let go
    let (cx, cy) = (40i32, 0x90i32);
    const TYPED: [u8; 4] = [0x1E, 0x30, 0x2E, 0x1C];
    let typed = TYPED;
    let frames = Rc::new(RefCell::new(0u32));
    let in_editor = Rc::new(RefCell::new(0u32));
    let after = Rc::new(RefCell::new(0u32));
    let (fr, ed, af) = (frames.clone(), in_editor.clone(), after.clone());
    e.h.feed = Some(Box::new(move |m| {
        *fr.borrow_mut() += 1;
        assert!(*fr.borrow() < 2000, "the map never closed");
        let at = Some((cx, cy));
        if m.r32(BUFFER) != NAME {
            return Input { left: true, at, ..Input::default() };
        }
        let mut k = ed.borrow_mut();
        let step = *k as usize;
        *k += 1;
        // the editor's first frame: its box (2, BFh, 12Ch x 9) cleared
        // in colour 0 by 144D00 (the cursor's line 0Ch on it at most)
        if step == 0 {
            let scr = m.r32(0x14_3550);
            let cleared = (0xBF..0xBF + 9u32)
                .flat_map(|y| (2..2 + 0x12Cu32).map(move |x| (x, y)))
                .filter(|&(x, y)| matches!(m.r8(scr + y * 320 + x), 0 | 0xC))
                .count();
            assert_eq!(cleared, 0x12C * 9, "the editor's box cleared");
        }
        if step < 2 * typed.len() {
            let keys = if step % 2 == 1 { vec![typed[step / 2]] } else { vec![] };
            return Input { keys, at, ..Input::default() };
        }
        let mut a = af.borrow_mut();
        *a += 1;
        let keys = if (2..5).contains(&*a) { vec![0x01] } else { vec![] };
        Input { keys, at, ..Input::default() }
    }));
    let (m, h) = (&mut e.m, &mut e.h);
    h.answer(m, 0x2_6904, &[]);
    assert!(!e.m.faulted(), "no fault");
    assert_eq!(e.m.r32(BUFFER), NAME, "the editor ran on the note's buffer");
    assert!(*in_editor.borrow() as usize >= 2 * TYPED.len(), "every key fed to the editor");
    assert!(*after.borrow() >= 5, "escape fed and let go after the note");
    // the notes (2839E's list from [195C44] + 4: x, y words and the text)
    // hold the typed note at the clicked cell, (x - 10) / 2 from the
    // map's left as 28547 notes it ([1903A4] is the notes file's name by
    // the map's close)
    let mut notes = vec![];
    let mut p = e.m.r32(NOTES) + 4;
    while e.m.r16(p) != 0 {
        let text = cstr(&e, p + 4);
        notes.push((e.m.r16(p) as i16 as i32, e.m.r16(p + 2) as i16 as i32, text.clone()));
        p += text.len() as u32 + 5;
    }
    let left = e.m.r32(0x19_6D88) as i32;
    let (nx, ny) = (e.m.r16(NOTE_X) as i16 as i32, e.m.r16(NOTE_Y) as i16 as i32);
    assert_eq!(nx, (cx - 10) / 2 + left, "the clicked cell");
    let typed: Vec<_> = notes.iter().filter(|n| n.2.eq_ignore_ascii_case("abc")).collect();
    assert_eq!(typed.len(), 1, "the typed note among the notes: {notes:?}");
    assert_eq!((typed[0].0, typed[0].1), (nx, ny), "the note at the clicked cell");
    assert_eq!(e.m.r8(NOTES_CHANGED_ANY), 1, "the map's notes changed");
    assert_eq!(e.m.r8(0x14_2309), 0, "escape let go");
    let d = e.defaulted();
    // the box's clear 144D00 too (screen.rs's fill)
    for a in [0x2_7A10u32, 0x2_8547, 0x8_C2D7, 0x14_4D00] {
        assert_eq!(d.get(&a), None, "{a:x} runs as the port");
    }
}
