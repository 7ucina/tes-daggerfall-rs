//! objlib.c's sample cache (src/samples.rs: 85A51, 85BB2) and sound.c's
//! wrappers that play a sample by id (src/sound.rs: 69938, 6998C, 699D8,
//! 69A62, 69AB8) against the original (harness/gen_sfxcache.py), op by op
//! over one session per run: the result, the SOS and DPMI calls, DGROUP
//! and the cached data. The cache's allocations go to the ported heap.
use daggerfall::archive::{self, ArchiveHooks};
use daggerfall::damage::ScreenHooks;
use daggerfall::machine::Machine;
use daggerfall::samples::{self, SampleHooks};
use daggerfall::{heap, sound};
mod common;
use common::{fnv, hex};

#[derive(Default)]
struct Sfx {
    log: Vec<String>,
    handle: u32,
}

impl ArchiveHooks for Sfx {
    fn error(&mut self, _: &mut Machine, msg: u32) {
        self.log.push(format!("error {msg:x}"));
    }
}

impl SampleHooks for Sfx {
    fn alloc(&mut self, m: &mut Machine, size: u32, file: u32, line: u32) -> u32 {
        heap::alloc(m, size, file, line)
    }
    fn free(&mut self, m: &mut Machine, ptr: u32, file: u32, line: u32) {
        heap::release(m, ptr, file, line);
    }
    fn lock(&mut self, _: &mut Machine, unlock: bool, ptr: u32, size: u32) {
        self.log.push(format!("{} {ptr:x} {size:x}", if unlock { "unlock" } else { "lock" }));
    }
}

impl ScreenHooks for Sfx {
    fn screen(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let a = |n: usize| args[..n].iter().map(|v| format!("{v:x}")).collect::<Vec<_>>().join(" ");
        match addr {
            0x8_5A51 => samples::sample(m, self, args[0]).unwrap(),
            0xA_2460 => {
                self.log.push(format!("done {} 0", a(2)));
                0
            }
            0xA_2504 => {
                self.handle += 1;
                self.log.push(format!("start {} {:x}", a(2), self.handle));
                self.handle
            }
            0xA_2687 => {
                self.log.push(format!("stop {}", a(2)));
                0
            }
            0xA_20BF => {
                self.log.push(format!("pan {}", a(3)));
                0
            }
            0xA_1ED5 => {
                self.log.push(format!("vol {}", a(3)));
                0
            }
            _ => panic!("unexpected call {addr:x}"),
        }
    }
}

const NAME: u32 = 0x30_0F00;
const CHANNELS: u32 = 0x1A_3AE8;
const CAMERA: u32 = 0x30_0000;
const SETTINGS: u32 = 0x30_0100;
const OPTIONS: u32 = 0x30_0180;
const SLOTS: u32 = 0x1A_842C;
const HELD: u32 = 0x1A_9434;

fn setup(m: &mut Machine, line: &str) {
    m.mem[NAME as usize..NAME as usize + 18].copy_from_slice(b"ARENA2\\DAGGER.SND\0");
    let h = archive::open(m, NAME, 0, false).unwrap();
    m.w32(0x1A_9448, h);
    m.w8(0x1A_3F5D, 1);
    for (a, v) in [
        (0x18_DD5C, 0xE016),
        (0x18_DD54, 0xA009),
        (0x18_DD60, 1),
        (0x19_5AA4, CAMERA),
        (0x19_5BF8, SETTINGS),
        (0x19_5BEC, OPTIONS),
        (0x1A_3F2C, 0x400),
        (CAMERA + 7, 0x1000),
        (CAMERA + 0xB, 0x40),
        (CAMERA + 0xF, 0x2000),
        (0x19_59AC, 0x100),
    ] {
        m.w32(a, v);
    }
    m.w16(SETTINGS + 2, 0x7F);
    for w in line.split(" | ").nth(1).unwrap().split(' ') {
        let (a, v) = w.split_once(':').unwrap();
        m.w32(hex(a), hex(v));
    }
    for ch in 0..4 {
        m.w32(CHANNELS + 0x10C * ch + 0xF0, 0x1234_5678);
    }
}

fn cached(m: &Machine) -> u32 {
    let mut b = Vec::new();
    for i in 0..0x100u32 {
        let data = m.r32(0x1A_8438 + 0x10 * i);
        if data != 0 {
            let n = m.r32(0x1A_8434 + 0x10 * i);
            b.extend_from_slice(&m.mem[data as usize..(data + n) as usize]);
        }
    }
    fnv(&b)
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m: Option<Machine> = None;
    let mut h = Sfx::default();
    let mut ops = 0;
    for line in common::vectors("sfxcache.txt").lines() {
        if line.starts_with("run ") {
            let mut fresh = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
            setup(&mut fresh, line);
            m = Some(fresh);
            h = Sfx { log: Vec::new(), handle: 0x10 };
            continue;
        }
        let m = m.as_mut().unwrap();
        let p: Vec<&str> = line.split(" | ").collect();
        let op: Vec<&str> = p[0].split(' ').collect();
        let args: Vec<u32> = op[1..].iter().map(|s| hex(s)).collect();
        m.w32(0x19_59AC, hex(p[1]));
        h.log.clear();
        let res = match op[0] {
            "get" => samples::sample(m, &mut h, args[0]).unwrap(),
            "play" => sound::play_sound(m, &mut h, args[0], args[1], args[2]).unwrap(),
            "plain" => sound::play_sound_plain(m, &mut h, args[0]),
            "at" => sound::play_sound_at(m, &mut h, args[0], args[1], args[2], args[3], args[4]).unwrap(),
            "held" => sound::play_sound_kept(m, &mut h, args[0], args[1], true).unwrap(),
            "forced" => sound::play_sound_kept(m, &mut h, args[0], args[1], false).unwrap(),
            // the aimed ops after each run (gen_sfxcache): the trim from a
            // set total held; a hit only in slot 255 (slot K's entry moved)
            "trim" => {
                m.w32(HELD, args[0]);
                samples::trim(m, &mut h);
                0
            }
            "slot255" => {
                let from = SLOTS + 0x10 * args[0];
                let entry = m.mem[from as usize..from as usize + 0x10].to_vec();
                let to = (SLOTS + 0x10 * 0xFF) as usize;
                m.mem[to..to + 0x10].copy_from_slice(&entry);
                m.w32(from + 4, 0xFFFF_FFFF);
                samples::sample(m, &mut h, args[1]).unwrap()
            }
            o => panic!("{o}"),
        };
        let at = format!("op {ops}: {}", p[0]);
        assert_eq!(format!("{res:x}"), p[2], "{at}: result");
        assert_eq!(h.log.join(","), if p[3] == "-" { "" } else { p[3] }, "{at}: calls");
        assert_eq!(format!("{:08x}", fnv(&m.mem[0x17_0000..0x1B_4000])), p[4], "{at}: DGROUP");
        assert_eq!(format!("{:08x}", cached(m)), p[5], "{at}: cached data");
        ops += 1;
    }
    assert_eq!(ops, 912);
}
