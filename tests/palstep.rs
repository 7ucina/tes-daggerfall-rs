//! main's palette step 4FF11 and the game's palette back 4FF2E against the
//! original (harness/gen_palstep.py): 12D851, the palette to the DAC, is
//! logged on both sides; then main's tables 4BA70.
mod common;
use common::hex;

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let mut cases = 0;
    for line in common::vectors("palstep.txt").lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        let v: Vec<&str> = f[0].split(' ').collect();
        common::fresh_case(&mut m);
        if v[0] == "4ba70" {
            // main's tables over the planted bytes
            for k in 0..20u32 {
                let at = 2 * k as usize;
                m.w8(0x19_9788 + k, u8::from_str_radix(&v[1][at..at + 2], 16).unwrap());
            }
            daggerfall::shutdown::main_tables(&mut m);
            let after: String = (0..20).map(|k| format!("{:02x}", m.r8(0x19_9788 + k))).collect();
            assert_eq!(format!("{after} | -"), f[1..].join(" | "), "{line}");
            cases += 1;
            continue;
        }
        m.w32(0x19_97F4, hex(v[1]));
        m.w8(0x19_40D7, hex(v[2]) as u8);
        let mut calls = Vec::new();
        let mut send = |_: &mut daggerfall::machine::Machine, p: u32| calls.push(format!("{p:x}"));
        match hex(v[0]) {
            0x4_FF11 => daggerfall::enginedraw::palette_step(&mut m, &mut send),
            _ => daggerfall::enginedraw::palette_back(&mut m, &mut send),
        }
        let calls = if calls.is_empty() { "-".to_string() } else { calls.join(" ") };
        let got = format!("{:x} | {calls}", m.r8(0x19_40D7));
        assert_eq!(got, f[1..].join(" | "), "{line}");
        cases += 1;
    }
    assert_eq!(cases, 340);
}
