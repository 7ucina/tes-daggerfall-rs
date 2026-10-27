//! The Engine's creation through the class questionnaire (question.rs,
//! enginequiz.rs): ten scripted answers pick a class from CLASSES.DAT,
//! whose CLASSnn.CFG becomes the class record and the attributes; the
//! same answers give the same game, other answers another class; answers
//! that run out stop creation.
mod common;

use daggerfall::engine::{Creation, Engine, Options};

fn start(img: &daggerfall::exe::Image, quiz: Vec<u8>) -> Result<Engine, String> {
    let opts = Options { creation: Some(Creation { class: 0, answers: Some(vec![0; 12]), quiz: Some(quiz), screens: None, intro: None }), ..Options::default() };
    Engine::new_game(img, &opts)
}

/// The standard class whose CLASSnn.CFG the class record holds.
fn class_of(img: &daggerfall::exe::Image, e: &Engine) -> u8 {
    let root = img.path.as_deref().and_then(daggerfall::dos::root_for).unwrap();
    let rec = e.m.r32(daggerfall::newgame::CLASS);
    for k in 0..18u8 {
        let file = std::fs::read(root.join(format!("DAGGER/ARENA2/CLASS{k:02}.CFG"))).expect("class file");
        if (0..file.len() as u32).all(|i| e.m.r8(rec + i) == file[i as usize]) {
            return k;
        }
    }
    panic!("the class record is no CLASSnn.CFG")
}

#[test]
fn questionnaire_picks_the_class() {
    let Some(img) = common::image() else { return };
    let mut seen = std::collections::BTreeSet::new();
    for answers in [[1u8; 10], [2; 10], [3; 10], [1, 2, 3, 1, 2, 3, 1, 2, 3, 1]] {
        let e = start(&img, answers.to_vec()).unwrap_or_else(|x| panic!("{answers:?}: {x}"));
        let k = class_of(&img, &e);
        let rec = e.m.r32(daggerfall::newgame::CLASS);
        let p = e.m.r32(daggerfall::enter::PLAYER);
        for i in 0..8 {
            assert_eq!(e.m.r16(p + 0x20 + 2 * i), e.m.r16(rec + 0x3A + 2 * i), "{answers:?}: attribute {i}");
        }
        assert!(e.h.errors.is_empty(), "{answers:?}: {:?}", e.h.errors);
        // the questionnaire's ten answers counted: each kind at most 10,
        // ten in all
        let counts: Vec<u8> = (0..3).map(|i| e.m.r8(daggerfall::question::COUNTS + i)).collect();
        assert_eq!(counts.iter().map(|&c| c as u32).sum::<u32>(), 10, "{answers:?}: counts {counts:?}");
        // each answer counted towards its question's kind (18520B: 3 a
        // question, by the answer's letter)
        let mut want = [0u8; 3];
        for (i, &a) in answers.iter().enumerate() {
            let q = e.m.r8(daggerfall::question::ASKED + i as u32) as u32;
            assert!((1..=40).contains(&q), "{answers:?}: question {i} is {q}");
            let k = e.m.r8(0x18_520B + (q - 1) * 3 + a as u32) as usize;
            want[k] += 1;
        }
        assert_eq!(counts, want.to_vec(), "{answers:?}: the answers' kinds");
        let again = start(&img, answers.to_vec()).unwrap();
        assert_eq!(e.digest(), again.digest(), "{answers:?}: the same answers, the same game");
        seen.insert(k);
    }
    assert!(seen.len() > 1, "different answers, different classes: {seen:?}");
    // answers that run out: the screen would wait for ever
    assert!(start(&img, vec![1; 4]).is_err(), "four answers of ten");
}
