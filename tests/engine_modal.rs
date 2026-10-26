//! The Engine runs more of the game's screens as the ports: the paper doll
//! on the character sheet (58E15), the spellbook (417C8 / 4193C), the
//! options (4330A / 433DA), the item maker (55E35 / 56004), and the modal
//! message box (3EC2A), whose own loop takes the front end's input frame
//! by frame (`Defaults::feed`).
mod common;

use std::cell::RefCell;
use std::rc::Rc;

use daggerfall::engine::{Engine, Input, Options};

const MODE: u32 = 0x19_6274;
const SCREEN: u32 = 0x14_3550;
const PLAYER: u32 = 0x19_5BE0;

/// The frames a feed was shown: the mode and the screen.
type Shown = Rc<RefCell<Vec<(u8, Vec<u8>)>>>;

fn screen(e: &Engine) -> Vec<u8> {
    let at = e.m.r32(SCREEN) as usize;
    e.m.mem[at..at + 64000].to_vec()
}

fn new_game() -> Option<Engine> {
    let img = common::image()?;
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    e.turn(&Input::default()).expect("a turn in the world");
    Some(e)
}

fn arena2(name: &str) -> Vec<u8> {
    let exe = daggerfall::exe::Image::path();
    std::fs::read(exe.parent().unwrap().join("ARENA2").join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// A picture file (x, y, width, height words, the bytes from +0Ch): how
/// many of its nonzero bytes are on the screen where it says, of how many.
fn on_screen(shown: &[u8], pic: &[u8]) -> (usize, usize) {
    let w16 = |i: usize| u16::from_le_bytes([pic[i], pic[i + 1]]) as usize;
    let (x0, y0, w, h) = (w16(0), w16(2), w16(4), w16(6));
    let (mut same, mut drawn) = (0, 0);
    for y in 0..h {
        for x in 0..w {
            let c = pic[0xC + y * w + x];
            if c != 0 && x0 + x < 320 && y0 + y < 200 {
                drawn += 1;
                same += (shown[(y0 + y) * 320 + x0 + x] == c) as usize;
            }
        }
    }
    (same, drawn)
}

/// Press the binding of `action`; the mode it opens; a turn with the
/// screen up (its screen returned); then `close` pressed closes it.
fn open_and_close(e: &mut Engine, press: Input, mode: u8, close: u8) -> Vec<u8> {
    e.turn(&press).expect("the turn the key opens it");
    assert_eq!(e.m.r8(MODE), mode, "the screen opens");
    e.turn(&Input::default()).expect("a turn with the screen up");
    let shown = screen(e);
    e.turn(&Input { keys: vec![close], ..Input::default() }).expect("the closing key");
    e.turn(&Input::default()).expect("a turn after");
    assert_eq!(e.m.r8(MODE), 0, "the key closes it");
    shown
}

/// The paper doll is drawn for real into the sheet's right panel, and the
/// character's maxima are its attributes as made (generate.c's last
/// copy), so the sheet shows them as they are.
#[test]
fn the_sheet_shows_the_doll_and_the_attributes() {
    let Some(mut e) = new_game() else { return };
    let p = e.m.r32(PLAYER);
    for i in 0..8 {
        assert_eq!(e.m.r16(p + 0x20 + 2 * i), 50);
        assert_eq!(e.m.r16(p + 0x30 + 2 * i), 50, "attribute {i}'s maximum");
    }
    let press = e.input_for(&[0x24]);
    let shown = open_and_close(&mut e, press, 3, 0x01);
    // the doll's panel (x 180..316, y 8..192): a picture, not a plain fill
    let mut seen = [false; 256];
    for y in 8..192 {
        for x in 180..316 {
            seen[shown[y * 320 + x] as usize] = true;
        }
    }
    let colours = seen.iter().filter(|&&s| s).count();
    assert!(colours > 40, "the doll's panel is drawn ({colours} colours)");
    assert_eq!(e.defaulted().get(&0x5_8E15), None, "the doll is drawn by the port");
}

/// A spellbook (item 1Bh/0) with the game's first named spell under it.
fn give_spellbook(e: &mut Engine) {
    let m = &mut e.m;
    let player = m.r32(0x19_5AA0);
    let book = daggerfall::object::create_child(m, player, 0, 0x6B).expect("the book");
    m.w8(book, 2);
    m.w16(book + 0x67, 0x1B);
    m.w16(book + 0x69, 0);
    let spell = daggerfall::object::create_child(m, book, 0, 0x59).expect("the spell");
    m.w8(spell, 9);
    let list = m.r32(0x19_5B04);
    let rec = (0..0x40).map(|i| list + i * 0x59).find(|&r| m.r8(r + 0x2F) != 0).expect("a named spell");
    for i in 0..0x59 {
        m.w8(spell + 0x47 + i, m.r8(rec + i));
    }
}

/// The spellbook opens on its binding (action 1Ch, 417C8), its frame
/// (4193C) draws SPBK00I0.IMG with the spell, and Escape closes it.
#[test]
fn the_spellbook_opens_draws_and_closes() {
    let Some(mut e) = new_game() else { return };
    give_spellbook(&mut e);
    let press = e.input_for(&[0x1C]);
    assert!(!press.keys.is_empty(), "the book's action is bound to a key");
    let shown = open_and_close(&mut e, press, 5, 0x01);
    let (same, drawn) = on_screen(&shown, &arena2("SPBK00I0.IMG"));
    assert!(same * 10 > drawn * 8, "the book's picture is on the screen ({same} of {drawn})");
    let d = e.defaulted();
    assert_eq!(d.get(&0x4_193C), None, "the book's frame is the port's");
    assert_eq!(d.get(&0x4_17C8), None, "the book is opened by the port");
}

/// Escape in the world opens the options (433DA's 4330A), drawn over the
/// screen; Escape again closes them.
#[test]
fn the_options_open_draw_and_close() {
    let Some(mut e) = new_game() else { return };
    let shown = open_and_close(&mut e, Input { keys: vec![0x01], ..Input::default() }, 7, 0x01);
    let (same, drawn) = on_screen(&shown, &arena2("OPTN00I0.IMG"));
    assert!(same * 10 > drawn * 9, "the options' picture is on the screen ({same} of {drawn})");
    assert_eq!(e.defaulted().get(&0x4_33DA), None, "the options are the port's");
}

/// The item maker (55E35 opens it, as a guild's service does) is drawn
/// and closes on Escape.
#[test]
fn the_item_maker_opens_draws_and_closes() {
    let Some(mut e) = new_game() else { return };
    let before = screen(&e);
    let (m, h) = (&mut e.m, &mut e.h);
    assert_eq!(h.answer(m, 0x5_5E35, &[1]), 1, "the maker opens");
    e.turn(&Input::default()).expect("a turn with the maker up");
    assert_eq!(e.m.r8(MODE), 0xA);
    let shown = screen(&e);
    let changed = shown.iter().zip(&before).filter(|(a, b)| a != b).count();
    assert!(changed > 20000, "the maker is drawn ({changed} pixels)");
    e.turn(&Input { keys: vec![0x01], ..Input::default() }).expect("escape");
    e.turn(&Input::default()).expect("a turn after");
    assert_eq!(e.m.r8(MODE), 0, "escape closes the maker");
    assert_eq!(e.defaulted().get(&0x5_6004), None, "the maker is the port's");
}

/// Opened as the game's banker and book use do (6B376 forced, 59B7B of
/// book 0), the bank and the book reader are drawn and Escape closes
/// them (6B510, 59E2B: the book's file closed again).
#[test]
fn the_bank_and_a_book_open_draw_and_close() {
    let Some(mut e) = new_game() else { return };
    let before = screen(&e);
    let (m, h) = (&mut e.m, &mut e.h);
    assert_eq!(h.answer(m, 0x6_B376, &[1]), 1, "the bank opens");
    let shown = open_and_close(&mut e, Input::default(), 0xF, 0x01);
    let changed = shown.iter().zip(&before).filter(|(a, b)| a != b).count();
    assert!(changed > 20000, "the bank is drawn ({changed} pixels)");
    let (same, drawn) = on_screen(&shown, &arena2("BANK00I0.IMG"));
    assert!(same * 10 > drawn * 8, "the bank's background is on the screen ({same} of {drawn})");
    let (m, h) = (&mut e.m, &mut e.h);
    h.answer(m, 0x5_9B7B, &[0]);
    let handle = e.m.r16(daggerfall::book::HANDLE) as i16;
    assert!(handle > 4, "book 0's file is open ({handle})");
    let shown = open_and_close(&mut e, Input::default(), 0xB, 0x01);
    // BOOK00I0.IMG (no header) copied whole under the page's text
    let back = arena2("BOOK00I0.IMG");
    let same = back.iter().zip(&shown).filter(|(a, b)| a == b).count();
    assert!(same * 10 > 64000 * 7, "the book's background is on the screen ({same} of 64000)");
    assert_eq!(e.m.r16(daggerfall::book::HANDLE), 0, "the book is closed");
    let d = e.defaulted();
    for a in [0x6_B376, 0x6_B510, 0x5_9B7B, 0x5_9E2B] {
        assert_eq!(d.get(&a), None, "{a:x} is the port's");
    }
}

/// A message box (3EC2A) with a feed: its loop shows each frame to the
/// front end and takes its input; Enter ends it. Without a feed the box's
/// text is only noted.
#[test]
fn a_message_box_takes_the_fed_input() {
    let Some(mut e) = new_game() else { return };
    let text = 0x3F_2000;
    for (i, b) in b"Hello from the box.\0".iter().enumerate() {
        e.m.w8(text + i as u32, *b);
    }
    let (m, h) = (&mut e.m, &mut e.h);
    h.answer(m, 0x3_EC2A, &[text, 1]);
    assert_eq!(e.m.r8(MODE), 0, "no feed: no box");
    assert_eq!(e.h.messages.last().map(String::as_str), Some("Hello from the box."));
    let frames: Shown = Rc::default();
    let seen = frames.clone();
    e.h.feed = Some(Box::new(move |m| {
        let at = m.r32(SCREEN) as usize;
        let mut f = seen.borrow_mut();
        f.push((m.r8(MODE), m.mem[at..at + 64000].to_vec()));
        // Enter held on the fourth frame only
        Input { keys: if f.len() == 4 { vec![0x1C] } else { vec![] }, ..Input::default() }
    }));
    let before = screen(&e);
    let (m, h) = (&mut e.m, &mut e.h);
    h.answer(m, 0x3_EC2A, &[text, 1]);
    let f = frames.borrow();
    // the frame Enter is read in closes the box, and 3F25E's loop still
    // shows that frame (CDD81 follows the box's frame)
    let modes: Vec<u8> = f.iter().map(|(mode, _)| *mode).collect();
    assert_eq!(modes, [8, 8, 8, 8, 0], "the box's frames, then the one that closed it");
    assert!(f[0].1 != before, "the box is drawn over the screen");
    assert_eq!(e.m.r8(MODE), 0, "Enter ended the box");
    assert_eq!(e.m.r8(0x19_6270), 0, "no box is up");
    assert_eq!(e.defaulted().get(&0x3_EC2A), Some(&1), "only the box without a feed was a default");
}

/// The magic-item list opens on the "use magic item" action (1Fh, 5D74A)
/// with an item that has a use left in the pack, its frame (5D876) draws
/// MAIN02I0.IMG over the screen, and Escape closes it (5D97C).
#[test]
fn the_magic_item_list_opens_draws_and_closes() {
    let Some(mut e) = new_game() else { return };
    let m = &mut e.m;
    let player = m.r32(0x19_5AA0);
    let ring = daggerfall::object::create_child(m, player, 0, 0x6B).expect("the item");
    m.w8(ring, 2);
    for (i, &c) in b"Ring\0".iter().enumerate() {
        m.w8(ring + 0x47 + i as u32, c);
    }
    m.w16(ring + 0x67, 2);
    m.w16(ring + 0x69, 0);
    m.w16(ring + 0x47 + 0x43, 0);
    m.w16(ring + 0x47 + 0x47, 0xFFFF);
    let press = e.input_for(&[0x1F]);
    assert!(!press.keys.is_empty() || press.left || press.right, "the action is bound");
    e.turn(&press).expect("the turn the key opens it");
    assert_ne!(e.m.r8(0x19_40D4) & 0x20, 0, "the list is up");
    assert_eq!(e.m.r16(0x19_0D64), 1, "the item is listed");
    e.turn(&Input::default()).expect("a turn with the list up");
    let (same, drawn) = on_screen(&screen(&e), &arena2("MAIN02I0.IMG"));
    assert!(same * 10 > drawn * 8, "the list's picture is on the screen ({same} of {drawn})");
    e.turn(&Input { keys: vec![0x01], ..Input::default() }).expect("escape");
    assert_eq!(e.m.r8(0x19_40D4) & 0x20, 0, "escape closes the list");
    let d = e.defaulted();
    assert_eq!(d.get(&0x5_D876), None, "the list's frame is the port's");
    assert_eq!(d.get(&0x5_D74A), None, "the list is opened by the port");
}
