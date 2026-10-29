//! Round fix-thumbnail: ShortcutSaveThumbnail on the case
//! harness/confirm_fixes.py `shortcut_thumb` runs on the original - ctrl+B
//! in 425F2 opens the save screen 7B222(1) without the thumbnail 7EE38
//! (which only the options screen 4330A takes), so IMAGE.RAW gets whatever
//! [147954] + 5DC0h held. With the fix off the buffer is left as it was;
//! with it on it holds every fourth pixel of every fourth row of the screen
//! before the save screen opens.
use daggerfall::disease::ScheduleHooks;
use daggerfall::fixes;
use daggerfall::input::{InputHooks, frame_input};
use daggerfall::machine::Machine;
use daggerfall::spellbook::BookHooks;
mod common;

const SCREEN: u32 = 0x14_3550;
const WORK: u32 = 0x14_7954;
const KEYS: u32 = 0x14_2308;

/// The calls by address, with the thumbnail's first and last bytes when
/// the save screen opens.
#[derive(Default)]
struct Rec {
    calls: Vec<String>,
}

impl InputHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let at = m.r32(WORK) + 0x5DC0;
        if addr == 0x7_B222 {
            self.calls.push(format!("7b222 {:x} {:02x} {:02x}", args[0], m.r8(at), m.r8(at + 0xF9F)));
        } else {
            self.calls.push(format!("{addr:x}"));
        }
        0
    }
}

impl BookHooks for Rec {
    fn open(&mut self, _: &mut Machine, _: u32) -> u32 {
        0
    }
    fn picture(&mut self, _: &mut Machine, _: u32) {}
    fn text(&mut self, _: &mut Machine, _: u32, _: u32, _: u32, _: u32, _: u32) {}
    fn font(&mut self, _: &mut Machine, _: u32) {}
    fn poll(&mut self, _: &mut Machine, _: u32) -> u32 {
        0
    }
    fn show(&mut self, _: &mut Machine, _: u32) {}
    fn sound(&mut self, _: &mut Machine, _: u32, _: u32, _: u32) {}
    fn say(&mut self, _: &mut Machine, _: u32) {}
    fn broadcast(&mut self, _: &mut Machine, _: u32, _: u32) {}
    fn cast(&mut self, _: &mut Machine, _: u32, _: u32, _: u32) {}
}

impl ScheduleHooks for Rec {
    fn message(&mut self, _: &mut Machine, _: u32) {}
    fn notice(&mut self, _: &mut Machine, _: u32, _: u32) {}
    fn paper_doll(&mut self, _: &mut Machine) {}
    fn hands(&mut self, _: &mut Machine) {}
}

/// confirm_fixes.py `shortcut_thumb`: "425F2 ctrl+B: 7B222 | 4330A: 7EE38".
/// A screen of x + y and a stale thumbnail of 5Ah, ctrl+B held: the save
/// screen opens on the stale bytes with the fix off, on the screen's
/// (0, 0) and (316, 196) with it on.
#[test]
fn shortcut_save_thumbnail_both_sides() {
    if common::machine().is_none() {
        return;
    }
    let (screen, work) = (0x30_0000u32, 0x31_0000u32);
    let run = |on: bool| {
        let mut m = common::machine().unwrap();
        m.w32(SCREEN, screen);
        m.w32(WORK, work);
        for y in 0..200u32 {
            for x in 0..320u32 {
                m.w8(screen + y * 320 + x, (x + y) as u8);
            }
        }
        for i in 0..0xFA0 {
            m.w8(work + 0x5DC0 + i, 0x5A);
        }
        m.w8(KEYS + 0x1D, 1);
        m.w8(KEYS + 0x30, 1);
        m.fixes = if on { 1 << fixes::SHORTCUT_SAVE_THUMBNAIL.bit } else { 0 };
        let mut h = Rec::default();
        let _ = frame_input(&mut m, &mut h);
        let thumb = m.mem[(work + 0x5DC0) as usize..(work + 0x5DC0 + 0xFA0) as usize].to_vec();
        (h.calls, thumb)
    };
    let (off, stale) = run(false);
    assert_eq!(off.first().map(String::as_str), Some("7b222 1 5a 5a"), "{off:?}");
    assert!(stale.iter().all(|&b| b == 0x5A));
    let (on, thumb) = run(true);
    assert_eq!(on.first().map(String::as_str), Some("7b222 1 00 00"), "{on:?}");
    for (i, &b) in thumb.iter().enumerate() {
        let (x, y) = (i as u32 % 80 * 4, i as u32 / 80 * 4);
        assert_eq!(b, (x + y) as u8, "pixel {i}");
    }
}
