//! init.c's start-up 4ED36 against the original (harness/gen_gameinit.py):
//! the session main builds before it (Z.CFG 827C3, the clip window 5A661,
//! XnGine's init 4FDB8) on both sides, then 4ED36 whole, compared as all of
//! memory in 1 MB blocks and the log of what it reached by address.
use daggerfall::archive::ArchiveHooks;
use daggerfall::config::ConfigHooks;
use daggerfall::controls::ControlsHooks;
use daggerfall::exe::Image;
use daggerfall::gameinit::{self, GameInitHooks};
use daggerfall::machine::Machine;
use daggerfall::texture::TexHooks;
use daggerfall::xninit::{self, Regs, XnHooks};
mod common;
use common::{fnv, hex};

#[derive(Default)]
struct Rec {
    log: Vec<String>,
    sound: u32,
    carry: bool,
    /// XnGine's PIT count CE8B2 answers (7E066's timer start).
    pit: u32,
}

impl ArchiveHooks for Rec {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        common::log(m, &mut self.log, format!("box {msg:x}"));
    }
}

impl XnHooks for Rec {
    fn wait(&mut self, m: &mut Machine, ticks: u32) {
        common::log(m, &mut self.log, format!("w {ticks:x}"));
        let t = m.r32(0x46C);
        m.w32(0x46C, t.wrapping_add(ticks));
    }
    fn call(&mut self, m: &mut Machine, addr: u32, _eax: u32) -> u32 {
        common::log(m, &mut self.log, format!("t {addr:x}"));
        0
    }
}

impl TexHooks for Rec {
    fn call(&mut self, m: &mut Machine, addr: u32) {
        common::log(m, &mut self.log, format!("t {addr:x}"));
    }
}

impl ControlsHooks for Rec {
    // CE8A0 as 4ED36 calls it: its EBX/ECX are still the checked memcpy's
    // 26h and "init.c" (Watcom calls keep them), which the mouse model leaves
    fn mouse_get(&mut self, m: &mut Machine, x: u32, y: u32) {
        xninit::mouse_get(self, m, Regs { ebx: 0x26, ecx: 0x17_5040, ..Regs::default() }, x, y);
    }
    fn mouse_set(&mut self, m: &mut Machine, x: u32, y: u32) {
        xninit::mouse_sensitivity(self, m, x, y);
    }
}

impl GameInitHooks for Rec {
    fn game_call(&mut self, m: &mut Machine, addr: u32, eax: u32) -> u32 {
        let line = match addr {
            // the sound start-up's and the PIT read's lines carry their answers
            0x6_8A1D => format!("c {addr:x} {:x}", self.sound),
            0xC_E8B2 => format!("c {addr:x} {:x}", self.pit),
            _ => format!("c {addr:x}"),
        };
        common::log(m, &mut self.log, line);
        match addr {
            0x6_8A1D => self.sound,
            0xC_E8B2 => self.pit,
            _ => eax,
        }
    }
    fn driver(&mut self, m: &mut Machine, target: u32, eax: u32) -> bool {
        common::log(m, &mut self.log, format!("d {target:x} {eax:x}"));
        self.carry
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

/// The session the generator builds before 4ED36.
pub fn session(img: &Image) -> Machine {
    let b = daggerfall::boot::boot(img, &["Z.CFG"], &["PATH=C:\\"]).unwrap();
    let mut m = b.m;
    let name = m.r32(b.argv + 4);
    daggerfall::config::load(&mut m, &mut Cfg, name).expect("Z.CFG");
    gameinit::set_clip(&mut m, 0, 0, 0x13F, 199);
    xninit::init(&mut Rec::default(), &mut m, 0, 0).expect("4FDB8");
    m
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

fn outcome<T>(m: &Machine, r: &Option<T>) -> String {
    match (r, m.exit_code) {
        (Some(_), None) => "ok".into(),
        (_, Some(c)) => format!("exit {c}"),
        (None, None) if m.latched() => "fault".into(),
        (None, None) => "none".into(),
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut n = 0;
    for (k, line) in common::vectors("gameinit.txt").lines().enumerate() {
        let p: Vec<&str> = line.split(" | ").collect();
        // a fresh session per case (no state carried between cases)
        let mut m = session(&img);
        plant(&mut m, p[1]);
        let a: Vec<&str> = p[2].split(' ').collect();
        let mut h = Rec { sound: hex(a[0]), carry: a[1] == "1", pit: hex(a[3]), ..Rec::default() };
        if a[2] == "1" {
            // dagger.grd under the hard-disk root, as the generator makes it
            let f = m.dos.create("c:\\dagger\\arena2\\dagger.grd").unwrap();
            m.dos.write(f, b"grd").unwrap();
            m.dos.close(f).unwrap();
        }
        let ctx = format!("case {k}: {}", &line[..line.len().min(160)]);
        let r = common::run(&mut m, |m| gameinit::init(&mut h, m));
        // the game's rumor.dat, which 4ED36 removes, still there
        if let Ok(f) = m.dos.open("c:\\dagger\\arena2\\rumor.dat") {
            m.dos.close(f).unwrap();
            h.log.push("f rumor".into());
        }
        if p[3] == "hang" || p[3] == "garbage" {
            assert!(r.is_none(), "{ctx}: the original stopped ({})", p[3]);
            n += 1;
            continue;
        }
        assert_eq!(outcome(&m, &r), p[3], "{ctx}: {:?}", &h.log[h.log.len().saturating_sub(6)..]);
        assert_eq!(logged(&h.log), p[4], "log, {ctx}: {:?}", h.log);
        let got = blocks(&m);
        if got != p[5] {
            if let Ok(to) = std::env::var("GAMEINIT_DUMP") {
                std::fs::write(format!("{to}.{k}"), &m.mem[..]).unwrap();
            }
            let diff: Vec<String> = got
                .split(' ')
                .zip(p[5].split(' '))
                .enumerate()
                .filter(|(_, (a, b))| a != b)
                .map(|(i, _)| format!("{:x}", i * 0x10_0000))
                .collect();
            panic!("memory blocks {diff:?} differ, {ctx}");
        }
        n += 1;
    }
    assert!(n > 0);
}
