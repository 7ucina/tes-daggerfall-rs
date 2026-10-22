//! loadsave.c: saving and loading games (the save format reference).
//!
//! A save lives in a directory whose path (with its trailing backslash)
//! the caller leaves at SAVE_DIR (1903A4), e.g. "save0\". Each file is
//! made by building SAVE_DIR + name with sprintf, removing the old file,
//! opening with O_RDWR|O_CREAT|O_BINARY (222h, mode 180h) and writing;
//! the handle is kept at HANDLE (1A4A0C).
//!
//! - IMAGE.RAW (7A4F9): 4000 bytes, the thumbnail at [147954] + 5DC0h.
//! - SAVENAME.TXT (7A5A0): the 20h-byte save name.
//! - SAVEVARS.DAT (7BEFC, read back by 7B9A1): the globals in `VARS`, in
//!   order and back to back, then the factions (1C960): their count
//!   [196710] and every faction record (5Ch bytes) of the tree at
//!   [19672C], each one's children before it, then its next sibling,
//!   with the three ally and three enemy pointers (+38h, +44h) replaced
//!   by those factions' ids (word +21h, stored zero-extended as dwords).
//!   After writing, the pointers are put back by looking the ids up
//!   (1BAB4) - and an id from 8000h is never found (faction::find_in), so
//!   saving drops alliances with such factions from the running game too
//!   (kept). The reader skips the last three globals for saves made before
//!   version 126h ([1A4FE4]).

use crate::clib::{close, open, remove, write};
use crate::faction::find_in;
use crate::heap::mc_site;
use crate::machine::Machine;
use crate::printf::sprintf_args;

pub const SAVE_DIR: u32 = 0x19_03A4;
/// Where the file paths are built.
pub const PATH: u32 = 0x19_0FE4;
pub const PATH2: u32 = 0x19_13E4;
/// The open save file's handle.
pub const HANDLE: u32 = 0x1A_4A0C;
const SOURCE: u32 = 0x17_6884; // "loadsave.c"
const JOIN: u32 = 0x17_68DF; // "%s%s"
const IMAGE_RAW: u32 = 0x17_68D5;
const SAVENAME_TXT: u32 = 0x17_68FC;
const SAVEVARS_DAT: u32 = 0x17_69EA;
const WRITE_ERROR: u32 = 0x17_68E4;
const THUMBNAIL: u32 = 0x14_7954;
const FACTION_COUNT: u32 = 0x19_6710;
const FACTION_ROOT: u32 = 0x19_672C;

/// The globals SAVEVARS.DAT holds, (address, length) in file order (the
/// writer 7BEFC and the reader 7B9A1 list the same ones). The weather
/// (195E2A) is in twice.
pub const VARS: [(u32, u32); 60] = [
    (0x18DE14, 0x30), (0x18DDD4, 0x40), (0x1959B8, 0xC), (0x196266, 0x1),
    (0x195A14, 0x64), (0x1959C4, 0x14), (0x178A0E, 0x2), (0x18DE44, 0x200),
    (0x196265, 0x1), (0x195FB1, 0x47), (0x1959FC, 0x4), (0x195A08, 0x4),
    (0x195A0C, 0x4), (0x195A78, 0x4), (0x1952EC, 0x40), (0x195F62, 0x2),
    (0x196280, 0x1), (0x1961F5, 0xD), (0x178A10, 0x4), (0x19627E, 0x1),
    (0x19627F, 0x1), (0x19627C, 0x1), (0x19627D, 0x1), (0x178A14, 0x4),
    (0x195CDC, 0x4), (0x195CE0, 0x4), (0x195CE4, 0x4), (0x195E2A, 0x6),
    (0x1940D4, 0x8), (0x1959AC, 0x4), (0x195BF4, 0x4), (0x195C40, 0x4),
    (0x195B10, 0x4), (0x195B18, 0x4), (0x19626A, 0x1), (0x18F044, 0x1360),
    (0x196268, 0x1), (0x195AE8, 0x4), (0x195AB8, 0x4), (0x195AAC, 0x4),
    (0x195A8C, 0x4), (0x178A18, 0x2), (0x1959A4, 0x4), (0x1959A0, 0x4),
    (0x18DD94, 0x20), (0x18DDB4, 0x20), (0x196263, 0x1), (0x19599C, 0x4),
    (0x195998, 0x4), (0x1A94C8, 0x4), (0x195E2A, 0x6), (0x12DE00, 0x4),
    (0x187F28, 0x4), (0x1A9A04, 0x4), (0x1A99F8, 0x4), (0x1A99FC, 0x4),
    (0x1A9A00, 0x4), (0x1AA540, 0x4), (0x1AA544, 0x4), (0x1AA580, 0x4),
];

pub trait SaveHooks {
    /// 50069: the fatal error box (here "Error writing to drive.").
    fn error(&mut self, m: &mut Machine, text: u32);
}

/// SAVE_DIR + `name` into `buf` (the call site noted at `line`), the old
/// file removed, a fresh one opened: its handle, also left at HANDLE (-1
/// on failure).
fn create(m: &mut Machine, line: u32, buf: u32, name: u32) -> Option<u32> {
    mc_site(m, SOURCE, line);
    sprintf_args(m, buf, JOIN, &[SAVE_DIR, name])?;
    remove(m, buf);
    let fd = open(m, buf, 0x222, 0x180);
    m.w32(HANDLE, fd);
    Some(fd)
}

/// 7A4F9: IMAGE.RAW, the save's thumbnail. A failed open shows the error
/// box, then the write goes to the bad handle anyway.
pub fn save_image(m: &mut Machine, h: &mut impl SaveHooks) -> Option<()> {
    let fd = create(m, 0x1EE, PATH2, IMAGE_RAW)?;
    if (fd as i32) < 0 {
        h.error(m, WRITE_ERROR);
    }
    let at = m.r32(THUMBNAIL).wrapping_add(0x5DC0);
    write(m, m.r32(HANDLE), at, 0xFA0);
    close(m, m.r32(HANDLE));
    Some(())
}

/// 7A5A0: SAVENAME.TXT, the 20h bytes at `name`. Returns 0.
pub fn save_name(m: &mut Machine, name: u32) -> Option<u32> {
    create(m, 0x204, PATH2, SAVENAME_TXT)?;
    write(m, m.r32(HANDLE), name, 0x20);
    close(m, m.r32(HANDLE));
    Some(0)
}

/// 7BEFC: SAVEVARS.DAT, the globals then the factions.
pub fn save_vars(m: &mut Machine) -> Option<()> {
    create(m, 0x444, PATH, SAVEVARS_DAT)?;
    for (at, n) in VARS {
        write(m, m.r32(HANDLE), at, n);
    }
    save_factions(m, m.r32(HANDLE));
    close(m, m.r32(HANDLE));
    Some(())
}

/// 1C960: the faction count, every faction record, then the links put
/// back.
pub fn save_factions(m: &mut Machine, fd: u32) {
    write(m, fd, FACTION_COUNT, 4);
    write_factions(m, fd, m.r32(FACTION_ROOT));
    relink(m, m.r32(FACTION_ROOT));
}

/// 1C9A5: the factions from `f` on (each one's children first), links
/// as ids.
fn write_factions(m: &mut Machine, fd: u32, mut f: u32) {
    while f != 0 {
        let child = m.r32(f + 0x54);
        if child != 0 {
            write_factions(m, fd, child);
        }
        for base in [0x38, 0x44] {
            for i in 0..3 {
                let slot = f + base + 4 * i;
                let other = m.r32(slot);
                if other != 0 {
                    let id = m.r16(other + 0x21) as u32;
                    m.w32(slot, id);
                }
            }
        }
        write(m, fd, f, 0x5C);
        f = m.r32(f + 0x50);
    }
}

/// 1BAB4: the links from ids back to factions, from `f` on (each one's
/// children after its own links).
pub fn relink(m: &mut Machine, mut f: u32) {
    while f != 0 {
        for base in [0x38, 0x44] {
            for i in 0..3 {
                let slot = f + base + 4 * i;
                if m.r32(slot) != 0 {
                    let id = m.r16(slot) as i16 as i32 as u32;
                    let to = find_in(m, m.r32(FACTION_ROOT), id);
                    m.w32(slot, to);
                }
            }
        }
        let child = m.r32(f + 0x54);
        if child != 0 {
            relink(m, child);
        }
        f = m.r32(f + 0x50);
    }
}
