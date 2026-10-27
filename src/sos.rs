//! HMI SOS's MIDI sequencer (sosez.c's songs; docs/rounds/audio-3.md maps
//! it), over the original's memory:
//! - 9EC82's tail: a device's channel records (24h each after a count
//!   byte), then 9F3B4's three controller resets per channel;
//! - A021C: a song loaded (relocated; A724F, A7593, A7658 the tracks, the
//!   active list and the channel groups);
//! - A27A0 / 9E2BB: the song's timer slot; 9E81D: one timer interrupt;
//! - A07FC: a tick (the note-off list, A8661's fade, each track's events);
//! - A77EB: an event; AB7B7 / ABBD8 / ABC2C / ABE82 the channel lock and
//!   the controller-cache replays; A7416 / A74BB / A751F the lock list;
//!   B1437 / B1521 the song-level jump (FEh 15h/16h: every song loops
//!   through one).
//!
//! Kept as the original has them: 67h and 68h both clear bit 0 of a mask
//! (the shift count is the controller's bit 20h); an 80h event and any
//! meta but 2Fh return 0, so their track stalls; 6Ch doesn't advance;
//! ABE82 sends a volume's controller as its loop index.
use crate::machine::Machine;

/// The song table: 32 song headers.
pub const SONGS: u32 = 0x18_BAA0;
/// The song the timer slot that just fired names.
pub const CURRENT: u32 = 0x18_B6FC;
/// The device table: 8 entries of 13Eh (+0 id, +4 channel records).
pub const DEVICES: u32 = 0x18_C038;
pub const DEVICE: u32 = 0x13E;
pub const VOLUME: u32 = 0x18_BB24;
/// The lock list: tracks waiting for a channel record, by priority.
pub const LOCKS: u32 = 0x18_BA9C;
/// The timer: flags, the PIT divisor, then 16 slots' callbacks, rates,
/// steps, accumulators and songs.
pub const TIMER_FLAGS: u32 = 0x18_B5B4;
pub const PIT: u32 = 0x18_B5B8;
pub const CALLBACKS: u32 = 0x18_B5BC;
pub const RATES: u32 = 0x18_B5FC;
pub const STEPS: u32 = 0x18_B63C;
pub const ACCS: u32 = 0x18_B67C;
pub const SLOT_SONGS: u32 = 0x18_B6BC;
/// A27A0's callback: the tick.
pub const TICK: u32 = 0xA_07F7;
/// The per-device-id channel counts and channel numbers (DGROUP).
const COUNTS: u32 = 0x16_3D48;
const SIGNATURE: &[u8] = b"HMI-MIDISONG061595";

/// What the sequencer asks of the rest of the program.
pub trait SosHooks {
    /// The device's driver entry ([18C040 + dev*13Eh], or [18C046] for
    /// A609F): three bytes and a length.
    fn send(&mut self, m: &mut Machine, dev: u32, msg: [u8; 3], len: u32);
    /// A5F87: memory for the song's note list and channel table.
    fn alloc(&mut self, m: &mut Machine, size: u32) -> u32;
    /// Anything else, by address: a timer callback other than the tick,
    /// the song's callbacks (+11Eh, +122h, +126h, +12Ah), A2857 (stop),
    /// A1A2B (a song's volume), A55A2, A3C53 (the PIT),
    /// A3D54 / A3D80.
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
    /// A5FED: memory A5F87 gave back (its size as allocated); by address
    /// unless overridden.
    fn free(&mut self, m: &mut Machine, ptr: u32, size: u32) {
        self.call(m, 0xA_5FED, &[ptr, size]);
    }
}

fn sx16(m: &Machine, a: u32) -> u32 {
    m.r16(a) as i16 as i32 as u32
}

/// A60E3: a message to the track's device.
fn send(m: &mut Machine, h: &mut impl SosHooks, dev: u32, status: u32, d1: u32, d2: u32, len: u32) {
    h.send(m, dev, [status as u8, d1 as u8, d2 as u8], len);
}

/// A609F: `len` bytes at `buf` to the device (the driver sees the first three).
fn send_buf(m: &mut Machine, h: &mut impl SosHooks, dev: u32, buf: u32, len: u32) {
    let msg = [m.r8(buf), m.r8(buf + 1), m.r8(buf + 2)];
    h.send(m, dev, msg, len);
}

/// 9EC82's tail and 9F3B4: device slot `dev` (id `id`, its record array
/// already at [18C03C + dev*13Eh]) gets its channel records, then each
/// channel but -1 its 7Bh, 07h and 79h resets.
pub fn channels(m: &mut Machine, h: &mut impl SosHooks, dev: u32, id: u32) {
    let n = m.r32(COUNTS.wrapping_add(id.wrapping_mul(4)));
    let base = m.r32(DEVICES + 4 + dev * DEVICE);
    for i in 0..n.wrapping_mul(0x24) {
        m.w8(base + i, 0);
    }
    m.w8(base, n as u8);
    let table = id.wrapping_mul(0x40).wrapping_sub(0xF_428C);
    let mut r = base + 1;
    for i in 0..n {
        let ch = m.r32(table + i * 4);
        m.w32(r + 8, ch);
        m.w32(r, if ch == 0xFFFF_FFFF { 0x8400 } else { 0 });
        m.w32(r + 0x18, 0x7F);
        m.w32(r + 0xC, 0xFFFF_FFFF);
        m.w32(r + 0x10, 9);
        m.w32(r + 0x14, 0x7F);
        m.w32(r + 0x20, 0);
        m.w32(r + 4, 0);
        r += 0x24;
    }
    let flags = DEVICES - 3 + dev * DEVICE;
    m.w8(flags, m.r8(flags) | 0x10);
    resets(m, h, dev);
}

/// 9F3B4: per channel record but -1, B0|ch 7Bh 0, 07h 0, 79h 0 (A609F,
/// from a buffer on the stack: the scratch at `RESET_BUF`).
fn resets(m: &mut Machine, h: &mut impl SosHooks, dev: u32) {
    let base = m.r32(DEVICES + 4 + dev * DEVICE);
    let n = m.r8(base) as u32;
    let mut r = base + 1;
    for _ in 0..n {
        if m.r32(r + 8) != 0xFFFF_FFFF {
            let ch = m.r8(r + 8) | 0xB0;
            for ctl in [0x7B, 0x07, 0x79] {
                h.send(m, dev, [ch, ctl, 0], 3);
            }
        }
        r += 0x24;
    }
}

/// A8842: a variable-length number at `p` into [out]; its length.
fn varlen(m: &mut Machine, p: u32, out: u32) -> u32 {
    let (n, v) = read_varlen(m, p);
    m.w32(out, v);
    n
}

/// A8842 into a local: (length, value).
fn read_varlen(m: &Machine, p: u32) -> (u32, u32) {
    let (mut v, mut n, mut p) = (0u32, 0u32, p);
    loop {
        n += 1;
        let b = m.r8(p);
        v = v << 7 | (b & 0x7F) as u32;
        p = p.wrapping_add(1);
        if b & 0x80 == 0 {
            break;
        }
    }
    (n, v)
}

/// B23C1: the first device in the track's list (+99h, words, 0-ended)
/// that's loaded; A000h stands for A000/A001/A008, A002h for A002/A009.
/// 0 found (+5Fh = its slot), 1 not.
fn pick_device(m: &mut Machine, t: u32) -> u32 {
    let mut p = t + 0x99;
    while m.r16(p) != 0 {
        let want = m.r16(p) as u32;
        for slot in 0..8 {
            let id = m.r32(DEVICES + slot * DEVICE);
            let hit = match want {
                0xA000 => (0xA000..0xA002).contains(&id) || id == 0xA008,
                0xA002 => id == 0xA002 || id == 0xA009,
                _ => want == id,
            };
            if hit {
                m.w16(t + 0x5F, slot as u16);
                return 0;
            }
        }
        p += 2;
    }
    1
}

/// A724F: a track set up for `song`: its device, its record (the
/// device's array), relocated (unless already, +21h bit 10h), its first
/// delta read, masks all set. 1 when no device takes it.
fn track_init(m: &mut Machine, h: &mut impl SosHooks, song: u32, t: u32) -> u32 {
    m.w8(t + 0x20, m.r8(t + 0x20) | 0x10);
    m.w32(t + 0x43, song);
    if m.r8(t + 0x21) & 0x10 == 0 {
        if pick_device(m, t) != 0 {
            return 1;
        }
        let dev = sx16(m, t + 0x5F);
        if m.r32(DEVICES + dev.wrapping_mul(DEVICE)) == 0xA005 && h.call(m, 0xA_55A2, &[dev, t]) != 0 {
            return 1;
        }
    }
    let dev = sx16(m, t + 0x5F);
    let rec = m.r32(DEVICES + 4 + dev.wrapping_mul(DEVICE));
    m.w32(t + 0x81, rec);
    m.w32(t + 0x95, 0);
    m.w32(t + 0x4F, 0);
    if m.r8(t + 0x21) & 0x10 == 0 {
        let start = t.wrapping_add(m.r32(t + 0x57));
        m.w32(t + 0x57, start);
        m.w32(t + 0x5B, start);
        m.w32(t + 0x7D, t.wrapping_add(m.r32(t + 0x7D)));
        if m.r32(t + 0x4B) != 0 {
            m.w32(t + 0x4B, t.wrapping_add(m.r32(t + 0x4B)));
        }
        if m.r32(t + 0x63) != 0 {
            let list = t.wrapping_add(m.r32(t + 0x63));
            m.w32(t + 0x63, list);
            let n = m.r8(list) as u32;
            let mut e = list + 1;
            for _ in 0..n {
                m.w32(e + 2, m.r32(e + 2).wrapping_add(t));
                e += 6;
            }
        }
    } else {
        m.w32(t + 0x5B, m.r32(t + 0x57));
    }
    let p = m.r32(t + 0x5B);
    let n = varlen(m, p, t + 0x53);
    m.w32(t + 0x5B, p.wrapping_add(n));
    m.w8(t + 0x21, m.r8(t + 0x21) | 0x90);
    for off in [0x67, 0x6B, 0x6F, 0x73] {
        m.w32(t + off, 0xFF);
    }
    0
}

/// A7593: the track into the song's active list (+ECh; +8Dh next, +91h
/// the link that points at it), after those of lower +47h.
fn activate(m: &mut Machine, song: u32, t: u32) {
    let mut link = song + 0xEC;
    let mut prev = song + 0xEC;
    let mut cur = m.r32(song + 0xEC);
    while cur != 0 && (m.r16(cur + 0x47) as i16) < (m.r16(t + 0x47) as i16) {
        link = cur + 0x8D;
        prev = cur;
        cur = m.r32(cur + 0x8D);
    }
    m.w32(t + 0x8D, m.r32(link));
    m.w32(t + 0x91, prev);
    m.w32(link, t);
    m.w8(t + 0x21, m.r8(t + 0x21) | 0x80);
}

/// A7658: the channel table: a group count, then per (device, +79h
/// channel) a count and its tracks; each track's +85h its group, +89h the
/// group's first track, [+F4h + prio*4] its group, its cache the first's.
fn groups(m: &mut Machine, h: &mut impl SosHooks, song: u32) -> u32 {
    let size = (sx16(m, song + 0xE6)).wrapping_mul(5).wrapping_add(1);
    let table = h.alloc(m, size);
    if table == 0 {
        return 5;
    }
    m.w32(song + 0xF8, table);
    let mut out = table + 1;
    m.w8(table, 0);
    let mut t = m.r32(song + 0xEC);
    while t != 0 {
        if m.r8(t + 0x20) & 0x80 == 0 {
            m.w8(table, m.r8(table).wrapping_add(1));
            let group = out;
            out += 1;
            m.w8(group, 0);
            let ch = sx16(m, t + 0x79);
            let dev = sx16(m, t + 0x5F);
            let cache = m.r32(t + 0x7D);
            let mut u = m.r32(song + 0xEC);
            while u != 0 {
                if m.r8(u + 0x20) & 0x80 == 0 && sx16(m, u + 0x5F) == dev && sx16(m, u + 0x79) == ch {
                    m.w8(u + 0x20, m.r8(u + 0x20) | 0x80);
                    m.w8(group, m.r8(group).wrapping_add(1));
                    m.w32(u + 0x7D, cache);
                    let slot = sx16(m, u + 0x47).wrapping_mul(4).wrapping_add(m.r32(song + 0xF4));
                    m.w32(slot, group);
                    m.w32(u + 0x85, group);
                    m.w32(out, u);
                    m.w32(u + 0x89, m.r32(group + 1));
                    out += 4;
                }
                u = m.r32(u + 0x8D);
            }
        }
        t = m.r32(t + 0x8D);
    }
    0
}

/// A021C as sosez's 11870 calls it: the song (signature checked) at
/// `song`, its caller's struct {song, 0...} copied to +A6h; it takes the
/// first free song slot. Ok(slot), or Err(the original's error code).
pub fn load(m: &mut Machine, h: &mut impl SosHooks, song: u32) -> Result<u32, u32> {
    for (i, &c) in SIGNATURE.iter().enumerate() {
        if m.r8(song + i as u32) != c {
            return Err(0xE);
        }
    }
    let Some(slot) = (0..32).find(|&i| m.r32(SONGS + i * 4) == 0) else {
        return Err(0xB);
    };
    m.w32(song + 0xA6, song);
    for i in 4..0x20 {
        m.w8(song + 0xA6 + i, 0);
    }
    m.w32(SONGS + slot * 4, song);
    m.w32(song + 0x11E, 0);
    m.w16(song + 0xC8, slot as u16);
    m.w16(song + 0xC6, 0xFFFF);
    m.w16(song + 0x106, 0x7F);
    m.w16(song + 0x104, 0);
    let relocate = m.r8(song + 0x21) & 0x40 == 0;
    if relocate {
        for off in [0x22, 0xF4, 0xD6, 0xDA, 0xE8] {
            m.w32(song + off, song.wrapping_add(m.r32(song + off)));
        }
    }
    m.w32(song + 0xCA, 0);
    m.w32(song + 0xCE, 0);
    m.w16(song + 0xE6, 0);
    m.w32(song + 0xEC, 0);
    m.w32(song + 0xF0, 0);
    let mut i = 0u32;
    while i < sx16(m, song + 0xE4) {
        let at = m.r32(song + 0xE8).wrapping_add(i * 4);
        if relocate {
            m.w32(at, m.r32(at).wrapping_add(song));
        }
        let t = m.r32(at);
        if track_init(m, h, song, t) == 0 {
            m.w16(song + 0xE6, m.r16(song + 0xE6).wrapping_add(1));
            activate(m, song, t);
        } else {
            m.w8(t + 0x21, m.r8(t + 0x21) & 0x7F);
        }
        i += 1;
    }
    if m.r16(song + 0xE6) == 0 {
        return Err(0x1A);
    }
    let n = sx16(m, song + 0xE2).wrapping_mul(0x12);
    let notes = h.alloc(m, n);
    m.w32(song + 0xDE, notes);
    if notes == 0 {
        return Err(5);
    }
    for i in 0..n {
        m.w8(notes + i, 0xFF);
    }
    m.w32(song + 0xFC, 0);
    m.w32(song + 0x100, 0);
    match groups(m, h, song) {
        0 => {
            m.w8(song + 0x21, m.r8(song + 0x21) | 0x50);
            m.w32(song + 0x12E, 0);
            Ok(slot)
        }
        e => Err(e),
    }
}

/// 9E2BB: a timer slot calling `cb` at `rate` Hz; the PIT sped up when
/// the rate needs it (the other slots' accumulators rescaled). The slot,
/// or Err(0Bh) with none free.
pub fn timer_add(m: &mut Machine, h: &mut impl SosHooks, rate: u32, cb: u32) -> Result<u32, u32> {
    let Some(slot) = (0..16).find(|&i| m.r32(CALLBACKS + i * 4) == 0) else {
        return Err(0xB);
    };
    if m.r8(TIMER_FLAGS) & 1 != 0 {
        h.call(m, 0xA_3D54, &[]);
    }
    m.w32(CALLBACKS + slot * 4, cb);
    m.w32(RATES + slot * 4, rate);
    let mut scale = 0u32;
    let div = 0x12_34DC / rate;
    if div < m.r32(PIT) {
        m.w32(PIT, div);
        h.call(m, 0xA_3C53, &[div]);
        scale = ((m.r32(PIT) as u64) << 16 & 0xFFFF_FFFF) as u32 / div;
    }
    for i in 0..16 {
        if m.r32(CALLBACKS + i * 4) == 0 {
            continue;
        }
        let r = m.r32(RATES + i * 4);
        let step = if r == 0xFF00 {
            if m.r32(PIT) == 0xFFFF { 0x1_0000 } else { 0x12_3333 / (0x12_34DC / m.r32(PIT)) }
        } else {
            (r << 16) / (0x12_34DC / m.r32(PIT))
        };
        m.w32(STEPS + i * 4, step);
        if scale != 0 {
            let acc = m.r32(ACCS + i * 4);
            let v = (acc.wrapping_mul(scale & 0xFFFF) >> 16).wrapping_add(acc.wrapping_mul(scale >> 16) >> 16);
            m.w32(ACCS + i * 4, v);
        }
    }
    if m.r8(TIMER_FLAGS) & 1 != 0 {
        h.call(m, 0xA_3D80, &[]);
    }
    Ok(slot)
}

/// A27A0: song `slot` started: its timer slot at +D4h's rate.
pub fn start(m: &mut Machine, h: &mut impl SosHooks, slot: u32) -> u32 {
    if slot >= 32 {
        return 0xA;
    }
    let song = m.r32(SONGS + slot * 4);
    if song == 0 {
        return 0xA;
    }
    if m.r8(song + 0x21) & 0x10 == 0 {
        return 0x19;
    }
    let rate = sx16(m, song + 0xD4);
    match timer_add(m, h, rate, TICK) {
        Ok(t) => {
            m.w16(song + 0xC6, t as u16);
            m.w32(SLOT_SONGS.wrapping_add(sx16(m, song + 0xC6).wrapping_mul(4)), slot & 0xFF);
            m.w8(song + 0x21, m.r8(song + 0x21) | 0x80);
            0
        }
        Err(e) => e,
    }
}

/// 9E81D: one timer interrupt: each slot's accumulator steps, and a slot
/// whose bit 16 carries runs its callback (the tick, or the hooks).
pub fn irq(m: &mut Machine, h: &mut impl SosHooks) {
    for i in 0..16 {
        let cb = m.r32(CALLBACKS + i * 4);
        if cb == 0 {
            continue;
        }
        let acc = ACCS + i * 4;
        m.w32(acc, m.r32(acc).wrapping_add(m.r32(STEPS + i * 4)));
        if m.r8(acc + 2) & 1 == 0 {
            continue;
        }
        m.w16(acc + 2, 0);
        let s = m.r8(SLOT_SONGS + i * 4);
        if s != 0xFF {
            m.w32(CURRENT, s as u32);
        }
        if cb == TICK {
            tick(m, h);
        } else {
            h.call(m, cb, &[]);
        }
    }
}

/// A07FC: the current song's tick.
pub fn tick(m: &mut Machine, h: &mut impl SosHooks) {
    let song = m.r32(SONGS.wrapping_add(m.r32(CURRENT).wrapping_mul(4)));
    if song == 0 || m.r8(song + 0x20) & 0x20 != 0 || m.r16(song + 0x20) & 0x8000 == 0 {
        return;
    }
    m.w32(song + 0xCA, m.r32(song + 0xCA).wrapping_add(1));
    m.w32(song + 0xCE, m.r32(song + 0xCE).wrapping_add(1));
    // the note-off list: an entry run out sends its note off and leaves
    let mut prev = 0u32;
    let mut e = m.r32(song + 0xFC);
    while e != 0 {
        let left = m.r32(e + 0xA);
        m.w32(e + 0xA, left.wrapping_sub(1));
        if left == 0 {
            let (s, t, note) = (m.r32(e), m.r32(e + 4), m.r8(e + 9) as u32);
            event(m, h, s, t, 0x80, note, 0, 0, 0);
            let next = m.r32(e + 0xE);
            if prev == 0 {
                m.w32(song + 0xFC, next);
                if next == 0 {
                    m.w32(song + 0x100, 0);
                }
            } else {
                m.w32(prev + 0xE, next);
                if next == 0 {
                    m.w32(song + 0x100, prev);
                }
            }
            m.w8(e + 9, 0xFF);
            m.w8(e + 8, 0xFF);
        } else {
            prev = e;
        }
        e = m.r32(e + 0xE);
    }
    fade(m, h, song);
    let mut t = m.r32(song + 0xEC);
    while t != 0 {
        m.w32(t + 0x4F, m.r32(t + 0x4F).wrapping_add(1));
        loop {
            if m.r16(song + 0x20) & 0x8000 == 0 {
                break;
            }
            let d = m.r32(t + 0x53);
            m.w32(t + 0x53, d.wrapping_sub(1));
            if d != 0 {
                break;
            }
            let p = m.r32(t + 0x5B);
            let has = (m.r8(p) >= 0x80) as u32;
            if has != 0 {
                m.w8(t + 0x42, m.r8(p));
            }
            let d1 = m.r8(p + has) as u32;
            let d2 = m.r8(p + has + 1) as u32;
            let d3 = m.r8(p + has + 2) as u32;
            let status = m.r8(t + 0x42) as u32;
            if event(m, h, song, t, status, d1, d2, d3, has) != 0 {
                let p = m.r32(t + 0x5B);
                let n = varlen(m, p, t + 0x53);
                m.w32(t + 0x5B, m.r32(t + 0x5B).wrapping_add(n));
            }
        }
        t = m.r32(t + 0x8D);
    }
}

/// A8661: the song's fade (+104h bit 15), by +112h's kind.
fn fade(m: &mut Machine, h: &mut impl SosHooks, song: u32) -> u32 {
    if m.r8(song + 0x20) & 0x20 != 0 || m.r16(song + 0x104) & 0x8000 == 0 {
        return 1;
    }
    m.w16(song + 0x114, m.r16(song + 0x114).wrapping_sub(1));
    m.w16(song + 0x118, m.r16(song + 0x118).wrapping_sub(1));
    let kind = m.r16(song + 0x112);
    let slot = sx16(m, song + 0xC8);
    if kind < 2 {
        if kind == 1 {
            m.w32(song + 0x108, m.r32(song + 0x108).wrapping_add(m.r32(song + 0x10E)));
            if m.r16(song + 0x118) == 0 {
                h.call(m, 0xA_1A2B, &[slot, m.r32(song + 0x108) >> 16]);
                m.w16(song + 0x118, m.r16(song + 0x116));
            }
        }
    } else if kind < 3 || kind == 4 {
        m.w32(song + 0x108, m.r32(song + 0x108).wrapping_sub(m.r32(song + 0x10E)));
        if m.r16(song + 0x118) == 0 {
            h.call(m, 0xA_1A2B, &[slot, m.r32(song + 0x108) >> 16]);
            m.w16(song + 0x118, m.r16(song + 0x116));
        }
        if m.r8(song + 0x112) & 4 != 0 && m.r16(song + 0x114) == 0 {
            m.w8(song + 0x105, m.r8(song + 0x105) & 0x7F);
            h.call(m, 0xA_2857, &[slot]);
            if m.r32(song + 0x11E) != 0 {
                let cb = m.r32(song + 0x11E);
                h.call(m, cb, &[]);
            }
            return 0;
        }
    }
    if m.r16(song + 0x114) == 0 {
        m.w8(song + 0x105, m.r8(song + 0x105) & 0x7F);
        let v = sx16(m, song + 0x11C);
        h.call(m, 0xA_1A2B, &[slot, v]);
    }
    1
}

/// The volume a 07h controller value sends: the song's +106h, the master
/// volume and the record's +18h, each /7Fh (u32, wrapping).
fn volume(m: &Machine, song: u32, rec: u32, v: u32) -> u32 {
    let a = sx16(m, song + 0x106).wrapping_mul(v) / 0x7F;
    let a = a.wrapping_mul(m.r32(VOLUME)) / 0x7F;
    a.wrapping_mul(m.r32(rec + 0x18)) / 0x7F
}

/// A muted track (+20h bit 10h: no channel record) sends nothing.
fn muted(m: &Machine, t: u32) -> bool {
    m.r8(t + 0x20) & 0x10 != 0
}

fn advance(m: &mut Machine, t: u32, n: u32) {
    m.w32(t + 0x5B, m.r32(t + 0x5B).wrapping_add(n));
}

/// A song callback (+11Eh, +122h, +126h or +12Ah), when set.
fn callback(m: &mut Machine, h: &mut impl SosHooks, song: u32, off: u32) -> Option<u32> {
    let cb = m.r32(song + off);
    (cb != 0).then(|| h.call(m, cb, &[]))
}

/// A77EB(song, track, status, d1, d2, d3, has): one event; nonzero when
/// the caller reads the next delta.
#[allow(clippy::too_many_arguments)]
pub fn event(m: &mut Machine, h: &mut impl SosHooks, song: u32, t: u32, status: u32, d1: u32, d2: u32, _d3: u32, has: u32) -> u32 {
    let dev = sx16(m, t + 0x5F);
    let ch = m.r16(t + 0x7B) as u32;
    let kind = status & 0xF0;
    match kind {
        0x80 => {
            if !muted(m, t) {
                send(m, h, dev, ch | 0x90, d1, 0, 3);
            }
            return 0;
        }
        0x90 => {
            advance(m, t, has + 2);
            let p = m.r32(t + 0x5B);
            let (n, dur) = read_varlen(m, p);
            advance(m, t, n);
            if !muted(m, t) {
                let notes = m.r32(song + 0xDE);
                let mut i = 0u32;
                while m.r8(notes.wrapping_add(i * 0x12) + 9) != 0xFF {
                    i += 1;
                }
                let e = notes.wrapping_add(i * 0x12);
                m.w32(e, song);
                m.w32(e + 4, t);
                m.w8(e + 9, d1 as u8);
                m.w32(e + 0xA, dur);
                m.w8(e + 8, m.r8(t + 0x7B) | m.r8(t + 0x5F) << 4);
                m.w32(e + 0xE, 0);
                if m.r32(song + 0x100) == 0 {
                    m.w32(song + 0xFC, e);
                } else {
                    let tail = m.r32(song + 0x100);
                    m.w32(tail + 0xE, e);
                }
                m.w32(song + 0x100, e);
                let mut vel = d2;
                if m.r16(t + 0x7B) == 9 {
                    vel = if m.r8(song + 0x20) & 1 == 0 {
                        vel.wrapping_mul(m.r32(m.r32(t + 0x81) + 0x1C)) / 0x7F
                    } else {
                        0
                    };
                }
                send(m, h, dev, ch | 0x90, d1, vel, 3);
            }
            return 1;
        }
        0xA0 => {
            if !muted(m, t) {
                send(m, h, dev, ch | 0xA0, d1, d2, 3);
            }
            let c = m.r32(t + 0x7D).wrapping_add(m.r8(song + 0x90) as u32);
            m.w8(c, d1 as u8);
            advance(m, t, has + 2);
            return 1;
        }
        0xB0 => return controller(m, h, song, t, d1, d2, has),
        0xC0 | 0xD0 => {
            if !muted(m, t) {
                send(m, h, dev, ch | kind, d1, d2, 2);
            }
            let off = if kind == 0xC0 { 0x8E } else { 0x91 };
            let c = m.r32(t + 0x7D).wrapping_add(m.r8(song + off) as u32);
            m.w8(c, d1 as u8);
            advance(m, t, has + 1);
            return 1;
        }
        0xE0 => {
            if !muted(m, t) {
                send(m, h, dev, ch | 0xE0, d1, d2, 3);
            }
            let c = m.r32(t + 0x7D).wrapping_add(m.r8(song + 0x8F) as u32);
            m.w8(c, d2 as u8);
            advance(m, t, has + 2);
            return 1;
        }
        _ => {}
    }
    match status {
        0xF0 => {
            let p = m.r32(t + 0x5B);
            let len = m.r32(p.wrapping_add(has));
            send_buf(m, h, dev, p.wrapping_add(has).wrapping_add(4), len);
            advance(m, t, len.wrapping_add(has).wrapping_add(4));
            1
        }
        0xFE => marker(m, h, song, t, d1),
        0xFF => {
            if d1 == 0x2F {
                end_track(m, h, song, t);
            }
            0
        }
        _ => 1,
    }
}

/// A77EB's B0h: controllers.
fn controller(m: &mut Machine, h: &mut impl SosHooks, song: u32, t: u32, d1: u32, d2: u32, has: u32) -> u32 {
    let dev = sx16(m, t + 0x5F);
    let ch = m.r16(t + 0x7B) as u32;
    match d1 {
        0x67 | 0x68 => {
            if d2 == 0x73 {
                let v = if d1 == 0x67 { 0xFF } else { 0 };
                for off in [0x67, 0x6B, 0x6F, 0x73] {
                    m.w32(t + off, v);
                }
            } else {
                let mask = t + 0x67 + (d2 >> 5) * 4;
                m.w32(mask, m.r32(mask) & !1);
            }
            advance(m, t, has + 2);
            return 1;
        }
        7 => {
            if !muted(m, t) {
                let rec = m.r32(t + 0x81);
                let v = volume(m, song, rec, d2);
                m.w32(rec + 0x14, d2);
                m.w32(rec + 0x1C, v);
                if m.r32(rec + 8) != 9 {
                    send(m, h, dev, ch | 0xB0, 7, v, 3);
                }
            }
            let c = m.r32(t + 0x7D).wrapping_add(m.r8(song + 0x2D) as u32);
            m.w8(c, d2 as u8);
            advance(m, t, has + 2);
            return 1;
        }
        0x69 => {
            if d2 == 0 {
                if !muted(m, t) {
                    unlock(m, h, t);
                }
            } else {
                lock(m, h, t);
            }
            advance(m, t, has + 2);
            return 1;
        }
        0x6A => {
            let first = m.r32(t + 0x89);
            if d2 == 0 {
                if !muted(m, t) {
                    let rec = m.r32(t + 0x81);
                    m.w8(rec + 1, m.r8(rec + 1) & 0xFB);
                    m.w8(first + 0x21, m.r8(first + 0x21) & 0xFB);
                    let next = lock_pop(m);
                    lock(m, h, next);
                } else {
                    m.w8(first + 0x21, m.r8(first + 0x21) & 0xFB);
                }
            } else if !muted(m, t) {
                let rec = m.r32(t + 0x81);
                m.w8(rec + 1, m.r8(rec + 1) | 4);
            } else {
                m.w8(first + 0x21, m.r8(first + 0x21) | 4);
                lock_remove(m, t);
                lock(m, h, t);
            }
            advance(m, t, has + 2);
            return 1;
        }
        0x6B => {
            let old = sx16(m, t + 0x77);
            m.w16(t + 0x77, d2 as u16);
            if !muted(m, t) {
                let rec = m.r32(t + 0x81);
                m.w32(rec + 0x10, d2);
                if old < d2 {
                    let next = lock_pop(m);
                    lock(m, h, next);
                }
            } else if d2 < old {
                lock_remove(m, t);
                lock(m, h, t);
            }
            advance(m, t, has + 2);
            return 1;
        }
        0x6C => {
            if !muted(m, t) {
                notes_off(m, h, song, t);
            }
            return 1;
        }
        0x77 => {
            callback(m, h, song, 0x12A);
            advance(m, t, has + 2);
            return 1;
        }
        _ => {}
    }
    if !muted(m, t) {
        send(m, h, dev, ch | 0xB0, d1, d2, 3);
    }
    let c = m.r32(t + 0x7D).wrapping_add(m.r8(song.wrapping_add(d1) + 0x26) as u32);
    m.w8(c, d2 as u8);
    advance(m, t, has + 2);
    1
}

/// 6Ch: every note in the note-off list on the track's device and channel
/// sent off and unlinked.
fn notes_off(m: &mut Machine, h: &mut impl SosHooks, song: u32, t: u32) {
    let dev = sx16(m, t + 0x5F);
    let ch = m.r16(t + 0x7B) as u32;
    let key = dev << 4 | sx16(m, t + 0x7B);
    let mut link = song + 0xFC;
    let mut prev = 0u32;
    let mut e = m.r32(song + 0xFC);
    while e != 0 {
        if m.r8(e + 8) as u32 == key {
            let note = m.r8(e + 9) as u32;
            send(m, h, dev, ch | 0x90, note, 0, 3);
            let next = m.r32(e + 0xE);
            if prev == 0 {
                m.w32(link, next);
                if next == 0 {
                    m.w32(song + 0x100, 0);
                }
            } else {
                if next == 0 {
                    m.w32(song + 0x100, prev);
                }
                m.w32(link, next);
            }
            m.w8(e + 9, 0xFF);
            m.w8(e + 8, 0xFF);
        } else {
            prev = e;
            link = e + 0xE;
        }
        e = m.r32(e + 0xE);
    }
}

/// FEh: HMI's markers.
fn marker(m: &mut Machine, h: &mut impl SosHooks, song: u32, t: u32, d1: u32) -> u32 {
    let p = m.r32(t + 0x5B);
    match d1 {
        0x10 => {
            advance(m, t, m.r8(p.wrapping_add(4)) as u32 + 9);
            1
        }
        0x11 | 0x13 => {
            let (cb, skip) = if d1 == 0x11 { (0x122, 8) } else { (0x126, 0xC) };
            if d1 == 0x13 {
                let counter = t.wrapping_add(m.r32(p.wrapping_add(8)));
                let c = m.r8(counter);
                if c == 0 {
                    advance(m, t, 0xC);
                    return 1;
                }
                if c != 0xFF {
                    m.w8(counter, c.wrapping_sub(1));
                }
            }
            if let Some(r) = jump_callback(m, h, song, cb) {
                if r != 0 {
                    return 0;
                }
                advance(m, t, skip);
                return 1;
            }
            let p = m.r32(t + 0x5B);
            m.w32(t + 0x5B, t.wrapping_add(m.r32(p.wrapping_add(4))).wrapping_add(4));
            let ch = m.r16(t + 0x7B) as u32 | 0xB0;
            event(m, h, song, t, ch as u16 as i16 as i32 as u32, 0x6C, 0, 0, 0);
            if !muted(m, t) {
                replay(m, h, t);
            }
            let p = m.r32(t + 0x5B);
            m.w32(t + 0x5B, p.wrapping_add(m.r8(p) as u32 + 1));
            let p = m.r32(t + 0x5B);
            m.w32(t + 0x4F, m.r32(p));
            m.w32(t + 0x5B, p.wrapping_add(4));
            let p = m.r32(t + 0x5B);
            let n = varlen(m, p, t + 0x53);
            m.w32(t + 0x5B, p.wrapping_add(n));
            0
        }
        0x12 | 0x14 => {
            m.w8(p.wrapping_add(2), m.r8(p.wrapping_add(3)));
            advance(m, t, 4);
            1
        }
        0x15 | 0x16 => {
            let (cb, skip) = if d1 == 0x15 { (0x126, 8) } else { (0x122, 4) };
            if d1 == 0x15 {
                let counter = t.wrapping_add(m.r32(p.wrapping_add(4)));
                let c = m.r8(counter);
                if c == 0 {
                    advance(m, t, 8);
                    return 1;
                }
                if c != 0xFF {
                    m.w8(counter, c.wrapping_sub(1));
                }
            }
            if let Some(r) = jump_callback(m, h, song, cb) {
                if r != 0 {
                    return 0;
                }
                advance(m, t, skip);
                return 1;
            }
            let p = m.r32(t + 0x5B);
            let to = m.r16(p.wrapping_add(2)) as i16 as i32 as u32;
            song_jump(m, h, song, to);
            m.w32(song + 0xCA, m.r32(t + 0x4F));
            0
        }
        _ => 1,
    }
}

/// B1437: the song to label `to`: each track with a channel record
/// (+21h bit 10h) that has the label (B1521) is put back into the active
/// list (A7593, +E6h counting it) and locks its channel again (B0h 69h 1,
/// its pointer kept round it). 1 when the song isn't playing (+20h bit
/// 15).
pub fn song_jump(m: &mut Machine, h: &mut impl SosHooks, song: u32, to: u32) -> u32 {
    if m.r16(song + 0x20) & 0x8000 == 0 {
        return 1;
    }
    let mut p = m.r32(song + 0xE8);
    let mut i = 0u32;
    while sx16(m, song + 0xE4) > i {
        let t = m.r32(p);
        p = p.wrapping_add(4);
        i += 1;
        if m.r8(t + 0x21) & 0x10 == 0 || track_jump(m, h, t, to) != 0 {
            continue;
        }
        if m.r16(t + 0x20) & 0x8000 != 0 || m.r8(t + 0x21) & 0x10 == 0 {
            continue;
        }
        activate(m, song, t);
        m.w16(song + 0xE6, m.r16(song + 0xE6).wrapping_add(1));
        let at = m.r32(t + 0x5B);
        event(m, h, song, t, 0xB0, 0x69, 1, 0, 0);
        m.w32(t + 0x5B, at);
    }
    0
}

/// B1521: the track to its label `to` (+63h: a count byte, then 6-byte
/// entries, a word label and the offset of the event past it): notes off
/// (B0h 6Ch), the controller list there replayed unless muted, the delta
/// after it read, [18BA98] set. 1 when the track has no such label.
fn track_jump(m: &mut Machine, h: &mut impl SosHooks, t: u32, to: u32) -> u32 {
    let mut q = m.r32(t + 0x63);
    if q == 0 {
        return 1;
    }
    let n = m.r8(q) as u32;
    q = q.wrapping_add(1);
    let mut i = 0;
    while i < n && sx16(m, q) != to {
        q = q.wrapping_add(6);
        i += 1;
    }
    if i == n {
        return 1;
    }
    m.w32(t + 0x5B, m.r32(q.wrapping_add(2)).wrapping_add(4));
    let ch = m.r16(t + 0x7B) as u32 | 0xB0;
    event(m, h, m.r32(t + 0x43), t, ch as u16 as i16 as i32 as u32, 0x6C, 0, 0, 0);
    if !muted(m, t) {
        replay(m, h, t);
    }
    let p = m.r32(t + 0x5B);
    m.w32(t + 0x5B, p.wrapping_add(m.r8(p) as u32 + 1));
    let p = m.r32(t + 0x5B);
    m.w32(t + 0x4F, m.r32(p));
    m.w32(t + 0x5B, p.wrapping_add(4));
    let p = m.r32(t + 0x5B);
    let n = varlen(m, p, t + 0x53);
    m.w32(t + 0x5B, p.wrapping_add(n));
    m.w32(0x18_BA98, 1);
    0
}

/// A branch or loop's callback: None when unset or it returned nonzero
/// (the jump is taken); Some(0) to skip the marker, Some(1) to stall
/// (the callback set [18BA98]).
fn jump_callback(m: &mut Machine, h: &mut impl SosHooks, song: u32, off: u32) -> Option<u32> {
    if m.r32(song + off) == 0 {
        return None;
    }
    m.w32(0x18_BA98, 0);
    match callback(m, h, song, off) {
        Some(0) => Some((m.r32(0x18_BA98) != 0) as u32),
        _ => None,
    }
}

/// FFh 2Fh: the track ends: out of the active list; with none left the
/// song stops (A2857) and +11Eh's callback runs.
fn end_track(m: &mut Machine, h: &mut impl SosHooks, song: u32, t: u32) {
    m.w8(t + 0x21, m.r8(t + 0x21) & 0x7F);
    m.w16(song + 0xE6, m.r16(song + 0xE6).wrapping_sub(1));
    if muted(m, t) {
        lock_remove(m, t);
    }
    let next = m.r32(t + 0x8D);
    let prev = m.r32(t + 0x91);
    if prev == song + 0xEC {
        m.w32(song + 0xEC, next);
        if next != 0 {
            m.w32(next + 0x91, song + 0xEC);
        }
        if next == 0 {
            m.w32(song + 0xF0, 0);
        }
    } else {
        m.w32(prev + 0x8D, next);
        if next == 0 {
            m.w32(song + 0xF0, prev);
        } else {
            m.w32(next + 0x91, prev);
        }
    }
    if m.r32(song + 0xEC) == 0 {
        let slot = sx16(m, song + 0xC8);
        h.call(m, 0xA_2857, &[slot]);
        callback(m, h, song, 0x11E);
    }
}

/// A7416: the track onto the lock list, after those of no higher +77h
/// (once: +20h bit 20h marks it queued).
fn lock_push(m: &mut Machine, t: u32) {
    if m.r32(LOCKS) == 0 {
        m.w32(LOCKS, t);
        m.w32(t + 0x95, 0);
    } else {
        let mut link = LOCKS;
        let mut cur = m.r32(LOCKS);
        while cur != 0 && m.r16(cur + 0x77) as i16 <= m.r16(t + 0x77) as i16 {
            link = cur + 0x95;
            cur = m.r32(cur + 0x95);
        }
        if m.r8(t + 0x20) & 0x20 == 0 {
            m.w32(t + 0x95, m.r32(link));
            m.w32(link, t);
        }
    }
    m.w8(t + 0x20, m.r8(t + 0x20) | 0x20);
}

/// A74BB: the first queued track that's playing (+20h 8000h) or muted
/// (10h) taken off the lock list; 0 when none.
fn lock_pop(m: &mut Machine) -> u32 {
    let mut t = m.r32(LOCKS);
    while t != 0 && m.r16(t + 0x20) & 0x8010 == 0 {
        t = m.r32(t + 0x95);
    }
    if t != 0 {
        m.w32(LOCKS, m.r32(t + 0x95));
        m.w8(t + 0x20, m.r8(t + 0x20) & 0xDF);
    }
    t
}

/// A751F: the track taken off the lock list, if on it.
fn lock_remove(m: &mut Machine, t: u32) -> u32 {
    let mut link = LOCKS;
    let mut cur = m.r32(LOCKS);
    while cur != 0 && cur != t {
        link = cur + 0x95;
        cur = m.r32(cur + 0x95);
    }
    if cur != 0 {
        m.w32(link, m.r32(cur + 0x95));
        m.w8(t + 0x20, m.r8(t + 0x20) & 0xDF);
    }
    cur
}

/// AB7B7: a channel record for the track's group: a free one, or the
/// lowest-priority one stolen (its tracks notes-off and queued); with
/// none, the track is queued. Channel 9 takes record 9.
pub fn lock(m: &mut Machine, h: &mut impl SosHooks, t: u32) -> u32 {
    if t == 0 {
        return 0;
    }
    let base = m.r32(DEVICES + 4 + sx16(m, t + 0x5F).wrapping_mul(DEVICE));
    let n = m.r8(base) as u32;
    let recs = base + 1;
    if m.r16(t + 0x79) == 9 {
        m.w16(t + 0x7B, 9);
        m.w8(t + 0x20, m.r8(t + 0x20) & 0xEF);
        m.w32(t + 0x81, base + 0x145);
        return 0;
    }
    if !muted(m, t) {
        return 0;
    }
    let mut free = 0;
    while free < n && m.r8(recs + free * 0x24 + 1) & 0x80 != 0 {
        free += 1;
    }
    let mut count = 0u32;
    if free < n {
        let r = recs + free * 0x24;
        let group = m.r32(t + 0x85);
        let k = m.r8(group) as u32;
        if m.r8(m.r32(t + 0x89) + 0x21) & 4 != 0 {
            m.w8(r + 1, m.r8(r + 1) | 4);
        }
        let mut last = t;
        for i in 0..k {
            last = m.r32(group + 1 + i * 4);
            m.w32(last + 0x81, r);
            m.w8(last + 0x20, m.r8(last + 0x20) & 0xEF);
            if m.r16(last + 0x20) & 0x8000 != 0 {
                count += 1;
            }
            m.w8(r + 1, m.r8(r + 1) | 0x80);
            m.w16(last + 0x7B, m.r16(r + 8));
            let first = m.r32(last + 0x89);
            m.w8(first + 0x21, m.r8(first + 0x21) & 0xFB);
        }
        m.w32(r + 4, count);
        m.w32(r + 0xC, m.r32(last + 0x43));
        m.w32(r + 0x10, sx16(m, last + 0x77));
        m.w32(r + 0x20, m.r32(last + 0x85));
        replay_all(m, h, last);
        return 0;
    }
    // none free: the record of the highest +10h above the track's
    // priority (not held, bit 4), or with the group held the lowest at or
    // below 9
    let mut best = sx16(m, t + 0x77);
    let mut found = None;
    for i in 0..n {
        let r = recs + i * 0x24;
        if best < m.r32(r + 0x10) && m.r8(r + 1) & 4 == 0 {
            best = m.r32(r + 0x10);
            found = Some(r);
        }
    }
    if m.r8(m.r32(t + 0x89) + 0x21) & 4 != 0 {
        best = 9;
        for i in 0..n {
            let r = recs + i * 0x24;
            if m.r8(r + 1) & 4 == 0 && m.r32(r + 0x10) <= best {
                best = m.r32(r + 0x10);
                found = Some(r);
            }
        }
    }
    let Some(r) = found else {
        if m.r8(t + 0x20) & 0x20 == 0 {
            lock_push(m, t);
        }
        return 1;
    };
    let held = m.r32(r + 0x20);
    let k = m.r8(held) as u32;
    for i in 0..k {
        let u = m.r32(held + 1 + i * 4);
        lock_push(m, u);
        let ch = (m.r16(u + 0x7B) | 0xB0) as i16 as i32 as u32;
        let s = m.r32(u + 0x43);
        event(m, h, s, u, ch, 0x6C, 0, 0, 0);
        m.w8(u + 0x20, m.r8(u + 0x20) | 0x10);
    }
    m.w16(t + 0x7B, m.r16(r + 8));
    let ch = (m.r16(t + 0x7B) | 0xB0) as i16 as i32 as u32;
    let s = m.r32(t + 0x43);
    event(m, h, s, t, ch, 0x6C, 0, 0, 0);
    m.w32(r + 0xC, m.r32(t + 0x43));
    m.w32(r + 0x10, sx16(m, t + 0x77));
    m.w32(r + 0x20, m.r32(t + 0x85));
    let group = m.r32(t + 0x85);
    let k = m.r8(group) as u32;
    if m.r8(m.r32(t + 0x89) + 0x21) & 4 != 0 {
        m.w8(r + 1, m.r8(r + 1) | 4);
    }
    for i in 0..k {
        let u = m.r32(group + 1 + i * 4);
        m.w16(u + 0x7B, m.r16(r + 8));
        m.w32(u + 0x81, r);
        m.w16(u + 0x20, m.r16(u + 0x20) & 0xFBEF);
        if m.r16(t + 0x20) & 0x8000 != 0 {
            count += 1;
        }
    }
    m.w32(r + 4, count);
    replay_all(m, h, t);
    0
}

/// ABBD8: the track lets its record go; the last one out frees it and
/// the next queued track takes a record.
fn unlock(m: &mut Machine, h: &mut impl SosHooks, t: u32) {
    let r = m.r32(t + 0x81);
    if m.r32(r + 8) == 0xFFFF_FFFF {
        return;
    }
    m.w8(t + 0x20, m.r8(t + 0x20) | 0x10);
    m.w32(r + 4, m.r32(r + 4).wrapping_sub(1));
    if m.r32(r + 4) == 0 {
        m.w8(r + 1, m.r8(r + 1) & 0x7B);
        let next = lock_pop(m);
        lock(m, h, next);
    }
}

/// ABC2C: B0h 79h, then every cached controller the song maps (+26h) and
/// the cache holds (not FFh) sent again: 07h as a volume, 68h the
/// program, 69h the bend, 6Ah aftertouch, 6Bh pressure.
fn replay_all(m: &mut Machine, h: &mut impl SosHooks, t: u32) {
    let dev = sx16(m, t + 0x5F);
    let ch = m.r16(t + 0x7B) as u32;
    send(m, h, dev, ch | 0xB0, 0x79, 0, 3);
    let cache = m.r32(t + 0x7D);
    let song = m.r32(t + 0x43);
    let mut k = 0u32;
    for c in 0..0x7F {
        if m.r8(song + 0x26 + c) == 0xFF {
            continue;
        }
        let v = m.r8(cache.wrapping_add(k)) as u32;
        if v != 0xFF {
            match c {
                7 => {
                    let rec = m.r32(t + 0x81);
                    m.w32(rec + 0x14, v);
                    let vol = volume(m, song, rec, v);
                    m.w32(rec + 0x1C, vol);
                    send(m, h, dev, ch | 0xB0, c, vol, 3);
                }
                0x68 => send(m, h, dev, ch | 0xC0, v, 0, 2),
                0x69 => send(m, h, dev, ch | 0xE0, 0, v, 3),
                0x6A => send(m, h, dev, ch | 0xA0, v, 0, 3),
                0x6B => send(m, h, dev, ch | 0xD0, v, 0, 2),
                _ => send(m, h, dev, ch | 0xB0, c, v, 3),
            }
        }
        k += 1;
    }
}

/// ABE82: the controller list at the track's pointer (a byte count, then
/// controller and value pairs) replayed where the track's masks allow.
fn replay(m: &mut Machine, h: &mut impl SosHooks, t: u32) {
    let dev = sx16(m, t + 0x5F);
    let ch = m.r16(t + 0x7B) as u32;
    let song = m.r32(t + 0x43);
    let mut p = m.r32(t + 0x5B);
    let n = m.r8(p) as u32 >> 1;
    p = p.wrapping_add(1);
    for i in 0..n {
        let c = m.r8(p) as u32;
        let v_at = p.wrapping_add(1);
        // the mask's bit: 1 << (c & 20h), which the shift count wraps to bit 0
        if m.r32(t + 0x67 + (c >> 5) * 4) & 1 == 0 {
            p = p.wrapping_add(2);
            continue;
        }
        let slot = m.r32(t + 0x7D).wrapping_add(m.r8(song + c + 0x26) as u32);
        m.w8(slot, m.r8(v_at));
        let v = m.r8(v_at) as u32;
        match c {
            7 => {
                p = p.wrapping_add(2);
                let rec = m.r32(t + 0x81);
                m.w32(rec + 0x14, v);
                let vol = volume(m, song, rec, v);
                m.w32(rec + 0x1C, vol);
                send(m, h, dev, ch | 0xB0, i, vol, 3);
            }
            0x68 => {
                p = p.wrapping_add(2);
                send(m, h, dev, ch | 0xC0, v, 0, 2);
            }
            0x69 => {
                p = p.wrapping_add(2);
                send(m, h, dev, ch | 0xE0, 0, v, 3);
            }
            0x6A => {
                let d1 = m.r8(p.wrapping_add(2)) as u32;
                p = p.wrapping_add(3);
                send(m, h, dev, ch | 0xA0, d1, v, 3);
            }
            0x6B => {
                p = p.wrapping_add(2);
                send(m, h, dev, ch | 0xD0, v, 0, 2);
            }
            _ => {
                p = p.wrapping_add(2);
                send(m, h, dev, ch | 0xB0, c, v, 3);
            }
        }
    }
}

/// 9E61A: timer slot `slot` removed; the PIT set for the fastest rate
/// left (FF00h, the BIOS chain, doesn't count; FFFFh with none), each
/// live slot's step recomputed for it and its accumulator cleared.
pub fn timer_remove(m: &mut Machine, h: &mut impl SosHooks, slot: u32) {
    m.w32(CALLBACKS.wrapping_add(slot.wrapping_mul(4)), 0);
    let mut fastest = 0u32;
    for i in 0..16 {
        let r = m.r32(RATES + i * 4);
        if m.r32(CALLBACKS + i * 4) != 0 && r > fastest && r != 0xFF00 {
            fastest = r;
        }
    }
    // 9E7E2: the divisor kept, the PIT programmed
    let div = if fastest == 0 { 0xFFFF } else { 0x12_34DC / fastest };
    m.w32(PIT, div);
    h.call(m, 0xA_3C53, &[div]);
    if m.r8(TIMER_FLAGS) & 1 != 0 {
        h.call(m, 0xA_3D54, &[]);
    }
    for i in 0..16 {
        if m.r32(CALLBACKS + i * 4) == 0 {
            continue;
        }
        let r = m.r32(RATES + i * 4);
        let step = if r == 0xFF00 {
            if m.r32(PIT) == 0xFFFF { 0x1_0000 } else { 0x12_3333 / (0x12_34DC / m.r32(PIT)) }
        } else {
            (r << 16) / (0x12_34DC / m.r32(PIT))
        };
        m.w32(STEPS + i * 4, step);
        m.w32(ACCS + i * 4, 0);
    }
    if m.r8(TIMER_FLAGS) & 1 != 0 {
        h.call(m, 0xA_3D80, &[]);
    }
}

/// A2857: song `slot` stopped: its timer slot removed (unless -1, whose
/// song entry is written regardless: [18B6B8], the last accumulator),
/// then, still playing, every track's notes off and its record let go
/// (AC0ED) and the song rewound (A067D). 0, or 0Ah (no song) / 19h (not
/// loaded or not playing).
pub fn stop(m: &mut Machine, h: &mut impl SosHooks, slot: u32) -> u32 {
    if slot >= 32 {
        return 0xA;
    }
    let song = m.r32(SONGS + slot * 4);
    if song == 0 {
        return 0xA;
    }
    if m.r8(song + 0x21) & 0x10 == 0 || m.r8(song + 0x21) & 0x80 == 0 {
        return 0x19;
    }
    let t = sx16(m, song + 0xC6);
    if t != 0xFFFF_FFFF {
        timer_remove(m, h, t);
    }
    let t = sx16(m, song + 0xC6);
    m.w32(SLOT_SONGS.wrapping_add(t.wrapping_mul(4)), 0xFF);
    m.w16(song + 0xC6, 0xFFFF);
    if m.r8(song + 0x21) & 0x80 != 0 {
        all_off(m, h, slot);
        m.w8(song + 0x21, m.r8(song + 0x21) & 0x7F);
        let s = sx16(m, song + 0xC8);
        rewind(m, h, s);
    }
    0
}

/// AC0ED: every track of song `slot`, group by group: off the lock list,
/// B0h 6Ch (its notes off), and its record let go unless muted.
fn all_off(m: &mut Machine, h: &mut impl SosHooks, slot: u32) {
    let song = m.r32(SONGS.wrapping_add(slot.wrapping_mul(4)));
    let mut p = m.r32(song + 0xF8);
    let groups = m.r8(p) as u32;
    p = p.wrapping_add(1);
    for _ in 0..groups {
        let n = m.r8(p) as u32;
        p = p.wrapping_add(1);
        for _ in 0..n {
            let t = m.r32(p);
            lock_remove(m, t);
            event(m, h, song, t, 0xB0, 0x6C, 0, 0, 0);
            if !muted(m, t) {
                unlock(m, h, t);
            }
            p = p.wrapping_add(4);
        }
    }
}

/// A067D: song `slot` rewound: volume 7Fh, counters, lists and the
/// note-off list cleared, its tracks set up again (A724F) and the active
/// list rebuilt, the note list filled with FFh. 0, 0Ah, 18h (not loaded)
/// or 1Ah (no track set up).
pub fn rewind(m: &mut Machine, h: &mut impl SosHooks, slot: u32) -> u32 {
    if slot >= 32 {
        return 0xA;
    }
    if m.r8(m.r32(SONGS + slot * 4).wrapping_add(0x21)) & 0x10 == 0 {
        return 0x18;
    }
    let song = m.r32(SONGS + slot * 4);
    if song == 0 {
        return 0xA;
    }
    m.w16(song + 0x106, 0x7F);
    m.w16(song + 0x104, 0);
    m.w32(song + 0xCA, 0);
    m.w32(song + 0xCE, 0);
    m.w16(song + 0xE6, 0);
    m.w32(song + 0xEC, 0);
    m.w32(song + 0xF0, 0);
    m.w32(song + 0xFC, 0);
    m.w32(song + 0x100, 0);
    let mut i = 0u32;
    while i < sx16(m, song + 0xE4) {
        let t = m.r32(m.r32(song + 0xE8).wrapping_add(i * 4));
        if track_init(m, h, song, t) == 0 {
            m.w16(song + 0xE6, m.r16(song + 0xE6).wrapping_add(1));
            activate(m, song, t);
        }
        i += 1;
    }
    // A1944: memset
    let notes = m.r32(song + 0xDE);
    let n = sx16(m, song + 0xE2).wrapping_mul(0x12);
    for k in 0..n {
        m.w8(notes.wrapping_add(k), 0xFF);
    }
    if m.r16(song + 0xE6) == 0 { 0x1A } else { 0 }
}

/// A0517: song `slot` unloaded: (a track on an A005h device goes to
/// A545A first, which can refuse) its slot cleared, the note list and the
/// channel table freed (A5FED, sized as allocated: the tracks are set up
/// again to count them), the song marked unloaded (+21h bit 10h). 0, 0Ah,
/// or 1 when refused.
pub fn unload(m: &mut Machine, h: &mut impl SosHooks, slot: u32) -> u32 {
    if slot >= 32 {
        return 0xA;
    }
    let song = m.r32(SONGS + slot * 4);
    if song == 0 {
        return 0xA;
    }
    let mut i = 0u32;
    while i < sx16(m, song + 0xE4) {
        let t = m.r32(m.r32(song + 0xE8).wrapping_add(i * 4));
        let dev = sx16(m, t + 0x5F);
        if m.r8(t + 0x21) & 0x10 != 0
            && m.r32(DEVICES.wrapping_add(dev.wrapping_mul(DEVICE))) == 0xA005
            && h.call(m, 0xA_545A, &[dev, t]) != 0
        {
            return 1;
        }
        i += 1;
    }
    m.w32(SONGS + slot * 4, 0);
    let notes = m.r32(song + 0xDE);
    let size = sx16(m, song + 0xE2).wrapping_mul(0x12);
    h.free(m, notes, size);
    let mut n = 0u32;
    let mut i = 0u32;
    while i < sx16(m, song + 0xE4) {
        let t = m.r32(m.r32(song + 0xE8).wrapping_add(i * 4));
        if track_init(m, h, song, t) == 0 {
            n = n.wrapping_add(1);
        }
        i += 1;
    }
    let table = m.r32(song + 0xF8);
    h.free(m, table, n.wrapping_mul(5).wrapping_add(1));
    m.w8(song + 0x21, m.r8(song + 0x21) & 0xEF);
    0
}

/// A2941: 0 while song `slot` plays, 1 when it doesn't, 0Ah without one.
pub fn done(m: &Machine, slot: u32) -> u32 {
    if slot >= 32 {
        return 0xA;
    }
    let song = m.r32(SONGS + slot * 4);
    if song == 0 {
        0xA
    } else if m.r8(song + 0x21) & 0x80 == 0 {
        1
    } else {
        0
    }
}

/// A1A2B: song `slot`'s volume (+106h) `v`: unless +20h bit 1, each
/// channel group's first unmuted track's record gets its 07h volume again
/// (raw +14h scaled by `v`, the master volume and +18h) and sends it.
pub fn song_volume(m: &mut Machine, h: &mut impl SosHooks, slot: u32, v: u32) -> u32 {
    if slot >= 32 {
        return 0xA;
    }
    let song = m.r32(SONGS + slot * 4);
    if song == 0 {
        return 0xA;
    }
    m.w16(song + 0x106, v as u16);
    if m.r8(song + 0x20) & 1 != 0 {
        return 0;
    }
    let mut p = m.r32(song + 0xF8);
    let groups = m.r8(p) as u32;
    p = p.wrapping_add(1);
    for _ in 0..groups {
        let n = m.r8(p) as u32;
        p = p.wrapping_add(1);
        let mut q = p;
        for _ in 0..n {
            let t = m.r32(q);
            if !muted(m, t) {
                let rec = m.r32(t + 0x81);
                let a = m.r32(rec + 0x14).wrapping_mul(v) / 0x7F;
                let a = a.wrapping_mul(m.r32(VOLUME)) / 0x7F;
                let a = a.wrapping_mul(m.r32(rec + 0x18)) / 0x7F;
                m.w32(rec + 0x1C, a);
                if m.r32(rec + 8) != 0xFFFF_FFFF {
                    let status = m.r32(rec + 8) | 0xB0;
                    send(m, h, sx16(m, t + 0x5F), status, 7, a, 3);
                }
                break;
            }
            q = q.wrapping_add(4);
        }
        p = p.wrapping_add(n * 4);
    }
    0
}

/// A1D3C: the master volume, and every loaded song's volume sent again.
pub fn master_volume(m: &mut Machine, h: &mut impl SosHooks, v: u32) {
    m.w32(VOLUME, v);
    for i in 0..32 {
        let song = m.r32(SONGS + i * 4);
        if song != 0 {
            let sv = sx16(m, song + 0x106);
            song_volume(m, h, i, sv);
        }
    }
}

/// The digital drivers' structures, by driver: [18B52C + drv*4].
pub const DIGITAL: u32 = 0x18_B52C;

/// The digital driver `drv`'s sample `hd` (F0h-byte entries from its
/// structure's +58h), or None with no driver.
fn sample(m: &Machine, drv: u32, hd: u32) -> Option<u32> {
    let d = m.r32(DIGITAL.wrapping_add(drv.wrapping_mul(4)));
    if d == 0 {
        return None;
    }
    Some(m.r32(d.wrapping_add(0x58)).wrapping_add(hd.wrapping_mul(0xF0)))
}

/// A2460: has digital driver `drv`'s sample `hd` finished (1: bit 80h
/// of its +21h clear)? 0Ah with no driver or a null sample.
pub fn sample_done(m: &Machine, drv: u32, hd: u32) -> u32 {
    match sample(m, drv, hd) {
        Some(s) if s != 0 => (m.r8(s.wrapping_add(0x21)) & 0x80 == 0) as u32,
        _ => 0xA,
    }
}

/// A2687: stop digital driver `drv`'s sample `hd`: while it plays (bit
/// 80h of +21h), bit 40h set for the driver to stop it. 0, or 0Ah with no
/// driver (a null sample isn't checked: kept).
pub fn sample_stop(m: &mut Machine, drv: u32, hd: u32) -> u32 {
    let Some(s) = sample(m, drv, hd) else { return 0xA };
    let f = s.wrapping_add(0x21);
    if m.r8(f) & 0x80 != 0 {
        m.w8(f, m.r8(f) | 0x40);
    }
    0
}
