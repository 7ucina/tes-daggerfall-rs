//! The checker's call-site note A0ED9 in full (heap::site_call) against
//! the original (harness/gen_mcsite.py): the hook A8DB9 called or not,
//! the site and the checker's copy of it, the depth.
use daggerfall::heap;
mod common;
use common::hex;

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let mut n = 0;
    for line in common::vectors("mcsite.txt").lines() {
        let parts: Vec<&str> = line.split(" | ").collect();
        let v: Vec<u32> = parts[0].split(' ').map(hex).collect();
        m.w32(0x18_D754, v[0]);
        m.w32(0x18_D758, v[1]);
        m.w8(0x18_8ACB, v[2] as u8);
        m.w8(0x18_8ACC, v[3] as u8);
        m.w8(0x18_8AAD, v[4] as u8);
        m.w32(0x18_8AA4, v[5]);
        m.w32(0x18_8AA8, v[6]);
        let mut calls = vec![];
        heap::site_call(&mut m, v[7], v[8], |_| calls.push("a8db9 0"));
        let calls = if calls.is_empty() { "-".to_string() } else { calls.join(", ") };
        assert_eq!(format!("calls {calls}"), parts[1], "{line}");
        let got = format!(
            "{:x} {:x} {:x} {:x} {:x}",
            m.r32(0x18_8A9B),
            m.r32(0x18_8A9F),
            m.r32(0x18_8AA4),
            m.r32(0x18_8AA8),
            m.r8(0x18_8AAD)
        );
        assert_eq!(got, parts[2], "{line}");
        n += 1;
    }
    assert_eq!(n, 1500);
}
