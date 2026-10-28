//! fin-D: route tests for the second half of the engine.rs arms
//! docs/rounds/last-4-routes.txt left open (880F8 to 7DDC9) and frame.rs's
//! two (40C87, 2F490). Each arm, renamed away so its call falls to what
//! answers it otherwise, fails one of these: a routine counted as
//! defaulted, a message or error not kept, a hook's answer changed, or a
//! callee reached by address that should have run for real. The arms
//! that can't fail any test (another route answers first, or the
//! fall-through runs the same port) are argued in docs/rounds/fin-d.md.
mod common;

use std::cell::Cell;
use std::rc::Rc;

use daggerfall::engine::{Defaults, Engine, Input, Options};
use daggerfall::frame::FrameHooks;
use daggerfall::machine::Machine;

fn new_game() -> Option<Engine> {
    let img = common::image()?;
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    e.turn(&Input::default()).expect("a turn in the world");
    Some(e)
}

fn answer(e: &mut Engine, addr: u32, args: &[u32]) -> u32 {
    let mut h = std::mem::take(&mut e.h);
    let r = h.answer(&mut e.m, addr, args);
    e.h = h;
    r
}

fn put_str(e: &mut Engine, at: u32, s: &[u8]) {
    for (i, &b) in s.iter().chain([0u8].iter()).enumerate() {
        e.m.w8(at + i as u32, b);
    }
}

/// A feed that presses `key` on every other frame (the waits read its
/// edge) and gives up after `limit` frames; the count of frames fed.
fn tapping(e: &mut Engine, key: u8, limit: u32) -> Rc<Cell<u32>> {
    let frames = Rc::new(Cell::new(0u32));
    let f = frames.clone();
    e.h.feed = Some(Box::new(move |_| {
        f.set(f.get() + 1);
        assert!(f.get() < limit, "the screen never closed");
        Input { keys: if f.get() % 2 == 1 { vec![key] } else { Vec::new() }, ..Input::default() }
    }));
    frames
}

fn not_defaulted(e: &Engine, addrs: &[u32]) {
    for a in addrs {
        assert_eq!(e.defaulted().get(a), None, "{a:x} runs for real");
    }
}

/// Defaults::answer's own arms: the map item's location 880F8, the quest
/// file's box 3EEE0 under a feed, the fatal box 50069 (its text kept as an
/// error), the messages kept as text when no box is fed (3F09F, 3EC2A and
/// 7CA1F with fewer than its five arguments), the creatures' pictures
/// reloaded through moninit's hooks (12FCE, the archive's find), the bank
/// offering its ships (6B987) and a movie's DPMI lock/unlock and timer
/// slot (Vid: 994F0, 9957D, 69B0E, 69B53).
#[test]
fn fin_d_answers_own_arms() {
    let Some(mut e) = new_game() else { return };
    // 880F8: the area record cleared and filled from the region's list
    let area = 0x3E_F000u32;
    for i in 0..0x14 {
        e.m.w8(area + i, 0xAA);
    }
    answer(&mut e, 0x8_80F8, &[area]);
    assert!((0..0x14).any(|i| e.m.r8(area + i) != 0xAA), "880F8 cleared the record");
    // 50069: the fatal box's text
    let text = 0x3E_F100u32;
    put_str(&mut e, text, b"fin-d says");
    e.h.errors.clear();
    answer(&mut e, 0x5_0069, &[text]);
    assert_eq!(e.h.errors, ["fatal: fin-d says"], "50069's text kept");
    // the messages with no box fed: kept as text
    for (a, args) in [(0x3_F09F, vec![text, 1]), (0x3_EC2A, vec![text, 1]), (0x7_CA1F, vec![text, 10, 10])] {
        e.h.messages.clear();
        answer(&mut e, a, &args);
        assert_eq!(e.h.messages, ["fin-d says"], "{a:x} kept as text");
    }
    // 78B8A: a creature's pictures read again (moninit's 12FCE for real)
    let world = e.m.r32(0x19_5AC4);
    let c = daggerfall::object::create_child(&mut e.m, world, 0, 0x300).expect("an object");
    e.m.w8(c, 0x12);
    e.m.w8(c + 0x47 + 0x1F7, 0);
    e.m.w8(c + 0x47 + 0x4B, 0x7F);
    e.m.w32(c + 0x47 + 0x27A + 8, 0);
    answer(&mut e, 0x7_8B8A, &[c]);
    // the bank opened by the banker: its ships offered (6B987)
    assert_eq!(answer(&mut e, 0x6_B376, &[1]), 1, "the bank opens");
    // a movie's lock, unlock and timer slot: nothing to do, not defaults
    {
        let mut v = daggerfall::engine::Vid::new(&mut e.h);
        for a in [0x9_94F0, 0x9_957D, 0x6_9B0E, 0x6_9B53] {
            assert_eq!(daggerfall::vid::VidHooks::call(&mut v, &mut e.m, a, &[0, 0]), 0);
        }
    }
    not_defaulted(&e, &[0x8_80F8, 0x1_2FCE, 0x6_B987, 0x9_94F0, 0x9_957D, 0x6_9B0E, 0x6_9B53]);
    // 3EEE0 under a feed: the quest file's box (its record named)
    let name = 0x3E_F200u32;
    put_str(&mut e, name, b"S0000999");
    let frames = tapping(&mut e, 0x1C, 10_000);
    answer(&mut e, 0x3_EEE0, &[name, 0x3E8, 1]);
    let _ = frames;
    not_defaulted(&e, &[0x3_EEE0]);
}

/// The frame's screens the Engine runs itself (FrameHooks::screen): the
/// potion maker's 8F31F and the travel map's 9AC43 answer true.
#[test]
fn fin_d_frame_screens_are_the_engines() {
    let Some(mut e) = new_game() else { return };
    assert!(FrameHooks::screen(&mut e.h, &mut e.m, 0x8_F31F), "8F31F is the Engine's");
    assert!(FrameHooks::screen(&mut e.h, &mut e.m, 0x9_AC43), "9AC43 is the Engine's");
}

/// 7B222 under a feed (escape): the save screen opens each slot's files
/// through its hooks (9DC59, the C runtime's open on the DOS model).
#[test]
fn fin_d_save_screen_opens_its_files() {
    let Some(mut e) = new_game() else { return };
    let frames = tapping(&mut e, 0x01, 1000);
    answer(&mut e, 0x7_B222, &[0]);
    assert!(frames.get() > 0, "the screen's frames were fed");
    not_defaulted(&e, &[0x7_B222, 0x9_DC59]);
}

const MODE: u32 = 0x19_6274;
const REGION_SHOWN: u32 = 0x19_0CE4;
const DIALOG: u32 = 0x19_0CE5;
const WHOLE_MAP: u32 = 0x1A_A66C;
const LOCATIONS: u32 = 0x19_6A9C;
const COUNT: u32 = 0x19_6A28;
const ORIGINS: u32 = 0x18_8898;
const DIALOG_BUTTONS: u32 = 0x18_87F4;
const PLAYER: u32 = 0x19_5BE0;

fn click(e: &mut Engine, x: i32, y: i32) {
    e.turn(&Input { left: true, at: Some((x, y)), ..Input::default() }).expect("the click");
    e.turn(&Input { at: Some((x, y)), ..Input::default() }).expect("the button let go");
}

/// Outdoors in region 17h with a new game's attributes and fatigue, as
/// engine_travel's journey has it.
fn outdoors() -> Option<Engine> {
    let img = common::image()?;
    let mut e = Engine::scene_at(&img, Some((0x11, 0xB3, b't'))).expect("outdoors");
    let p = e.m.r32(PLAYER);
    for i in 0..8 {
        e.m.w16(p + 0x20 + 2 * i, 50);
        e.m.w16(p + 0x30 + 2 * i, 50);
    }
    e.m.w16(p + 0x9B, 100 << 6);
    e.turn(&Input::default()).expect("a turn outdoors");
    let press = e.input_for(&[0x1B]);
    e.turn(&press).expect("the key");
    e.turn(&Input::default()).expect("a turn with the map up");
    assert_eq!(e.m.r8(MODE), 0x13, "the travel map is open");
    Some(e)
}

/// The travel map's buttons through the Engine's hooks (Screens'
/// ButtonHooks): a region shown loads its locations and names (1DD39,
/// 1DF08), the known-regions quarter 9D8BD by address, the fare checked
/// and paid (7F2A8, 7F1E3) - and the yes/no 7DDC9 the front end doesn't
/// answer (here stubbed: no box) taken as yes, so the journey begins.
#[test]
fn fin_d_travel_buttons_run() {
    let Some(mut e) = outdoors() else { return };
    let map = e.m.r32(WHOLE_MAP);
    let (x, y) = (0x10..0xACu32)
        .flat_map(|y| (0..320u32).map(move |x| (x, y)))
        .find(|&(x, y)| e.m.r8(map + y * 320 + x) == 0x80 + 0x11)
        .expect("region 11h on the whole map");
    click(&mut e, x as i32, y as i32);
    assert_eq!(e.m.r8(REGION_SHOWN), 0x12, "region 11h is shown");
    not_defaulted(&e, &[0x1_DD39, 0x1_DF08]);
    // 9D8BD: a click (mouse down, not held) on the region's map flips a
    // quarter of the known-regions byte and shows the region again
    e.m.w8(0x12_AC00, 1);
    e.m.w8(0x19_6279, 0);
    answer(&mut e, 0x9_D8BD, &[0]);
    e.m.w8(0x12_AC00, 0);
    not_defaulted(&e, &[0x9_D8BD]);
    // a known place on the region's map
    let (ox, oy) = (e.m.r16(ORIGINS + 4 * 0x12) as i16 as i32, e.m.r16(ORIGINS + 4 * 0x12 + 2) as i16 as i32);
    let n = e.m.r32(COUNT);
    let locs = e.m.r32(LOCATIONS);
    let mut target = None;
    for i in 0..n {
        let rec = locs + i * 0x11;
        let px = ((e.m.r32(rec + 4) & 0x1FF_FFFF) as i32 - (ox << 15)) >> 15;
        let pz = (-((e.m.r32(rec + 8) & 0xFF_FFFF) as i32 - ((0x1F3 - oy) << 15))) >> 15;
        if (10..310).contains(&px) && (10..150).contains(&pz) && e.m.r8(rec + 7) & 0xC0 == 0x40 {
            target = Some((px, pz + 0xC));
            break;
        }
    }
    let (x, y) = target.expect("a known place on the region's map");
    click(&mut e, x, y);
    assert_eq!(e.m.r8(DIALOG), 1, "the journey's dialog is up");
    // the fare: inns (options bit 10h) make it more than 0 (9D61E), and
    // the gold covers it. Something left behind (an item, its block byte
    // under 64h, in the world's list) has 3C6F1 set [1962A2]: the
    // question asked - and not answered by a box (7DDC9 stubbed): yes
    let p = e.m.r32(PLAYER);
    e.m.w32(p + 0x85, 1_000_000);
    e.m.w16(daggerfall::travel::OPTIONS, e.m.r16(daggerfall::travel::OPTIONS) | 0x10);
    let fare = daggerfall::travel::journey_fare(&mut e.m);
    assert!(fare > 0 && fare < 1_000_000, "a fare to pay: {fare}");
    let world = e.m.r32(0x19_5AA0);
    let item = daggerfall::object::create_child(&mut e.m, world, 0, 0x300).expect("an item");
    e.m.w8(item, 0x0B);
    e.m.w16(item + 0x15, 0);
    e.m.w8(item + 0x47, 5);
    e.m.w8(0x19_6271, 0);
    e.h.stubbed.push(0x7_DDC9);
    let b = (0..10).map(|k| DIALOG_BUTTONS + 12 * k).find(|&b| e.m.r32(b + 8) == 0x9_C3E7).expect("begin");
    let w = |e: &Engine, a: u32| e.m.r16(a) as i16 as i32;
    let (bx, by) = ((w(&e, b) + w(&e, b + 4)) / 2, (w(&e, b + 2) + w(&e, b + 6)) / 2);
    click(&mut e, bx, by);
    e.h.stubbed.clear();
    assert_eq!(e.m.r8(0x19_62A2), 1, "3C6F1 found the item left behind");
    assert_eq!(e.m.r8(0x19_6271), 1, "the unanswered question taken as yes");
    assert_eq!(e.m.r8(MODE), 0, "the journey began: the map closed");
    assert_eq!(e.m.r32(p + 0x85), 1_000_000 - fare, "the fare paid (7F1E3)");
    not_defaulted(&e, &[0x3_C6F1, 0x7_F2A8, 0x7_F1E3]);
}

/// The travel map's exit button on the whole map (9B2E2 by the map's
/// key, n = 100): home's region loaded (1DD39) and its names dropped
/// (1DFA2) through the hooks.
#[test]
fn fin_d_travel_map_exit_runs() {
    let Some(mut e) = outdoors() else { return };
    answer(&mut e, 0x9_B2E2, &[100]);
    not_defaulted(&e, &[0x1_DD39, 0x1_DFA2, 0x9_B2E2]);
}

/// The town map through the automap's hooks (Screens' AutomapHooks)
/// under a feed: the automap key outdoors in a town opens 27A10, the
/// left arrow pans it (2814E), a click on the map clicks it (28547),
/// escape closes it.
#[test]
fn fin_d_town_map_runs() {
    let Some(img) = common::image() else { return };
    let mut e = Engine::scene_at(&img, Some((23, 0, b't'))).expect("scene");
    // tests/vectors/townmap.txt's case 0: the camera in the town, kind 2
    let cam = e.m.r32(0x19_5AA4);
    e.m.w32(cam + 7, 0x1BC_397F);
    e.m.w32(cam + 0xF, 0x9E_CAFA);
    let loc = e.m.r32(0x19_5BDC);
    e.m.w8(loc + 0x22, 2);
    assert_eq!(e.m.r8(0x17_89FA), 1, "outdoors");
    // the click button (handler 2747E) of the automap's buttons
    let w = |e: &Engine, a: u32| e.m.r16(a) as i16 as i32;
    let b = (0..6).map(|i| 0x17_A0BC + i * 0xC).find(|&b| e.m.r32(b + 8) == 0x2_747E).expect("the click button");
    let (cx, cy) = ((w(&e, b) + w(&e, b + 4)) / 2, (w(&e, b + 2) + w(&e, b + 6)) / 2);
    let frames = Rc::new(Cell::new(0u32));
    let f = frames.clone();
    e.h.feed = Some(Box::new(move |_| {
        let n = f.get();
        f.set(n + 1);
        assert!(n < 200, "the town map never closed");
        match n {
            0 => Input { keys: vec![0x4B], at: Some((cx, cy)), ..Input::default() },
            1 => Input { at: Some((cx, cy)), ..Input::default() },
            // held over the loop's own mouse read (12B136 takes the next
            // frame while a button is down)
            2..=4 => Input { left: true, at: Some((cx, cy)), ..Input::default() },
            5 => Input { at: Some((cx, cy)), ..Input::default() },
            _ if n % 2 == 0 => Input { keys: vec![0x01], ..Input::default() },
            _ => Input::default(),
        }
    }));
    // the click on an empty cell opens the note's editor 8C2D7 for real
    // (fin-I; typing a note is tests/engine_noteedit.rs): the escape fed
    // next leaves it with the note empty, and closes the map
    answer(&mut e, 0x2_6904, &[]);
    assert!(frames.get() >= 6, "frames until escape: {}", frames.get());
    // the click noted its cell ([190D68], [190D6A]: (x - 10) / 2 from the
    // top-left cell)
    let left = e.m.r32(0x19_6D88) as i32;
    assert_eq!(e.m.r16(0x19_0D68) as i16 as i32, (cx - 10) / 2 + left, "28547 noted the click's cell");
    not_defaulted(&e, &[0x2_6904, 0x2_7A10, 0x2_814E, 0x2_8547, 0x8_C2D7]);
}

/// The frame's hooks over the Engine's, noting every call that reaches
/// them by address.
struct Seen<'a> {
    d: &'a mut Defaults,
    calls: Vec<u32>,
}

impl FrameHooks for Seen<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.calls.push(addr);
        self.d.answer(m, addr, args)
    }
    fn call2(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> (u32, u32) {
        self.calls.push(addr);
        FrameHooks::call2(self.d, m, addr, args)
    }
    fn call_out(&mut self, m: &mut Machine, addr: u32, args: &[u32], out: &mut [u32]) -> u32 {
        self.calls.push(addr);
        FrameHooks::call_out(self.d, m, addr, args, out)
    }
    fn stale(&mut self, m: &mut Machine, addr: u32) -> u32 {
        FrameHooks::stale(self.d, m, addr)
    }
}

/// frame.rs's ByCall: the guards 40C87 and a hurt person's flash 2F490,
/// reached by the ported routines by address, run for real there (the
/// frame's own hooks never see them).
#[test]
fn fin_d_frame_runs_guards_and_flash() {
    let Some(mut e) = new_game() else { return };
    let mut h = std::mem::take(&mut e.h);
    let player = e.m.r32(0x19_5AA0);
    let mut s = Seen { d: &mut h, calls: vec![] };
    {
        let mut by = daggerfall::frame::ByCall::new(&mut s);
        daggerfall::attack::AttackHooks::call(&mut by, &mut e.m, 0x4_0C87, &[0]);
        daggerfall::attack::AttackHooks::call(&mut by, &mut e.m, 0x2_F490, &[player, 0, 0xFFFF_FFFF]);
    }
    let calls = std::mem::take(&mut s.calls);
    e.h = h;
    for a in [0x4_0C87, 0x2_F490] {
        assert!(!calls.contains(&a), "{a:x} ran for real, not by address: {calls:x?}");
    }
}
