//! XnGine's joystick axes 152D00 against the original
//! (harness/gen_joystick.py).
mod common;

fn bytes(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let mut moved = 0;
    for line in common::vectors("joystick.txt").lines() {
        let (before, after) = line.split_once(" | ").unwrap();
        common::fresh_case(&mut m);
        let b = bytes(before);
        m.mem[0x15_2A00..0x15_2A60].copy_from_slice(&b);
        daggerfall::joystick::axes(&mut m);
        let got: String = m.mem[0x15_2A00..0x15_2A60].iter().map(|x| format!("{x:02x}")).collect();
        assert_eq!(got, after, "{line}");
        moved += (m.r32(0x15_2A20) | m.r32(0x15_2A24) != 0) as u32;
    }
    eprintln!("deflected: {moved}");
    assert!(moved > 100);
}
