//! HMI's "MIDI Driver For OPL3" (HMIMDRV.386, driver ID A009h): MIDI
//! messages in, OPL3 register writes out - the driver Daggerfall's SOS
//! library loads for an FM card.
//!
//! The driver is compiled 32-bit C running in its own segments (code 30h,
//! data 28h, both based where SOS loaded it). Its state is a set of arrays
//! at fixed offsets in its own image, and several writes index past one
//! array into the next (controller reset 79h fills per-voice arrays at
//! channel index, the sustain lists of the high channels reach the
//! operator tables), so the port keeps the image itself - copied from the
//! player's HMIMDRV.386 - and works on the same offsets. The two banks
//! (MELODIC.BNK, DRUM.BNK) are separate buffers, converted in place as the
//! driver does (0CD6h).
//!
//! Output is the OPL port write stream: (port offset 0..3 from 388h,
//! value) pairs, exactly as the driver's OUTs. Feeding them to an OPL3
//! emulator is the front end's business.
//!
//! Entry points as SOS calls them: [`Opl3Driver::init`] (54Ah, with the
//! port word 0, so 1CECh's port check fails and the image's own port 388h
//! stays), [`Opl3Driver::set_bank`] (602h, melodic then drum),
//! [`Opl3Driver::send`] (68Bh, one MIDI message).
//!
//! Kept quirks: 1B5Fh takes the bend range of the VOICE (2D1Ch[voice]) in
//! its downward branch and of the channel elsewhere; note numbers below 12
//! wrap to huge table indexes there, and its octave loop then subtracts 12
//! about 357 million times (the port computes the remainder); channel
//! volume (07h) writes one side of the stereo pair, chosen by the
//! channel's pan, and pan (0Ah) the other; note-on writes each release
//! register five times.

/// One write: OPL port offset from 388h (0..3) and the byte.
pub type Write = (u8, u8);

/// Where the driver's tables and state live in its image.
mod at {
    pub const DETECTED: usize = 0x2BF8;
    pub const MEL_COUNT: usize = 0x2BFC;
    pub const MEL_LOADED: usize = 0x2C16;
    pub const DRUM_LOADED: usize = 0x2C2C;
    pub const BEND_AT_ON: usize = 0x2C34;
    pub const PROGRAM: usize = 0x2C38; // [ch] dword
    pub const VOICE_CH: usize = 0x2C78; // [voice] dword
    pub const BEND: usize = 0x2C9C; // [ch] dword
    pub const BENDING: usize = 0x2CDC; // [ch] dword
    pub const RANGE: usize = 0x2D1C; // [ch] dword
    pub const CH_VOL: usize = 0x2D60; // [ch] dword
    pub const VEL: usize = 0x2DA0; // [voice] dword
    pub const VOL_SET: usize = 0x2DC4; // [ch] dword
    pub const SUSTAIN: usize = 0x2E04; // [ch] dword
    pub const SCRATCH: usize = 0x2E4E;
    pub const PORT_ARG: usize = 0x2E60;
    pub const PORT_PTR: usize = 0x2E64;
    pub const PAN: usize = 0x2E68; // [ch] dword
    pub const PAN_SET: usize = 0x2EA8; // [ch] dword
    pub const HELD: usize = 0x2EE8; // [ch] dword: deferred note-offs
    pub const HELD_LIST: usize = 0x2F28; // [ch*60h + i*3]: note, vel, ch
    pub const NEXT_BANK: usize = 0x352C;
    pub const PORT: usize = 0x3530;
    pub const LEVEL: usize = 0x3548; // [operator] 40h register
    pub const RELEASE: usize = 0x3568; // [operator] 80h register
    pub const FNUM: usize = 0x3578; // [voice] A0h register
    pub const BLOCK: usize = 0x3581; // [voice] B0h register
    pub const RHYTHM: usize = 0x359C;
    pub const LOADED: usize = 0x359D; // [11]
    pub const PORT_SEEN: usize = 0x35B3;
    pub const OPL3: usize = 0x35B7;
    pub const RHYTHM_ON: usize = 0x35B8;
    pub const NOTE: usize = 0x35A8; // [voice] byte, 0 = free
    pub const OPS: usize = 0x35B9; // [voice*2] modulator, [voice*2+1] carrier
    pub const ATTEN: usize = 0x35D0; // [vel/2]
    pub const FREQ: usize = 0x35E4; // [note] dword
    pub const SEMI: usize = 0x3614; // [semitone] dword (1B5F)
    pub const FNUM_LO: usize = 0x37AC; // [range] dword
    pub const FNUM_OCT: usize = 0x37B0; // [11 - octave] dword
}

/// The driver's image size in memory (the DPMI block SOS allocates).
pub const IMAGE: usize = 0x3861;
/// The OPL3 driver's ID in HMIMDRV.386.
pub const ID: u32 = 0xA009;

#[derive(Clone)]
pub struct Opl3Driver {
    m: Vec<u8>,
    banks: [Vec<u8>; 2],
    mel_data: usize,
    drum_names: usize,
    drum_data: usize,
    pub writes: Vec<Write>,
}

/// A driver's image from HMIMDRV.386: records of a 30h-byte header (name,
/// +24h image length, +28h driver ID) and the image; the first record at
/// the offset in +24h of the file's header.
pub fn find_image(file: &[u8], id: u32) -> Option<Vec<u8>> {
    let d = |o: usize| file.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let mut rec = d(0x24)? as usize;
    while rec + 0x30 <= file.len() {
        let len = d(rec + 0x24)? as usize;
        if d(rec + 0x28)? == id {
            let mut img = file.get(rec + 0x30..rec + 0x30 + len)?.to_vec();
            img.resize(IMAGE.max(len), 0);
            return Some(img);
        }
        rec += 0x30 + len;
    }
    None
}

impl Opl3Driver {
    /// The driver as loaded, before its init.
    pub fn new(image: Vec<u8>) -> Opl3Driver {
        Opl3Driver { m: image, banks: [Vec::new(), Vec::new()], mel_data: 0, drum_names: 0, drum_data: 0, writes: Vec::new() }
    }

    /// The driver from the player's HMIMDRV.386 bytes.
    pub fn from_file(file: &[u8]) -> Option<Opl3Driver> {
        find_image(file, ID).map(Opl3Driver::new)
    }

    fn r8(&self, o: usize) -> u8 {
        self.m.get(o).copied().unwrap_or(0)
    }
    fn r32(&self, o: usize) -> u32 {
        u32::from_le_bytes([self.r8(o), self.r8(o + 1), self.r8(o + 2), self.r8(o + 3)])
    }
    fn w8(&mut self, o: usize, v: u8) {
        if let Some(b) = self.m.get_mut(o) {
            *b = v;
        }
    }
    fn w32(&mut self, o: usize, v: u32) {
        for (i, b) in v.to_le_bytes().into_iter().enumerate() {
            self.w8(o + i, b);
        }
    }
    /// An address the driver computes with 32-bit wrap.
    fn wrap(base: usize, idx: u32, size: u32) -> usize {
        (base as u32).wrapping_add(idx.wrapping_mul(size)) as usize
    }
    fn bank(&self, b: usize, o: usize) -> u8 {
        self.banks[b].get(o).copied().unwrap_or(0)
    }

    /// 1E60h (side 0) / 1E97h (side 1, port + 2): register, then value.
    fn opl(&mut self, side: u8, reg: u8, val: u8) {
        let port = self.r32(at::PORT).wrapping_add(2 * side as u32);
        let off = port.wrapping_sub(0x388) as u8;
        self.writes.push((off, reg));
        self.writes.push((off.wrapping_add(1), val));
    }
    fn both(&mut self, reg: u8, val: u8) {
        self.opl(0, reg, val);
        self.opl(1, reg, val);
    }

    fn op(&self, voice: usize, carrier: bool) -> u8 {
        self.r8(at::OPS + voice * 2 + carrier as usize)
    }

    /// 54Ah -> 73Ah -> 9C8h with the port word 0: 1CECh rejects it (not
    /// 388h/380h), then 1D8Eh silences every voice.
    pub fn init(&mut self) {
        self.w32(at::PORT_PTR, 0);
        let p = self.r32(at::PORT_PTR);
        self.w32(at::PORT_ARG, p);
        self.check_port(p);
        self.silence();
        self.w32(at::DETECTED, 1);
    }

    /// 1CECh: a port other than 388h/380h is refused (returns 1).
    fn check_port(&mut self, port: u32) -> u8 {
        if port != 0x388 && port != 0x380 {
            return 1;
        }
        self.w32(at::PORT_SEEN, port);
        self.w32(at::PORT, port);
        self.opl(1, 5, 1);
        self.opl(1, 4, 0);
        self.w8(at::RHYTHM, 0);
        self.silence();
        self.w8(at::OPL3, 1);
        0
    }

    /// 1D8Eh: every voice keyed off, rhythm mode set to C0h.
    fn silence(&mut self) {
        for v in 0..9 {
            self.w8(at::BLOCK + v, 0);
            let b = self.r8(at::BLOCK + v);
            self.both(0xB0 + v as u8, b);
        }
        for i in 0..11 {
            self.w8(at::LOADED + i, 0);
        }
        self.w8(at::RHYTHM_ON, 0);
        let r = (self.r8(at::RHYTHM) & 0xC0) | 0xC0;
        self.w8(at::RHYTHM, r);
        self.opl(0, 0xBD, r);
    }

    /// 602h -> B68h: a bank, melodic first then drum (alternating on
    /// 352Ch), converted to register form unless byte 2 is already 'H'.
    pub fn set_bank(&mut self, mut bank: Vec<u8>) {
        if bank.get(2) != Some(&0x48) {
            convert(&mut bank);
        }
        let d = |o: usize| bank.get(o..o + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])) as usize;
        if self.r32(at::NEXT_BANK) == 0 {
            self.w32(at::NEXT_BANK, 1);
            let count = bank.get(8..10).map_or(0, |b| i16::from_le_bytes([b[0], b[1]]));
            self.w32(at::MEL_COUNT, count as i32 as u32);
            self.mel_data = d(0x10);
            self.banks[0] = bank;
            self.w32(at::MEL_LOADED, 1);
            for v in 0..9u8 {
                self.w8(0x2E5E, 0);
                self.w8(0x2E5F, v);
                self.program(0, v);
            }
        } else {
            self.w32(at::NEXT_BANK, 0);
            self.drum_names = d(0x0C);
            self.drum_data = d(0x10);
            self.banks[1] = bank;
            self.w32(at::DRUM_LOADED, 1);
        }
    }

    /// 68Bh -> 7EDh: one MIDI message.
    pub fn send(&mut self, msg: [u8; 3]) {
        let ch = msg[0] & 0x0F;
        match msg[0] & 0xF0 {
            0x90 if msg[2] != 0 => self.note_on(ch, msg[2], msg[1]),
            0x90 | 0x80 => {
                self.w8(at::SCRATCH + 2, ch);
                self.w8(at::SCRATCH, msg[1]);
                self.w8(at::SCRATCH + 1, msg[2]);
                self.note_off(msg[1], msg[2], ch);
            }
            0xC0 => {
                self.w8(at::SCRATCH + 3, msg[1]);
                self.w8(at::SCRATCH + 4, ch);
                self.program(msg[1], ch);
            }
            0xB0 => {
                self.w8(at::SCRATCH + 5, ch);
                self.w8(at::SCRATCH + 6, msg[1]);
                self.w8(at::SCRATCH + 7, msg[2]);
                self.controller(ch, msg[1], msg[2]);
            }
            0xE0 => {
                self.w8(at::SCRATCH + 8, ch);
                self.w8(at::SCRATCH + 9, msg[2]);
                self.bend(ch, msg[2]);
            }
            _ => {}
        }
    }

    /// 18F1h.
    fn program(&mut self, prog: u8, ch: u8) {
        self.w32(at::PROGRAM + ch as usize * 4, prog as u32);
    }

    /// The melodic patch of a channel's program (the 1Eh-byte records).
    fn mel_patch(&self, ch: u32) -> usize {
        let prog = self.r32(Self::wrap(at::PROGRAM, ch, 4));
        (self.mel_data as u32).wrapping_add(prog.wrapping_mul(0x1E)) as usize
    }

    /// 2033h: a free voice, else a voice of a channel not bending, else
    /// the channel (less 9) itself.
    fn alloc(&self, ch: u8) -> u8 {
        for v in 0..9 {
            if self.r8(at::NOTE + v) == 0 {
                return v as u8;
            }
        }
        for c in 0..16u32 {
            if self.r32(at::BENDING + c as usize * 4) == 0 {
                for v in 0..9 {
                    if self.r32(at::VOICE_CH + v * 4) == c {
                        return v as u8;
                    }
                }
            }
        }
        if ch >= 9 {
            ch - 9
        } else {
            ch
        }
    }

    /// 20D8h.
    fn key_off(&mut self, v: usize) {
        if self.r8(at::NOTE + v) == 0 {
            return;
        }
        let b = self.r8(at::BLOCK + v) & 0xDF;
        self.w8(at::BLOCK + v, b);
        self.both(0xB0 + v as u8, b);
        self.w8(at::NOTE + v, 0);
    }

    /// The five release writes note-on makes before loading the patch.
    fn release(&mut self, v: usize) {
        for _ in 0..5 {
            for carrier in [true, false] {
                let op = self.op(v, carrier);
                let r = self.r8(at::RELEASE + op as usize) | 0x0F;
                self.both(0x80 + op, r);
            }
        }
    }

    /// 2162h: a patch into a voice's operators.
    fn load_patch(&mut self, b: usize, p: usize, v: usize) {
        let g = |k: usize| self.bank(b, p.wrapping_add(k));
        let (b0b, b02, b05, b06, b0e, b1c, b18, b0f, b12, b13, b1d) =
            (g(0x0B), g(0x02), g(0x05), g(0x06), g(0x0E), g(0x1C), g(0x18), g(0x0F), g(0x12), g(0x13), g(0x1D));
        let m = self.op(v, false);
        let c = self.op(v, true);
        self.w8(at::RELEASE + c as usize, b13);
        self.w8(at::RELEASE + m as usize, b06);
        self.both(0x20 + m, b0b);
        self.both(0x40 + m, b02);
        self.w8(at::LEVEL + m as usize, b02);
        self.both(0x60 + m, b05);
        self.both(0x80 + m, b06);
        let fb = (b0e & 0x1F) | 0x20;
        self.opl(0, 0xC0 + v as u8, fb);
        self.opl(1, 0xC0 + v as u8, (fb & 0xDF) | 0x10);
        self.both(0xE0 + m, b1c);
        self.both(0x20 + c, b18);
        self.w8(at::LEVEL + c as usize, b0f);
        self.both(0x60 + c, b12);
        self.both(0x80 + c, b13);
        self.both(0xE0 + c, b1d);
        self.w8(at::LOADED + v, 1);
    }

    /// A voice's effective velocity: the channel volume (0..7Fh -> 0..80h)
    /// times the note's velocity.
    fn scaled(&self, ch: u32, v: usize) -> u8 {
        let vol = self.r32(Self::wrap(at::CH_VOL, ch, 4));
        ((vol << 7) / 0x7F).wrapping_mul(self.r32(at::VEL + v * 4)).wrapping_shr(7) as u8
    }

    /// The 40h register of an operator for an effective velocity. `wide`
    /// is the (x << 7) >> 6 the controllers use where note-on shifts once.
    fn level(&self, op: u8, vel: u8, wide: bool) -> u8 {
        let lvl = (self.r8(at::LEVEL + op as usize) & 0x3F) as u32;
        let mut t = 0x40u32.wrapping_sub(self.r8(at::ATTEN + (vel >> 1) as usize) as u32);
        t = if wide { t.wrapping_shl(7) >> 6 } else { t.wrapping_shl(1) };
        t = t.wrapping_mul(0x40u32.wrapping_sub(lvl));
        t = 0x2000u32.wrapping_sub(t) >> 7;
        (t as u8) | (self.r8(at::LEVEL + op as usize) & 0xC0)
    }

    /// EF9h: note-on with a nonzero velocity.
    fn note_on(&mut self, ch: u8, vel: u8, note: u8) {
        if ch >= 0x10 {
            return;
        }
        let drum = ch == 9;
        let v = self.alloc(ch) as usize;
        self.key_off(v);
        self.w32(at::VOICE_CH + v * 4, ch as u32);
        self.release(v);
        let (b, p) = if drum {
            (1, (self.drum_data as u32).wrapping_add(note as u32 * 0x1E) as usize)
        } else {
            (0, self.mel_patch(ch as u32))
        };
        self.load_patch(b, p, v);
        self.w32(at::VEL + v * 4, vel as u32);
        let e = self.scaled(ch as u32, v);
        let conn = self.bank(0, self.mel_patch(ch as u32).wrapping_add(0x0E)) & 1 != 0;
        if conn {
            let m = self.op(v, false);
            let l = self.level(m, e, false);
            self.opl(1, 0x40 + m, l);
            self.opl(0, 0x40 + m, l);
        }
        let c = self.op(v, true);
        let l = self.level(c, e, false);
        self.opl(1, 0x40 + c, l);
        self.opl(0, 0x40 + c, l);
        self.w8(at::NOTE + v, note);
        let pan = self.r8(at::PAN + ch as usize * 4);
        self.pan(ch, pan);
        let idx = if drum { self.bank(1, self.drum_names.wrapping_add(note as usize * 0x0C + 2)) } else { note };
        let f = self.r32(at::FREQ + idx as usize * 4);
        self.freq(v, f);
        if !drum && self.r32(at::BEND_AT_ON) != 0 && self.r32(at::BENDING + ch as usize * 4) != 0 {
            let bend = self.r32(at::BEND + ch as usize * 4);
            let f = self.bend_freq(bend, note as u32, v);
            self.pitch(v, f);
        }
    }

    /// 1695h: note-off (held back while the channel's sustain is down).
    fn note_off(&mut self, note: u8, vel: u8, ch: u8) {
        if ch >= 0x10 {
            return;
        }
        let c = ch as usize;
        let held = self.r32(at::HELD + c * 4);
        if self.r32(at::SUSTAIN + c * 4) != 0 && held < 0x20 {
            let e = Self::wrap(at::HELD_LIST + c * 0x60, held, 3);
            self.w8(e, note);
            self.w8(e + 1, vel);
            self.w8(e + 2, ch);
            self.w32(at::HELD + c * 4, held.wrapping_add(1));
            return;
        }
        for v in 0..9 {
            if self.r8(at::NOTE + v) == note && self.r32(at::VOICE_CH + v * 4) == ch as u32 {
                self.key_off(v);
                self.w8(at::NOTE + v, 0);
            }
        }
    }

    /// 191Ch.
    fn controller(&mut self, ch: u8, ctl: u8, val: u8) {
        let c = ch as usize;
        match ctl {
            0x07 => self.volume(ch, val),
            0x0A => self.pan(ch, val),
            0x40 => {
                self.w32(at::SUSTAIN + c * 4, val as u32);
                if val == 0 {
                    while self.r32(at::HELD + c * 4) != 0 {
                        let n = self.r32(at::HELD + c * 4).wrapping_sub(1);
                        self.w32(at::HELD + c * 4, n);
                        let e = Self::wrap(at::HELD_LIST + c * 0x60, n, 3);
                        let (note, vel, och) = (self.r8(e), self.r8(e + 1), self.r8(e + 2));
                        self.note_off(note, vel, och);
                    }
                }
            }
            0x66 => self.w32(at::RANGE + c * 4, val as u32),
            0x79 => {
                // 1869h: indexes the per-voice velocity array by channel too
                self.w32(at::CH_VOL + c * 4, 0x7F);
                self.w32(at::VEL + c * 4, 0x7F);
                self.w32(at::VOL_SET + c * 4, 0);
                self.w32(at::SUSTAIN + c * 4, 0);
                self.w32(at::BEND + c * 4, 0x40);
                self.w32(at::RANGE + c * 4, 2);
            }
            0x7B => {
                // 1803h
                for v in 0..9 {
                    if self.r32(at::VOICE_CH + v * 4) == ch as u32 {
                        self.key_off(v);
                        self.w8(at::NOTE + v, 0);
                    }
                }
            }
            _ => {}
        }
    }

    /// The side a controller writes, chosen by the channel's pan: `low`
    /// is the side for a pan below 40h.
    fn side(&self, ch: u8, low: u8) -> u8 {
        if self.r32(at::PAN + ch as usize * 4) < 0x40 {
            low
        } else {
            1 - low
        }
    }

    /// 24CBh: channel volume.
    fn volume(&mut self, ch: u8, val: u8) {
        if ch >= 0x10 {
            return;
        }
        let c = ch as usize;
        self.w32(at::CH_VOL + c * 4, val as u32);
        self.w32(at::VOL_SET + c * 4, 1);
        for v in 0..9 {
            if self.r8(at::NOTE + v) == 0 || self.r32(at::VOICE_CH + v * 4) != ch as u32 {
                continue;
            }
            let e = ((val as u32) << 7) / 0x7F;
            let e = e.wrapping_mul(self.r32(at::VEL + v * 4)).wrapping_shr(7) as u8;
            let vc = self.r32(at::VOICE_CH + v * 4);
            if self.bank(0, self.mel_patch(vc).wrapping_add(0x0E)) & 1 != 0 {
                let m = self.op(v, false);
                let l = self.level(m, e, true);
                let s = self.side(ch, 0);
                self.opl(s, 0x40 + m, l);
            }
            let cop = self.op(v, true);
            let l = self.level(cop, e, true);
            let s = self.side(ch, 0);
            self.opl(s, 0x40 + cop, l);
        }
        let pan = self.r8(at::PAN + c * 4);
        self.pan(ch, pan);
    }

    /// 276Dh: pan - the quieter side's levels.
    fn pan(&mut self, ch: u8, p: u8) {
        let c = ch as usize;
        self.w32(at::PAN + c * 4, p as u32);
        self.w32(at::PAN_SET + c * 4, 1);
        let mut q = p;
        if q >= 0x40 {
            q = 0x7F_u8.wrapping_sub(q);
        }
        q = q.wrapping_shl(1);
        for v in 0..9 {
            if self.r8(at::NOTE + v) == 0 || self.r32(at::VOICE_CH + v * 4) != ch as u32 {
                continue;
            }
            let e = (self.r32(at::CH_VOL + c * 4).wrapping_mul(self.r32(at::VEL + v * 4)) >> 7) as u8;
            let e = ((e as u32 * q as u32) >> 7) as u8;
            let cop = self.op(v, true);
            let l = self.level(cop, e, true);
            let s = self.side(ch, 1);
            self.opl(s, 0x40 + cop, l);
            let vc = self.r32(at::VOICE_CH + v * 4);
            if self.bank(0, self.mel_patch(vc).wrapping_add(0x0E)) & 1 != 0 {
                let m = self.op(v, false);
                let l = self.level(m, e, true);
                let s = self.side(ch, 1);
                self.opl(s, 0x40 + m, l);
            }
        }
    }

    /// 1A9Dh: pitch bend (MSB only; channels 9 and up ignored).
    fn bend(&mut self, ch: u8, msb: u8) {
        if ch >= 0x10 || ch == 9 {
            return;
        }
        let c = ch as usize;
        self.w32(at::BEND + c * 4, msb as u32);
        self.w32(at::BENDING + c * 4, 1);
        for v in 0..9 {
            let note = self.r8(at::NOTE + v);
            if note != 0 && self.r32(at::VOICE_CH + v * 4) == ch as u32 {
                let f = self.bend_freq(msb as u32, note as u32, v);
                self.pitch(v, f);
            }
        }
    }

    /// 1B5Fh: a bent note's block/F-number.
    fn bend_freq(&self, bend: u32, note: u32, v: usize) -> u32 {
        let note = note.wrapping_sub(12);
        let oct = note % 12;
        let semi = |n: u32| self.r32(Self::wrap(at::SEMI, n, 4));
        let mut f = semi(note);
        let mut blk = f & 0x1C00;
        let fnum = f & 0x3FF;
        let vch = self.r32(at::VOICE_CH + v * 4);
        let ch_range = self.r32(Self::wrap(at::RANGE, vch, 4));
        if bend < 0x40 {
            let scale = 0x3Fu32.wrapping_sub(bend).wrapping_mul(1000) >> 6;
            let mut d = f.wrapping_sub(semi(note.wrapping_sub(self.r32(at::RANGE + v * 4))));
            if d > 0x2CF {
                d = fnum.wrapping_sub(self.r32(Self::wrap(at::FNUM_LO, ch_range, 4))) & 0x3FF;
            }
            f = f.wrapping_sub(d.wrapping_mul(scale) / 1000);
        } else {
            let scale = bend.wrapping_sub(0x40).wrapping_mul(1000) >> 6;
            let up = semi(note.wrapping_add(ch_range));
            let mut d = up.wrapping_sub(f);
            if d > 0x2CF {
                blk = blk.wrapping_add(0x400);
                f = blk | self.r32(Self::wrap(at::FNUM_OCT, 11u32.wrapping_sub(oct), 4));
                d = up.wrapping_sub(f);
            }
            f = f.wrapping_add(d.wrapping_mul(scale) / 1000);
        }
        f
    }

    /// 2B26h: a voice's frequency, key state kept.
    fn pitch(&mut self, v: usize, f: u32) {
        self.w8(at::FNUM + v, f as u8);
        self.w8(at::BLOCK + v, ((f >> 8) as u8) | 0x20);
        let lo = self.r8(at::FNUM + v);
        self.both(0xA0 + v as u8, lo);
        let hi = self.r8(at::BLOCK + v);
        self.both(0xB0 + v as u8, hi);
    }

    /// 2A0Ah: a voice's frequency, keyed off then on.
    fn freq(&mut self, v: usize, f: u32) {
        self.w8(at::FNUM + v, f as u8);
        self.w8(at::BLOCK + v, ((f >> 8) as u8) | 0x20);
        let lo = self.r8(at::FNUM + v);
        self.both(0xA0 + v as u8, lo);
        let hi = self.r8(at::BLOCK + v);
        self.both(0xB0 + v as u8, hi & 0xDF);
        self.both(0xB0 + v as u8, hi);
    }
}

/// 0CD6h: a bank's 1Eh-byte records packed into register bytes in place
/// (count at +8 less 2 records, from the data offset at +10h), marked 'H'.
pub fn convert(bank: &mut [u8]) {
    if bank.len() < 0x14 {
        return;
    }
    bank[2] = 0x48;
    let count = i16::from_le_bytes([bank[8], bank[9]]) as i32;
    let data = u32::from_le_bytes([bank[0x10], bank[0x11], bank[0x12], bank[0x13]]) as usize;
    let mut i: u32 = 0;
    while ((i & 0xFFFF) as i32) < count - 2 {
        let r = data + i as usize * 0x1E;
        if r + 0x1E > bank.len() {
            break;
        }
        let b = |k: usize, bank: &[u8]| bank[r + k];
        let v = b(0x0B, bank) << 7 | b(0x0C, bank) << 6 | b(0x07, bank) << 5 | b(0x0D, bank) << 4 | b(0x03, bank);
        bank[r + 0x0B] = v;
        bank[r + 0x02] = b(0x02, bank) << 6 | b(0x0A, bank);
        bank[r + 0x05] = b(0x05, bank) << 4 | b(0x08, bank);
        bank[r + 0x06] = b(0x06, bank) << 4 | b(0x09, bank);
        bank[r + 0x0E] = b(0x04, bank).wrapping_shl(1) | b(0x0E, bank);
        bank[r + 0x18] = b(0x18, bank) << 7 | b(0x19, bank) << 6 | b(0x14, bank) << 5 | b(0x1A, bank) << 4 | b(0x10, bank);
        bank[r + 0x0F] = b(0x0F, bank) << 6 | b(0x17, bank);
        bank[r + 0x12] = b(0x12, bank) << 4 | b(0x15, bank);
        bank[r + 0x13] = b(0x13, bank) << 4 | b(0x16, bank);
        i = i.wrapping_add(1);
    }
}
