//! Shared test setup: the player's FALL.EXE, or skip.
#![allow(dead_code)]

use daggerfall::exe::Image;
use daggerfall::machine::Machine;

/// The image, or None (test skips) when FALL.EXE isn't available.
pub fn image() -> Option<Image> {
    let p = Image::path();
    match Image::load(&p) {
        Ok(i) => Some(i),
        Err(e) => {
            eprintln!("skipping: {} ({e}); set DAGGER_EXE", p.display());
            None
        }
    }
}

pub fn machine() -> Option<Machine> {
    image().map(|i| Machine::new(&i))
}

pub fn fnv(b: &[u8]) -> u32 {
    b.iter().fold(0x811C_9DC5u32, |h, &x| (h ^ x as u32).wrapping_mul(0x0100_0193))
}
