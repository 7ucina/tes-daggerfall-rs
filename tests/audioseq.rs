//! HMI SOS's sequencer (src/sos.rs) against the original
//! (harness/gen_audioseq.py): per song, from the recorded start state
//! (the device and its channel records' address, where the song, its note
//! list and channel table go, the timer's slots), the channel records and
//! their 45 resets, the load and start (checked by the `loaded` digest),
//! then 2000 timer interrupts, the messages the device gets digested per
//! 500.
use daggerfall::exe::Image;
use daggerfall::machine::Machine;
use daggerfall::sos::{self, SosHooks};
mod common;
use common::{fnv, hex};

#[derive(Default)]
struct Rec {
    msgs: Vec<(u32, [u8; 3])>,
    tick: u32,
    allocs: Vec<u32>,
    calls: Vec<u32>,
}

impl SosHooks for Rec {
    fn send(&mut self, _: &mut Machine, _: u32, msg: [u8; 3], _: u32) {
        self.msgs.push((self.tick, msg));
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

fn digest(msgs: &[(u32, [u8; 3])]) -> String {
    let mut b = Vec::new();
    for (t, m) in msgs {
        b.extend_from_slice(&(*t as u16).to_le_bytes());
        b.extend_from_slice(m);
    }
    format!("{:x}:{:08x}", msgs.len(), fnv(&b))
}

/// A BSA member by name (type 100h: 12h-byte records, a 0Eh-byte name).
fn member(bsa: &[u8], name: &str) -> Vec<u8> {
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

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let bsa = std::fs::read(Image::path().parent().unwrap().join("ARENA2").join("MIDI.BSA")).unwrap();
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let fresh = m.mem.clone();
    let mut n = 0;
    for line in common::vectors("audioseq.txt").lines() {
        m.mem.copy_from_slice(&fresh);
        let p: Vec<&str> = line.split(" | ").collect();
        let name = p[0];
        let st: std::collections::HashMap<&str, &str> =
            p[4].split(' ').map(|f| f.split_once('=').unwrap()).collect();
        let id = hex(st["dev"]);
        m.w32(sos::DEVICES, id);
        m.w32(sos::DEVICES + 4, hex(st["chan"]));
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
        let mut h = Rec::default();
        sos::channels(&mut m, &mut h, 0, id);
        assert_eq!(digest(&h.msgs), p[2], "{name}: the resets");
        let song = hex(st["song"]);
        let size = hex(st["size"]);
        let data = member(&bsa, name);
        assert_eq!(data.len() as u32, size, "{name}: size");
        m.mem[song as usize..(song + size) as usize].copy_from_slice(&data);
        h.allocs = vec![hex(st["notes"]), hex(st["table"])];
        let slot = sos::load(&mut m, &mut h, song).unwrap_or_else(|e| panic!("{name}: load {e:x}"));
        let head: Vec<u32> = p[1].split(' ').map(hex).collect();
        assert_eq!(slot, head[1], "{name}: the handle");
        assert_eq!(sos::start(&mut m, &mut h, slot), 0, "{name}: start");
        let rd = |a: u32, k: u32| m.mem[a as usize..(a + k) as usize].to_vec();
        let nchan = m.r8(hex(st["chan"])) as u32;
        let mut b = rd(song, size);
        b.extend(rd(m.r32(song + 0xDE), m.r16(song + 0xE2) as u32 * 0x12));
        b.extend(rd(m.r32(song + 0xF8), m.r16(song + 0xE6) as u32 * 5 + 1));
        b.extend(rd(hex(st["chan"]), nchan * 0x24 + 1));
        b.extend(rd(0x18_B5B4, 0x18C));
        if let Ok(d) = std::env::var("AUDIOSEQ_PARTS") {
            let notes = rd(m.r32(song + 0xDE), m.r16(song + 0xE2) as u32 * 0x12);
            let table = rd(m.r32(song + 0xF8), m.r16(song + 0xE6) as u32 * 5 + 1);
            for (nm, v) in [("song", rd(song, size)), ("notes", notes), ("table", table),
                            ("chan", rd(hex(st["chan"]), nchan * 0x24 + 1)), ("timer", rd(0x18_B5B4, 0x18C))] {
                std::fs::write(format!("{d}/p_{nm}"), v).unwrap();
            }
        }
        assert_eq!(format!("{:08x}", fnv(&b)), p[5], "{name}: the state after the start");
        let mut blocks = Vec::new();
        let mut from = h.msgs.len();
        for i in 0..2000u32 {
            h.tick = i;
            sos::irq(&mut m, &mut h);
            if (i + 1) % 500 == 0 {
                blocks.push(digest(&h.msgs[from..]));
                from = h.msgs.len();
            }
        }
        assert_eq!(blocks.join(" "), p[3], "{name}: the messages");
        assert!(h.calls.is_empty(), "{name}: unported calls {:x?}", h.calls);
        n += 1;
    }
    assert_eq!(n, 24);
}
