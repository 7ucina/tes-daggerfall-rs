//! The Watcom C library's buffered stdio, along the paths the game takes:
//! fopen, fscanf with %s, the getc/ungetc and buffer fill underneath, and
//! fclose. Only args.c (Z.CFG) and xxdef.c use stdio; everything else goes
//! through the POSIX layer in clib.rs.
//!
//! FILE (1Ah bytes; the standard ones in __iob at 189088, more on the
//! heap): +00 next character, +04 characters left in the buffer, +08
//! buffer, +0C flags (dword), +10 handle, +14 buffer size, +18 a one-byte
//! buffer used when no buffer could be allocated, +19 temporary file
//! number. Flags: 01 read, 02 write, 04 a character was pushed back that
//! differs from the buffer's, 08 buffer is ours to free, 10 end of file,
//! 20 error, 40 binary; byte 1: 02 line buffered, 04 unbuffered, 08
//! temporary file, 10 dirty (written), 20 checked for a device.
//!
//! Open streams are linked from [1AD3F8] by 8-byte records (next, FILE);
//! fclose moves a record to the free list at [1AA710] for the next fopen.
//!
//! Writing: fputc, fputs, vfprintf/fprintf/printf and fflush over the
//! buffer and ACC4F's flush, as the memory checker's report uses them
//! (crt.rs). Paths the game never takes (appending on open, temporary
//! files, fscanf conversions other than %s) give None.

use crate::clib::{self, dos_error, set_errno};
use crate::cstring::{memset_mc, tolower};
use crate::heap::{checked_free, checked_malloc};
use crate::machine::Machine;

const IOB: u32 = 0x18_9088;
const IOB_END: u32 = 0x18_9290;
pub const STREAMS: u32 = 0x1A_D3F8;
const FREE_LINKS: u32 = 0x1A_A710;
/// The C library's character classes, indexed by character + 1: 02 space,
/// 20 digit.
const CTYPE: u32 = 0x17_8630;
const FMODE: u32 = 0x18_9291;

const PTR: u32 = 0;
const CNT: u32 = 4;
const BASE: u32 = 8;
const FLAGS: u32 = 0xC;
const HANDLE: u32 = 0x10;
const BUFSIZE: u32 = 0x14;
const CH: u32 = 0x18;

const EOF: u32 = 0xFFFF_FFFF;

fn ctype(m: &Machine, c: u32) -> u8 {
    m.r8(CTYPE + (c.wrapping_add(1) & 0xFF))
}

fn is_space(m: &Machine, c: u32) -> bool {
    ctype(m, c) & 2 != 0
}

fn flag0(m: &Machine, fp: u32) -> u8 {
    m.r8(fp + FLAGS)
}

fn flag1(m: &Machine, fp: u32) -> u8 {
    m.r8(fp + FLAGS + 1)
}

/// AC7F6: a FILE for a new stream: a record from the free list, else a
/// free __iob slot (with a new 8-byte link), else a 22h-byte heap block
/// holding link and FILE. 0 (errno 5) when memory runs out.
fn alloc_file(m: &mut Machine) -> u32 {
    let (link, fp, flags);
    let free = m.r32(FREE_LINKS);
    if free != 0 {
        link = free;
        fp = m.r32(free + 4);
        flags = (m.r32(fp + FLAGS) & 0x4003) | 3;
        m.w32(FREE_LINKS, m.r32(free));
    } else {
        let mut slot = IOB;
        let mut found = None;
        while slot < IOB_END {
            if m.r8(slot + FLAGS) & 3 == 0 {
                found = Some(slot);
                break;
            }
            slot += 0x1A;
        }
        match found {
            Some(slot) => {
                let l = checked_malloc(m, 8);
                if l == 0 {
                    set_errno(m, 5);
                    return 0;
                }
                link = l;
                fp = slot;
                flags = 3;
            }
            None => {
                let block = checked_malloc(m, 0x22);
                if block == 0 {
                    set_errno(m, 5);
                    return 0;
                }
                link = block;
                fp = block + 8;
                flags = 0x4003;
            }
        }
    }
    memset_mc(m, fp, 0, 0x1A);
    m.w32(fp + FLAGS, flags);
    let head = m.r32(STREAMS);
    m.w32(link + 4, fp);
    m.w32(STREAMS, link);
    m.w32(link, head);
    fp
}

/// AC89E: unlink the stream's record onto the free list (its FILE keeps
/// the read/write bits set, as the original leaves it).
fn release_file(m: &mut Machine, fp: u32) {
    let mut at = STREAMS;
    loop {
        let link = m.r32(at);
        if link == 0 {
            return;
        }
        if m.r32(link + 4) == fp {
            m.w8(fp + FLAGS, m.r8(fp + FLAGS) | 3);
            m.w32(at, m.r32(link));
            let free = m.r32(FREE_LINKS);
            m.w32(FREE_LINKS, link);
            m.w32(link, free);
            return;
        }
        at = link;
    }
}

/// A2EFC: the stream flags for a mode string ("r", "w+", "rb", ...);
/// 0 and errno 9 for a mode not starting with r, w or a.
fn mode_flags(m: &mut Machine, mode: u32) -> u32 {
    let c = tolower(m.r8(mode) as u32) as u8;
    if !matches!(c, b'r' | b'w' | b'a') {
        set_errno(m, 9);
        return 0;
    }
    let binary_default = m.r32(FMODE) == 0x200;
    let (m1, m2) = (m.r8(mode + 1), m.r8(mode + 2));
    let mut f: u32 = if m1 == b'+' {
        if m2 == b'b' || (m2 != b't' && binary_default) { 0x43 } else { 3 }
    } else if m1 == b'b' {
        if m2 == b'+' { 0x43 } else { 0x40 }
    } else if m1 == b't' {
        // the original falls into the '+' branch's register here
        if m2 == b'+' { 3 } else { 0 }
    } else if binary_default {
        0x40
    } else {
        0
    };
    f |= match c {
        b'w' => 2,
        b'a' => 0x82,
        _ => 1,
    };
    f
}

/// ACA33: check once whether the stream is a device; a device without a
/// buffering mode becomes line buffered.
fn tty_check(m: &mut Machine, fp: u32) {
    if flag1(m, fp) & 0x20 != 0 {
        return;
    }
    let h = m.r32(fp + HANDLE) as u16;
    if m.dos.ioctl_info(h).map(|w| w & 0x80 != 0).unwrap_or(false) {
        let mut b = flag1(m, fp) | 0x20;
        m.w8(fp + FLAGS + 1, b);
        if b & 7 == 0 {
            b |= 2;
            m.w8(fp + FLAGS + 1, b);
        }
    }
}

/// A2FB0: open `name` on the FILE `fp`. 0 if the open fails (the FILE is
/// released).
fn open_on(m: &mut Machine, name: u32, mode: u32, fp: u32, share: u32) -> Option<u32> {
    m.w8(fp + FLAGS, flag0(m, fp) & 0xFC);
    let f = mode_flags(m, mode);
    m.w32(fp + FLAGS, m.r32(fp + FLAGS) | f);
    let c = tolower(m.r8(mode) as u32) as u8;
    let text = if m.r8(fp + FLAGS) & 0x40 != 0 { 0x200 } else { 0x100 };
    let (oflag, pmode) = if c == b'r' {
        let rw = if m.r8(fp + FLAGS) & 2 != 0 { 2 } else { 0 };
        (rw | text, 0)
    } else {
        let w = (m.r8(fp + FLAGS) & 1 != 0) as u32 + 0x21;
        let w = if c == b'a' { w | 0x10 } else { w | 0x40 };
        (w | text, 0x180)
    };
    let h = clib::sopen(m, name, oflag, share, pmode);
    m.w32(fp + HANDLE, h);
    if h == EOF {
        release_file(m, fp);
        return Some(0);
    }
    m.w32(fp + CNT, 0);
    m.w32(fp + BASE, 0);
    m.w32(fp + BUFSIZE, 0);
    if c == b'a' {
        return None; // AC937 fseek to the end: append is never used
    }
    tty_check(m, fp);
    Some(fp)
}

/// A3093 fopen(name, mode): the FILE, or 0.
pub fn fopen(m: &mut Machine, name: u32, mode: u32) -> Option<u32> {
    let fp = alloc_file(m);
    if fp == 0 {
        return Some(0);
    }
    open_on(m, name, mode, fp, 0)
}

/// AD3EF: give the stream its buffer (86h line buffered, 1 unbuffered,
/// else 1000h, unless already sized); the one-byte buffer if malloc fails.
fn alloc_buffer(m: &mut Machine, fp: u32) {
    tty_check(m, fp);
    if m.r32(fp + BUFSIZE) == 0 {
        let b = flag1(m, fp);
        let size = if b & 2 != 0 {
            0x86
        } else if b & 4 != 0 {
            1
        } else {
            0x1000
        };
        m.w32(fp + BUFSIZE, size);
    }
    let base = checked_malloc(m, m.r32(fp + BUFSIZE));
    m.w32(fp + BASE, base);
    if base == 0 {
        m.w32(fp + BASE, fp + CH);
        m.w32(fp + BUFSIZE, 1);
        let b = (flag1(m, fp) & 0xF8) | 4;
        m.w8(fp + FLAGS + 1, b);
    } else {
        m.w8(fp + FLAGS, flag0(m, fp) | 8);
    }
    m.w32(fp + CNT, 0);
    m.w32(fp + PTR, m.r32(fp + BASE));
}

/// ACB1C _filbuf: read the next bufferful; the count (0 at end of file,
/// flag 10h; error: flag 20h).
fn filbuf(m: &mut Machine, fp: u32) -> Option<u32> {
    if m.r32(fp + BASE) == 0 {
        alloc_buffer(m, fp);
    }
    let b1 = flag1(m, fp);
    if b1 & 0x20 != 0 && b1 & 6 != 0 {
        return None; // B736D: flush stdout before reading a device
    }
    let flags = m.r32(fp + FLAGS);
    m.w32(fp + PTR, m.r32(fp + BASE));
    m.w8(fp + FLAGS, flag0(m, fp) & 0xFB);
    if flags & 0x2400 == 0x2400 && m.r32(fp + HANDLE) == 0 {
        return None; // B739C: the console
    }
    let n = if flag1(m, fp) & 4 != 0 { 1 } else { m.r32(fp + BUFSIZE) };
    let h = m.r32(fp + HANDLE) as u16;
    // B73B9: a plain DOS read into the buffer
    let got = match m.dos.read(h, n) {
        Ok(bytes) => {
            let at = m.r32(fp + PTR);
            for (i, &b) in bytes.iter().enumerate() {
                m.w8(at + i as u32, b);
            }
            bytes.len() as u32
        }
        Err(e) => dos_error(m, e as u32),
    };
    m.w32(fp + CNT, got);
    let cnt = got as i32;
    if cnt <= 0 {
        if cnt == 0 {
            m.w8(fp + FLAGS, flag0(m, fp) | 0x10);
        } else {
            m.w32(fp + CNT, 0);
            m.w8(fp + FLAGS, flag0(m, fp) | 0x20);
        }
    }
    Some(m.r32(fp + CNT))
}

/// Take the next buffered character (the count already decremented).
fn take(m: &mut Machine, fp: u32) -> u32 {
    let p = m.r32(fp + PTR);
    m.w32(fp + PTR, p + 1);
    m.r8(p) as u32
}

/// ACAED: fill the buffer and take its first character, or EOF.
fn fill_getc(m: &mut Machine, fp: u32) -> Option<u32> {
    if filbuf(m, fp)? == 0 {
        return Some(EOF);
    }
    m.w32(fp + CNT, m.r32(fp + CNT).wrapping_sub(1));
    Some(take(m, fp))
}

fn next_char(m: &mut Machine, fp: u32) -> Option<u32> {
    let cnt = m.r32(fp + CNT).wrapping_sub(1);
    m.w32(fp + CNT, cnt);
    if (cnt as i32) < 0 { fill_getc(m, fp) } else { Some(take(m, fp)) }
}

/// ACA64 fgetc: in text mode a CR is dropped (whatever follows it) and
/// ^Z is the end of the file.
pub fn fgetc(m: &mut Machine, fp: u32) -> Option<u32> {
    if flag0(m, fp) & 1 == 0 {
        set_errno(m, 4);
        m.w8(fp + FLAGS, flag0(m, fp) | 0x20);
        return Some(EOF);
    }
    let mut c = next_char(m, fp)?;
    if flag0(m, fp) & 0x40 == 0 {
        if c == 0xD {
            c = next_char(m, fp)?;
        }
        if c == 0x1A {
            m.w8(fp + FLAGS, flag0(m, fp) | 0x10);
            c = EOF;
        }
    }
    Some(c)
}

/// ACBC7 ungetc(c, fp).
pub fn ungetc(m: &mut Machine, c: u32, fp: u32) -> u32 {
    if c == EOF || flag1(m, fp) & 0x10 != 0 || flag0(m, fp) & 1 == 0 {
        return EOF;
    }
    if m.r32(fp + BASE) == 0 {
        alloc_buffer(m, fp);
    }
    let cnt = m.r32(fp + CNT);
    let at;
    if cnt == 0 {
        at = m.r32(fp + BASE).wrapping_add(m.r32(fp + BUFSIZE)).wrapping_sub(1);
        m.w32(fp + PTR, at);
        m.w8(fp + FLAGS, flag0(m, fp) | 4);
        m.w32(fp + CNT, 1);
    } else {
        if m.r32(fp + PTR) == m.r32(fp + BASE) {
            return EOF;
        }
        at = m.r32(fp + PTR).wrapping_sub(1);
        m.w32(fp + CNT, cnt.wrapping_add(1));
        m.w32(fp + PTR, at);
        if m.r8(at) as u32 != c & 0xFF {
            m.w8(fp + FLAGS, flag0(m, fp) | 4);
        }
    }
    m.w8(at, c as u8);
    m.w8(fp + FLAGS, flag0(m, fp) & 0xEF);
    c & 0xFF
}

/// ACD0E: the file position as the caller sees it (the DOS position less
/// what is still buffered, or plus what is written but not flushed).
fn tell(m: &mut Machine, fp: u32) -> u32 {
    let h = m.r32(fp + HANDLE);
    let pos = clib::lseek(m, h, 0, 1);
    let cnt = m.r32(fp + CNT);
    if pos == EOF || cnt == 0 {
        return pos;
    }
    if flag1(m, fp) & 0x10 != 0 { pos.wrapping_add(cnt) } else { pos.wrapping_sub(cnt) }
}

/// B73D8: write `n` bytes untranslated (an append stream seeks to the end
/// first); the count written, or -1 with errno from the DOS error. A short
/// write sets errno 12.
fn raw_write(m: &mut Machine, h: u32, buf: u32, n: u32) -> u32 {
    if clib::io_mode(m, h) & 0x80 != 0 {
        if let Err(e) = m.dos.seek(h as u16, 0, 2) {
            return dos_error(m, e as u32);
        }
    }
    let bytes = m.mem[buf as usize..buf.wrapping_add(n) as usize].to_vec();
    match m.dos.write(h as u16, &bytes) {
        Ok(w) => {
            if w != n {
                set_errno(m, 12);
            }
            w
        }
        Err(e) => dos_error(m, e as u32),
    }
}

/// ACC4F: write out what is buffered (a dirty stream); a clean one gives
/// back what it read ahead (unless a device). 0, or -1 (error flag 20h).
pub fn flush(m: &mut Machine, fp: u32) -> u32 {
    let mut r = 0;
    if flag1(m, fp) & 0x10 != 0 {
        m.w8(fp + FLAGS + 1, flag1(m, fp) & 0xEF);
        if flag0(m, fp) & 2 != 0 && m.r32(fp + BASE) != 0 {
            let (h, base, cnt) = (m.r32(fp + HANDLE), m.r32(fp + BASE), m.r32(fp + CNT));
            let w = raw_write(m, h, base, cnt);
            if w == EOF {
                m.w8(fp + FLAGS, flag0(m, fp) | 0x20);
                r = EOF;
            } else if w != m.r32(fp + CNT) {
                set_errno(m, 12);
                m.w8(fp + FLAGS, flag0(m, fp) | 0x20);
                r = EOF;
            }
        }
    } else if m.r32(fp + BASE) != 0 {
        m.w8(fp + FLAGS, flag0(m, fp) & 0xEF);
        if flag1(m, fp) & 0x20 == 0 {
            let cnt = m.r32(fp + CNT);
            if cnt != 0 {
                let h = m.r32(fp + HANDLE);
                if clib::lseek(m, h, cnt.wrapping_neg(), 1) == EOF {
                    m.w8(fp + FLAGS, flag0(m, fp) | 0x20);
                    r = EOF;
                }
            }
        }
    }
    m.w32(fp + CNT, 0);
    m.w32(fp + PTR, m.r32(fp + BASE));
    r
}

/// AD34B fputc: in text mode \n goes out as \r\n; the buffer is flushed
/// when full, after a \n on a line-buffered stream, and after every
/// character on an unbuffered one. The character, or -1.
pub fn fputc(m: &mut Machine, c: u32, fp: u32) -> u32 {
    if flag0(m, fp) & 2 == 0 {
        set_errno(m, 4);
        m.w8(fp + FLAGS, flag0(m, fp) | 0x20);
        return EOF;
    }
    if m.r32(fp + BASE) == 0 {
        alloc_buffer(m, fp);
    }
    let mut when = 0x400;
    let put = |m: &mut Machine, b: u8| {
        m.w8(fp + FLAGS + 1, flag1(m, fp) | 0x10);
        let p = m.r32(fp + PTR);
        m.w8(p, b);
        m.w32(fp + PTR, p.wrapping_add(1));
        m.w32(fp + CNT, m.r32(fp + CNT).wrapping_add(1));
    };
    if c == u32::from(b'\n') {
        when = 0x600;
        if flag0(m, fp) & 0x40 == 0 {
            put(m, b'\r');
            if m.r32(fp + CNT) == m.r32(fp + BUFSIZE) && flush(m, fp) != 0 {
                return EOF;
            }
        }
    }
    put(m, c as u8);
    if (when & m.r32(fp + FLAGS) != 0 || m.r32(fp + CNT) == m.r32(fp + BUFSIZE)) && flush(m, fp) != 0 {
        return EOF;
    }
    c & 0xFF
}

/// B6E16 fputs(s, fp): an unbuffered stream is line buffered for the
/// while and flushed after. The characters written, or -1.
pub fn fputs(m: &mut Machine, s: u32, fp: u32) -> u32 {
    if m.r32(fp + BASE) == 0 {
        alloc_buffer(m, fp);
    }
    let unbuffered = flag1(m, fp) & 4 != 0;
    if unbuffered {
        m.w8(fp + FLAGS + 1, (flag1(m, fp) & 0xF9) | 2);
    }
    let mut r = 0;
    let mut at = s;
    loop {
        let c = m.r8(at);
        if c == 0 {
            break;
        }
        at = at.wrapping_add(1);
        if fputc(m, c as u32, fp) == EOF {
            r = EOF;
            break;
        }
    }
    if unbuffered {
        m.w8(fp + FLAGS + 1, (flag1(m, fp) & 0xF9) | 4);
        if r == 0 {
            r = flush(m, fp);
        }
    }
    if r == 0 { at.wrapping_sub(s) } else { r }
}

/// A368F vfprintf(fp, fmt, va): an unbuffered stream is fully buffered
/// for the while and flushed after; the stream's end-of-file and error
/// flags are kept across it. The characters, or -1 if an error is set.
pub fn vfprintf(m: &mut Machine, fp: u32, fmt: u32, va: u32) -> Option<u32> {
    let kept = m.r32(fp + FLAGS) & 0x30;
    m.w8(fp + FLAGS, flag0(m, fp) & 0xCF);
    if m.r32(fp + BASE) == 0 {
        alloc_buffer(m, fp);
    }
    let unbuffered = flag1(m, fp) & 4 != 0;
    if unbuffered {
        m.w8(fp + FLAGS + 1, (flag1(m, fp) & 0xFA) | 1);
    }
    let mut n = crate::printf::prtf(m, crate::printf::Sink::Stream(fp), fmt, va)?;
    if unbuffered {
        m.w8(fp + FLAGS + 1, (flag1(m, fp) & 0xFA) | 4);
        flush(m, fp);
    }
    if flag0(m, fp) & 0x20 != 0 {
        n = EOF;
    }
    m.w32(fp + FLAGS, m.r32(fp + FLAGS) | kept);
    Some(n)
}

/// stdout (__iob[1]).
pub const STDOUT: u32 = 0x18_90A2;

/// 9DAEE printf(fmt, ...) to stdout; `va` addresses the arguments.
pub fn printf(m: &mut Machine, fmt: u32, va: u32) -> Option<u32> {
    vfprintf(m, STDOUT, fmt, va)
}

/// B704C fflush(fp); fflush(NULL) (B7368, every stream) gives None.
pub fn fflush(m: &mut Machine, fp: u32) -> Option<u32> {
    if fp == 0 {
        return None;
    }
    Some(flush(m, fp))
}

/// A3280: flush, put the DOS position where the caller is, close the
/// handle, free the buffer.
fn close_stream(m: &mut Machine, fp: u32) -> Option<u32> {
    if m.r32(fp + FLAGS) == 0 {
        return Some(EOF);
    }
    let mut r = 0;
    if flag1(m, fp) & 0x10 != 0 {
        r = flush(m, fp);
    }
    let pos = tell(m, fp);
    if pos != EOF {
        let h = m.r32(fp + HANDLE);
        clib::lseek(m, h, pos, 0);
    }
    let h = m.r32(fp + HANDLE);
    r |= clib::close(m, h);
    if flag0(m, fp) & 8 != 0 {
        let base = m.r32(fp + BASE);
        checked_free(m, base);
        m.w32(fp + BASE, 0);
    }
    if flag1(m, fp) & 8 != 0 {
        return None; // A3217/ACD3E: removing a temporary file
    }
    Some(r)
}

/// A31C7 fclose: -1 for a FILE no stream record names.
pub fn fclose(m: &mut Machine, fp: u32) -> Option<u32> {
    let mut link = m.r32(STREAMS);
    while link != 0 {
        if m.r32(link + 4) == fp {
            // A31F6
            let r = close_stream(m, fp)?;
            release_file(m, fp);
            return Some(r);
        }
        link = m.r32(link);
    }
    Some(EOF)
}

/// The scanf engine's state (A317F's frame, A16D1's for a string): the
/// stream, or the string's next character (sscanf), the field width (-1 =
/// none) and flags: 01 assign, 02 end of input, 04 far, 08 near, 10 short,
/// 20 long, 40 long double.
struct Scan {
    fp: u32,
    text: Option<u32>,
    width: u32,
    flags: u8,
}

impl Scan {
    /// A3129 / A16A4: the next character; end of input sets flag 02. For a
    /// string (A16A4) its NUL is the end of input; the pointer stays on it.
    fn getc(&mut self, m: &mut Machine) -> Option<u32> {
        if let Some(p) = self.text {
            let c = m.r8(p) as u32;
            if c == 0 {
                self.flags |= 2;
                return Some(EOF);
            }
            self.text = Some(p.wrapping_add(1));
            return Some(c);
        }
        let fp = self.fp;
        let p = m.r32(fp + PTR);
        let c = if (m.r32(fp + CNT) as i32) > 0
            && flag0(m, fp) & 4 == 0
            && m.r8(p) != 0xD
            && m.r8(p) != 0x1A
        {
            m.w32(fp + CNT, m.r32(fp + CNT).wrapping_sub(1));
            take(m, fp)
        } else {
            fgetc(m, fp)?
        };
        if c == EOF {
            self.flags |= 2;
        }
        Some(c)
    }

    /// A3177 / A16CD: put `c` back. A16CD, a string's, steps back one
    /// character whatever `c` (the engine never puts back EOF).
    fn ungetc(&mut self, m: &mut Machine, c: u32) {
        if let Some(p) = self.text {
            self.text = Some(p.wrapping_sub(1));
            return;
        }
        ungetc(m, c, self.fp);
    }

    /// AAE2E: the next character within the field width.
    fn getc_width(&mut self, m: &mut Machine) -> Option<u32> {
        let w = self.width;
        self.width = w.wrapping_sub(1);
        if w == 0 {
            return Some(EOF);
        }
        let c = self.getc(m)?;
        Some(if self.flags & 2 != 0 { EOF } else { c })
    }

    /// AA601: skip blanks in the input; how many.
    fn skip_space(&mut self, m: &mut Machine) -> Option<u32> {
        let mut n = 0;
        loop {
            let c = self.getc(m)?;
            if is_space(m, c) {
                n += 1;
                continue;
            }
            if self.flags & 2 == 0 {
                self.ungetc(m, c);
            }
            return Some(n);
        }
    }

    /// AA528: '*', width, N/F, h/l/w/L after a '%'.
    fn spec(&mut self, m: &Machine, mut p: u32) -> u32 {
        self.flags = (self.flags | 1) & 3;
        self.width = EOF;
        if m.r8(p) == b'*' {
            self.flags &= !1;
            p += 1;
        }
        if ctype(m, m.r8(p) as u32) & 0x20 != 0 {
            let mut w: u32 = 0;
            while ctype(m, m.r8(p) as u32) & 0x20 != 0 {
                w = w.wrapping_mul(10).wrapping_add(m.r8(p) as u32).wrapping_sub(0x30);
                p += 1;
            }
            self.width = w;
        }
        match m.r8(p) {
            b'N' => {
                self.flags |= 8;
                p += 1;
            }
            b'F' => {
                self.flags |= 4;
                p += 1;
            }
            _ => {}
        }
        match m.r8(p) {
            b'h' => {
                self.flags |= 0x10;
                p += 1;
            }
            b'l' | b'w' => {
                self.flags |= 0x20;
                p += 1;
            }
            b'L' => {
                self.flags |= 0x40;
                p += 1;
            }
            _ => {}
        }
        p
    }

    /// AA6BC %s: blanks skipped, then characters up to a blank, the end
    /// of input or the width; the count includes the blanks skipped. The
    /// first character spends the width here, the rest in AAE2E; the one
    /// that ends the field is put back unless it was the end of input.
    fn string(&mut self, m: &mut Machine, va: &mut u32) -> Option<u32> {
        let size = if self.flags & 0x20 != 0 { 2 } else { 1 };
        let mut dst = 0;
        if self.flags & 1 != 0 {
            dst = m.r32(*va);
            *va += if self.flags & 4 != 0 { 8 } else { 4 };
        }
        let mut n = 0u32;
        let mut c;
        loop {
            c = self.getc(m)?;
            if !is_space(m, c) {
                break;
            }
            n += 1;
        }
        if self.flags & 2 != 0 {
            n = 0;
        } else {
            'field: {
                let w = self.width;
                self.width = w.wrapping_sub(1);
                if w != 0 {
                    loop {
                        n += 1;
                        if self.flags & 1 != 0 {
                            if size == 1 {
                                m.w8(dst, c as u8);
                            } else {
                                m.w16(dst, c as u16);
                            }
                            dst = dst.wrapping_add(size);
                        }
                        c = self.getc_width(m)?;
                        if c == EOF {
                            break 'field;
                        }
                        if is_space(m, c) {
                            break;
                        }
                    }
                }
                self.ungetc(m, c);
            }
        }
        if self.flags & 1 != 0 && (n as i32) > 0 {
            if size == 1 {
                m.w8(dst, 0);
            } else {
                m.w16(dst, 0);
            }
        }
        Some(n)
    }

    /// AAC0F %d %i %o %u %x %X %p: an integer in `base` (0: by its prefix,
    /// 0x for 16, 0 for 8, else 10), a sign taken when `signed` (all but
    /// %u). Blanks are skipped outside the width; the first character
    /// spends it, the rest go through AAE2E. A 0x/0X prefix (base 0 or 16)
    /// counts two characters and no digit, so "0x" alone fails; the digits
    /// wrap. The character that ends the field is put back (with a width
    /// of 0, the first one), but not the end of input or of the width
    /// (EOF). The count: digits plus
    /// blanks, sign and prefix, 0 for none (nothing stored); a short
    /// stores 16 bits, anything else 32. (The ':' segment branch needs
    /// flag 80h, which the format parser never leaves set.)
    fn integer(&mut self, m: &mut Machine, va: &mut u32, base: u32, signed: bool) -> Option<u32> {
        let mut extra = 0u32;
        let mut digits = 0u32;
        let mut acc = 0u32;
        let mut sign = b'+' as u32;
        let mut c;
        loop {
            c = self.getc(m)?;
            if !is_space(m, c) {
                break;
            }
            extra = extra.wrapping_add(1);
        }
        'field: {
            if self.flags & 2 != 0 {
                break 'field;
            }
            let w = self.width;
            self.width = w.wrapping_sub(1);
            if w != 0 {
                if signed && (c == b'+' as u32 || c == b'-' as u32) {
                    sign = c;
                    extra = extra.wrapping_add(1);
                    c = self.getc_width(m)?;
                    if c == EOF {
                        break 'field;
                    }
                }
                let mut base = base;
                if base == 0 || base == 16 {
                    if c == b'0' as u32 {
                        digits = 1;
                        c = self.getc_width(m)?;
                        if c == EOF {
                            break 'field;
                        }
                        if c == b'x' as u32 || c == b'X' as u32 {
                            extra = extra.wrapping_add(2);
                            c = self.getc_width(m)?;
                            digits = 0;
                            if c == EOF {
                                break 'field;
                            }
                            base = 16;
                        } else if base == 0 {
                            base = 8;
                        }
                    } else if base == 0 {
                        base = 10;
                    }
                }
                loop {
                    let v = digit_value(c);
                    if v as i32 >= base as i32 {
                        break;
                    }
                    acc = acc.wrapping_mul(base).wrapping_add(v);
                    digits += 1;
                    c = self.getc_width(m)?;
                    if c == EOF {
                        break 'field;
                    }
                }
            }
            self.ungetc(m, c);
        }
        if sign == b'-' as u32 {
            acc = acc.wrapping_neg();
        }
        if (digits as i32) <= 0 {
            return Some(digits);
        }
        let n = digits.wrapping_add(extra);
        if self.flags & 1 != 0 {
            let dst = m.r32(*va);
            *va += if self.flags & 4 != 0 { 8 } else { 4 };
            if self.flags & 0x10 != 0 {
                m.w16(dst, acc as u16);
            } else {
                m.w32(dst, acc);
            }
        }
        Some(n)
    }

    /// AA7AA %n: the characters read so far stored (16 bits for h, else
    /// 32) unless starred; not counted as assigned.
    fn count(&mut self, m: &mut Machine, va: &mut u32, chars: u32) {
        if self.flags & 1 == 0 {
            return;
        }
        let dst = m.r32(*va);
        *va += if self.flags & 4 != 0 { 8 } else { 4 };
        if self.flags & 0x10 != 0 {
            m.w16(dst, chars as u16);
        } else {
            m.w32(dst, chars);
        }
    }
}

/// AAE07: a character's value as a digit (letters either case), 16 for
/// none.
fn digit_value(c: u32) -> u32 {
    let c = c as i32;
    if (0x30..=0x39).contains(&c) {
        return (c - 0x30) as u32;
    }
    let l = crate::cstring::tolower(c as u32) as i32;
    if (0x61..=0x66).contains(&l) { (l - 0x57) as u32 } else { 0x10 }
}

/// AA307 with A3129/A3177: the scanf engine over a stream; `va` addresses
/// the pointer arguments. The fields assigned, or -1 when the input ended
/// before any. %e %f %g %[ %c and %n give None.
pub fn vfscanf(m: &mut Machine, fp: u32, fmt: u32, va: u32) -> Option<u32> {
    scan(m, Scan { fp, text: None, width: 0, flags: 0 }, fmt, va)
}

/// A16D1 vsscanf: the engine over the string at `text` (A16A4/A16CD).
pub fn vsscanf(m: &mut Machine, text: u32, fmt: u32, va: u32) -> Option<u32> {
    scan(m, Scan { fp: 0, text: Some(text), width: 0, flags: 0 }, fmt, va)
}

/// A16F8 sscanf(text, fmt, ...): `va` addresses the arguments after fmt.
pub fn sscanf(m: &mut Machine, text: u32, fmt: u32, va: u32) -> Option<u32> {
    vsscanf(m, text, fmt, va)
}

/// AA307 itself, over either source.
fn scan(m: &mut Machine, mut s: Scan, fmt: u32, va: u32) -> Option<u32> {
    let mut va = va;
    let mut p = fmt;
    let mut assigned = 0u32;
    let mut chars = 0u32;
    s.flags &= !2;
    loop {
        let c = m.r8(p) as u32;
        p += 1;
        if c == 0 {
            break;
        }
        if is_space(m, c) {
            chars = chars.wrapping_add(s.skip_space(m)?);
        } else if c != b'%' as u32 {
            let g = s.getc(m)?;
            if g != c {
                if s.flags & 2 == 0 {
                    s.ungetc(m, g);
                }
                break;
            }
            chars = chars.wrapping_add(1);
        } else {
            p = s.spec(m, p);
            let conv = m.r8(p);
            if conv != 0 {
                p += 1;
            }
            match conv {
                b's' => {
                    let r = s.string(m, &mut va)?;
                    if (r as i32) <= 0 {
                        break;
                    }
                    chars = chars.wrapping_add(r);
                    if s.flags & 1 != 0 {
                        assigned += 1;
                    }
                }
                b'%' => {
                    let g = s.getc(m)?;
                    if g != b'%' as u32 {
                        if s.flags & 2 == 0 {
                            s.ungetc(m, g);
                        }
                        break;
                    }
                    chars = chars.wrapping_add(1);
                }
                b'd' | b'i' | b'o' | b'u' | b'x' | b'X' | b'p' => {
                    let (base, signed) = match conv {
                        b'd' => (10, true),
                        b'i' => (0, true),
                        b'o' => (8, true),
                        b'u' => (10, false),
                        _ => (16, true),
                    };
                    let r = s.integer(m, &mut va, base, signed)?;
                    if (r as i32) <= 0 {
                        break;
                    }
                    chars = chars.wrapping_add(r);
                    if s.flags & 1 != 0 {
                        assigned += 1;
                    }
                }
                b'n' => s.count(m, &mut va, chars),
                b'e' | b'E' | b'f' | b'g' | b'G' | b'[' | b'c' => return None,
                _ => {}
            }
        }
        if s.flags & 2 != 0 {
            // a %n right after the end of input still gets its count
            if m.r8(p) == b'%' {
                let q = s.spec(m, p + 1);
                if m.r8(q) == b'n' {
                    s.count(m, &mut va, chars);
                }
            }
            break;
        }
    }
    if assigned == 0 && s.flags & 2 != 0 { Some(EOF) } else { Some(assigned) }
}

/// A31A6 fscanf(fp, fmt, ...): `va` addresses the arguments after fmt.
pub fn fscanf(m: &mut Machine, fp: u32, fmt: u32, va: u32) -> Option<u32> {
    vfscanf(m, fp, fmt, va)
}
