//! The Engine with sound on (engineaudio.rs): a new game starts its song
//! through the ported sound.c, sosez.c and SOS, and its OPL writes over
//! 2000 timer interrupts at the 140 Hz the start-up's slots set are the
//! original's for that song (tests/vectors/soundinit.txt,
//! harness/gen_soundinit.py); a sound effect
//! by id reaches the front end as a voice with DAGGER.SND's bytes; the
//! front end's listener hears the frames shown inside a turn as well; and
//! a movie's sound blocks follow each other at the sound's own pace.
use std::cell::RefCell;
use std::rc::Rc;

use daggerfall::engine::{Engine, Input, Options};
use daggerfall::engineaudio::{Audio, Listener};
use daggerfall::exe::Image;
mod common;

fn engine() -> Option<Engine> {
    let img = common::image()?;
    let opts = Options { sound: true, ..Options::default() };
    Some(Engine::new_game(&img, &opts).expect("new game"))
}

fn cstr(e: &Engine, at: u32) -> String {
    let mut s = String::new();
    let mut a = at;
    while e.m.r8(a) != 0 {
        s.push(e.m.r8(a) as char);
        a += 1;
    }
    s
}

#[test]
fn new_game_plays_its_song_as_the_original() {
    let Some(mut e) = engine() else { return };
    assert_eq!(e.m.r8(0x1A_3F5D), 1, "sound on");
    e.turn(&Input::default()).expect("a turn");
    let song = cstr(&e, 0x1A_3F50);
    assert!(!song.is_empty(), "no song chosen");
    // the original's 68A1D'd timer: 140 Hz (gen_soundinit's OPL3 lines)
    let line = common::vectors("soundinit.txt")
        .lines()
        .find(|l| {
            let h: Vec<&str> = l.split(" | ").next().unwrap().split(' ').collect();
            h[1] == "0xa009" && h[2].eq_ignore_ascii_case(&song)
        })
        .unwrap_or_else(|| panic!("{song}: not among soundinit's songs"));
    let p: Vec<&str> = line.split(" | ").collect();
    let a = e.h.audio.as_ref().unwrap();
    let from_tick = a.ticks;
    let before = a.opl.len();
    e.audio_ticks(2000);
    let a = e.h.audio.as_ref().unwrap();
    let mut blocks = Vec::new();
    for b in 0..4u64 {
        let w: Vec<u8> = a.opl[before..]
            .iter()
            .filter(|(t, _, _)| (t - from_tick - 1) / 500 == b)
            .flat_map(|&(_, port, v)| {
                let [x, y] = (0x388 + port as u16).to_le_bytes();
                [x, y, v]
            })
            .collect();
        blocks.push(format!("{:x}:{:08x}", w.len() / 3, common::fnv(&w)));
    }
    assert_eq!(blocks.join(" "), p[3], "{song}: the OPL writes per 500 interrupts");
}

#[test]
fn a_sound_by_id_reaches_the_front_end() {
    let Some(mut e) = engine() else { return };
    let snd = std::fs::read(Image::path().parent().unwrap().join("ARENA2").join("DAGGER.SND")).unwrap();
    // record 0: id 3 (the directory's first), its bytes from offset 4
    let n = u16::from_le_bytes([snd[0], snd[1]]) as usize;
    let dir = snd.len() - n * 8;
    let id = u32::from_le_bytes(snd[dir..dir + 4].try_into().unwrap());
    let len = u32::from_le_bytes(snd[dir + 4..dir + 8].try_into().unwrap()) as usize;
    let ch = e.h.answer(&mut e.m, 0x6_998C, &[id]);
    assert!(ch < 3, "a channel: {ch:x}");
    let v = &e.h.audio.as_ref().unwrap().voices;
    assert_eq!(v.len(), 1, "one voice");
    assert_eq!(v[0].data, snd[4..4 + len], "the sample's bytes");
    assert_eq!(v[0].rate, 0x2B11);
    // played through by the timer's count, it is done and channel freed
    let need = (len as f64 / 0x2B11 as f64 * e.audio_rate()) as u32 + 2;
    e.audio_ticks(need);
    let hd = e.m.r32(0x1A_3AE8 + ch * 0x10C + 0xF0);
    assert_eq!(e.h.answer(&mut e.m, 0xA_2460, &[1, hd]), 1, "done");
    assert!(e.h.audio.as_ref().unwrap().voices.is_empty());
}

fn answer(e: &mut Engine, addr: u32, args: &[u32]) -> u32 {
    let mut h = std::mem::take(&mut e.h);
    let r = h.answer(&mut e.m, addr, args);
    e.h = h;
    r
}

/// Every sound route (engineaudio.rs) answered for real, none falling to
/// the Engine's default: the start-up's driver calls, sound.c's and
/// SOS's routines by address, the front end's digital voice through
/// A2504 (start), A20BF (pan), A1ED5 (volume), A2460 (done) and A2687
/// (stop); and with sound off SOS's sample queries on the absent digital
/// driver's tables (0Ah).
#[test]
fn sound_routes_run() {
    let Some(mut e) = engine() else { return };
    let snd = std::fs::read(Image::path().parent().unwrap().join("ARENA2").join("DAGGER.SND")).unwrap();
    let n = u16::from_le_bytes([snd[0], snd[1]]) as usize;
    let dir = snd.len() - n * 8;
    let id = u32::from_le_bytes(snd[dir..dir + 4].try_into().unwrap());
    // the start-up's: the drivers, the banks, the timer and DPMI
    for a in [0x9_EC82, 0x9_F4DE, 0x9_FEE5, 0xA_3C53, 0xA_3C99, 0xA_3DAC, 0xA_3D54, 0xA_3D80, 0x9_E8BB, 0x9_E8FF,
              0x9_E9C2, 0x9_F9A7, 0x9_EC0A, 0x9_E95B, 0x9_94F0, 0x9_957D, 0xA_277F] {
        assert_eq!(e.defaulted().get(&a), None, "{a:x} at the start");
    }
    let song = 0x1A_3F50;
    let calls: [(u32, &[u32]); 20] = [
        (0x6_998C, &[id]),
        (0x6_9938, &[id, 0, 0x7F]),
        (0x6_99D8, &[id, 0x1000, 0x40, 0x2000, 0x7F]),
        (0x6_9A62, &[id, 0]),
        (0x6_9AB8, &[id, 0]),
        (0x6_96F9, &[0]),
        (0x6_96A3, &[0]),
        (0x8_5A51, &[id]),
        (0x6_98AF, &[0x40]),
        (0x6_987B, &[]),
        (0x6_8C06, &[]),
        (0x6_98EC, &[]),
        (0xA_1D3C, &[0x7F]),
        (0xA_1A2B, &[0, 0x7F]),
        (0xA_2941, &[0]),
        (0xA_277F, &[0, 0]),
        (0x9_94F0, &[0, 0]),
        (0x9_957D, &[0, 0]),
        (0x6_97E3, &[]),
        (0x6_974E, &[0]),
    ];
    for (a, args) in calls {
        answer(&mut e, a, args);
        assert_eq!(e.defaulted().get(&a), None, "{a:x} runs for real");
    }
    let hd = answer(&mut e, 0x1_1870, &[song]);
    for a in [0xA_27A0, 0xA_2857, 0xA_0517] {
        answer(&mut e, a, &[hd]);
    }
    for a in [0x1_1870, 0xA_27A0, 0xA_2857, 0xA_0517] {
        assert_eq!(e.defaulted().get(&a), None, "{a:x} runs for real");
    }
    // the front end's voice: a structure (data, +0Ch length, +2Ch
    // volume, +30h loop, +34h rate, +44h pan) started, panned, turned,
    // stopped
    let s = 0x3E_F000u32;
    let data = 0x3E_F100u32;
    e.m.mem[s as usize..s as usize + 0x50].fill(0);
    e.m.w32(s, data);
    e.m.w32(s + 0xC, 0x20);
    e.m.w32(s + 0x2C, 0x1234);
    e.m.w32(s + 0x34, 0x2B11);
    e.m.w32(s + 0x44, 0x8000);
    let before = e.h.audio.as_ref().unwrap().voices.len();
    let v = answer(&mut e, 0xA_2504, &[1, s]);
    let voices = |e: &Engine| e.h.audio.as_ref().unwrap().voices.iter().map(|x| (x.handle, x.pan, x.volume)).collect::<Vec<_>>();
    assert_eq!(voices(&e).len(), before + 1, "a voice started");
    assert_eq!(voices(&e).last().copied(), Some((v, 0x8000, 0x1234)));
    answer(&mut e, 0xA_20BF, &[1, v, 0x100]);
    answer(&mut e, 0xA_1ED5, &[1, v, 0x77]);
    assert_eq!(voices(&e).last().copied(), Some((v, 0x100, 0x77)), "panned and turned");
    assert_eq!(answer(&mut e, 0xA_2460, &[1, v]), 0, "still playing");
    answer(&mut e, 0xA_2687, &[1, v]);
    assert_eq!(voices(&e).len(), before, "stopped");
    assert_eq!(answer(&mut e, 0xA_2460, &[1, v]), 1, "unknown: done");
    // the sound's shut-down 68B1B: the drivers unloaded and SOS's
    // systems closed through the hooks' own answers
    answer(&mut e, 0x6_8B1B, &[]);
    for a in [0x9_F253, 0x9_EC0A, 0x9_E95B, 0x9_94F0, 0x9_957D] {
        assert_eq!(e.defaulted().get(&a), None, "{a:x} at the shut-down");
    }
    // sound off: SOS's own sample queries, no digital driver
    let img = common::image().unwrap();
    let mut q = Engine::new_game(&img, &Options::default()).expect("new game");
    for a in [0xA_2460, 0xA_2687] {
        assert_eq!(answer(&mut q, a, &[1, 0]), 0xA, "{a:x} with no driver");
        assert_eq!(q.defaulted().get(&a), None, "{a:x} runs for real");
    }
}

/// What a listener heard: its calls, the interrupts, the OPL writes, and
/// each movie block's voice as it came (handle, the one it follows, its
/// length in seconds, the call).
#[derive(Default)]
struct Heard {
    calls: u32,
    ticks: u32,
    opl: usize,
    blocks: Vec<(u32, u32, f64, u32)>,
}

/// Frames of a 73rd of a second, as the window's.
struct Ear(Rc<RefCell<Heard>>, f64);

const FRAME: f64 = 0.054925 / 4.0;

impl Listener for Ear {
    fn ticks(&mut self, rate: f64) -> u32 {
        self.1 += FRAME * rate;
        let n = self.1 as u32;
        self.1 -= n as f64;
        n
    }
    fn take(&mut self, a: &mut Audio, n: u32, _: f64) {
        let mut h = self.0.borrow_mut();
        h.calls += 1;
        h.ticks += n;
        h.opl += a.opl.len();
        a.opl.clear();
        for v in a.voices.iter().filter(|v| v.stream) {
            if h.blocks.last().is_none_or(|b| b.0 != v.handle) {
                let calls = h.calls;
                h.blocks.push((v.handle, v.follows, v.data.len() as f64 / v.rate as f64, calls));
            }
        }
    }
}

/// The map (M) runs its own loop inside the turn that opens it: the music
/// goes on, and XnGine's count with it (it stood still, and the sound
/// stopped, until the map was closed).
#[test]
fn the_sound_goes_on_inside_a_screen() {
    let Some(mut e) = engine() else { return };
    let heard: Rc<RefCell<Heard>> = Rc::default();
    e.h.listener = Some(Box::new(Ear(heard.clone(), 0.0)));
    e.h.frame_counts = 2;
    let shown = Rc::new(RefCell::new(0u32));
    let n = shown.clone();
    e.h.feed = Some(Box::new(move |_| {
        let mut n = n.borrow_mut();
        *n += 1;
        assert!(*n < 1000, "the map doesn't close");
        // Escape after three seconds
        Input { keys: if (220..224).contains(&*n) { vec![0x01] } else { Vec::new() }, ..Input::default() }
    }));
    for keys in [vec![], vec![], vec![0x32]] {
        *heard.borrow_mut() = Heard::default();
        *shown.borrow_mut() = 0;
        e.turn(&Input { keys, ..Input::default() }).expect("a turn");
        e.sound_frame();
    }
    let h = heard.borrow();
    let n = *shown.borrow();
    assert!(n >= 220, "the map was open: {n} frames");
    assert_eq!(h.calls, n + 1, "each frame heard, and the turn's own");
    let secs = h.calls as f64 * FRAME;
    assert!((h.ticks as f64 / e.audio_rate() - secs).abs() < 0.02, "{} interrupts in {secs:.2} s", h.ticks);
    assert!(h.opl > 100, "the song played on: {} OPL writes", h.opl);
}

/// The intro (from the CD's ARENA2; skipped without): each block of its
/// sound is told to follow the one before (the front end joins them: each
/// comes a frame or so after the last one's end), and they come as fast as
/// they play.
#[test]
fn a_movies_sound_keeps_its_pace() {
    let Some(mut e) = engine() else { return };
    let heard: Rc<RefCell<Heard>> = Rc::default();
    e.h.listener = Some(Box::new(Ear(heard.clone(), 0.0)));
    e.h.frame_counts = 2;
    e.h.feed = Some(Box::new(|_| Input::default()));
    e.intro().expect("the intro");
    let h = heard.borrow();
    if h.calls == 0 {
        eprintln!("skipping: no ARENA2 (the CD's movies)");
        return;
    }
    let b = &h.blocks;
    assert_eq!(b[0].1, 0, "the first follows none");
    // the film's own cuts stop its sound and start it again: the longest
    // stretch without one
    let mut runs = vec![1];
    for w in b.windows(2) {
        if w[1].1 == w[0].0 {
            *runs.last_mut().unwrap() += 1;
        } else {
            assert_eq!(w[1].1, 0, "{w:?}: a block follows the one before, or none");
            runs.push(1);
        }
    }
    assert!(runs.len() <= 4 && runs[0] > 50, "blocks in a row: {runs:?}");
    let run = &b[..runs[0]];
    let played: f64 = run[..run.len() - 1].iter().map(|b| b.2).sum();
    let took = (run[run.len() - 1].3 - run[0].3) as f64 * FRAME;
    assert!((took - played).abs() < 0.03, "{played:.3} s of sound came in {took:.3} s");
    // the movie over, its last block is stopped
    assert!(e.h.audio.as_ref().unwrap().voices.iter().all(|v| !v.stream));
}
