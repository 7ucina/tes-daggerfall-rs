//! XnGine's 2D drawing against the original (harness/gen_screen.py): the
//! screen region, the source and the destination after each call, fault
//! lines compared like the others (the port rolls back what it wrote past
//! the fault), hang lines on the result only.
mod common;
use common::{fill, fnv, hex};
use daggerfall::machine::{MEM_TOP, Machine};
use daggerfall::screen;

const ROWS: u32 = 200;
const MARGIN: u32 = 0x800;
const SRC: u32 = 0x1C0_0000;
const DST: u32 = 0x1D0_0000;
const SRCN: usize = 0x50000;

/// tests' twin of gen_screen.picture: about a quarter of the bytes 0.
fn picture(seed: u64, n: usize) -> Vec<u8> {
    fill(seed, n).into_iter().map(|b| if b >= 0x40 { b } else { 0 }).collect()
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let mut cases = 0;
    for line in common::vectors("screen.txt").lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = f[0].split(' ').collect();
        let op = a[0];
        let v: Vec<u32> = a[1..].iter().map(|s| hex(s)).collect();
        let (seed, x, y, w, h, src, skip) = (v[0] as u64, v[1] as i32, v[2] as i32, v[3], v[4], v[5], v[6] as i32);
        let g: Vec<u32> = f[1].split(' ').map(hex).collect();
        let (pitch, scr) = (g[4], g[5]);
        let region = (pitch * ROWS + 2 * MARGIN).min(MEM_TOP - (scr - MARGIN)) as usize;
        put(&mut m, scr - MARGIN, &fill(seed, region));
        for i in 0..ROWS {
            m.w32(screen::ROWS + 4 * i, pitch * i);
        }
        for i in 0..4 {
            m.w32(screen::CLIP + 4 * i, g[i as usize]);
        }
        m.w32(screen::PITCH, pitch);
        m.w32(screen::SCREEN, scr);
        m.w8(screen::COLOUR, g[6] as u8);
        put(&mut m, SRC, &picture(seed ^ 0x5A5A, SRCN));
        put(&mut m, DST, &fill(seed ^ 0xA5A5, SRCN));
        if op == "rec" || op == "picrec" {
            m.w16(src + 4, w as u16);
            m.w16(src + 6, h as u16);
        }
        let (w, h) = (w as i32, h as i32);
        let got = match op {
            "fill" => screen::fill(&mut m, x, y, w as u32, h as u32),
            "blit" => screen::blit(&mut m, x, y, w, h, src),
            "stride" => screen::blit_stride(&mut m, x, y, w, h, src, skip),
            "rec" => screen::blit_record(&mut m, x, y, src),
            "read" => screen::read_back(&mut m, x, y, w, h, src, skip),
            "pic" => screen::picture(&mut m, x, y, w, h, src),
            "picrec" => screen::picture_record(&mut m, x, y, src),
            _ => panic!("{op}"),
        };
        match f[2] {
            "ok" => assert!(got.is_some(), "{line}"),
            "fault" => assert!(got.is_none() && m.latched(), "fault expected: {line}"),
            "hang" => {
                assert!(got.is_none() && m.bounded(), "hang expected: {line}");
                cases += 1;
                continue;
            }
            r => panic!("{r}"),
        }
        let at = (scr - MARGIN) as usize;
        let d = format!(
            "{:08x} {:08x} {:08x}",
            fnv(&m.mem[at..at + region]),
            fnv(&m.mem[SRC as usize..SRC as usize + SRCN]),
            fnv(&m.mem[DST as usize..DST as usize + SRCN])
        );
        if d != f[3] {
            if let Some(p) = std::env::var_os("SCREEN_DUMP") {
                std::fs::write(p, &m.mem[at..at + region]).unwrap();
            }
        }
        assert_eq!(d, f[3], "{line}");
        cases += 1;
    }
    assert_eq!(cases, 3040);
}
