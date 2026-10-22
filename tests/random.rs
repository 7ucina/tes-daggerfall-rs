//! Differential test against the original's rand/srand (harness/gen_random.py).
use daggerfall::random::{SEED, rand, srand};
mod common;

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let mut cases = 0;
    for line in include_str!("vectors/random.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        srand(&mut m, p[0].parse().unwrap());
        let want: Vec<u32> = p[1].split(' ').map(|s| s.parse().unwrap()).collect();
        let got: Vec<u32> = want.iter().map(|_| rand(&mut m)).collect();
        assert_eq!(got, want, "{line}");
        assert_eq!(m.r32(SEED), p[2].parse::<u32>().unwrap(), "{line}");
        cases += 1;
    }
    assert_eq!(cases, 200);
}
