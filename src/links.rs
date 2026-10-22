//! links.c: the world's mechanical links (doors, lifts, platforms: what
//! moves when a switch is used) and how they are saved.
//!
//! The links are a table of 27h-byte records at LINKS (199D78), [COUNT]
//! of them (1A3A78; at most 400h, 64228's limit). Of a record:
//!   +00 word  the linked object's index (64228 makes it an id under the
//!             world root: + its id, less 1)
//!   +02 byte  state (6 is made 2 by 64228)
//!   +03 byte  sound (6Ch 'l' is made 64h 'd' whenever the table is set
//!             up or loaded)
//!   +0A byte  how many following records move with this one
//!   +0C byte  flags
//!   +23 dword the object (a pointer; an id in the saved file)
//! The links in motion are a list of record pointers at ACTIVE (1A3978),
//! [ACTIVE_COUNT] of them (1A3A7C; 40h slots).

use crate::clib::{read, write};
use crate::cstring::memcpy_at;
use crate::machine::Machine;
use crate::object::{WORLD, find_by_id};

pub const LINKS: u32 = 0x19_9D78;
pub const COUNT: u32 = 0x1A_3A78;
pub const ACTIVE: u32 = 0x1A_3978;
pub const ACTIVE_COUNT: u32 = 0x1A_3A7C;
pub const SIZE: u32 = 0x27;
/// The save code's work buffer (pointer).
const WORK: u32 = 0x14_7954;
const LINKS_C: u32 = 0x17_5962;

fn count(m: &Machine, at: u32) -> i32 {
    m.r32(at) as i32
}

/// 641CD: does a link move object `o`? (1 / 0)
pub fn linked(m: &Machine, o: u32) -> u32 {
    (0..count(m, COUNT)).any(|i| m.r32(LINKS + (i as u32).wrapping_mul(SIZE) + 0x23) == o) as u32
}

/// 64337: the links written to the open file `fd`: a negative active
/// count made 0 first; the count, the table (copied to the work buffer
/// [147954] with each record's object made its id, +1Fh), the active
/// count, and the active list as record numbers ((pointer - LINKS) /
/// 27h, unsigned) - also built in the work buffer, over the table's copy.
pub fn save(m: &mut Machine, fd: u32) {
    if count(m, ACTIVE_COUNT) < 0 {
        m.w32(ACTIVE_COUNT, 0);
    }
    let n = m.r32(COUNT).wrapping_mul(SIZE);
    memcpy_at(m, m.r32(WORK), LINKS, n, LINKS_C, 0x4E, 4);
    let buf = m.r32(WORK);
    let mut i = 0;
    while i < count(m, COUNT) {
        let at = buf.wrapping_add((i as u32).wrapping_mul(SIZE)).wrapping_add(0x23);
        if m.r32(at) != 0 {
            m.w32(at, m.r32(m.r32(at).wrapping_add(0x1F)));
        }
        i += 1;
    }
    write(m, fd, COUNT, 4);
    write(m, fd, buf, m.r32(COUNT).wrapping_mul(SIZE));
    write(m, fd, ACTIVE_COUNT, 4);
    let buf = m.r32(WORK);
    let mut i = 0;
    while i < count(m, ACTIVE_COUNT) {
        let p = m.r32(ACTIVE + 4 * i as u32);
        m.w32(buf.wrapping_add(4 * i as u32), p.wrapping_sub(LINKS) / SIZE);
        i += 1;
    }
    write(m, fd, buf, m.r32(ACTIVE_COUNT) << 2);
}

/// 64467: the links read back from the open file `fd` (as `save` wrote
/// them): each record's sound 6Ch made 64h and its object id looked up
/// under the world root (8E925; 0 when gone), a negative active count
/// made 0, the active list's record numbers made pointers again.
pub fn load(m: &mut Machine, fd: u32) {
    read(m, fd, COUNT, 4);
    read(m, fd, LINKS, m.r32(COUNT).wrapping_mul(SIZE));
    let mut i = 0;
    while i < count(m, COUNT) {
        let rec = LINKS.wrapping_add((i as u32).wrapping_mul(SIZE));
        if m.r8(rec.wrapping_add(3)) == 0x6C {
            m.w8(rec.wrapping_add(3), 0x64);
        }
        let at = rec.wrapping_add(0x23);
        if m.r32(at) != 0 {
            let o = find_by_id(m, m.r32(WORLD), m.r32(at));
            m.w32(at, o);
        }
        i += 1;
    }
    read(m, fd, ACTIVE_COUNT, 4);
    if count(m, ACTIVE_COUNT) < 0 {
        m.w32(ACTIVE_COUNT, 0);
    }
    read(m, fd, ACTIVE, m.r32(ACTIVE_COUNT) << 2);
    let mut i = 0;
    while i < count(m, ACTIVE_COUNT) {
        let at = ACTIVE.wrapping_add(4 * i as u32);
        m.w32(at, LINKS.wrapping_add(m.r32(at).wrapping_mul(SIZE)));
        i += 1;
    }
}
