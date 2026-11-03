//! The long view (src/farview.rs) changes the picture and nothing else: the
//! same turns with it off and on leave the same game. After every turn the
//! front end's state is the same and the whole memory is the same but for
//! the screen: the far terrain and trees are drawn from what the original
//! keeps, and the far objects' pass runs speculatively
//! (`Machine::speculate`), all it did undone but its pixels.
use daggerfall::engine::{Engine, Input, Options};
use daggerfall::farview::FarView;

/// The screen: the one range the long view may leave different.
fn drawing(m: &daggerfall::machine::Machine) -> Vec<(u32, u32)> {
    let screen = m.r32(0x14_3550);
    vec![(screen, screen + 320 * 200)]
}

/// `turns` turns from a new game at (region, location, dungeon), the n-th
/// holding keys[n % len]; off and on compared after each.
fn same_game(region: u8, location: u32, dungeon: bool, turns: usize, keys: &[u8]) {
    same_game_at(region, location, dungeon, None, turns, keys);
}

/// `same_game` with the clock first set to `minute` of the day.
fn same_game_at(region: u8, location: u32, dungeon: bool, minute: Option<u32>, turns: usize, keys: &[u8]) {
    same_game_with(region, location, dungeon, minute, turns, keys, |e| e.h.far = Some(Box::new(FarView::new(4.0))));
}

/// The modern renderer's capture (scene.rs) with its far objects and land:
/// it only reads, and its own object pass is speculative.
fn capturing(e: &mut Engine) {
    e.h.scene_capture = true;
    e.h.scene_reach = 0x8000;
    e.h.scene_land = 12.0;
    e.h.scene_wide = 2.0;
}

/// `same_game_at` with `setup` making the second engine's difference.
fn same_game_with(region: u8, location: u32, dungeon: bool, minute: Option<u32>, turns: usize, keys: &[u8], setup: impl Fn(&mut Engine)) {
    let Some(img) = daggerfall::exe::Image::load(&daggerfall::exe::Image::path()).ok() else { return };
    let opts = Options { region: Some(region), location: Some(location), dungeon: Some(dungeon), ..Options::default() };
    let mut off = Engine::new_game(&img, &opts).unwrap();
    let mut on = Engine::new_game(&img, &opts).unwrap();
    setup(&mut on);
    if let Some(minute) = minute {
        for e in [&mut off, &mut on] {
            let clock = e.m.r32(0x19_5BF4);
            e.m.w32(0x19_5BF4, clock - clock % 0x5A0 + minute);
        }
    }
    for t in 0..turns {
        let inp = Input { keys: keys.get(t % keys.len()).copied().into_iter().collect(), ..Input::default() };
        let (a, b) = (off.turn(&inp), on.turn(&inp));
        assert_eq!(a.is_some(), b.is_some(), "turn {t}: stopped differently");
        assert_eq!(off.state(), on.state(), "turn {t}");
        let allowed = drawing(&off.m);
        let outside = off.m.mem.iter().zip(on.m.mem.iter()).enumerate().find(|&(i, (x, y))| {
            x != y && !allowed.iter().any(|&(s, e)| (s..e).contains(&(i as u32)))
        });
        if let Some((i, (x, y))) = outside {
            panic!("turn {t}: memory at {i:#X} differs outside the drawing's ({x:#04X} off, {y:#04X} on)");
        }
    }
}

#[test]
fn crosswich_walking_and_turning() {
    same_game(0x17, 0, false, 300, &[0x48, 0x48, 0x4B]);
}

#[test]
fn daggerfall_city() {
    same_game(0x11, 0x4CF, false, 300, &[0x48, 0x4D, 0x48]);
}

#[test]
fn wilderness_road() {
    same_game(0x11, 0xB3, false, 300, &[0x48, 0x4B, 0x4B]);
}

/// In a dungeon the long view draws nothing and raises nothing.
#[test]
fn dungeon_untouched() {
    same_game(0x11, 0xB3, true, 100, &[0x48, 0x4B]);
}

/// By night (the light's shade row) and at dusk (a kind-8 light) the far
/// layer takes other paths; the game stays the same.
#[test]
fn night_and_dusk() {
    same_game_at(0x11, 0xB3, false, Some(0x500), 150, &[0x48, 0x4B]);
    same_game_at(0x17, 0, false, Some(0x432), 150, &[0x48, 0x4D]);
}

/// The modern renderer's capture leaves the game as it was, every byte of
/// it, the screen included (it draws nothing into the machine).
#[test]
fn modern_capture() {
    same_game_with(0x17, 0, false, None, 200, &[0x48, 0x48, 0x4B], capturing);
    same_game_with(0x11, 0x4CF, false, Some(0x1E0), 150, &[0x48, 0x4D], capturing);
    same_game_with(0x11, 0xB3, true, None, 80, &[0x48, 0x4B], capturing);
}
