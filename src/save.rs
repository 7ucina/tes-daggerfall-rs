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
//! - SAVETREE.DAT (written by 7A638 from its line 22Eh, read by 7A983's
//!   tree section): see `save_trees`.
//! - Copies of the hard-disk root's RUMOR.DAT, BIO.DAT, the map save
//!   archive [1A5B88] (the regions' discovery bits, the current region's
//!   written back first by 1DC12) and the automaps (*.atf, *.amf).
//!
//! The whole operations: `save_game` (7A638) and `load_game` (7A983),
//! which after reading the files puts the game back together (partners,
//! creatures' equipment, quest items, shop doors...); their callees
//! outside the save code - display, sound, the area loader - are hooks.
//! The quest data swizzle (quest.rs, 2BC80/2BCCF) and the links
//! (links.rs, 641CD/64337/64467) run for real.

use crate::clib::{close, open, remove, write};
use crate::faction::find_in;
use crate::heap::mc_site;
use crate::machine::Machine;
use crate::printf::sprintf_args;
use crate::qcom::QcomHooks;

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
///   Objects saved whole are written each before its children. The
///   running quests are swizzled to ids (2BC80) before the world tree and
///   back (2BCCF) before the links. None where the original faults or the
///   error box ends the game.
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
    crate::quest::swizzle_all(m, &mut |m, msg| h.error(m, msg), m.r32(QUESTS), true)?;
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
    crate::quest::swizzle_all(m, &mut |m, msg| h.error(m, msg), m.r32(QUESTS), false)?;
    crate::links::save(m, m.r32(HANDLE));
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
pub fn saved_whole(m: &mut Machine, o: u32) -> u32 {
    if m.r8(o + 0x26) != 0 || crate::links::linked(m, o) != 0 {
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
        if saved_whole(m, o) == 0 {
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
    if (fd as i32) < 0 && m.fatal_box(|m| h.error(m, WRITE_ERROR)) {
        return None;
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
    /// 20057: settle the position read from the file (x, z) - the terrain
    /// lookup (map.rs 2010F), which notes the climate there; real by
    /// default (it needs the region tables: CLIMATE).
    fn place_player(&mut self, m: &mut Machine, x: u32, z: u32) {
        crate::map::terrain_at(m, x, z);
    }
    /// 876AD(region, outdoors byte, location word, 0): load the area the
    /// save was made in - enter.rs's relocate by default, through
    /// `TreeEnter`. None where it faults or ends the game.
    fn load_area(&mut self, m: &mut Machine, region: u32, outdoors: u32, location: u32) -> Option<()>
    where
        Self: Sized,
    {
        crate::enter::relocate(m, &mut TreeEnter(self), region, outdoors, location, 0)
    }
    /// The area load's (876AD's) unported callees by address, 1DF7F (the
    /// new region's load), C2D81 and the fatal box 50069 among them.
    fn area_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
    /// 1EC32 inside the area load (the port's townblock.rs by default).
    fn area_town_blocks(&mut self, m: &mut Machine) -> Option<()>
    where
        Self: Sized,
    {
        crate::arrive::town_blocks(m, &mut TreeEnter(self))
    }
    /// 35D6D inside the area load (the port's dungeonblock.rs by default).
    fn area_dungeon_block(&mut self, m: &mut Machine, rec: u32) -> Option<()>
    where
        Self: Sized,
    {
        crate::arrive::dungeon_block(m, &mut TreeEnter(self), rec)
    }
    /// C2FF5 (XnGine): set the camera from C23C4.. (when there is no area).
    fn reset_camera(&mut self, m: &mut Machine);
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

/// 7AB25..7AC54, the tree section's header part: the region byte noted
/// and set to FFh; SAVETREE.DAT opened under `dir`, its version, position,
/// location word and outdoors byte read; the position settled (20057);
/// the area loaded in the noted region (876AD) or, for location FFFFh,
/// the camera set from the position and two 10h-byte tables cleared.
pub fn load_header(m: &mut Machine, h: &mut impl TreeLoadHooks, dir: u32) -> Option<()> {
    m.guard(|m| load_header_inner(m, h, dir))?
}

fn load_trees_inner(m: &mut Machine, h: &mut impl TreeLoadHooks, dir: u32) -> Option<()> {
    load_header_inner(m, h, dir)?;
    let read = |m: &mut Machine, at: u32, n: u32| crate::clib::read(m, m.r32(HANDLE), at, n);
    crate::object::delete_one(m, m.r32(AREA_OBJECT))?;
    let rec = m.r32(0x19_5BDC);
    m.w32(AREA_BYTES, (m.r16(rec + 0x29) as u32).wrapping_mul(0x1A));
    read(m, AREA_BYTES, 4);
    let at = m.r32(rec + 0x2B);
    read(m, at, m.r32(AREA_BYTES));
    read_tree(m, h, m.r32(WORLD_ROOT))?;
    read_tree(m, h, m.r32(QUEST_ROOT))?;
    crate::links::load(m, m.r32(HANDLE));
    close(m, m.r32(HANDLE));
    Some(())
}

fn load_header_inner(m: &mut Machine, h: &mut impl TreeLoadHooks, dir: u32) -> Option<()> {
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
        h.load_area(m, region, m.r8(0x17_89FA) as u32, location)?;
    } else {
        for i in 0..3 {
            m.w32(0xC_23C4 + 4 * i, m.r32(POSITION + 4 * i));
        }
        h.reset_camera(m);
        crate::cstring::memset_at(m, 0x1A_94B0, 0, 0x10, SOURCE, 0x2B8, 0x10);
        crate::cstring::memset_at(m, 0x1A_94A0, 0, 0x10, SOURCE, 0x2B9, 0x10);
    }
    Some(())
}

// --- saving and loading as whole operations (7A638, 7A983).

const ALL_FILES: u32 = 0x17_6911; // "*.*"
const RUMOR_DAT: u32 = 0x17_6915;
const BIO_DAT: u32 = 0x17_691F;
/// The region map bits' archive (its name, set at start-up).
const MAPSAVE: u32 = 0x1A_5B88;
const ATF_FILES: u32 = 0x17_696F; // "%s*.atf"
const AMF_FILES: u32 = 0x17_6977; // "%s*.amf"
const HD_PATH: u32 = crate::disk::HD_PATH;
/// The work buffer [147954] (patterns and paths are built in it too).
const WORK: u32 = 0x14_7954;
/// The find_t the copies search with (a stack local in the original).
const FIND: u32 = 0x3E_E200;
const FOUND_NAME: u32 = FIND + 0x1E;
/// 7A983's save directory string (its ebp-440h).
const LOAD_DIR: u32 = 0x3E_E300;
const BAD_FORMAT: u32 = 0x17_694A;
const BAD_QUEST_OBJECT: u32 = 0x17_69F7;
const BAD_CHARACTER: u32 = 0x17_68BD;
const MAIN_QUEST: u32 = 0x17_6934; // "S0000021"
const MAIN_QUEST_FILE: u32 = 0x17_693D; // "S0000021.qbn"
const GRID_FILE: u32 = 0x17_6964; // "dagger.grd"
const AUTOMAP_C: u32 = 0x17_07AE;
const FMT_AUTOMAP: u32 = 0x17_07E4;
const AUTOMAP: u32 = 0x19_6DA0;
const OUTDOORS: u32 = 0x17_89FA;
const REGION: u32 = 0x19_6268;
const CLOCK: u32 = 0x19_5BF4;
const PLAYER_OBJECT: u32 = 0x19_5AA0;
const PLAYER: u32 = 0x19_5BE0;
const QUESTS: u32 = 0x19_5A00;
const SETTINGS: u32 = 0x19_5BF8;
const OTHER_TREE: u32 = 0x1A_4FE0;
const REGISTERED_34: u32 = 0x19_59D8;
const KEYS: u32 = 0x12_AC00;
/// Progress (6A654), the input poll (XnGine 12B136), the viewport
/// (XnGine 12A2D0).
const PROGRESS: u32 = 0x6_A654;
const POLL: u32 = 0x12_B136;
const VIEWPORT: u32 = 0x12_A2D0;

/// Pass the archive's error box to the save's.
struct Boxes<'a, H: SaveHooks>(&'a mut H);

impl<H: SaveHooks> crate::archive::ArchiveHooks for Boxes<'_, H> {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.0.error(m, msg);
    }
}

/// [196279] then [12AC00] cleared, then the input polled until [12AC00]
/// stays clear (the keys let go).
fn drain_keys(m: &mut Machine, h: &mut impl QcomHooks) {
    m.w8(0x19_6279, 0);
    m.w8(KEYS, m.r8(0x19_6279));
    h.call(m, POLL, &[]);
    while m.r8(KEYS) != 0 {
        h.call(m, POLL, &[]);
    }
}

/// The viewport's height: 64h, or 4Dh when the settings word's bit 0 is
/// clear.
fn viewport(m: &mut Machine, h: &mut impl QcomHooks) {
    let rows = if m.r16(m.r32(SETTINGS)) & 1 != 0 { 0x64 } else { 0x4D };
    h.call(m, VIEWPORT, &[0xA0, rows, 0xA0, rows]);
}

/// 28BCD (automap.c): in a dungeon (outdoors byte 3) with an automap
/// loaded, the clock and the map's 2800h bytes as the file named by the
/// format at 1707E4 and the world root's id kind, under the hard-disk
/// root (6CD10) - its name built in SAVE_DIR, which the caller then sets
/// again.
pub fn save_automap(m: &mut Machine) -> Option<()> {
    if m.r8(OUTDOORS) != 3 || m.r32(AUTOMAP) == 0 {
        return Some(());
    }
    let buf = m.r32(COPY);
    m.w32(buf, m.r32(CLOCK));
    crate::cstring::memcpy_at(m, buf.wrapping_add(4), m.r32(AUTOMAP), 0x2800, AUTOMAP_C, 0x41F, 4);
    mc_site(m, AUTOMAP_C, 0x420);
    let kind = m.r32(m.r32(WORLD_ROOT) + 0x1F) >> 16;
    sprintf_args(m, SAVE_DIR, FMT_AUTOMAP, &[kind])?;
    crate::disk::write_hd(m, SAVE_DIR, m.r32(COPY), 0x2804)?;
    Some(())
}

/// The files matching `pattern` ("%s*.atf" or "%s*.amf" of `dir`, built
/// at `buf`; the call site noted is `line`) each copied from `from` to
/// `to`. With `reset` (7AEF5, whose pattern is built in SAVE_DIR), SAVE_DIR
/// is made "save<slot>\" again once the search has started.
#[allow(clippy::too_many_arguments)]
fn copy_matching(
    m: &mut Machine,
    buf: u32,
    pattern: u32,
    dir: u32,
    line: u32,
    from: u32,
    to: u32,
    reset: Option<u32>,
) -> Option<()> {
    mc_site(m, SOURCE, line);
    sprintf_args(m, buf, pattern, &[dir])?;
    let mut r = crate::clib::dos_findfirst(m, buf, 0, FIND);
    if let Some(slot) = reset {
        mc_site(m, SOURCE, line + 2);
        sprintf_args(m, SAVE_DIR, SAVE_SLOT, &[slot])?;
    }
    while r == 0 {
        crate::disk::copy_file(m, FOUND_NAME, from, to)?;
        r = crate::clib::dos_findnext(m, FIND);
    }
    Some(())
}

/// 7AEF5: the automaps (*.atf, *.amf) copied from the hard-disk root into
/// save slot `slot` (SAVE_DIR).
pub fn copy_maps_out(m: &mut Machine, slot: u32) -> Option<()> {
    copy_matching(m, SAVE_DIR, ATF_FILES, HD_PATH, 0x313, HD_PATH, SAVE_DIR, Some(slot))?;
    copy_matching(m, SAVE_DIR, AMF_FILES, HD_PATH, 0x31C, HD_PATH, SAVE_DIR, Some(slot))
}

/// 7B0FC: the automaps under the hard-disk root removed (the pattern and
/// each path built in the work buffer).
pub fn clear_maps(m: &mut Machine) -> Option<()> {
    for (pattern, line) in [(ATF_FILES, 0x343), (AMF_FILES, 0x34C)] {
        mc_site(m, SOURCE, line);
        sprintf_args(m, m.r32(WORK), pattern, &[HD_PATH])?;
        let mut r = crate::clib::dos_findfirst(m, m.r32(WORK), 0, FIND);
        while r == 0 {
            mc_site(m, SOURCE, line + 4);
            sprintf_args(m, m.r32(WORK), JOIN, &[HD_PATH, FOUND_NAME])?;
            remove(m, m.r32(WORK));
            r = crate::clib::dos_findnext(m, FIND);
        }
    }
    Some(())
}

/// 7B022: the hard-disk root's automaps replaced by those of the save
/// directory `dir`.
pub fn copy_maps_in(m: &mut Machine, dir: u32) -> Option<()> {
    clear_maps(m)?;
    copy_matching(m, m.r32(WORK), ATF_FILES, dir, 0x32D, dir, HD_PATH, None)?;
    copy_matching(m, m.r32(WORK), AMF_FILES, dir, 0x335, dir, HD_PATH, None)
}

/// 7A638: save the game into slot `slot` under the name at `name`: the
/// slot's directory emptied (6D873), IMAGE.RAW, SAVENAME.TXT,
/// SAVEVARS.DAT, the region's map bits written back into the map save
/// archive (1DC12), the automap (28BCD); RUMOR.DAT, BIO.DAT, the map save
/// archive and the automaps copied in from the hard-disk root;
/// SAVETREE.DAT; then the keys drained. Returns 0. The callees outside
/// loadsave.c go through `call`: progress 6A654 (3E8h before, 3E9h
/// after) and the input poll 12B136. None where the original faults or
/// the fatal error box ends the game.
pub fn save_game<H: SaveHooks + QcomHooks>(m: &mut Machine, h: &mut H, slot: u32, name: u32) -> Option<u32> {
    h.call(m, PROGRESS, &[0x3E8]);
    mc_site(m, SOURCE, 0x21C);
    sprintf_args(m, SAVE_DIR, SAVE_SLOT, &[slot])?;
    crate::disk::clear_dir(m, SAVE_DIR, ALL_FILES)?;
    save_image(m, h)?;
    save_name(m, name)?;
    save_vars(m)?;
    crate::map::save_bits(m, &mut Boxes(h), m.r8(REGION) as u32)?;
    save_automap(m)?;
    mc_site(m, SOURCE, 0x226);
    sprintf_args(m, SAVE_DIR, SAVE_SLOT, &[slot])?;
    for file in [RUMOR_DAT, BIO_DAT, MAPSAVE] {
        crate::disk::copy_file(m, file, HD_PATH, SAVE_DIR)?;
    }
    copy_maps_out(m, slot)?;
    save_trees(m, h)?;
    drain_keys(m, h);
    h.call(m, PROGRESS, &[0x3E9]);
    Some(0)
}

/// 7C432: the state a loaded game starts from: flags, the viewport
/// (12A2D0) and 12A274, two 44h-byte tables cleared, [195B44] the clock,
/// display bits set, and [199808] whether it is day (minute of the day
/// 361..1079).
pub fn reset_state(m: &mut Machine, h: &mut impl QcomHooks) {
    m.w8(0x19_6289, 1);
    m.w32(0x19_976C, 0);
    m.w32(0x1A_94C4, 0xFFFF_FFFF);
    viewport(m, h);
    h.call(m, 0x12_A274, &[0xC8, 0xB4]);
    m.w32(0x19_5D48, 10000);
    m.w8(0x19_629B, 0);
    crate::cstring::memset_at(m, 0x19_5BFC, 0, 0x44, SOURCE, 0x4A4, 0x44);
    crate::cstring::memset_at(m, 0x19_5B98, 0, 0x44, SOURCE, 0x4A5, 0x44);
    m.w32(0x19_5B44, m.r32(CLOCK));
    m.w8(0x19_40D7, m.r8(0x19_40D7) | 1);
    m.w8(0x19_40D5, m.r8(0x19_40D5) | 2);
    m.w8(0x19_40D8, m.r8(0x19_40D8) | 8);
    m.w32(0x19_5A9C, 0);
    let minute = m.r32(CLOCK) % 0x5A0;
    m.w32(0x19_9808, (minute > 0x168 && minute < 0x438) as u32);
}

/// 7C56F: one loaded object's partner id (+33h; kept only if +26h is set)
/// made the object of that id in the other tree [1A4FE0]; looking from
/// the quest maps into the world, a partner not found is the fatal error
/// box, and a found one without a partner takes this object. Then by
/// kind: 6 and 20h lose +47h; a 21h under a 34h with +1Bh below 5 becomes
/// an item (2); a 2Bh's records (+47h of them at the pointer +4Ch, 42h
/// bytes apart) and a 38h's (+1Bh of them inline from +47h) lose their
/// dword +4; a 34h that is not the one registered for its +1Bh hands its
/// children to that one and becomes kind 0. False when the error box ends
/// the game.
fn relink_object(m: &mut Machine, h: &mut impl TreeLoadHooks, o: u32) -> bool {
    if m.r32(o + 0x33) != 0 {
        if m.r8(o + 0x26) == 0 {
            m.w32(o + 0x33, 0);
        } else {
            let other = m.r32(OTHER_TREE);
            let p = crate::object::find_by_id(m, other, m.r32(o + 0x33));
            m.w32(o + 0x33, p);
            if m.r32(OTHER_TREE) == m.r32(WORLD_ROOT) {
                if m.r32(o + 0x33) == 0
                    && m.fatal_box(|m| crate::factiontxt::FactionLoadHooks::error(h, m, BAD_QUEST_OBJECT))
                {
                    return false;
                }
                let p = m.r32(o + 0x33);
                if m.r32(p + 0x33) == 0 {
                    m.w32(p + 0x33, o);
                }
            }
        }
    }
    match m.r8(o) {
        6 | 0x20 => m.w32(o + 0x47, 0),
        0x21 => {
            let parent = m.r32(o + 0x43);
            if m.r8(parent) == 0x34 && m.r16(parent + 0x1B) < 5 {
                m.w8(o, 2);
            }
        }
        0x2B => {
            let mut rec = m.r32(o + 0x4C);
            for _ in 0..m.r8(o + 0x47) {
                m.w32(rec.wrapping_add(4), 0);
                rec = rec.wrapping_add(0x42);
            }
        }
        0x34 => {
            let slot = REGISTERED_34 + 4 * m.r16(o + 0x1B) as u32;
            if o != m.r32(slot) {
                while m.r32(o + 0x3F) != 0 && !m.faulted() {
                    crate::object::move_to(m, m.r32(slot), m.r32(o + 0x3F));
                }
                m.w8(o, 0);
            }
        }
        0x38 => {
            let mut rec = o + 0x47;
            for _ in 0..m.r16(o + 0x1B) {
                m.w32(rec.wrapping_add(4), 0);
                rec = rec.wrapping_add(0x42);
            }
        }
        _ => {}
    }
    true
}

/// 7C78B: after the relinking, the loose ends dropped (8DA91, the object
/// and all below it): objects of kind 0 and 2Ah, and spells (9) on a
/// holder of kind 1, 26h or 2Fh that are not flagged +15h bit 13 or were
/// cast by the player; a spell elsewhere gets a fresh id of kind 321h,
/// one on such a holder the world's id kind, when its own differs.
fn tidy_object(m: &mut Machine, o: u32) -> Option<()> {
    match m.r8(o) {
        0 | 0x2A => {
            crate::object::delete_tree(m, o)?;
        }
        9 => {
            let holder = m.r8(m.r32(o + 0x43));
            if !matches!(holder, 0x2F | 0x26 | 1) {
                if m.r32(o + 0x1F) >> 16 != 0x321 {
                    let id = crate::object::new_id(m, 0x321);
                    m.w32(o + 0x1F, id);
                }
            } else if m.r16(o + 0x15) & 0x2000 == 0 || m.r32(o + 0x2F) == m.r32(PLAYER_OBJECT) {
                crate::object::delete_tree(m, o)?;
            } else {
                let kind = m.r32(m.r32(WORLD_ROOT) + 0x1F) >> 16;
                if m.r32(o + 0x1F) >> 16 != kind {
                    let id = crate::object::new_id(m, kind);
                    m.w32(o + 0x1F, id);
                }
            }
        }
        _ => {}
    }
    Some(())
}

/// 7C8AF: the partners relinked both ways (7C56F over the world from its
/// root, the quest maps the other tree; then over the quest maps, the
/// world the other tree), then the world tidied (7C78B, post-order from
/// the root itself).
pub fn relink_trees(m: &mut Machine, h: &mut impl TreeLoadHooks) -> Option<()> {
    for (other, tree) in [(QUEST_ROOT, WORLD_ROOT), (WORLD_ROOT, QUEST_ROOT)] {
        m.w32(OTHER_TREE, m.r32(other));
        let mut ok = true;
        crate::object::post_order(m, m.r32(tree), &mut |m, o| {
            if ok && !m.faulted() {
                ok = relink_object(m, h, o);
            }
            0
        });
        if !ok {
            return None;
        }
    }
    let mut failed = false;
    crate::object::post_order(m, m.r32(WORLD_ROOT), &mut |m, o| {
        if !failed && !m.faulted() && tidy_object(m, o).is_none() {
            failed = true;
        }
        0
    });
    if failed { None } else { Some(()) }
}

/// 7A4B3: kind-22h objects (in the world below its root) sharing an id
/// with an object of kind 12h, 21h or 2Ch are dropped, one for each such
/// object: their ids are listed at [195C44] ([195B84] of them, post-
/// order), and a match zeroes its entry.
pub fn drop_doubles(m: &mut Machine) -> Option<()> {
    m.w32(0x19_5B84, 0);
    let first = m.r32(m.r32(WORLD_ROOT) + 0x3F);
    crate::object::post_order(m, first, &mut |m, o| {
        if matches!(m.r8(o), 0x12 | 0x21 | 0x2C) {
            let n = m.r32(0x19_5B84);
            m.w32(0x19_5B84, n.wrapping_add(1));
            m.w32(n.wrapping_mul(4).wrapping_add(m.r32(COPY)), m.r32(o + 0x1F));
        }
        0
    });
    let mut failed = false;
    let first = m.r32(m.r32(WORLD_ROOT) + 0x3F);
    crate::object::post_order(m, first, &mut |m, o| {
        if m.r8(o) == 0x22 && !failed {
            let mut at = m.r32(COPY);
            for _ in 0..m.r32(0x19_5B84) as i32 {
                if m.r32(o + 0x1F) == m.r32(at) {
                    failed = crate::object::delete_tree(m, o).is_none();
                    m.w32(at, 0);
                    break;
                }
                at = at.wrapping_add(4);
            }
        }
        0
    });
    if failed { None } else { Some(()) }
}

/// 7A23E: a creature's 27 equipment ids (+1B6h) and its target's (+B7h)
/// made objects of the world again; a target not found is the fatal error
/// box. Kinds 12h and 2Ch then have their picture set up (XnGine C010F,
/// with +2C1h). False when the error box ends the game.
fn relink_creature<H: TreeLoadHooks + QcomHooks>(m: &mut Machine, h: &mut H, c: u32) -> bool {
    for i in 0..0x1B {
        let slot = c + 0x1B6 + 4 * i;
        if m.r32(slot) != 0 {
            let o = crate::object::find_by_id(m, m.r32(WORLD_ROOT), m.r32(slot));
            m.w32(slot, o);
        }
    }
    if m.r32(c + 0xB7) != 0 {
        let o = crate::object::find_by_id(m, m.r32(WORLD_ROOT), m.r32(c + 0xB7));
        m.w32(c + 0xB7, o);
        if o == 0 && m.fatal_box(|m| crate::factiontxt::FactionLoadHooks::error(h, m, BAD_CHARACTER)) {
            return false;
        }
    }
    if matches!(m.r8(c), 0x12 | 0x2C) {
        h.call(m, 0xC_010F, &[c + 0x2C1]);
    }
    true
}

/// 7A1FE: over both trees (each from its root; 7A191), creatures (3,
/// 12h, 2Ch) relinked (7A23E) and spells' casters (+2Fh) made world
/// objects again; then [1AA57C] = [1959D8].
pub fn relink_creatures<H: TreeLoadHooks + QcomHooks>(m: &mut Machine, h: &mut H) -> Option<()> {
    for root in [WORLD_ROOT, QUEST_ROOT] {
        let mut ok = true;
        crate::object::post_order(m, m.r32(root), &mut |m, o| {
            if ok {
                match m.r8(o) {
                    3 | 0x12 | 0x2C => ok = relink_creature(m, h, o),
                    9 => {
                        let caster = crate::object::find_by_id(m, m.r32(WORLD_ROOT), m.r32(o + 0x2F));
                        m.w32(o + 0x2F, caster);
                    }
                    _ => {}
                }
            }
            0
        });
        if !ok {
            return None;
        }
    }
    m.w32(0x1A_A57C, m.r32(REGISTERED_34));
    Some(())
}

/// 7A8BE: outside region 1Fh, with no S0000021 quest running (a kind-0Eh
/// child of [195A00] whose name at +4Dh is "S0000021", any case), the
/// tasks flag [195303] set and [19530D] clear: the quest to start is
/// S0000021.qbn (into 1961F5) and [1952EE] cleared.
pub fn check_main_quest(m: &mut Machine) {
    if m.r8(REGION) == 0x1F {
        return;
    }
    let mut n = 0;
    let mut o = m.r32(m.r32(QUESTS) + 0x3F);
    while o != 0 {
        if m.r8(o) == 0xE && crate::cstring::stricmp(m, o + 0x4D, MAIN_QUEST) == 0 {
            n += 1;
        }
        o = m.r32(o + 0x37);
    }
    if n == 0 && m.r8(0x19_5303) != 0 && m.r8(0x19_530D) == 0 {
        crate::cstring::strcpy_at(m, 0x19_61F5, MAIN_QUEST_FILE, 0xD, SOURCE, 0x268);
        m.w8(0x19_52EE, 0);
    }
}

/// 28F8B: an object's +15h bit 7 cleared (visited over the whole world).
fn unmark(m: &mut Machine, o: u32) -> u32 {
    m.w8(o + 0x15, m.r8(o + 0x15) & 0x7F);
    0
}

/// 7A983: load the game in slot `slot`. 0 when its SAVETREE.DAT won't
/// open; else (1): the version read from it (outside 125h..126h: the
/// fatal error box), the area left (86D37), the world and quest maps
/// emptied (the area object kept, under the world root), RUMOR.DAT,
/// BIO.DAT, the map save archive and the automaps copied to the hard-disk
/// root, SAVEVARS.DAT (7B9A1), the fresh state (7C432), SAVETREE.DAT (its
/// tree section), and the fix-ups: partners (7C8AF), doubles (7A4B3),
/// quest items (30C10), monster pictures (78C79), creatures (7A1FE),
/// 922CA, 72AA0, 4F3F6, the main quest (7A8BE), quest data (2BCCF),
/// quest-map twins (4C759), the automap (28F56, in a dungeon), the
/// building and its kind's value (in one), the viewport, sound 698AF, the
/// keys drained, the BIOS tick count, shop doors (4B5CF), dagger.grd's
/// flag, 69D36, the world's +15h bit 7 cleared, the tree sizes (8ED15,
/// unused), and the player's +8Fh from the armour table. Callees outside
/// loadsave.c go through `call` (those named by address above, progress
/// 6A654, the poll 12B136, the viewport 12A2D0/12A274, 310E1 and C010F).
/// None where the original faults or the error box ends the game.
pub fn load_game<H: TreeLoadHooks + QcomHooks>(m: &mut Machine, h: &mut H, slot: u32) -> Option<u32> {
    mc_site(m, SOURCE, 0x27D);
    sprintf_args(m, LOAD_DIR, SAVE_SLOT, &[slot])?;
    mc_site(m, SOURCE, 0x27E);
    sprintf_args(m, PATH, JOIN, &[LOAD_DIR, SAVETREE_DAT])?;
    let fd = open(m, PATH, 0x200, 0);
    if (fd as i32) < 0 {
        return Some(0);
    }
    crate::clib::read(m, fd, VERSION, 4);
    close(m, fd);
    h.call(m, PROGRESS, &[0x3EA]);
    let location = m.r16(m.r32(WORLD_ROOT) + 0x1B) as u32;
    h.call(m, 0x8_6D37, &[location]);
    let version = m.r32(VERSION) as i32;
    if !(0x125..=0x126).contains(&version)
        && m.fatal_box(|m| crate::factiontxt::FactionLoadHooks::error(h, m, BAD_FORMAT))
    {
        return None;
    }
    crate::cstring::memset_at(m, REGISTERED_34, 0, 0x24, SOURCE, 0x28F, 0x24);
    crate::object::unlink(m, m.r32(AREA_OBJECT));
    crate::object::delete_children(m, m.r32(AREA_OBJECT))?;
    crate::object::delete_children(m, m.r32(WORLD_ROOT))?;
    crate::object::delete_children(m, m.r32(QUEST_ROOT))?;
    crate::object::move_to(m, m.r32(WORLD_ROOT), m.r32(AREA_OBJECT));
    m.w32(PLAYER_OBJECT, 0);
    for file in [RUMOR_DAT, BIO_DAT, MAPSAVE] {
        crate::disk::copy_file(m, file, LOAD_DIR, HD_PATH)?;
    }
    copy_maps_in(m, LOAD_DIR)?;
    load_vars(m, h, slot)?;
    reset_state(m, h);
    load_trees(m, h, LOAD_DIR)?;
    m.guard(|m| relink_trees(m, h))??;
    drop_doubles(m)?;
    crate::quest::item_slots_reload(m)?;
    h.call(m, 0x7_8C79, &[]);
    relink_creatures(m, h)?;
    crate::invwin::first_tab(m);
    h.call(m, 0x7_2AA0, &[]);
    h.call(m, 0x4_F3F6, &[]);
    check_main_quest(m);
    let mut boxed = |m: &mut Machine, msg| crate::factiontxt::FactionLoadHooks::error(h, m, msg);
    crate::quest::swizzle_all(m, &mut boxed, m.r32(QUESTS), false)?;
    crate::quests::relink(m, h)?;
    if m.r8(OUTDOORS) == 3 {
        crate::keep::mark_seen(m)?;
    }
    if m.r8(OUTDOORS) == 2 {
        let rec = crate::qinit::building_record(m, m.r32(AREA_OBJECT));
        m.w32(0x19_5A9C, rec);
        let kind = m.r8(rec.wrapping_add(0x18)) as u32;
        m.w32(0x19_5D84, m.r32(0x18_6503 + 4 * kind));
    }
    viewport(m, h);
    let sound = m.r16(m.r32(SETTINGS) + 4) as i16 as i32 as u32;
    h.call(m, 0x6_98AF, &[sound]);
    drain_keys(m, h);
    m.w32(0x19_5C40, m.r32(0x46C));
    m.w8(0x19_6289, 0);
    crate::calendar::lock_shop(m)?;
    m.w32(0x19_5D48, 10000);
    m.w8(0x19_629B, 0);
    m.w16(0x18_5C14, 0xFFFF);
    m.w32(0x18_DC00, 0);
    m.w8(0x19_5E7F, 0);
    let grid = crate::disk::exists_hd(m, GRID_FILE)?;
    let settings = m.r32(SETTINGS);
    if grid != 0 {
        m.w8(settings, m.r8(settings) | 4);
        m.w32(0x19_5DA0, 0x1B2);
    } else {
        m.w8(settings, m.r8(settings) & 0xFB);
        m.w32(0x19_5DA0, 0x17C);
    }
    h.call(m, 0x6_9D36, &[]);
    crate::object::post_order(m, m.r32(WORLD_ROOT), &mut unmark);
    m.w32(0x19_5B44, m.r32(CLOCK));
    h.call(m, PROGRESS, &[0x3EB]);
    crate::object::total_size(m, m.r32(WORLD_ROOT));
    crate::object::total_size(m, m.r32(QUEST_ROOT));
    let armour = (m.r16(m.r32(0x19_5BEC) + 4) as u32 >> 10) & 7;
    let factor = m.r16(0x17_88D3 + 2 * armour) as i16 as i32;
    let player = m.r32(PLAYER);
    let v = (m.r16(player + 0x22) as i16 as i32).wrapping_mul(factor) / 256;
    m.w16(player + 0x8F, v as u16);
    if (m.r16(player + 0x8D) as i16) < 0 {
        m.w16(player + 0x8D, 0);
    }
    Some(1)
}

/// The area load's hooks for a `TreeLoadHooks` (the save loader's 876AD):
/// its unported callees by address (`area_call`), the fatal box as
/// 50069, the discovery bits 1DC12 (ported, map.rs) and the new region's
/// load 1DF7F by address; leaving the region (86314) runs ported; the
/// block builders through `area_town_blocks` / `area_dungeon_block`.
pub struct TreeEnter<'a, H: TreeLoadHooks>(pub &'a mut H);

impl<H: TreeLoadHooks> crate::archive::ArchiveHooks for TreeEnter<'_, H> {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.0.area_call(m, 0x5_0069, &[msg]);
    }
}

impl<H: TreeLoadHooks> crate::map::RegionHooks for TreeEnter<'_, H> {
    fn leave_area(&mut self, m: &mut Machine) {
        crate::enter::leave_region(m, self);
    }
    fn load_region(&mut self, m: &mut Machine, region: u32) {
        self.0.area_call(m, 0x1_DF7F, &[region]);
    }
}

impl<H: TreeLoadHooks> crate::map::MapHooks for TreeEnter<'_, H> {
    fn save_bits(&mut self, m: &mut Machine, region: u32) {
        crate::map::save_bits(m, self, region);
    }
    fn location_id(&mut self, m: &mut Machine, x: u32, z: u32) -> u32 {
        self.0.area_call(m, 0xC_2D81, &[x, z])
    }
}

impl<H: TreeLoadHooks> crate::enter::EnterHooks for TreeEnter<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.area_call(m, addr, args)
    }
    fn town_blocks(&mut self, m: &mut Machine) -> Option<()> {
        self.0.area_town_blocks(m)
    }
    fn dungeon_block(&mut self, m: &mut Machine, rec: u32) -> Option<()> {
        self.0.area_dungeon_block(m, rec)
    }
}
