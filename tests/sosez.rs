//! sound.c's music (src/sound.rs 6974E, 697E3, 698EC, 698AF) over the
//! ported glue and library: 11870 (src/sosez.rs), SOS's start, stop,
//! unload, done and volumes (src/sos.rs), against the original op by op
//! (harness/gen_sosez.py): the messages to the driver, the allocations
//! (answered from the record, sizes checked), the frees and the state.
use daggerfall::archive::ArchiveHooks;
use daggerfall::damage::ScreenHooks;
use daggerfall::machine::Machine;
use daggerfall::sos::{self, SosHooks};
use daggerfall::{sosez, sound};
mod common;
use common::{fnv, hex};

const NAME: u32 = 0x30_0000;
/// The held records' group: an empty one.
const HOLD: u32 = 0x30_0100;

#[derive(Default)]
struct Ez {
    msgs: Vec<u8>,
    nmsgs: u32,
    /// (size, result), consumed in order
    allocs: Vec<(u32, u32)>,
    took: Vec<String>,
    frees: Vec<String>,
    odd: Vec<String>,
}

impl Ez {
    fn take(&mut self, size: u32) -> u32 {
        let (want, at) = if self.allocs.is_empty() { (u32::MAX, 0) } else { self.allocs.remove(0) };
        self.took.push(format!("{size:x}:{at:x}"));
        assert_eq!(size, want, "allocation size");
        at
    }
}

impl SosHooks for Ez {
    fn send(&mut self, _: &mut Machine, _: u32, msg: [u8; 3], len: u32) {
        self.msgs.extend_from_slice(&msg);
        self.msgs.push(len as u8);
        self.nmsgs += 1;
    }
    fn alloc(&mut self, _: &mut Machine, size: u32) -> u32 {
        self.take(size)
    }
    /// A5FED: DPMI's unlock with the size, then A117E's free.
    fn free(&mut self, _: &mut Machine, ptr: u32, size: u32) {
        self.frees.push(format!("u{ptr:x}:{size:x}"));
        self.frees.push(format!("{ptr:x}"));
    }
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            0xA_2857 => sos::stop(m, self, args[0]),
            0xA_1A2B => sos::song_volume(m, self, args[0], args[1]),
            // the PIT, the PIC's mask, the BIOS chain, DPMI's lock
            0xA_3C53 | 0xA_3D54 | 0xA_3D80 | 0x9_E8BB | 0x9_94F0 => 0,
            _ => {
                self.odd.push(format!("{addr:x}"));
                0
            }
        }
    }
}

impl ArchiveHooks for Ez {
    fn error(&mut self, _: &mut Machine, msg: u32) {
        self.odd.push(format!("archive error {msg:x}"));
    }
}

impl sosez::EzHooks for Ez {
    fn game_alloc(&mut self, _: &mut Machine, size: u32, _: u32, _: u32) -> u32 {
        self.take(size)
    }
    fn game_free(&mut self, _: &mut Machine, ptr: u32, _: u32, _: u32) {
        self.frees.push(format!("{ptr:x}"));
    }
}

impl ScreenHooks for Ez {
    fn screen(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            0x6_97E3 => {
                sound::stop_music(m, self);
                0
            }
            0x1_1870 => sosez::load_song(m, self, args[0]).expect("MIDI.BSA has the song"),
            0xA_27A0 => sos::start(m, self, args[0]),
            0xA_2857 => sos::stop(m, self, args[0]),
            0xA_0517 => sos::unload(m, self, args[0]),
            0xA_2941 => sos::done(m, args[0]),
            0xA_1D3C => {
                sos::master_volume(m, self, args[0]);
                0
            }
            0xA_0024 => {
                self.frees.push(format!("{:x}", args[0]));
                0
            }
            // A277F (the buffer's size, for the lock) and DPMI's lock and
            // unlock: nothing the music reads
            0xA_277F | 0x9_94F0 | 0x9_957D => 0,
            _ => {
                self.odd.push(format!("{addr:x}"));
                0
            }
        }
    }
}

/// The generator's state digest.
fn state(m: &Machine) -> u32 {
    let mut b = m.mem[0x18_B5B4..0x18_B5B4 + 0x18C].to_vec();
    b.extend_from_slice(&m.mem[0x18_BAA0..0x18_BAA0 + 0x88]);
    b.extend_from_slice(&m.mem[0x18_BA9C..0x18_BA9C + 4]);
    let chan = m.r32(0x18_C03C) as usize;
    b.extend_from_slice(&m.mem[chan..chan + m.mem[chan] as usize * 0x24 + 1]);
    for (a, n) in [(0x18_DC34, 4), (0x1A_3F30, 4), (0x1A_3F48, 8), (0x1A_3F5D, 1), (0x1A_3F50, 13)] {
        b.extend_from_slice(&m.mem[a..a + n]);
    }
    let buf = m.r32(0x1A_3F48);
    let slot = m.r32(0x1A_3F30);
    if buf != 0 && buf != 0x9797_9797 && slot < 32 && m.r32(0x18_BAA0 + 4 * slot) == buf + 0x20 {
        let hdr = buf + 0x20;
        let at = |a: u32, n: u32| m.mem[a as usize..(a + n) as usize].to_vec();
        b.extend(at(hdr, m.r32(0x1A_3F4C) - 0x20));
        b.extend(at(m.r32(hdr + 0xDE), m.r16(hdr + 0xE2) as u32 * 0x12));
        let table = m.r32(hdr + 0xF8);
        b.extend(at(table, m.r8(table) as u32 * 5 + 1));
    }
    if std::env::var_os("SOSEZ_PARTS").is_some() {
        let r = |a: usize, n: usize| fnv(&m.mem[a..a + n]);
        let song = if buf != 0 && buf != 0x9797_9797 { r(buf as usize + 0x20, 0x140) } else { 0 };
        eprintln!("parts timer {:08x} songs {:08x} song {song:08x}", r(0x18_B5B4, 0x18C), r(0x18_BAA0, 0x88));
        for a in [0x18_DC34, 0x1A_3F30, 0x1A_3F48, 0x1A_3F4C, 0x18_BB24] {
            eprintln!("  {a:x}={:x}", m.r32(a));
        }
        if buf != 0 && buf != 0x9797_9797 {
            let s: String = m.mem[buf as usize + 0x20..buf as usize + 0x160].iter().map(|x| format!("{x:02x}")).collect();
            eprintln!("  hdr {s}");
        }
    }
    fnv(&b)
}

/// The start state: device slot 0, its channel records, the timer, the
/// master volume, MIDI.BSA open, music on with MIDI A009h.
fn setup(m: &mut Machine, h: &mut Ez, line: &str) {
    let p: Vec<&str> = line.split(" | ").collect();
    let st: std::collections::HashMap<&str, &str> = p[2].split(' ').map(|f| f.split_once('=').unwrap()).collect();
    let id = hex(st["dev"]);
    m.w32(sos::DEVICES, id);
    m.w32(sos::DEVICES + 4, hex(st["chan"]));
    m.w8(sos::DEVICES - 3, 1);
    m.w32(sos::PIT, hex(st["pit"]));
    m.w8(sos::TIMER_FLAGS, 1);
    for s in p[3].split(',').filter(|s| *s != "-") {
        let f: Vec<u32> = s.split(':').map(hex).collect();
        let i = f[0];
        m.w32(sos::CALLBACKS + i * 4, f[1]);
        m.w32(sos::RATES + i * 4, f[2]);
        m.w32(sos::STEPS + i * 4, f[3]);
        m.w32(sos::ACCS + i * 4, f[4]);
        m.w32(sos::SLOT_SONGS + i * 4, f[5]);
    }
    m.w32(sos::VOLUME, 0x7F);
    sos::channels(m, h, 0, id);
    h.msgs.clear();
    h.nmsgs = 0;
    m.w32(0x18_DC64, 0x800);
    m.mem[NAME as usize..NAME as usize + 16].copy_from_slice(b"ARENA2\\MIDI.BSA\0");
    // the directory where nothing the music uses lies (on the heap it
    // would land on the channel records, which the original's 9EC82
    // allocated before MIDI.BSA's directory)
    let bsa = daggerfall::archive::open(m, NAME, 0x38_0000, false).unwrap();
    assert_eq!(bsa, hex(st["bsa"]), "MIDI.BSA's handle");
    m.w32(sosez::BSA, bsa);
    m.w8(0x1A_3F5D, 1);
    m.w32(0x18_DD54, 0xA009);
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut runs = 0;
    let mut ops = 0;
    let mut m: Option<Machine> = None;
    let mut h = Ez::default();
    for line in common::vectors("sosez.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        if p[0].starts_with("run ") {
            let mut fresh = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
            h = Ez::default();
            setup(&mut fresh, &mut h, line);
            m = Some(fresh);
            runs += 1;
            continue;
        }
        let m = m.as_mut().unwrap();
        h.msgs.clear();
        h.nmsgs = 0;
        h.took.clear();
        h.frees.clear();
        h.allocs = if p[3] == "-" {
            Vec::new()
        } else {
            p[3].split(',').map(|a| a.split_once(':').map(|(s, r)| (hex(s), hex(r))).unwrap()).collect()
        };
        let op: Vec<&str> = p[0].split(' ').collect();
        let mut eax = 0;
        match op[0] {
            "play" => {
                let name = op[1].as_bytes();
                m.mem[NAME as usize + 0x20..NAME as usize + 0x20 + name.len()].copy_from_slice(name);
                m.w8(NAME + 0x20 + name.len() as u32, 0);
                sound::play_music(m, &mut h, NAME + 0x20);
            }
            "irq" => {
                for _ in 0..hex(op[1]) {
                    sos::irq(m, &mut h);
                }
            }
            "stop" => sound::stop_music(m, &mut h),
            "again" => sound::replay_music(m, &mut h),
            "volume" => sound::set_music_volume(m, &mut h, hex(op[1])),
            // the aimed run: SOS's stop and done alone, the records held
            "sstop" => {
                let slot = m.r32(0x1A_3F30);
                eax = sos::stop(m, &mut h, slot);
            }
            "sdone" => eax = sos::done(m, m.r32(0x1A_3F30)),
            "pend" => {
                let song = m.r32(sos::SONGS + 4 * m.r32(0x1A_3F30));
                let notes = m.r32(song + 0xDE);
                let mut i = 0;
                while m.r8(notes + i * 0x12 + 9) != 0xFF {
                    i += 1;
                }
                let ent = notes + i * 0x12;
                m.w32(ent, song);
                let first = m.r32(m.r32(song + 0xE8));
                m.w32(ent + 4, first);
                m.w8(ent + 8, 0xFE);
                m.w8(ent + 9, 0x3C);
                m.w32(ent + 0xA, 0x1_0000);
                m.w32(ent + 0xE, 0);
                let tail = m.r32(song + 0x100);
                if tail == 0 {
                    m.w32(song + 0xFC, ent);
                } else {
                    m.w32(tail + 0xE, ent);
                }
                m.w32(song + 0x100, ent);
            }
            "hold" => {
                let chan = m.r32(0x18_C03C);
                m.w8(HOLD, 0);
                for i in 0..m.r8(chan) as u32 - hex(op[1]) {
                    let rec = chan + 1 + i * 0x24;
                    m.w8(rec + 1, m.r8(rec + 1) | 0x80);
                    m.w32(rec + 0x10, 0);
                    m.w32(rec + 0x20, HOLD);
                }
            }
            // the fifth run: lock()'s steal branch
            "prio" => {
                let chan = m.r32(0x18_C03C);
                for i in 0..m.r8(chan) as u32 {
                    let rec = chan + 1 + i * 0x24;
                    if m.r8(rec + 1) & 0x80 != 0 && m.r32(rec + 0x20) != HOLD {
                        let p = hex(op[1]);
                        m.w32(rec + 0x10, p);
                        let group = m.r32(rec + 0x20);
                        for j in 0..m.r8(group) as u32 {
                            m.w16(m.r32(group + 1 + j * 4) + 0x77, p as u16);
                        }
                        break;
                    }
                }
            }
            "lock" | "pop" => {
                let t = m.r32(sos::LOCKS);
                if op[0] == "pop" && t != 0 {
                    m.w32(sos::LOCKS, m.r32(t + 0x95));
                    m.w8(t + 0x20, m.r8(t + 0x20) & 0xDF);
                }
                eax = sos::lock(m, &mut h, t);
            }
            "grip" | "ungrip" => {
                let t = m.r32(sos::LOCKS);
                if t != 0 {
                    let first = m.r32(t + 0x89);
                    let b = m.r8(first + 0x21);
                    m.w8(first + 0x21, if op[0] == "grip" { b | 4 } else { b & 0xFB });
                }
            }
            // the sixth run: records' priorities and hold bits set
            "rprio" | "rbit" | "hprio" => {
                let chan = m.r32(0x18_C03C);
                for i in 0..m.r8(chan) as u32 {
                    let rec = chan + 1 + i * 0x24;
                    if op[0] == "hprio" {
                        if m.r32(rec + 0x20) == HOLD {
                            m.w32(rec + 0x10, hex(op[1]));
                        }
                    } else if i == hex(op[1]) {
                        if op[0] == "rprio" {
                            m.w32(rec + 0x10, hex(op[2]));
                        } else {
                            m.w8(rec + 1, m.r8(rec + 1) | 4);
                        }
                    }
                }
            }
            o => panic!("op {o}"),
        }
        let at = format!("run {runs} op {}: {}", ops, p[0]);
        assert!(h.odd.is_empty(), "{at}: unexpected {:?}", h.odd);
        assert_eq!(format!("{eax:x}"), p[1], "{at}: eax");
        assert_eq!(format!("{:x}:{:08x}", h.nmsgs, fnv(&h.msgs)), p[2], "{at}: messages");
        assert_eq!(h.took.join(","), if p[3] == "-" { "" } else { p[3] }, "{at}: allocations");
        assert_eq!(h.frees.join(","), if p[4] == "-" { "" } else { p[4] }, "{at}: frees");
        assert_eq!(format!("{:08x}", state(m)), p[5], "{at}: state");
        ops += 1;
    }
    assert!(runs >= 6 && ops > 180, "{runs} runs, {ops} ops");
}
