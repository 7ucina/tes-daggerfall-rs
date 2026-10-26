//! The Engine's scripted character creation (engine::Creation): the
//! standard class's CLASSnn.CFG becomes the class record and the
//! attributes, the questionnaire (245EF) writes BIO.DAT, the game starts
//! as before; the same script gives the same game, different answers a
//! different one.
mod common;

use daggerfall::engine::{Creation, Engine, Options};

fn start(img: &daggerfall::exe::Image, class: u8, answers: Option<Vec<u16>>) -> Engine {
    let opts = Options { creation: Some(Creation { class, answers, quiz: None, screens: None, intro: None }), ..Options::default() };
    Engine::new_game(img, &opts).unwrap_or_else(|e| panic!("class {class}: {e}"))
}

#[test]
fn creation() {
    let Some(img) = common::image() else { return };
    let root = img.path.as_deref().and_then(daggerfall::dos::root_for).unwrap();
    for class in [0u8, 5, 9, 17] {
        let e = start(&img, class, None);
        let file = std::fs::read(root.join(format!("DAGGER/ARENA2/CLASS{class:02}.CFG"))).expect("class file");
        let rec = e.m.r32(daggerfall::newgame::CLASS);
        let got: Vec<u8> = (0..file.len() as u32).map(|i| e.m.r8(rec + i)).collect();
        assert_eq!(got, file, "class {class}: the class record is CLASS{class:02}.CFG");
        let p = e.m.r32(daggerfall::enter::PLAYER);
        for i in 0..8 {
            assert_eq!(e.m.r16(p + 0x20 + 2 * i), e.m.r16(rec + 0x3A + 2 * i), "class {class} attribute {i}");
        }
        assert!(e.m.dos.written_files().iter().any(|(k, _)| k.ends_with("BIO.DAT")), "class {class}: BIO.DAT");
        assert!(e.h.errors.is_empty(), "class {class}: {:?}", e.h.errors);
        let s = e.state();
        assert_eq!((s.region, s.area), (17, 3), "class {class}: the start is unchanged");
        assert!(s.health > 0 && s.health == s.health_max);
    }
    // scripted answers: deterministic, and they matter
    let a = start(&img, 3, Some(vec![0; 12]));
    let b = start(&img, 3, Some(vec![0; 12]));
    assert_eq!(a.digest(), b.digest(), "the same script, the same game");
    let c = start(&img, 3, Some(vec![2; 12]));
    assert_ne!(a.digest(), c.digest(), "other answers, another game");
}
