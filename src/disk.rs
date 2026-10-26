//! disk.c: where a data file is opened from. The game keeps two roots from
//! Z.CFG (args.c, not ported: callers set them) - the hard-disk path at
//! 1917E4 and the CD path at 191834 - and tables of what the install put on
//! the hard disk, built at start-up by walking the hard-disk tree:
//!
//!   [1A4A00] file names, NUL-terminated one after another ([1A4A08] of
//!            them; [1A49F4] is the end while building)
//!   [1A49F8] directories: name, NUL, then a dword - the byte offset in the
//!            file names where that directory's files begin ([1A49FC] is the
//!            end while building); a last entry "dummy" closes the list
//!
//! A file in the tables opens from the hard disk (in its directory), any
//! other from the CD.
//!
//! The routines' stack locals the original hands to sprintf live in a
//! scratch area of the port's own (SCRATCH), as do the va_lists.

use crate::clib;
use crate::cstring;
use crate::heap::mc_site;
use crate::machine::{MEM_TOP, Machine};
use crate::printf::sprintf;

pub const HD_PATH: u32 = 0x19_17E4;
pub const CD_PATH: u32 = 0x19_1834;
/// Where 6D13E builds the path it returns.
pub const PATH: u32 = 0x1A_41F4;
pub const FILES: u32 = 0x1A_4A00;
pub const FILE_COUNT: u32 = 0x1A_4A08;
pub const FILES_END: u32 = 0x1A_49F4;
pub const DIRS: u32 = 0x1A_49F8;
pub const DIRS_END: u32 = 0x1A_49FC;
/// "disk.c", the checker's file tag.
pub const DISK_C: u32 = 0x17_5D00;
pub(crate) const FMT_2S: u32 = 0x17_5D60; // "%s%s"
const ATF: u32 = 0x17_5D6B;
const AMF: u32 = 0x17_5D6F;
const FMT_3S: u32 = 0x17_5D73; // "%s%s%s"
const FMT_DIR: u32 = 0x17_5D7A; // "%s%s\%s"

/// The port's stand-in for the original's stack frames: locals passed by
/// address and va_lists.
pub const SCRATCH: u32 = 0x3E_0000;
const DIR_PREFIX: u32 = SCRATCH; // 6D13E's 16-byte local at ebp-3Ch
const DIR_NAME: u32 = SCRATCH + 0x20; // its 80-byte local at ebp-8Ch
const VA: u32 = SCRATCH + 0x100;

fn strlen(m: &Machine, a: u32) -> u32 {
    cstring::strlen(m, a)
}

pub(crate) fn stricmp(m: &Machine, a: u32, b: u32) -> i32 {
    cstring::stricmp(m, a, b) as i32
}

pub(crate) fn strnicmp(m: &Machine, a: u32, b: u32, n: u32) -> i32 {
    cstring::strnicmp(m, a, b, n) as i32
}

pub(crate) fn strcpy_checked(m: &mut Machine, dst: u32, src: u32, n: u32, line: u32, file: u32) -> u32 {
    cstring::strcpy_at(m, dst, src, n, file, line)
}

/// The site note and sprintf the original makes in one go: args go
/// through a va_list in SCRATCH.
pub(crate) fn sprintf_at(m: &mut Machine, file: u32, line: u32, buf: u32, fmt: u32, args: &[u32]) -> Option<u32> {
    mc_site(m, file, line);
    for (i, &a) in args.iter().enumerate() {
        m.w32(VA + 4 * i as u32, a);
    }
    sprintf(m, buf, fmt, VA)
}

/// 6D13E: the full path to open `name` by. None where the original runs
/// off a stack local (a directory part of 15 characters or more, a hard-disk
/// directory name of 80 or more) or off the tables.
pub fn path(m: &mut Machine, name: u32) -> Option<u32> {
    // the first directory part, with its backslash, unless none or a drive
    let has_dir = (0..).map(|i| m.r8(name + i)).take_while(|&c| c != 0).any(|c| c == b'\\');
    if !has_dir || m.r8(name + 1) == b':' {
        m.w8(DIR_PREFIX, 0);
    } else {
        let mut i = 0;
        while m.r8(name + i) != b'\\' {
            i += 1;
        }
        if i >= 15 {
            return None;
        }
        for k in 0..i {
            let c = m.r8(name + k);
            m.w8(DIR_PREFIX + k, c);
        }
        m.w8(DIR_PREFIX + i, b'\\');
        m.w8(DIR_PREFIX + i + 1, 0);
    }
    // the last component
    let mut tail = name.wrapping_add(strlen(m, name)).wrapping_sub(1);
    while m.r8(tail) != b'\\' && tail != name {
        tail = tail.wrapping_sub(1);
    }
    if m.r8(tail) == b'\\' {
        tail += 1;
    }
    let ext = tail.wrapping_add(strlen(m, tail)).wrapping_sub(3);
    if strnicmp(m, ext, ATF, 3) == 0 {
        sprintf_at(m, DISK_C, 0xF6, PATH, FMT_2S, &[HD_PATH, tail])?;
        return Some(PATH);
    }
    if strnicmp(m, ext, AMF, 3) == 0 {
        sprintf_at(m, DISK_C, 0xFC, PATH, FMT_2S, &[HD_PATH, tail])?;
        return Some(PATH);
    }
    let files = m.r32(FILES);
    let mut entry = files;
    let mut i = 0i32;
    while i < m.r32(FILE_COUNT) as i32 {
        if stricmp(m, tail, entry) == 0 {
            let offset = entry.wrapping_sub(m.r32(FILES)) as i32;
            m.w8(DIR_NAME, 0);
            let mut dir = m.r32(DIRS);
            loop {
                let len = strlen(m, dir);
                if dir as u64 + len as u64 + 5 > MEM_TOP as u64 {
                    return None;
                }
                let limit = m.r32(dir + len + 1) as i32;
                if offset < limit {
                    break;
                }
                if len >= 80 {
                    return None;
                }
                strcpy_checked(m, DIR_NAME, dir, 0x50, 0x112, DISK_C);
                dir += strlen(m, dir) + 5;
            }
            if m.r8(DIR_NAME) == 0 {
                sprintf_at(m, DISK_C, 0x10D, PATH, FMT_3S, &[HD_PATH, DIR_NAME, tail])?;
            } else {
                sprintf_at(m, DISK_C, 0x10F, PATH, FMT_DIR, &[HD_PATH, DIR_NAME, tail])?;
            }
            return Some(PATH);
        }
        entry += strlen(m, entry) + 1;
        i += 1;
    }
    sprintf_at(m, DISK_C, 0x119, PATH, FMT_3S, &[CD_PATH, DIR_PREFIX, tail])?;
    Some(PATH)
}

/// 6CD6E: open a data file read-only, binary, where 6D13E says.
pub fn open(m: &mut Machine, name: u32) -> Option<u32> {
    let p = path(m, name)?;
    Some(clib::open(m, p, clib::O_BINARY, 0))
}

/// 6CDAB: open a file under the hard-disk root for reading and writing.
pub fn open_hd(m: &mut Machine, name: u32) -> Option<u32> {
    sprintf_at(m, DISK_C, 0x87, PATH, FMT_2S, &[HD_PATH, name])?;
    Some(clib::open(m, PATH, clib::O_BINARY | clib::O_RDWR, 0))
}

/// 6D430: add a directory to the tables; its files are the ones added
/// after it.
pub fn add_dir(m: &mut Machine, name: u32) {
    let end = m.r32(DIRS_END);
    strcpy_checked(m, end, name, 4, 0x11F, DISK_C);
    let end = end.wrapping_add(strlen(m, name) + 1);
    m.w32(DIRS_END, end);
    let start = m.r32(FILES_END).wrapping_sub(m.r32(FILES));
    m.w32(end, start);
    m.w32(DIRS_END, end.wrapping_add(4));
}

/// 6D491: add a file name to the tables.
pub fn add_file(m: &mut Machine, name: u32) {
    let end = m.r32(FILES_END);
    strcpy_checked(m, end, name, 4, 0x127, DISK_C);
    m.w32(FILES_END, end.wrapping_add(strlen(m, name) + 1));
    m.w32(FILE_COUNT, m.r32(FILE_COUNT).wrapping_add(1));
}

/// 6D622: free the tables.
pub fn free_tables(m: &mut Machine) {
    for (at, line) in [(DIRS, 0x145), (FILES, 0x146)] {
        let p = m.r32(at);
        if p != 0 && p != 0x9797_9797 {
            crate::heap::release(m, p, DISK_C, line);
            m.w32(at, 0x9797_9797);
        }
    }
}

const FMT_ALL: u32 = 0x17_5D88; // "%s\*.*"
const FMT_ALL_SEP: u32 = 0x17_5D8F; // "%s*.*"
const DOT: u32 = 0x17_5D95;
const DOTDOT: u32 = 0x17_5D97;
const SEP_ALL: u32 = 0x17_5D9A; // "\*.*"
const DUMMY: u32 = 0x17_5D82;
/// The walker's frames: an 80-byte path and a find_t per level.
const FRAMES: u32 = SCRATCH + 0x1000;
const FRAME: u32 = 0x100;
const MAX_DEPTH: u32 = 64;

fn memcpy_checked(m: &mut Machine, dst: u32, src: u32, n: u32, value: u32, line: u32, file: u32) {
    cstring::memcpy_at(m, dst, src, n, file, line, value);
}

/// 6D6A4: add a directory's files to the tables, then each subdirectory
/// (recursively, in the order DOS lists them). None where a path outgrows
/// the 80-byte buffer.
fn walk(m: &mut Machine, dir: u32, depth: u32) -> Option<()> {
    if depth >= MAX_DEPTH {
        return None;
    }
    let buf = FRAMES + depth * FRAME;
    let find = buf + 0x60;
    let len = strlen(m, dir);
    if m.r8(dir.wrapping_add(len).wrapping_sub(1)) != b'\\' {
        if len + 5 > 80 {
            return None;
        }
        sprintf_at(m, DISK_C, 0x151, buf, FMT_ALL, &[dir])?;
    } else {
        if len + 4 > 80 {
            return None;
        }
        sprintf_at(m, DISK_C, 0x153, buf, FMT_ALL_SEP, &[dir])?;
    }
    let mut r = clib::dos_findfirst(m, buf, 0x10, find);
    while r == 0 {
        if m.r8(find + 0x15) & 0x10 == 0 {
            add_file(m, find + 0x1E);
        }
        r = clib::dos_findnext(m, find);
    }
    let mut r = clib::dos_findfirst(m, buf, 0x10, find);
    while r == 0 {
        if m.r8(find + 0x15) & 0x10 != 0 {
            let name = find + 0x1E;
            if stricmp(m, name, DOT) == 0 || stricmp(m, name, DOTDOT) == 0 {
                r = clib::dos_findnext(m, find);
                continue;
            }
            add_dir(m, name);
            let at = buf + strlen(m, buf) - 3;
            if at - buf + strlen(m, name) + 1 > 80 {
                return None;
            }
            strcpy_checked(m, at, name, 4, 0x167, DISK_C);
            walk(m, buf, depth + 1)?;
            let mut i = strlen(m, buf).wrapping_sub(1);
            while i != 0 && m.r8(buf.wrapping_add(i)) != b'\\' {
                i -= 1;
            }
            strcpy_checked(m, buf.wrapping_add(i), SEP_ALL, 4, 0x16B, DISK_C);
        }
        r = clib::dos_findnext(m, find);
    }
    Some(())
}

/// 6D4DD: build the hard-disk tables by walking the hard-disk root, then
/// move them into blocks of their own size; 1A4A04 gets 6D13E.
pub fn build_tables(m: &mut Machine) -> Option<()> {
    let block = crate::heap::alloc(m, 0x1_9000, DISK_C, 0x12F);
    m.w32(FILE_COUNT, 0);
    m.w32(DIRS_END, block);
    m.w32(DIRS, block);
    m.w32(FILES_END, block.wrapping_add(0x400));
    m.w32(FILES, block.wrapping_add(0x400));
    walk(m, HD_PATH, 0)?;
    add_dir(m, DUMMY);
    for (start, end, lines) in [(DIRS, DIRS_END, (0x137, 0x138)), (FILES, FILES_END, (0x13B, 0x13C))] {
        let n = m.r32(end).wrapping_sub(m.r32(start)).wrapping_add(1);
        let to = crate::heap::alloc(m, n, DISK_C, lines.0);
        let from = m.r32(start);
        memcpy_checked(m, to, from, n, 4, lines.1, DISK_C);
        m.w32(start, to);
    }
    m.w32(0x1A_4A04, 0x6_D13E);
    if block != 0 && block != 0x9797_9797 {
        crate::heap::release(m, block, DISK_C, 0x140);
    }
    Some(())
}

/// XnGine's copy of the last loaded file's length.
pub const LOADED_LENGTH: u32 = 0x0C_0BA8;
const FMT_NO_OPEN: u32 = 0x17_5D07;
const FMT_NO_MEMORY: u32 = 0x17_5D22;
const FMT_NO_READ: u32 = 0x17_5D44;

/// 6CB53: load the whole data file named at `name` into `dest` (0: onto
/// the heap); returns the buffer. Each failure (no file, no memory, short
/// read) goes to the fatal error box 50069, which ends the game (None, with
/// Machine::exit_code set); only with an error already being reported
/// ([1962AA]) does it return and the load carry on. None also where the
/// original then faults (the zeroing of a file length of -1 or past the
/// address space).
pub fn load_file(
    m: &mut Machine,
    hooks: &mut impl crate::archive::ArchiveHooks,
    name: u32,
    dest: u32,
) -> Option<u32> {
    let h = open(m, name)?;
    if (h as i32) < 0 {
        sprintf_at(m, DISK_C, 0x2D, PATH, FMT_NO_OPEN, &[name])?;
        if m.fatal_box(|m| hooks.error(m, PATH)) {
            return None;
        }
    }
    let len = clib::filelength(m, h);
    m.w32(LOADED_LENGTH, len);
    let mut dest = dest;
    if dest == 0 {
        dest = crate::heap::alloc(m, len, DISK_C, 0x34);
    }
    if dest == 0 {
        sprintf_at(m, DISK_C, 0x38, PATH, FMT_NO_MEMORY, &[name])?;
        if m.fatal_box(|m| hooks.error(m, PATH)) {
            return None;
        }
    }
    // a length running past the top of memory: the memset fills up to the
    // top and faults there, as the original's does (its writes kept)
    cstring::memset_at(m, dest, 0, len, DISK_C, 0x3C, 4);
    if m.faulted() {
        return None;
    }
    if clib::read(m, h, dest, len) != len {
        sprintf_at(m, DISK_C, 0x41, PATH, FMT_NO_READ, &[name])?;
        if m.fatal_box(|m| hooks.error(m, PATH)) {
            return None;
        }
    }
    clib::close(m, h);
    Some(dest)
}

// --- whole files: saving and copying (the save/load orchestrators' disk.c
// helpers).

/// The 80-byte path local and the find_t of 6D873/6CE7E.
const LOCAL_PATH: u32 = SCRATCH + 0x6000;
const LOCAL_FIND: u32 = SCRATCH + 0x6080;
/// find_t: the file name.
const FOUND_NAME: u32 = 0x1E;
const FMT_SEP: u32 = 0x17_5D65; // "%s\%s"
/// The work buffer copies go through, 19000h bytes at a time.
const WORK: u32 = 0x14_7954;
const CHUNK: u32 = 0x1_9000;

/// 6D873: remove the files matching `pattern` in the directory `dir`
/// (which ends in a backslash).
pub fn clear_dir(m: &mut Machine, dir: u32, pattern: u32) -> Option<()> {
    sprintf_at(m, DISK_C, 0x178, LOCAL_PATH, FMT_2S, &[dir, pattern])?;
    let mut r = clib::dos_findfirst(m, LOCAL_PATH, 0, LOCAL_FIND);
    while r == 0 {
        sprintf_at(m, DISK_C, 0x17C, LOCAL_PATH, FMT_2S, &[dir, LOCAL_FIND + FOUND_NAME])?;
        clib::remove(m, LOCAL_PATH);
        r = clib::dos_findnext(m, LOCAL_FIND);
    }
    Some(())
}

/// The format joining `dir` and a name: "%s%s" after a backslash, else
/// "%s\%s".
fn join_fmt(m: &Machine, dir: u32) -> (u32, u32) {
    let last = dir.wrapping_add(strlen(m, dir)).wrapping_sub(1);
    if m.r8(last) == b'\\' { (FMT_2S, 0) } else { (FMT_SEP, 2) }
}

fn free_path(m: &mut Machine, p: u32, line: u32) {
    if p != 0 && p != 0x9797_9797 {
        crate::heap::release(m, p, DISK_C, line);
    }
}

/// 6CEFC: copy the file `name` from the directory `from` to `to` through
/// the work buffer [147954], 19000h bytes at a time (the path is built in
/// a heap block). Nothing is copied when either file won't open; the
/// destination is made afresh (O_CREAT|O_TRUNC).
pub fn copy_file(m: &mut Machine, name: u32, from: u32, to: u32) -> Option<()> {
    let buf = crate::heap::alloc(m, 0x1000, DISK_C, 0xAC);
    let (fmt, line) = join_fmt(m, from);
    sprintf_at(m, DISK_C, 0xB0 + line, buf, fmt, &[from, name])?;
    let src = clib::open(m, buf, clib::O_BINARY, 0);
    if src == u32::MAX {
        free_path(m, buf, 0xB8);
        return Some(());
    }
    let (fmt, line) = join_fmt(m, to);
    sprintf_at(m, DISK_C, 0xBD + line, buf, fmt, &[to, name])?;
    let dst = clib::open(m, buf, 0x262, 0x180);
    if dst == u32::MAX {
        free_path(m, buf, 0xC5);
        clib::close(m, src);
        return Some(());
    }
    let mut n = clib::read(m, src, m.r32(WORK), CHUNK);
    while n == CHUNK {
        clib::write(m, dst, m.r32(WORK), n);
        n = clib::read(m, src, m.r32(WORK), CHUNK);
    }
    clib::write(m, dst, m.r32(WORK), n);
    clib::close(m, dst);
    clib::close(m, src);
    free_path(m, buf, 0xD5);
    Some(())
}

/// 6CC89: write `n` bytes at `buf` as the whole file `path` (the old one
/// removed first). 1 when all of it got out, 0 also when the file won't
/// open - or opens as handle 0.
pub fn write_file(m: &mut Machine, path: u32, buf: u32, n: u32) -> u32 {
    clib::remove(m, path);
    let fd = clib::open(m, path, 0x222, 0x180);
    if (fd as i32) < 1 {
        return 0;
    }
    let ok = (clib::write(m, fd, buf, n) == n) as u32;
    clib::close(m, fd);
    ok
}

/// 6CD10: write_file of `name` under the hard-disk root (built at PATH).
pub fn write_hd(m: &mut Machine, name: u32, buf: u32, n: u32) -> Option<u32> {
    sprintf_at(m, DISK_C, 0x6B, PATH, FMT_2S, &[HD_PATH, name])?;
    Some(write_file(m, PATH, buf, n))
}

/// 6CE7E: is there a file `name` under the hard-disk root (does it open)?
/// The handle is taken as a signed word.
pub fn exists_hd(m: &mut Machine, name: u32) -> Option<u32> {
    sprintf_at(m, DISK_C, 0x9F, LOCAL_PATH, FMT_2S, &[HD_PATH, name])?;
    let fd = clib::open(m, LOCAL_PATH, clib::O_BINARY, 0) as u16 as i16;
    if fd < 0 {
        return Some(0);
    }
    clib::close(m, fd as i32 as u32);
    Some(1)
}
