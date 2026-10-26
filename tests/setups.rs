//! The game's set-ups 4ED36 calls, each alone on main's session after
//! 4ED36 with its inputs planted, against the original
//! (harness/gen_setups.py).
use daggerfall::archive::ArchiveHooks;
use daggerfall::config::ConfigHooks;
use daggerfall::controls::ControlsHooks;
use daggerfall::exe::Image;
use daggerfall::gameinit::{self, GameInitHooks};
use daggerfall::machine::Machine;
use daggerfall::setups;
use daggerfall::texture::TexHooks;
use daggerfall::xninit::{self, Regs, XnHooks};
mod common;
use common::{fnv, hex};

#[derive(Default)]
struct Rec {
    log: Vec<String>,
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
    fn mouse_get(&mut self, m: &mut Machine, x: u32, y: u32) {
        xninit::mouse_get(self, m, Regs { ebx: 0x26, ecx: 0x17_5040, ..Regs::default() }, x, y);
    }
    fn mouse_set(&mut self, m: &mut Machine, x: u32, y: u32) {
        xninit::mouse_sensitivity(self, m, x, y);
    }
}

impl GameInitHooks for Rec {
    fn game_call(&mut self, m: &mut Machine, addr: u32, eax: u32) -> u32 {
        match addr {
            0xC_E8B2 => {
                common::log(m, &mut self.log, format!("c ce8b2 {:x}", self.pit));
                self.pit
            }
            0x6_8A1D => {
                common::log(m, &mut self.log, "c 68a1d 1".into());
                1
            }
            _ => {
                common::log(m, &mut self.log, format!("c {addr:x}"));
                eax
            }
        }
    }
    fn driver(&mut self, m: &mut Machine, target: u32, eax: u32) -> bool {
        common::log(m, &mut self.log, format!("d {target:x} {eax:x}"));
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

/// The generator's session: main's steps, then 4ED36 once.
fn session(img: &Image) -> Machine {
    let b = daggerfall::boot::boot(img, &["Z.CFG"], &["PATH=C:\\"]).unwrap();
    let mut m = b.m;
    let name = m.r32(b.argv + 4);
    daggerfall::config::load(&mut m, &mut Cfg, name).expect("Z.CFG");
    gameinit::set_clip(&mut m, 0, 0, 0x13F, 199);
    xninit::init(&mut Rec::default(), &mut m, 0, 0).expect("4FDB8");
    m.w32(0x46C, 0x1234_5678);
    let mut h = Rec { pit: 0x1234, ..Rec::default() };
    gameinit::init(&mut h, &mut m).expect("4ED36");
    m
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

const SKIP: [(usize, usize); 2] = [(0x1B_5000, 0x1B_6000), (0x3E_0000, 0x40_0000)];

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

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut n = 0;
    for (k, line) in common::vectors("setups.txt").lines().enumerate() {
        let p: Vec<&str> = line.split(" | ").collect();
        let mut m = session(&img);
        if p[2] != "-" {
            for w in p[2].split(' ') {
                let (a, b) = w.split_once(':').unwrap();
                let b = unhex(b);
                let a = hex(a) as usize;
                m.mem[a..a + b.len()].copy_from_slice(&b);
            }
        }
        if p[3] != "-" {
            for f in p[3].split(' ') {
                let (name, data) = f.split_once('=').unwrap();
                let fd = m.dos.create(&format!("c:\\dagger\\arena2\\{name}")).unwrap();
                m.dos.write(fd, &unhex(data)).unwrap();
                m.dos.close(fd).unwrap();
            }
        }
        let mut h = Rec { pit: hex(p[4]), ..Rec::default() };
        let eax = hex(p[1]);
        let ctx = format!("case {k}: {}", &line[..line.len().min(160)]);
        let r = common::run(&mut m, |m| match p[0] {
            "popup" => {
                setups::select_popup(m, eax);
                Some(())
            }
            "casts" => setups::casts(&mut h, m),
            "flats" => setups::flats(&mut h, m),
            "magic" => setups::magic_def(m),
            "savedir" => setups::save_dir(m),
            "dungeons" => setups::dungeon_classes(m),
            "timer" => {
                setups::timer_start(&mut h, m);
                Some(())
            }
            "bob" => {
                setups::bob_phase(m);
                Some(())
            }
            "colours" => {
                setups::colours(m);
                Some(())
            }
            "sky" => setups::sky(&mut h, m),
            "pointer" => setups::pointer(&mut h, m),
            x => panic!("routine {x}"),
        });
        let out = match (r, m.exit_code) {
            (_, Some(c)) => format!("exit {c}"),
            (Some(_), None) => "ok".into(),
            (None, None) if m.latched() => "fault".into(),
            (None, None) => "none".into(),
        };
        assert_eq!(out, p[5], "{ctx}: {:?}", h.log);
        let lg = format!("{} {:08x}", h.log.len(), fnv(h.log.join("\n").as_bytes()));
        assert_eq!(lg, p[6], "log, {ctx}: {:?}", h.log);
        if blocks(&m) != p[7] {
            if let Ok(to) = std::env::var("SETUPS_DUMP") {
                std::fs::write(to, &m.mem[..0x200_0000]).unwrap();
            }
        }
        assert_eq!(blocks(&m), p[7], "memory, {ctx}");
        n += 1;
    }
    assert!(n > 0);
}
