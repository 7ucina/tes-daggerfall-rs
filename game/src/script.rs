//! --play SCRIPT --out DIR: the window's game headless, its input from a
//! script, one line a step (the frames of a modal loop and the turns
//! alike take the next input; `#` starts a comment):
//!   key XX [N]     scan code XX (hex) held N frames (3), then let go three
//!                  (XX+YY..: the keys held together)
//!   hold XX N      held N frames, not let go (a key held while others act)
//!   type TEXT      each letter, digit or space pressed and let go
//!   click X Y [N]  the left button at (X, Y) on the 320x200 screen, held N
//!                  frames (3), then let go three; rclick the right
//!   move X Y       the cursor to (X, Y) for a frame
//!   mouse B X Y    one frame with the buttons B (bit 0 left, 1 right) at (X, Y)
//!   look DX DY N   the mouse moved (DX, DY) a frame for N frames
//!   wait N         N frames with nothing held
//!   shot NAME      the frame now shown to DIR/NAME.ppm, with the state
//!   peek A N       N bytes at A (hex) printed when the next input is taken
//!   poke A N V     before the next turn, N bytes (1, 2 or 4) at A set to V
//!                  (hex), as tests/turns.rs's lines
//!   warp DX DZ H [UP]  before the next turn, the player moved DX east, DZ
//!                  north and UP up (hex, - for west, south and down) and
//!                  turned to heading H (hex, 800 a circle; `=` keeps it)
//!   clock M        before the next turn, the clock set to minute M (hex,
//!                  since the start of 3E 400: 5A0 a day, 7E900 a year)
//!   pan U          the player turned U heading units a turn (800h a whole
//!                  circle; negative left) from here on, till `pan 0`
//!   lapse M        the clock M minutes (decimal, 0.5 may be) further a turn
//!                  from here on (0: the game's own pace)
//!   scene          the camera's place, the lights near and the models counted,
//!                  printed (the lights as `warp` and `lift` steps from here)
//!   stand F[.R] N D H [UP]  before the next turn, the player stood D units
//!                  (decimal) before the world's flat N (from 0) of texture
//!                  file F (and record R), facing it at heading H (hex), UP
//!                  higher than it (decimal): 210 the lamps and torches, 199.15
//!                  a dungeon's monster markers
//!   opendoors      the open spell on the player (a locked house lets in)
//! For a film:
//!   rec NAME       every frame from here on into DIR/NAME.mkv (60 a second,
//!                  through ffmpeg; without --gpu the original's, sized to
//!                  match), and with the `audio` feature its sounds into
//!                  DIR/NAME.wav (FILM_MUSIC=1: the music too); `cut` ends it
//!   lift U N       the camera raised to U units over the player (40 a
//!                  metre) over the next N frames; the game stays below
//!   hud off|on     the interface left out of the picture, or back
//! With DV_SEQ set each input taken is printed to stderr in tests/turns.rs's
//! `feed seq` form (a test's recorded frames: tests/engine_fedintro.rs).
//! The game stops at the script's end; a modal loop still waiting then gets
//! Escape for up to 2000 frames, and the run gives up after.
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use daggerfall::engine::{Engine, Input};
use daggerfall::machine::Machine;

use crate::{H, Tap, W, dac_palette, show, write_ppm};

#[derive(Clone)]
enum Step {
    Input(Input),
    Shot(String),
    Poke(u32, u32, u32),
    Peek(u32, u32),
    Warp(i32, i32, Option<u16>, i32),
    OpenDoors,
    Clock(u32),
    Lapse(f64),
    Pan(i32),
    Rec(String),
    Cut,
    Lift(f64, u32),
    Hud(bool),
    Scene,
    Stand { file: u32, record: Option<u32>, n: usize, off: i32, heading: u32, up: i32 },
}

/// The world's flats of texture file `file` (and `record`), in the world's
/// own order: their records.
fn flats(m: &Machine, file: u32, record: Option<u32>) -> Vec<u32> {
    let mut out = Vec::new();
    let mut left = vec![m.r32(m.r32(0x19_5AC4).wrapping_add(0x3F))];
    let mut seen = 0;
    while let Some(o) = left.pop() {
        seen += 1;
        if o == 0 || seen > 200_000 {
            continue;
        }
        // (its children before the next beside it)
        left.push(m.r32(o + 0x37));
        left.push(m.r32(o + 0x3F));
        let pic = m.r16(o + 0x1B) as u32;
        if matches!(m.r8(o), 7 | 0x21 | 0x22) && pic >> 7 == file && record.is_none_or(|r| r == pic & 0x7F) {
            out.push(o);
        }
    }
    out
}

/// The film's sound: the frames' batches as they come, the mixer they go
/// through, what is mixed so far, and the file it goes to.
#[cfg(feature = "audio")]
#[derive(Default)]
struct Sound(Option<std::sync::mpsc::Receiver<crate::audio::Batch>>, crate::audio::Mixer, Vec<i16>, String);

/// The script's steps and the frame each `shot` writes.
pub struct Driver {
    steps: VecDeque<Step>,
    out: std::path::PathBuf,
    pal: [u32; 256],
    tap: Tap,
    frames: u64,
    /// Frames given after the script ran out.
    over: u32,
    /// --gpu N: the shots drawn by the modern renderer at N times 320 x
    /// 200 (or --gpu-size), from the last turn's scene (a shot with a screen up - mode not
    /// 0 - is the original's frame laid over all).
    pub gpu: Option<(crate::gpu::Gpu, u32, u32)>,
    /// The film being made: the ffmpeg taking its frames, and how many.
    film: Option<std::process::Child>,
    #[cfg(feature = "audio")]
    sound: Sound,
    filmed: u32,
    /// The camera's height over the player's eye, where it is going, and
    /// the frames left to get there.
    lift: (f64, f64, u32, u32),
    /// The clock's added pace, and what of it is under a minute yet.
    lapse: (f64, f64),
    pan: i32,
    pub scene: Option<daggerfall::scene::Scene>,
    /// The palette it was drawn in.
    scene_dac: Vec<u8>,
    /// The last world shot's scene and screen (for shots with a screen up).
    last: crate::gpu::LastWorld,
}

fn letter(c: char) -> Option<u8> {
    let qwerty = ["1234567890", "qwertyuiop", "asdfghjkl", "zxcvbnm"];
    let first = [0x02u8, 0x10, 0x1E, 0x2C];
    if c == ' ' {
        return Some(0x39);
    }
    let c = c.to_ascii_lowercase();
    qwerty.iter().zip(first).find_map(|(row, f)| row.find(c).map(|i| f + i as u8))
}

fn parse(text: &str) -> Result<VecDeque<Step>, String> {
    let mut steps = VecDeque::new();
    let mut held: Vec<u8> = Vec::new();
    let inp = |held: &Vec<u8>, keys: &[u8]| Input { keys: held.iter().chain(keys).copied().collect(), ..Input::default() };
    for (n, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let w: Vec<&str> = line.split_whitespace().collect();
        let bad = || format!("line {}: {line}", n + 1);
        let num = |i: usize, d: i32| -> Result<i32, String> { w.get(i).map_or(Ok(d), |s| s.parse().map_err(|_| bad())) };
        let hex = |i: usize| -> Result<u8, String> { w.get(i).and_then(|s| u8::from_str_radix(s, 16).ok()).ok_or_else(bad) };
        match w[0] {
            "key" => {
                // XX+YY: the keys together (control and B)
                let ks = w.get(1).ok_or_else(bad)?.split('+').map(|k| u8::from_str_radix(k, 16).map_err(|_| bad())).collect::<Result<Vec<u8>, _>>()?;
                for _ in 0..num(2, 3)? {
                    steps.push_back(Step::Input(inp(&held, &ks)));
                }
                for _ in 0..3 {
                    steps.push_back(Step::Input(inp(&held, &[])));
                }
            }
            "hold" => {
                let k = hex(1)?;
                held.push(k);
                for _ in 0..num(2, 1)? {
                    steps.push_back(Step::Input(inp(&held, &[])));
                }
                held.retain(|&x| x != k);
            }
            "type" => {
                for c in line[4..].trim().chars() {
                    let k = letter(c).ok_or_else(bad)?;
                    let shift = c.is_ascii_uppercase();
                    // as fingers do: shift first and let go last
                    if shift {
                        steps.push_back(Step::Input(inp(&held, &[0x2A])));
                        steps.push_back(Step::Input(inp(&held, &[0x2A, k])));
                        steps.push_back(Step::Input(inp(&held, &[0x2A])));
                    } else {
                        steps.push_back(Step::Input(inp(&held, &[k])));
                    }
                    steps.push_back(Step::Input(inp(&held, &[])));
                }
            }
            "click" | "rclick" => {
                let at = Some((num(1, 0)?, num(2, 0)?));
                let left = w[0] == "click";
                // a finger's click: down three frames, up three
                for _ in 0..num(3, 3)? {
                    steps.push_back(Step::Input(Input { left, right: !left, at, ..inp(&held, &[]) }));
                }
                for _ in 0..3 {
                    steps.push_back(Step::Input(Input { at, ..inp(&held, &[]) }));
                }
            }
            "mouse" => {
                let b = num(1, 0)?;
                let at = Some((num(2, 0)?, num(3, 0)?));
                steps.push_back(Step::Input(Input { left: b & 1 != 0, right: b & 2 != 0, at, ..inp(&held, &[]) }));
            }
            "move" => steps.push_back(Step::Input(Input { at: Some((num(1, 0)?, num(2, 0)?)), ..inp(&held, &[]) })),
            "look" => {
                for _ in 0..num(3, 1)? {
                    steps.push_back(Step::Input(Input { dx: num(1, 0)?, dy: num(2, 0)?, ..inp(&held, &[]) }));
                }
            }
            "wait" => {
                for _ in 0..num(1, 1)? {
                    steps.push_back(Step::Input(inp(&held, &[])));
                }
            }
            "shot" => steps.push_back(Step::Shot(w.get(1).ok_or_else(bad)?.to_string())),
            "peek" => {
                let h = |i: usize| w.get(i).and_then(|s| u32::from_str_radix(s, 16).ok()).ok_or_else(bad);
                steps.push_back(Step::Peek(h(1)?, h(2)?));
            }
            "poke" => {
                let h = |i: usize| w.get(i).and_then(|s| u32::from_str_radix(s, 16).ok()).ok_or_else(bad);
                steps.push_back(Step::Poke(h(1)?, h(2)?, h(3)?));
            }
            "warp" => {
                let h = |i: usize| -> Result<i32, String> {
                    let s = w.get(i).ok_or_else(bad)?;
                    let v = i32::from_str_radix(s.trim_start_matches('-'), 16).map_err(|_| bad())?;
                    Ok(if s.starts_with('-') { -v } else { v })
                };
                let to = if w.get(3).copied().unwrap_or("=") == "=" { None } else { Some(h(3)? as u16 & 0x7FF) };
                let up = if w.len() > 4 { h(4)? } else { 0 };
                steps.push_back(Step::Warp(h(1)?, h(2)?, to, up));
            }
            "stand" => {
                let (f, r) = w.get(1).ok_or_else(bad)?.split_once('.').map_or((w[1], None), |(f, r)| (f, Some(r)));
                steps.push_back(Step::Stand {
                    file: f.parse().map_err(|_| bad())?,
                    record: r.map(|r| r.parse().map_err(|_| bad())).transpose()?,
                    n: num(2, 0)? as usize,
                    off: num(3, 0)?,
                    heading: w.get(4).map_or(Ok(0), |s| u32::from_str_radix(s, 16).map_err(|_| bad()))? & 0x7FF,
                    up: num(5, 0)?,
                });
            }
            "opendoors" => steps.push_back(Step::OpenDoors),
            "clock" => steps.push_back(Step::Clock(w.get(1).and_then(|s| u32::from_str_radix(s, 16).ok()).ok_or_else(bad)?)),
            "pan" => steps.push_back(Step::Pan(num(1, 0)?)),
            "lapse" => steps.push_back(Step::Lapse(w.get(1).and_then(|s| s.parse().ok()).ok_or_else(bad)?)),
            "rec" => steps.push_back(Step::Rec(w.get(1).ok_or_else(bad)?.to_string())),
            "scene" => steps.push_back(Step::Scene),
            "cut" => steps.push_back(Step::Cut),
            "lift" => steps.push_back(Step::Lift(num(1, 0)? as f64, num(2, 1)?.max(1) as u32)),
            "hud" => steps.push_back(Step::Hud(w.get(1) != Some(&"off"))),
            _ => return Err(bad()),
        }
    }
    Ok(steps)
}

impl Driver {
    pub fn new(script: &str, out: &std::path::Path, pal: [u32; 256], tap: Tap) -> Result<Driver, String> {
        let text = std::fs::read_to_string(script).map_err(|e| format!("{script}: {e}"))?;
        std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
        Ok(Driver { steps: parse(&text)?, out: out.to_path_buf(), pal, tap, frames: 0, over: 0, gpu: None, film: None, #[cfg(feature = "audio")] sound: Default::default(), filmed: 0, lift: (0.0, 0.0, 0, 0), lapse: (0.0, 0.0), pan: 0, scene: None, scene_dac: Vec::new(), last: None })
    }

    pub fn done(&self) -> bool {
        self.steps.is_empty()
    }

    /// The input for the next frame, after writing the shots and peeks
    /// due with the frame `m` shows now; None once the script is out
    /// (`fed` then gives Escape). Pokes met inside a modal loop are
    /// dropped: they are a turn's.
    pub fn next(&mut self, m: &Machine, state: Option<String>) -> Option<Input> {
        self.frames += 1;
        loop {
            self.observe(m, state.as_deref());
            match self.steps.pop_front() {
                Some(Step::Input(i)) => {
                    self.film_frame(m);
                    // DV_SEQ: each input in tests/turns.rs's `feed seq` form
                    if std::env::var_os("DV_SEQ").is_some() {
                        let k: Vec<String> = i.keys.iter().map(|k| format!("{k:x}")).collect();
                        let k = if k.is_empty() { "-".to_string() } else { k.join(",") };
                        let b = i.left as u8 | (i.right as u8) << 1;
                        match i.at {
                            Some((x, y)) => eprintln!("SEQ {k}/{b}@{x},{y}"),
                            None => eprintln!("SEQ {k}"),
                        }
                    }
                    return Some(i);
                }
                Some(Step::Poke(a, ..)) => eprintln!("poke {a:x} inside a modal loop: dropped"),
                Some(Step::Warp(..) | Step::OpenDoors | Step::Clock(_) | Step::Stand { .. }) => eprintln!("a warp inside a modal loop: dropped"),
                _ => return None,
            }
        }
    }

    /// The shots and peeks due now, with the frame `m` shows.
    fn observe(&mut self, m: &Machine, state: Option<&str>) {
        loop {
            if let Some(&Step::Peek(a, n)) = self.steps.front() {
                let bytes: Vec<String> = (0..n).map(|i| format!("{:02x}", m.r8(a + i))).collect();
                println!("peek {a:x}: {}", bytes.join(" "));
                self.steps.pop_front();
                continue;
            }
            match self.steps.front() {
                Some(Step::Rec(name)) => {
                    let name = name.clone();
                    self.start_film(&name);
                    self.steps.pop_front();
                    continue;
                }
                Some(Step::Scene) => {
                    if let Some(sc) = &self.scene {
                        let (c, v) = (sc.camera.pos, sc.camera.view[2]);
                        println!("camera {:.0} {:.0} {:.0} facing {:.2} {:.2}, area {}, {} models, {} flats", c[0], c[1], c[2], v[0], v[2], sc.area, sc.models.len(), sc.billboards.len());
                        for (p, k, reach) in &sc.lights {
                            let d = [p[0] as f64 - c[0], c[1] - p[1] as f64, p[2] as f64 - c[2]];
                            let x = d.map(|v| format!("{}{:x}", if v < 0.0 { "-" } else { "" }, v.abs() as i64));
                            println!("  light: warp {} {} = {}, strength {k:.0} reach {reach:.0}", x[0], x[2], x[1]);
                        }
                    }
                    self.steps.pop_front();
                    continue;
                }
                Some(Step::Cut) => {
                    self.end_film();
                    self.steps.pop_front();
                    continue;
                }
                Some(&Step::Lift(to, n)) => {
                    self.lift = (self.lift.0, to, n, n);
                    self.steps.pop_front();
                    continue;
                }
                Some(&Step::Pan(u)) => {
                    self.pan = u;
                    self.steps.pop_front();
                    continue;
                }
                Some(&Step::Lapse(k)) => {
                    self.lapse = (k, 0.0);
                    self.steps.pop_front();
                    continue;
                }
                Some(&Step::Hud(on)) => {
                    if let Some((g, ..)) = self.gpu.as_mut() {
                        g.bare = !on;
                    }
                    self.steps.pop_front();
                    continue;
                }
                _ => {}
            }
            let Some(Step::Shot(name)) = self.steps.front().cloned() else { break };
            let mut frame = Box::new([0u8; W * H]);
            show(m, &mut frame);
            let pal = dac_palette(&self.tap.lock().unwrap()).unwrap_or(self.pal);
            let path = self.out.join(format!("{name}.ppm"));
            if let Some((rgba, w, h)) = self.gpu.is_some().then(|| self.render(m)).flatten() {
                let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
                for p in rgba.chunks(4) {
                    out.extend_from_slice(&p[..3]);
                }
                if let Err(e) = std::fs::write(&path, out) {
                    eprintln!("{}: {e}", path.display());
                }
            } else if let Err(e) = write_ppm(path.to_str().unwrap_or_default(), &frame, &pal) {
                eprintln!("{}: {e}", path.display());
            }
            println!(
                "shot {name}: frame {} mode {:02X} {}",
                self.frames,
                m.r8(crate::MODE),
                state.unwrap_or("(inside a turn)")
            );
            self.steps.pop_front();
        }
    }

    /// The frame `m` shows, drawn by the modern renderer.
    fn render(&mut self, m: &Machine) -> Option<(Vec<u8>, u32, u32)> {
        let mut frame = Box::new([0u8; W * H]);
        show(m, &mut frame);
        let dac = self.tap.lock().unwrap().clone();
        let Some((g, w, h)) = self.gpu.as_mut() else {
            let pal = dac_palette(&dac).unwrap_or(self.pal);
            let rgba = frame.iter().flat_map(|&i| { let c = pal[i as usize]; [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255] }).collect();
            return Some((rgba, W as u32, H as u32));
        };
        // the world view up (mode 0): its scene; a screen over it: the
        // original's frame
        let world = m.r8(crate::MODE) == 0;
        // (a movie within the turn is no world, though the mode is still 0)
        let now = self.scene.as_ref().filter(|_| world && crate::gpu::same_palette(&dac, &self.scene_dac));
        let mut sc = match crate::gpu::over_last(&mut self.last, now, &frame[..], &dac) {
            Some(sc) => daggerfall::scene::Scene { dac, ..sc },
            None => daggerfall::scene::Scene { dac, ..Default::default() },
        };
        sc.camera.pos[1] -= self.lift.0;
        Some((g.shot(&sc, &frame[..], *w, *h), *w, *h))
    }

    /// The frame now shown into the film, if one is being made, and the
    /// camera's rise a frame on.
    fn film_frame(&mut self, m: &Machine) {
        let (at, to, left, all) = self.lift;
        if left > 0 {
            // eased at both ends
            let ease = |k: u32| {
                let x = 1.0 - k as f64 / all as f64;
                x * x * (3.0 - 2.0 * x)
            };
            let (a, b) = (ease(left), ease(left - 1));
            self.lift = (at + (to - at) * (b - a) / (1.0 - a).max(1e-9), to, left - 1, all);
        }
        if self.film.is_none() {
            return;
        }
        if let Some((g, ..)) = self.gpu.as_mut() {
            g.time = Some(self.filmed as f32 / 60.0);
        }
        self.filmed += 1;
        if let Some((rgba, ..)) = self.render(m) {
            use std::io::Write;
            if let Some(Err(e)) = self.film.as_mut().and_then(|f| f.stdin.as_mut()).map(|i| i.write_all(&rgba)) {
                eprintln!("the film: {e}");
            }
        }
    }

    /// The Engine's listener for the film's sound: a 60th of a second a
    /// frame, the film's rate, the frames of a screen as well as the turns'.
    pub fn ear(&mut self) -> Option<Box<dyn daggerfall::engineaudio::Listener>> {
        #[cfg(feature = "audio")]
        {
            let (taker, batches) = crate::audio::Taker::fixed(1.0 / 60.0);
            self.sound.0 = Some(batches);
            Some(Box::new(taker))
        }
        #[cfg(not(feature = "audio"))]
        None
    }

    /// The sound made since, mixed (its music only with FILM_MUSIC), and
    /// kept while there is a film.
    #[cfg(feature = "audio")]
    fn hear(&mut self) {
        let Sound(from, mixer, pcm, _) = &mut self.sound;
        for mut b in from.iter().flat_map(|f| f.try_iter()) {
            if std::env::var_os("FILM_MUSIC").is_none() {
                b.opl.clear();
            }
            pcm.extend(mixer.render(&b));
        }
        if self.film.is_none() {
            pcm.clear();
        }
    }

    /// A film of every frame from here on, DIR/NAME.mkv.
    fn start_film(&mut self, name: &str) {
        self.end_film();
        let (w, h) = self.gpu.as_ref().map_or((W as u32, H as u32), |g| (g.1, g.2));
        // (the original's frame where the modern one has it)
        let fit: &[&str] = if self.gpu.is_some() { &[] } else { &["-vf", "scale=1728:1080:flags=neighbor,pad=1920:1080:96:0"] };
        #[cfg(feature = "audio")]
        {
            self.sound.2.clear();
            self.sound.3 = self.out.join(format!("{name}.wav")).to_string_lossy().into_owned();
        }
        let q = std::env::var("FILM_CRF").unwrap_or_else(|_| "14".into());
        self.film = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-r", "60", "-s", &format!("{w}x{h}"), "-i", "-"])
            .args(fit)
            .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", &q, "-pix_fmt", "yuv420p"])
            .arg(self.out.join(format!("{name}.mkv")))
            .stdin(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| eprintln!("ffmpeg: {e}"))
            .ok();
    }

    /// The film ended: ffmpeg's input closed, and it waited for.
    pub fn end_film(&mut self) {
        #[cfg(feature = "audio")]
        self.hear();
        if let Some(mut f) = self.film.take() {
            drop(f.stdin.take());
            let _ = f.wait();
            #[cfg(feature = "audio")]
            if let Err(e) = crate::audio::write_wav(&self.sound.3, &self.sound.2) {
                eprintln!("{}: {e}", self.sound.3);
            }
        }
    }

    /// The pokes due before the next turn (the shots and peeks before
    /// them taken on `m`'s frame).
    fn pokes(&mut self, m: &Machine) -> Vec<(u32, u32, u32)> {
        let mut out = Vec::new();
        if self.pan != 0 {
            for o in [0x19_5AA4u32, 0x19_5AA0, 0x19_5A98].map(|p| m.r32(p)) {
                out.push((o + 3, 2, (m.r16(o + 3) as i32 + self.pan) as u32 & 0x7FF));
            }
        }
        self.lapse.1 += self.lapse.0;
        let whole = self.lapse.1.floor();
        if whole > 0.0 {
            self.lapse.1 -= whole;
            out.push((0x19_5BF4, 4, m.r32(0x19_5BF4).wrapping_add(whole as u32)));
        }
        loop {
            self.observe(m, None);
            // the camera's, the player's object and the vehicle's records:
            // +3 the heading, +7 x, +0Fh z
            let at = [0x19_5AA4u32, 0x19_5AA0, 0x19_5A98].map(|p| m.r32(p));
            match self.steps.front() {
                Some(&Step::Poke(a, n, v)) => out.push((a, n, v)),
                Some(&Step::Warp(dx, dz, to, up)) => {
                    for &o in &at[..2] {
                        out.push((o + 0xB, 4, m.r32(o + 0xB).wrapping_sub(up as u32)));
                        out.push((o + 7, 4, m.r32(o + 7).wrapping_add(dx as u32)));
                        out.push((o + 0xF, 4, m.r32(o + 0xF).wrapping_add(dz as u32)));
                    }
                    for o in at {
                        out.extend(to.map(|h| (o + 3, 2, h as u32)));
                    }
                }
                Some(&Step::Stand { file, record, n, off, heading, up }) => {
                    let all = flats(m, file, record);
                    match all.get(n) {
                        Some(&f) => {
                            let a = heading as f64 / 2048.0 * std::f64::consts::TAU;
                            let (x, y, z) = (m.r32(f + 7) as i32, m.r32(f + 0xB) as i32, m.r32(f + 0xF) as i32);
                            let to = [x - (a.sin() * off as f64) as i32, y - 0x28 - up, z - (a.cos() * off as f64) as i32];
                            for &o in &at[..2] {
                                for (k, v) in to.iter().enumerate() {
                                    out.push((o + 7 + 4 * k as u32, 4, *v as u32));
                                }
                            }
                            for o in at {
                                out.push((o + 3, 2, heading));
                            }
                            println!("stood before flat {n} of {} ({x} {y} {z})", all.len());
                        }
                        None => {
                            // (what there is instead: each file's flats)
                            let have: Vec<String> = (0..512).map(|f| (f, flats(m, f, None).len())).filter(|x| x.1 > 0).map(|(f, n)| format!("{f}: {n}")).collect();
                            eprintln!("stand: {} flats of file {file} ({})", all.len(), have.join(", "));
                        }
                    }
                }
                Some(&Step::Clock(t)) => out.push((0x19_5BF4, 4, t)),
                Some(Step::OpenDoors) => {
                    let p = m.r32(0x19_5BE0);
                    out.push((p + 0x89, 1, m.r8(p + 0x89) as u32 | 0x40));
                }
                _ => break,
            }
            self.steps.pop_front();
        }
        out
    }
}

/// The engine's feed on `driver`: a modal loop's frames take the script's
/// next input; past the script's end, Escape and then let go, until 2000
/// frames have gone (then the machine is left waiting: the run ends).
pub fn fed(driver: &Rc<RefCell<Driver>>) -> daggerfall::engine::Feed {
    let d = driver.clone();
    Box::new(move |m| {
        let mut d = d.borrow_mut();
        if let Some(i) = d.next(m, None) {
            return i;
        }
        d.over += 1;
        if d.over > 2000 {
            eprintln!("the script ran out inside a modal loop");
            std::process::exit(2);
        }
        Input { keys: if d.over % 2 == 1 { vec![0x01] } else { vec![] }, ..Input::default() }
    })
}

/// The turns, each on the script's next input, until it runs out or the
/// game stops; the messages printed as they come.
pub fn play(engine: &mut Engine, driver: &Rc<RefCell<Driver>>, saves: &mut dyn FnMut(&Engine)) {
    loop {
        let pokes = driver.borrow_mut().pokes(&engine.m);
        for (a, n, v) in pokes {
            match n {
                1 => engine.m.w8(a, v as u8),
                2 => engine.m.w16(a, v as u16),
                _ => engine.m.w32(a, v),
            }
        }
        let state = format!("{:?}", engine.state());
        let Some(inp) = driver.borrow_mut().next(&engine.m, Some(state)) else { break };
        let ok = engine.turn(&inp).is_some();
        #[cfg(feature = "audio")]
        {
            engine.sound_frame();
            driver.borrow_mut().hear();
        }
        if driver.borrow().gpu.is_some() {
            let mut d = driver.borrow_mut();
            d.scene = engine.h.scene.take();
            d.scene_dac = engine.h.dac.clone();
        }
        for msg in engine.h.messages.drain(..).filter(|s| !s.is_empty()) {
            println!("msg: {msg}");
        }
        saves(engine);
        if !ok {
            eprintln!("the game stopped: exit {:?}, {:?}", engine.m.exit_code, engine.h.errors);
            break;
        }
    }
    driver.borrow_mut().end_film();
    if !driver.borrow().done() {
        eprintln!("the script didn't finish");
    }
}
