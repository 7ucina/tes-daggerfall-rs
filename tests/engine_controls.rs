//! The Engine's key bindings: a new game has init.c's (controls.rs): the
//! shipped Z.CFG names `controls betaplyr.dat`, so the bindings and
//! settings come from ARENA2\BETAPLYR.DAT (36h bytes of settings, then
//! the 26h bindings), and `input_for` presses actions by them.
mod common;

use daggerfall::engine::{Engine, Options, ACTIONS};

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
