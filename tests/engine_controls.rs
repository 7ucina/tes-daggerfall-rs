//! The Engine's key bindings: a new game has init.c's (controls.rs): the
//! shipped Z.CFG names `controls betaplyr.dat`, so the bindings and
//! settings come from ARENA2\BETAPLYR.DAT (36h bytes of settings, then
//! the 26h bindings), and `input_for` presses actions by them.
mod common;

use daggerfall::engine::{Engine, Input, Options, ACTIONS};

#[test]
fn new_game_reads_betaplyr_dat() {
    let Some(img) = common::image() else { return };
    let root = img.path.as_deref().and_then(daggerfall::dos::root_for).unwrap();
    let file = std::fs::read(root.join("DAGGER/ARENA2/BETAPLYR.DAT")).expect("BETAPLYR.DAT");
    let e = Engine::new_game(&img, &Options::default()).expect("new game");
    let bound: Vec<u8> = (0..ACTIONS).map(|a| e.binding(a)).collect();
    assert_eq!(bound, &file[0x36..0x36 + ACTIONS as usize], "the bindings are BETAPLYR.DAT's");
    let settings: Vec<u8> = (0..0x36).map(|i| e.m.r8(daggerfall::controls::SETTINGS + i)).collect();
    assert_eq!(settings, &file[..0x36], "the settings are BETAPLYR.DAT's");
    assert!(bound.iter().filter(|&&c| c != 0).count() > 20, "most actions are bound: {bound:x?}");
    // pressing actions by their bindings
    for a in 0..ACTIONS {
        let c = e.binding(a);
        let inp = e.input_for(&[a]);
        match c {
            0xCA => assert!(inp.left),
            0xCB => assert!(inp.right),
            c if c < 0xC8 && c != 0 => assert_eq!(inp.keys, vec![c]),
            _ => assert!(inp.keys.is_empty() && !inp.left && !inp.right),
        }
    }
    // init.c set XnGine's mouse sensitivities from the file
    assert_eq!(e.defaulted().get(&0xC_E88D), Some(&1));
    assert_eq!(e.defaulted().get(&0xC_E8A0), None);
}

/// The keyboard model's shift bits (engine.rs's int 9 stand-in): left
/// control 1Dh, left shift 2Ah, right shift 36h and alt 38h held set
/// [142388]'s bits 8, 1, 2 and 4, let go clear them; and an action bound
/// to a mouse button (CAh left, CBh right) holds that button.
#[test]
fn shift_bits_and_button_bindings() {
    let Some(img) = common::image() else { return };
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    for (key, bit) in [(0x1Du8, 8u32), (0x2A, 1), (0x36, 2), (0x38, 4)] {
        e.turn(&Input { keys: vec![key], ..Input::default() }).expect("a turn");
        assert_eq!(e.m.r32(0x14_2388) & 0xF, bit, "{key:x} held");
        e.turn(&Input::default()).expect("a turn");
        assert_eq!(e.m.r32(0x14_2388) & 0xF, 0, "{key:x} let go");
    }
    let a = ACTIONS - 1;
    for (code, left, right) in [(0xCAu8, true, false), (0xCB, false, true)] {
        e.m.w8(daggerfall::input::BINDINGS + a, code);
        let inp = e.input_for(&[a]);
        assert_eq!((inp.left, inp.right), (left, right), "bound to {code:x}");
    }
}

/// What the controls screen leaves in its file is what the next game reads:
/// the file kept in a folder of the front end's (`Options::kept`) comes
/// before the install's.
#[test]
fn a_kept_controls_file_is_read() {
    let Some(img) = common::image() else { return };
    let dir = std::env::temp_dir().join(format!("daggerfall-kept-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let e = Engine::new_game(&img, &Options { kept: Some(dir.clone()), ..Options::default() }).expect("new game");
    // (none there: the install's)
    let block = |e: &Engine| (0..0x36u32).map(|i| e.m.r8(0x19_5E7A + i)).chain((0..0x26u32).map(|i| e.m.r8(0x19_5EB0 + i))).collect::<Vec<u8>>();
    let mut file = block(&e);
    assert_eq!(daggerfall::controls::file_name(&e.m), "betaplyr.dat");
    // the mouse's VIEW on, and another key for the first action
    file[0] ^= 1;
    file[0x36] = 0x44;
    std::fs::write(dir.join("Betaplyr.dat"), &file).unwrap();
    let e = Engine::new_game(&img, &Options { kept: Some(dir.clone()), ..Options::default() }).expect("new game");
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(block(&e), file);
}
