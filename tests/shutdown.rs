//! init.c's shut-down 4F5F3 and 5003D against the original
//! (harness/gen_shutdown.py): gen_gameinit's session and the game's init
//! 4ED36 on both sides, then per case the plants and the shut-down,
//! compared as all of memory in 1 MB blocks and the log of what it reached
//! by address.
use daggerfall::archive::ArchiveHooks;
use daggerfall::config::ConfigHooks;
use daggerfall::controls::ControlsHooks;
use daggerfall::dos::Dos;
use daggerfall::exe::Image;
use daggerfall::gameinit::{self, GameInitHooks};
use daggerfall::machine::Machine;
use daggerfall::shutdown::{self, ShutdownHooks};
use daggerfall::texture::TexHooks;
use daggerfall::xninit::{self, Regs, XnHooks};
mod common;
use common::{fnv, hex};

/// 4ED36's hooks as gen_shutdown answers them: the sound start-up 1, the
/// driver call taken, the PIT read 0.
struct Init;

impl ArchiveHooks for Init {
    fn error(&mut self, _m: &mut Machine, msg: u32) {
        panic!("init: archive box {msg:x}");
    }
}

impl XnHooks for Init {
    fn wait(&mut self, m: &mut Machine, ticks: u32) {
        let t = m.r32(0x46C);
        m.w32(0x46C, t.wrapping_add(ticks));
    }
    fn call(&mut self, _m: &mut Machine, addr: u32, _eax: u32) -> u32 {
        panic!("init: XnGine exit {addr:x}");
    }
}

impl TexHooks for Init {
    fn call(&mut self, _m: &mut Machine, addr: u32) {
        panic!("init: texture exit {addr:x}");
    }
}

impl ControlsHooks for Init {
    fn mouse_get(&mut self, m: &mut Machine, x: u32, y: u32) {
        xninit::mouse_get(self, m, Regs { ebx: 0x26, ecx: 0x17_5040, ..Regs::default() }, x, y);
    }
    fn mouse_set(&mut self, m: &mut Machine, x: u32, y: u32) {
        xninit::mouse_sensitivity(self, m, x, y);
    }
}

impl GameInitHooks for Init {
    fn game_call(&mut self, _m: &mut Machine, addr: u32, eax: u32) -> u32 {
        match addr {
            0x6_8A1D => 1,
            0xC_E8B2 => 0,
            _ => eax,
        }
    }
    fn driver(&mut self, _m: &mut Machine, _target: u32, _eax: u32) -> bool {
        false
    }
}

struct Cfg;

impl ConfigHooks for Cfg {
    fn print(&mut self, _m: &mut Machine, msg: u32) {
        panic!("Z.CFG complained: {msg:x}");
    }
    fn exit(&mut self, _m: &mut Machine, code: u32) {
        panic!("Z.CFG exit {code}");
    }
}

/// The session the generator builds: main's steps before 4ED36, then
/// 4ED36 with the clock at 12345678h.
fn session(img: &Image) -> Machine {
    let b = daggerfall::boot::boot(img, &["Z.CFG"], &["PATH=C:\\"]).unwrap();
    let mut m = b.m;
    let name = m.r32(b.argv + 4);
    daggerfall::config::load(&mut m, &mut Cfg, name).expect("Z.CFG");
    gameinit::set_clip(&mut m, 0, 0, 0x13F, 199);
    xninit::init(&mut Init, &mut m, 0, 0).expect("4FDB8");
    m.w32(0x46C, 0x1234_5678);
    gameinit::init(&mut Init, &mut m).expect("4ED36");
    assert!(m.exit_code.is_none());
    m
}

#[derive(Default)]
struct Rec {
    log: Vec<String>,
}

impl ShutdownHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let mut s = format!("c {addr:x}");
        for a in args {
            s += &format!(" {a:x}");
        }
        common::log(m, &mut self.log, s);
        0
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

const STACK: (usize, usize) = (0x3E_0000, 0x40_0000);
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

fn logged(log: &[String]) -> String {
    format!("{} {:08x}", log.len(), fnv(log.join("\n").as_bytes()))
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = session(&img);
    let (mem, top, dos): (Vec<u8>, u32, Dos) = (m.mem.clone(), m.dpmi_top, m.dos.clone());
    let mut n = 0;
    for (k, line) in common::vectors("shutdown.txt").lines().enumerate() {
        let mut p: Vec<&str> = line.split(" | ").collect();
        // the clean exit's lines carry whether bethesda.inf is there
        let inf = if p[0].starts_with("4ff57") { p.remove(2) == "1" } else { false };
        // the session back for each case: memory, the arena, the DOS model
        m.mem.copy_from_slice(&mem);
        m.dpmi_top = top;
        m.dos = dos.clone();
        plant(&mut m, p[1]);
        const INF: &str = "c:\\dagger\\arena2\\bethesda.inf";
        if inf {
            let f = m.dos.create(INF).unwrap();
            m.dos.write(f, b"inf").unwrap();
            m.dos.close(f).unwrap();
        }
        let ctx = format!("case {k}: {}", &line[..line.len().min(160)]);
        let mut h = Rec::default();
        m.exit_code = None;
        let op: Vec<&str> = p[0].split(' ').collect();
        let r = match op[0] {
            "4f5f3" => common::run(&mut m, |m| {
                shutdown::shutdown(m, &mut h);
                Some(())
            }),
            "5003d" => common::run(&mut m, |m| {
                shutdown::quit_all(m, &mut h);
                Some(())
            }),
            // (the build number always scans from the game's verstr.dat)
            "4ff57" => common::run(&mut m, |m| shutdown::quit(m, &mut h, hex(op[1]), 0)),
            op => panic!("{ctx}: op {op}"),
        };
        if op[0] == "4ff57" {
            if let Ok(f) = m.dos.open(INF) {
                m.dos.close(f).unwrap();
                h.log.push("f inf".into());
            }
        }
        let out = match (r, m.exit_code) {
            (_, Some(c)) => format!("exit {c}"),
            (Some(()), None) => "ok".into(),
            (None, None) => "fault".into(),
        };
        assert_eq!(out, p[2], "{ctx}: {:?}", h.log);
        assert_eq!(logged(&h.log), p[3], "log, {ctx}: {:?}", h.log);
        let got = blocks(&m);
        if got != p[4] {
            let diff: Vec<String> = got
                .split(' ')
                .zip(p[4].split(' '))
                .enumerate()
                .filter(|(_, (a, b))| a != b)
                .map(|(i, _)| format!("{:x}", i * 0x10_0000))
                .collect();
            if let Ok(to) = std::env::var("SHUTDOWN_DUMP") {
                std::fs::write(format!("{to}.{k}"), &m.mem[..]).unwrap();
            }
            panic!("memory blocks {diff:?} differ, {ctx}");
        }
        n += 1;
    }
    assert!(n > 0);
}
