//! XnGine's heading C808D against the original (harness/gen_heading.py).
mod common;
use common::hex;

#[test]
fn matches_original() {
    let Some(m) = common::machine() else { return };
    let mut cases = 0;
    for line in common::vectors("heading.txt").lines() {
        let (a, want) = line.split_once(" | ").unwrap();
        let v: Vec<u32> = a.split(' ').map(hex).collect();
        let got = daggerfall::text::heading(&m, v[0], v[1], v[2], v[3]);
        assert_eq!(got, Some(hex(want)), "{line}");
        cases += 1;
    }
    assert_eq!(cases, 4000);
}
