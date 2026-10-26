//! XnGine's init 4FDB8 and its table builders against the original
//! (harness/gen_xninit.py): the whole of memory after the init, in 1 MB
//! blocks, and the unit ops' outputs.
use daggerfall::archive::ArchiveHooks;
use daggerfall::exe::Image;
use daggerfall::machine::Machine;
use daggerfall::xninit::{self, Regs, XnHooks};
mod common;
use common::{fnv, hex};

/// The stack the original runs on (the port keeps none).
const STACK: (usize, usize) = (0x3E_0000, 0x40_0000);

#[derive(Default)]
struct Rec {
    log: Vec<String>,
}

impl ArchiveHooks for Rec {
    fn error(&mut self, _m: &mut Machine, msg: u32) {
        self.log.push(format!("box {msg:x}"));
    }
}

impl XnHooks for Rec {
    fn int(&mut self, m: &mut Machine, n: u8, r: &mut Regs) {
        if !m.stopped() {
            match n {
                0x21 => self.log.push(format!("21:{:x}", (r.eax >> 8) & 0xFF)),
                0x31 => self.log.push(format!("31:{:x}", r.eax & 0xFFFF)),
                _ => {}
            }
        }
        xninit::model_int(m, n, r)
    }
    fn wait(&mut self, m: &mut Machine, ticks: u32) {
        common::log(m, &mut self.log, format!("w:{ticks:x}"));
        let t = m.r32(0x46C);
        m.w32(0x46C, t.wrapping_add(ticks));
    }
    fn call(&mut self, _m: &mut Machine, addr: u32, _eax: u32) -> u32 {
        panic!("unexpected call {addr:x}");
    }
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn plant(m: &mut Machine, field: &str) {
    if field == "-" {
        return;
    }
    for p in field.split(' ') {
        let (a, b) = p.split_once(':').unwrap();
        let a = hex(a) as usize;
        let b = unhex(b);
        m.mem[a..a + b.len()].copy_from_slice(&b);
    }
}

/// Left out (zeroed) as the generator leaves them out: the stack, and the
/// C start-up's stack leftovers below 1B6000h (the port's boot doesn't
/// reproduce them; the init doesn't touch them).
const SKIP: [(usize, usize); 2] = [(0x1B_5000, 0x1B_6000), STACK];

fn blocks(m: &Machine) -> String {
    let mut out = vec![];
    for a in (0..0x200_0000usize).step_by(0x10_0000) {
        let mut b = m.mem[a..a + 0x10_0000].to_vec();
        for (lo, hi) in SKIP {
            if (a..a + 0x10_0000).contains(&lo) {
                b[lo - a..hi - a].fill(0);
            }
        }
        out.push(format!("{:08x}", fnv(&b)));
    }
    out.join(" ")
}

fn pages(m: &Machine, rs: &[(usize, usize)]) -> String {
    rs.iter().map(|&(a, n)| format!("{:08x}", fnv(&m.mem[a..a + n]))).collect::<Vec<_>>().join(" ")
}

fn logged(log: &[String]) -> String {
    format!("{} {:08x}", log.len(), fnv(log.join("\n").as_bytes()))
}

/// The outcome as the generator writes it.
fn outcome<T>(m: &Machine, r: &Option<T>) -> String {
    match (r, m.exit_code) {
        (Some(_), None) => "ok".into(),
        (_, Some(c)) => format!("exit {c}"),
        (None, None) if m.latched() => "fault".into(),
        (None, None) => "none".into(),
    }
}

const VIEW_PAGES: [(usize, usize); 6] =
    [(0xC_E000, 0x1000), (0x12_0000, 0xB000), (0x13_E000, 0x1000), (0x14_0000, 0x1000), (0x15_5000, 0x4000), (0x15_B000, 0x1000)];

fn boot(img: &Image) -> Machine {
    daggerfall::boot::boot(img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };

    let mut n = 0;
    for (k, line) in common::vectors("xninit.txt").lines().enumerate() {
        let p: Vec<&str> = line.split(" | ").collect();
        let args: Vec<u32> = if p[1] == "-" { vec![] } else { p[1].split(' ').map(hex).collect() };
        let mut m = boot(&img);
        if let (Ok(to), 0) = (std::env::var("XNINIT_DUMP"), k) {
            std::fs::write(format!("{to}.boot"), &m.mem[..]).unwrap();
        }
        plant(&mut m, p[2]);
        let mut h = Rec::default();
        let want_out = p[3];
        let ctx = format!("case {k}: {}", &line[..line.len().min(200)]);
        match p[0] {
            "init" => {
                let r = common::run(&mut m, |m| xninit::init(&mut h, m, args[0], args[1]));
                if want_out == "hang" {
                    assert!(r.is_none(), "{ctx}: the original hung");
                    n += 1;
                    continue;
                }
                assert_eq!(outcome(&m, &r), want_out, "{ctx}");
                assert_eq!(logged(&h.log), p[4], "log, {ctx}: {:?}", &h.log[h.log.len().saturating_sub(8)..]);
                let got = blocks(&m);
                if let Ok(to) = std::env::var("XNINIT_DUMP") {
                    std::fs::write(format!("{to}.{k}"), &m.mem[..]).unwrap();
                }
                if got != p[5] {
                    let diff: Vec<String> = got
                        .split(' ')
                        .zip(p[5].split(' '))
                        .enumerate()
                        .filter(|(_, (a, b))| a != b)
                        .map(|(i, _)| format!("{:x}", i * 0x10_0000))
                        .collect();
                    panic!("memory blocks {diff:?} differ, {ctx}");
                }
            }
            "kbd" => {
                let r = common::run(&mut m, |m| xninit::keyboard_handler(&mut h, m, Regs { ebx: args[0], ecx: args[1], ..Regs::default() }));
                assert_eq!(outcome(&m, &r), want_out, "{ctx}");
                assert_eq!(h.log.join(" "), if p[4] == "-" { String::new() } else { p[4].to_string() }, "log, {ctx}");
                assert_eq!(pages(&m, &[(0x14_2000, 0x1000), (0x18_8000, 0x1000), (0x1A_D000, 0x1000)]), p[5], "{ctx}");
            }
            "view" => {
                xninit::set_view(&mut m, args[0], args[1], args[2], args[3]);
                xninit::set_focal(&mut m, args[4], args[5]);
                assert_eq!(pages(&m, &VIEW_PAGES), p[5], "{ctx}");
            }
            "focal" => {
                xninit::set_focal(&mut m, args[0], args[1]);
                assert_eq!(pages(&m, &VIEW_PAGES), p[5], "{ctx}");
            }
            "digits" => {
                m.mem[0x3F_0000..0x3F_0010].fill(0);
                xninit::digits(&mut m, args[0], 0x3F_0000, args[1]);
                assert_eq!(hexs(&m.mem[0x3F_0000..0x3F_0010]), p[5], "{ctx}");
            }
            "drawers" => {
                let r = common::run(&mut m, |m| {
                    xninit::set_drawers(m, args[0]);
                    Some(())
                });
                assert_eq!(outcome(&m, &r), want_out, "{ctx}");
                if want_out != "ok" {
                    n += 1;
                    continue;
                }
                let v: Vec<String> = (0..5).map(|i| format!("{:x}", m.r32(0x12_A009 + 4 * i))).collect();
                assert_eq!(format!("{} {:x}", v.join(" "), m.r32(0xC_EA48)), p[5], "{ctx}");
            }
            "path" => {
                xninit::data_path(&mut m, 0x3F_0000);
                assert_eq!(hexs(&m.mem[0xC_0B52..0xC_0B52 + 0xD0]), p[5], "{ctx}");
            }
            "normal" => {
                let (a, b, c) = xninit::normalise(args[0], args[1], args[2]);
                assert_eq!(format!("{a:x} {b:x} {c:x}"), p[5], "{ctx}");
            }
            op => panic!("{op}"),
        }
        n += 1;
    }
    assert!(n > 0);
}

fn hexs(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
