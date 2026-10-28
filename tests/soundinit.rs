//! sound.c's start-up 68A1D and shut-down 68B1B (src/soundinit.rs: with
//! HMISET.CFG, sosez's init and shut-down, SOS's timer set-up and the
//! game's 140 Hz slot) against the original (harness/gen_soundinit.py):
//! the result and the sound words and timer arrays after each, and a song
//! played through the ported sequencer and OPL3 driver at the PIT's real
//! rate - its OPL writes per 500 interrupts and the 140 Hz count.
//!
//! The drivers' own loading stays by address (soundinit.rs's notes):
//! here 9EC82 does what it leaves for SOS - device slot 0 with its
//! channel records, the driver's init - and 9FEE5 hands the bank to the
//! ported driver, as the Engine's (engineaudio.rs).
use daggerfall::archive::ArchiveHooks;
use daggerfall::boot::boot;
use daggerfall::damage::ScreenHooks;
use daggerfall::exe::Image;
use daggerfall::machine::Machine;
use daggerfall::opl3drv::Opl3Driver;
use daggerfall::sos::{self, SosHooks};
use daggerfall::sosez::EzHooks;
use daggerfall::{clib, disk, heap, sosez, soundinit};
mod common;
use common::fnv;

const NAME: u32 = 0x30_0000;
const FILES_AREA: u32 = 0x36_0000;
const DIRS_AREA: u32 = 0x36_8000;
const FRAME: u32 = 0x3F_0000 - 0xEC;

struct Snd {
    driver: Opl3Driver,
    /// The by-address calls (gen_soundinit's BYADDR), ADDR:EAX.
    log: Vec<String>,
    banks: Vec<Vec<u8>>,
    writes: usize,
    odd: Vec<String>,
    /// The case's missing file (gen_soundinit's FAIL): nodrv fails 9EC82,
    /// digdrv 9F4DE.
    fail: String,
}

impl SosHooks for Snd {
    fn send(&mut self, _: &mut Machine, _: u32, msg: [u8; 3], _: u32) {
        self.driver.send(msg);
    }
    fn alloc(&mut self, m: &mut Machine, size: u32) -> u32 {
        heap::checked_malloc(m, size)
    }
    fn free(&mut self, m: &mut Machine, ptr: u32, _: u32) {
        heap::checked_free(m, ptr);
    }
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        note(&mut self.log, addr, args);
        match addr {
            // the MIDI driver into device slot 0 (as engineaudio.rs)
            // HMIMDRV.386 missing: 9EC82 has set device slot 0's ID and
            // fails at the driver's open (its clib state as sopen leaves it)
            0x9_EC82 if self.fail == "nodrv" => {
                m.w32(sos::DEVICES, m.r32(args[0]));
                failed_open(m, b"HMIMDRV.386");
                1
            }
            // HMIDRV.386 missing: 9F4DE fails at its open
            0x9_F4DE if self.fail == "digdrv" => {
                failed_open(m, b"HMIDRV.386");
                1
            }
            0x9_EC82 => {
                // the driver's image first: a DPMI block of 38B0h
                let _ = heap::dpmi_alloc(m, 0x38B0);
                let id = m.r32(args[0]);
                let n = m.r32(0x16_3D48u32.wrapping_add(id.wrapping_mul(4)));
                let recs = heap::checked_malloc(m, n.wrapping_mul(0x24).wrapping_add(1));
                m.w32(sos::DEVICES, id);
                m.w32(sos::DEVICES + 4, recs);
                m.w8(sos::DEVICES - 3, m.r8(sos::DEVICES - 3) | 1);
                m.w32(args[1], 0);
                self.driver.init();
                sos::channels(m, self, 0, id);
                0
            }
            0x9_FEE5 => {
                let b = self.banks.remove(0);
                self.driver.set_bank(b);
                0
            }
            // the MIDI driver's unload: its channel records freed (A117E,
            // as the original's from A602F), its device slot let go
            0x9_F253 => {
                let slot = sos::DEVICES.wrapping_add(args[0].wrapping_mul(sos::DEVICE));
                if m.r32(slot) != 0 {
                    let recs = m.r32(slot + 4);
                    heap::checked_free(m, recs);
                }
                m.w32(sos::DEVICES.wrapping_add(args[0].wrapping_mul(sos::DEVICE)), 0);
                0
            }
            soundinit::GAME_TICK => {
                soundinit::game_tick(m);
                0
            }
            0xA_2857 => sos::stop(m, self, args[0]),
            0x9_E8FF | 0x9_E9C2 | 0x9_F9A7 | 0x9_EC0A | 0x9_E95B | 0xA_3C53 | 0xA_3C99 | 0xA_3D54
            | 0xA_3D80 | 0xA_3DAC | 0x9_94F0 | 0x9_957D | 0x9_E8BB => 0,
            _ => {
                self.odd.push(format!("{addr:x}"));
                0
            }
        }
    }
}

impl ArchiveHooks for Snd {
    fn error(&mut self, _: &mut Machine, msg: u32) {
        self.odd.push(format!("archive error {msg:x}"));
    }
}

impl EzHooks for Snd {
    fn game_alloc(&mut self, m: &mut Machine, size: u32, file: u32, line: u32) -> u32 {
        heap::alloc(m, size, file, line)
    }
    fn game_free(&mut self, m: &mut Machine, ptr: u32, file: u32, line: u32) {
        heap::release(m, ptr, file, line);
    }
}

impl ScreenHooks for Snd {
    fn screen(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        note(&mut self.log, addr, args);
        match addr {
            0xA_2857 => sos::stop(m, self, args[0]),
            0xA_0517 => sos::unload(m, self, args[0]),
            0xA_0024 => {
                heap::release(m, args[0], args[1], args[2]);
                0
            }
            0xA_277F | 0x9_957D | 0xA_2687 => 0,
            _ => {
                self.odd.push(format!("screen {addr:x}"));
                0
            }
        }
    }
}

/// A driver's open of a file the case removed: errno as the original's
/// failed open leaves it.
fn failed_open(m: &mut Machine, name: &[u8]) {
    put(m, NAME, name);
    assert_eq!(clib::open(m, NAME, 0x200, 0), 0xFFFF_FFFF);
}

const BYADDR: [u32; 16] = [
    0x9_E8FF, 0x9_E9C2, 0x9_EC82, 0x9_F4DE, 0x9_FEE5, 0x9_F9A7, 0x9_F253, 0x9_EC0A, 0x9_E95B, 0xA_3C53, 0xA_3C99, 0xA_3DAC,
    0xA_3D54, 0xA_3D80, 0x9_94F0, 0x9_957D,
];
/// Those taking no register argument: EAX at their entry is whatever the
/// caller left, so only the address is compared.
const NO_EAX: [u32; 6] = [0xA_3C99, 0xA_3D54, 0xA_3D80, 0xA_3DAC, 0x9_E95B, 0x9_EC0A];

fn note(log: &mut Vec<String>, addr: u32, args: &[u32]) {
    if BYADDR.contains(&addr) {
        let eax = args.first().copied().unwrap_or(0);
        log.push(if NO_EAX.contains(&addr) {
            format!("{addr:x}")
        } else if addr == 0x9_F9A7 {
            // a driver's unload: its two flags too
            format!("{addr:x}:{eax:x}:{:x}:{:x}", args[1], args[2])
        } else {
            format!("{addr:x}:{eax:x}")
        });
    }
}

/// The generator's log with NO_EAX's EAX dropped.
fn want_log(s: &str) -> String {
    if s == "-" {
        return String::new();
    }
    s.split(' ')
        .map(|c| {
            let a = u32::from_str_radix(c.split(':').next().unwrap(), 16).unwrap();
            if NO_EAX.contains(&a) { format!("{a:x}") } else { c.to_string() }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn dgroup(m: &Machine) -> String {
    // gen_soundinit's MASKED: the start-up stack's residue and the
    // drivers' own loading's state (by address here)
    let mut d = m.mem[0x17_0000..0x1B_6000].to_vec();
    for (lo, hi) in [(0x18_8A98, 0x18_8AA8), (0x18_93E0, 0x18_9410), (0x18_D14C, 0x18_D150), (0x18_DD70, 0x18_DD78), (0x18_B400, 0x18_B5B4), (0x18_B740, 0x18_C200), (0x1B_53D8, 0x1B_5520)] {
        d[lo - 0x17_0000..hi - 0x17_0000].fill(0);
    }
    format!("{:08x}", fnv(&d))
}

fn words(m: &Machine) -> String {
    let w = [(0x1A_3F5D, 1), (0x1A_3F5E, 1), (0x1A_3F3C, 4), (0x18_DC3C, 4), (0x18_DC64, 4), (0x18_DC7C, 4),
             (0x18_DD54, 4), (0x18_DD5C, 4), (0x18_C038, 4), (0x18_B418, 1), (0x18_B41C, 1), (0x18_DD48, 4),
             (0x18_DD44, 4)];
    let mut s: Vec<String> = w
        .iter()
        .map(|&(a, n)| if n == 1 { format!("{:02x}", m.r8(a)) } else { format!("{:08x}", m.r32(a)) })
        .collect();
    s.push(format!("{:08x}", fnv(&m.mem[0x18_B5B4..0x18_B5B4 + 0x18C])));
    // archive.c's tables, DIRS..NAMES (68B1B closes MIDI.BSA)
    s.push(format!("{:08x}", fnv(&m.mem[0x19_62B4..0x19_6354])));
    s.join(" ")
}

fn cfg(midi: &str, sections: bool, digital: &str) -> Vec<u8> {
    let mut s = format!(
        "\r\n[DIGITAL]\r\nDeviceName  = None\r\nDeviceIRQ   = 7\r\nDeviceDMA   = 1\r\nDevicePort  = 0x220\r\nDeviceID    = {digital}\r\n\r\n",
    );
    if sections {
        s += &format!("[MIDI]\r\nDeviceName  = FM\r\nDevicePort  = 0x388\r\nDeviceID    = {midi}\r\n");
    }
    s.into_bytes()
}

fn put(m: &mut Machine, at: u32, s: &[u8]) {
    for (i, &b) in s.iter().chain([0u8].iter()).enumerate() {
        m.w8(at + i as u32, b);
    }
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let dir = Image::path().parent().unwrap().to_path_buf();
    let mut cases = 0;
    for line in common::vectors("soundinit.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = p[0].split(' ').collect();
        let (midi, song) = (head[1], head[2]);
        // a failing case: the device, then the file missing
        let (midi, fail) = midi.split_once('/').unwrap_or((midi, ""));
        let mut m = boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
        // disk.c's tables holding MIDI.BSA (gen_soundinit's disk())
        put(&mut m, 0x19_17E4, b"c:\\dagger\\arena2\\");
        put(&mut m, 0x19_1834, b"d:\\dagger\\arena2\\");
        m.mem[FILES_AREA as usize..FILES_AREA as usize + 0x8000].fill(0);
        m.mem[DIRS_AREA as usize..DIRS_AREA as usize + 0x1000].fill(0);
        for (a, v) in [(0x1A_49FC, DIRS_AREA), (0x1A_49F8, DIRS_AREA), (0x1A_49F4, FILES_AREA), (0x1A_4A00, FILES_AREA), (0x1A_4A08, 0)] {
            m.w32(a, v);
        }
        put(&mut m, NAME, b"MIDI.BSA");
        disk::add_file(&mut m, NAME);
        if midi == "nofile" {
            let _ = m.dos.remove("HMISET.CFG");
        } else {
            let h = m.dos.create("HMISET.CFG").unwrap();
            m.dos.write(h, &cfg(midi, midi != "nomidi", if fail == "digdrv" { "0xe016" } else { "-1" })).unwrap();
            m.dos.close(h).unwrap();
        }
        match fail {
            "nomel" => m.dos.remove("MELODIC.BNK").unwrap(),
            "nodrum" => m.dos.remove("DRUM.BNK").unwrap(),
            "nodrv" => m.dos.remove("HMIMDRV.386").unwrap(),
            "digdrv" => m.dos.remove("HMIDRV.386").unwrap(),
            _ => {}
        }
        let read = |n: &str| std::fs::read(dir.join(n)).unwrap();
        let mut s = Snd {
            driver: Opl3Driver::from_file(&read("HMIMDRV.386")).unwrap(),
            banks: vec![read("MELODIC.BNK"), read("DRUM.BNK")],
            writes: 0,
            log: Vec::new(),
            odd: Vec::new(),
            fail: fail.to_string(),
        };
        let res = common::run(&mut m, |m| soundinit::start(m, &mut s, FRAME)).expect("68A1D");
        assert_eq!(format!("{res:x}"), p[1], "68A1D, case {}", p[0]);
        assert_eq!(s.log.join(" "), want_log(p[6]), "68A1D's calls, case {}", p[0]);
        assert_eq!(format!("{} {}", words(&m), dgroup(&m)), p[2], "after 68A1D, case {}", p[0]);
        s.log.clear();
        if p[3] != "-" {
            put(&mut m, NAME, song.as_bytes());
            let hd = sosez::load_song(&mut m, &mut s, NAME).expect("11870");
            sos::start(&mut m, &mut s, hd);
            s.writes = s.driver.writes.len();
            s.log.clear();
            let mut blocks = Vec::new();
            for _ in 0..4 {
                for _ in 0..500 {
                    sos::irq(&mut m, &mut s);
                }
                let w: Vec<u8> = s.driver.writes[s.writes..]
                    .iter()
                    .flat_map(|&(port, v)| {
                        let [x, y] = (0x388 + port as u16).to_le_bytes();
                        [x, y, v]
                    })
                    .collect();
                blocks.push(format!("{:x}:{:08x}", w.len() / 3, fnv(&w)));
                s.writes = s.driver.writes.len();
            }
            // A002h is HMIMDRV.386's OPL2 driver, which isn't ported
            // (src/opl3drv.rs is its OPL3 one): its stream isn't compared
            if midi != "0xa002" {
                assert_eq!(blocks.join(" "), p[3], "OPL writes, case {}", p[0]);
            }
            assert_eq!(format!("{:x}", m.r32(0x1A_3F40)), p[4], "140 Hz ticks, case {}", p[0]);
        }
        s.log.clear();
        common::run(&mut m, |m| {
            soundinit::stop(m, &mut s);
            Some(())
        });
        assert_eq!(s.log.join(" "), want_log(p[7]), "68B1B's calls, case {}", p[0]);
        // DGROUP isn't compared after 68B1B: the drivers' unloading (by
        // address) frees their memory, which the free list records
        let want = p[5].rsplit_once(' ').unwrap().0;
        assert_eq!(words(&m), want, "after 68B1B, case {}", p[0]);
        assert!(s.odd.is_empty(), "unexpected calls {:?}, case {}", s.odd, p[0]);
        cases += 1;
    }
    assert!(cases > 0);
}
