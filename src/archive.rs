//! archive.c: BSA archives. A BSA ends with its directory, and starts with
//! a word count and a word type: type 100h has 12h-byte records (a 0Eh-byte
//! name, then a dword size), any other type 8-byte records (dword id,
//! dword size). Records follow each other from offset 4.
//!
//! Per open archive, indexed by its DOS handle:
//!   196354 + 0Dh*h  name it was opened by (strcpy: a longer name runs on
//!                   into the next handle's)
//!   19632C + 2*h    record count       196304 + 2*h  type
//!   1962B4 + 4*h    directory (heap, or the caller's buffer)
//!
//! 1335E writes a record back in place (the region map bits, MAPSAVE.SAV).

use crate::clib;
use crate::disk::{self, sprintf_at, strcpy_checked, strnicmp};
use crate::heap;
use crate::machine::Machine;

pub const NAMES: u32 = 0x19_6354;
pub const COUNTS: u32 = 0x19_632C;
pub const DIRS: u32 = 0x19_62B4;
pub const TYPES: u32 = 0x19_6304;
/// "archive.c".
pub const ARCHIVE_C: u32 = 0x17_0150;
/// Pointer to the buffer the not-found message is written into.
pub const MESSAGE: u32 = 0x19_5C44;
const FMT_NAME: u32 = 0x17_015A;
const FMT_ID: u32 = 0x17_0172;
const FREED: u32 = 0x9797_9797;
/// 12E04's two header words (stack locals in the original).
const HEADER: u32 = disk::SCRATCH + 0x200;

pub trait ArchiveHooks {
    /// 50069: the fatal error box's message at `msg` (Machine::fatal_box ends the game).
    fn error(&mut self, m: &mut Machine, msg: u32);
}

fn kind(m: &Machine, h: u32) -> i32 {
    m.r16(TYPES + 2 * h) as i16 as i32
}

fn count(m: &Machine, h: u32) -> i32 {
    m.r16(COUNTS + 2 * h) as i16 as i32
}

fn rec_size(named: bool) -> u32 {
    if named { 0x12 } else { 8 }
}

/// 12E04: open an archive and read its directory into `dir` (0: onto the
/// heap). With `hd`, opens under the hard-disk root and retries until it
/// opens - forever in the original (None here). Returns the handle, or the
/// failed open's result (below 1).
pub fn open(m: &mut Machine, name: u32, dir: u32, hd: bool) -> Option<u32> {
    let h = if hd {
        let h = disk::open_hd(m, name)?;
        if (h as i32) < 1 {
            return None;
        }
        h
    } else {
        disk::open(m, name)?
    };
    if (h as i32) < 1 {
        return Some(h);
    }
    strcpy_checked(m, NAMES + h * 0xD, name, 0xD, 0x20, ARCHIVE_C);
    // a short read would leave the stack words as they were: none of the
    // vectors' archives are that short
    clib::read(m, h, HEADER, 2);
    clib::read(m, h, HEADER + 2, 2);
    let n = m.r16(HEADER) as i16 as i32;
    let t = m.r16(HEADER + 2) as i16 as i32;
    let size = if t == 0x100 { n.wrapping_mul(0x12) } else { n << 3 } as u32;
    let dir = if dir == 0 { heap::alloc(m, size, ARCHIVE_C, 0x2A) } else { dir };
    m.w16(COUNTS + 2 * h, n as u16);
    m.w32(DIRS + 4 * h, dir);
    m.w16(TYPES + 2 * h, t as u16);
    clib::lseek(m, h, size.wrapping_neg(), 2);
    clib::read(m, h, dir, size);
    Some(h)
}

/// 12F27: close an archive, freeing its directory.
pub fn close(m: &mut Machine, h: u32) {
    if h == 0 {
        return;
    }
    m.w16(COUNTS + 2 * h, 0);
    let dir = m.r32(DIRS + 4 * h);
    if dir != 0 && dir != FREED {
        heap::release(m, dir, ARCHIVE_C, 0x43);
        m.w32(DIRS + 4 * h, FREED);
    }
    m.w32(DIRS + 4 * h, 0);
    m.w16(TYPES + 2 * h, 0);
    clib::close(m, h);
}

/// 12FCE: the record index of `name` (first `n` characters, any case) in a
/// named archive, or of id `n` in another. Not found: the message goes to
/// [195C44] and the error hook, and the result is 0 - as for the first
/// record. With [195C44] unset the original's sprintf logs the bad pointer
/// to MEMCHECK.LOG, writes the message into low memory and reaches the
/// fatal box; the port's sprintf gives None there (see printf::sprintf).
pub fn find(m: &mut Machine, hooks: &mut impl ArchiveHooks, h: u32, name: u32, n: u32) -> Option<u32> {
    let named = kind(m, h) == 0x100;
    let mut rec = m.r32(DIRS + 4 * h);
    let mut i = 0;
    while count(m, h) > i {
        let hit = if named { strnicmp(m, name, rec, n) == 0 } else { n == m.r32(rec) };
        if hit {
            return Some(i as u32);
        }
        rec = rec.wrapping_add(rec_size(named));
        i += 1;
    }
    let msg = m.r32(MESSAGE);
    let archive = NAMES + h * 0xD;
    if named {
        sprintf_at(m, ARCHIVE_C, 0x69, msg, FMT_NAME, &[name, archive])?;
    } else {
        sprintf_at(m, ARCHIVE_C, 0x6B, msg, FMT_ID, &[n, archive])?;
    }
    if m.fatal_box(|m| hooks.error(m, msg)) {
        return None;
    }
    Some(0)
}

/// 13131: the size of record `i`.
pub fn size(m: &Machine, h: u32, i: u32) -> u32 {
    let named = kind(m, h) == 0x100;
    let rec = m.r32(DIRS + 4 * h).wrapping_add(i.wrapping_mul(rec_size(named)));
    m.r32(rec.wrapping_add(if named { 0xE } else { 4 }))
}

/// The offset of record `i` and its directory entry (the sum over the
/// records before it, from 4).
fn locate(m: &Machine, h: u32, i: u32) -> (u32, u32) {
    let named = kind(m, h) == 0x100;
    let field = if named { 0xE } else { 4 };
    let mut rec = m.r32(DIRS + 4 * h);
    let mut off = 4u32;
    let mut k = 0i32;
    while k < i as i32 {
        off = off.wrapping_add(m.r32(rec.wrapping_add(field)));
        rec = rec.wrapping_add(rec_size(named));
        k += 1;
    }
    (off, m.r32(rec.wrapping_add(field)))
}

/// 131A5: the file offset of record `i`.
pub fn offset(m: &Machine, h: u32, i: u32) -> u32 {
    locate(m, h, i).0
}

/// 13260: read record `i` into `buf` (0: onto the heap); returns the buffer.
pub fn load(m: &mut Machine, h: u32, i: u32, buf: u32) -> u32 {
    let (off, size) = locate(m, h, i);
    let buf = if buf == 0 { heap::alloc(m, size, ARCHIVE_C, 0xCD) } else { buf };
    clib::lseek(m, h, off, 0);
    clib::read(m, h, buf, size);
    buf
}

/// 1335E: write `buf` back over record `i` (its size from the directory).
pub fn store(m: &mut Machine, h: u32, i: u32, buf: u32) {
    let (off, size) = locate(m, h, i);
    clib::lseek(m, h, off, 0);
    clib::write(m, h, buf, size);
}
