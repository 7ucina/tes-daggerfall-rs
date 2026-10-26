//! Markers in an area's objects (objcode.c): the editor flats of archive
//! 199 (C7h) whose record (+1Bh word: archive << 7 | record) names their
//! use - record 2 + `kind` (a tavern room's bed is kind 2). They stand as
//! flat objects (kind 22h) or inside a block's list (kind 2Bh: [+50h], +48h
//! entries of 11h bytes, the word at +0Ch) or a dungeon block's list (38h:
//! from +47h + the +1Bh word * 42h, +17h entries). A find copies the
//! marker into the scratch flat at 195F6Ah (47h bytes, kind 22h: position
//! +7/+0Bh/+0Fh, the record +1Bh, the block's id +1Fh, the index at +17h).

use crate::cstring::{memcpy_at, memset_at};
use crate::machine::Machine;
use crate::object::{pre_order_open, search_open};
use crate::random::rand;

/// The found marker, as a flat object.
pub const FOUND: u32 = 0x19_5F6A;
/// How many still to pass (counting down), or the count (counting up).
const LEFT: u32 = 0x19_5B84;
/// -1: find the marker at `LEFT`; 1: count them.
const STEP: u32 = 0x1A_A644;
const KIND: u32 = 0x1A_A648;
const OBJCODE_C: u32 = 0x17_7358;
const WORLD: u32 = 0x19_5AC4;

fn is_marker(m: &Machine, word: u32) -> bool {
    word >> 7 == 0xC7 && (word & 0x1F).wrapping_sub(2) == m.r32(KIND)
}

/// The marker matched: 1 when it is the one sought (copied into FOUND),
/// else the count moves on by the step.
fn matched(m: &mut Machine) -> bool {
    if m.r32(LEFT) == 0 && (m.r32(STEP) as i32) < 0 {
        return true;
    }
    let n = m.r32(LEFT).wrapping_add(m.r32(STEP));
    m.w32(LEFT, n);
    false
}

/// A list entry (11h bytes: x, y, z, the record word at +0Ch) found: into
/// FOUND as a flat of the block `o`.
fn take(m: &mut Machine, e: u32, o: u32) {
    let x = m.r32(e);
    m.w32(FOUND + 7, x);
    let z = m.r32(e + 8);
    m.w32(FOUND + 0xF, z);
    let y = m.r32(e + 4);
    m.w32(FOUND + 0xB, y);
    let w = m.r16(e + 0xC);
    m.w16(FOUND + 0x1B, w);
    let id = m.r32(o + 0x1F);
    m.w32(FOUND + 0x1F, id);
    m.w8(FOUND, 0x22);
}

fn list(m: &mut Machine, o: u32, mut e: u32, count: u32) -> u32 {
    for _ in 0..count {
        if m.faulted() {
            return 0;
        }
        if is_marker(m, m.r16(e + 0xC) as u32) && matched(m) {
            take(m, e, o);
            return 1;
        }
        e = e.wrapping_add(0x11);
    }
    0
}

/// 99D75: the walk's visit: 1 once the sought marker is found.
pub fn visit(m: &mut Machine, o: u32) -> u32 {
    let kind = m.r8(o);
    if kind < 0x2B {
        if kind == 0x22 && is_marker(m, m.r16(o + 0x1B) as u32) && matched(m) {
            memcpy_at(m, FOUND, o, 0x37, OBJCODE_C, 0xBF, 4);
            return 1;
        }
        0
    } else if kind == 0x2B {
        let b = o + 0x47;
        let e = m.r32(b + 9);
        let n = m.r8(b + 1) as u32;
        list(m, o, e, n)
    } else if kind == 0x38 {
        let e = (o + 0x47).wrapping_add((m.r16(o + 0x1B) as u32).wrapping_mul(0x42));
        let n = m.r16(o + 0x17) as u32;
        list(m, o, e, n)
    } else {
        0
    }
}

fn clear(m: &mut Machine, line: u32) {
    memset_at(m, FOUND, 0, 0x47, OBJCODE_C, line, 4);
}

/// 9A915: the area grid's entry (1940E4h, 32 a row) under world position
/// (x, z): offsets from the world object plus [195CE0]/[195CE4], each
/// divided by 1024 towards zero.
pub fn grid_at(m: &Machine, x: u32, z: u32) -> u32 {
    let world = m.r32(WORLD);
    let dx = x.wrapping_sub(m.r32(world + 7)).wrapping_add(m.r32(0x19_5CE0)) as i32 / 1024;
    let dz = z.wrapping_sub(m.r32(world + 0xF)).wrapping_add(m.r32(0x19_5CE4)) as i32 / 1024;
    let at = (dx as u32).wrapping_add((dz as u32) << 5);
    m.r32(at.wrapping_shl(2).wrapping_add(0x19_40E4))
}

/// 9A022: the first marker of `kind` under `root`, or 0.
pub fn first(m: &mut Machine, root: u32, kind: u32) -> u32 {
    m.w32(LEFT, 0);
    m.w32(STEP, 0xFFFF_FFFF);
    m.w32(KIND, kind);
    clear(m, 0x105);
    search_open(m, root, &mut visit);
    if m.r8(FOUND) == 0 { 0 } else { FOUND }
}

/// 9A663: how many markers of `kind` there are under `root` (the walk
/// counting each in [195B84] instead of stopping).
pub fn count(m: &mut Machine, root: u32, kind: u32) -> u32 {
    m.w32(KIND, kind);
    m.w32(LEFT, 0);
    m.w32(STEP, 1);
    clear(m, 0x1C8);
    search_open(m, root, &mut visit);
    m.r32(LEFT)
}

/// 9A0A0: marker number `n` of `kind` under `root` (its index noted at
/// +17h of the scratch flat), or 0; the grid square under it is read.
pub fn nth(m: &mut Machine, root: u32, kind: u32, n: u32) -> u32 {
    m.w32(KIND, kind);
    m.w32(LEFT, n);
    m.w32(STEP, 0xFFFF_FFFF);
    clear(m, 0x11F);
    search_open(m, root, &mut visit);
    let (x, z) = (m.r32(FOUND + 7), m.r32(FOUND + 0xF));
    grid_at(m, x, z);
    m.w16(FOUND + 0x17, n as u16);
    if m.r8(FOUND) == 0 { 0 } else { FOUND }
}

/// 9A139: a random marker of `kind` under `root` (rand() over their
/// count; its index at +17h), or 0 with none. The second walk (8E4A8)
/// does not stop at the find, and every later marker matches too: the
/// last marker from the pick on is the one kept (kept).
pub fn random(m: &mut Machine, root: u32, kind: u32) -> u32 {
    m.w32(KIND, kind);
    m.w32(LEFT, 0);
    m.w32(STEP, 1);
    clear(m, 0x13D);
    search_open(m, root, &mut visit);
    let count = m.r32(LEFT) as i32;
    if count == 0 {
        return 0;
    }
    let r = rand(m) as i32;
    let k = crate::random::rem0(r, count);
    m.w32(LEFT, k as u32);
    m.w32(STEP, 0xFFFF_FFFF);
    pre_order_open(m, root, &mut visit);
    m.w16(FOUND + 0x17, k as u16);
    FOUND
}

/// The best distance so far ([1AA644], which 9A5EF starts at 500000).
const BEST: u32 = STEP;
/// 9A1F7 notes the nearest flat object itself here.
const NEAREST_FLAT: u32 = 0x19_5AF4;
const CAMERA: u32 = 0x19_5AA4;

/// The distance 9A1F7 measures from the camera: dx² + 2·dy² + dz²
/// (wrapping 32-bit), then 14BC00's integer root unless it is 0.
fn camera_distance(m: &Machine, x: u32, y: u32, z: u32) -> i32 {
    let cam = m.r32(CAMERA);
    let dx = x.wrapping_sub(m.r32(cam + 7));
    let dy = y.wrapping_sub(m.r32(cam + 0xB));
    let dz = z.wrapping_sub(m.r32(cam + 0xF));
    let d = dx
        .wrapping_mul(dx)
        .wrapping_add(dy.wrapping_mul(dy).wrapping_mul(2))
        .wrapping_add(dz.wrapping_mul(dz));
    if d == 0 { 0 } else { crate::text::isqrt(d, 0) as i32 }
}

fn nearer(m: &mut Machine, d: i32) -> bool {
    if d < m.r32(BEST) as i32 {
        m.w32(BEST, d as u32);
        true
    } else {
        false
    }
}

fn nearest_list(m: &mut Machine, o: u32, mut e: u32, count: u32) {
    for _ in 0..count {
        if m.faulted() {
            return;
        }
        if is_marker(m, m.r16(e + 0xC) as u32) {
            let d = camera_distance(m, m.r32(e), m.r32(e + 4), m.r32(e + 8));
            if nearer(m, d) {
                take(m, e, o);
            }
        }
        e = e.wrapping_add(0x11);
    }
}

/// 9A1F7: the nearest-marker walk's visit. A flat (kind 22h) counts when
/// it is a marker of the kind - or no marker at all: the test only skips
/// markers of another kind (kept); the nearest flat is noted in [195AF4]
/// and copied whole (37h bytes). Block (2Bh) and dungeon (38h) list
/// entries count when they are markers of the kind.
pub fn nearest_visit(m: &mut Machine, o: u32) -> u32 {
    match m.r8(o) {
        0x22 => {
            let w = m.r16(o + 0x1B) as u32;
            if w >> 7 == 0xC7 && (w & 0x1F).wrapping_sub(2) != m.r32(KIND) {
                return 0;
            }
            let d = camera_distance(m, m.r32(o + 7), m.r32(o + 0xB), m.r32(o + 0xF));
            if nearer(m, d) {
                m.w32(NEAREST_FLAT, o);
                memcpy_at(m, FOUND, o, 0x37, OBJCODE_C, 0x16B, 4);
            }
        }
        0x2B => {
            let b = o + 0x47;
            let e = m.r32(b + 9);
            let n = m.r8(b + 1) as u32;
            nearest_list(m, o, e, n);
        }
        0x38 => {
            let e = (o + 0x47).wrapping_add((m.r16(o + 0x1B) as u32).wrapping_mul(0x42));
            let n = m.r16(o + 0x17) as u32;
            nearest_list(m, o, e, n);
        }
        _ => {}
    }
    0
}

/// 9A5EF: the marker of `kind` under `root` nearest the camera (nearer
/// than 500000), or 0. The walk (8E4A8) visits every object.
pub fn nearest(m: &mut Machine, root: u32, kind: u32) -> u32 {
    m.w32(KIND, kind);
    m.w32(BEST, 500_000);
    clear(m, 0x1B0);
    pre_order_open(m, root, &mut nearest_visit);
    if m.r8(FOUND) == 0 { 0 } else { FOUND }
}

/// 9A6D0: the player put at the marker of `kind` under `root` nearest the
/// camera (9A5EF): the camera ([195AA4]) takes the found marker's x, y, z
/// and [1940D5] bit 1 is set (the camera moved). 1 when one was found.
pub fn place_player(m: &mut Machine, root: u32, kind: u32) -> u32 {
    if nearest(m, root, kind) == 0 {
        return 0;
    }
    for off in [7, 0xB, 0xF] {
        let c = m.r32(CAMERA);
        let v = m.r32(FOUND + off);
        m.w32(c + off, v);
    }
    m.w8(0x19_40D5, m.r8(0x19_40D5) | 2);
    1
}
