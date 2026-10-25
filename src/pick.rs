//! What is under a point on the screen (engsupp.c 13F4B..14438).
//!
//! XnGine's own pick (12A608) finds the record drawn at the point: a
//! pointer to two dwords, (face, model) - model 0 for a flat (the dword
//! pair is then the flat's picture record itself), 1 for nothing. That
//! is the 3D side and a hook. The rest is game state: the objects about
//! the camera are walked (1497D: the cells about it or its parent's
//! children, then the world's top-level objects) to find the one the
//! record belongs to - a flat by its picture record and the frame
//! [1959AC] (14334), a model by its model data, a 2Bh object's list
//! entries or a 38h object's inline entries by theirs (1410F), with the
//! face's index in the model (14438/14096) - and the caller's 12h-byte
//! buffer filled: +0 flags (bit 0 found, 1 a flat, 2 a model, 3 a list
//! entry), +4 the object, +8 the face index (a list entry's index * 100h
//! added), +0Ch the entry's index, +0Eh/+10h a 38h entry's word and byte.

use crate::cstring::memset_at;
use crate::machine::Machine;
use crate::object::search;
use crate::sweep::{dungeon_cells_by, town_cells_by};

const CAMERA: u32 = 0x19_5AA4;
const WORLD: u32 = 0x19_5AC4;
const AREA: u32 = 0x17_89FA;
/// A dungeon's objects are walked from the world when set, else by cells.
const WHOLE_DUNGEON: u32 = 0x19_629F;
/// The walker the cell walks use: 8E55F while picking, 8E4A8 after.
const WALKER: u32 = 0x19_5CD0;
const SEARCH: u32 = 0x8_E55F;
const PRE_ORDER_OPEN: u32 = 0x8_E4A8;
/// The caller's buffer, XnGine's answer, and what is matched against it.
const OUT: u32 = 0x19_6484;
const PICKED: u32 = 0x19_5C88;
const FLAT_RECORD: u32 = 0x19_6478;
const MODEL: u32 = 0x19_647C;
const FACE: u32 = 0x19_5DC0;
/// The list entry a 2Bh object's match was (index, entry).
const ENTRY_INDEX: u32 = 0x19_5D54;
const ENTRY: u32 = 0x19_5D3C;
/// The flat's frame the record must be drawn at.
const FRAME: u32 = 0x19_59AC;
/// Set: only a 22h flat can be picked.
const ONLY_22: u32 = 0x14_2340;
/// The screen's flags (bit 0: the full screen) and the view's record
/// (+2: its height).
const SCREEN_FLAGS: u32 = 0x19_5BF8;
const VIEW: u32 = 0x19_5B68;
const ENGSUPP_C: u32 = 0x17_02D4;

/// What picking reaches outside its rules: XnGine.
pub trait PickHooks {
    /// 12A608(x, y): the record drawn at the point (a pointer to its two
    /// dwords).
    fn screen_pick(&mut self, m: &mut Machine, x: u32, y: u32) -> u32;
}

/// 14096(p, i): the `i`th face record of the model at [p] (records from
/// +3Ch on, each [0] * 8 + 8 bytes), or 0 past its count (+8).
pub fn face_record(m: &Machine, p: u32, i: i16) -> u32 {
    let model = m.r32(p);
    if (i as i32) < m.r32(model + 8) as i32 {
        let mut r = model.wrapping_add(m.r32(model + 0x3C));
        let mut k = 0i16;
        while k < i {
            r = r.wrapping_add((m.r8(r) as u32).wrapping_mul(8)).wrapping_add(8);
            k = k.wrapping_add(1);
        }
        r
    } else {
        0
    }
}

/// 14438(p, face): the index of the face record `face` in the model at
/// [p], or -1.
pub fn face_index(m: &mut Machine, p: u32, face: u32) -> u32 {
    let mut i = 0i32;
    while i < m.r32(m.r32(p) + 8) as i32 && !m.faulted() {
        if face_record(m, p, i as i16) == face {
            return i as u32;
        }
        i = i.wrapping_add(1);
    }
    0xFFFF_FFFF
}

/// 14334: `o` is the flat picked - kinds 2, 8, 12h, 21h, 22h, 2Ch and
/// 35h whose picture record (+2Fh) is the one XnGine drew and whose word
/// +1 is the frame [1959AC]; with [142340] set only a 22h.
fn match_flat(m: &mut Machine, o: u32) -> u32 {
    let out = m.r32(OUT);
    if m.r8(out) & 1 != 0 {
        return 0;
    }
    let k = m.r8(o);
    if !matches!(k, 2 | 8 | 0x12 | 0x21 | 0x22 | 0x2C | 0x35) {
        return 0;
    }
    if m.r32(o + 0x2F) != m.r32(FLAT_RECORD) || m.r32(FRAME) & 0xFFFF != m.r16(o + 1) as u32 {
        return 0;
    }
    if m.r8(ONLY_22) != 0 && k != 0x22 {
        return 0;
    }
    m.w8(out, m.r8(out) | 3);
    m.w32(out + 4, o);
    1
}

/// 1410F: `o` holds the model picked: a 6 or 20h object its own (+47h),
/// a 2Bh object one of its [+47h] entries (42h bytes each from [+4Ch];
/// the entry's model at +4), a 38h object one of its [+1Bh] inline
/// entries (from +47h).
fn match_model(m: &mut Machine, o: u32) -> u32 {
    let out = m.r32(OUT);
    if m.r8(out) & 1 != 0 {
        return 0;
    }
    let model = m.r32(MODEL);
    match m.r8(o) {
        6 | 0x20 => {
            let p = o.wrapping_add(0x47);
            if model == p {
                m.w8(out, m.r8(out) | 5);
                m.w32(out + 4, o);
                let face = m.r32(FACE);
                let i = face_index(m, p, face);
                m.w32(out + 8, i);
                return 1;
            }
            0
        }
        0x2B => {
            let b = o.wrapping_add(0x47);
            let mut e = m.r32(b + 5);
            let mut i = 0i32;
            while i < m.r8(b) as i32 {
                if e.wrapping_add(4) == m.r32(MODEL) {
                    m.w32(ENTRY_INDEX, i as u32);
                    m.w32(ENTRY, e);
                    m.w8(out, m.r8(out) | 0xD);
                    m.w32(out + 4, o);
                    let (p, face) = (m.r32(MODEL), m.r32(FACE));
                    let f = face_index(m, p, face);
                    m.w32(out + 8, (i as u32).wrapping_shl(8).wrapping_add(f));
                    m.w16(out + 0xC, i as u16);
                    return 1;
                }
                if m.faulted() {
                    return 0;
                }
                i = i.wrapping_add(1);
                e = e.wrapping_add(0x42);
            }
            0
        }
        0x38 => {
            let mut e = o.wrapping_add(0x47);
            let mut i = 0i32;
            while i < m.r16(o + 0x1B) as i32 {
                if e.wrapping_add(4) == m.r32(MODEL) {
                    m.w8(out, m.r8(out) | 5);
                    m.w32(out + 4, o);
                    let (p, face) = (m.r32(MODEL), m.r32(FACE));
                    let f = face_index(m, p, face);
                    m.w32(out + 8, f);
                    m.w16(out + 0xE, m.r16(e));
                    m.w16(out + 0x10, m.r8(e + 2) as u16);
                    return 1;
                }
                if m.faulted() {
                    return 0;
                }
                i = i.wrapping_add(1);
                e = e.wrapping_add(0x42);
            }
            0
        }
        _ => 0,
    }
}

/// 1497D: `f` on the objects about the camera, each subtree by the
/// search 8E55F (which stops at a nonzero answer): in the open (area
/// below 3) the 3 x 3 town cells when the camera's parent is a kind-1
/// object, else its parent's children; in a dungeon the world's tree
/// when [19629F] is set, else the dungeon cells. Then each of the world's
/// top-level objects but blocks (26h; 2Fh in a dungeon): `f` on it, and
/// the search on its children unless flag +15h bit 0. [195CD0] is the
/// search meanwhile, 8E4A8 after.
fn walk(m: &mut Machine, f: &mut dyn FnMut(&mut Machine, u32) -> u32) {
    m.w32(WALKER, SEARCH);
    let cam = m.r32(CAMERA);
    let skip = if m.r8(AREA) < 3 {
        if m.r8(m.r32(cam + 0x43)) == 1 {
            town_cells_by(m, cam, &mut |m, at| {
                let first = m.r32(m.r32(at) + 0x3F);
                search(m, first, f);
            });
        } else {
            let first = m.r32(m.r32(cam + 0x43) + 0x3F);
            search(m, first, f);
        }
        0x26
    } else {
        if m.r8(WHOLE_DUNGEON) != 0 {
            let w = m.r32(WORLD);
            search(m, w, f);
        } else {
            dungeon_cells_by(m, cam, &mut |m, at| {
                let first = m.r32(m.r32(at) + 0x3F);
                search(m, first, f);
            });
        }
        0x2F
    };
    let mut o = m.r32(m.r32(WORLD) + 0x3F);
    while o != 0 && !m.faulted() {
        let next = m.r32(o + 0x37);
        let child = m.r32(o + 0x3F);
        let flags = m.r16(o + 0x15);
        if m.r8(o) != skip {
            f(m, o);
            if flags & 1 == 0 {
                search(m, child, f);
            }
        }
        o = next;
    }
    m.w32(WALKER, PRE_ORDER_OPEN);
}

/// 13F4B(x, y, out): what is under the screen point (see the module doc):
/// the found flag (bit 0 of the buffer). 0 and the buffer untouched below
/// the view (y past 199 on the full screen, else the view's height); the
/// buffer is cleared (checked memset, engsupp.c line 26h) before XnGine is
/// asked. None where the original faults.
pub fn pick(m: &mut Machine, h: &mut impl PickHooks, x: u32, y: u32, out: u32) -> Option<u32> {
    m.guard(|m| {
        let limit = if m.r16(m.r32(SCREEN_FLAGS)) & 1 != 0 { 199 } else { m.r16(m.r32(VIEW) + 2) as i32 };
        if (y as i32) > limit {
            return Some(0);
        }
        memset_at(m, out, 0, 0x12, ENGSUPP_C, 0x26, 4);
        m.w32(OUT, out);
        if m.faulted() {
            return None;
        }
        let rec = h.screen_pick(m, x, y);
        m.w32(PICKED, rec);
        let model = m.r32(rec + 4);
        if model == 1 {
            return Some(0);
        }
        if model == 0 {
            m.w32(FLAT_RECORD, rec);
            walk(m, &mut |m, o| match_flat(m, o));
        } else {
            m.w32(MODEL, model);
            let face = m.r32(rec);
            m.w32(FACE, face);
            walk(m, &mut |m, o| match_model(m, o));
        }
        let out = m.r32(OUT);
        Some(m.r32(out) & 1)
    })?
}
