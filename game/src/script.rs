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

enum Step {
    Input(Input),
    Shot(String),
    Poke(u32, u32, u32),
    Peek(u32, u32),
}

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
    /// 200, from the last turn's scene (a shot with a screen up - mode not
    /// 0 - is the original's frame laid over all).
    pub gpu: Option<(crate::gpu::Gpu, u32)>,
    pub scene: Option<daggerfall::scene::Scene>,
    /// The last world shot's scene and screen (for shots with a screen up).
    last: Option<(daggerfall::scene::Scene, Vec<u8>)>,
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
            _ => return Err(bad()),
        }
    }
    Ok(steps)
}

impl Driver {
    pub fn new(script: &str, out: &std::path::Path, pal: [u32; 256], tap: Tap) -> Result<Driver, String> {
        let text = std::fs::read_to_string(script).map_err(|e| format!("{script}: {e}"))?;
        std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
        Ok(Driver { steps: parse(&text)?, out: out.to_path_buf(), pal, tap, frames: 0, over: 0, gpu: None, scene: None, last: None })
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
            let Some(Step::Shot(name)) = self.steps.front() else { break };
            let mut frame = Box::new([0u8; W * H]);
            show(m, &mut frame);
            let pal = dac_palette(&self.tap.lock().unwrap()).unwrap_or(self.pal);
            let path = self.out.join(format!("{name}.ppm"));
            let dac = self.tap.lock().unwrap().clone();
            if let Some((g, k)) = self.gpu.as_mut() {
                // the world view up (mode 0): its scene; a screen over it: the
                // original's frame
                let world = m.r8(crate::MODE) == 0;
                let now = self.scene.as_ref().filter(|_| world);
                let sc = match crate::gpu::over_last(&mut self.last, now, &frame[..]) {
                    Some(sc) => daggerfall::scene::Scene { dac, ..sc },
                    None => daggerfall::scene::Scene { dac, ..Default::default() },
                };
                let (w, h) = (320 * *k, 200 * *k);
                let rgba = g.shot(&sc, &frame[..], w, h);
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

    /// The pokes due before the next turn (the shots and peeks before
    /// them taken on `m`'s frame).
    fn pokes(&mut self, m: &Machine) -> Vec<(u32, u32, u32)> {
        let mut out = Vec::new();
        loop {
            self.observe(m, None);
            let Some(&Step::Poke(a, n, v)) = self.steps.front() else { break };
            out.push((a, n, v));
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
        if driver.borrow().gpu.is_some() {
            driver.borrow_mut().scene = engine.h.scene.take();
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
    if !driver.borrow().done() {
        eprintln!("the script didn't finish");
    }
}
