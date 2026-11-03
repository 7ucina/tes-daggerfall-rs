//! Collisions (colstuff.c, 219B8..245EF), the terrain's height under a
//! point (XnGine 14B45B with 14C021), XnGine's vector normaliser (14BDDD,
//! 14BDF7 with the integer square root 14BC34) and moving an object with
//! its children (objlib's 8DEB4, 8DD7E, 8DFA1).
//!
//! The line to the 3D world: XnGine's tests of a segment (14A300), a
//! sphere (14AA92) and a creature's box (14B1C7) against a model are
//! hooks (`CollideHooks`), as are the door 99922, the fatal box's
//! presentation and walkers other than 8E4A8/8E5C4/8E357 in [195CD0].
//! Everything else here is game state: who is in the way, the floor
//! under a mover, the slide along a wall, the fall.
//!
//! A test answers 0 (nothing), FFFFFFFFh (outside the model's bounds)
//! or a hit record: +0 its count of faces, then 1Eh bytes a face from +4
//! (+4 the face, +8 its height, +10h its offset in the model, +14h/+18h/
//! +1Ch its normal, 16.16). A model is met through a reference whose
//! first dword is the model (an object's +47h for kinds 6 and 20h; the
//! entries of a 2Bh list at [+4Ch] (count byte +47h) and of a 38h object
//! from +47h (count word +1Bh), 42h bytes each, the reference at +4).
//!
//! Collision state (colstuff.c's globals):
//!   [196D64] word flags: 1 a floor met, 2 a wall met, 4 the move asked
//!            changes the position, 8 a creature/box in the way, 10h fell
//!   [196D60] the floor's height under the mover (y grows downward)
//!   [196D48] the last test's answer, [196D4C] the point the sphere
//!            tests use, [196D50] the wall's hit record
//!   [196B0C]/[196B40] the movers' broad list (up to 80h objects)
//!   [196B10] and [196B1C] the segment tested, [196B28] the move's point,
//!            [196B34] its headings
//!   [195C48] what is in the way, [195CB8] what the mover stands on,
//!   [195C70] the wall's object, [195CD4]/[195CD8] the wall's and the
//!   floor's face, [195DC0]/[195AB4] their offsets in the model
//!   [196D54..5C] the camera's last position, [195C74] the ceiling-ish
//!            height the fall is judged against
use crate::cstring::memcpy_at;
use crate::machine::Machine;
use crate::object::{post_order, pre_order, pre_order_open, search_open};
use crate::sweep::{dungeon_cells_by, town_cells_by};

/// "colstuff.c", the checked copies' file.
const FILE: u32 = 0x17_0710;
const NO_ROOM: u32 = 0x17_071B;

const AREA: u32 = 0x17_89FA;
const CAMERA: u32 = 0x19_5AA4;
const WORLD: u32 = 0x19_5AC4;
const WALKER: u32 = 0x19_5CD0;
const PRE_ORDER: u32 = 0x8_E357;
const PRE_ORDER_OPEN: u32 = 0x8_E4A8;
const SEARCH_OPEN: u32 = 0x8_E5C4;

pub const FLAGS: u32 = 0x19_6D64;
pub const FLOOR: u32 = 0x19_6D60;
const HIT: u32 = 0x19_6D48;
const DEST: u32 = 0x19_6D4C;
const WALL_HIT: u32 = 0x19_6D50;
const LIST_N: u32 = 0x19_6B0C;
const LIST: u32 = 0x19_6B40;
const SEG_A: u32 = 0x19_6B10;
const SEG_B: u32 = 0x19_6B1C;
const MOVE: u32 = 0x19_6B28;
const MOVE_ANG: u32 = 0x19_6B34;
const LAST: u32 = 0x19_6D54;
const DEST_STORE: u32 = 0x17_9F48;
pub const IN_THE_WAY: u32 = 0x19_5C48;
pub const STOOD_ON: u32 = 0x19_5CB8;
const WALL_OBJ: u32 = 0x19_5C70;
const WALL_FACE: u32 = 0x19_5CD4;
const FLOOR_FACE: u32 = 0x19_5CD8;
const WALL_AT: u32 = 0x19_5DC0;
const FLOOR_AT: u32 = 0x19_5AB4;
const MOVER: u32 = 0x19_5AF4;
const TOP: u32 = 0x19_5C74;
const FALL_SPEED: u32 = 0x19_5AB8;
const ABOVE: u32 = 0x19_0BE4;
const SEEN: u32 = 0x19_0CE4;
const ON_GROUND: u32 = 0x19_6277;
const SLIDE: u32 = 0x19_5F5A;
const CREATURES: u32 = 0x19_0504;
const CREATURE_COUNT: u32 = 0x19_5B14;
const NEAREST: u32 = 0x19_5DB4;
const NEAREST_AT: u32 = 0x19_5D90;
const PLAYER: u32 = 0x19_5BE0;
const STATE_D7: u32 = 0x19_40D7;
const STATE_DB: u32 = 0x19_40DB;
const STATE_E8: u32 = 0x19_5AE8;
const STATE_AC: u32 = 0x19_5DAC;
const LEVITATE: u32 = 0x19_627D;
const SWIM: u32 = 0x19_6296;
const WATER: u32 = 0x12_DE00;
const DOOR_KEY: u32 = 0x19_59AC;

/// Moving an object (8DEB4): the old position and headings, the new.
const OLD_POS: u32 = 0x1A_9B2C;
/// (the old z sits before the old x)
const OLD_Z: u32 = 0x1A_9B28;
const OLD_ANG: u32 = 0x1A_9B1C;
const NEW_POS: u32 = 0x1A_9AF4;
const NEW_ANG: u32 = 0x1A_9B00;
/// The children's turned offsets live in 8DD7E's locals; the port's are
/// here (the stack, never compared).
const LOCALS: u32 = crate::disk::SCRATCH + 0x7000;

/// XnGine's terrain: the height map (256 x 256 bytes) at [C28BC], the
/// heights of its 128 levels at C29B8, the map's z origin [C23D4]; the
/// point (C28DC) and the flipped z (C28E4); the triangle 14C021 is handed
/// at 14A100, its working rows at 14BB00.
const TRI: u32 = 0x14_A100;
const ROWS: u32 = 0x14_BB00;

pub trait CollideHooks {
    /// 14A300(model, a, b, mode): XnGine's test of the segment a..b
    /// against the model at reference `model` (see the module doc); by
    /// default modeltest.rs's port (0 past a fault: the guard has stopped).
    fn segment(&mut self, m: &mut Machine, model: u32, a: u32, b: u32, mode: u32) -> u32 {
        crate::modeltest::segment(m, model, a, b, mode).unwrap_or(0)
    }
    /// 14AA92(model, p, mode): the sphere about the point `p`.
    fn sphere(&mut self, m: &mut Machine, model: u32, p: u32, mode: u32) -> u32 {
        crate::modeltest::sphere(m, model, p, mode).unwrap_or(0)
    }
    /// 14B1C7(at, a, b, size, 4, 0, 0): a creature's box at `at` (its
    /// position) of `size` against the segment a..b; its picture record
    /// (135DE4) by `call`.
    fn body(&mut self, m: &mut Machine, at: u32, a: u32, b: u32, size: u32) -> u32
    where
        Self: Sized,
    {
        crate::modeltest::body(m, &mut Pictures(self), at, a, b, size, 4, 0, 0).unwrap_or(0)
    }
    /// By address: 99922(door, 0), 50069(message), a walker in [195CD0]
    /// other than the three ported (walker(first, visit)).
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

/// 14B1C7's picture record through the collision hooks' `call`.
struct Pictures<'a, H>(&'a mut H);

impl<H: CollideHooks> crate::modeltest::ModelHooks for Pictures<'_, H> {
    fn picture(&mut self, m: &mut Machine, archive: u32, record: u32) -> u32 {
        self.0.call(m, 0x13_5DE4, &[archive, record, 0])
    }
}

/// The visits colstuff hands its walks.
#[derive(Clone, Copy)]
enum Visit {
    /// 2325A: the broad phase (spheres, mode 2) into the list.
    Broad = 0x2_325A,
    /// 21B04: a missile against models (segment SEG_A..MOVE).
    Missile = 0x2_1B04,
    /// 21D97: the floor (segments, the lowest/highest face kept).
    Floor = 0x2_1D97,
    /// 23A6A: the line of sight (segment SEG_A..SEG_B), stopping.
    Sight = 0x2_3A6A,
}

fn add(m: &mut Machine, a: u32, v: u32) {
    m.w32(a, m.r32(a).wrapping_add(v));
}

fn set_flags(m: &mut Machine, v: u16) {
    m.w16(FLAGS, v);
}

fn flags(m: &Machine) -> u16 {
    m.r16(FLAGS)
}

fn or_flag(m: &mut Machine, b: u8) {
    m.w8(FLAGS, m.r8(FLAGS) | b);
}

fn ended(m: &Machine) -> bool {
    m.exit_code.is_some() || m.stopped()
}

/// A move's result, or None when the game ended inside it (the fatal box).
fn not_ended(m: &Machine, r: Option<u32>) -> Option<u32> {
    if m.exit_code.is_some() { None } else { r }
}

// ---------------------------------------------------------------------
// XnGine's terrain and vectors

/// 64-bit / 32-bit idiv under the game's divide-error handler: a zero
/// divisor or a quotient past 32 bits skips the division (0).
fn idiv64(n: i64, d: i32) -> i32 {
    if d == 0 {
        return 0;
    }
    match n.checked_div(d as i64) {
        Some(q) if q >= i32::MIN as i64 && q <= i32::MAX as i64 => q as i32,
        _ => 0,
    }
}

/// -((c * d - a * b) >> 8), 14C021's cross terms (the 64-bit difference
/// shifted right by 8, its low dword, negated).
fn cross(a: u32, b: u32, c: u32, d: u32) -> u32 {
    let p = (c as i32 as i64).wrapping_mul(d as i32 as i64);
    let q = (a as i32 as i64).wrapping_mul(b as i32 as i64);
    let diff = p.wrapping_sub(q);
    ((diff >> 8) as u32).wrapping_neg()
}

/// 14C021(tri, x, z): the height (16.16, y down) at the point (x, z) of
/// the plane through the triangle at `tri` (three x, y, z vertices); 0
/// when the triangle is edge-on. Its working rows go to 14BB00..: v1 -
/// v0, v2 - v1, the point less v0 (its y v0's).
pub fn plane_height(m: &mut Machine, tri: u32, x: u32, z: u32) -> u32 {
    let (v0, v1, v2) = (tri, tri + 0xC, tri + 0x18);
    for k in 0..3 {
        let d = m.r32(v1 + 4 * k).wrapping_sub(m.r32(v0 + 4 * k));
        m.w32(ROWS + 4 * k, d);
    }
    for k in 0..3 {
        let d = m.r32(v2 + 4 * k).wrapping_sub(m.r32(v1 + 4 * k));
        m.w32(ROWS + 0xC + 4 * k, d);
    }
    m.w32(ROWS + 0x18, x.wrapping_sub(m.r32(v0)));
    m.w32(ROWS + 0x20, z.wrapping_sub(m.r32(v0 + 8)));
    m.w32(ROWS + 0x1C, m.r32(v0 + 4));
    let r = |m: &Machine, i: u32| m.r32(ROWS + 4 * i);
    // d1 = rows 0..2, d2 = rows 3..5, p = rows 6..8
    let det = cross(r(m, 0), r(m, 5), r(m, 2), r(m, 3));
    if det == 0 {
        return 0;
    }
    m.w32(ROWS + 0x30, det);
    let a = cross(r(m, 0), r(m, 8), r(m, 2), r(m, 6));
    m.w32(ROWS + 0x34, a);
    let b = cross(r(m, 6), r(m, 5), r(m, 8), r(m, 3));
    m.w32(ROWS + 0x38, b);
    let num = (b as i32 as i64)
        .wrapping_mul(r(m, 1) as i32 as i64)
        .wrapping_add((a as i32 as i64).wrapping_mul(r(m, 4) as i32 as i64));
    (idiv64(num, det as i32) as u32).wrapping_add(r(m, 7))
}

/// One height level of the terrain map cell `i` (16-bit index), << 8.
fn level(m: &Machine, i: u32) -> u32 {
    // (the terrain mode's levels where it shapes: relief.rs)
    if let Some(l) = crate::relief::at_index(m, i & 0xFFFF) {
        return (l as u32) << 8;
    }
    let b = m.r8(m.r32(0xC_28BC).wrapping_add(i & 0xFFFF)) as u32 & 0x7F;
    m.r32(0xC_29B8 + 4 * b) << 8
}

/// 14B45B(x, z): the terrain's height under the point: the cell's
/// triangle (which of its two by the point's place in the cell) built at
/// 14A100, its plane's height there, rounded and negated.
pub fn height(m: &mut Machine, x: u32, z: u32) -> u32 {
    m.w32(0xC_28DC, x);
    let fz = m.r32(0xC_23D4).wrapping_sub(z);
    m.w32(0xC_28E4, fz);
    let row = (fz >> 8) & 0xFF;
    let col = (x >> 8) & 0xFF;
    let at = |r: u32, c: u32| ((r & 0xFF) << 8) | (c & 0xFF);
    let h00 = level(m, at(row, col));
    m.w32(TRI + 4, h00);
    if (fz & 0xFF) as i32 - (x & 0xFF) as i32 > 0 {
        let h10 = level(m, at(row + 1, col));
        m.w32(TRI + 0x10, h10);
        let h11 = level(m, at(row + 1, col + 1));
        m.w32(TRI + 0x1C, h11);
        m.w32(TRI, 0);
        m.w32(TRI + 0xC, 0);
        m.w32(TRI + 8, 0);
        m.w32(TRI + 0x18, 0x10000);
        m.w32(TRI + 0x14, 0x10000);
        m.w32(TRI + 0x20, 0x10000);
    } else {
        let h01 = level(m, at(row, col + 1));
        m.w32(TRI + 0x1C, h01);
        let h11 = level(m, at(row + 1, col + 1));
        m.w32(TRI + 0x10, h11);
        m.w32(TRI, 0);
        m.w32(TRI + 8, 0);
        m.w32(TRI + 0x20, 0);
        m.w32(TRI + 0xC, 0x10000);
        m.w32(TRI + 0x18, 0x10000);
        m.w32(TRI + 0x14, 0x10000);
    }
    let h = plane_height(m, TRI, (x & 0xFF) << 8, (fz & 0xFF) << 8);
    ((h.wrapping_add(0x80) as i32) >> 8).wrapping_neg() as u32
}

/// 14BC34: the integer square root of the 64-bit `n` (a bit at a time
/// from 2^30, or from the top bit's half when the high dword is 0; `ecx`
/// is the caller's ECX, which BSR of a zero leaves as it was).
pub(crate) fn isqrt(n: u64, ecx: u32) -> u32 {
    let (hi, lo) = ((n >> 32) as u32, n as u32);
    let mut bit = if hi != 0 {
        0x4000_0000u32
    } else {
        let c = if lo == 0 { ecx } else { 31 - lo.leading_zeros() };
        1u32.wrapping_shl(c.wrapping_sub(1) & 31)
    };
    let mut r = 0u32;
    loop {
        let t = r.wrapping_add(bit) as u64;
        let sq = t * t;
        // sub/sbb of the 64-bit square and n; jg/jne/cmp on the flags
        let (sq_hi, sq_lo) = ((sq >> 32) as u32, sq as u32);
        let borrow = (sq_lo < lo) as i64;
        let wide = sq_hi as i32 as i64 - hi as i32 as i64 - borrow;
        let res = wide as i32;
        let of = wide != res as i64;
        let zf = res == 0;
        let sf = res < 0;
        let add = if !zf && sf == of {
            false
        } else if !zf {
            true
        } else {
            sq_lo == lo
        };
        if add {
            r = r.wrapping_add(bit);
        }
        bit >>= 1;
        if bit == 0 {
            return r;
        }
    }
}

/// 14BDF7(x, y, z): the vector scaled to 16.16 unit length (each
/// component << 16 over its length); unchanged when its length is 0.
pub fn unit(x: u32, y: u32, z: u32) -> (u32, u32, u32) {
    let sq = |v: u32| (v as i32 as i64).wrapping_mul(v as i32 as i64) as u64;
    let xy = sq(x).wrapping_add(sq(y));
    let n = xy.wrapping_add(sq(z));
    let len = isqrt(n, xy as u32);
    if len == 0 {
        return (x, y, z);
    }
    let d = |v: u32| idiv64((v as i32 as i64) << 16, len as i32) as u32;
    (d(x), d(y), d(z))
}

/// 14BDDD(v): the vector at `v` made a unit vector in place (14BDF7).
pub fn normalize(m: &mut Machine, v: u32) {
    let (x, y, z) = unit(m.r32(v), m.r32(v + 4), m.r32(v + 8));
    m.w32(v, x);
    m.w32(v + 4, y);
    m.w32(v + 8, z);
}

// ---------------------------------------------------------------------
// Moving an object (objlib)

fn fmul(a: u32, b: u32) -> u32 {
    ((a as i32 as i64 * b as i32 as i64) >> 28) as u32
}

/// 8DD7E: a child carried along by its parent's move (unless its parent
/// pointer is 3 or 12h, it or its parent is kind 34h, or its parent kind
/// 16h): its headings by the parent's change (7FFh), its offset turned by
/// its own second heading (8302D) and moved with it.
fn carried(m: &mut Machine, o: u32) {
    let parent = m.r32(o + 0x43);
    if parent == 3 || parent == 0x12 || m.r8(o) == 0x34 || m.r8(parent) == 0x34 || m.r8(parent) == 0x16 {
        return;
    }
    for k in 0..3u32 {
        let d = m.r16(o + 1 + 2 * k).wrapping_sub(m.r16(OLD_ANG + 4 * k));
        let v = m.r16(NEW_ANG + 4 * k).wrapping_add(d) & 0x7FF;
        m.w16(o + 1 + 2 * k, v);
    }
    let dx = m.r32(o + 7).wrapping_sub(m.r32(OLD_POS));
    let dz = m.r32(o + 0xF).wrapping_sub(m.r32(OLD_Z));
    let a = (m.r16(o + 3) as i16 as i32 as u32) & 0x7FF;
    let (c, s) = (m.r32(0x15_0A00 + 4 * a), m.r32(0x15_0200 + 4 * a));
    let rx = fmul(dx, c).wrapping_sub(fmul(dz, s));
    let rz = fmul(dz, c).wrapping_add(fmul(dx, s));
    m.w32(o + 7, m.r32(NEW_POS).wrapping_add(rx));
    let dy = m.r32(o + 0xB).wrapping_sub(m.r32(OLD_POS + 4));
    m.w32(o + 0xB, m.r32(NEW_POS + 4).wrapping_add(dy));
    m.w32(o + 0xF, m.r32(NEW_POS + 8).wrapping_add(rz));
}

/// 8DEB4(o, x, y, z, a1, a2, a3): object `o` put at the position with the
/// headings (old and new noted at 1A9AF4..), its children carried along
/// (8DD7E over them, post-order) unless it is kind 2Bh.
#[allow(clippy::too_many_arguments)]
pub fn place(m: &mut Machine, o: u32, x: u32, y: u32, z: u32, a1: u32, a2: u32, a3: u32) {
    m.w32(OLD_POS, m.r32(o + 7));
    m.w32(OLD_POS + 4, m.r32(o + 0xB));
    m.w32(OLD_Z, m.r32(o + 0xF));
    m.w32(OLD_ANG, m.r16(o + 1) as i16 as i32 as u32);
    m.w32(OLD_ANG + 4, m.r16(o + 3) as i16 as i32 as u32);
    m.w32(OLD_ANG + 8, m.r16(o + 5) as i16 as i32 as u32);
    m.w32(o + 7, x);
    m.w32(o + 0xB, y);
    m.w32(o + 0xF, z);
    m.w16(o + 1, a1 as u16);
    m.w16(o + 3, a2 as u16);
    m.w16(o + 5, a3 as u16);
    m.w32(NEW_POS, x);
    m.w32(NEW_POS + 4, y);
    m.w32(NEW_POS + 8, z);
    m.w32(NEW_ANG, a1);
    m.w32(NEW_ANG + 4, a2);
    m.w32(NEW_ANG + 8, a3);
    if m.r8(o) != 0x2B {
        let first = m.r32(o + 0x3F);
        post_order(m, first, &mut |m, c| {
            carried(m, c);
            0
        });
    }
}

/// 8DFA1(o, dx, dy, dz, d1, d2, d3): object `o` moved and turned by the
/// amounts (8DEB4).
#[allow(clippy::too_many_arguments)]
pub fn shift(m: &mut Machine, o: u32, dx: u32, dy: u32, dz: u32, d1: u32, d2: u32, d3: u32) {
    let s = |m: &Machine, k: u32| m.r16(o + k) as i16 as i32 as u32;
    let (a1, a2, a3) = (s(m, 1).wrapping_add(d1), s(m, 3).wrapping_add(d2), s(m, 5).wrapping_add(d3));
    let (x, y, z) = (
        m.r32(o + 7).wrapping_add(dx),
        m.r32(o + 0xB).wrapping_add(dy),
        m.r32(o + 0xF).wrapping_add(dz),
    );
    place(m, o, x, y, z, a1, a2, a3);
}

// ---------------------------------------------------------------------
// Walks and visits

/// One cell's objects by the walker in [195CD0].
fn cell(m: &mut Machine, h: &mut impl CollideHooks, v: Visit, at: u32) {
    let w = m.r32(WALKER);
    let first = m.r32(m.r32(at) + 0x3F);
    match w {
        PRE_ORDER_OPEN => pre_order_open(m, first, &mut |m, o| visit(m, h, v, o)),
        SEARCH_OPEN => {
            search_open(m, first, &mut |m, o| visit(m, h, v, o));
        }
        PRE_ORDER => pre_order(m, first, &mut |m, o| visit(m, h, v, o)),
        a => {
            h.call(m, a, &[first, v as u32]);
        }
    }
}

/// 231F5(o, visit): the objects about `o`: a dungeon's cells (7E815), the
/// town cells when `o`'s parent is kind 1 (7EB0B) - each cell's objects
/// by the walker in [195CD0] - else its parent's children (8E4A8).
fn about(m: &mut Machine, h: &mut impl CollideHooks, o: u32, v: Visit) {
    if m.r8(AREA) == 3 {
        dungeon_cells_by(m, o, &mut |m, at| cell(m, h, v, at));
    } else if m.r8(m.r32(o + 0x43)) == 1 {
        town_cells_by(m, o, &mut |m, at| cell(m, h, v, at));
    } else {
        let first = m.r32(m.r32(o + 0x43) + 0x3F);
        pre_order_open(m, first, &mut |m, o| visit(m, h, v, o));
    }
}

fn visit(m: &mut Machine, h: &mut impl CollideHooks, v: Visit, o: u32) -> u32 {
    if ended(m) || m.faulted() {
        return 0;
    }
    match v {
        Visit::Broad => {
            broad(m, h, o);
            0
        }
        Visit::Missile => {
            missile_hit(m, h, o);
            0
        }
        Visit::Floor => {
            floor_of(m, h, o);
            0
        }
        Visit::Sight => sight_hit(m, h, o),
    }
}

/// The models an object holds: one for kinds 6/20h, a 2Bh list's, a 38h
/// object's inline entries.
enum Models {
    One,
    List,
    Inline,
}

fn models_of(m: &Machine, o: u32) -> Option<Models> {
    match m.r8(o) {
        6 | 0x20 => Some(Models::One),
        0x2B => Some(Models::List),
        0x38 => Some(Models::Inline),
        _ => None,
    }
}

/// A test's answer kept at [196D48]; whether it is a hit record.
fn hit(m: &mut Machine, v: u32) -> bool {
    m.w32(HIT, v);
    v != 0 && v != 0xFFFF_FFFF
}

/// 2325A: the broad phase: each of `o`'s models whose sphere test (mode
/// 2, about [196D4C]) answers 0 puts `o` on the list (once per model);
/// past 80h the fatal box "Exceeded maximum collisions".
fn broad(m: &mut Machine, h: &mut impl CollideHooks, o: u32) {
    if m.r16(o + 0x15) & 0x200 != 0 {
        return;
    }
    match m.r8(o) {
        0x2B => {
            let mut e = m.r32(o + 0x4C);
            let mut i = 0;
            while i < m.r8(o + 0x47) as i32 {
                if m.r32(e + 4) != 0 && broad_one(m, h, o, e + 4) {
                    return;
                }
                e = e.wrapping_add(0x42);
                i += 1;
            }
        }
        0x38 => {
            let mut e = o + 0x47;
            let mut i = 0;
            while i < m.r16(o + 0x1B) as i32 {
                if m.r32(e + 4) != 0 && broad_one(m, h, o, e + 4) {
                    return;
                }
                e = e.wrapping_add(0x42);
                i += 1;
            }
        }
        k @ (6 | 0x20) => {
            if k == 0x20 && m.r16(o + 0x15) & 0x100 != 0 {
                return;
            }
            if m.r32(o + 0x47) != 0 {
                broad_one(m, h, o, o + 0x47);
            }
        }
        _ => {}
    }
}

/// One model's sphere test for the broad phase; true when the game ended
/// (or stopped) on the full list.
fn broad_one(m: &mut Machine, h: &mut impl CollideHooks, o: u32, r: u32) -> bool {
    let d = m.r32(DEST);
    let a = h.sphere(m, r, d, 2);
    m.w32(HIT, a);
    if a == 0 {
        let n = m.r32(LIST_N);
        m.w32(LIST_N, n.wrapping_add(1));
        m.w32(LIST.wrapping_add(n.wrapping_mul(4)), o);
        if m.r32(LIST_N) as i32 > 0x80 && fatal(m, h, NO_ROOM) {
            return true;
        }
    }
    ended(m) || m.faulted()
}

/// The fatal box's call recorded through the hooks (the caller logs it).
fn fatal(m: &mut Machine, h: &mut impl CollideHooks, msg: u32) -> bool {
    let mut shown = false;
    let r = m.fatal_box(|_| shown = true);
    if shown {
        h.call(m, 0x5_0069, &[msg]);
    }
    r
}

/// 21B04: a missile's segment (SEG_A..MOVE) against `o`'s models while
/// the move changes the position (4) and no wall was met (2): the first
/// face met noted (offset at [195DC0], 2, [195C48]).
fn missile_hit(m: &mut Machine, h: &mut impl CollideHooks, o: u32) {
    if m.r16(o + 0x15) & 0x200 != 0 {
        return;
    }
    let open = |m: &Machine| flags(m) & 4 != 0 && flags(m) & 2 == 0;
    let try_ref = |m: &mut Machine, h: &mut dyn CollideHooks, r: u32| {
        let a = h.segment(m, r, SEG_A, MOVE, 0);
        if hit(m, a) {
            m.w32(WALL_AT, m.r32(r).wrapping_add(m.r32(a + 0x10)));
            or_flag(m, 2);
            m.w32(IN_THE_WAY, o);
        }
    };
    match models_of(m, o) {
        Some(Models::Inline) => {
            let mut e = o + 0x47;
            let mut i = 0;
            while i < m.r16(o + 0x1B) as i32 {
                if open(m) && m.r32(e + 4) != 0 {
                    try_ref(m, h, e + 4);
                }
                e = e.wrapping_add(0x42);
                i += 1;
            }
        }
        Some(Models::List) => {
            let mut e = m.r32(o + 0x4C);
            let mut i = 0;
            while i < m.r8(o + 0x47) as i32 {
                if open(m) && m.r32(e + 4) != 0 {
                    try_ref(m, h, e + 4);
                }
                e = e.wrapping_add(0x42);
                i += 1;
            }
        }
        Some(Models::One) => {
            if m.r32(o + 0x47) != 0 && open(m) {
                try_ref(m, h, o + 0x47);
            }
        }
        None => {}
    }
}

/// The faces of a hit record against the floor kept so far: with
/// [190BE4] set the highest (largest) height above it, else the lowest
/// below; the face, its offset and `o` noted; flag 1.
fn floor_faces(m: &mut Machine, o: u32, r: u32) {
    let mut i: u32 = 0;
    while (i as i32) < m.r32(m.r32(HIT)) as i32 {
        let a = m.r32(HIT).wrapping_add(i.wrapping_mul(0x1E));
        let y = m.r32(a + 8) as i32;
        let f = m.r32(FLOOR) as i32;
        if (m.r32(ABOVE) != 0 && f < y) || y < f {
            m.w32(FLOOR, y as u32);
            m.w32(FLOOR_AT, m.r32(r).wrapping_add(m.r32(a + 0x10)));
            m.w32(FLOOR_FACE, a.wrapping_add(4));
            m.w32(STOOD_ON, o);
        }
        if m.faulted() {
            return;
        }
        i = i.wrapping_add(1);
    }
    or_flag(m, 1);
}

/// 21D97: the floor: the segment SEG_A..SEG_B (MOVE for a 38h object's
/// entries) against `o`'s models (not with [195AE8] bit 5), each face
/// kept by `floor_faces`.
fn floor_of(m: &mut Machine, h: &mut impl CollideHooks, o: u32) {
    if m.r16(o + 0x15) & 0x200 != 0 || m.r8(STATE_E8) & 0x20 != 0 {
        return;
    }
    match models_of(m, o) {
        Some(Models::List) => {
            let mut e = m.r32(o + 0x4C);
            let mut i = 0;
            while i < m.r8(o + 0x47) as i32 {
                let r = e + 4;
                if m.r32(r) != 0 {
                    let a = h.segment(m, r, SEG_A, SEG_B, 0);
                    if hit(m, a) {
                        floor_faces(m, o, r);
                    }
                }
                if m.faulted() {
                    return;
                }
                e = e.wrapping_add(0x42);
                i += 1;
            }
        }
        Some(Models::Inline) => {
            let mut e = o + 0x47;
            let mut i = 0;
            while i < m.r16(o + 0x1B) as i32 {
                let r = e + 4;
                if m.r32(r) != 0 {
                    let a = h.segment(m, r, SEG_A, MOVE, 0);
                    if hit(m, a) {
                        floor_faces(m, o, r);
                    }
                }
                if m.faulted() {
                    return;
                }
                e = e.wrapping_add(0x42);
                i += 1;
            }
        }
        Some(Models::One) => {
            let r = o + 0x47;
            if m.r32(r) != 0 {
                let a = h.segment(m, r, SEG_A, SEG_B, 0);
                if hit(m, a) {
                    floor_faces(m, o, r);
                }
            }
        }
        None => {}
    }
}

/// 22174: walls: the sphere about [196D4C] (mode 0) against `o`'s models
/// while the move changes the position and no wall was met (or `o` is the
/// door [1959AC] names); the wall's record, face, offset and object
/// noted (2). A 12h creature other than the mover: its box against
/// SEG_A..MOVE (8). A shut door (kind 20h, its +17h word 0 or flag 40h)
/// the mover - a 12h whose +241h bit 7 or class flag 4 lets it - bumps is
/// started opening (99922) and flagged +16h bit 0 instead.
fn wall_of(m: &mut Machine, h: &mut impl CollideHooks, o: u32) {
    if m.r16(o + 0x15) & 0x200 != 0 || m.r8(STATE_E8) & 0x20 != 0 {
        return;
    }
    let k = m.r8(o);
    let open = |m: &Machine| flags(m) & 4 != 0 && flags(m) & 2 == 0;
    let wall = |m: &mut Machine, h: &mut dyn CollideHooks, r: u32, door: bool| {
        let d = m.r32(DEST);
        let a = h.sphere(m, r, d, 0);
        if hit(m, a) {
            if door {
                m.w32(WALL_HIT, a);
                m.w32(WALL_AT, m.r32(r).wrapping_add(m.r32(a + 0x10)));
                m.w32(WALL_FACE, a.wrapping_add(4));
                or_flag(m, 2);
                m.w32(WALL_OBJ, o);
                m.w32(IN_THE_WAY, o);
            } else {
                m.w32(WALL_AT, m.r32(r).wrapping_add(m.r32(a + 0x10)));
                m.w32(WALL_FACE, a.wrapping_add(4));
                or_flag(m, 2);
                m.w32(IN_THE_WAY, o);
                m.w32(WALL_HIT, a);
            }
        }
    };
    match k {
        0x12 => {
            if m.r32(MOVER) == o {
                return;
            }
            let size = m.r16(o + 0x1B) as u32;
            let a = h.body(m, o + 7, SEG_A, MOVE, size);
            if hit(m, a) {
                m.w32(IN_THE_WAY, o);
                or_flag(m, 8);
            }
        }
        0x2B => {
            let mut e = m.r32(o + 0x4C);
            let mut i = 0;
            while i < m.r8(o + 0x47) as i32 {
                if open(m) && m.r32(e + 4) != 0 {
                    wall(m, h, e + 4, false);
                }
                e = e.wrapping_add(0x42);
                i += 1;
            }
        }
        0x38 => {
            let mut e = o + 0x47;
            let mut i = 0;
            while i < m.r16(o + 0x1B) as i32 {
                if open(m) && m.r32(e + 4) != 0 {
                    wall(m, h, e + 4, false);
                }
                e = e.wrapping_add(0x42);
                i += 1;
            }
        }
        6 | 0x20 => {
            if k == 0x20 {
                if m.r16(o + 0x15) & 0x100 != 0 {
                    return;
                }
                let mv = m.r32(MOVER);
                if m.r8(mv) == 0x12 {
                    let ok = m.r8(mv + 0x47 + 0x1FA) & 0x80 != 0
                        || m.r16(0x18_487E + m.r8(mv + 0x47 + 0x43) as u32 * 0x1D) & 4 != 0;
                    if ok
                        && (m.r16(o + 0x17) == 0 || m.r16(o + 0x15) & 0x40 != 0)
                        && h.call(m, 0x9_9922, &[o, 0]) != 0
                    {
                        m.w8(o + 0x16, m.r8(o + 0x16) | 1);
                        return;
                    }
                }
            }
            let r = o + 0x47;
            if m.r32(r) != 0 && (m.r32(o + 0x2B) == m.r32(DOOR_KEY) || open(m)) {
                wall(m, h, r, true);
            }
        }
        _ => {}
    }
}

/// 23A6A: the line of sight's segment SEG_A..SEG_B against `o`'s models
/// (kinds 6, 20h without flag 100h, 2Bh, 38h): the first face met sets
/// [190CE4] and stops the search (1).
fn sight_hit(m: &mut Machine, h: &mut impl CollideHooks, o: u32) -> u32 {
    if m.r16(o + 0x15) & 0x200 != 0 {
        return 0;
    }
    let k = m.r8(o);
    let seg = |m: &mut Machine, h: &mut dyn CollideHooks, r: u32| {
        let a = h.segment(m, r, SEG_A, SEG_B, 0);
        if hit(m, a) {
            m.w8(SEEN, 1);
            true
        } else {
            false
        }
    };
    let one = k == 6 || (k == 0x20 && m.r16(o + 0x15) & 0x100 == 0);
    if one {
        if m.r32(o + 0x47) != 0 && seg(m, h, o + 0x47) {
            return 1;
        }
    } else if k == 0x2B {
        let mut e = m.r32(o + 0x4C);
        let mut i = 0;
        while i < m.r8(o + 0x47) as i32 {
            if m.r32(e + 4) != 0 && seg(m, h, e + 4) {
                return 1;
            }
            e = e.wrapping_add(0x42);
            i += 1;
        }
    } else if k == 0x38 {
        let mut e = o + 0x47;
        let mut i = 0;
        while i < m.r16(o + 0x1B) as i32 {
            if m.r32(e + 4) != 0 && seg(m, h, e + 4) {
                return 1;
            }
            e = e.wrapping_add(0x42);
            i += 1;
        }
    }
    0
}

// ---------------------------------------------------------------------
// Creatures in the way

/// 23D16: the creature (of the [195B14] at 190504) nearest the camera by
/// XnGine's C7FD9/C7FF4 distance, below 10000: noted at [195DB4] with its
/// distance at [195D90] (0 when none).
pub fn nearest(m: &mut Machine) {
    let mut best: i32 = 10000;
    m.w32(NEAREST, 0);
    let mut i: i32 = 0;
    while i < m.r32(CREATURE_COUNT) as i32 {
        let cam = m.r32(CAMERA);
        let c = m.r32(CREATURES.wrapping_add(4 * i as u32));
        let across = crate::attack::across(m.r32(cam + 7), m.r32(cam + 0xF), m.r32(c + 7), m.r32(c + 0xF));
        let d = crate::attack::with_height(m.r32(cam + 0xB).wrapping_sub(m.r32(c + 0xB)), across) as i32;
        if d < best {
            m.w32(NEAREST, c);
            m.w32(NEAREST_AT, d as u32);
            best = d;
        }
        if m.faulted() {
            return;
        }
        i += 1;
    }
}

/// 23DE0/23EC2(o, at, r): a creature other than `o` (the camera too,
/// written into the list's slot past the last) at the point `at`: 0..64h
/// above it and nearer than `r` across (32h for 23DE0); noted at [195C48].
pub fn creature_at(m: &mut Machine, o: u32, at: u32, r: i32) -> bool {
    let count = m.r32(CREATURE_COUNT);
    m.w32(CREATURES.wrapping_add(count.wrapping_mul(4)), m.r32(CAMERA));
    let mut i: i32 = 0;
    while i <= m.r32(CREATURE_COUNT) as i32 {
        if m.faulted() {
            return false;
        }
        let c = m.r32(CREATURES.wrapping_add(4 * i as u32));
        if c != o {
            let dy = m.r32(c + 0xB).wrapping_sub(m.r32(at + 4)) as i32;
            if (0..0x65).contains(&dy)
                && (crate::attack::across(m.r32(c + 7), m.r32(c + 0xF), m.r32(at), m.r32(at + 8)) as i32) < r
            {
                m.w32(IN_THE_WAY, c);
                return true;
            }
        }
        i += 1;
    }
    false
}

// ---------------------------------------------------------------------
// The entries

fn copy3(m: &mut Machine, dst: u32, src: u32, line: u32) {
    memcpy_at(m, dst, src, 0xC, FILE, line, 4);
}

/// 219B8(o, to, angles): a missile's move: outdoors (area 1) a point at
/// or below the terrain ends it (2); a creature within 100 of `to` (8);
/// else its segment from where it is to `to` against the models about it
/// (21B04), and with no wall or creature met it is put there (with
/// `angles` copied first when given; else the headings left at 196B34).
/// The flags.
pub fn missile(m: &mut Machine, h: &mut impl CollideHooks, o: u32, to: u32, angles: u32) -> Option<u32> {
    let r = m.guard(|m| {
        set_flags(m, flags(m) & 0xFFFC);
        m.w32(FLOOR, m.r32(o + 0xB));
        if m.r8(AREA) == 1 {
            let f = height(m, m.r32(o + 7), m.r32(o + 0xF));
            m.w32(FLOOR, f);
            if (f as i32) <= m.r32(o + 0xB) as i32 {
                return 2;
            }
        }
        if !creature_at(m, o, to, 100) {
            m.w32(SEG_A, m.r32(o + 7));
            m.w32(SEG_A + 4, m.r32(o + 0xB));
            m.w32(SEG_A + 8, m.r32(o + 0xF));
            copy3(m, MOVE, to, 0x3D);
            if angles != 0 {
                copy3(m, MOVE_ANG, angles, 0x3F);
            }
            about(m, h, o, Visit::Missile);
            if flags(m) & 10 == 0 {
                let r = |m: &Machine, k: u32| m.r32(MOVE + 4 * k);
                let (x, y, z, a, b, c) = (r(m, 0), r(m, 1), r(m, 2), r(m, 3), r(m, 4), r(m, 5));
                place(m, o, x, y, z, a, b, c);
            }
            flags(m) as i16 as i32 as u32
        } else {
            or_flag(m, 8);
            8
        }
    });
    not_ended(m, r)
}

/// The move record `mv` handed the movers: +0 x, y, z wanted, +0Ch the
/// three headings, +18h where to keep the point the sphere tests use,
/// +1Ch a flags word (bit 0).
fn mv_at(m: &Machine, mv: u32, k: u32) -> u32 {
    m.r32(mv + 4 * k)
}

/// The wall's slide: the move (from `o`'s position) less its part along
/// the normal of the wall's face (of several, the one most against the
/// move by x and z), written back into `mv`; the three parts.
fn slide(m: &mut Machine, o: u32, mv: u32) -> (u32, u32, u32, u32) {
    let w = m.r32(WALL_HIT);
    let d = |m: &Machine, k: u32, p: u32| mv_at(m, mv, k).wrapping_sub(m.r32(o + p));
    let n = m.r32(w) as i32;
    let mut best: u32 = 1_000_000;
    let mut pick: u32 = 0;
    let dir = (LOCALS + 0x10, LOCALS + 0x14, LOCALS + 0x18);
    let (lx, lz) = (m.r32(dir.0), m.r32(dir.2));
    if n < 2 {
        best = (lx as i32).wrapping_mul(m.r32(w + 0x14) as i32).wrapping_add((lz as i32).wrapping_mul(m.r32(w + 0x1C) as i32)) as u32;
    } else {
        let mut i: u32 = 0;
        while (i as i32) < m.r32(w) as i32 {
            let f = w.wrapping_add(i.wrapping_mul(0x1E));
            let v = (lx as i32)
                .wrapping_mul(m.r32(f + 0x14) as i32)
                .wrapping_add((lz as i32).wrapping_mul(m.r32(f + 0x1C) as i32));
            if v < best as i32 {
                pick = i;
                best = v as u32;
            }
            i = i.wrapping_add(1);
        }
    }
    let f = w.wrapping_add(pick.wrapping_mul(0x1E));
    let (nx, ny, nz) = (m.r32(f + 0x14) as i32, m.r32(f + 0x18) as i32, m.r32(f + 0x1C) as i32);
    let (dx, dy, dz) = (d(m, 0, 7) as i32, d(m, 1, 0xB) as i32, d(m, 2, 0xF) as i32);
    let along = nz.wrapping_mul(dz).wrapping_add(nx.wrapping_mul(dx)).wrapping_add(ny.wrapping_mul(dy));
    let px = dx.wrapping_sub(along.wrapping_mul(nx) >> 16) as u32;
    let py = dy.wrapping_sub(along.wrapping_mul(ny) >> 16) as u32;
    let pz = dz.wrapping_sub(along.wrapping_mul(nz) >> 16) as u32;
    m.w32(mv, m.r32(o + 7).wrapping_add(px));
    m.w32(mv + 4, m.r32(o + 0xB).wrapping_add(py));
    m.w32(mv + 8, m.r32(o + 0xF).wrapping_add(pz));
    (px, py, pz, best)
}

/// The move's direction (from `o` to the wanted point) made a unit vector
/// (14BDDD) in the port's locals.
fn direction(m: &mut Machine, o: u32, mv: u32) {
    let dx = mv_at(m, mv, 0).wrapping_sub(m.r32(o + 7));
    let dy = mv_at(m, mv, 1).wrapping_sub(m.r32(o + 0xB));
    let dz = mv_at(m, mv, 2).wrapping_sub(m.r32(o + 0xF));
    m.w32(LOCALS + 0x10, dx);
    m.w32(LOCALS + 0x14, dy);
    m.w32(LOCALS + 0x18, dz);
    normalize(m, LOCALS + 0x10);
}

/// The broad phase about `o` towards the move's point (kept at 179F48 as
/// [196D4C]).
fn broad_about(m: &mut Machine, h: &mut impl CollideHooks, o: u32, mv: u32) {
    m.w32(WALL_HIT, 0);
    m.w32(LIST_N, 0);
    m.w32(DEST, DEST_STORE);
    m.w32(DEST_STORE, mv_at(m, mv, 0));
    m.w32(DEST_STORE + 4, mv_at(m, mv, 1));
    m.w32(DEST_STORE + 8, mv_at(m, mv, 2));
    about(m, h, o, Visit::Broad);
}

fn floors(m: &mut Machine, h: &mut impl CollideHooks) {
    let mut i: i32 = 0;
    while i < m.r32(LIST_N) as i32 {
        let o = m.r32(LIST.wrapping_add(4 * i as u32));
        floor_of(m, h, o);
        if ended(m) || m.faulted() {
            return;
        }
        i += 1;
    }
}

fn walls(m: &mut Machine, h: &mut impl CollideHooks) {
    let mut i: i32 = 0;
    while i < m.r32(LIST_N) as i32 {
        let o = m.r32(LIST.wrapping_add(4 * i as u32));
        wall_of(m, h, o);
        if ended(m) || m.faulted() {
            return;
        }
        i += 1;
    }
}

fn set_seg(m: &mut Machine, a: (u32, u32, u32), b: (u32, u32, u32)) {
    m.w32(SEG_A, a.0);
    m.w32(SEG_A + 4, a.1);
    m.w32(SEG_A + 8, a.2);
    m.w32(SEG_B, b.0);
    m.w32(SEG_B + 4, b.1);
    m.w32(SEG_B + 8, b.2);
}

/// The start the two movers share: the floor's height (terrain outdoors,
/// else 1000 below), the move's point kept, the "changes the position"
/// flag cleared when it doesn't.
fn begin(m: &mut Machine, o: u32, mv: u32) {
    m.w32(TOP, m.r32(o + 0xB).wrapping_sub(0x78));
    m.w32(ABOVE, 0);
    let dest = mv_at(m, mv, 6);
    m.w32(DEST, dest);
    m.w32(dest, mv_at(m, mv, 0));
    m.w32(dest + 4, mv_at(m, mv, 1));
    m.w32(dest + 8, mv_at(m, mv, 2));
    set_flags(m, flags(m) & 0xFFE4);
}

fn floor_or_far(m: &mut Machine, o: u32) -> u32 {
    if m.r8(AREA) == 1 {
        height(m, m.r32(o + 7), m.r32(o + 0xF))
    } else {
        m.r32(o + 0xB).wrapping_add(1000)
    }
}

/// A132C: memcmp (repe cmpsb): 0 when the `n` bytes match, else -1/1.
fn memcmp(m: &Machine, a: u32, b: u32, n: u32) -> i32 {
    for i in 0..n {
        let (x, y) = (m.r8(a.wrapping_add(i)), m.r8(b.wrapping_add(i)));
        if x != y {
            return if x < y { -1 } else { 1 };
        }
    }
    0
}

fn checked_copy_move(m: &mut Machine, o: u32, mv: u32, line: u32) {
    copy3(m, MOVE, mv, line);
    if flags(m) & 4 != 0 && memcmp(m, mv, o + 7, 0xC) == 0 {
        set_flags(m, flags(m) & 0xFFFB);
    }
}

fn placed(m: &mut Machine, o: u32, x: u32, y: u32, z: u32, mv: u32) {
    let (a, b, c) = (mv_at(m, mv, 3), mv_at(m, mv, 4), mv_at(m, mv, 5));
    place(m, o, x, y, z, a, b, c);
}

/// 2294E(o, mv): the walking mover's step (see the module doc): the
/// floor under it (the terrain outdoors, where ground of kind 0 is
/// water: [1962A0]), the models' floors on the broad list for a fall
/// from high (fall speed over 1400h), for a rising or levitating mover
/// (the ceiling, [190BE4] set), and below the feet; the walls; creatures
/// in the way (23DE0). Then the move made: the floor raised to, a fall,
/// a step up (under 1Eh), and the camera's last position noted. The
/// flags.
fn step(m: &mut Machine, h: &mut impl CollideHooks, o: u32, mv: u32) -> u32 {
    m.w8(0x19_6297, 1);
    begin(m, o, mv);
    m.w8(0x19_62A0, 0);
    m.w32(MOVER, o);
    if m.r8(AREA) == 1 {
        let f = height(m, m.r32(o + 7), m.r32(o + 0xF));
        m.w32(FLOOR, f);
        if (f as i32) <= m.r32(o + 0xB) as i32 && crate::guards::ground_kind(m, mv_at(m, mv, 0), mv_at(m, mv, 2)) == 0 {
            m.w8(0x19_62A0, 1);
        }
    } else {
        m.w32(FLOOR, m.r32(o + 0xB).wrapping_add(1000));
    }
    checked_copy_move(m, o, mv, 0x1DA);
    let fall = m.r32(FALL_SPEED) as i32;
    if fall > 0x1400 {
        let last = (m.r32(LAST), m.r32(LAST + 4).wrapping_sub(0x14), m.r32(LAST + 8));
        set_seg(m, last, (mv_at(m, mv, 0), mv_at(m, mv, 1).wrapping_add(0x14), mv_at(m, mv, 2)));
        floors(m, h);
    }
    let fall = m.r32(FALL_SPEED) as i32;
    if fall < 0
        || (o == m.r32(CAMERA) && (m.r8(m.r32(PLAYER) + 0x89) & 8 != 0 || m.r8(LEVITATE) != 0))
        || m.r8(STATE_DB) & 0x20 != 0
    {
        m.w32(ABOVE, 1);
        set_flags(m, flags(m) & 0xFFFE);
        let (x, y, z) = (mv_at(m, mv, 0), mv_at(m, mv, 1), mv_at(m, mv, 2));
        set_seg(m, (x, y.wrapping_sub(0x3C), z), (x, y.wrapping_sub(0x78), z));
        floors(m, h);
        m.w32(ABOVE, 0);
        if flags(m) & 1 == 0 {
            m.w32(TOP, m.r32(o + 0xB).wrapping_sub(0x78));
        } else {
            m.w32(TOP, m.r32(FLOOR));
        }
        set_flags(m, flags(m) & 0xFFFE);
        let f = floor_or_far(m, o);
        m.w32(FLOOR, f);
    }
    if flags(m) & 1 == 0 {
        let (x, y, z) = (mv_at(m, mv, 0), mv_at(m, mv, 1), mv_at(m, mv, 2));
        let low = if m.r8(STATE_DB) & 8 == 0 { y.wrapping_add(0x28) } else { y.wrapping_add(0x8C) };
        set_seg(m, (x, y.wrapping_sub(0x19), z), (x, low, z));
        floors(m, h);
    }
    if (m.r32(FLOOR) as i32) < mv_at(m, mv, 1) as i32 {
        let f = m.r32(FLOOR);
        m.w32(MOVE + 4, f);
        m.w32(SEG_A + 4, f);
        let d = m.r32(DEST);
        m.w32(d + 4, f);
    }
    walls(m, h);
    if creature_at(m, o, mv, 0x32) {
        or_flag(m, 8);
    }
    let y = |m: &Machine| m.r32(o + 0xB) as i32;
    let fl = |m: &Machine| m.r32(FLOOR) as i32;
    let wy = mv_at(m, mv, 1) as i32;
    let free = |m: &Machine| m.r8(STATE_DB) & 0x20 == 0;
    let calm = |m: &Machine| {
        free(m) && m.r8(SWIM) == 0 && m.r8(LEVITATE) == 0 && m.r8(m.r32(PLAYER) + 0x89) & 8 == 0
    };
    if flags(m) & 10 == 0 || flags(m) & 4 == 0 {
        if (fl(m) < wy && (flags(m) & 1 != 0 || m.r8(AREA) == 1)) || m.r8(STATE_D7) & 0x20 != 0 {
            m.w8(STATE_D7, m.r8(STATE_D7) & 0xDF);
            let dy = (fl(m) as u32).wrapping_sub(y(m) as u32);
            shift(m, o, 0, dy, 0, 0, 0, 0);
        } else if y(m) <= fl(m) && flags(m) & 8 == 0 {
            if calm(m) && fl(m).wrapping_sub(y(m)) < 0x1E {
                let dy = (fl(m) as u32).wrapping_sub(y(m) as u32);
                shift(m, o, 0, dy, 0, 0, 0, 0);
            } else {
                let top = m.r32(TOP) as i32;
                if wy.wrapping_sub(100) < top {
                    if wy.wrapping_sub(100) < top && y(m) < wy {
                        shift(m, o, 0, (wy as u32).wrapping_sub(y(m) as u32), 0, 0, 0, 0);
                    }
                } else {
                    shift(m, o, 0, (wy as u32).wrapping_sub(y(m) as u32), 0, 0, 0, 0);
                }
                if y(m) < fl(m) {
                    or_flag(m, 0x10);
                    m.w8(ON_GROUND, 0);
                }
            }
        }
        if flags(m) & 10 == 0 && flags(m) & 4 != 0 {
            if free(m) {
                let (mx, mz) = (m.r32(MOVE), m.r32(MOVE + 8));
                placed(m, o, mx, y(m) as u32, mz, mv);
            }
        } else if free(m) {
            let (x, yy, z) = (m.r32(o + 7), y(m) as u32, m.r32(o + 0xF));
            placed(m, o, x, yy, z, mv);
        }
        set_flags(m, flags(m) & 0xFFFB);
        if o == m.r32(CAMERA) {
            m.w32(LAST, m.r32(o + 7));
            m.w32(LAST + 4, m.r32(o + 0xB));
            m.w32(LAST + 8, m.r32(o + 0xF));
        }
    } else {
        if o == m.r32(CAMERA) && m.r8(STATE_DB) & 0x20 != 0 {
            let turn = (m.r16(o + 3) as i16 as i32 as u32).wrapping_sub(mv_at(m, mv, 4));
            // up the climb (below the top) or down it (above the floor)
            if (wy < y(m) && (m.r32(TOP) as i32) < wy.wrapping_sub(0x5A)) || (y(m) < wy && wy < fl(m)) {
                shift(m, o, 0, (wy as u32).wrapping_sub(y(m) as u32), 0, 0, turn, 0);
            }
        }
        let was = flags(m);
        if (fl(m) < wy && (flags(m) & 1 != 0 || m.r8(AREA) == 1)) || m.r8(STATE_D7) & 0x20 != 0 {
            m.w8(STATE_D7, m.r8(STATE_D7) & 0xDF);
            let dy = (fl(m) as u32).wrapping_sub(y(m) as u32);
            shift(m, o, 0, dy, 0, 0, 0, 0);
        } else if fl(m) == y(m) {
            if flags(m) & 0x10 != 0 {
                let (x, yy, z) = (m.r32(o + 7), y(m) as u32, m.r32(o + 0xF));
                placed(m, o, x, yy, z, mv);
            }
        } else if calm(m) && fl(m).wrapping_sub(y(m)) < 0x1E {
            let dy = (fl(m) as u32).wrapping_sub(y(m) as u32);
            shift(m, o, 0, dy, 0, 0, 0, 0);
        } else {
            or_flag(m, 0x10);
            if was & 1 == 0 {
                shift(m, o, 0, (wy as u32).wrapping_sub(y(m) as u32), 0, 0, 0, 0);
            }
            m.w8(ON_GROUND, 0);
        }
    }
    flags(m) as i16 as i32 as u32
}

/// 23FA5(o, mv): a creature's (or a non-walking mover's) fall step, the
/// floors judged against its own position; see 2294E. The flags.
fn fall(m: &mut Machine, h: &mut impl CollideHooks, o: u32, mv: u32) -> u32 {
    m.w8(0x19_6297, 0);
    begin(m, o, mv);
    m.w32(MOVER, o);
    let f = floor_or_far(m, o);
    m.w32(FLOOR, f);
    checked_copy_move(m, o, mv, 0x3FD);
    let speed = m.r32(o + 0x93) as i32;
    if speed > 0x1400 {
        let last = (m.r32(LAST), m.r32(LAST + 4).wrapping_sub(0x14), m.r32(LAST + 8));
        set_seg(m, last, (mv_at(m, mv, 0), mv_at(m, mv, 1), mv_at(m, mv, 2)));
        floors(m, h);
    }
    let pos = |m: &Machine| (m.r32(o + 7), m.r32(o + 0xB), m.r32(o + 0xF));
    if (m.r32(o + 0x93) as i32) < 0 || m.r8(STATE_AC) & 1 != 0 {
        m.w32(ABOVE, 1);
        let (x, y, z) = pos(m);
        set_seg(m, (x, y.wrapping_sub(0x3C), z), (x, y.wrapping_sub(0x78), z));
        floors(m, h);
        m.w32(ABOVE, 0);
        if flags(m) & 1 == 0 {
            m.w32(TOP, m.r32(o + 0xB).wrapping_sub(0x78));
        } else {
            m.w32(TOP, m.r32(FLOOR));
        }
        let water = m.r32(WATER) as i32;
        if water != 10000 && (m.r32(TOP) as i32) < water && water < mv_at(m, mv, 1) as i32 {
            m.w32(TOP, water as u32);
        }
        set_flags(m, flags(m) & 0xFFFE);
        m.w32(FLOOR, m.r32(o + 0xB).wrapping_add(1000));
    }
    if flags(m) & 1 == 0 {
        let (x, y, z) = pos(m);
        let low = if m.r8(STATE_DB) & 8 == 0 { y.wrapping_add(0x28) } else { y.wrapping_add(0x8C) };
        set_seg(m, (x, y.wrapping_sub(0x19), z), (x, low, z));
        floors(m, h);
    }
    if (m.r32(FLOOR) as i32) < mv_at(m, mv, 1) as i32 {
        let f = m.r32(FLOOR);
        m.w32(MOVE + 4, f);
        m.w32(SEG_A + 4, f);
        let d = m.r32(DEST);
        m.w32(d + 4, f);
    }
    walls(m, h);
    if m.r8(AREA) != 2 && creature_at(m, o, mv, 0x32) {
        or_flag(m, 8);
    }
    let y = |m: &Machine| m.r32(o + 0xB) as i32;
    let fl = |m: &Machine| m.r32(FLOOR) as i32;
    let wy = mv_at(m, mv, 1) as i32;
    if m.r16(mv + 0x1C) & 1 == 0 && m.r8(STATE_D7) & 0x80 != 0 && m.r8(STATE_AC) & 1 == 0 && {
        m.w8(STATE_D7, m.r8(STATE_D7) & 0x7F);
        fl(m).wrapping_sub(wy) > 0x3C
    } {
        or_flag(m, 2);
        return flags(m) as i16 as i32 as u32;
    }
    if flags(m) & 10 == 0 || flags(m) & 4 == 0 {
        if fl(m).wrapping_sub(wy) < 0x1E && m.r8(STATE_AC) & 1 == 0 {
            let dy = (fl(m) as u32).wrapping_sub(y(m) as u32);
            shift(m, o, 0, dy, 0, 0, 0, 0);
        }
        if (fl(m) < wy && (m.r32(TOP) as i32) < fl(m).wrapping_sub(0x5A) && (flags(m) & 1 != 0 || m.r8(AREA) == 1))
            || m.r8(STATE_D7) & 0x20 != 0
        {
            m.w8(STATE_D7, m.r8(STATE_D7) & 0xDF);
            let dy = (fl(m) as u32).wrapping_sub(y(m) as u32);
            shift(m, o, 0, dy, 0, 0, 0, 0);
        } else if fl(m) != y(m) {
            or_flag(m, 0x10);
            m.w8(ON_GROUND, 0);
        }
        if flags(m) & 10 == 0 && flags(m) & 4 != 0 {
            let (mx, mz) = (m.r32(MOVE), m.r32(MOVE + 8));
            placed(m, o, mx, y(m) as u32, mz, mv);
        } else {
            let (x, yy, z) = (m.r32(o + 7), y(m) as u32, m.r32(o + 0xF));
            placed(m, o, x, yy, z, mv);
        }
        set_flags(m, flags(m) & 0xFFFB);
    }
    flags(m) as i16 as i32 as u32
}

/// 2257C(o, mv): a creature's move with collisions: the broad phase; with
/// nothing near it indoors it isn't moved (0); outdoors with nothing near
/// it is put at the terrain's height (0); else its fall step (23FA5), and
/// a wall met on a move that changes the position is slid along once
/// (1 when the slide hits again or when there's no wall's record).
pub fn creature_move(m: &mut Machine, h: &mut impl CollideHooks, o: u32, mv: u32) -> Option<u32> {
    let r = m.guard(|m| {
        let wall = m.r32(WALL_OBJ);
        let stood = m.r32(STOOD_ON);
        broad_about(m, h, o, mv);
        if ended(m) || m.faulted() {
            return 0;
        }
        let was = flags(m);
        if m.r8(AREA) != 1 && m.r32(LIST_N) == 0 {
            return 0;
        }
        if m.r32(LIST_N) == 0 && m.r8(AREA) == 1 {
            let f = height(m, m.r32(o + 7), m.r32(o + 0xF));
            m.w32(FLOOR, f);
            placed(m, o, mv_at(m, mv, 0), f, mv_at(m, mv, 2), mv);
            return 0;
        }
        m.w8(ON_GROUND, 1);
        let r = fall(m, h, o, mv);
        m.w8(STATE_D7, m.r8(STATE_D7) & 0xDF);
        m.w32(WALL_OBJ, wall);
        m.w32(STOOD_ON, stood);
        if r & 10 == 0 || was & 4 == 0 {
            return 0;
        }
        direction(m, o, mv);
        if m.r32(WALL_HIT) == 0 {
            return 1;
        }
        slide_pick(m, o, mv);
        let was = flags(m);
        m.w8(ON_GROUND, 1);
        let r = fall(m, h, o, mv);
        m.w32(WALL_OBJ, wall);
        m.w32(STOOD_ON, stood);
        if r & 10 == 0 || was & 4 == 0 { 0 } else { 1 }
    });
    not_ended(m, r)
}

/// 2257C's slide: like `slide`, but with one face the pick stays 0 and
/// `best` isn't computed.
fn slide_pick(m: &mut Machine, o: u32, mv: u32) {
    let w = m.r32(WALL_HIT);
    let (lx, lz) = (m.r32(LOCALS + 0x10) as i32, m.r32(LOCALS + 0x18) as i32);
    let mut pick: u32 = 0;
    if m.r32(w) as i32 >= 2 {
        let mut best: i32 = 1_000_000;
        let mut i: u32 = 0;
        while (i as i32) < m.r32(w) as i32 {
            let f = w.wrapping_add(i.wrapping_mul(0x1E));
            let v = lx.wrapping_mul(m.r32(f + 0x14) as i32).wrapping_add(lz.wrapping_mul(m.r32(f + 0x1C) as i32));
            if v < best {
                pick = i;
                best = v;
            }
            i = i.wrapping_add(1);
        }
    }
    let f = w.wrapping_add(pick.wrapping_mul(0x1E));
    let (nx, ny, nz) = (m.r32(f + 0x14) as i32, m.r32(f + 0x18) as i32, m.r32(f + 0x1C) as i32);
    let d = |m: &Machine, k: u32, p: u32| mv_at(m, mv, k).wrapping_sub(m.r32(o + p)) as i32;
    let along = nz
        .wrapping_mul(d(m, 2, 0xF))
        .wrapping_add(nx.wrapping_mul(d(m, 0, 7)))
        .wrapping_add(ny.wrapping_mul(d(m, 1, 0xB)));
    let nx2 = d(m, 0, 7).wrapping_sub(along.wrapping_mul(nx) >> 16);
    m.w32(mv, m.r32(o + 7).wrapping_add(nx2 as u32));
    let ny2 = d(m, 1, 0xB).wrapping_sub(along.wrapping_mul(ny) >> 16);
    m.w32(mv + 4, m.r32(o + 0xB).wrapping_add(ny2 as u32));
    let nz2 = d(m, 2, 0xF).wrapping_sub(along.wrapping_mul(nz) >> 16);
    m.w32(mv + 8, m.r32(o + 0xF).wrapping_add(nz2 as u32));
}

/// 234EB(o, mv): the walking mover's move (the player's): the broad
/// phase; with nothing near it indoors (and not levitating) nothing is
/// done (10h); else its step (2294E), carried by a moving thing it stands
/// on or bumps (657B2, then stepped again), the things it touched marked
/// on the automap (28E24); a wall met on a move that changes the
/// position is slid along (the slide's slant noted at [195F5A], 9DEAC)
/// and stepped again. 0, 1 or the flags.
pub fn walk_move(m: &mut Machine, h: &mut impl CollideHooks, o: u32, mv: u32) -> Option<u32> {
    let r = m.guard(|m| {
        m.w32(WALL_OBJ, 0);
        m.w32(STOOD_ON, 0);
        m.w16(SLIDE, 10000);
        m.w32(WALL_FACE, 0);
        m.w32(FLOOR_FACE, 0);
        broad_about(m, h, o, mv);
        if ended(m) || m.faulted() {
            return 0;
        }
        let was = flags(m);
        if m.r8(m.r32(PLAYER) + 0x89) & 8 == 0 && m.r32(LIST_N) == 0 && m.r8(AREA) != 1 {
            m.w16(FLAGS, 0x10);
            return 0x10;
        }
        m.w8(ON_GROUND, 1);
        let mut r = step(m, h, o, mv);
        m.w8(STATE_D7, m.r8(STATE_D7) & 0xDF);
        if m.r8(ON_GROUND) != 0 && m.r8(SWIM) != 0 {
            m.w8(SWIM, 0);
        }
        for at in [STOOD_ON, WALL_OBJ] {
            let t = m.r32(at);
            if t == 0 {
                continue;
            }
            let Some(p) = crate::links::movement(m, t) else {
                return 0;
            };
            if p != 0 && (at == WALL_OBJ || m.r16(p) != 0 || m.r16(p + 4) != 0) {
                add(m, mv, m.r16(p) as i16 as i32 as u32);
                add(m, mv + 4, m.r16(p + 2) as i16 as i32 as u32);
                add(m, mv + 8, m.r16(p + 4) as i16 as i32 as u32);
                or_flag(m, 4);
                r = step(m, h, o, mv);
            }
        }
        if m.r32(STOOD_ON) != 0 {
            let t = m.r32(STOOD_ON);
            crate::keep::mark_one(m, t);
        }
        if m.r32(WALL_OBJ) != 0 {
            let t = m.r32(WALL_OBJ);
            crate::keep::mark_one(m, t);
        }
        if r & 2 != 0 {
            m.w16(SLIDE, 0);
        }
        if o == m.r32(CAMERA) && m.r8(STATE_DB) & 0x20 != 0 {
            return 0;
        }
        if r & 10 == 0 || was & 4 == 0 {
            return 0;
        }
        direction(m, o, mv);
        if m.r32(WALL_HIT) == 0 {
            return 1;
        }
        let (px, py, pz, best) = slide(m, o, mv);
        // 9DEAC: abs
        m.w16(SLIDE, (best as i32 >> 16).wrapping_abs() as u16);
        let was = flags(m);
        if px == 0 && py == 0 && pz == 0 {
            return was as i16 as i32 as u32;
        }
        m.w32(WALL_FACE, 0);
        m.w32(FLOOR_FACE, 0);
        m.w8(ON_GROUND, 1);
        let r = step(m, h, o, mv);
        m.w8(STATE_D7, m.r8(STATE_D7) & 0xDF);
        if m.r8(ON_GROUND) != 0 && m.r8(SWIM) != 0 {
            m.w8(SWIM, 0);
        }
        if m.r32(STOOD_ON) != 0 {
            let t = m.r32(STOOD_ON);
            crate::keep::mark_one(m, t);
        }
        if m.r32(WALL_OBJ) != 0 {
            let t = m.r32(WALL_OBJ);
            crate::keep::mark_one(m, t);
        }
        if o == m.r32(CAMERA) && m.r8(STATE_DB) & 0x10 != 0 {
            return 0;
        }
        if r & 10 == 0 || was & 4 == 0 { 0 } else { 1 }
    });
    not_ended(m, r)
}

/// 234AE(o): what stands under `o`: its floor's object by the floor visit
/// over the objects about it (21D97, [195CB8] cleared first).
pub fn under(m: &mut Machine, h: &mut impl CollideHooks, o: u32) -> Option<u32> {
    let r = m.guard(|m| {
        m.w32(STOOD_ON, 0);
        about(m, h, o, Visit::Floor);
        m.r32(STOOD_ON)
    });
    not_ended(m, r)
}

/// 23C72(a, b): a clear line of sight between objects `a` and `b` (their
/// points 28h higher): the sight visit over the objects about `a`, with
/// [195CD0] the search 8E5C4 meanwhile and 8E4A8 after. 1 when clear.
pub fn sight(m: &mut Machine, h: &mut impl CollideHooks, a: u32, b: u32) -> Option<u32> {
    let r = m.guard(|m| {
        m.w8(SEEN, 0);
        copy3(m, SEG_A, a + 7, 0x39B);
        copy3(m, SEG_B, b + 7, 0x39C);
        add(m, SEG_A + 4, 0xFFFF_FFD8);
        add(m, SEG_B + 4, 0xFFFF_FFD8);
        m.w32(WALKER, SEARCH_OPEN);
        about(m, h, a, Visit::Sight);
        m.w32(WALKER, PRE_ORDER_OPEN);
        (m.r8(SEEN) ^ 1) as i8 as i32 as u32
    });
    not_ended(m, r)
}

/// 2455D(o): the floor under `o` over the whole world (the segment 14h
/// above it to 28h below, the floor visit on the world's children,
/// post-order), from 100000 down: its height.
pub fn floor_under(m: &mut Machine, h: &mut impl CollideHooks, o: u32) -> Option<u32> {
    let r = m.guard(|m| {
        copy3(m, SEG_A, o + 7, 0x477);
        copy3(m, SEG_B, o + 7, 0x478);
        add(m, SEG_A + 4, 0xFFFF_FFEC);
        add(m, SEG_B + 4, 0x28);
        m.w32(FLOOR, 100_000);
        let first = m.r32(m.r32(WORLD) + 0x3F);
        post_order(m, first, &mut |m, c| {
            visit(m, h, Visit::Floor, c);
            0
        });
        m.r32(FLOOR)
    });
    not_ended(m, r)
}

