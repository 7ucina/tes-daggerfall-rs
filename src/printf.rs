//! Watcom's printf engine (__prtf, AD466) as sprintf reaches it, reading
//! its arguments from a va_list in machine memory like the original.
//!
//! Floating conversions (e/E/f/g/G and F without h) go through the
//! pointer at 18D8C0 to the runtime's formatter (src/fcvt.rs). A null wide
//! string (%ls) prints stale stack bytes: None.

use crate::heap::{mc_enter, mc_leave};
use crate::machine::Machine;

const LEFT: u8 = 0x08;
const ALT: u8 = 0x01;
const SPACE: u8 = 0x02;
const PLUS: u8 = 0x04;
const SHORT: u8 = 0x10;
const LONG: u8 = 0x20;
const NEAR: u8 = 0x40;
const FAR: u8 = 0x80;

/// A va_list: the address of the next argument.
struct Args(u32);

impl Args {
    fn next(&mut self, m: &Machine) -> u32 {
        self.0 += 4;
        m.r32(self.0 - 4)
    }

    fn next_far(&mut self, m: &Machine) -> (u32, u16) {
        self.0 += 8;
        (m.r32(self.0 - 8), m.r16(self.0 - 4))
    }
}

/// The conversion state (the original's spec block at [esp+28h]).
struct Spec {
    width: i32,
    prec: i32,
    zeros: i32,
    flags: u8,
    conv: u8,
    pad: u8,
    prefix: [u8; 3],
}

/// The text to print, from the work buffer or memory.
enum Body {
    Work(usize),
    Mem(u32),
}

/// Where the engine's characters go: a buffer (A9529, AC38B) or a stream
/// (A367E: fputc AD34B).
#[derive(Clone, Copy)]
pub(crate) enum Sink {
    Buf(u32),
    Stream(u32),
}

struct Out {
    sink: Sink,
    count: u32,
}

impl Out {
    fn emit(&mut self, m: &mut Machine, c: u8) {
        match &mut self.sink {
            Sink::Buf(at) => {
                m.w8(*at, c);
                *at += 1;
            }
            Sink::Stream(fp) => {
                crate::stdio::fputc(m, c as u32, *fp);
            }
        }
        self.count += 1;
    }
}

/// B75BE ultoa: digits of `v` in `radix`, lowercase.
fn ultoa(v: u32, radix: u32) -> Vec<u8> {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut v = v;
    let mut out = Vec::new();
    loop {
        out.push(DIGITS[(v % radix) as usize]);
        v /= radix;
        if v == 0 {
            break;
        }
    }
    out.reverse();
    out
}

/// B7607/A0DD9 ltoa/itoa: signed only in base 10.
pub(crate) fn ltoa(v: u32, radix: u32) -> Vec<u8> {
    if radix == 10 && (v as i32) < 0 {
        let mut s = vec![b'-'];
        s.extend(ultoa((v as i32).wrapping_neg() as u32, radix));
        s
    } else {
        ultoa(v, radix)
    }
}

/// A0DD9 itoa: `v` in `radix` written to `buf` (signed in base 10);
/// returns `buf`.
pub fn itoa(m: &mut Machine, v: u32, buf: u32, radix: u32) -> u32 {
    let s = ltoa(v, radix);
    for (i, &c) in s.iter().enumerate() {
        m.w8(buf.wrapping_add(i as u32), c);
    }
    m.w8(buf.wrapping_add(s.len() as u32), 0);
    buf
}

/// AD8BC: `v` in hex, zero-padded on the left to `n` digits.
fn hex_fixed(v: u32, n: usize) -> Vec<u8> {
    let s = ltoa(v, 16);
    let mut out = vec![b'0'; n.saturating_sub(s.len())];
    out.extend(&s[s.len().saturating_sub(n)..]);
    out
}

/// AD91D: a 16.16 fixed-point number, `prec` decimals (default 4),
/// rounded on the next bit; a carry out of the first digit turns it into
/// 1 and pushes a 0 in before the point (as the original walks its buffer).
fn fixed(v: u32, sp: &mut Spec) -> Vec<u8> {
    let mut b = Vec::new();
    let mut v = v;
    if (v as i32) < 0 {
        b.push(b'-');
        v = (v as i32).wrapping_neg() as u32;
    }
    let start = b.len();
    if sp.prec == -1 {
        sp.prec = 4;
    }
    b.extend(ltoa(v >> 16, 10));
    let mut frac = v;
    if sp.prec != 0 {
        b.push(b'.');
        for _ in 0..sp.prec {
            frac = (frac & 0xFFFF).wrapping_mul(10);
            b.push(b'0' + (frac >> 16) as u8);
        }
    }
    let mut end = b.len();
    b.extend([0, 0, 0]);
    if frac & 0x8000 != 0 {
        loop {
            if end == start {
                b[start] = b'1';
                let mut e = start + 1;
                while b[e] == b'0' {
                    e += 1;
                }
                if b[e] == b'.' {
                    b[e] = b'0';
                    b[e + 1] = b'.';
                    e += 2;
                    while b[e] == b'0' {
                        e += 1;
                    }
                }
                if b.len() < e + 2 {
                    b.resize(e + 2, 0);
                }
                b[e] = b'0';
                b[e + 1] = 0;
                break;
            }
            end -= 1;
            if b[end] == b'.' {
                end -= 1;
            }
            if b[end] == b'9' {
                b[end] = b'0';
                continue;
            }
            b[end] += 1;
            break;
        }
    }
    let n = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    b.truncate(n);
    b
}

fn strnlen(m: &Machine, mut at: u32, limit: i32, step: u32) -> i32 {
    let mut n = 0;
    loop {
        let c = if step == 2 { m.r16(at) as u32 } else { m.r8(at) as u32 };
        if c == 0 || n == limit {
            return n;
        }
        n += 1;
        at += step;
    }
}

/// AD9FF: format one conversion; leaves the body and its length.
fn convert(m: &mut Machine, sp: &mut Spec, args: &mut Args, work: &mut Vec<u8>) -> Option<(Body, i32)> {
    sp.zeros = 0;
    let mut numeric = true;
    let mut value = 0u32;
    if matches!(sp.conv, b'o' | b'u' | b'x' | b'X') {
        value = if sp.flags & LONG != 0 {
            args.next(m)
        } else if sp.flags & SHORT != 0 {
            args.next(m) & 0xFFFF
        } else {
            args.next(m)
        };
        sp.flags &= !(SPACE | PLUS);
    }
    if matches!(sp.conv, b'd' | b'i' | b'o' | b'u' | b'x' | b'X') && sp.prec != -1 {
        sp.pad = b' ';
    }
    let mut body = Body::Work(0);
    let len: i32;
    match sp.conv {
        // AD9FF sends f and F with h to the fixed-point formatter, the
        // rest of e E f g G F to the float formatter
        b'e' | b'E' | b'f' | b'g' | b'G' | b'F' if !matches!(sp.conv, b'f' | b'F') || sp.flags & SHORT == 0 => {
            // B3913 through the pointer at 18D8C0: a double off the va_list
            let lo = args.next(m) as u64;
            let hi = args.next(m) as u64;
            let (text, star) = crate::fcvt::format(f64::from_bits(hi << 32 | lo), sp.conv, sp.prec, sp.flags & ALT != 0);
            if star {
                sp.pad = b'*';
            }
            *work = text;
            sp.prec = -1;
            len = work.len() as i32;
        }
        b'F' | b'f' => {
            let v = args.next(m);
            *work = fixed(v, sp);
            len = work.len() as i32;
        }
        b'o' | b'd' | b'i' | b'u' | b'x' | b'X' => {
            let mut first = 0;
            match sp.conv {
                b'o' => {
                    if sp.flags & ALT != 0 {
                        work.push(b'0');
                        first = 1;
                    }
                    work.extend(ultoa(value, 8));
                }
                b'd' | b'i' => {
                    let v = args.next(m);
                    let v = if sp.flags & LONG == 0 && sp.flags & SHORT != 0 { v as u16 as i16 as i32 as u32 } else { v };
                    work.extend(ltoa(v, 10));
                }
                b'u' => work.extend(ultoa(value, 10)),
                _ => {
                    if sp.flags & ALT != 0 && value != 0 {
                        sp.prefix = [b'0', sp.conv, 0];
                    }
                    work.extend(ultoa(value, 16));
                    if sp.conv == b'X' {
                        work.make_ascii_uppercase();
                    }
                }
            }
            if sp.prec == 0 && work.get(first) == Some(&b'0') {
                work.clear();
            }
            len = work.len() as i32;
        }
        b'p' | b'P' => {
            if sp.width == 0 {
                sp.width = if sp.flags & FAR != 0 { 0xD } else { 8 };
            }
            sp.flags &= !(SPACE | PLUS);
            if sp.flags & FAR != 0 {
                let (off, seg) = args.next_far(m);
                work.extend(hex_fixed(seg as u32, 4));
                work.push(b':');
                work.extend(hex_fixed(off, 8));
            } else {
                let off = args.next(m);
                work.extend(hex_fixed(off, 8));
            }
            if sp.conv == b'P' {
                work.make_ascii_uppercase();
            }
            len = work.len() as i32;
        }
        b'c' => {
            let c = args.next(m) as u8;
            work.push(c);
            sp.prec = 1;
            sp.flags &= !(SPACE | PLUS);
            numeric = false;
            len = 1;
        }
        b's' | b'S' => {
            let ptr = if sp.flags & FAR != 0 {
                let (off, seg) = args.next_far(m);
                if off == 0 && seg == 0 { None } else { Some(off) }
            } else {
                let off = args.next(m);
                if off == 0 { None } else { Some(off) }
            };
            sp.flags &= !(SPACE | PLUS);
            numeric = false;
            match ptr {
                // a null wide string reads 16-bit units from the empty
                // string's buffer, whose second byte is stale stack
                None if sp.flags & LONG != 0 => return None,
                // a null string prints as the empty work string
                None => {
                    body = Body::Work(0);
                    len = 0;
                }
                Some(p) if sp.conv == b'S' => {
                    // %S: the first character's code stands for the length
                    let (c, step) = if sp.flags & LONG != 0 { (m.r16(p) as i32, 2) } else { (m.r8(p) as i32, 1) };
                    body = Body::Mem(p + step);
                    len = c;
                }
                Some(p) => {
                    body = Body::Mem(p);
                    len = strnlen(m, p, sp.prec, if sp.flags & LONG != 0 { 2 } else { 1 });
                }
            }
        }
        c => {
            sp.width = 0;
            work.push(c);
            sp.prec = 1;
            sp.flags &= !(SPACE | PLUS);
            numeric = false;
            len = 1;
        }
    }
    let mut len = len;
    if numeric {
        if work.first() == Some(&b'-') {
            body = Body::Work(1);
            sp.prefix = [b'-', 0, 0];
            len -= 1;
        } else if sp.flags & SPACE != 0 {
            sp.prefix = [b' ', 0, sp.prefix[2]];
        } else if sp.flags & PLUS != 0 {
            sp.prefix = [b'+', 0, sp.prefix[2]];
        }
        if len > sp.prec {
            sp.prec = len;
        } else {
            sp.zeros = sp.prec - len;
        }
    }
    if sp.pad == b'*' {
        sp.prefix[0] = 0;
        sp.flags &= !(SPACE | PLUS);
    }
    if (sp.prec == -1 || len < sp.prec) && sp.conv != b'c' {
        sp.prec = len;
    }
    let plen = sp.prefix.iter().position(|&c| c == 0).unwrap_or(3) as i32;
    sp.width = sp.width.wrapping_sub(plen + sp.prec + sp.zeros);
    Some((body, len))
}

/// AD6E7 / AD81A: flags (AD81A), width, precision and size after a '%';
/// returns the position of the conversion character.
fn parse(m: &Machine, mut p: u32, args: &mut Args, sp: &mut Spec) -> u32 {
    sp.prefix[0] = 0;
    sp.pad = b' ';
    sp.flags = 0;
    loop {
        match m.r8(p) {
            b'-' => sp.flags |= LEFT,
            b'#' => sp.flags |= ALT,
            b'+' => sp.flags = (sp.flags | PLUS) & !SPACE,
            b' ' => {
                if sp.flags & PLUS == 0 {
                    sp.flags |= SPACE;
                }
            }
            b'0' => sp.pad = b'0',
            _ => break,
        }
        p += 1;
    }
    sp.width = 0;
    if m.r8(p).is_ascii_digit() {
        while m.r8(p).is_ascii_digit() {
            sp.width = sp.width.wrapping_mul(10).wrapping_add((m.r8(p) - b'0') as i32);
            p += 1;
        }
    } else if m.r8(p) == b'*' {
        sp.width = args.next(m) as i32;
        if sp.width < 0 {
            sp.width = sp.width.wrapping_neg();
            sp.flags |= LEFT;
        }
        p += 1;
    }
    sp.prec = -1;
    if m.r8(p) == b'.' {
        p += 1;
        sp.prec = 0;
        if m.r8(p) == b'*' {
            sp.prec = args.next(m) as i32;
            if sp.prec < 0 {
                sp.prec = -1;
            }
            p += 1;
        } else {
            while m.r8(p).is_ascii_digit() {
                sp.prec = sp.prec.wrapping_mul(10).wrapping_add((m.r8(p) - b'0') as i32);
                p += 1;
            }
        }
    }
    match m.r8(p) {
        b'N' | b'L' => sp.flags |= NEAR,
        b'F' => sp.flags |= FAR,
        b'h' => sp.flags |= SHORT,
        b'l' | b'w' => sp.flags |= LONG,
        _ => return p,
    }
    p + 1
}

/// A953C vsprintf into `buf`; returns the length (the NUL not counted).
pub fn vsprintf(m: &mut Machine, buf: u32, fmt: u32, va: u32) -> Option<u32> {
    let n = prtf(m, Sink::Buf(buf), fmt, va)?;
    m.w8(buf.wrapping_add(n), 0);
    Some(n)
}

/// AD466 __prtf: format `fmt` with the arguments at `va` into `sink`; the
/// characters given out.
pub(crate) fn prtf(m: &mut Machine, sink: Sink, fmt: u32, va: u32) -> Option<u32> {
    let mut out = Out { sink, count: 0 };
    let mut args = Args(va);
    let mut p = fmt;
    let mut sp = Spec { width: 0, prec: 0, zeros: 0, flags: 0, conv: 0, pad: b' ', prefix: [0; 3] };
    loop {
        let c = m.r8(p);
        if c == 0 {
            break;
        }
        p += 1;
        if c != b'%' {
            out.emit(m, c);
            continue;
        }
        let at = parse(m, p, &mut args, &mut sp);
        sp.conv = m.r8(at);
        p = at + 1;
        if sp.conv == 0 {
            break;
        }
        if sp.conv == b'n' {
            let ptr = if sp.flags & FAR != 0 { args.next_far(m).0 } else { args.next(m) };
            if sp.flags & LONG == 0 && sp.flags & SHORT != 0 {
                m.w16(ptr, out.count as u16);
            } else {
                m.w32(ptr, out.count);
            }
            continue;
        }
        let mut work = Vec::new();
        let (body, _) = convert(m, &mut sp, &mut args, &mut work)?;
        if sp.flags & LEFT == 0 && sp.pad == b' ' {
            while sp.width > 0 {
                sp.width -= 1;
                out.emit(m, b' ');
            }
            sp.width = -1;
        }
        for &c in sp.prefix.iter().take_while(|&&c| c != 0) {
            out.emit(m, c);
        }
        for _ in 0..sp.zeros.max(0) {
            out.emit(m, b'0');
        }
        if sp.flags & LEFT == 0 && sp.pad != b' ' {
            while sp.width > 0 {
                sp.width -= 1;
                out.emit(m, sp.pad);
            }
            sp.width = -1;
        }
        let step = if matches!(sp.conv, b's' | b'S') && sp.flags & LONG != 0 { 2 } else { 1 };
        for i in 0..sp.prec.max(0) as u32 {
            let c = match body {
                Body::Work(start) => work.get(start + i as usize).copied().unwrap_or(0),
                Body::Mem(a) => m.r8(a + i * step),
            };
            out.emit(m, c);
        }
        if sp.flags & LEFT != 0 && sp.width > 0 {
            while sp.width > 0 {
                sp.width -= 1;
                out.emit(m, b' ');
            }
        }
    }
    Some(out.count)
}

/// A0F5C sprintf(buf, fmt, ...): `va` addresses the arguments after fmt.
/// The checker's pointer test A88CD looks at `buf`, then `fmt`: one below
/// 10h is reported (crt::check_pointer: the checker's error, the message
/// to DAGGER\MEMCHECK.LOG - its header first - and to the handler
/// [189330], which prints it to stdout until main installs the empty
/// 9DBF9) and sprintf carries on, formatting from or into low memory as
/// usual; it returns the count. None only where the report is unported
/// (a TZ to parse, the checker switched on, another handler).
pub fn sprintf(m: &mut Machine, buf: u32, fmt: u32, va: u32) -> Option<u32> {
    mc_enter(m, 0x15);
    let what = m.r32(0x18_D68B);
    crate::crt::check_pointer(m, what, buf)?;
    let what = m.r32(0x18_D687);
    crate::crt::check_pointer(m, what, fmt)?;
    let n = vsprintf(m, buf, fmt, va);
    mc_leave(m);
    n
}

/// Where `sprintf_args` lays out its arguments: a stand-in for the stack
/// the original pushes them on (no compared state lives there).
pub const SCRATCH_VA: u32 = 0x3E_F000;

/// sprintf with the arguments given as values, the way ported callers
/// make the original's pushes.
pub fn sprintf_args(m: &mut Machine, buf: u32, fmt: u32, args: &[u32]) -> Option<u32> {
    for (i, &a) in args.iter().enumerate() {
        m.w32(SCRATCH_VA + 4 * i as u32, a);
    }
    sprintf(m, buf, fmt, SCRATCH_VA)
}
