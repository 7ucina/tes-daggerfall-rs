//! The Watcom C library's string and memory routines, and the memory
//! checker's wrappers the game calls them through. A wrapper records its
//! call site (heap::mc_call, A0F39), marks the operation, runs the routine;
//! with the checker off nothing else happens.

use crate::heap::{mc_call, mc_enter, mc_leave};
use crate::machine::Machine;

/// A0DF4 strlen.
pub fn strlen(m: &Machine, s: u32) -> u32 {
    let mut n = 0;
    while m.r8(s.wrapping_add(n)) != 0 {
        n += 1;
    }
    n
}

/// A8CFD strcpy; returns dst.
pub fn strcpy(m: &mut Machine, dst: u32, src: u32) -> u32 {
    let mut i = 0u32;
    loop {
        let c = m.r8(src.wrapping_add(i));
        m.w8(dst.wrapping_add(i), c);
        if c == 0 {
            return dst;
        }
        i += 1;
    }
}

/// B2F57 strcat; returns dst.
pub fn strcat(m: &mut Machine, dst: u32, src: u32) -> u32 {
    let end = dst.wrapping_add(strlen(m, dst));
    strcpy(m, end, src);
    dst
}

/// AD326 memcpy: whole dwords forward (rep movsd), then the odd bytes
/// (overlapping copies follow that order). Past the address space (in a
/// guard) it stops at the first access there, the dwords before it
/// copied, as the original's rep movsd faults.
pub fn memcpy(m: &mut Machine, dst: u32, src: u32, n: u32) -> u32 {
    let mut i = 0u32;
    while n - i >= 4 {
        let v = m.r32(src.wrapping_add(i));
        if m.faulted() {
            return dst;
        }
        m.w32(dst.wrapping_add(i), v);
        if m.faulted() {
            return dst;
        }
        i += 4;
    }
    while i < n {
        let b = m.r8(src.wrapping_add(i));
        if m.faulted() {
            return dst;
        }
        m.w8(dst.wrapping_add(i), b);
        if m.faulted() {
            return dst;
        }
        i += 1;
    }
    dst
}

/// B2C24 memmove: backwards (words from the end, then the first byte)
/// when the source starts below the destination and runs into it (the
/// end taken in 32 bits), else forwards as memcpy. Past the address space
/// (in a guard) it stops at the first access there, as the original's
/// string moves fault: a length that wraps (a count gone negative) runs
/// forwards, smearing the text up memory until it does.
pub fn memmove(m: &mut Machine, dst: u32, src: u32, n: u32) -> u32 {
    let top = crate::machine::MEM_TOP as u64;
    if src as u64 + n as u64 <= top && dst as u64 + n as u64 <= top {
        let (d, s, n) = (dst as usize, src as usize, n as usize);
        m.note_write(dst, n);
        m.mem.copy_within(s..s + n, d);
        return dst;
    }
    if src == dst {
        return dst;
    }
    if src > dst || src.wrapping_add(n) <= dst {
        return memcpy(m, dst, src, n);
    }
    let (mut s, mut d) = (src.wrapping_add(n).wrapping_sub(2), dst.wrapping_add(n).wrapping_sub(2));
    for _ in 0..n >> 1 {
        let v = m.r16(s);
        if m.faulted() {
            return dst;
        }
        m.w16(d, v);
        if m.faulted() {
            return dst;
        }
        s = s.wrapping_sub(2);
        d = d.wrapping_sub(2);
    }
    if n & 1 != 0 {
        let b = m.r8(s.wrapping_add(1));
        if !m.faulted() {
            m.w8(d.wrapping_add(1), b);
        }
    }
    dst
}

/// AB6C0 memset (the byte of `c`).
pub fn memset(m: &mut Machine, dst: u32, c: u32, n: u32) -> u32 {
    if dst as u64 + n as u64 > crate::machine::MEM_TOP as u64 {
        memset_past(m, dst, c as u8, n);
        return dst;
    }
    let d = dst as usize;
    m.note_write(dst, n as usize);
    m.mem[d..d + n as usize].fill(c as u8);
    dst
}

/// AB6C0's fill (B71D0, B7207) where it runs past the address space: its
/// reads and writes in order until the first access past MEM_TOP, where
/// the original faults (latched: the memory left is the original's). It
/// probes [dst] first, writes bytes to a dword boundary and dwords to a
/// 20h one, then 10h-byte halves of 20h-byte blocks with a read of the
/// next block's first byte between them - so it faults on that read with
/// the block below MEM_TOP-10h written.
fn memset_past(m: &mut Machine, dst: u32, c: u8, n: u32) {
    let top = crate::machine::MEM_TOP as u64;
    // an access of `k` bytes at `a` past the address space faults (and
    // writes nothing); true when it did
    let past = |m: &mut Machine, a: u32, k: u64| {
        if a as u64 + k > top {
            m.r8(crate::machine::MEM_TOP);
            true
        } else {
            false
        }
    };
    let fill = |m: &mut Machine, a: u32, k: u32| {
        for i in 0..k {
            m.w8(a + i, c);
        }
    };
    if n == 0 {
        return;
    }
    let (mut a, mut n) = (dst, n);
    if past(m, a, 1) {
        return;
    }
    while a & 3 != 0 {
        if past(m, a, 1) {
            return;
        }
        fill(m, a, 1);
        a = a.wrapping_add(1);
        n -= 1;
        if n == 0 {
            return;
        }
    }
    let (mut dw, rem) = (n >> 2, n & 3);
    if dw != 0 {
        while a & 0x1F != 0 {
            if past(m, a, 4) {
                return;
            }
            fill(m, a, 4);
            a = a.wrapping_add(4);
            dw -= 1;
            if dw == 0 {
                break;
            }
        }
        let mut blocks = dw >> 2;
        let sixteen = |m: &mut Machine, a: u32| {
            if past(m, a, 16) {
                return false;
            }
            fill(m, a, 16);
            true
        };
        if blocks != 0 {
            blocks -= 1;
            if blocks != 0 {
                loop {
                    if !sixteen(m, a) {
                        return;
                    }
                    blocks -= 1;
                    if blocks == 0 {
                        a = a.wrapping_add(0x10);
                        break;
                    }
                    // the look-ahead read of the next block
                    if past(m, a.wrapping_add(0x20), 1) {
                        return;
                    }
                    if !sixteen(m, a.wrapping_add(0x10)) {
                        return;
                    }
                    blocks -= 1;
                    a = a.wrapping_add(0x20);
                    if blocks == 0 {
                        break;
                    }
                }
            }
            if !sixteen(m, a) {
                return;
            }
            a = a.wrapping_add(0x10);
        }
        for _ in 0..(dw & 3) {
            if past(m, a, 4) {
                return;
            }
            fill(m, a, 4);
            a = a.wrapping_add(4);
        }
    }
    for i in 0..rem {
        if past(m, a.wrapping_add(i), 1) {
            return;
        }
        fill(m, a.wrapping_add(i), 1);
    }
}

fn lower(c: u8) -> u8 {
    if c.is_ascii_uppercase() { c + 0x20 } else { c }
}

/// A0E3B stricmp: difference of the first differing lowered bytes.
pub fn stricmp(m: &Machine, a: u32, b: u32) -> u32 {
    let mut i = 0u32;
    loop {
        let (x, y) = (lower(m.r8(a.wrapping_add(i))), lower(m.r8(b.wrapping_add(i))));
        if x != y || y == 0 {
            return (x as i32 - y as i32) as u32;
        }
        i += 1;
    }
}

/// A0E82 strnicmp.
pub fn strnicmp(m: &Machine, a: u32, b: u32, n: u32) -> u32 {
    for i in 0..n {
        let (x, y) = (lower(m.r8(a.wrapping_add(i))), lower(m.r8(b.wrapping_add(i))));
        if x != y {
            return (x as i32 - y as i32) as u32;
        }
        if y == 0 {
            return 0;
        }
    }
    0
}

/// A17C1 strchr: compares each byte with the whole int `c`, NUL included.
pub fn strchr(m: &Machine, s: u32, c: u32) -> u32 {
    let mut p = s;
    loop {
        let b = m.r8(p) as u32;
        if b == c {
            return p;
        }
        if b == 0 {
            return 0;
        }
        p = p.wrapping_add(1);
    }
}

/// A0E74 toupper (of an int).
pub fn toupper(c: u32) -> u32 {
    if (0x61..=0x7A).contains(&(c as i32)) { c - 0x20 } else { c }
}

/// A1097 tolower (of an int).
pub fn tolower(c: u32) -> u32 {
    if (0x41..=0x5A).contains(&(c as i32)) { c + 0x20 } else { c }
}

/// A71E9: memcpy under the checker (operation 11h).
pub fn memcpy_mc(m: &mut Machine, dst: u32, src: u32, n: u32) -> u32 {
    mc_enter(m, 0x11);
    let r = memcpy(m, dst, src, n);
    mc_leave(m);
    r
}

/// A1944: memset under the checker (13h).
pub fn memset_mc(m: &mut Machine, dst: u32, c: u32, n: u32) -> u32 {
    mc_enter(m, 0x13);
    let r = memset(m, dst, c, n);
    mc_leave(m);
    r
}

/// A8D6E: memmove under the checker (12h).
pub fn memmove_mc(m: &mut Machine, dst: u32, src: u32, n: u32) -> u32 {
    mc_enter(m, 0x12);
    let r = memmove(m, dst, src, n);
    mc_leave(m);
    r
}

/// A9554: strcat under the checker (16h).
pub fn strcat_mc(m: &mut Machine, dst: u32, src: u32) -> u32 {
    mc_enter(m, 0x16);
    let r = strcat(m, dst, src);
    mc_leave(m);
    r
}

/// A1023 checked memcpy(dst, src, n; file in ECX, then line and a value
/// on the stack).
pub fn memcpy_at(m: &mut Machine, dst: u32, src: u32, n: u32, file: u32, line: u32, value: u32) -> u32 {
    mc_call(m, value, line, file);
    memcpy_mc(m, dst, src, n)
}

/// A0040 checked memset (arguments as A1023).
pub fn memset_at(m: &mut Machine, dst: u32, c: u32, n: u32, file: u32, line: u32, value: u32) -> u32 {
    mc_call(m, value, line, file);
    memset_mc(m, dst, c, n)
}

/// A0E0D checked memmove (arguments as A1023).
pub fn memmove_at(m: &mut Machine, dst: u32, src: u32, n: u32, file: u32, line: u32, value: u32) -> u32 {
    mc_call(m, value, line, file);
    memmove_mc(m, dst, src, n)
}

/// A0AD9 checked strcpy(dst, src; the destination size in EBX - only
/// noted -, file in ECX, line on the stack); operation 17h.
pub fn strcpy_at(m: &mut Machine, dst: u32, src: u32, size: u32, file: u32, line: u32) -> u32 {
    mc_call(m, size, line, file);
    mc_enter(m, 0x17);
    let r = strcpy(m, dst, src);
    mc_leave(m);
    r
}

/// B37B7 strncpy: at most `n` bytes of `src`, the rest of the `n` zeros.
pub fn strncpy(m: &mut Machine, dst: u32, src: u32, n: u32) -> u32 {
    let (mut d, mut s, mut n) = (dst, src, n);
    while n != 0 {
        let c = m.r8(s);
        if c == 0 {
            break;
        }
        m.w8(d, c);
        s = s.wrapping_add(1);
        d = d.wrapping_add(1);
        n -= 1;
    }
    while n != 0 {
        m.w8(d, 0);
        d = d.wrapping_add(1);
        n -= 1;
    }
    dst
}

/// A14E8 checked strncpy(dst, src, n; file in ECX, line and a value on
/// the stack); operation 19h.
pub fn strncpy_at(m: &mut Machine, dst: u32, src: u32, n: u32, file: u32, line: u32, value: u32) -> u32 {
    mc_call(m, value, line, file);
    mc_enter(m, 0x19);
    let r = strncpy(m, dst, src, n);
    mc_leave(m);
    r
}

/// A1054 checked strcat(dst, src; file in EBX, line in ECX, a value on
/// the stack).
pub fn strcat_at(m: &mut Machine, dst: u32, src: u32, file: u32, line: u32, value: u32) -> u32 {
    mc_call(m, value, line, file);
    strcat_mc(m, dst, src)
}
