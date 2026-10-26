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

/// A register as harness/gen_xninit.py's `regs` names it.
fn reg(r: &Regs, name: &str) -> u32 {
    match name {
        "al" => r.eax & 0xFF,
        "bl" => r.ebx & 0xFF,
        "bx" => r.ebx & 0xFFFF,
        "cx" => r.ecx & 0xFFFF,
        "dx" => r.edx & 0xFFFF,
        "si" => r.esi & 0xFFFF,
        "di" => r.edi & 0xFFFF,
        "edx" => r.edx,
        "edi" => r.edi,
        _ => panic!("{name}"),
    }
}

/// The generator's ARGS21/ARGS31: what each function's line carries.
fn args(n: u8, f: u32) -> &'static str {
    match (n, f) {
        (0x21, 0x3D) => "al edx",
        (0x21, 0x3F) => "bx cx edx",
        (0x21, 0x3E) => "bx",
        (0x21, 0x42) => "al bx cx dx",
        (0x21, 0x25) => "al dx",
        (0x21, 0x35) => "al",
        (0x31, 0x100) => "bx",
        (0x31, 0x101) => "dx",
        (0x31, 0x2) | (0x31, 0x6) => "bx",
        (0x31, 0x202) => "bl",
        (0x31, 0x203) => "bl cx edx",
        (0x31, 0x300) => "bl cx edi",
        (0x31, 0x600) | (0x31, 0x800) => "bx cx si di",
        _ => "",
    }
}

fn line(n: u8, f: u32, r: &Regs) -> String {
    let mut s = format!("{n:x}:{f:x}");
    for a in args(n, f).split_whitespace() {
        s += &format!(":{:x}", reg(r, a));
    }
    s
}

impl XnHooks for Rec {
    fn int(&mut self, m: &mut Machine, n: u8, r: &mut Regs) {
        if !m.stopped() {
            match n {
                0x21 => self.log.push(line(n, (r.eax >> 8) & 0xFF, r)),
                0x31 => self.log.push(line(n, r.eax & 0xFFFF, r)),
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
            "load" => {
                let r = common::run(&mut m, |m| {
                    if args[0] != 0 {
                        daggerfall::disk::build_tables(m)?;
                    }
                    xninit::load(&mut h, m, args[1], args[2])
                });
                assert_eq!(outcome(&m, &r), want_out, "{ctx}");
                assert_eq!(logged(&h.log), p[4], "log, {ctx}: {:?}", h.log);
                let want: Vec<&str> = p[5].splitn(3, ' ').collect();
                assert_eq!(format!("{:x}", m.r32(0xC_0BA8)), want[0], "length, {ctx}");
                assert_eq!(hexs(&m.mem[0xC_0B52..0xC_0B52 + 0x60]), want[1], "path, {ctx}");
                assert_eq!(blocks(&m), want[2], "memory, {ctx}");
            }
            "loadsyn" => {
                let size = args[0] as usize;
                let h2 = m.dos.create("\\SYNTH.DAT").unwrap();
                let bytes: Vec<u8> = (0..size).map(|i| ((i * 7 + size) & 0xFF) as u8).collect();
                m.dos.write(h2, &bytes).unwrap();
                m.dos.close(h2).unwrap();
                m.mem[0x3F_0000..0x3F_000A].copy_from_slice(b"synth.dat\0");
                let r = common::run(&mut m, |m| xninit::load(&mut h, m, 0x3F_0000, args[1]));
                assert_eq!(outcome(&m, &r), want_out, "{ctx}");
                assert_eq!(logged(&h.log), p[4], "log, {ctx}: {:?}", h.log);
                let want: Vec<&str> = p[5].splitn(3, ' ').collect();
                assert_eq!(format!("{:x}", m.r32(0xC_0BA8)), want[0], "length, {ctx}");
                assert_eq!(hexs(&m.mem[0xC_0B52..0xC_0B52 + 0x60]), want[1], "path, {ctx}");
                assert_eq!(blocks(&m), want[2], "memory, {ctx}");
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
            "align" => assert_eq!(format!("{:x}", xninit::align(args[0], args[1])), p[5], "{ctx}"),
            "shrow" => assert_eq!(format!("{:x}", xninit::shade_row(&m)), p[5], "{ctx}"),
            "rng" => {
                let mut v = 0;
                for _ in 0..args[0] {
                    v = xninit::rng(&mut m);
                }
                assert_eq!(format!("{v:x} {:x}", m.r32(0x15_3800)), p[5], "{ctx}");
            }
            "marks" | "smap" | "stars" | "joy" | "noise" | "jitter" => {
                // the plants go in after the fill, as the generator writes them
                fill(&mut m, args[0]);
                plant(&mut m, p[2]);
                let got = match p[0] {
                    "marks" => {
                        xninit::mark_shades(&mut m);
                        pages(&m, &[FILL])
                    }
                    "smap" => {
                        let to = m.r32(0x19_5D18);
                        xninit::shade_map(&mut m, to);
                        pages(&m, &[FILL])
                    }
                    "stars" => {
                        // a zero divisor's #DE: the original stops (compared as the outcome)
                        let r = xninit::stars(&mut m);
                        assert_eq!(r.is_some(), want_out == "ok", "{ctx}");
                        if r.is_none() {
                            n += 1;
                            continue;
                        }
                        format!("{} {:x}", pages(&m, &[(0xC_7000, 0x1000)]), m.r32(0x15_3800))
                    }
                    "joy" => {
                        xninit::joystick_centres(&mut m);
                        pages(&m, &[(0x15_2000, 0x1000)])
                    }
                    _ => {
                        if p[0] == "noise" {
                            xninit::noise(&mut m);
                        } else {
                            xninit::jitter(&mut m);
                        }
                        format!("{} {:x}", pages(&m, &[(0xC_4000, 0x2000), (0x12_D000, 0x3000)]), m.r32(0x15_3800))
                    }
                };
                assert_eq!(got, p[5], "{ctx}");
            }
            "font" => {
                fill(&mut m, args[0]);
                plant(&mut m, p[2]);
                let r = common::run(&mut m, |m| {
                    daggerfall::disk::build_tables(m)?;
                    xninit::load_font(&mut h, m, args[1], args[2])?;
                    xninit::select_font(&mut h, m, args[2])
                });
                assert_eq!(outcome(&m, &r), want_out, "{ctx}");
                assert_eq!(logged(&h.log), p[4], "log, {ctx}: {:?}", h.log);
                assert_eq!(blocks(&m), p[5], "memory, {ctx}");
            }
            op => panic!("{op}"),
        }
        n += 1;
    }
    assert!(n > 0);
}

/// 300000..320000 as the generator fills it for the 4ED36 pieces.
const FILL: (usize, usize) = (0x30_0000, 0x2_0000);

fn fill(m: &mut Machine, s: u32) {
    for i in 0..FILL.1 {
        m.mem[FILL.0 + i] = ((i as u32).wrapping_mul(0x9E37_79B1).wrapping_add(s) >> 13) as u8;
    }
}

fn hexs(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// xninit::init_default (ModelHooks) gives the plain init's memory - the
/// tables harness/xninit.py gives generators - for the port's own tests.
#[test]
fn default_init_matches_plain() {
    let Some(img) = common::image() else { return };
    let last = common::vectors("xninit.txt").lines().last().unwrap();
    let p: Vec<&str> = last.split(" | ").collect();
    assert_eq!(&p[..3], &["init", "0 0", "-"]);
    let mut m = boot(&img);
    assert!(xninit::init_default(&mut m).is_some());
    assert_eq!(blocks(&m), p[5]);
}
