//! Shared test setup: the player's FALL.EXE, or skip.
#![allow(dead_code)]

use daggerfall::exe::Image;
use daggerfall::machine::Machine;

/// The image. A missing FALL.EXE fails the test (silent skips hid broken
/// worktrees in the Arena port) unless DAGGER_SKIP is set.
pub fn image() -> Option<Image> {
    let p = Image::path();
    match Image::load(&p) {
        Ok(i) => Some(i),
        Err(e) if std::env::var_os("DAGGER_SKIP").is_some() => {
            eprintln!("skipping: {} ({e})", p.display());
            None
        }
        Err(e) => panic!("{}: {e}; set DAGGER_EXE (or DAGGER_SKIP=1)", p.display()),
    }
}

pub fn machine() -> Option<Machine> {
    image().map(|i| Machine::new(&i))
}

pub fn fnv(b: &[u8]) -> u32 {
    b.iter().fold(0x811C_9DC5u32, |h, &x| (h ^ x as u32).wrapping_mul(0x0100_0193))
}

/// harness/fill.py: low bytes of successive splitmix64 outputs.
pub fn fill(seed: u64, n: usize) -> Vec<u8> {
    let mut s = seed;
    (0..n)
        .map(|_| {
            s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = s;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            (z ^ (z >> 31)) as u8
        })
        .collect()
}

pub fn hex(s: &str) -> u32 {
    u32::from_str_radix(s, 16).unwrap()
}
