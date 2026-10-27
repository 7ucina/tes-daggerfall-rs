//! dagger-view: a window over the Engine. Until the renderer lands it
//! shows a placeholder: a top-down plot of the world's objects around the
//! player (the player white at the centre), coloured by object kind through
//! the game's own palette (ARENA2\PAL.PAL), on a 320x200 framebuffer scaled
//! to the window. The game turns about 18 times a second (a BIOS tick a
//! turn); arrows/keys are passed as scan codes to the input.
//! While a screen the port draws is up (the game's mode [196274] set: the
//! character sheet on F5, the logbook on L, the spellbook, the options on
//! Escape, by the game's own bindings; a message box) the game's own
//! screen is shown instead. The game runs on its own thread, a turn a
//! tick; the frames a message box shows inside a turn take the window's
//! input the same way (the engine's feed), and the cursor is passed on.
//!   dagger-view [--intro] [--class N] [--name NAME] [--turns N] [--press SCAN,...] [--shot OUT.ppm]
//!               [--wav OUT.wav] [--mute]
//! (DAGGER_EXE: FALL.EXE.) --class makes the character through
//! creation (standard class N); --shot runs N turns headless (the n-th
//! --press key held on turn n) and writes the frame instead of opening a
//! window. Built with the "audio" feature the game has sound (the Engine's
//! OPL writes through an OPL3 emulator, its voices mixed: audio.rs),
//! played through aplay or pw-play, or with --shot written to --wav;
//! --mute turns it off.
use std::num::NonZeroU32;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use daggerfall::engine::{Creation, Engine, Input, IntroScript, Options};
use daggerfall::exe::Image;
use daggerfall::machine::Machine;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

#[cfg(feature = "audio")]
mod audio;

const W: usize = 320;
const H: usize = 200;
const SCALE: u32 = 3;
const TICK: Duration = Duration::from_millis(55);
/// World units a framebuffer pixel covers.
const UNITS: i32 = 32;

/// The game's palette (PAL.PAL: an 8-byte header, then 256 RGB triples).
fn palette(exe: &std::path::Path) -> [u32; 256] {
    let mut pal = [0u32; 256];
    let file = exe.parent().map(|d| d.join("ARENA2").join("PAL.PAL"));
    let bytes = file.and_then(|f| std::fs::read(f).ok()).filter(|b| b.len() >= 8 + 768);
    if let Some(b) = bytes {
        for (i, c) in b[8..8 + 768].chunks(3).enumerate() {
            pal[i] = (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32;
        }
    } else {
        for (i, p) in pal.iter_mut().enumerate() {
            *p = (i as u32) * 0x01_0101;
        }
    }
    pal
}

/// The palette the game last sent the VGA DAC (`Defaults::dac`: 6-bit
/// values, scaled to 8 here), where it has sent one: the travel map's own
/// colours, say.
fn dac_palette(dac: &[u8]) -> Option<[u32; 256]> {
    if dac.len() != 768 {
        return None;
    }
    let mut pal = [0u32; 256];
    for (i, c) in dac.chunks(3).enumerate() {
        let v = |b: u8| (b as u32 * 255 / 63).min(255);
        pal[i] = v(c[0]) << 16 | v(c[1]) << 8 | v(c[2]);
    }
    Some(pal)
}

/// The game's mode byte: 0 in the world, else a screen is up (3 the
/// character sheet, 0Eh the logbook ...); and XnGine's screen pointer.
const MODE: u32 = 0x19_6274;
const SCREEN: u32 = 0x14_3550;

/// The frame shown: while a screen is up (one the port draws for real,
/// such as the character sheet), the game's own 320x200 screen; else the
/// placeholder plot.
fn show(m: &Machine, out: &mut [u8; W * H]) {
    let at = m.r32(SCREEN) as usize;
    if (m.r8(MODE) != 0 || daggerfall::vid::playing(m)) && at != 0 && at + W * H <= m.mem.len() {
        out.copy_from_slice(&m.mem[at..at + W * H]);
    } else {
        plot(m, out);
    }
}

/// The placeholder frame: palette indices, the world's objects plotted
/// top-down around the player.
fn plot(m: &Machine, out: &mut [u8; W * H]) {
    out.fill(0);
    let pe = m.r32(0x19_5AA4);
    let (px, pz) = (m.r32(pe + 7) as i32, m.r32(pe + 0xF) as i32);
    let mut stack = vec![m.r32(0x19_5AC4)];
    let mut seen = 0;
    while let Some(o) = stack.pop() {
        if o == 0 || o as usize + 0x47 > m.mem.len() || seen > 200_000 {
            continue;
        }
        seen += 1;
        let (x, z) = (m.r32(o + 7) as i32, m.r32(o + 0xF) as i32);
        let sx = W as i32 / 2 + (x - px) / UNITS;
        let sy = H as i32 / 2 - (z - pz) / UNITS;
        if (0..W as i32).contains(&sx) && (0..H as i32).contains(&sy) {
            // a colour per kind from the palette's middle rows
            out[sy as usize * W + sx as usize] = 0x60u8.wrapping_add(m.r8(o).wrapping_mul(7));
        }
        stack.push(m.r32(o + 0x37));
        stack.push(m.r32(o + 0x3F));
    }
    out[H / 2 * W + W / 2] = 0xFF;
}

/// Window keys to the game's scan codes (set 1).
fn scan(k: KeyCode) -> Option<u8> {
    Some(match k {
        KeyCode::ArrowUp => 0x48,
        KeyCode::ArrowDown => 0x50,
        KeyCode::ArrowLeft => 0x4B,
        KeyCode::ArrowRight => 0x4D,
        KeyCode::Space => 0x39,
        KeyCode::Enter => 0x1C,
        KeyCode::Escape => 0x01,
        KeyCode::Tab => 0x0F,
        KeyCode::ShiftLeft => 0x2A,
        KeyCode::ControlLeft => 0x1D,
        KeyCode::AltLeft => 0x38,
        KeyCode::KeyA => 0x1E,
        KeyCode::KeyC => 0x2E,
        KeyCode::KeyG => 0x22,
        KeyCode::KeyI => 0x17,
        KeyCode::KeyL => 0x26,
        KeyCode::KeyM => 0x32,
        KeyCode::KeyR => 0x13,
        KeyCode::KeyT => 0x14,
        KeyCode::KeyW => 0x11,
        KeyCode::F1 => 0x3B,
        KeyCode::F2 => 0x3C,
        KeyCode::F3 => 0x3D,
        KeyCode::F4 => 0x3E,
        KeyCode::F5 => 0x3F,
        KeyCode::F6 => 0x40,
        KeyCode::F7 => 0x41,
        KeyCode::F8 => 0x42,
        KeyCode::F9 => 0x43,
        KeyCode::F10 => 0x44,
        _ => return None,
    })
}


/// What the game's thread and the window share: the input held now, the
/// last frame shown, and whether the game has stopped.
struct Shared {
    input: Input,
    frame: Box<[u8; W * H]>,
    /// The game's DAC palette, once it has sent one (else PAL.PAL's).
    pal: Option<[u32; 256]>,
    stopped: bool,
}

type Link = Arc<Mutex<Shared>>;

/// The frame `m` shows, into the shared frame.
fn publish(link: &Link, m: &Machine) {
    let mut s = link.lock().unwrap();
    show(m, &mut s.frame);
}

/// Wait for the next tick; the input held then (its motion taken).
fn next_input(link: &Link, next: &mut Instant) -> Input {
    let now = Instant::now();
    if *next > now {
        std::thread::sleep(*next - now);
    }
    *next = (*next + TICK).max(Instant::now());
    let mut s = link.lock().unwrap();
    let inp = s.input.clone();
    s.input.dx = 0;
    s.input.dy = 0;
    inp
}

/// The engine's feed: each frame a modal loop (or creation's screens)
/// shows is published, and the window's input taken a tick later.
fn feed(link: &Link) -> daggerfall::engine::Feed {
    let feed_link = link.clone();
    let mut feed_next = Instant::now();
    Box::new(move |m| {
        publish(&feed_link, m);
        next_input(&feed_link, &mut feed_next)
    })
}

/// The game's thread: a turn a tick with the input held, the frame
/// published after each; the frames a modal loop shows inside a turn (a
/// message box) go through the engine's feed the same way.
fn run_game(mut engine: Engine, link: Link, intro: bool) {
    engine.h.feed = Some(feed(&link));
    // --intro: the intro movie (ANIM0001.VID from the CD's ARENA2) first;
    // a click or a key skips it
    if intro && engine.intro().is_none() {
        eprintln!("the intro stopped: {:?}", engine.h.errors);
    }
    #[cfg(feature = "audio")]
    let mut sound = engine.h.audio.is_some().then(|| {
        let (tx, rx) = std::sync::mpsc::channel::<audio::Batch>();
        std::thread::spawn(move || {
            let Some(mut player) = audio::Player::spawn() else {
                eprintln!("no aplay or pw-play: no sound");
                return;
            };
            let mut mixer = audio::Mixer::default();
            for b in rx {
                if !player.play(&mixer.render(&b)) {
                    return;
                }
            }
        });
        (audio::Taker::default(), tx)
    });
    let mut next = Instant::now();
    loop {
        let inp = next_input(&link, &mut next);
        let ok = engine.turn(&inp).is_some();
        #[cfg(feature = "audio")]
        if let Some((taker, tx)) = sound.as_mut() {
            if let Some(b) = taker.take(&mut engine, TICK.as_secs_f64()) {
                let _ = tx.send(b);
            }
        }
        for msg in engine.h.messages.drain(..).filter(|s| !s.is_empty()) {
            println!("{msg}");
        }
        publish(&link, &engine.m);
        link.lock().unwrap().pal = dac_palette(&engine.h.dac);
        if !ok {
            eprintln!("the game stopped: exit {:?}, {:?}", engine.m.exit_code, engine.h.errors);
            link.lock().unwrap().stopped = true;
            return;
        }
    }
}

struct App {
    link: Link,
    pal: [u32; 256],
    window: Option<Rc<Window>>,
    surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    next: Instant,
}

impl App {
    fn draw(&mut self) {
        let (Some(window), Some(surface)) = (&self.window, &mut self.surface) else { return };
        let size = window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else { return };
        if surface.resize(w, h).is_err() {
            return;
        }
        let Ok(mut buf) = surface.buffer_mut() else { return };
        let (w, h) = (size.width as usize, size.height as usize);
        let s = self.link.lock().unwrap();
        let pal = s.pal.unwrap_or(self.pal);
        for y in 0..h {
            let fy = (y * H / h).min(H - 1);
            for x in 0..w {
                let fx = (x * W / w).min(W - 1);
                buf[y * w + x] = pal[s.frame[fy * W + fx] as usize];
            }
        }
        drop(s);
        let _ = buf.present();
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("Daggerfall (port)")
            .with_inner_size(winit::dpi::LogicalSize::new(W as u32 * SCALE, H as u32 * SCALE));
        let window = Rc::new(el.create_window(attrs).expect("window"));
        let context = softbuffer::Context::new(window.clone()).expect("softbuffer context");
        self.surface = Some(softbuffer::Surface::new(&context, window.clone()).expect("surface"));
        self.window = Some(window);
        self.next = Instant::now();
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, ev: WindowEvent) {
        match ev {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::RedrawRequested => self.draw(),
            WindowEvent::KeyboardInput { event: KeyEvent { physical_key: PhysicalKey::Code(k), state, .. }, .. } => {
                if let Some(c) = scan(k) {
                    let mut s = self.link.lock().unwrap();
                    s.input.keys.retain(|&x| x != c);
                    if state == ElementState::Pressed {
                        s.input.keys.push(c);
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let down = state == ElementState::Pressed;
                let mut s = self.link.lock().unwrap();
                match button {
                    winit::event::MouseButton::Left => s.input.left = down,
                    winit::event::MouseButton::Right => s.input.right = down,
                    _ => {}
                }
            }
            // the cursor on the game's 320x200 screen
            WindowEvent::CursorMoved { position, .. } => {
                let Some(window) = &self.window else { return };
                let size = window.inner_size();
                if size.width == 0 || size.height == 0 {
                    return;
                }
                let x = (position.x * W as f64 / size.width as f64) as i32;
                let y = (position.y * H as f64 / size.height as f64) as i32;
                self.link.lock().unwrap().input.at = Some((x.clamp(0, W as i32 - 1), y.clamp(0, H as i32 - 1)));
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let now = Instant::now();
        if now >= self.next {
            self.next = now + TICK;
            if let Some(w) = &self.window {
                w.request_redraw();
            }
        }
        if self.link.lock().unwrap().stopped {
            el.exit();
        }
        el.set_control_flow(ControlFlow::WaitUntil(self.next));
    }
}

fn create() -> bool {
    std::env::args().any(|a| a == "--create")
}

fn write_ppm(path: &str, frame: &[u8; W * H], pal: &[u32; 256]) -> std::io::Result<()> {
    let mut out = format!("P6\n{W} {H}\n255\n").into_bytes();
    for &i in frame.iter() {
        let c = pal[i as usize];
        out.extend_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, c as u8]);
    }
    std::fs::write(path, out)
}

/// The new game's options: --class N makes the character through
/// creation's ported pieces (standard class N, the questionnaire at
/// random); --quiz ABC... answers the class questionnaire (a, b or c a
/// question; its class replaces --class); --name the character's name;
/// --create makes the character through intro.c's screens on the window's
/// input (the background answered at random, the name from --name).
fn options(opt: &dyn Fn(&str) -> Option<String>) -> Options {
    let quiz: Option<Vec<u8>> = opt("--quiz").map(|s| s.bytes().filter_map(|b| match b.to_ascii_lowercase() {
        b'a' => Some(1),
        b'b' => Some(2),
        b'c' => Some(3),
        _ => None,
    }).collect());
    let class = opt("--class").and_then(|s| s.parse().ok());
    let creation = if create() {
        // the whole of intro.c's new game on the window's input: the menu,
        // the province, the sex, the class, generate.c's screens
        Some(Creation {
            class: 0,
            answers: None,
            quiz: Some(Vec::new()),
            screens: Some(Vec::new()),
            intro: Some(IntroScript::default()),
        })
    } else if class.is_some() || quiz.is_some() {
        Some(Creation { class: class.unwrap_or(0), answers: None, quiz, screens: None, intro: None })
    } else {
        None
    };
    let sound = cfg!(feature = "audio") && opt("--mute").is_none() && !std::env::args().any(|a| a == "--mute");
    Options { creation, name: opt("--name").unwrap_or_default(), sound, ..Options::default() }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let exe = Image::path();
    let opts = options(&opt);
    let pal = palette(&exe);
    if let Some(shot) = opt("--shot") {
        let img = Image::load(&exe).expect("FALL.EXE (set DAGGER_EXE)");
        // --start REGION,LOCATION,t|d (hex region and location): the shot
        // starts there (Engine::scene_at) instead of a new game's dungeon
        let start = opt("--start").map(|s| {
            let p: Vec<&str> = s.split(',').collect();
            let hex = |i: usize| u32::from_str_radix(p.get(i).copied().unwrap_or("0"), 16).unwrap_or(0);
            (hex(0) as u8, hex(1), p.get(2).and_then(|k| k.bytes().next()).unwrap_or(b't'))
        });
        let mut engine = match start {
            Some(at) => Engine::scene_at(&img, Some(at)).unwrap_or_else(|s| panic!("start: {s}")),
            None => Engine::new_game(&img, &opts).unwrap_or_else(|s| panic!("new game: {s}")),
        };
        let turns: u32 = opt("--turns").and_then(|s| s.parse().ok()).unwrap_or(10);
        // --intro: the intro played instead, clicked away at frame --turns;
        // the shot is that frame
        if args.iter().any(|a| a == "--intro") {
            let mut n = 0;
            let held = Rc::new(std::cell::RefCell::new(Box::new([0u8; W * H])));
            let into = held.clone();
            engine.h.feed = Some(Box::new(move |m| {
                n += 1;
                if n == turns {
                    show(m, &mut into.borrow_mut());
                }
                Input { left: n == turns, ..Input::default() }
            }));
            if engine.intro().is_none() {
                eprintln!("the intro stopped: {:?}", engine.h.errors);
            }
            engine.h.feed = None;
            let frame = held.borrow();
            let pal = dac_palette(&engine.h.dac).unwrap_or(pal);
            write_ppm(&shot, &frame, &pal).expect("write the shot");
            return;
        }
        // --press SCAN[,SCAN...] (hex): the n-th key held for turn n
        let press: Vec<u8> =
            opt("--press").map(|s| s.split(',').filter_map(|k| u8::from_str_radix(k, 16).ok()).collect()).unwrap_or_default();
        #[cfg(feature = "audio")]
        let (mut taker, mut mixer, mut pcm) = (audio::Taker::default(), audio::Mixer::default(), Vec::new());
        for t in 0..turns {
            let inp = Input { keys: press.get(t as usize).copied().into_iter().collect(), ..Input::default() };
            if engine.turn(&inp).is_none() {
                eprintln!("the game stopped: exit {:?}, {:?}", engine.m.exit_code, engine.h.errors);
                break;
            }
            #[cfg(feature = "audio")]
            if let Some(b) = taker.take(&mut engine, TICK.as_secs_f64()) {
                pcm.extend(mixer.render(&b));
            }
            for msg in engine.h.messages.drain(..).filter(|s| !s.is_empty()) {
                println!("{msg}");
            }
        }
        let mut frame = Box::new([0; W * H]);
        show(&engine.m, &mut frame);
        let pal = dac_palette(&engine.h.dac).unwrap_or(pal);
        write_ppm(&shot, &frame, &pal).expect("write the shot");
        #[cfg(feature = "audio")]
        if let Some(wav) = opt("--wav") {
            audio::write_wav(&wav, &pcm).expect("write the sound");
            let peak = pcm.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
            println!("sound: {} samples, peak {peak}", pcm.len() / 2);
        }
        println!("{:?}", engine.state());
        return;
    }
    let link: Link = Arc::new(Mutex::new(Shared { input: Input::default(), frame: Box::new([0; W * H]), pal: None, stopped: false }));
    let game = link.clone();
    let intro = args.iter().any(|a| a == "--intro");
    std::thread::spawn(move || {
        let img = Image::load(&exe).expect("FALL.EXE (set DAGGER_EXE)");
        let engine = if create() {
            Engine::new_game_fed(&img, &opts, feed(&game))
        } else {
            Engine::new_game(&img, &opts)
        }
        .unwrap_or_else(|s| panic!("new game: {s}"));
        run_game(engine, game, intro);
    });
    let mut app = App { link, pal, window: None, surface: None, next: Instant::now() };
    let el = EventLoop::new().expect("event loop");
    el.run_app(&mut app).expect("run");
}
