//! The Engine's sound: the game's sound.c, objlib.c's sample cache and the
//! SOS sequencer run as their ports; the drivers are the front end's.
//!
//! Always routed (with music off - [1A3F5D] 0, as the harness's sessions
//! and tests/turns.rs have it - each returns as the original does): the
//! sound.c entries 6974E/697E3/698EC/698AF/6987B (music), 68C06 (the
//! effects' frame update), 696A3/696F9, the play-by-id wrappers 69938/
//! 6998C/699D8/69A62/69AB8 and 85A51.
//!
//! With `Audio` (Options::sound), 68A1D runs as ported (soundinit.rs):
//! HMISET.CFG, sosez's init, the master volume, MIDI.BSA, the channels and
//! the game's 140 Hz slot, with the drivers' own loading answered here
//! (`SosHooks::call`): 9EC82 puts the ported OPL3 driver (src/opl3drv.rs)
//! in device slot 0 with its channel records, 9FEE5 hands it MELODIC.BNK
//! and DRUM.BNK, 9F4DE stands the front end's mixer in for the digital
//! driver - its 90 Hz slot's callback (`DIGITAL_TICK`) plays the voices -,
//! 9F253 lets the MIDI slot go. The timer then runs at the fastest slot's
//! rate (140 Hz): `Engine::audio_ticks` raises its interrupts, a song
//! ticks at its own rate among them and CDDA8 counts [1A3F40] (the turn
//! no longer adds its 8). Not modelled: the drivers' images (their
//! entry points stand in for HMIMDRV.386/HMIDRV.386) and OPL2 (A002h).
//! - Digital: SOS's sample calls (A2504 start, A2460 done, A2687 stop,
//!   A20BF pan, A1ED5 volume) become `Voice`s: the sample's bytes (8-bit
//!   unsigned, mono), its rate, volume pair, pan and loop count. A voice is
//!   done once its length has played at its rate by the timer's count.
//!
//! The front end takes the OPL writes (`Audio::opl`, each with the timer
//! interrupt it came in) and the voices.
use crate::damage::ScreenHooks;
use crate::engine::Defaults;
use crate::heap;
use crate::machine::Machine;
use crate::opl3drv::Opl3Driver;
use crate::samples::{self, SampleHooks};
use crate::sos::{self, SosHooks};
use crate::{sosez, sound};

/// One sample playing (SOS's digital structure as A2504 got it).
#[derive(Clone, Debug)]
pub struct Voice {
    pub handle: u32,
    pub data: Vec<u8>,
    pub rate: u32,
    /// Left and right volumes, 0..7FFFh (the structure's +2Ch pair).
    pub volume: u32,
    /// 0 left .. 8000h centre .. FFFFh right.
    pub pan: u32,
    /// -1: loops until stopped.
    pub looping: bool,
    /// Samples played by the Engine's clock, times 90 (the digital
    /// driver's 90 Hz slot adds the rate each call).
    pub played: u64,
    /// A movie's sound block (its blocks play end to end).
    pub stream: bool,
    /// The block it comes straight after (its handle), 0 none.
    pub follows: u32,
}

/// The front end's ear: how much time a frame it has shown took, and the
/// sound made in it. Asked for every frame, a turn's (`Engine::sound_frame`)
/// and one shown inside a turn (a menu, a map, a box, a movie: the timer's
/// interrupts go on through those as well).
pub trait Listener {
    /// The timer interrupts to raise for the frame, at `rate` a second.
    fn ticks(&mut self, rate: f64) -> u32;
    /// They have been: `n` of them.
    fn take(&mut self, audio: &mut Audio, n: u32, rate: f64);
}

/// A frame's sound, for the front end's `Defaults::listener` (none, or
/// sound off: nothing).
pub fn frame(m: &mut Machine, h: &mut Defaults) {
    if h.audio.is_none() {
        return;
    }
    let Some(mut l) = h.listener.take() else { return };
    let rate = timer_rate(m);
    let n = l.ticks(rate);
    ticks(m, h, n);
    if let Some(a) = h.audio.as_mut() {
        l.take(a, n, rate);
    }
    h.listener = Some(l);
}

pub struct Audio {
    pub driver: Opl3Driver,
    /// OPL writes (port 0..3 from 388h, value) with the timer interrupt
    /// (count since the start) each came in; the front end drains it.
    pub opl: Vec<(u64, u8, u8)>,
    taken: usize,
    /// Timer interrupts raised.
    pub ticks: u64,
    pub voices: Vec<Voice>,
    next: u32,
    melodic: Vec<u8>,
    drum: Vec<u8>,
    /// Banks 9FEE5 has handed the driver so far.
    banks_given: u32,
}

impl Audio {
    /// The OPL3 driver and banks from the game's directory.
    pub fn load(dir: &std::path::Path) -> Result<Audio, String> {
        let read = |n: &str| std::fs::read(dir.join(n)).map_err(|e| format!("{n}: {e}"));
        let driver = Opl3Driver::from_file(&read("HMIMDRV.386")?).ok_or("HMIMDRV.386: no OPL3 driver")?;
        Ok(Audio {
            driver,
            opl: Vec::new(),
            taken: 0,
            ticks: 0,
            voices: Vec::new(),
            next: 0,
            melodic: read("MELODIC.BNK")?,
            drum: read("DRUM.BNK")?,
            banks_given: 0,
        })
    }

    /// The driver's new writes onto `opl`, stamped with the tick.
    fn collect(&mut self) {
        let w = &self.driver.writes;
        for &(p, v) in &w[self.taken..] {
            self.opl.push((self.ticks, p, v));
        }
        self.taken = w.len();
    }
}

/// The timer's rate (Hz) from SOS's PIT divisor.
pub fn timer_rate(m: &Machine) -> f64 {
    let pit = m.r32(sos::PIT).max(1);
    0x12_34DC as f64 / pit as f64
}

/// The digital driver's 90 Hz timer callback as the Engine's 9F4DE leaves
/// it at [18DD40] (the real one is an entry of HMIDRV.386 loaded into DPMI
/// memory): each call plays a 90th of a second of the voices.
pub const DIGITAL_TICK: u32 = 0xF_FFF0;

/// The profile 1149A keeps on its stack: where 68A1D's call leaves it when
/// called from the harness's stack top (gen_soundinit).
const FRAME: u32 = 0x3F_0000 - 0xEC;

/// 68A1D with sound: soundinit::start (HMISET.CFG, sosez's init with the
/// drivers' loading answered here - see `SosHooks::call` -, the 140 Hz
/// slot); 1 as the harness's sessions answer it without sound.
pub fn start(m: &mut Machine, h: &mut Defaults) -> u32 {
    if h.audio.is_none() {
        return 1;
    }
    let r = crate::soundinit::start(m, h, FRAME).unwrap_or(0);
    if let Some(a) = h.audio.as_mut() {
        a.collect();
    }
    r
}

/// Is the game's 140 Hz slot running (sound on and 69B0E's slot live)?
/// Then the timer interrupts count [1A3F40], not the Engine's turn.
pub fn timer_live(m: &Machine) -> bool {
    let s = m.r32(crate::soundinit::GAME_SLOT);
    m.r8(crate::soundinit::MUSIC_ON) != 0
        && s < 16
        && m.r32(sos::CALLBACKS + s * 4) == crate::soundinit::GAME_TICK
}

/// Raise `n` timer interrupts: SOS's slots run (the song's tick, the
/// game's 140 Hz count, the digital driver's 90 Hz voices), the OPL
/// writes collected.
pub fn ticks(m: &mut Machine, h: &mut Defaults, n: u32) {
    if h.audio.is_none() {
        return;
    }
    for _ in 0..n {
        sos::irq(m, h);
        let a = h.audio.as_mut().unwrap();
        a.ticks += 1;
        a.collect();
    }
}

fn digital(a: &mut Audio, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
    let arg = |i: usize| args.get(i).copied().unwrap_or(0);
    let voice = |a: &mut Audio, hd: u32| a.voices.iter().position(|v| v.handle == hd & 0xFFFF);
    match addr {
        // A2504: start the structure's sample
        0xA_2504 => {
            let s = arg(1);
            let (data, len) = (m.r32(s), m.r32(s + 0xC));
            let bytes = if (data as usize).saturating_add(len as usize) <= m.mem.len() {
                m.mem[data as usize..(data + len) as usize].to_vec()
            } else {
                Vec::new()
            };
            a.next = (a.next + 1) & 0x7FFF;
            let handle = a.next;
            a.voices.push(Voice {
                handle,
                data: bytes,
                rate: m.r32(s + 0x34),
                volume: m.r32(s + 0x2C),
                pan: m.r32(s + 0x44),
                looping: m.r32(s + 0x30) == 0xFFFF_FFFF,
                played: 0,
                stream: false,
                follows: 0,
            });
            handle
        }
        // A2460: done (nonzero) once played through or unknown
        0xA_2460 => match voice(a, arg(1)) {
            Some(i) => {
                let v = &a.voices[i];
                if !v.looping && v.played >= v.data.len() as u64 * 90 {
                    a.voices.remove(i);
                    1
                } else {
                    0
                }
            }
            None => 1,
        },
        0xA_2687 => {
            if let Some(i) = voice(a, arg(1)) {
                a.voices.remove(i);
            }
            0
        }
        0xA_20BF => {
            if let Some(i) = voice(a, arg(1)) {
                a.voices[i].pan = arg(2);
            }
            0
        }
        0xA_1ED5 => {
            if let Some(i) = voice(a, arg(1)) {
                a.voices[i].volume = arg(2);
            }
            0
        }
        _ => 0,
    }
}

/// The Engine's sound routes (see the module's notes): Some(answer) for a
/// routine handled here.
pub fn route(m: &mut Machine, h: &mut Defaults, addr: u32, args: &[u32]) -> Option<u32> {
    let arg = |i: usize| args.get(i).copied().unwrap_or(0);
    let r = match addr {
        0x6_974E => {
            sound::play_music(m, h, arg(0));
            0
        }
        0x6_97E3 => {
            sound::stop_music(m, h);
            0
        }
        0x6_98EC => {
            sound::replay_music(m, h);
            0
        }
        0x6_98AF => {
            sound::set_music_volume(m, h, arg(0));
            0
        }
        0x6_987B => {
            sound::music_volume_again(m, h);
            0
        }
        0x6_8C06 => {
            sound::update(m, h);
            0
        }
        0x6_96A3 => {
            sound::stop(m, h, arg(0));
            0
        }
        0x6_96F9 => sound::finished(m, h, arg(0)),
        0x6_9938 => sound::play_sound(m, h, arg(0), arg(1), arg(2)).unwrap_or(0),
        0x6_998C => sound::play_sound_plain(m, h, arg(0)),
        0x6_99D8 => sound::play_sound_at(m, h, arg(0), arg(1), arg(2), arg(3), arg(4)).unwrap_or(0),
        0x6_9A62 => sound::play_sound_kept(m, h, arg(0), arg(1), true).unwrap_or(0),
        0x6_9AB8 => sound::play_sound_kept(m, h, arg(0), arg(1), false).unwrap_or(0),
        0x8_5A51 => samples::sample(m, h, arg(0)).unwrap_or(0),
        // SOS's sample queries with no front end: as the original's, on
        // its (absent) digital driver's tables
        0xA_2460 if h.audio.is_none() => sos::sample_done(m, arg(0), arg(1)),
        0xA_2687 if h.audio.is_none() => sos::sample_stop(m, arg(0), arg(1)),
        _ => {
            h.audio.as_ref()?;
            match addr {
                0x1_1870 => sosez::load_song(m, h, arg(0)).unwrap_or(0),
                0xA_27A0 => sos::start(m, h, arg(0)),
                0xA_2857 => sos::stop(m, h, arg(0)),
                0xA_0517 => sos::unload(m, h, arg(0)),
                0xA_2941 => sos::done(m, arg(0)),
                0xA_1D3C => {
                    sos::master_volume(m, h, arg(0));
                    0
                }
                0xA_1A2B => sos::song_volume(m, h, arg(0), arg(1)),
                // A277F (a buffer's size, for a lock), DPMI's lock/unlock
                0xA_277F | 0x9_94F0 | 0x9_957D => {
                    crate::engine::noop(addr);
                    0
                }
                0xA_2504 | 0xA_2460 | 0xA_2687 | 0xA_20BF | 0xA_1ED5 => {
                    let a = h.audio.as_mut().unwrap();
                    digital(a, m, addr, args)
                }
                _ => return None,
            }
        }
    };
    if let Some(a) = h.audio.as_mut() {
        a.collect();
    }
    Some(r)
}

impl ScreenHooks for Defaults {
    fn screen(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.answer(m, addr, args)
    }
}

impl SosHooks for Defaults {
    fn send(&mut self, _: &mut Machine, _: u32, msg: [u8; 3], _: u32) {
        if let Some(a) = self.audio.as_mut() {
            a.driver.send(msg);
        }
    }
    /// A5F87: the checked malloc (A10A8); DPMI's lock keeps nothing.
    fn alloc(&mut self, m: &mut Machine, size: u32) -> u32 {
        heap::checked_malloc(m, size)
    }
    /// A5FED: the checked free (A117E).
    fn free(&mut self, m: &mut Machine, ptr: u32, _: u32) {
        heap::checked_free(m, ptr);
    }
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let arg = |i: usize| args.get(i).copied().unwrap_or(0);
        match addr {
            // 9EC82: the MIDI driver (HMIMDRV.386's, ported: opl3drv.rs)
            // into device slot 0: its channel records ([163D48 + id*4]
            // channels, 24h each, as 9EC82's tail counts them), the
            // driver's init, handle 0
            0x9_EC82 if self.audio.is_some() => {
                // the driver's image first: a DPMI block of 38B0h
                let _ = heap::dpmi_alloc(m, 0x38B0);
                let id = m.r32(arg(0));
                let n = m.r32(0x16_3D48u32.wrapping_add(id.wrapping_mul(4)));
                let recs = heap::checked_malloc(m, n.wrapping_mul(0x24).wrapping_add(1));
                m.w32(sos::DEVICES, id);
                m.w32(sos::DEVICES + 4, recs);
                m.w8(sos::DEVICES - 3, m.r8(sos::DEVICES - 3) | 1);
                m.w32(arg(1), 0);
                self.audio.as_mut().unwrap().driver.init();
                sos::channels(m, self, 0, id);
                0
            }
            // 9F4DE: the digital driver - the front end's mixer: handle 0,
            // its 90 Hz callback the Engine's
            0x9_F4DE => {
                m.w32(arg(1), 0);
                m.w32(0x18_DD40, DIGITAL_TICK);
                0
            }
            // 9FEE5: a bank into the MIDI driver (melodic, then drum)
            0x9_FEE5 => {
                if let Some(a) = self.audio.as_mut() {
                    let b = if a.banks_given == 0 { a.melodic.clone() } else { a.drum.clone() };
                    a.banks_given += 1;
                    a.driver.set_bank(b);
                }
                0
            }
            // 9F253: the MIDI driver unloaded: its device slot let go
            0x9_F253 => {
                m.w32(sos::DEVICES.wrapping_add(arg(0).wrapping_mul(sos::DEVICE)), 0);
                0
            }
            crate::soundinit::GAME_TICK => {
                crate::soundinit::game_tick(m);
                0
            }
            DIGITAL_TICK => {
                if let Some(a) = self.audio.as_mut() {
                    for v in &mut a.voices {
                        v.played += v.rate as u64;
                    }
                }
                0
            }
            // the PIT, the PIC's mask, the timer vector and the BIOS chain
            // (the front end's), SOS's systems and the drivers' unloading,
            // DPMI's lock and unlock
            0xA_3C53 | 0xA_3C99 | 0xA_3DAC | 0xA_3D54 | 0xA_3D80 | 0x9_E8BB | 0x9_E8FF | 0x9_E9C2 | 0x9_F9A7
            | 0x9_EC0A | 0x9_E95B | 0x9_94F0 | 0x9_957D => 0,
            _ => self.answer(m, addr, args),
        }
    }
}

impl sosez::EzHooks for Defaults {
    fn game_alloc(&mut self, m: &mut Machine, size: u32, file: u32, line: u32) -> u32 {
        heap::alloc(m, size, file, line)
    }
    fn game_free(&mut self, m: &mut Machine, ptr: u32, file: u32, line: u32) {
        heap::release(m, ptr, file, line);
    }
}

impl SampleHooks for Defaults {
    fn alloc(&mut self, m: &mut Machine, size: u32, file: u32, line: u32) -> u32 {
        heap::alloc(m, size, file, line)
    }
    fn free(&mut self, m: &mut Machine, ptr: u32, file: u32, line: u32) {
        heap::release(m, ptr, file, line);
    }
    /// DPMI's lock and unlock (994F0, 9957D): nothing to keep in memory.
    fn lock(&mut self, _: &mut Machine, unlock: bool, _: u32, _: u32) {
        crate::engine::noop(if unlock { 0x9_957D } else { 0x9_94F0 });
    }
}
