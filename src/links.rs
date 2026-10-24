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

/// The turning links (kind 8) of objects whose model (+1Dh word * 100 +
/// the +1Bh word) is one of six (186A34) turn by 186A4C's step.
const TURN_MODELS: u32 = 0x18_6A34;
const TURN_STEPS: u32 = 0x18_6A4C;
/// The ticks (the BIOS count).
const TICKS: u32 = 0x46C;

/// 64228: the links set up for a new area: more than 3FFh is the fatal
/// "Exceeded maximum number of links" (the game ends: None); then per
/// record state 6 made 2, sound 6Ch made 64h, the object found under the
/// world root by its index (8E925 of the world's id + index - 1; 0 when
/// none) and its byte +23h set to FFh; the flags 1A3A80/1A3A81 cleared.
/// `error` shows the fatal box's message.
pub fn set_up(m: &mut Machine, error: impl FnOnce(&mut Machine, u32)) -> Option<()> {
    if count(m, COUNT) >= 0x400 && m.fatal_box(|m| error(m, 0x17_5940)) {
        return None;
    }
    m.guard(|m| {
        let end = LINKS.wrapping_add(m.r32(COUNT).wrapping_mul(SIZE));
        let mut rec = LINKS;
        while rec < end && !m.faulted() {
            if m.r8(rec + 2) == 6 {
                m.w8(rec + 2, 2);
            }
            if m.r8(rec + 3) == 0x6C {
                m.w8(rec + 3, 0x64);
            }
            let world = m.r32(WORLD);
            let id = (m.r16(rec) as u32).wrapping_add(m.r32(world.wrapping_add(0x1F))).wrapping_sub(1);
            let o = find_by_id(m, world, id);
            m.w32(rec + 0x23, o);
            if o != 0 {
                m.w8(o.wrapping_add(0x23), 0xFF);
            }
            rec = rec.wrapping_add(SIZE);
        }
        m.w8(0x1A_3A81, 0);
        m.w8(0x1A_3A80, 0);
    })
}

/// CE44C: the first of `n` dwords at `list` equal to `v` (its address),
/// or 0. The count runs down to zero: a negative one goes on through
/// memory (to a fault: the caller's guard).
fn find_dword(m: &Machine, list: u32, v: u32, n: u32) -> u32 {
    let mut at = list;
    let mut n = n;
    while n != 0 && !m.faulted() {
        if m.r32(at) == v {
            return at;
        }
        at = at.wrapping_add(4);
        n = n.wrapping_sub(1);
    }
    0
}

/// 658CA: the turn of the model `a` * 100 + `b` (186A34's six), or 0.
pub fn turn_step(m: &Machine, a: u32, b: u32) -> u32 {
    let model = a.wrapping_mul(100).wrapping_add(b);
    (0..6).find(|&i| m.r32(TURN_MODELS + 4 * i) == model).map_or(0, |i| m.r32(TURN_STEPS + 4 * i))
}

/// (w7 << 16) / w5 as the original divides (a zero divisor: the shift
/// alone), negated with flag 2.
fn speed(m: &mut Machine, rec: u32) {
    let dist = (m.r16(rec + 7) as i16 as i32).wrapping_shl(16);
    let time = m.r16(rec + 5) as i16 as i32;
    let mut v = if time == 0 { dist } else { crate::random::div0(dist, time) };
    if m.r8(rec + 0xC) & 2 != 0 {
        v = v.wrapping_neg();
    }
    m.w32(rec + 0x11, v as u32);
    m.w32(rec + 0x19, m.r32(TICKS));
}

/// 654EA: a link record readied to move: flags 1 and 4 cleared; a
/// sliding link (kind 1) gets its speed (+11h: the distance +7 over the
/// ticks +5, 16.16, negative going back - flag 2), its start time (+19h)
/// and its start (+0Dh: the object's x, y or z by the axis +4: 1-2, 3-4,
/// 5-6); a turning one (kind 8) the same with the object's angle (its
/// words +1, +3, +5), its axis first taken once (flag 20h) from the
/// object's model's turn (658CA, +1 when the axis is odd); kinds 10h..14h
/// going back (flag 2) are done at once (flag 1).
pub fn ready(m: &mut Machine, rec: u32) {
    m.w8(rec + 0xC, m.r8(rec + 0xC) & 0xFA);
    let kind = m.r8(rec + 9);
    if kind == 1 {
        speed(m, rec);
        let o = m.r32(rec + 0x23);
        let axis = (m.r8(rec + 4) as u32).wrapping_sub(1);
        let off = match axis {
            0..=1 => 7,
            2..=3 => 0xB,
            4..=5 => 0xF,
            _ => return,
        };
        m.w32(rec + 0xD, m.r32(o.wrapping_add(off)));
    } else if kind == 8 {
        speed(m, rec);
        if m.r8(rec + 0xC) & 0x20 == 0 {
            let o = m.r32(rec + 0x23);
            let mut step = turn_step(m, m.r16(o.wrapping_add(0x1D)) as u32, m.r16(o.wrapping_add(0x1B)) as u32);
            if step != 0 {
                m.w8(rec + 0xC, m.r8(rec + 0xC) | 0x20);
                if m.r8(rec + 4) & 1 != 0 {
                    step = step.wrapping_add(1);
                }
                m.w8(rec + 4, step as u8);
            }
        }
        let o = m.r32(rec + 0x23);
        let axis = (m.r8(rec + 4) as u32).wrapping_sub(1);
        let off = match axis {
            0..=1 => 1,
            2..=3 => 3,
            4..=5 => 5,
            _ => return,
        };
        m.w32(rec + 0xD, m.r16(o.wrapping_add(off)) as i16 as i32 as u32);
    } else if (0x10..0x15).contains(&kind) && m.r8(rec + 0xC) & 2 != 0 {
        m.w8(rec + 0xC, m.r8(rec + 0xC) | 1);
    }
}

/// 64589: object `o` used in the way `how` (1 a switch, 2 opened, 3, 4,
/// 5 a click, 6 a hit, 7, 10): its link records (by the object's id's low
/// word, sign-extended against the record's unsigned word: ids from 8000h
/// never match) with a state set: the state must be `how` (kinds 8 and 9:
/// 2, 3 - or 5, 6 for 8), else nothing more is started; a record already
/// moving stops the search; otherwise it joins the moving list (1A3978)
/// and it and the records moving with it (+0Ah) are readied (654EA).
/// None where the original faults. Not modelled: a negative moving count
/// sends CE44C on through memory, where the original meets its own
/// locals on the stack (the port's scan runs to a fault: None).
pub fn start(m: &mut Machine, o: u32, how: u32) -> Option<()> {
    m.guard(|m| start_body(m, o, how))
}

fn start_body(m: &mut Machine, o: u32, how: u32) {
    if m.r32(COUNT) == 0 {
        return;
    }
    let id = m.r16(o.wrapping_add(0x1F)) as i16 as i32;
    let mut i = 0;
    while i < count(m, COUNT) {
        let rec = LINKS.wrapping_add((i as u32).wrapping_mul(SIZE));
        let state = m.r8(rec + 2) as u32;
        if state != 0 && m.r16(rec) as i32 == id {
            let ok = match state {
                8 => matches!(how, 2 | 3 | 5 | 6),
                9 => matches!(how, 2 | 3),
                s => s == how,
            };
            if !ok {
                return;
            }
            if find_dword(m, ACTIVE, rec, m.r32(ACTIVE_COUNT)) != 0 || m.faulted() {
                return;
            }
            let n = m.r32(ACTIVE_COUNT);
            m.w32(ACTIVE_COUNT, n.wrapping_add(1));
            m.w32(ACTIVE.wrapping_add(n.wrapping_shl(2)), rec);
            let mut r = rec;
            for _ in 0..m.r8(rec + 0xA) as u32 + 1 {
                ready(m, r);
                r = r.wrapping_add(SIZE);
            }
        }
        i += 1;
    }
}

/// 65748: the records of object index `index` (sign-extended against
/// the unsigned word) take bit 2 of `flags` as their direction (+0Ch).
/// None where the original faults (a count past the table's memory).
pub fn set_direction(m: &mut Machine, index: u32, flags: u32) -> Option<()> {
    let index = index as u16 as i16 as i32;
    m.guard(|m| {
        let mut i = 0;
        while i < count(m, COUNT) && !m.faulted() {
            let rec = LINKS.wrapping_add((i as u32).wrapping_mul(SIZE));
            if m.r16(rec) as i32 == index {
                m.w8(rec + 0xC, (m.r8(rec + 0xC) & 0xFD) | (flags as u8 & 2));
            }
            i += 1;
        }
    })
}

/// 657B2: the movement (+1Dh, three words) of object `o` in the moving
/// links, if any of its six bytes is nonzero (CE77F) - its address - or 0.
/// None where the original faults.
pub fn movement(m: &mut Machine, o: u32) -> Option<u32> {
    m.guard(|m| {
        let mut i = 0;
        while i < count(m, ACTIVE_COUNT) && !m.faulted() {
            let mut rec = m.r32(ACTIVE.wrapping_add(4 * i as u32));
            for _ in 0..m.r8(rec.wrapping_add(0xA)) as u32 + 1 {
                if m.r32(rec.wrapping_add(0x23)) == o && (0..6).any(|k| m.r8(rec.wrapping_add(0x1D + k)) != 0) {
                    return rec.wrapping_add(0x1D);
                }
                rec = rec.wrapping_add(SIZE);
            }
            i += 1;
        }
        0
    })
}
