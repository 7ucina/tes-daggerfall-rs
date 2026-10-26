//! sosez.c: the game's glue to HMI's SOS library, and the Engine's sound
//! set-up.
//!
//! Ported bit-exact: 11870, a song by name from MIDI.BSA (its archive
//! handle at [1A3F44]) into a heap buffer behind a 20h-byte caller
//! struct, loaded by A021C (sos.rs); the buffer kept at [18DC34] and
//! [1A3F48], its size at [1A3F4C].
//!
//! Not bit-exact: `setup`, the state 68A1D (sound.c's start-up) and 11016
//! (sosez's init) leave for the sequencer, without HMISET.CFG (1149A) or
//! the drivers' own loading (9EC82 reads HMIMDRV.386 into DOS memory and
//! 9FEE5 hands it the banks: here src/opl3drv.rs is the driver). See
//! docs/rounds/audio-5.md.
use crate::archive::{self, ArchiveHooks};
use crate::cstring::memset_at;
use crate::machine::Machine;
use crate::sos::{self, SosHooks};

/// "sosez.c".
pub const SOSEZ_C: u32 = 0x17_00D5;
/// MIDI.BSA's handle.
pub const BSA: u32 = 0x1A_3F44;
/// The song buffer (its 20h-byte struct first) and its size.
pub const BUFFER: u32 = 0x18_DC34;
pub const SONG_PTR: u32 = 0x1A_3F48;
pub const SONG_SIZE: u32 = 0x1A_3F4C;
const FREED: u32 = 0x9797_9797;

/// What 11870 asks besides the sequencer.
pub trait EzHooks: SosHooks + ArchiveHooks {
    /// A00AF: the game's allocation (file, line).
    fn game_alloc(&mut self, m: &mut Machine, size: u32, file: u32, line: u32) -> u32;
    /// A0024: the game's free.
    fn game_free(&mut self, m: &mut Machine, ptr: u32, file: u32, line: u32);
}

/// 11870: the song `name` (13 characters at most, any case) read from
/// MIDI.BSA behind a cleared 20h-byte struct naming it, and loaded. The
/// song's handle; 0 when the buffer can't be had, -1 when A021C refuses it
/// (the buffer freed). None: the archive's not-found box ended the game.
pub fn load_song(m: &mut Machine, h: &mut impl EzHooks, name: u32) -> Option<u32> {
    let bsa = m.r32(BSA);
    let i = archive::find(m, h, bsa, name, 0xD)?;
    let size = archive::size(m, m.r32(BSA), i);
    let buf = h.game_alloc(m, size.wrapping_add(0x20), SOSEZ_C, 0x181);
    if buf == 0 {
        return Some(0);
    }
    archive::load(m, m.r32(BSA), i, buf + 0x20);
    memset_at(m, buf, 0, 0x20, SOSEZ_C, 0x18D, 4);
    m.w32(buf, buf + 0x20);
    match sos::load(m, h, buf + 0x20) {
        Ok(slot) => {
            m.w32(BUFFER, buf);
            m.w32(SONG_PTR, buf);
            m.w32(SONG_SIZE, size.wrapping_add(0x20));
            // 994F0: the buffer locked (DPMI)
            h.call(m, 0x9_94F0, &[buf, size.wrapping_add(0x20)]);
            Some(slot)
        }
        Err(_) => {
            if buf != 0 && buf != FREED {
                h.game_free(m, buf, SOSEZ_C, 0x196);
            }
            Some(0xFFFF_FFFF)
        }
    }
}
