//! sosez.c's HMISET.CFG reader 1149A over HMI's profile.c: the file read
//! whole into a heap buffer (11A6B), a section found (11D1B), a key's value
//! read (126B4 = 11E36 then 11F93; "0x" values in hex by 12D3B), the
//! buffer freed (11C24) - against the original (harness/gen_hmiset.py).
//!
//! The profile is a 0xB0-byte struct on 1149A's stack (`Profile` here):
//! +4 the path (strcpy'd), +84h the buffer, +88h the file's size, +8Ch the
//! buffer's (size + 400h: the slack is never cleared), +90h/+94h the
//! section's first line and its offset, +98h the '[' found, +9Ch the key
//! found, +A0h its value, +A4h the next value (after a ','), +A8h the
//! section's start again; bit 80h of +1 (never set here) has 11C24 write
//! the buffer back.
//!
//! Kept: a section matches wherever a '[' stands (not only at a line's
//! start); the key compare runs on while bytes match and stops at the
//! file's size only through the offset (the value read doesn't stop at
//! it: it runs into the slack); 11F93 copies the value into a 32-byte
//! local with no bound (the port stops - `bound_stop` - before it would
//! write past the 32 bytes, onto the copy's own pointer); 12D3B's hex
//! weights come from the table at [178848 + len*4] (past 8 digits, what
//! follows the table) and a non-digit counts -1; "0x" with no digits
//! would loop 4G times (stopped the same way).
use crate::cstring::{memset_at, strcpy_at, toupper};
use crate::heap;
use crate::machine::Machine;
use crate::clib;

/// sosez.c's name (the profile's file/line arguments use profile.c's).
pub const SOSEZ_C: u32 = 0x17_00D5;
pub const PROFILE_C: u32 = 0x17_0129;
/// The digital and MIDI configuration structs 1149A clears.
pub const DIGITAL_CFG: u32 = 0x18_DC38;
pub const MIDI_CFG: u32 = 0x18_DD64;
/// The hex digits' weights (index: the digits left) and, at +0, a
/// pointer to "0123456789ABCDEF".
const HEX: u32 = 0x17_8848;

/// The profile struct, by its fields' offsets (see the module's notes).
pub struct Profile {
    pub at: u32,
}

impl Profile {
    fn r(&self, m: &Machine, off: u32) -> u32 {
        m.r32(self.at + off)
    }
    fn w(&self, m: &mut Machine, off: u32, v: u32) {
        m.w32(self.at + off, v);
    }
}

/// 11A6B: the file `path` read into a fresh buffer of its size + 400h;
/// 1, or 0 (no file, no memory, a short read: the buffer freed).
pub fn open(m: &mut Machine, p: &Profile, path: u32) -> u32 {
    strcpy_at(m, p.at + 4, path, 4, PROFILE_C, 0x4D);
    let h = clib::open(m, path, 0x200, 0);
    if h == 0xFFFF_FFFF {
        return 0;
    }
    let size = clib::lseek(m, h, 0, 2);
    p.w(m, 0x88, size);
    p.w(m, 0x8C, size.wrapping_add(0x400));
    clib::lseek(m, h, 0, 0);
    let buf = heap::alloc(m, p.r(m, 0x8C), PROFILE_C, 0x5E);
    p.w(m, 0x84, buf);
    if buf == 0 {
        clib::close(m, h);
        return 0;
    }
    if clib::read(m, h, buf, p.r(m, 0x88)) != p.r(m, 0x88) {
        clib::close(m, h);
        release(m, p, 0x6E);
        return 0;
    }
    clib::close(m, h);
    p.w(m, 0x90, p.r(m, 0x84));
    for off in [0x94, 0xA0, 0xA4, 0x9C, 0xA8] {
        p.w(m, off, 0);
    }
    m.w8(p.at + 1, m.r8(p.at + 1) & 0x7F);
    1
}

/// The buffer freed (A0024 at profile.c's `line`) unless 0 or already
/// marked, then marked 97979797h.
fn release(m: &mut Machine, p: &Profile, line: u32) {
    let b = p.r(m, 0x84);
    if b != 0 && b != 0x9797_9797 {
        heap::release(m, b, PROFILE_C, line);
        p.w(m, 0x84, 0x9797_9797);
    }
}

/// 11C24: written back first when bit 80h of +1 is set (the file
/// recreated, its size's bytes written); the buffer freed. 1, or 0 when
/// the file can't be created (freed all the same).
pub fn close(m: &mut Machine, p: &Profile) -> u32 {
    if m.r8(p.at + 1) & 0x80 != 0 {
        let h = clib::open(m, p.at + 4, 0x262, 0);
        if h == 0xFFFF_FFFF {
            release(m, p, 0xAB);
            return 0;
        }
        clib::write(m, h, p.r(m, 0x84), p.r(m, 0x88));
        clib::close(m, h);
    }
    release(m, p, 0xB9);
    1
}

/// 11D1B: the section `name` (`[name]`), from the buffer's start; its
/// next line kept (+90h, +A8h) with the offset reached (+94h) and the '['
/// (+98h). 1, or 0 when the file's size runs out first.
pub fn section(m: &mut Machine, p: &Profile, name: u32) -> u32 {
    let mut found = 0;
    let mut s = p.r(m, 0x84);
    let mut off = 0u32;
    loop {
        if m.r8(s) == b'[' {
            let open = s;
            s = s.wrapping_add(1);
            let mut n = name;
            while m.r8(s) == m.r8(n) && off < p.r(m, 0x88) {
                n = n.wrapping_add(1);
                s = s.wrapping_add(1);
                off = off.wrapping_add(1);
            }
            if m.r8(s) == b']' && m.r8(n) == 0 {
                found = 1;
                while m.r8(s) != 0x0A {
                    s = s.wrapping_add(1);
                }
                s = s.wrapping_add(1);
                p.w(m, 0xA8, s);
                p.w(m, 0x90, s);
                p.w(m, 0x94, off);
                p.w(m, 0x98, open);
            }
        }
        s = s.wrapping_add(1);
        off = off.wrapping_add(1);
        if found != 0 || off >= p.r(m, 0x88) {
            return found;
        }
    }
}

/// 11E36: the key `name` in the current section (to its next '['): its
/// value (+A0h: after the '=', or 0 when a CR comes first), the key's
/// start (+9Ch), +A4h cleared. 1, or 0.
fn key(m: &mut Machine, p: &Profile, name: u32) -> u32 {
    let mut found = 0;
    let mut s = p.r(m, 0x90);
    let mut off = p.r(m, 0x94);
    loop {
        let mut n = name;
        if m.r8(s) == m.r8(n) {
            let start = s;
            s = s.wrapping_add(1);
            n = n.wrapping_add(1);
            off = off.wrapping_add(1);
            while m.r8(s) == m.r8(n) && off < p.r(m, 0x88) {
                s = s.wrapping_add(1);
                n = n.wrapping_add(1);
                off = off.wrapping_add(1);
            }
            if m.r8(n) == 0 {
                while m.r8(s) != b'=' && m.r8(s) != 0x0D {
                    s = s.wrapping_add(1);
                    off = off.wrapping_add(1);
                }
                if m.r8(s) == b'=' {
                    s = s.wrapping_add(1);
                    off = off.wrapping_add(1);
                    p.w(m, 0xA0, s);
                } else {
                    p.w(m, 0xA0, 0);
                }
                p.w(m, 0x9C, start);
                p.w(m, 0xA4, 0);
                found = 1;
            }
        }
        s = s.wrapping_add(1);
        off = off.wrapping_add(1);
        if found != 0 || off >= p.r(m, 0x88) || m.r8(s) == b'[' {
            return found;
        }
    }
}

/// 11F93: the key's next value (+A4h, else +A0h) into `out`: spaces
/// skipped, the token to a CR, ',' or space copied to a 32-byte local,
/// +A4h left after it (and its ','); "?x..." read in hex (12D3B), else
/// atoi. 1, or 0 (no value, a CR first, an empty token). None: stopped
/// where the copy would run past its 32 bytes, or at a hex of no digits.
fn value(m: &mut Machine, p: &Profile, out: u32) -> Option<u32> {
    let mut s = if p.r(m, 0xA4) != 0 { p.r(m, 0xA4) } else { p.r(m, 0xA0) };
    if s == 0 {
        return Some(0);
    }
    while m.r8(s) == b' ' {
        s = s.wrapping_add(1);
    }
    if m.r8(s) == 0x0D {
        return Some(0);
    }
    let mut buf = [0u8; 0x20];
    let mut i = 0usize;
    while m.r8(s) != 0x0D && m.r8(s) != b',' && m.r8(s) != b' ' {
        if i >= 0x20 {
            m.bound_stop();
            return None;
        }
        buf[i] = m.r8(s);
        s = s.wrapping_add(1);
        i += 1;
    }
    if i >= 0x20 {
        m.bound_stop();
        return None;
    }
    buf[i] = 0;
    if i == 0 {
        return Some(0);
    }
    while m.r8(s) == b' ' {
        s = s.wrapping_add(1);
    }
    if m.r8(s) == b',' {
        s = s.wrapping_add(1);
    }
    p.w(m, 0xA4, s);
    let v = if buf[1] == b'x' { hex(m, &buf[2..])? } else { atoi_local(m, &buf) as u32 };
    m.w32(out, v);
    Some(1)
}

/// A0D13 on the local copy (to its NUL): leading white space, one sign,
/// decimal digits, wrapping.
fn atoi_local(m: &mut Machine, b: &[u8]) -> i32 {
    let n = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    let mut v: i32 = 0;
    let mut k = 0;
    let ct = |m: &Machine, c: u8| m.r8(crate::character::CTYPE + ((c as u32 + 1) & 0xFF));
    while k < n && ct(m, b[k]) & 2 != 0 {
        k += 1;
    }
    let sign = if k < n { b[k] } else { 0 };
    if sign == b'+' || sign == b'-' {
        k += 1;
    }
    while k < n && ct(m, b[k]) & 0x20 != 0 {
        v = v.wrapping_mul(10).wrapping_add(b[k] as i32).wrapping_sub(0x30);
        k += 1;
    }
    if sign == b'-' { v.wrapping_neg() } else { v }
}

/// 12D3B: each digit (12DA5: its place in "0123456789ABCDEF" after
/// toupper, -1 if none) times [178848 + digits left * 4], summed.
fn hex(m: &mut Machine, s: &[u8]) -> Option<u32> {
    let mut left = s.iter().position(|&c| c == 0).unwrap_or(s.len()) as u32;
    if left == 0 {
        m.bound_stop();
        return None;
    }
    let digits = m.r32(HEX);
    let mut v = 0u32;
    let mut i = 0usize;
    loop {
        let w = m.r32(HEX.wrapping_add(left.wrapping_mul(4)));
        let c = s[i];
        i += 1;
        let up = toupper(c as i8 as i32 as u32);
        let d = (0..16u32).find(|&k| m.r8(digits.wrapping_add(k)) as u32 == up).unwrap_or(0xFFFF_FFFF);
        v = v.wrapping_add(d.wrapping_mul(w));
        left -= 1;
        if left == 0 {
            return Some(v);
        }
    }
}

/// 126B4: the key's first value into `out` (11E36, 11F93); 1, or 0.
pub fn get(m: &mut Machine, p: &Profile, name: u32, out: u32) -> Option<u32> {
    if key(m, p, name) & 0xFFFF == 0 {
        return Some(0);
    }
    Some((value(m, p, out)? & 0xFFFF != 0) as u32)
}

/// 1149A: HMISET.CFG (`path`) into the digital (18DC38, 10Ch) and MIDI
/// (18DD64, 2Eh) structs, both cleared first: [DIGITAL] DeviceID (to
/// 18DD5C), DevicePort, DeviceDMA, DeviceIRQ; [MIDI] DeviceID (18DD54),
/// DevicePort. 1, or 0 (no file or section, the last key of a section
/// missing). The profile stands on 1149A's stack at `frame`.
pub fn read_config(m: &mut Machine, path: u32, frame: u32) -> Option<u32> {
    memset_at(m, DIGITAL_CFG, 0, 0x10C, SOSEZ_C, 0xD9, 4);
    memset_at(m, MIDI_CFG, 0, 0x2E, SOSEZ_C, 0xDA, 4);
    let p = Profile { at: frame };
    if open(m, &p, path) & 0xFFFF == 0 {
        return Some(0);
    }
    if section(m, &p, 0x17_00DD) & 0xFFFF == 0 {
        close(m, &p);
        return Some(0);
    }
    get(m, &p, 0x17_00E5, 0x18_DD5C)?;
    get(m, &p, 0x17_00EE, 0x18_DC94)?;
    get(m, &p, 0x17_00F9, 0x18_DC9C)?;
    let last = get(m, &p, 0x17_0103, 0x18_DC98)?;
    if last & 0xFFFF == 0 {
        close(m, &p);
        return Some(0);
    }
    if section(m, &p, 0x17_010D) & 0xFFFF == 0 {
        close(m, &p);
        return Some(0);
    }
    get(m, &p, 0x17_00E5, 0x18_DD54)?;
    let last = get(m, &p, 0x17_00EE, 0x18_DD86)?;
    close(m, &p);
    Some((last & 0xFFFF != 0) as u32)
}
