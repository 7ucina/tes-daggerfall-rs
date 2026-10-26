//! The Engine with sound on (engineaudio.rs): a new game starts its song
//! through the ported sound.c, sosez.c and SOS, and its OPL writes over
//! 2000 timer interrupts at the 140 Hz the start-up's slots set are the
//! original's for that song (tests/vectors/soundinit.txt,
//! harness/gen_soundinit.py); a sound effect
//! by id reaches the front end as a voice with DAGGER.SND's bytes.
use daggerfall::engine::{Engine, Input, Options};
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
