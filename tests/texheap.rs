//! XnGine's texture heap (src/texture.rs) against the original
//! (harness/gen_texheap.py).
use daggerfall::machine::Machine;
use daggerfall::texture::{self, TexHooks};
mod common;
use common::hex;

struct Rec(Vec<String>);

impl TexHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32) {
        common::log(m, &mut self.0, format!("{addr:x}"));
    }
}

const GLOBALS: (u32, u32) = (0x13_2F58, 0x13_4C10 - 0x13_2F58);

fn digest(m: &Machine, a: u32, n: u32) -> String {
    format!("{:08x}", common::fnv(&m.mem[a as usize..(a + n) as usize]))
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut cases = 0;
    for line in common::vectors("texheap.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let size = hex(head[2]);
        let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).expect("boot").m;
        let mut h = Rec(vec![]);
        // the case's plants before 136026 (aim block 2)
        for op in p[1].split(" ; ") {
            let w: Vec<&str> = op.split(' ').collect();
            match w[0] {
                "U" => m.w16(texture::USES + hex(w[1]), hex(w[2]) as u16),
                "G" => {
                    m.w32(texture::FRAME_COUNT, hex(w[1]));
                    m.w32(texture::FRAME_END, hex(w[2]));
                }
                _ => {}
            }
        }
        let init = common::run(&mut m, |m| texture::init(m, &mut h, size));
        if let Some(code) = p[1].strip_prefix("exit ") {
            assert!(init.is_none(), "case {}: exit", head[0]);
            assert_eq!(m.exit_code, Some(hex(code)), "exit code, case {}", head[0]);
            assert_eq!(h.0.join(" "), p[2], "calls, case {}", head[0]);
            cases += 1;
            continue;
        }
        assert!(init.is_some(), "case {}: init", head[0]);
        m.w32(texture::TICKS, 0x1000);
        let stop = p[2].split(' ').next().unwrap();
        let ops: Vec<&str> =
            p[1].split(" ; ").filter(|o| !o.is_empty() && !o.starts_with('U') && !o.starts_with('G')).collect();
        for (i, &op) in ops.iter().enumerate() {
            let w: Vec<&str> = op.split(' ').collect();
            let ctx = format!("{op} in case {}", head[0]);
            // the last op is the one a fault or hang stopped
            let last = if i + 1 == ops.len() && stop != "ok" { Some(stop) } else { None };
            let r = common::run(&mut m, |m| -> Option<String> {
                Some(match w[0] {
                    "a" => {
                        let n = w[1].split('=').next().unwrap();
                        format!("{:x}", texture::alloc(m, hex(n)))
                    }
                    "o" => {
                        let n = w[1].split('=').next().unwrap();
                        let r = texture::alloc_or_evict(m, hex(n)).unwrap_or(0);
                        format!("{r:x},{:x}", m.r8(texture::FAILED))
                    }
                    "f" => {
                        texture::free(m, hex(w[1]));
                        String::new()
                    }
                    v if v == "v" || v.starts_with("v=") => format!("{:x}", texture::victim(m)),
                    "e" => {
                        texture::evict(m, hex(w[1]));
                        String::new()
                    }
                    "c" => {
                        texture::recount(m);
                        String::new()
                    }
                    "r" => {
                        texture::reset(m, &mut h);
                        String::new()
                    }
                    "x" => {
                        texture::release(m, &mut h);
                        String::new()
                    }
                    "w" => {
                        let (pp, k, t) = (hex(w[1]), hex(w[2]), hex(w[3]));
                        m.w32(texture::RECORDS + 4 * k, pp);
                        m.w32(pp - 8, texture::RECORDS + 4 * k);
                        m.w32(pp - 4, t);
                        String::new()
                    }
                    "u" => {
                        m.w16(texture::USES + hex(w[1]), hex(w[2]) as u16);
                        String::new()
                    }
                    "t" => {
                        m.w32(texture::TICKS, hex(w[1]));
                        String::new()
                    }
                    _ => panic!("{ctx}"),
                })
            });
            match last {
                // the next op is the fault or hang this op ran into
                Some("fault") => {
                    assert!(r.is_none() && m.latched(), "{ctx}: the original faulted here");
                    assert!(m.exit_code.is_none(), "{ctx}");
                }
                Some("hang") => {
                    assert!(r.is_none() && m.bounded(), "{ctx}: the original never ends here");
                }
                _ => {
                    let r = r.unwrap_or_else(|| panic!("{ctx}: port gave None"));
                    let want = if let Some((_, v)) = op.split_once('=') { v } else { "" };
                    let want = if w[0] == "a" || w[0] == "o" { w[1].split_once('=').unwrap().1 } else { want };
                    assert_eq!(r, want, "{ctx}");
                }
            }
        }
        assert_eq!(h.0.join(" "), if p[3] == "-" { "" } else { p[3] }, "calls, case {}", head[0]);
        if stop != "hang" {
            let o: Vec<&str> = p[4].split(' ').collect();
            assert_eq!(digest(&m, GLOBALS.0, GLOBALS.1), o[0], "globals, case {}", head[0]);
            let heap = m.r32(texture::HEAP);
            if std::env::var("TEXHEAP_DUMP").ok().as_deref() == Some(head[0]) {
                let hb = &m.mem[heap as usize..(heap + size) as usize];
                eprintln!("heap {heap:x} {}", hb.iter().map(|b| format!("{b:02x}")).collect::<String>());
            }
            let hd = if heap != 0 { digest(&m, heap, size) } else { "00000000".into() };
            assert_eq!(hd, o[1], "heap, case {}", head[0]);
            assert_eq!(m.dpmi_top, hex(o[3]), "arena top, case {}", head[0]);
            assert_eq!(digest(&m, 0x100_0000, m.dpmi_top - 0x100_0000), o[2], "arena, case {}", head[0]);
        }
        cases += 1;
    }
    assert_eq!(cases, 1200);
}
