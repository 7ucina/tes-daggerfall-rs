//! sosez.c's HMISET.CFG reader 1149A (src/hmiset.rs) against the original
//! (harness/gen_hmiset.py): the result or the bound, DGROUP, the buffer
//! taken and its bytes, the profile's fields.
use daggerfall::boot::boot;
use daggerfall::hmiset;
mod common;
use common::{fnv, hex};

const NAME: u32 = 0x3E_0000;
const FRAME: u32 = 0x3F_0000 - 0xC - 0xBC;

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut cases = 0;
    for line in common::vectors("hmiset.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let path = p[0].split(' ').nth(1).unwrap().replace('_', " ");
        let mut m = boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
        if !matches!(path.as_str(), "nofile.cfg" | "HMISET.CF") {
            let data: Vec<u8> = if p[6] == "-" {
                Vec::new()
            } else {
                (0..p[6].len() / 2).map(|i| u8::from_str_radix(&p[6][2 * i..2 * i + 2], 16).unwrap()).collect()
            };
            let h = m.dos.create(&path).unwrap();
            m.dos.write(h, &data).unwrap();
            m.dos.close(h).unwrap();
        }
        for (i, b) in path.bytes().chain([0]).enumerate() {
            m.w8(NAME + i as u32, b);
        }
        // gen_hmiset's pattern: the profile and both structs before 1149A
        let n: u32 = p[0].split(' ').next().unwrap().parse().unwrap();
        let pat = |k: u32, len: u32| (0..len).map(move |i| (n * 7 + i * 13 + k) as u8);
        for (at, k, len) in [(FRAME, 0, 0xB0), (hmiset::DIGITAL_CFG, 1, 0x10C), (hmiset::MIDI_CFG, 2, 0x2E)] {
            for (i, b) in pat(k, len).enumerate() {
                m.w8(at + i as u32, b);
            }
        }
        // gen_hmiset's last cases: the name's rest planted past the file's
        // end in the buffer's slack
        if let Some(s) = p.get(7) {
            let (at, bytes) = s.split_once(' ').unwrap();
            for i in 0..bytes.len() / 2 {
                m.w8(hex(at) + i as u32, u8::from_str_radix(&bytes[2 * i..2 * i + 2], 16).unwrap());
            }
        }
        let r = common::run(&mut m, |m| hmiset::read_config(m, NAME, FRAME));
        let out = match r {
            Some(v) => format!("ok {v:x}"),
            None if m.bounded() => "bound".to_string(),
            None => "fault".to_string(),
        };
        let want = if p[1].starts_with("bound") { "bound" } else { p[1] };
        assert_eq!(out, want, "outcome, case {}", p[0]);
        // the start-up stack's residue, zeroed on both sides
        let mut dg = m.mem[0x17_0000..0x1B_6000].to_vec();
        dg[0x4_53D8..0x4_5520].fill(0);
        assert_eq!(format!("{:08x}", fnv(&dg)), p[3], "DGROUP, case {}", p[0]);
        let prof: Vec<String> = (0x84..0xAC).step_by(4).map(|o| format!("{:x}", m.r32(FRAME + o))).collect();
        let mut pth = String::new();
        let mut a = FRAME + 4;
        while m.r8(a) != 0 && a < FRAME + 0x84 {
            pth.push(m.r8(a) as char);
            a += 1;
        }
        assert_eq!(format!("{} {}", prof.join(" "), pth.replace(' ', "_")), p[4], "profile, case {}", p[0]);
        if p[2] != "-" {
            let w: Vec<&str> = p[2].split(' ').collect();
            let (buf, size) = (hex(w[0]) as usize, hex(w[1]) as usize);
            assert_eq!(format!("{:08x}", fnv(&m.mem[buf..buf + size])), p[5], "buffer, case {}", p[0]);
        }
        cases += 1;
    }
    assert!(cases > 0);
}
