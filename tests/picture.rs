//! XnGine's picture path (src/picture.rs) against the original
//! (harness/gen_picture.py): loading TEXTURE files into the texture heap,
//! fetching records, animation frames and the frame atlas, the drawers.
use daggerfall::machine::Machine;
use daggerfall::picture::{self, PictureHooks};
use daggerfall::pixcomp;
use daggerfall::texture::{self, TexHooks};
mod common;
use common::hex;

struct Rec(Vec<String>);

impl TexHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32) {
        match addr {
            // the drawer pool's set-up, reset and free run for real
            0x15_C200 => {
                let _ = picture::pool_init(m, self);
            }
            0x15_C2F0 => picture::pool_reset(m),
            0x15_C260 => picture::pool_free(m),
            _ => common::log(m, &mut self.0, format!("{addr:x}")),
        }
    }
}

impl PictureHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            0x5_0069 => common::log(m, &mut self.0, format!("X {:x}", args[0])),
            _ => common::log(m, &mut self.0, format!("{addr:x}")),
        }
        0
    }
}

const GLOBALS: (u32, u32) = (0x13_2F58, 0x13_5C02 - 0x13_2F58);
const SCRATCH: u32 = 0x30_0000;

fn digest(m: &Machine, a: u32, n: u32) -> String {
    format!("{:08x}", common::fnv(&m.mem[a as usize..(a + n) as usize]))
}

/// What XnGine's init leaves that the picture path reads (as the generator
/// plants it).
fn plant(m: &mut Machine, dir: &str) {
    for n in 0..0x101u32 {
        let v = if n != 0 && n & (n - 1) == 0 { n - 1 } else { 0xFF };
        m.w8(picture::SIZE_BITS + n, v as u8);
    }
    m.w32(picture::SCRATCH, SCRATCH);
    for (i, b) in dir.bytes().chain(std::iter::once(0)).enumerate() {
        m.w8(picture::DIR + i as u32, b);
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut cases = 0;
    for line in common::vectors("picture.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let (size, dir) = (hex(head[2]), head[3]);
        let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).expect("boot").m;
        let mut h = Rec(vec![]);
        plant(&mut m, dir);
        m.w32(texture::TICKS, 0x1000);
        let stop = p[2].split(' ').next().unwrap();
        let init = common::run(&mut m, |m| texture::init(m, &mut h, size));
        let ops: Vec<&str> = p[1].split(" ; ").filter(|o| *o != "-").collect();
        if init.is_none() || m.exit_code.is_some() {
            assert_eq!(stop, "exit", "case {}: the original's set-up ended the game", head[0]);
            assert!(ops.is_empty(), "case {}", head[0]);
        }
        for (i, &op) in ops.iter().enumerate() {
            let w: Vec<&str> = op.split(' ').collect();
            let ctx = format!("{op} in case {}", head[0]);
            let last = if i + 1 == ops.len() && stop != "ok" { Some(stop) } else { None };
            let arg = |k: usize| hex(w[k].split('=').next().unwrap());
            let r = common::run(&mut m, |m| -> Option<String> {
                Some(match w[0] {
                    "F" => format!("{:x}", picture::fetch(m, &mut h, arg(1), arg(2), arg(3))?),
                    "H" => format!("{:x}", picture::header(m, &mut h, arg(1), arg(2), arg(3))?),
                    "E" => {
                        texture::clear_uses(m);
                        String::new()
                    }
                    "R" => {
                        texture::reset(m, &mut h);
                        String::new()
                    }
                    "Z" => {
                        texture::release(m, &mut h);
                        String::new()
                    }
                    "C" => {
                        m.w32(picture::CLOCK, arg(1));
                        String::new()
                    }
                    "T" => {
                        m.w32(texture::TICKS, arg(1));
                        String::new()
                    }
                    "P" => {
                        m.w32(picture::POOL_COUNT, arg(1));
                        String::new()
                    }
                    "G" => {
                        m.w32(texture::FRAME_COUNT, arg(1));
                        m.w32(texture::FRAME_END, arg(2));
                        String::new()
                    }
                    "S" => {
                        m.w8(picture::PATH + arg(1), arg(2) as u8);
                        String::new()
                    }
                    "B" => {
                        let e = picture::BANDS + 8 * arg(1);
                        m.w16(e, arg(2) as u16);
                        m.w32(e + 2, m.r32(texture::FRAMES).wrapping_add(arg(3)));
                        m.w16(e + 6, arg(4) as u16);
                        String::new()
                    }
                    _ => panic!("{ctx}"),
                })
            })
            ;
            match last {
                Some("fault") => {
                    assert!(r.is_none() && m.latched(), "{ctx}: the original faulted here");
                    assert!(m.exit_code.is_none(), "{ctx}");
                }
                Some("bound") => assert!(r.is_none() && m.bounded(), "{ctx}: the port's LOOP_LIMIT stops here"),
                Some("hang") => assert!(r.is_none(), "{ctx}: the original ran out of steps here"),
                Some("exit") => {
                    assert!(r.is_none(), "{ctx}: the original ended the game here");
                    assert_eq!(m.exit_code, p[2].split(' ').nth(1).unwrap().parse().ok(), "{ctx}: exit code (decimal)");
                }
                _ => {
                    let r = r.unwrap_or_else(|| panic!("{ctx}: port gave None"));
                    let want = op.split_once('=').map_or("", |(_, v)| v);
                    assert_eq!(r, want, "{ctx}");
                }
            }
        }
        assert_eq!(h.0.join(" "), if p[3] == "-" { "" } else { p[3] }, "calls, case {}", head[0]);
        if stop == "hang" {
            cases += 1;
            continue;
        }
        let o: Vec<&str> = p[4].split(' ').collect();
        if std::env::var("PICTURE_DUMP").ok().as_deref() == Some(head[0]) {
            let g = &m.mem[GLOBALS.0 as usize..(GLOBALS.0 + GLOBALS.1) as usize];
            eprintln!("globals {}", g.iter().map(|b| format!("{b:02x}")).collect::<String>());
            eprintln!("low {}", m.mem[..0x10_0000].iter().map(|b| format!("{b:02x}")).collect::<String>());
            let fr = m.r32(texture::FRAMES) as usize;
            eprintln!("frames {fr:x} {}", m.mem[fr..fr + 0xC_0000].iter().map(|b| format!("{b:02x}")).collect::<String>());
        }
        let heap = m.r32(texture::HEAP);
        let frames = m.r32(texture::FRAMES);
        let pool = m.r32(picture::POOL_BLOCK);
        let got = [
            digest(&m, GLOBALS.0, GLOBALS.1),
            if heap != 0 { digest(&m, heap, size) } else { "00000000".into() },
            if frames != 0 { digest(&m, frames, 0xC_0000) } else { "00000000".into() },
            if pool != 0 { digest(&m, pool, 0x4_E620) } else { "00000000".into() },
            digest(&m, pixcomp::TEMPLATE, pixcomp::SIZE),
            digest(&m, SCRATCH, 0x1_0000),
            digest(&m, picture::POOL_BLOCK, 0x10),
            digest(&m, 0x100_0000, m.dpmi_top - 0x100_0000),
            // the first megabyte: stray writes (a drawer patched at a file's
            // garbage), the open error at CDE2F
            digest(&m, 0, 0x10_0000),
        ];
        let names = ["globals", "heap", "frames", "pool", "template", "scratch", "pool globals", "arena", "low MB"];
        for (k, n) in names.iter().enumerate() {
            assert_eq!(got[k], o[k], "{n}, case {}", head[0]);
        }
        let open: Vec<String> = (0..=64u16).filter(|&h| m.dos.is_open(h)).map(|h| h.to_string()).collect();
        let open = if open.is_empty() { "-".to_string() } else { open.join(",") };
        assert_eq!(format!("h{open}"), o[9], "open DOS handles, case {}", head[0]);
        assert_eq!(m.dpmi_top, hex(o[10]), "arena top, case {}", head[0]);
        cases += 1;
    }
    assert!(cases > 0);
}
