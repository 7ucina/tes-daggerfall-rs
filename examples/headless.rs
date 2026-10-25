//! A new game run headless: boot, Z.CFG's start (Privateer's Hold with
//! the shipped Z.CFG), N turns of main's loop with a scripted input, the
//! state each turn, then the routines answered by default (the front
//! end's remaining work).
//!   headless [TURNS]      (DAGGER_EXE: FALL.EXE)
use daggerfall::engine::{Engine, Input, Options};
use daggerfall::exe::Image;

fn main() {
    let turns: u32 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(20);
    let img = Image::load(&Image::path()).expect("FALL.EXE (set DAGGER_EXE)");
    let mut e = match Engine::new_game(&img, &Options::default()) {
        Ok(e) => e,
        Err(s) => {
            eprintln!("new game failed at: {s}");
            std::process::exit(1);
        }
    };
    println!("start {:?}", e.state());
    for k in 0..turns {
        // hold the up arrow (48h) for the first half, then nothing
        let inp = Input { keys: if k < turns / 2 { vec![0x48] } else { vec![] }, ..Input::default() };
        if e.turn(&inp).is_none() {
            println!("turn {k}: the game stopped (exit {:?}, errors {:?})", e.m.exit_code, e.h.errors);
            break;
        }
        let msgs: Vec<String> = e.h.messages.drain(..).collect();
        println!("turn {k}: {:?}{}", e.state(), if msgs.is_empty() { String::new() } else { format!(" {msgs:?}") });
    }
    println!("digest {:08x}", e.digest());
    println!("answered by default ({} routines):", e.defaulted().len());
    for (a, n) in e.defaulted() {
        println!("  {a:06X} x{n}");
    }
}
