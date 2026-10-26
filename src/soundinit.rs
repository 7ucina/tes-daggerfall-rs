//! sound.c's start-up 68A1D and shut-down 68B1B with what they run of
//! sosez.c (11016 init, 112A1 shut-down, 1149A HMISET.CFG in hmiset.rs,
//! 1198A a bank file), SOS's timer set-up (9E1A1, 9E281, 9E7E2) and the
//! game's 140 Hz timer slot (69B0E add, 69B53 remove, CDDA8 its callback
//! counting [1A3F40]) - against the original (harness/gen_soundinit.py).
//!
//! By address (`SosHooks::call`): the drivers' and the system's own
//! loading and unloading - 9E8FF, 9E9C2 (SOS's driver system), 9EC82 (the
//! MIDI driver: HMIMDRV.386 into device slot 0), 9F4DE (the digital one),
//! 9FEE5 (a bank into the MIDI driver), 9F9A7/9F253 (each driver's
//! unload), 9EC0A/9E95B (the systems' shut-down) -, the hardware (A3C53
//! the PIT, A3C99/A3DAC the timer vector, A3D54/A3D80 the IRQ mask) and
//! DPMI's lock/unlock (994F0/9957D).
//!
//! Kept: 69B0E answers 9E2BB's slot through an out pointer 9E2BB leaves
//! alone on failure (all 16 slots taken: the original returns its
//! uninitialised local; never reached - here FFFFFFFFh); 112A1 removes
//! timer slot [18DD50] even when no digital driver set it (its value from
//! the data: slot 0, the game's 140 Hz one, as 68A1D's 69B0E took it);
//! 68B1B leaves [1A3F5D] (sound on) set.
use crate::archive;
use crate::damage::ScreenHooks;
use crate::hmiset::{self, SOSEZ_C};
use crate::machine::Machine;
use crate::sos::{self, SosHooks};
use crate::sosez::{self, EzHooks};
use crate::{clib, sound};

/// Sound on (68A1D's last step).
pub const MUSIC_ON: u32 = 0x1A_3F5D;
/// MIDI driver and banks loaded (11016).
pub const MIDI_ON: u32 = 0x1A_3F5E;
/// The game's 140 Hz timer slot (69B0E's answer).
pub const GAME_SLOT: u32 = 0x1A_3F3C;
/// The 140 Hz callback.
pub const GAME_TICK: u32 = 0xC_DDA8;
/// HMISET.CFG's IDs: digital, MIDI; the drivers' handles: MIDI, digital.
pub const DIGITAL_ID: u32 = 0x18_DD5C;
pub const MIDI_ID: u32 = 0x18_DD54;
const MIDI_HANDLE: u32 = 0x18_DD58;
const DIGITAL_HANDLE: u32 = 0x18_DD60;
/// The digital driver's timer slot and its callback (9F4DE's).
const DIGITAL_SLOT: u32 = 0x18_DD50;
const DIGITAL_TICK: u32 = 0x18_DD40;
/// The banks' buffers (1198A).
const MELODIC: u32 = 0x18_DD48;
const DRUM: u32 = 0x18_DD44;

/// Hooks: the game's allocations (EzHooks), SOS's by-address calls
/// (SosHooks::call, see the module's notes) and sound.c's.
pub trait SoundInitHooks: EzHooks + ScreenHooks {}
impl<T: EzHooks + ScreenHooks> SoundInitHooks for T {}

/// 9E7E2: the PIT's divisor kept and programmed (A3C53).
fn pit(m: &mut Machine, h: &mut impl SosHooks, div: u32) {
    m.w32(sos::PIT, div);
    h.call(m, 0xA_3C53, &[div]);
}

/// 9E1A1: SOS's timer: unless bit 0 of `flags`, the IRQ hooked (A3C99:
/// 9E818 on vector FFFFh, the mask round it) and bit 0 of [18B5B4] set;
/// with a `rate` and bit 0 clear, slot 15 the BIOS chain (9E8BB) at that
/// rate (FF00h: the PIT left at FFFFh) - else only the PIT's divisor
/// FFFFh kept. 0.
pub fn timer_init(m: &mut Machine, h: &mut impl SosHooks, rate: u32, flags: u32) -> u32 {
    m.w8(0x18_B41C, (flags & 2 != 0) as u8);
    if flags & 1 == 0 {
        m.w8(0x18_B418, 1);
        m.w8(sos::TIMER_FLAGS, m.r8(sos::TIMER_FLAGS) | 1);
        h.call(m, 0xA_3D54, &[]);
        h.call(m, 0xA_3C99, &[0xFFFF, 0x9_E818]);
        h.call(m, 0xA_3D80, &[]);
    } else {
        m.w8(sos::TIMER_FLAGS, m.r8(sos::TIMER_FLAGS) & 0xFE);
    }
    if rate == 0 || flags & 1 != 0 {
        m.w32(sos::PIT, 0xFFFF);
        return 0;
    }
    if rate == 0xFF00 {
        pit(m, h, 0xFFFF);
        m.w32(sos::RATES + 15 * 4, 0xFF00);
    } else {
        pit(m, h, 0x12_34DC / rate);
        m.w32(sos::RATES + 15 * 4, rate);
    }
    m.w32(sos::CALLBACKS + 15 * 4, 0x9_E8BB);
    m.w32(sos::STEPS + 15 * 4, 0x1_0000);
    0
}

/// 9E281: the timer's vector given back (A3DAC, the mask round it) when
/// 9E1A1 hooked it. 0.
pub fn timer_uninit(m: &mut Machine, h: &mut impl SosHooks) -> u32 {
    if m.r8(sos::TIMER_FLAGS) & 1 != 0 {
        h.call(m, 0xA_3D54, &[]);
        h.call(m, 0xA_3DAC, &[]);
        h.call(m, 0xA_3D80, &[]);
    }
    0
}

/// 1198A: the file `path` whole into a heap buffer (sosez.c 1B9h); 0 when
/// it won't open, no memory, or a short read (freed, 1C9h).
pub fn load_file(m: &mut Machine, h: &mut impl EzHooks, path: u32) -> u32 {
    let f = clib::open(m, path, 0x200, 0);
    if f == 0xFFFF_FFFF {
        return 0;
    }
    let size = clib::lseek(m, f, 0, 2);
    clib::lseek(m, f, 0, 0);
    let buf = h.game_alloc(m, size, SOSEZ_C, 0x1B9);
    if buf == 0 {
        clib::close(m, f);
        return 0;
    }
    if clib::read(m, f, buf, size) != size {
        clib::close(m, f);
        if buf != 0x9797_9797 {
            h.game_free(m, buf, SOSEZ_C, 0x1C9);
        }
        return 0;
    }
    clib::close(m, f);
    buf
}

/// The 4- and 2000h-byte lock list 11016 and 112A1 share (address, size).
const LOCKS: [(u32, u32); 11] = [
    (0x18_DC38, 0x10C),
    (0x18_DD64, 0x2E),
    (DIGITAL_ID, 4),
    (DIGITAL_HANDLE, 4),
    (DIGITAL_SLOT, 4),
    (MIDI_ID, 4),
    (MIDI_HANDLE, 4),
    (0x18_DD4C, 4),
    (0x18_DC34, 4),
    (MELODIC, 4),
    (DRUM, 4),
];

/// 11016: sosez's init with the digital and MIDI device IDs (-1: none):
/// 2B11h and 1000h kept, SOS's timer (FF00h) and driver system up; the
/// MIDI driver (9EC82: else its system down, 2) and the digital one
/// (9F4DE: else 1) with its 90 Hz slot; for A002h/A009h the banks
/// (MELODIC.BNK, DRUM.BNK: 3/4 when missing, 5 when the driver refuses
/// one; 112A1 first); then everything locked. 0.
pub fn init(m: &mut Machine, h: &mut impl SoundInitHooks, digital: u32, midi: u32) -> u32 {
    m.w32(0x18_DC3C, 0x2B11);
    m.w32(0x18_DC7C, 0x1000);
    timer_init(m, h, 0xFF00, 0);
    h.call(m, 0x9_E8FF, &[0, 0]);
    h.call(m, 0x9_E9C2, &[0, 0]);
    if midi != 0xFFFF_FFFF {
        m.w32(hmiset::MIDI_CFG, midi);
        if h.call(m, 0x9_EC82, &[hmiset::MIDI_CFG, MIDI_HANDLE]) != 0 {
            let d = m.r32(DIGITAL_HANDLE);
            h.call(m, 0x9_F9A7, &[d, 1, 1]);
            h.call(m, 0x9_E95B, &[]);
            h.call(m, 0x9_EC0A, &[]);
            return 2;
        }
    }
    if digital != 0xFFFF_FFFF {
        m.w32(0x18_DD3C, digital);
        if h.call(m, 0x9_F4DE, &[hmiset::DIGITAL_CFG, DIGITAL_HANDLE]) != 0 {
            h.call(m, 0x9_E95B, &[]);
            return 1;
        }
        let cb = m.r32(DIGITAL_TICK);
        if let Ok(s) = sos::timer_add(m, h, 0x5A, cb) {
            m.w32(DIGITAL_SLOT, s);
        }
    }
    if midi == 0xA002 || midi == 0xA009 {
        m.w8(MIDI_ON, 1);
        let b = load_file(m, h, 0x17_00C0);
        m.w32(MELODIC, b);
        if b == 0 {
            shutdown(m, h);
            return 3;
        }
        let b = load_file(m, h, 0x17_00CC);
        m.w32(DRUM, b);
        if b == 0 {
            shutdown(m, h);
            return 4;
        }
        for bank in [MELODIC, DRUM] {
            let (hd, b) = (m.r32(MIDI_HANDLE), m.r32(bank));
            if h.call(m, 0x9_FEE5, &[hd, 1, b]) != 0 {
                shutdown(m, h);
                return 5;
            }
        }
    }
    for (a, n) in LOCKS {
        h.call(m, 0x9_94F0, &[a, n]);
    }
    for bank in [MELODIC, DRUM] {
        let b = m.r32(bank);
        h.call(m, 0x9_94F0, &[b, 0x2000]);
    }
    0
}

/// 112A1: sosez's shut-down: timer slot [18DD50] removed, the drivers
/// unloaded (each only with its ID set), the systems and SOS's timer
/// down, everything unlocked, the banks freed (sosez.c BFh, C5h) and,
/// with a song's channel pointer [18DC34], the song's buffer (CBh). 1.
pub fn shutdown(m: &mut Machine, h: &mut impl SoundInitHooks) -> u32 {
    let s = m.r32(DIGITAL_SLOT);
    sos::timer_remove(m, h, s);
    if m.r32(DIGITAL_ID) != 0xFFFF_FFFF {
        let d = m.r32(DIGITAL_HANDLE);
        h.call(m, 0x9_F9A7, &[d, 1, 1]);
    }
    if m.r32(MIDI_ID) != 0xFFFF_FFFF {
        let d = m.r32(MIDI_HANDLE);
        h.call(m, 0x9_F253, &[d, 1]);
    }
    h.call(m, 0x9_EC0A, &[]);
    h.call(m, 0x9_E95B, &[]);
    timer_uninit(m, h);
    for (a, n) in LOCKS {
        h.call(m, 0x9_957D, &[a, n]);
    }
    for (bank, line) in [(MELODIC, 0xBF), (DRUM, 0xC5)] {
        let b = m.r32(bank);
        if b != 0 {
            h.call(m, 0x9_957D, &[b, 0x2000]);
            let b = m.r32(bank);
            if b != 0 && b != 0x9797_9797 {
                h.game_free(m, b, SOSEZ_C, line);
                m.w32(bank, 0x9797_9797);
            }
        }
    }
    if m.r32(sosez::BUFFER) != 0 {
        let (b, n) = (m.r32(sosez::SONG_PTR), m.r32(sosez::SONG_SIZE));
        h.call(m, 0x9_957D, &[b, n]);
        let b = m.r32(sosez::SONG_PTR);
        if b != 0 && b != 0x9797_9797 {
            h.game_free(m, b, SOSEZ_C, 0xCB);
            m.w32(sosez::SONG_PTR, 0x9797_9797);
        }
    }
    1
}

/// 69B0E: a timer slot calling `cb` at `rate` Hz (9E2BB) with sound on,
/// else FFFFFFFFh.
pub fn add_timer(m: &mut Machine, h: &mut impl SosHooks, cb: u32, rate: u32) -> u32 {
    if m.r8(MUSIC_ON) == 0 {
        return 0xFFFF_FFFF;
    }
    sos::timer_add(m, h, rate, cb).unwrap_or(0xFFFF_FFFF)
}

/// 69B53: timer slot `slot` removed (9E61A) with sound on.
pub fn remove_timer(m: &mut Machine, h: &mut impl SosHooks, slot: u32) {
    if m.r8(MUSIC_ON) != 0 {
        sos::timer_remove(m, h, slot);
    }
}

/// CDDA8: the game's 140 Hz tick, counted at [1A3F40] (motion.rs's
/// frame step reads it).
pub fn game_tick(m: &mut Machine) {
    m.w32(crate::motion::TICKS, m.r32(crate::motion::TICKS).wrapping_add(1));
}

/// 68A1D: HMISET.CFG (its profile on the stack at `frame`), sosez's init
/// with its IDs, the master volume (800h, A1D3C 7Fh), MIDI.BSA at
/// [1A3F44], the four channels free, sound on, sound.c's tables locked
/// and the 140 Hz slot at [1A3F3C]. 1, or 0 (no configuration, an init
/// error). None: HMISET.CFG's read stopped (hmiset's bounds).
pub fn start(m: &mut Machine, h: &mut impl SoundInitHooks, frame: u32) -> Option<u32> {
    if hmiset::read_config(m, 0x17_5AB8, frame)? & 0xFFFF == 0 {
        return Some(0);
    }
    let (d, i) = (m.r32(DIGITAL_ID), m.r32(MIDI_ID));
    if init(m, h, d, i) != 0 {
        return Some(0);
    }
    m.w32(0x18_DC64, 0x800);
    sos::master_volume(m, h, 0x7F);
    let bsa = archive::open(m, 0x17_5AC3, 0, false)?;
    m.w32(sosez::BSA, bsa);
    for ch in 0..4 {
        m.w32(0x1A_3BD8 + ch * 0x10C, 0x1234_5678);
    }
    m.w8(MUSIC_ON, 1);
    for (a, n) in [(0x1A_3AE8, 0x1430), (GAME_TICK, 0x1000), (crate::motion::TICKS, 0x1000)] {
        h.call(m, 0x9_94F0, &[a, n]);
    }
    let s = add_timer(m, h, GAME_TICK, 0x8C);
    m.w32(GAME_SLOT, s);
    Some(1)
}

/// 68B1B: with sound on, the 140 Hz slot removed, the song stopped
/// (697E3), MIDI.BSA closed, the four channels stopped, sosez shut down
/// and sound.c's tables unlocked.
pub fn stop(m: &mut Machine, h: &mut impl SoundInitHooks) {
    if m.r8(MUSIC_ON) == 0 {
        return;
    }
    let s = m.r32(GAME_SLOT);
    remove_timer(m, h, s);
    sound::stop_music(m, h);
    let bsa = m.r32(sosez::BSA);
    archive::close(m, bsa);
    for ch in 0..4 {
        sound::stop(m, h, ch);
    }
    shutdown(m, h);
    for (a, n) in [(0x1A_3AE8, 0x1430), (GAME_TICK, 0x1000), (crate::motion::TICKS, 0x1000)] {
        h.call(m, 0x9_957D, &[a, n]);
    }
}
