//! Sound for the front end (feature "audio"): the Engine's OPL writes
//! through an OPL3 emulator (nuked-opl3, a Rust port of Nuked-OPL3,
//! LGPL-2.1-or-later), its voices (8-bit unsigned mono samples at their
//! rates, with SOS's volume pair and pan) mixed in, at 44.1 kHz stereo.
//! Out to a WAV file (`--wav` with `--shot`) or, live, to `aplay` or
//! `pw-play` reading the stream on their standard input.
use std::collections::HashMap;
use std::io::Write;
use std::process::{Child, ChildStdin, Command, Stdio};

use daggerfall::engine::Engine;
use nuked_opl3::Opl3Chip;

pub const RATE: u32 = 44_100;

/// A voice as the mixer keeps it.
struct Playing {
    data: Vec<u8>,
    rate: u32,
    volume: u32,
    pan: u32,
    looping: bool,
    /// Position in the sample, in samples (fractional).
    pos: f64,
}

/// A voice in a batch: handle, rate, volume, pan, looping, and the
/// sample's bytes when the mixer hasn't had them.
pub type BatchVoice = (u32, u32, u32, u32, bool, Option<Vec<u8>>);

/// What the game thread hands the mixer for a stretch of timer ticks.
pub struct Batch {
    /// OPL writes: (tick within the batch, port offset, value).
    pub opl: Vec<(u32, u8, u8)>,
    /// The voices still playing.
    pub voices: Vec<BatchVoice>,
    pub ticks: u32,
    /// Timer interrupts a second.
    pub rate: f64,
}

/// The Engine side: what has been handed on already.
#[derive(Default)]
pub struct Taker {
    tick_from: u64,
    /// The part of a timer interrupt still owed.
    owed: f64,
    sent: std::collections::HashSet<u32>,
}

impl Taker {
    /// Raise the timer interrupts `secs` of play make and take what they
    /// produced.
    pub fn take(&mut self, engine: &mut Engine, secs: f64) -> Option<Batch> {
        let rate = engine.audio_rate();
        engine.h.audio.as_ref()?;
        self.owed += secs * rate;
        let want = self.owed as u32;
        self.owed -= want as f64;
        engine.audio_ticks(want);
        let a = engine.h.audio.as_mut().unwrap();
        let opl = a.opl
            .iter()
            .map(|&(t, p, v)| (t.saturating_sub(self.tick_from + 1) as u32, p, v))
            .collect();
        // taken: the Engine keeps no more than it needs
        a.opl.clear();
        self.tick_from = a.ticks;
        let live: std::collections::HashSet<u32> = a.voices.iter().map(|v| v.handle).collect();
        self.sent.retain(|h| live.contains(h));
        let voices = a
            .voices
            .iter()
            .map(|v| {
                let data = self.sent.insert(v.handle).then(|| v.data.clone());
                (v.handle, v.rate, v.volume, v.pan, v.looping, data)
            })
            .collect();
        Some(Batch { opl, voices, ticks: want, rate })
    }
}

pub struct Mixer {
    chip: Opl3Chip,
    /// The OPL ports' latched register per bank.
    latch: [u16; 2],
    voices: HashMap<u32, Playing>,
}

impl Default for Mixer {
    fn default() -> Mixer {
        Mixer { chip: Opl3Chip::new(RATE), latch: [0; 2], voices: HashMap::new() }
    }
}

impl Mixer {
    fn write(&mut self, port: u8, v: u8) {
        let bank = (port >> 1) as usize & 1;
        if port & 1 == 0 {
            self.latch[bank] = v as u16 | (bank as u16) << 8;
        } else {
            self.chip.write_register(self.latch[bank], v);
        }
    }

    /// The batch as interleaved stereo samples.
    pub fn render(&mut self, b: &Batch) -> Vec<i16> {
        let live: std::collections::HashSet<u32> = b.voices.iter().map(|v| v.0).collect();
        self.voices.retain(|h, _| live.contains(h));
        for (h, rate, volume, pan, looping, data) in &b.voices {
            if let Some(d) = data {
                self.voices.insert(*h, Playing { data: d.clone(), rate: *rate, volume: *volume, pan: *pan, looping: *looping, pos: 0.0 });
            } else if let Some(p) = self.voices.get_mut(h) {
                p.volume = *volume;
                p.pan = *pan;
            }
        }
        let per_tick = RATE as f64 / b.rate.max(1.0);
        let mut out = Vec::new();
        let mut w = 0;
        let mut done = 0.0f64;
        for t in 0..b.ticks {
            while w < b.opl.len() && b.opl[w].0 <= t {
                let (_, p, v) = b.opl[w];
                self.write(p, v);
                w += 1;
            }
            let upto = per_tick * (t + 1) as f64;
            let n = (upto - done).round().max(0.0) as usize;
            done += n as f64;
            let mut buf = vec![0i16; n * 2];
            if n > 0 {
                let _ = self.chip.generate_stream(&mut buf);
            }
            self.mix(&mut buf);
            out.extend_from_slice(&buf);
        }
        while w < b.opl.len() {
            let (_, p, v) = b.opl[w];
            self.write(p, v);
            w += 1;
        }
        out
    }

    fn mix(&mut self, buf: &mut [i16]) {
        for v in self.voices.values_mut() {
            let step = v.rate as f64 / RATE as f64;
            let vol = (v.volume & 0xFFFF).min(0x7FFF) as f64 / 0x7FFF as f64;
            let pan = (v.pan & 0xFFFF) as f64 / 0xFFFF as f64;
            let (l, r) = ((1.0 - pan).min(0.5) * 2.0 * vol, pan.min(0.5) * 2.0 * vol);
            for frame in buf.chunks_mut(2) {
                let i = v.pos as usize;
                if i >= v.data.len() {
                    if v.looping && !v.data.is_empty() {
                        v.pos = 0.0;
                    } else {
                        break;
                    }
                }
                let s = (*v.data.get(v.pos as usize).unwrap_or(&0x80) as f64 - 128.0) * 128.0;
                frame[0] = (frame[0] as f64 + s * l).clamp(-32768.0, 32767.0) as i16;
                frame[1] = (frame[1] as f64 + s * r).clamp(-32768.0, 32767.0) as i16;
                v.pos += step;
            }
        }
    }
}

/// The samples as a 16-bit stereo WAV file.
pub fn write_wav(path: &str, samples: &[i16]) -> std::io::Result<()> {
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    let bytes = (samples.len() * 2) as u32;
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + bytes).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?;
    f.write_all(&2u16.to_le_bytes())?;
    f.write_all(&RATE.to_le_bytes())?;
    f.write_all(&(RATE * 4).to_le_bytes())?;
    f.write_all(&4u16.to_le_bytes())?;
    f.write_all(&16u16.to_le_bytes())?;
    f.write_all(b"data")?;
    f.write_all(&bytes.to_le_bytes())?;
    for s in samples {
        f.write_all(&s.to_le_bytes())?;
    }
    f.flush()
}

/// A player reading raw 16-bit stereo at `RATE` on its standard input.
pub struct Player {
    _child: Child,
    pipe: ChildStdin,
}

impl Player {
    pub fn spawn() -> Option<Player> {
        let rate = RATE.to_string();
        let tries: [(&str, Vec<&str>); 2] = [
            ("aplay", vec!["-q", "-f", "S16_LE", "-c", "2", "-r", &rate]),
            ("pw-play", vec!["--format", "s16", "--channels", "2", "--rate", &rate, "-"]),
        ];
        for (cmd, args) in tries {
            if let Ok(mut c) = Command::new(cmd).args(&args).stdin(Stdio::piped()).stderr(Stdio::null()).spawn() {
                let pipe = c.stdin.take()?;
                return Some(Player { _child: c, pipe });
            }
        }
        None
    }

    pub fn play(&mut self, samples: &[i16]) -> bool {
        let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        self.pipe.write_all(&bytes).is_ok()
    }
}
