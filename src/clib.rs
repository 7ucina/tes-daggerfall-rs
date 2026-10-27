//! The Watcom C library's POSIX file layer, as the game reaches it: open,
//! read, lseek, close, with the per-handle mode table and errno.
//!
//! Mode table: dword per handle at [1893A0] (count [18934C]); a handle in
//! use has 4000h set. Byte 0: 01 read, 02 write, 40 binary, 80 append;
//! byte 1: 20 device, 40 checked (standard handles, filled in lazily).

use crate::dos::Dos;
use crate::machine::Machine;

pub const ERRNO: u32 = 0x1A_D404;
pub const DOSERRNO: u32 = 0x1A_D400;
const ERRNO_MAP: u32 = 0x18_9334;
const MODE_TABLE: u32 = 0x18_93A0;
const MODE_COUNT: u32 = 0x18_934C;
const UMASK: u32 = 0x18_9348;
/// _fmode: 200h makes files opened without O_TEXT/O_BINARY binary.
const FMODE: u32 = 0x18_9291;
/// DOS major version, kept by the start-up.
const DOS_MAJOR: u32 = 0x18_93DF;

pub const O_WRONLY: u32 = 0x01;
pub const O_RDWR: u32 = 0x02;
pub const O_APPEND: u32 = 0x10;
pub const O_CREAT: u32 = 0x20;
pub const O_TRUNC: u32 = 0x40;
pub const O_TEXT: u32 = 0x100;
pub const O_BINARY: u32 = 0x200;
pub const O_EXCL: u32 = 0x400;

const FAIL: u32 = 0xFFFF_FFFF;

/// A3805: errno = code.
pub(crate) fn set_errno(m: &mut Machine, code: u32) {
    m.w32(ERRNO, code);
}

/// A3847 __set_errno_dos: _doserrno = the DOS error, errno from the
/// runtime's table. Returns -1.
pub(crate) fn dos_error(m: &mut Machine, err: u32) -> u32 {
    m.w32(DOSERRNO, err & 0xFF);
    let code = if err < 0x100 {
        let mut bl = err as u8;
        if m.r8(DOS_MAJOR) >= 3 {
            if err == 0x50 {
                bl = 0xE;
            } else if err >= 0x22 {
                bl = 0x13;
            } else if err >= 0x20 {
                bl = 5;
            }
        }
        bl = bl.min(0x13);
        m.r8(ERRNO_MAP + bl as u32) as i8 as i32 as u32
    } else {
        (err >> 8) & 0xFF
    };
    set_errno(m, code);
    FAIL
}

/// A37E2 isatty: the device bit of the ioctl information (error: as 0).
fn isatty(dos: &Dos, h: u32) -> bool {
    dos.ioctl_info(h as u16).map(|w| w & 0x80 != 0).unwrap_or(false)
}

/// A38AD __GetIOMode; the standard handles are checked once for a device.
pub fn io_mode(m: &mut Machine, h: u32) -> u32 {
    if h >= m.r32(MODE_COUNT) {
        return 0;
    }
    let table = m.r32(MODE_TABLE);
    if (h as i32) <= 5 {
        let at = table + 4 * h + 1;
        let b = m.r8(at);
        if b & 0x40 == 0 {
            m.w8(at, b | 0x40);
            if isatty(&m.dos, h) {
                m.w8(at, m.r8(at) | 0x20);
            }
        }
    }
    m.r32(table + 4 * h)
}

/// A3902 __SetIOMode.
fn set_io_mode(m: &mut Machine, h: u32, mode: u32) {
    let table = m.r32(MODE_TABLE);
    m.w32(table + 4 * h, mode | 0x4000);
}

fn cstr(m: &Machine, mut a: u32) -> String {
    let mut s = String::new();
    while m.r8(a) != 0 {
        s.push(m.r8(a) as char);
        a += 1;
    }
    s
}

/// 9DC59 open(path, oflag, pmode): 9DC7D with share mode 0.
pub fn open(m: &mut Machine, path: u32, oflag: u32, pmode: u32) -> u32 {
    sopen(m, path, oflag, 0, pmode)
}

/// 9DC7D _sopen(path, oflag, share, pmode).
pub fn sopen(m: &mut Machine, path: u32, oflag: u32, share: u32, pmode: u32) -> u32 {
    let mut p = path;
    while m.r8(p) == b' ' {
        p += 1;
    }
    let name = cstr(m, p);
    let access = oflag & 0x83;
    let mut opened = m.dos.open(&name);
    let mut h = opened.ok().map(|h| h as u32);
    if oflag & 3 != 0 && h.is_some() && !isatty(&m.dos, h.unwrap()) {
        let hh = h.unwrap();
        if oflag & O_EXCL != 0 {
            let _ = m.dos.close(hh as u16);
            set_errno(m, 7);
            return FAIL;
        }
        if oflag & O_TRUNC != 0 {
            if let Err(e) = m.dos.write(hh as u16, &[]) {
                let _ = m.dos.close(hh as u16);
                return dos_error(m, e as u32);
            }
        }
    }
    if h.is_none() {
        let err = opened.err().unwrap_or(0);
        if oflag & O_CREAT == 0 || err != 2 {
            return dos_error(m, err as u32);
        }
        // create with the read-only attribute unless pmode (or 180h)
        // allows writing after the umask, close, and open again
        let _mode = if pmode == 0 { 0x180 } else { pmode } ^ m.r32(UMASK);
        match m.dos.create(&name) {
            Ok(c) => {
                if let Err(e) = m.dos.close(c) {
                    return dos_error(m, e as u32);
                }
            }
            Err(e) => return dos_error(m, e as u32),
        }
        opened = m.dos.open(&name);
        match opened {
            Ok(x) => h = Some(x as u32),
            Err(e) => return dos_error(m, e as u32),
        }
    }
    let h = h.unwrap();
    let _ = share;
    // and al, 3Ch: only the low byte is masked
    let mut mode = io_mode(m, h) & 0xFFFF_FF3C;
    if isatty(&m.dos, h) {
        mode |= 0x2000;
    }
    match access & 0x7F {
        2 => mode |= 3,
        0 => mode |= 1,
        1 => mode |= 2,
        _ => {}
    }
    if oflag & O_APPEND != 0 {
        mode |= 0x80;
    }
    let binary = mode | 0x40;
    let kind = (oflag >> 8) & 3;
    if (kind == 0 && m.r32(FMODE) == 0x200) || (kind != 0 && kind & 2 != 0) {
        mode = binary;
    }
    set_io_mode(m, h, mode);
    h
}

/// A00CB read(h, buf, n): text mode drops CRs and stops at ^Z, leaving
/// the file just after it.
pub fn read(m: &mut Machine, h: u32, buf: u32, n: u32) -> u32 {
    let mode = io_mode(m, h);
    if mode == 0 {
        set_errno(m, 4);
        return FAIL;
    }
    if mode & 1 == 0 {
        set_errno(m, 6);
        return FAIL;
    }
    if mode & 0x40 != 0 {
        return match m.dos.read(h as u16, n) {
            Ok(b) => {
                write_bytes(m, buf, &b);
                b.len() as u32
            }
            Err(e) => dos_error(m, e as u32),
        };
    }
    let (mut left, mut total, mut out) = (n, 0u32, buf);
    loop {
        let got = match m.dos.read(h as u16, left) {
            Ok(b) => b,
            Err(e) => return dos_error(m, e as u32),
        };
        if got.is_empty() {
            return total;
        }
        write_bytes(m, out, &got);
        let mut kept = 0u32;
        for (i, &b) in got.iter().enumerate() {
            if b == 0x1A {
                let back = (i as i32) - (got.len() as i32) + 1;
                lseek(m, h, back as u32, 1);
                return total;
            }
            if b != 0x0D {
                m.w8(out + kept, b);
                kept += 1;
                total += 1;
            }
        }
        left = left.wrapping_sub(kept);
        out += kept;
        if mode & 0x2000 != 0 || left == 0 {
            return total;
        }
    }
}

fn write_bytes(m: &mut Machine, at: u32, b: &[u8]) {
    if at as u64 + b.len() as u64 <= m.mem.len() as u64 {
        m.note_write(at, b.len());
        m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
    } else {
        // a buffer off memory: the original's DOS read faults there; byte
        // by byte, the writes past MEM_TOP latch the guard's fault (and
        // panic outside one) instead of the slice panicking
        for (i, &x) in b.iter().enumerate() {
            m.w8(at.wrapping_add(i as u32), x);
        }
    }
}

/// A006E lseek(h, offset, whence): the new position, or -1.
pub fn lseek(m: &mut Machine, h: u32, offset: u32, whence: u32) -> u32 {
    // DOS takes CX:DX; AL the method
    match m.dos.seek(h as u16, offset as i32, whence as u8) {
        Ok(p) => p,
        Err(e) => {
            dos_error(m, e as u32);
            FAIL
        }
    }
}

/// A1004 remove(path): 0, or -1 with errno from the DOS error.
pub fn remove(m: &mut Machine, path: u32) -> u32 {
    let name = cstr(m, path);
    match m.dos.remove(&name) {
        Ok(()) => 0,
        Err(e) => dos_error(m, e as u32),
    }
}

/// A3917 close(h).
pub fn close(m: &mut Machine, h: u32) -> u32 {
    match m.dos.close(h as u16) {
        Ok(()) => {
            set_io_mode(m, h, 0);
            0
        }
        Err(_) => {
            set_errno(m, 4);
            FAIL
        }
    }
}

fn find_result(m: &mut Machine, find: u32, r: Result<crate::dos::Found, u16>) -> u32 {
    match r {
        Ok(f) => {
            write_bytes(m, find, &f.dta());
            0
        }
        // A9878: the DOS error goes to errno and back to the caller
        Err(e) => {
            dos_error(m, e as u32);
            e as u32
        }
    }
}

/// A13DA _dos_findfirst(path, attributes, find_t): the find_t is the DTA.
/// 0, or the DOS error.
pub fn dos_findfirst(m: &mut Machine, path: u32, attr: u32, find: u32) -> u32 {
    let name = cstr(m, path);
    let r = m.dos.find_first(find, &name, attr as u16);
    find_result(m, find, r)
}

/// A13F7 _dos_findnext(find_t).
pub fn dos_findnext(m: &mut Machine, find: u32) -> u32 {
    let r = m.dos.find_next(find);
    find_result(m, find, r)
}

/// A0B42 write(h, buf, n): append mode seeks to the end first; text mode
/// writes \n as \r\n through a stack buffer of 200h bytes (80h when the
/// stack is short - the port's stack never is), flushing as it fills.
/// A short DOS write sets errno 12 and returns what got out.
pub fn write(m: &mut Machine, h: u32, buf: u32, n: u32) -> u32 {
    let mode = io_mode(m, h);
    if mode == 0 {
        set_errno(m, 4);
        return FAIL;
    }
    if mode & 2 == 0 {
        set_errno(m, 6);
        return FAIL;
    }
    if mode & 0x80 != 0 {
        if let Err(e) = m.dos.seek(h as u16, 0, 2) {
            return dos_error(m, e as u32);
        }
    }
    if mode & 0x40 != 0 {
        if buf as u64 + n as u64 > crate::machine::MEM_TOP as u64 {
            // DOS reads the buffer past the top of memory: the original
            // faults there (touch the top so the guard's fault latches)
            m.r8(crate::machine::MEM_TOP);
            return FAIL;
        }
        let bytes = m.mem[buf as usize..(buf + n) as usize].to_vec();
        return match m.dos.write(h as u16, &bytes) {
            Ok(w) if w == n => n,
            Ok(w) => {
                set_errno(m, 12);
                w
            }
            Err(e) => dos_error(m, e as u32),
        };
    }
    const CHUNK: usize = 0x200;
    let mut out: Vec<u8> = Vec::with_capacity(CHUNK);
    let mut flushed_at = 0u32;
    let flush = |m: &mut Machine, out: &mut Vec<u8>, flushed_at: u32| -> Option<u32> {
        match m.dos.write(h as u16, out) {
            Ok(w) if w as usize == out.len() => {
                out.clear();
                None
            }
            Ok(w) => {
                set_errno(m, 12);
                Some(flushed_at.wrapping_add(w))
            }
            Err(e) => Some(dos_error(m, e as u32)),
        }
    };
    for i in 0..n {
        let c = m.r8(buf.wrapping_add(i));
        if c == b'\n' {
            out.push(b'\r');
            if out.len() == CHUNK {
                if let Some(r) = flush(m, &mut out, flushed_at) {
                    return r;
                }
                flushed_at = i;
            }
        }
        out.push(c);
        if out.len() == CHUNK {
            if let Some(r) = flush(m, &mut out, flushed_at) {
                return r;
            }
            flushed_at = i + 1;
        }
    }
    if !out.is_empty() {
        if let Some(r) = flush(m, &mut out, flushed_at) {
            return r;
        }
    }
    n
}

/// A1235 filelength(h): the size by seeking to the end and back; -1 when
/// the first seek fails.
pub fn filelength(m: &mut Machine, h: u32) -> u32 {
    let here = lseek(m, h, 0, 1);
    if here == FAIL {
        return FAIL;
    }
    let end = lseek(m, h, 0, 2);
    lseek(m, h, here, 0);
    end
}
