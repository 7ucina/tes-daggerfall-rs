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

/// harness/fill.py Bufs: buffer k is fill(seed0 + k), then the line's
/// overrides "k+off:size=val,..." (hex; "-" for none).
pub fn bufs(seed0: u64, sizes: &[usize], over: &str) -> Vec<Vec<u8>> {
    let mut b: Vec<Vec<u8>> = sizes.iter().enumerate().map(|(k, &s)| fill(seed0 + k as u64, s)).collect();
    if over != "-" {
        for tok in over.split(',') {
            let (kp, val) = tok.split_once('=').unwrap();
            let (k, rest) = kp.split_once('+').unwrap();
            let (off, size) = rest.split_once(':').unwrap();
            let (k, off, size) = (hex(k) as usize, hex(off) as usize, hex(size) as usize);
            let v = u64::from_str_radix(val, 16).unwrap();
            b[k][off..off + size].copy_from_slice(&v.to_le_bytes()[..size]);
        }
    }
    b
}

/// Copy buffers into memory at the given addresses.
pub fn place(m: &mut daggerfall::machine::Machine, at: &[u32], b: &[Vec<u8>]) {
    for (&a, b) in at.iter().zip(b) {
        m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
    }
}

/// FNV digests of memory regions, as harness lines print them.
pub fn digests(m: &daggerfall::machine::Machine, at: &[u32], sizes: &[usize]) -> String {
    at.iter().zip(sizes).map(|(&a, &s)| format!("{:08x}", fnv(&m.mem[a as usize..a as usize + s]))).collect::<Vec<_>>().join(" ")
}
