//! The Engine's sound: the game's sound.c, objlib.c's sample cache and the
//! SOS sequencer run as their ports; the drivers are the front end's.
//!
//! Always routed (with music off - [1A3F5D] 0, as the harness's sessions
//! and tests/turns.rs have it - each returns as the original does): the
//! sound.c entries 6974E/697E3/698EC/698AF/6987B (music), 68C06 (the
//! effects' frame update), 696A3/696F9, the play-by-id wrappers 69938/
//! 6998C/699D8/69A62/69AB8 and 85A51.
//!
//! With `Audio` (Options::sound), 68A1D's start-up leaves sound on:
//! - MIDI: device A009h (OPL3) in SOS's slot 0, its channel records
//!   (heap), sosez's resets through the ported OPL3 driver (src/opl3drv.rs)
//!   and MELODIC.BNK/DRUM.BNK into it; SOS's timer with only the BIOS
//!   chain's slot until a song starts, so a timer interrupt is a song tick
//!   at the song's rate (120 Hz) - `Engine::audio_ticks` raises them.
//!   Not modelled: HMISET.CFG (1149A), the drivers' loading (9EC82, 9F4DE,
//!   9FEE5), the digital driver's 90 Hz timer slot and the game's 140 Hz
//!   one (69B0E, CDDA8): the music's ticks are the same, only spread over
//!   fewer interrupts.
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
    /// Samples played by the Engine's clock (the timer's count).
    pub played: u64,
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

const MUSIC_ON: u32 = 0x1A_3F5D;

/// 68A1D with sound: what it, 1149A and 11016 leave for the sequencer and
/// sound.c (see the module's notes); 1.
pub fn start(m: &mut Machine, h: &mut Defaults) -> u32 {
    if h.audio.is_none() {
        return 1;
    }
    // 1149A's configuration: MIDI A009h, a digital device
    m.w32(0x18_DD54, 0xA009);
    m.w32(0x18_DD5C, 0xE016);
    // 11016: 18DC3C/18DC7C, 9E1A1(FF00h): the IRQ masked around changes,
    // the PIT at FFFFh and slot 15 the BIOS chain
    m.w32(0x18_DC3C, 0x2B11);
    m.w32(0x18_DC7C, 0x1000);
    m.w8(sos::TIMER_FLAGS, m.r8(sos::TIMER_FLAGS) | 1);
    m.w32(sos::PIT, 0xFFFF);
    m.w32(sos::CALLBACKS + 15 * 4, 0x9_E8BB);
    m.w32(sos::RATES + 15 * 4, 0xFF00);
    m.w32(sos::STEPS + 15 * 4, 0x1_0000);
    m.w32(sos::ACCS + 15 * 4, 0xFFFF_FFFF);
    m.w32(sos::SLOT_SONGS + 15 * 4, 0xFFFF_FFFF);
    // 9EC82: device slot 0, its channel records, the driver's init; then
    // sosez's resets and the banks (9FEE5)
    let a = h.audio.as_mut().unwrap();
    a.driver.init();
    // the records' memory: the count byte and 24h each ([163D48 + id*4]
    // channels, as 9EC82's tail counts them)
    let n = m.r32(0x16_3D48u32.wrapping_add(0xA009 * 4));
    let recs = heap::checked_malloc(m, n.wrapping_mul(0x24).wrapping_add(1));
    m.w32(sos::DEVICES, 0xA009);
    m.w32(sos::DEVICES + 4, recs);
    m.w8(sos::DEVICES - 3, m.r8(sos::DEVICES - 3) | 1);
    m.w32(0x18_DD58, 0);
    m.w32(0x18_DD60, 1);
    sos::channels(m, h, 0, 0xA009);
    let a = h.audio.as_mut().unwrap();
    let (mel, drum) = (a.melodic.clone(), a.drum.clone());
    a.driver.set_bank(mel);
    a.driver.set_bank(drum);
    m.w8(0x1A_3F5E, 1);
    // 68A1D: 18DC64, the master volume, MIDI.BSA, the channels free,
    // sound on
    m.w32(0x18_DC64, 0x800);
    sos::master_volume(m, h, 0x7F);
    let bsa = crate::archive::open(m, 0x17_5AC3, 0, false).unwrap_or(0xFFFF_FFFF);
    m.w32(sosez::BSA, bsa);
    for ch in 0..4 {
        m.w32(0x1A_3BD8 + ch * 0x10C, 0x1234_5678);
    }
    m.w8(MUSIC_ON, 1);
    if let Some(a) = h.audio.as_mut() {
        a.collect();
    }
    1
}

/// Raise `n` timer interrupts: the sequencer's ticks, the OPL writes
/// collected, the voices advanced.
pub fn ticks(m: &mut Machine, h: &mut Defaults, n: u32) {
    if h.audio.is_none() {
        return;
    }
    let rate = timer_rate(m);
    for _ in 0..n {
        sos::irq(m, h);
        let a = h.audio.as_mut().unwrap();
        a.ticks += 1;
        a.collect();
        for v in &mut a.voices {
            v.played += (v.rate as f64 / rate) as u64;
        }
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
            });
            handle
        }
        // A2460: done (nonzero) once played through or unknown
        0xA_2460 => match voice(a, arg(1)) {
            Some(i) => {
                let v = &a.voices[i];
                if !v.looping && v.played >= v.data.len() as u64 {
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
                0xA_277F | 0x9_94F0 | 0x9_957D => 0,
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
        match addr {
            // the PIT, the PIC's mask and the BIOS chain: the front end's
            0xA_3C53 | 0xA_3D54 | 0xA_3D80 | 0x9_E8BB => 0,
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
    fn lock(&mut self, _: &mut Machine, _: bool, _: u32, _: u32) {}
}
