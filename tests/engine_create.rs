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

/// The pointer as XnGine has it when a frame is fed: shown ([147964] bit
/// 0), moved to ([12AC04/06]), and whether its picture (12AD10, 0
/// transparent, the clipped size at 12AF14/16) is on the screen where it
/// was drawn ([12AF1C/20]).
fn pointer(m: &daggerfall::machine::Machine) -> (bool, (u16, u16), bool) {
    use daggerfall::screen::{ROWS, SCREEN};
    let (x, y) = (m.r32(0x12_AF1C), m.r32(0x12_AF20));
    let (w, h) = (m.r16(0x12_AF14) as u32, m.r16(0x12_AF16) as u32);
    let drawn = (0..h).all(|j| {
        (0..w).all(|i| {
            let c = m.r8(0x12_AD10 + j * w + i);
            let at = m.r32(ROWS + 4 * (y + j)).wrapping_add(m.r32(SCREEN)).wrapping_add(x + i);
            c == 0 || m.r8(at) == c
        })
    });
    (m.r16(0x14_7964) & 1 != 0, (m.r16(0x12_AC04), m.r16(0x12_AC06)), drawn)
}

/// Fed (as the game window's window feeds them), custom.c's screens (52DC3)
/// take the class's name typed into the text field for real (8C566,
/// 8C5C9: the name button 53B22 clicked, "Mage" and Enter typed a key a
/// frame) and move, hide and show the pointer for real (12B2D3, 12B2EB,
/// 12B3ED): each frame after the first finds the pointer shown, at the
/// last mouse fed and drawn there. The screens wait for ever; the feed
/// ends them once it runs out.
#[test]
fn fed_custom_class_types_the_name_and_draws_the_pointer() {
    use daggerfall::customclass::{CLASS, MAIN_BUTTONS};
    use daggerfall::engine::Input;
    use std::{cell::RefCell, panic, rc::Rc};
    let Some(img) = common::image() else { return };
    let mut e = Engine::new_game(&img, &Options::default()).unwrap_or_else(|x| panic!("{x}"));
    // the main page's name button (its handler 53B22), clicked at its middle
    let b = (0..0x1C).map(|i| MAIN_BUTTONS + 0xC * i).find(|&b| e.m.r32(b + 8) == 0x5_3B22).expect("the name button");
    let mid = |a: u32, c: u32| (e.m.r16(a) as i16 as i32 + e.m.r16(c) as i16 as i32) / 2;
    let name_at = (mid(b, b + 4), mid(b + 2, b + 6));
    let mut frames = vec![
        Input { at: Some((150, 100)), ..Input::default() },
        Input { at: Some((160, 110)), ..Input::default() },
        Input { left: true, at: Some(name_at), ..Input::default() },
    ];
    let mut typed = vec![vec![0x2A], vec![0x2A, 0x32], vec![]];
    for k in [0x1Eu8, 0x22, 0x12] {
        typed.extend([vec![k], vec![]]);
    }
    typed.push(vec![0x1C]);
    frames.extend(typed.into_iter().map(|keys| Input { keys, at: Some(name_at), ..Input::default() }));
    frames.extend([(200, 150), (100, 60), (20, 20)].map(|at| Input { at: Some(at), ..Input::default() }));
    // the help button (53DA9): its pop-up menu's loop (53DA9's choose)
    // moves the pointer each frame itself
    let b = (0..0x1C).map(|i| MAIN_BUTTONS + 0xC * i).find(|&b| e.m.r32(b + 8) == 0x5_3DA9).expect("the help button");
    let help_at = (mid(b, b + 4), mid(b + 2, b + 6));
    frames.push(Input { left: true, at: Some(help_at), ..Input::default() });
    frames.extend([(150, 20), (5, 190), (300, 100)].map(|at| Input { at: Some(at), ..Input::default() }));
    let seen = Rc::new(RefCell::new(Vec::new()));
    let (log, mut next) = (seen.clone(), frames.clone().into_iter());
    e.h.feed = Some(Box::new(move |m| {
        log.borrow_mut().push(pointer(m));
        next.next().unwrap_or_else(|| panic::panic_any("fed out"))
    }));
    let ran = panic::catch_unwind(panic::AssertUnwindSafe(|| {
        daggerfall::enginequiz::custom_class(&mut e.m, &mut e.h, &[], "")
    }));
    assert_eq!(ran.err().and_then(|p| p.downcast_ref::<&str>().copied()), Some("fed out"));
    let class = e.m.r32(CLASS);
    let name: Vec<u8> = (0..5).map(|i| e.m.r8(class + 0x1C + i)).collect();
    assert_eq!(&name, b"Mage\0", "the class's name typed");
    let seen = seen.borrow();
    assert_eq!(seen.len(), frames.len() + 1);
    for (i, &(shown, at, drawn)) in seen.iter().enumerate().skip(1) {
        let (x, y) = frames[i - 1].at.unwrap();
        assert_eq!((shown, at, drawn), (true, (x as u16, y as u16), true), "frame {i}");
    }
}

/// custom.c's screens drawn as tests/customclass.rs draws them (checked
/// there against the original, screen for screen): text 91h on a shadow
/// of 8Dh, the pictures keyed (0 shows what is under them). Every other
/// hook as the Engine's adapter has it; the pointer's moves drawn by
/// neither (stubbed in the Engine's run).
struct Checked<'a> {
    h: &'a mut daggerfall::engine::Defaults,
    script: std::collections::VecDeque<(u8, u16, u16, bool)>,
}

impl daggerfall::archive::ArchiveHooks for Checked<'_> {
    fn error(&mut self, m: &mut daggerfall::machine::Machine, msg: u32) {
        daggerfall::archive::ArchiveHooks::error(self.h, m, msg);
    }
}

impl daggerfall::custom::CustomHooks for Checked<'_> {
    fn message(&mut self, m: &mut daggerfall::machine::Machine, id: u32, kind: u32) {
        self.h.answer(m, 0x3_F09F, &[id, kind]);
    }
    fn open_menu(&mut self, m: &mut daggerfall::machine::Machine, list: u32) {
        self.h.answer(m, 0x7_D3CA, &[list]);
    }
    fn poll_menu(&mut self, m: &mut daggerfall::machine::Machine) -> u32 {
        self.h.answer(m, 0x7_D5D9, &[])
    }
    fn frame(&mut self, m: &mut daggerfall::machine::Machine) -> Option<()> {
        self.h.answer(m, 0x4_25F2, &[]);
        Some(())
    }
    fn input(&mut self, m: &mut daggerfall::machine::Machine, addr: u32, args: &[u32]) -> u32 {
        self.h.answer(m, addr, args)
    }
    /// As the Engine's fed mouse (engine.rs's `apply_input`): the script's
    /// states - the buttons, the place, Enter (scan code 1Ch) - then the
    /// stop.
    fn mouse(&mut self, m: &mut daggerfall::machine::Machine) {
        let Some((b, x, y, enter)) = self.script.pop_front() else {
            m.bound_stop();
            m.w8(0x12_AC00, 0);
            return;
        };
        m.w8(daggerfall::input::KEYS + 0x1C, enter as u8);
        m.w8(daggerfall::input::BUTTONS, b);
        m.w8(0x12_AC00, b);
        m.w16(0x12_AC04, x);
        m.w16(0x12_AC06, y);
    }
    fn cursor(&mut self, _: &mut daggerfall::machine::Machine, _: i32, _: i32) {}
    fn hide_mouse(&mut self, _: &mut daggerfall::machine::Machine) {}
    fn show_mouse(&mut self, _: &mut daggerfall::machine::Machine) {}
    fn font(&mut self, m: &mut daggerfall::machine::Machine, n: u32) {
        daggerfall::screen::font_select(m, n);
    }
    fn blit(&mut self, m: &mut daggerfall::machine::Machine, x: u32, y: u32, w: u32, h: u32, src: u32) {
        let _ = daggerfall::screen::blit(m, x as i32, y as i32, w as i32, h as i32, src);
    }
    fn blit_keyed(&mut self, m: &mut daggerfall::machine::Machine, x: u32, y: u32, w: u32, h: u32, src: u32) {
        let _ = daggerfall::screen::picture(m, x as i32, y as i32, w as i32, h as i32, src);
    }
    fn text(&mut self, m: &mut daggerfall::machine::Machine, s: u32, x: i32, y: i32) {
        let _ = daggerfall::screen::text_in(m, s, x, y, 0x91, 0x8D);
    }
    fn present(&mut self, m: &mut daggerfall::machine::Machine) {
        self.h.answer(m, 0x3_F358, &[]);
    }
    fn load_file(&mut self, m: &mut daggerfall::machine::Machine, name: u32, dest: u32) -> u32 {
        daggerfall::disk::load_file(m, self, name, dest).unwrap_or(0)
    }
    fn save_class(&mut self, m: &mut daggerfall::machine::Machine) {
        self.h.answer(m, 0x5_559C, &[]);
    }
    fn sound(&mut self, m: &mut daggerfall::machine::Machine, n: u32) {
        self.h.answer(m, 0x6_998C, &[n]);
    }
    fn flip(&mut self, _: &mut daggerfall::machine::Machine, _: u32, _: u32) {}
}

impl daggerfall::customclass::ClassHooks for Checked<'_> {
    fn play(&mut self, m: &mut daggerfall::machine::Machine, sound: u32, source: u32, volume: u32) {
        self.h.answer(m, 0x6_9938, &[sound, source, volume]);
    }
    fn field_open(&mut self, _: &mut daggerfall::machine::Machine, _: u32, _: u32) {}
    fn field_frame(&mut self, _: &mut daggerfall::machine::Machine) -> Option<u32> {
        Some(0)
    }
    fn handler(&mut self, m: &mut daggerfall::machine::Machine, addr: u32) {
        self.h.answer(m, addr, &[]);
    }
}

fn screen_of(m: &daggerfall::machine::Machine) -> Vec<u8> {
    let s = m.r32(daggerfall::screen::SCREEN) as usize;
    m.mem[s..s + 64000].to_vec()
}

/// fin2-c (chargen-5's survivors): the Engine's custom-class screen is the
/// screen the checked drawing gives - its pictures keyed and its text
/// (the advantages page 53DE6, an advantage picked from its menu 54AE0 by
/// Enter twice - its kind, then its option - so the page lists it) in 91h
/// with an 8Dh shadow. The Engine's run is fed; the checked run's mouse
/// writes the same input.
#[test]
fn fin2c_the_custom_class_screen_is_drawn_as_checked() {
    use daggerfall::customclass::{MAIN_BUTTONS, SPECIAL_BUTTONS};
    use daggerfall::engine::Input;
    use std::{cell::Cell, panic, rc::Rc};
    let Some(img) = common::image() else { return };
    let mut a = Engine::new_game(&img, &Options::default()).unwrap_or_else(|x| panic!("{x}"));
    let mut b = Engine::new_game(&img, &Options::default()).unwrap_or_else(|x| panic!("{x}"));
    let button = |m: &daggerfall::machine::Machine, table: u32, n: u32, handler: u32| {
        let p = (0..n).map(|i| table + 0xC * i).find(|&p| m.r32(p + 8) == handler).expect("the button");
        let mid = |p: u32, q: u32| ((m.r16(p) as i16 as i32 + m.r16(q) as i16 as i32) / 2) as u16;
        (mid(p, p + 4), mid(p + 2, p + 6))
    };
    let (ax, ay) = button(&a.m, MAIN_BUTTONS, 0x1C, 0x5_3DE6);
    let (px, py) = button(&a.m, SPECIAL_BUTTONS, 3, 0x5_4AE0);
    let script = vec![
        (1u8, ax, ay, false),
        (0, ax, ay, false),
        (1, px, py, false),
        (0, px, py, false),
        (0, px, py, true),
        (0, px, py, false),
        (0, px, py, true),
        (0, px, py, false),
        (0, px, py, false),
    ];
    a.h.stubbed.extend([0x12_B2D3, 0x12_B2EB, 0x12_B3ED]);
    let (k, s) = (Rc::new(Cell::new(0usize)), script.clone());
    a.h.feed = Some(Box::new(move |_| {
        let i = k.get();
        k.set(i + 1);
        let &(b, x, y, enter) = s.get(i).unwrap_or_else(|| panic::panic_any("fed out"));
        let keys = if enter { vec![0x1C] } else { vec![] };
        Input { keys, left: b == 1, at: Some((x as i32, y as i32)), ..Input::default() }
    }));
    let ran = panic::catch_unwind(panic::AssertUnwindSafe(|| {
        daggerfall::enginequiz::custom_class(&mut a.m, &mut a.h, &[], "")
    }));
    assert_eq!(ran.err().and_then(|p| p.downcast_ref::<&str>().copied()), Some("fed out"));
    let mut c = Checked { h: &mut b.h, script: script.into_iter().collect() };
    let _ = b.m.guard(|m| daggerfall::customclass::run(m, &mut c)).flatten();
    assert_eq!(b.m.r16(daggerfall::custom::PAGE), 2, "the advantages page");
    assert_eq!(b.m.r8(daggerfall::custom::COUNT), 1, "an advantage taken");
    let (sa, sb) = (screen_of(&a.m), screen_of(&b.m));
    for c in [0x91u8, 0x8D, 0] {
        assert!(sb.contains(&c), "the checked screen has colour {c:x}");
    }
    let diff = sa.iter().zip(&sb).filter(|(x, y)| x != y).count();
    assert_eq!(diff, 0, "{diff} of the screen's pixels differ");
}

/// fin2-c: a scripted class name longer than the field's 0Eh characters
/// is taken as its first 0Eh, ended by a 0 (the field 53A89 opens holds
/// 0Eh).
#[test]
fn fin2c_a_scripted_name_is_cut_at_0eh() {
    use daggerfall::customclass::{CLASS, MAIN_BUTTONS};
    let Some(img) = common::image() else { return };
    let mut e = Engine::new_game(&img, &Options::default()).unwrap_or_else(|x| panic!("{x}"));
    let b = (0..0x1C).map(|i| MAIN_BUTTONS + 0xC * i).find(|&b| e.m.r32(b + 8) == 0x5_3B22).expect("the name button");
    let mid = |a: u32, c: u32| ((e.m.r16(a) as i16 as i32 + e.m.r16(c) as i16 as i32) / 2) as u16;
    let (x, y) = (mid(b, b + 4), mid(b + 2, b + 6));
    let long = "Abcdefghijklmnopqrst";
    let _ = daggerfall::enginequiz::custom_class(&mut e.m, &mut e.h, &[(1, x, y), (0, x, y), (0, x, y)], long);
    let class = e.m.r32(CLASS);
    let name: Vec<u8> = (0..0x10).map(|i| e.m.r8(class + 0x1C + i)).collect();
    assert_eq!(&name[..0xF], b"Abcdefghijklmn\0", "the name's first 0Eh characters");
}
