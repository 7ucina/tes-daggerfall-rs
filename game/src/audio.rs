//! Sound for the front end (feature "audio"): the Engine's OPL writes
//! through an OPL3 emulator (nuked-opl3, a Rust port of Nuked-OPL3,
//! LGPL-2.1-or-later), its voices (8-bit unsigned mono samples at their
//! rates, with SOS's volume pair and pan) mixed in, at 44.1 kHz stereo.
//! Out to a WAV file (`--wav` with `--shot`) or, live, to `aplay` or
//! `pw-play` reading the stream on their standard input.
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use daggerfall::engineaudio::{Audio, Listener};
use nuked_opl3::Opl3Chip;

pub const RATE: u32 = 44_100;

/// How far ahead a movie's sound is kept, in seconds: its next block comes
/// with the frame after the last one's end.
const LEAD: f64 = 0.05;

/// What the game may drop a voice before its end by, in seconds (a frame
/// and a tick of the 90 Hz it counts them by).
const TAIL: f64 = 0.03;

/// A voice as the mixer keeps it.
struct Playing {
    data: Vec<u8>,
    rate: u32,
    volume: u32,
    pan: u32,
    looping: bool,
    /// Position in the sample, in samples (fractional; below 0: it hasn't
    /// begun).
    pos: f64,
    /// A movie's.
    stream: bool,
}

impl Playing {
    /// Seconds of it still to come.
    fn left(&self) -> f64 {
        (self.data.len() as f64 - self.pos) / self.rate.max(1) as f64
    }
}

/// A voice in a batch, with the sample's bytes when the mixer hasn't had
/// them.
pub struct BatchVoice {
    handle: u32,
    rate: u32,
    volume: u32,
    pan: u32,
    looping: bool,
    stream: bool,
    follows: u32,
    data: Option<Vec<u8>>,
}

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

/// How long each frame's sound is.
enum Pace {
    /// So many seconds.
    Fixed(f64),
    /// As long as it took: the time since the last one. A frame that comes
    /// late (a place loading) has its sound whole, up to `LATE`.
    Clock(Option<Instant>),
}

/// The longest a frame's sound is by the clock, in seconds.
const LATE: f64 = 0.25;

/// The Engine's listener: each frame's interrupts, and what they made, to
/// the mixer.
pub struct Taker {
    pace: Pace,
    to: Sender<Batch>,
    tick_from: u64,
    /// The part of a timer interrupt still owed.
    owed: f64,
    sent: HashSet<u32>,
}

impl Taker {
    /// Each frame's sound `secs` long (films, shots).
    pub fn fixed(secs: f64) -> (Taker, Receiver<Batch>) {
        Taker::new(Pace::Fixed(secs))
    }

    /// Each frame's sound as long as the frame took.
    pub fn live() -> (Taker, Receiver<Batch>) {
        Taker::new(Pace::Clock(None))
    }

    fn new(pace: Pace) -> (Taker, Receiver<Batch>) {
        let (to, from) = std::sync::mpsc::channel();
        (Taker { pace, to, tick_from: 0, owed: 0.0, sent: HashSet::new() }, from)
    }
}

impl Listener for Taker {
    fn ticks(&mut self, rate: f64) -> u32 {
        let secs = match &mut self.pace {
            Pace::Fixed(s) => *s,
            Pace::Clock(last) => {
                let now = Instant::now();
                last.replace(now).map_or(0.0, |t| (now - t).as_secs_f64()).min(LATE)
            }
        };
        self.owed += secs * rate;
        let n = self.owed as u32;
        self.owed -= n as f64;
        n
    }

    fn take(&mut self, a: &mut Audio, n: u32, rate: f64) {
        let opl = a.opl.iter().map(|&(t, p, v)| (t.saturating_sub(self.tick_from + 1) as u32, p, v)).collect();
        // taken: the Engine keeps no more than it needs
        a.opl.clear();
        self.tick_from = a.ticks;
        let live: HashSet<u32> = a.voices.iter().map(|v| v.handle).collect();
        self.sent.retain(|h| live.contains(h));
        let voices = a
            .voices
            .iter()
            .map(|v| BatchVoice {
                handle: v.handle,
                rate: v.rate,
                volume: v.volume,
                pan: v.pan,
                looping: v.looping,
                stream: v.stream,
                follows: v.follows,
                data: self.sent.insert(v.handle).then(|| v.data.clone()),
            })
            .collect();
        let _ = self.to.send(Batch { opl, voices, ticks: n, rate });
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
        let live: HashSet<u32> = b.voices.iter().map(|v| v.handle).collect();
        let next: HashSet<u32> = b.voices.iter().filter(|v| v.data.is_some()).map(|v| v.follows).collect();
        // (one the game counts as played has its last moments still: they
        // are let out, or a click is heard at every sound's end)
        self.voices.retain(|h, p| live.contains(h) || next.contains(h) || !p.looping && p.left() < if p.stream { LEAD + TAIL } else { TAIL });
        for v in &b.voices {
            if let Some(d) = &v.data {
                // a movie's next block straight on from the last
                let before = self.voices.remove(&v.follows).filter(|p| v.follows != 0 && p.left() > 0.0);
                let p = match before {
                    Some(mut p) => {
                        p.data.drain(..p.pos.max(0.0) as usize);
                        p.pos -= p.pos.max(0.0).floor();
                        p.data.extend_from_slice(d);
                        p
                    }
                    None => {
                        let pos = if v.stream { -LEAD * v.rate as f64 } else { 0.0 };
                        Playing { data: d.clone(), rate: v.rate, volume: v.volume, pan: v.pan, looping: v.looping, pos, stream: v.stream }
                    }
                };
                self.voices.insert(v.handle, p);
            } else if let Some(p) = self.voices.get_mut(&v.handle) {
                p.volume = v.volume;
                p.pan = v.pan;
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
                if v.pos < 0.0 {
                    v.pos += step;
                    continue;
                }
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

/// How much sound the player holds before the sound card, in milliseconds:
/// what a blow is heard late by, and what a late frame may take. (aplay's
/// own choice is half a second.)
const HELD_MS: u32 = 100;

/// A player reading raw 16-bit stereo at `RATE` on its standard input.
struct Player {
    child: Child,
    pipe: ChildStdin,
}

impl Player {
    /// The first of the players that starts and stays, or what each said.
    fn spawn() -> Result<Player, String> {
        let rate = RATE.to_string();
        let (held, part) = (format!("--buffer-time={}", HELD_MS * 1000), format!("--period-time={}", HELD_MS * 200));
        let late = format!("{HELD_MS}ms");
        let tries: [(&str, Vec<&str>); 3] = [
            ("aplay", vec!["-q", &held, &part, "-f", "S16_LE", "-c", "2", "-r", &rate]),
            ("pw-play", vec!["--raw", "--latency", &late, "--format", "s16", "--channels", "2", "--rate", &rate, "-"]),
            // (before PipeWire 1.2 it took no --raw, and "-" was raw)
            ("pw-play", vec!["--latency", &late, "--format", "s16", "--channels", "2", "--rate", &rate, "-"]),
        ];
        let mut said = Vec::new();
        for (cmd, args) in tries {
            let started = Command::new(cmd).args(&args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn();
            let mut child = match started {
                Ok(c) => c,
                Err(e) => {
                    said.push(format!("{cmd}: {e}"));
                    continue;
                }
            };
            let (Some(pipe), Some(mut err)) = (child.stdin.take(), child.stderr.take()) else { continue };
            // one that can't play (no sound card, an option it hasn't) ends
            // at once
            std::thread::sleep(Duration::from_millis(200));
            if let Ok(Some(_)) = child.try_wait() {
                let mut s = String::new();
                let _ = err.read_to_string(&mut s);
                said.push(format!("{cmd}: {}", s.lines().last().unwrap_or("it ended")));
                continue;
            }
            // what it says later (a gap in the sound) isn't kept, but it is
            // read: a full pipe would stop it
            std::thread::spawn(move || {
                let mut b = [0; 256];
                while err.read(&mut b).is_ok_and(|n| n > 0) {}
            });
            small(&pipe);
            return Ok(Player { child, pipe });
        }
        said.dedup();
        Err(said.join("; "))
    }

    fn play(&mut self, samples: &[i16]) -> bool {
        let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        self.pipe.write_all(&bytes).is_ok()
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The pipe to the player made a small one (8 KB, 46 ms, for Linux's usual
/// 64): what waits in it is heard late too.
#[cfg(target_os = "linux")]
fn small(pipe: &ChildStdin) {
    use std::os::fd::AsRawFd;
    unsafe extern "C" {
        fn fcntl(fd: i32, cmd: i32, ...) -> i32;
    }
    const F_SETPIPE_SZ: i32 = 1031;
    // SAFETY: a descriptor of ours, open while `pipe` is borrowed
    unsafe { fcntl(pipe.as_raw_fd(), F_SETPIPE_SZ, 8192i32) };
}

#[cfg(not(target_os = "linux"))]
fn small(_: &ChildStdin) {}

/// The live sound: the batches mixed and played, on a thread of its own,
/// until the game ends.
pub fn play(from: Receiver<Batch>) {
    std::thread::spawn(move || {
        let mut mixer = Mixer::default();
        let mut player = Player::spawn().map_err(|e| eprintln!("no sound ({e})")).ok();
        while let Ok(b) = from.recv() {
            let mut pcm = mixer.render(&b);
            // the player behind (just started, or its clock the slower):
            // what waited is passed over, not heard late from then on
            let waiting: Vec<Batch> = from.try_iter().collect();
            let behind = waiting.iter().map(|b| b.ticks as f64 / b.rate.max(1.0)).sum::<f64>() > 0.06;
            for b in &waiting {
                let more = mixer.render(b);
                if behind {
                    pcm = more;
                } else {
                    pcm.extend(more);
                }
            }
            let Some(p) = player.as_mut() else { continue };
            if !p.play(&pcm) {
                // it ended (the sound server started again, say): once more
                player = Player::spawn().map_err(|e| eprintln!("the sound stopped ({e})")).ok();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn voice(handle: u32, follows: u32, stream: bool, data: Option<Vec<u8>>) -> BatchVoice {
        BatchVoice { handle, rate: 11_025, volume: 0x7FFF, pan: 0x8000, looping: false, stream, follows, data }
    }

    /// The left side of `batches`' sound, a 140th of a second a tick.
    fn left(batches: Vec<(u32, Vec<BatchVoice>)>) -> Vec<i16> {
        let mut m = Mixer::default();
        let pcm = batches.into_iter().flat_map(|(ticks, voices)| m.render(&Batch { opl: Vec::new(), voices, ticks, rate: 140.0 }));
        pcm.step_by(2).collect()
    }

    #[test]
    fn a_movies_blocks_join_without_a_gap() {
        // blocks of a tenth of a second (14 ticks) all at one level, each
        // come two ticks after the last one's end
        let block = || Some(vec![0xC0; 1102]);
        let mut b = vec![(16, vec![voice(1, 0, true, block())])];
        for h in 2..6 {
            b.push((14, vec![voice(h, h - 1, true, block())]));
        }
        let out = left(b);
        let from = out.iter().position(|&s| s != 0).expect("some sound");
        let to = out.iter().rposition(|&s| s != 0).unwrap();
        let gaps = out[from..to].iter().filter(|&&s| s == 0).count();
        assert_eq!(gaps, 0, "silence between the blocks");
        assert!((to - from) as f64 / RATE as f64 > 0.4, "the blocks were heard: {} samples", to - from);
    }

    #[test]
    fn a_sounds_last_moment_is_heard() {
        // 1102 samples, 14 ticks; the game drops the voice a tick early
        let n = |ticks: u32| left(vec![(ticks, vec![voice(1, 0, false, Some(vec![0xC0; 1102]))]), (10, vec![])]).iter().filter(|&&s| s != 0).count();
        let whole = n(20);
        assert!(whole > 4000, "{whole}");
        assert_eq!(n(13), whole);
        // stopped long before its end, it stops
        assert!(n(8) < whole * 2 / 3);
    }
}
