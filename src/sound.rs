//! sound.c: the music by name.
//!
//! The song playing is named at 1A3F50 (13 bytes) with its handle at
//! [1A3F30]; music is on while [1A3F5D] is set. The driver (697E3 stop,
//! 11870 load, A277F/994F0 the channel at [18DC34], A27A0 play) is
//! presentation: calls by address.

use crate::cstring::{stricmp, strcpy_at};
use crate::damage::ScreenHooks;
use crate::machine::Machine;

const SONG: u32 = 0x1A_3F50;
const HANDLE: u32 = 0x1A_3F30;
const MUSIC_ON: u32 = 0x1A_3F5D;
const CHANNEL: u32 = 0x18_DC34;
const SOUND_C: u32 = 0x17_5ACC;

/// 6974E: play the song named `name` unless it is the one playing (names
/// compared ignoring case): the old one stopped, the name kept (checked
/// strcpy, 13 bytes), the new one loaded and its handle kept, the channel
/// reset when there is one, and the song started.
pub fn play_music(m: &mut Machine, h: &mut impl ScreenHooks, name: u32) {
    if m.r8(MUSIC_ON) == 0 || stricmp(m, SONG, name) == 0 {
        return;
    }
    h.screen(m, 0x6_97E3, &[]);
    strcpy_at(m, SONG, name, 0xD, SOUND_C, 0x176);
    let handle = h.screen(m, 0x1_1870, &[SONG]);
    m.w32(HANDLE, handle);
    let ch = m.r32(CHANNEL);
    if ch != 0 {
        let v = h.screen(m, 0xA_277F, &[ch]);
        h.screen(m, 0x9_94F0, &[ch, v]);
    }
    let handle = m.r32(HANDLE);
    h.screen(m, 0xA_27A0, &[handle]);
}
