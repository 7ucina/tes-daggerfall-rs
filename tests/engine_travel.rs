//! Fast travel in the Engine, end to end: the travel map opens on its
//! binding (9A993), the frame (9AC43) draws it, a click on the whole map
//! shows a region (9BD31 / 9B81A), a click on a place plans the journey
//! (9CC3F) and the dialog's begin button (9C3E7) pays, travels (9CEC4),
//! closes the map and enters the place (876AD): the player arrives there
//! with the journey's time passed.
mod common;

use daggerfall::engine::{Engine, Input};

const MODE: u32 = 0x19_6274;
const REGION_SHOWN: u32 = 0x19_0CE4;
const DIALOG: u32 = 0x19_0CE5;
const WHOLE_MAP: u32 = 0x1A_A66C;
const LOCATIONS: u32 = 0x19_6A9C;
const COUNT: u32 = 0x19_6A28;
const SELECTED: u32 = 0x18_89BD;
const ORIGINS: u32 = 0x18_8898;
const DIALOG_BUTTONS: u32 = 0x18_87F4;
const MINUTES: u32 = 0x19_5BF4;
const WORLD: u32 = 0x19_5AC4;

/// A click at (x, y): the button down for a turn, then up.
fn click(e: &mut Engine, x: i32, y: i32) {
    e.turn(&Input { left: true, at: Some((x, y)), ..Input::default() }).expect("the click");
    e.turn(&Input { at: Some((x, y)), ..Input::default() }).expect("the button let go");
}

/// The first pixel of the whole map in region `region`'s colour, above
/// the map's bottom row (ACh).
fn region_pixel(e: &Engine, region: u8) -> (i32, i32) {
    let map = e.m.r32(WHOLE_MAP);
    for y in 0x10..0xAC {
        for x in 0..320 {
            if e.m.r8(map + y * 320 + x) == 0x80 + region {
                return (x as i32, y as i32);
            }
        }
    }
    panic!("region {region} isn't on the whole map");
}

#[test]
fn a_journey_on_the_travel_map() {
    let Some(img) = common::image() else { return };
    // outdoors (travel is allowed there, [1789FA] 1), in region 17h
    let mut e = Engine::scene_at(&img, Some((0x11, 0xB3, b't'))).expect("outdoors");
    // the scene's character is the booted data's, all attributes 0: its
    // full fatigue ((STR + END) * 64) is 0, so the moment after the
    // journey (which rests it to full) exhausts it and passing out
    // recurses without end, as the original's does. A character's
    // attributes (50 each) and fatigue, as a new game's are
    let p = e.m.r32(0x19_5BE0);
    for i in 0..8 {
        e.m.w16(p + 0x20 + 2 * i, 50);
        e.m.w16(p + 0x30 + 2 * i, 50);
    }
    e.m.w16(p + 0x9B, 100 << 6);
    e.turn(&Input::default()).expect("a turn outdoors");
    let start_minutes = e.m.r32(MINUTES);
    let start_world = e.m.r32(e.m.r32(WORLD) + 0x1B) & 0xFFFF;
    let press = e.input_for(&[0x1B]);
    assert!(!press.keys.is_empty(), "the travel map's action is bound");
    eprintln!("the travel map key: {:x?}", press.keys);
    e.turn(&press).expect("the key");
    e.turn(&Input::default()).expect("a turn with the map up");
    assert_eq!(e.m.r8(MODE), 0x13, "the travel map is open");
    // the map's palette (FMAP_PAL.COL, 8-bit, shifted to 6 by CD367) on
    // the DAC
    let dir = daggerfall::exe::Image::path().parent().unwrap().join("ARENA2");
    let col = std::fs::read(dir.join("FMAP_PAL.COL")).expect("FMAP_PAL.COL");
    let want: Vec<u8> = col[8..8 + 768].iter().map(|c| c >> 2).collect();
    assert_eq!(e.h.dac, want, "the map's palette on the DAC");
    // the whole map: region 11h clicked
    let (x, y) = region_pixel(&e, 0x11);
    click(&mut e, x, y);
    assert_eq!(e.m.r8(REGION_SHOWN), 0x12, "region 11h is shown");
    // a place on its map other than where the player is: its pixel from
    // the region's origin (shown when known: the map flags let all show)
    let (ox, oy) = (e.m.r16(ORIGINS + 4 * 0x12) as i16 as i32, e.m.r16(ORIGINS + 4 * 0x12 + 2) as i16 as i32);
    let n = e.m.r32(COUNT);
    let locs = e.m.r32(LOCATIONS);
    let mut target = None;
    for i in 0..n {
        let rec = locs + i * 0x11;
        let px = ((e.m.r32(rec + 4) & 0x1FF_FFFF) as i32 - (ox << 15)) >> 15;
        let pz = (-((e.m.r32(rec + 8) & 0xFF_FFFF) as i32 - ((0x1F3 - oy) << 15))) >> 15;
        if (10..310).contains(&px) && (10..150).contains(&pz) && e.m.r8(rec + 7) & 0xC0 == 0x40 {
            target = Some((i, px, pz + 0xC));
            break;
        }
    }
    let (i, x, y) = target.expect("a known place on the region's map");
    click(&mut e, x, y);
    assert_eq!(e.m.r32(SELECTED), i, "the place is picked");
    assert_eq!(e.m.r8(DIALOG), 1, "the journey's dialog is up");
    // the dialog's begin button (handler 9C3E7)
    let b = (0..10).map(|k| DIALOG_BUTTONS + 12 * k).find(|&b| e.m.r32(b + 8) == 0x9_C3E7).expect("begin");
    let w = |a: u32| e.m.r16(a) as i16 as i32;
    let (bx, by) = ((w(b) + w(b + 4)) / 2, (w(b + 2) + w(b + 6)) / 2);
    click(&mut e, bx, by);
    assert_eq!(e.m.r8(MODE), 0, "the map is closed");
    let game: Vec<u8> = (0..768).map(|i| e.m.r8(e.m.r32(0x19_97F4) + i) & 0x3F).collect();
    // the sky's own entries (1..1Fh from its SKYnn.DAT, FFh the hour's
    // colour: sky.rs's CD33A calls) are the sky's on the original too
    let not_sky = |p: &[u8]| -> Vec<u8> { p.iter().enumerate().filter(|(i, _)| !(3..0x60).contains(i) && *i < 0x2FD).map(|(_, &v)| v).collect() };
    assert_eq!(not_sky(&e.h.dac), not_sky(&game), "the game's palette back on the DAC");
    assert!(e.m.r32(MINUTES) > start_minutes, "time passed on the journey");
    let world = e.m.r32(e.m.r32(WORLD) + 0x1B) & 0xFFFF;
    assert_ne!(world, start_world, "the player is somewhere else");
    eprintln!(
        "travelled to place {i} (location {world:x}, from {start_world:x}) in {} minutes",
        e.m.r32(MINUTES).wrapping_sub(start_minutes)
    );
    let d = e.defaulted();
    for a in [0x9_A993u32, 0x9_AC43, 0x9_C3E7, 0x9_CEC4, 0x8_76AD] {
        assert_eq!(d.get(&a), None, "{a:x} runs as the port");
    }
}
