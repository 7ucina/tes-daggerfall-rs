//! dagger-view: a window over the Engine. Until the renderer lands it
//! shows a placeholder: a top-down plot of the world's objects around the
//! player (the player white at the centre), coloured by object kind through
//! the game's own palette (ARENA2\PAL.PAL), on a 320x200 framebuffer scaled
//! to the window. The game turns about 18 times a second (a BIOS tick a
//! turn); arrows/keys are passed as scan codes to the input.
//! While a screen the port draws is up (the game's mode [196274] set: the
//! character sheet on F5 and the logbook on L, by the game's own
//! bindings; Escape closes them) the game's own screen is shown instead.
//!   dagger-view [--turns N] [--press SCAN] [--shot OUT.ppm]
//! (DAGGER_EXE: FALL.EXE.) --shot runs N turns headless and writes the
//! frame instead of opening a window.
use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};

use daggerfall::engine::{Engine, Input, Options};
use daggerfall::exe::Image;
use daggerfall::machine::Machine;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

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

/// The game's mode byte: 0 in the world, else a screen is up (3 the
/// character sheet, 0Eh the logbook ...); and XnGine's screen pointer.
const MODE: u32 = 0x19_6274;
const SCREEN: u32 = 0x14_3550;

/// The frame shown: while a screen is up (one the port draws for real,
/// such as the character sheet), the game's own 320x200 screen; else the
/// placeholder plot.
fn show(m: &Machine, out: &mut [u8; W * H]) {
    let at = m.r32(SCREEN) as usize;
    if m.r8(MODE) != 0 && at != 0 && at + W * H <= m.mem.len() {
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

struct App {
    engine: Engine,
    pal: [u32; 256],
    input: Input,
    frame: Box<[u8; W * H]>,
    window: Option<Rc<Window>>,
    surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    next: Instant,
    stopped: bool,
}

impl App {
    fn step(&mut self) {
        if self.stopped {
            return;
        }
        if self.engine.turn(&self.input).is_none() {
            eprintln!("the game stopped: exit {:?}, {:?}", self.engine.m.exit_code, self.engine.h.errors);
            self.stopped = true;
        }
        for msg in self.engine.h.messages.drain(..).filter(|s| !s.is_empty()) {
            println!("{msg}");
        }
        self.input.dx = 0;
        self.input.dy = 0;
        show(&self.engine.m, &mut self.frame);
    }

    fn draw(&mut self) {
        let (Some(window), Some(surface)) = (&self.window, &mut self.surface) else { return };
        let size = window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else { return };
        if surface.resize(w, h).is_err() {
            return;
        }
        let Ok(mut buf) = surface.buffer_mut() else { return };
        let (w, h) = (size.width as usize, size.height as usize);
        for y in 0..h {
            let fy = (y * H / h).min(H - 1);
            for x in 0..w {
                let fx = (x * W / w).min(W - 1);
                buf[y * w + x] = self.pal[self.frame[fy * W + fx] as usize];
            }
        }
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
                    self.input.keys.retain(|&x| x != c);
                    if state == ElementState::Pressed {
                        self.input.keys.push(c);
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let down = state == ElementState::Pressed;
                match button {
                    winit::event::MouseButton::Left => self.input.left = down,
                    winit::event::MouseButton::Right => self.input.right = down,
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let now = Instant::now();
        if now >= self.next {
            self.step();
            self.next = now + TICK;
            if let Some(w) = &self.window {
                w.request_redraw();
            }
        }
        el.set_control_flow(ControlFlow::WaitUntil(self.next));
    }
}

fn write_ppm(path: &str, frame: &[u8; W * H], pal: &[u32; 256]) -> std::io::Result<()> {
    let mut out = format!("P6\n{W} {H}\n255\n").into_bytes();
    for &i in frame.iter() {
        let c = pal[i as usize];
        out.extend_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, c as u8]);
    }
    std::fs::write(path, out)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let exe = Image::path();
    let img = Image::load(&exe).expect("FALL.EXE (set DAGGER_EXE)");
    let engine = Engine::new_game(&img, &Options::default()).unwrap_or_else(|s| panic!("new game: {s}"));
    let mut app = App {
        engine,
        pal: palette(&exe),
        input: Input::default(),
        frame: Box::new([0; W * H]),
        window: None,
        surface: None,
        next: Instant::now(),
        stopped: false,
    };
    if let Some(shot) = opt("--shot") {
        let turns: u32 = opt("--turns").and_then(|s| s.parse().ok()).unwrap_or(10);
        // --press SCAN (hex): that key held for the first turn
        let press = opt("--press").and_then(|s| u8::from_str_radix(&s, 16).ok());
        for t in 0..turns {
            app.input.keys.clear();
            if t == 0 {
                app.input.keys.extend(press);
            }
            app.step();
        }
        show(&app.engine.m, &mut app.frame);
        write_ppm(&shot, &app.frame, &app.pal).expect("write the shot");
        println!("{:?}", app.engine.state());
        return;
    }
    let el = EventLoop::new().expect("event loop");
    el.run_app(&mut app).expect("run");
}
