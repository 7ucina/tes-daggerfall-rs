//! A song set up for src/sos.rs from a line of tests/vectors/audioseq.txt
//! (the start state harness/gen_audioseq.py records) and MIDI.BSA: shared
//! by tests/audioseq.rs and tests/audioopl.rs.
use daggerfall::machine::Machine;
use daggerfall::sos::{self, SosHooks};

/// The sequencer's hooks: messages to `sink` (their lengths kept in
/// `lens`), the recorded allocations, any call the port shouldn't make
/// kept in `calls`.
pub struct Hooks<F: FnMut([u8; 3])> {
    pub sink: F,
    pub lens: Vec<u8>,
    pub allocs: Vec<u32>,
    pub calls: Vec<u32>,
}

impl<F: FnMut([u8; 3])> Hooks<F> {
    pub fn new(sink: F) -> Hooks<F> {
        Hooks { sink, lens: Vec::new(), allocs: Vec::new(), calls: Vec::new() }
    }
}

impl<F: FnMut([u8; 3])> SosHooks for Hooks<F> {
    fn send(&mut self, _: &mut Machine, _: u32, msg: [u8; 3], len: u32) {
        self.lens.push(len as u8);
        (self.sink)(msg);
    }
    fn alloc(&mut self, _: &mut Machine, _: u32) -> u32 {
        self.allocs.remove(0)
    }
    fn call(&mut self, _: &mut Machine, addr: u32, _: &[u32]) -> u32 {
        // the PIT (A3C53), the PIC's IRQ0 mask (A3D54/A3D80) and the BIOS
        // chain (9E8BB) do nothing the sequencer reads; anything else is a
        // path the port doesn't take
        if ![0xA_3C53, 0xA_3D54, 0xA_3D80, 0x9_E8BB].contains(&addr) {
            self.calls.push(addr);
        }
        0
    }
}

/// A BSA member by name (type 100h: 12h-byte records, a 0Eh-byte name).
pub fn member(bsa: &[u8], name: &str) -> Vec<u8> {
    let n = u16::from_le_bytes([bsa[0], bsa[1]]) as usize;
    let dir = bsa.len() - n * 0x12;
    let mut off = 4;
    for i in 0..n {
        let r = &bsa[dir + i * 0x12..dir + (i + 1) * 0x12];
        let size = u32::from_le_bytes([r[0xE], r[0xF], r[0x10], r[0x11]]) as usize;
        let end = r[..0xE].iter().position(|&c| c == 0).unwrap_or(0xE);
        if std::str::from_utf8(&r[..end]).unwrap().eq_ignore_ascii_case(name) {
            return bsa[off..off + size].to_vec();
        }
        off += size;
    }
    panic!("{name} not in MIDI.BSA")
}

pub fn hex(s: &str) -> u32 {
    u32::from_str_radix(s, 16).unwrap()
}

/// The state field: the device, its channel records' address, where the
/// song, note list and channel table go, the PIT and the timer's slots.
pub fn state(line: &str) -> std::collections::HashMap<&str, &str> {
    line.split(" | ").nth(4).unwrap().split(' ').map(|f| f.split_once('=').unwrap()).collect()
}

/// sosez's init as far as the sequencer reads it (device slot 0, its
/// channel records and their resets, the timer, the master volume 7Fh),
/// then the song loaded and started. (song address, size, handle).
pub fn start<F: FnMut([u8; 3])>(m: &mut Machine, h: &mut Hooks<F>, line: &str, bsa: &[u8]) -> (u32, u32, u32) {
    let name = line.split(" | ").next().unwrap();
    let st = state(line);
    let id = hex(st["dev"]);
    m.w32(sos::DEVICES, id);
    m.w32(sos::DEVICES + 4, hex(st["chan"]));
    // 9EC82 loaded the driver before the records: the entry's flags bit 0
    m.w8(sos::DEVICES - 3, 1);
    m.w32(sos::PIT, hex(st["pit"]));
    // sosez's init leaves the timer's bit 0: the IRQ masked around changes
    m.w8(sos::TIMER_FLAGS, 1);
    for s in st["slots"].split(',').filter(|s| *s != "-") {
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
    let song = hex(st["song"]);
    let size = hex(st["size"]);
    let data = member(bsa, name);
    assert_eq!(data.len() as u32, size, "{name}: size");
    m.mem[song as usize..(song + size) as usize].copy_from_slice(&data);
    h.allocs = vec![hex(st["notes"]), hex(st["table"])];
    let slot = sos::load(m, h, song).unwrap_or_else(|e| panic!("{name}: load {e:x}"));
    assert_eq!(sos::start(m, h, slot), 0, "{name}: start");
    (song, size, slot)
}
