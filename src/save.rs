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
    /// 50069: the fatal error box's message (Machine::fatal_box ends the game).
    fn error(&mut self, m: &mut Machine, text: u32);
    /// 641CD (links.c): does the object take part in a link (then its
    /// whole subtree is saved)?
    fn linked(&mut self, m: &mut Machine, o: u32) -> u32;
    /// 2BC80 / 2BCCF: before and after the trees are written (with
    /// [195A00]).
    fn before_trees(&mut self, m: &mut Machine, x: u32);
    fn after_trees(&mut self, m: &mut Machine, x: u32);
    /// 64337 (links.c): write the links to the open file.
    fn save_links(&mut self, m: &mut Machine, fd: u32);
}

const SAVETREE_DAT: u32 = 0x17_6927;
const QUEST_ROOT: u32 = 0x19_59A8;

/// SAVETREE.DAT, as 7A638 writes it (its lines 22Eh on):
///   dword [187B38]; 0Ch bytes of the object [195AA4] from +7; word +1Bh
///   of the world root [195AC4]; the outdoors byte 1789FA; a dword n
///   = 1Ah x word +29h of [195BDC], then the n bytes at its pointer +2Bh;
///   the world tree (79CB9 from the root's first child), a 0 dword;
///   the quest maps' tree ([1959A8]'s children, every object by 79A6E:
///   size dword then the object), a 0 dword; then the links (64337).
///   Objects saved whole are written each before its children.
pub fn save_trees(m: &mut Machine, h: &mut impl SaveHooks) -> Option<()> {
    create(m, 0x22E, PATH, SAVETREE_DAT)?;
    let w = |m: &mut Machine, at: u32, n: u32| {
        write(m, m.r32(HANDLE), at, n);
    };
    w(m, 0x18_7B38, 4);
    w(m, m.r32(0x19_5AA4).wrapping_add(7), 0xC);
    w(m, m.r32(WORLD_ROOT).wrapping_add(0x1B), 2);
    w(m, 0x17_89FA, 1);
    let rec = m.r32(0x19_5BDC);
    let n = (m.r16(rec + 0x29) as u32).wrapping_mul(0x1A);
    m.w32(SCRATCH, n);
    w(m, SCRATCH, 4);
    let at = m.r32(rec + 0x2B);
    w(m, at, n);
    m.w32(SCRATCH, 0);
    h.before_trees(m, m.r32(0x19_5A00));
    save_tree(m, h, m.r32(m.r32(WORLD_ROOT) + 0x3F))?;
    m.w32(SCRATCH, 0);
    w(m, SCRATCH, 4);
    let mut failed = false;
    crate::object::pre_order(m, m.r32(m.r32(QUEST_ROOT) + 0x3F), &mut |m, x| {
        if save_object(m, h, x).is_none() {
            failed = true;
        }
        0
    });
    if failed {
        return None;
    }
    m.w32(SCRATCH, 0);
    w(m, SCRATCH, 4);
    h.after_trees(m, m.r32(0x19_5A00));
    h.save_links(m, m.r32(HANDLE));
    close(m, m.r32(HANDLE));
    Some(())
}

/// The port's stand-in for the stack locals the writers pass by address.
const SCRATCH: u32 = 0x3E_E000;
/// The buffer an object is copied into before writing.
const COPY: u32 = 0x19_5C44;
const WORLD_ROOT: u32 = 0x19_5AC4;
const EMPTY_OBJECT: u32 = 0x17_688F;

/// 79A6E: one object of SAVETREE.DAT: its storage size (the pool block's,
/// at -6), then a copy of it with pointers made ids: the partner (+33h;
/// 0 unless +26h is set), the parent (+43h becomes the parent's kind,
/// +27h its id), a spell's caster (+2Fh) when the spell is on a kind-3
/// or kind-12h object, and a creature's equipment and target (7A325).
/// Returns 1 when the copy's write fell short.
pub fn save_object(m: &mut Machine, h: &mut impl SaveHooks, o: u32) -> Option<u32> {
    let copy = m.r32(COPY);
    let size = m.r32(o.wrapping_sub(6));
    m.w32(SCRATCH, size);
    if size == 0 {
        mc_site(m, SOURCE, 0x54);
        sprintf_args(m, copy, EMPTY_OBJECT, &[])?;
        if m.fatal_box(|m| h.error(m, copy)) {
            return None;
        }
    }
    write(m, m.r32(HANDLE), SCRATCH, 4);
    crate::cstring::memcpy_at(m, copy, o, size, SOURCE, 0x5A, 4);
    let partner = m.r32(copy + 0x33);
    if partner != 0 {
        let id = if m.r8(copy + 0x26) == 0 { 0 } else { m.r32(partner + 0x1F) };
        m.w32(copy + 0x33, id);
    }
    match m.r8(o) {
        3 | 0x12 | 0x2C => make_ids(m, copy),
        9 => {
            let host = m.r8(m.r32(o + 0x43));
            if host == 3 || host == 0x12 {
                let caster = m.r32(m.r32(copy + 0x2F) + 0x1F);
                m.w32(copy + 0x2F, caster);
            }
        }
        _ => {}
    }
    let parent = m.r32(o + 0x43);
    if parent != 0 {
        m.w32(copy + 0x43, m.r8(parent) as u32);
        m.w32(copy + 0x27, m.r32(parent + 0x1F));
    }
    let wrote = write(m, m.r32(HANDLE), copy, size);
    Some((wrote != size) as u32)
}

/// 7A325: a creature copy's 27 equipment slots (+47h+16Fh) and its target
/// (+B7h, only if it is in the world tree, else 0) as ids.
fn make_ids(m: &mut Machine, c: u32) {
    for i in 0..0x1B {
        let slot = c + 0x47 + 0x16F + 4 * i;
        let item = m.r32(slot);
        if item != 0 {
            m.w32(slot, m.r32(item + 0x1F));
        }
    }
    let target = m.r32(c + 0xB7);
    if target != 0 {
        let id = m.r32(target + 0x1F);
        let found = crate::object::find_by_id(m, m.r32(WORLD_ROOT), id);
        m.w32(c + 0xB7, if found == 0 { 0 } else { m.r32(m.r32(c + 0xB7) + 0x1F) });
    }
}

/// 79E6E: is the object saved whole (with its subtree) rather than looked
/// into? Linked ones, those flagged +26h, and the kinds that carry state.
pub fn saved_whole(m: &mut Machine, h: &mut impl SaveHooks, o: u32) -> u32 {
    if m.r8(o + 0x26) != 0 || h.linked(m, o) != 0 {
        return 1;
    }
    match m.r8(o) {
        2..=4 => 1,
        8 => (m.r16(o + 0x15) & 0x200) as u32,
        9 | 0xE | 0x12..=0x14 | 0x19..=0x1B | 0x20 | 0x24 | 0x2A | 0x2C..=0x2E | 0x33..=0x36 => 1,
        0x21 => (m.r32(o + 0x3F) != 0 || m.r16(o + 0x19) != 0) as u32,
        0x22 => matches!(m.r16(o + 0x1B) & 0x1F, 0xF | 0x10) as u32,
        _ => 0,
    }
}

/// 79CB9: the objects from `p` on: those saved whole with their subtree
/// (79C75), the others looked into.
pub fn save_tree(m: &mut Machine, h: &mut impl SaveHooks, p: u32) -> Option<()> {
    let mut o = p;
    while o != 0 {
        if saved_whole(m, h, o) == 0 {
            save_tree(m, h, m.r32(o + 0x3F))?;
        } else {
            save_subtree(m, h, o)?;
        }
        o = m.r32(o + 0x37);
    }
    Some(())
}

/// 79C75: `o` and everything under it (its next sibling cut off for the
/// walk), each before its children.
pub fn save_subtree(m: &mut Machine, h: &mut impl SaveHooks, o: u32) -> Option<()> {
    let next = m.r32(o + 0x37);
    m.w32(o + 0x37, 0);
    let mut failed = false;
    crate::object::pre_order(m, o, &mut |m, x| {
        if save_object(m, h, x).is_none() {
            failed = true;
        }
        0
    });
    m.w32(o + 0x37, next);
    if failed { None } else { Some(()) }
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
        if m.fatal_box(|m| h.error(m, WRITE_ERROR)) {
            return None;
        }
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

/// The loaders' callees outside loadsave.c: the faction load (1CA8C,
/// factiontxt::load_saved) runs for real and needs only the error box.
pub trait LoadHooks: crate::factiontxt::FactionLoadHooks {}

impl<T: crate::factiontxt::FactionLoadHooks> LoadHooks for T {}

const SAVE_SLOT: u32 = 0x17_6909; // "save%d\"
/// Save format version; before 126h SAVEVARS.DAT lacks the last three
/// globals.
pub const VERSION: u32 = 0x1A_4FE4;

/// 7B9A1: load SAVEVARS.DAT of save slot `slot` (SAVE_DIR is set to
/// "save<slot>\"): the globals in `VARS` (the last three only from
/// version 126h), then the factions (1CA8C: FACTION.TXT afresh, the saved
/// records laid over it). The file is opened read-only without
/// a check: a missing one leaves the globals as they were (each read
/// fails on the bad handle).
pub fn load_vars(m: &mut Machine, h: &mut impl LoadHooks, slot: u32) -> Option<()> {
    mc_site(m, SOURCE, 0x3F0);
    sprintf_args(m, SAVE_DIR, SAVE_SLOT, &[slot])?;
    mc_site(m, SOURCE, 0x3F1);
    sprintf_args(m, PATH, JOIN, &[SAVE_DIR, SAVEVARS_DAT])?;
    let fd = open(m, PATH, 0x200, 0);
    m.w32(HANDLE, fd);
    let n = if (m.r32(VERSION) as i32) < 0x126 { VARS.len() - 3 } else { VARS.len() };
    for &(at, len) in &VARS[..n] {
        crate::clib::read(m, m.r32(HANDLE), at, len);
    }
    crate::factiontxt::load_saved(m, h, m.r32(HANDLE))?;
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

// --- reading SAVETREE.DAT back (7A983's tree section).

/// The tree loader's callees outside loadsave.c.
pub trait TreeLoadHooks: crate::factiontxt::FactionLoadHooks {
    /// 20057: settle the position read from the file (x, z).
    fn place_player(&mut self, m: &mut Machine, x: u32, z: u32);
    /// 876AD: load the area the save was made in (region, outdoors byte,
    /// location word).
    fn load_area(&mut self, m: &mut Machine, region: u32, outdoors: u32, location: u32);
    /// C2FF5 (XnGine): set the camera from C23C4.. (when there is no area).
    fn reset_camera(&mut self, m: &mut Machine);
    /// 64467 (links.c): read the links from the open file.
    fn load_links(&mut self, m: &mut Machine, fd: u32);
}

/// 7A983's frame locals, given addresses in the port's scratch.
const POSITION: u32 = 0x3E_E100; // 0Ch bytes (ebp-40h)
const LOCATION: u32 = 0x3E_E110; // word (ebp-18h)
const AREA_BYTES: u32 = 0x3E_E114; // dword (ebp-30h)
const OBJ_SIZE: u32 = 0x3E_E118; // 79A28's size (its ebp-1Ch)
const NO_PARENT: u32 = 0x17_68A8;
/// The player-area object and the objects 7A02A registers by kind.
const AREA_OBJECT: u32 = 0x19_5AA4;

/// 79A28: one object of the file into `buf`: its size, then that many
/// bytes. Returns the size (0 at a tree's end). None when the size cannot
/// be read (the original then uses its stale stack word).
pub fn read_object(m: &mut Machine, buf: u32) -> Option<u32> {
    if crate::clib::read(m, m.r32(HANDLE), OBJ_SIZE, 4) != 4 {
        return None;
    }
    let size = m.r32(OBJ_SIZE);
    crate::clib::read(m, m.r32(HANDLE), buf, size);
    Some(size)
}

/// 79D0D: put the object read into `buf` (`size` bytes, links cleared)
/// into the tree under `root`: under the object with its saved parent id
/// (+27h; none: the error box, and 0). An object already there with its
/// id, kind and parent takes the read header (to +37h) and block (its own
/// pool size); otherwise - and for a kind-22h object whose +1Bh low bits
/// differ - a new child is made from it. +27h is cleared either way.
pub fn place_object(m: &mut Machine, h: &mut impl TreeLoadHooks, root: u32, buf: u32, size: u32) -> Option<u32> {
    let parent = crate::object::find_by_id(m, root, m.r32(buf + 0x27));
    if parent == 0 {
        if m.fatal_box(|m| h.error(m, NO_PARENT)) {
            return None;
        }
        return Some(0);
    }
    let old = crate::object::find_by_id(m, root, m.r32(buf + 0x1F));
    let same = old != 0
        && m.r8(old) == m.r8(buf)
        && m.r32(m.r32(old + 0x43) + 0x1F) == m.r32(buf + 0x27);
    let o = if same && !(m.r8(old) == 0x22 && m.r16(old + 0x1B) & 0x7F != m.r16(buf + 0x1B) & 0x7F) {
        crate::cstring::memcpy_at(m, old, buf, 0x37, SOURCE, 0xD9, 4);
        let n = crate::object::pool_size(m, old).wrapping_sub(0x47);
        crate::cstring::memcpy_at(m, old + 0x47, buf + 0x47, n, SOURCE, 0xDA, 4);
        old
    } else {
        crate::object::create_child(m, parent, buf, size.wrapping_sub(0x47))?
    };
    m.w32(o + 0x27, 0);
    Some(o)
}

/// 7A02A: note the objects the game keeps globals for, by kind.
pub fn register(m: &mut Machine, o: u32) {
    match m.r8(o) {
        3 => {
            m.w32(0x19_5AA0, o);
            m.w32(0x19_5BE0, o + 0x47);
            m.w32(0x19_5BEC, o + 0x47 + 0x230);
        }
        4 => m.w32(AREA_OBJECT, o),
        5 => m.w32(0x19_5A98, o),
        0x10 => m.w32(0x19_5A00, o),
        0x17 => {
            m.w32(0x19_59B4, o);
            m.w32(0x19_5BF8, o + 0x47);
        }
        0x18 => m.w32(0x19_59B0, o),
        0x19 => m.w32(0x19_5A04, o),
        0x27 => m.w32(QUEST_ROOT, o),
        0x34 => {
            let slot = 0x19_59D8 + 4 * m.r16(o + 0x1B) as u32;
            let cur = m.r32(slot);
            if cur == 0 || m.r32(cur + 0x3F) == 0 {
                m.w32(slot, o);
            }
        }
        _ => {}
    }
}

/// 79BE4: read objects into the copy buffer [195C44] until a size of 0,
/// each placed under `root` and registered.
pub fn read_tree(m: &mut Machine, h: &mut impl TreeLoadHooks, root: u32) -> Option<()> {
    let buf = m.r32(COPY);
    let mut size = read_object(m, buf)?;
    while size != 0 {
        for at in [0x3B, 0x37, 0x43, 0x3F] {
            m.w32(buf + at, 0);
        }
        let o = place_object(m, h, root, buf, size)?;
        register(m, o);
        size = read_object(m, buf)?;
    }
    Some(())
}

/// 7A983's SAVETREE.DAT section (7AB25..7ACC1), for the save directory
/// string at `dir`: the region byte noted and set to FFh; the file's
/// version, position (0Ch), location word and outdoors byte; the area
/// loaded (or, for location FFFFh, the camera set from the position and
/// two 10h-byte tables cleared); the old area object deleted; the area
/// record array read over [195BDC]'s (its length from the file); both
/// trees; the links. None where the original faults.
pub fn load_trees(m: &mut Machine, h: &mut impl TreeLoadHooks, dir: u32) -> Option<()> {
    m.guard(|m| load_trees_inner(m, h, dir))?
}

fn load_trees_inner(m: &mut Machine, h: &mut impl TreeLoadHooks, dir: u32) -> Option<()> {
    let region = m.r8(0x19_6268) as u32;
    m.w8(0x19_6268, 0xFF);
    mc_site(m, SOURCE, 0x2A5);
    sprintf_args(m, PATH, JOIN, &[dir, SAVETREE_DAT])?;
    let fd = open(m, PATH, 0x200, 0);
    m.w32(HANDLE, fd);
    let read = |m: &mut Machine, at: u32, n: u32| crate::clib::read(m, m.r32(HANDLE), at, n);
    read(m, VERSION, 4);
    read(m, POSITION, 0xC);
    read(m, LOCATION, 2);
    read(m, 0x17_89FA, 1);
    h.place_player(m, m.r32(POSITION), m.r32(POSITION + 8));
    let location = m.r16(LOCATION) as u32;
    if location != 0xFFFF {
        h.load_area(m, region, m.r8(0x17_89FA) as u32, location);
    } else {
        for i in 0..3 {
            m.w32(0xC_23C4 + 4 * i, m.r32(POSITION + 4 * i));
        }
        h.reset_camera(m);
        crate::cstring::memset_at(m, 0x1A_94B0, 0, 0x10, SOURCE, 0x2B8, 0x10);
        crate::cstring::memset_at(m, 0x1A_94A0, 0, 0x10, SOURCE, 0x2B9, 0x10);
    }
    crate::object::delete_one(m, m.r32(AREA_OBJECT))?;
    let rec = m.r32(0x19_5BDC);
    m.w32(AREA_BYTES, (m.r16(rec + 0x29) as u32).wrapping_mul(0x1A));
    read(m, AREA_BYTES, 4);
    let at = m.r32(rec + 0x2B);
    read(m, at, m.r32(AREA_BYTES));
    read_tree(m, h, m.r32(WORLD_ROOT))?;
    read_tree(m, h, m.r32(QUEST_ROOT))?;
    h.load_links(m, m.r32(HANDLE));
    close(m, m.r32(HANDLE));
    Some(())
}
