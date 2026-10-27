//! The town guards (40B83..40F7F, between the flats code and people.c):
//! sending them on a crime or a bad name, and the countdown that sends
//! them after a warning.
//!
//! The area's people are listed at 199670 ([1996F4] entries, 0 for a
//! gap); a guard among them is a flat whose picture (+1Bh >> 7) is 399.
//! A guard is a kind-12h creature of class 92h made under the camera's
//! parent; the person it replaces is turned into a kind-35h one and
//! moved off out of sight around the camera.

use crate::attack::turn;
use crate::creature::{CreatureHooks, create};
use crate::machine::Machine;
use crate::object::{create_child, delete_tree, new_id};
use crate::politics::region_faction;
use crate::random::{rand, range, rem0};

/// The camera object (+3 its heading, +7/+0Bh/+0Fh x/y/z, +43h parent).
const CAMERA: u32 = 0x19_5AA4;
const WORLD: u32 = 0x19_5AC4;
const PEOPLE: u32 = 0x19_9670;
const PEOPLE_COUNT: u32 = 0x19_96F4;
const CREATURE_COUNT: u32 = 0x19_5B14;
/// The guards' countdown (minutes of frames to wait; -1 none).
pub const COUNTDOWN: u32 = 0x17_8A14;
/// Why the guards come: bit 1 they are sent at once, bit 0 after a
/// countdown.
pub const REASON: u32 = 0x19_627F;
/// The area kind: 3 (a dungeon) has no guards.
const AREA: u32 = 0x17_89FA;
/// The last object made ([195AA8]).
const MADE: u32 = 0x19_5AA8;

/// What sending the guards reaches outside its rules: the 3D world.
pub trait GuardHooks: CreatureHooks {
    /// C808D(x0, z0, x1, z1): XnGine's heading from the camera to a
    /// person.
    fn heading(&mut self, m: &mut Machine, x0: u32, z0: u32, x1: u32, z1: u32) -> u32;
    /// 77960(guard, 200h, 800h): place a guard; 0 when there is no room.
    fn place_guard(&mut self, m: &mut Machine, guard: u32) -> u32;
    /// 410D7: the person's look for its new kind (`dress`, run for real
    /// unless an implementer answers it).
    fn dress(&mut self, m: &mut Machine, person: u32) {
        dress(m, person);
    }
    /// CE6E2(angle, radius, x, z): the point at `angle` and `radius`,
    /// written to the dwords at `x` and `z`.
    fn polar(&mut self, m: &mut Machine, angle: u32, radius: u32, x: u32, z: u32);
    /// 14B45B(x, z): the ground's height there.
    fn ground(&mut self, m: &mut Machine, x: u32, z: u32) -> u32;
    /// 4083A(person, x, z): the spot (relative to the world) is free
    /// (`free_spot`, run for real unless an implementer answers it).
    fn free_spot(&mut self, m: &mut Machine, person: u32, x: u32, z: u32) -> u32 {
        free_spot(m, self, person, x, z)
    }
}

/// The region's record: +20h/+21h its map's width and height in blocks.
const REGION: u32 = 0x19_5BDC;
/// The town's cell map (a byte per 40h units, [REGION]+20h << 6 to a row).
const CELLS: u32 = 0x19_6DA4;
/// The creature in the way that 23DE0 found last.
const IN_THE_WAY: u32 = 0x19_5C48;
const CREATURES: u32 = 0x19_0504;
/// XnGine's four location ids about the camera, each quarter's offset in
/// the terrain maps, and the map 2021B reads.
const QUARTERS: u32 = 0xC_2893;
const QUARTER_AT: u32 = 0x18_7F30;
const KIND_MAP: u32 = 0xC_28C4;
/// 410D7's tables: the look row of a terrain kind, and the looks (words,
/// 8 to a row: 4 a sex).
const LOOK_ROW: u32 = 0x17_B667;
const LOOKS: u32 = 0x17_B66D;

/// XnGine C2D81(x, z): the location id at a point - ([C23D4] - z) >> 15
/// rows of [C27EDh] plus x >> 15 (both halves noted at C23E4/C23E0).
pub fn location_at(m: &mut Machine, x: u32, z: u32) -> u32 {
    let row = m.r32(0xC_23D4).wrapping_sub(z) >> 15;
    m.w32(0xC_23E4, row);
    let col = x >> 15;
    m.w32(0xC_23E0, col);
    row.wrapping_mul(m.r32(0xC_27ED)).wrapping_add(col)
}

/// 2021B(x, z): the ground's kind (low 6 bits of the terrain map byte)
/// under a point, FFh where no quarter about the camera holds it.
pub fn ground_kind(m: &mut Machine, x: u32, z: u32) -> u8 {
    let id = location_at(m, x, z);
    let mut i = 0;
    while i < 4 && id != m.r32(QUARTERS + 4 * i) {
        i += 1;
    }
    if i == 4 {
        return 0xFF;
    }
    let row = 0x7F - ((z & 0x7FFF) >> 8);
    let at = m.r32(QUARTER_AT + 4 * i).wrapping_add(m.r32(KIND_MAP)).wrapping_add(row << 8).wrapping_add((x & 0x7FFF) >> 8);
    m.r8(at) & 0x3F
}

/// The cell of a point relative to the world: x and z by 40h, z counted
/// from the map's far edge.
fn cell(m: &Machine, x: u32, z: u32) -> (i32, i32) {
    let h = (m.r8(m.r32(REGION) + 0x21) as i32) << 6;
    (x as i32 >> 6, h.wrapping_sub(z as i32 >> 6).wrapping_sub(1))
}

/// 404D9(x, z): the cell and its eight neighbours are empty. The
/// neighbours' rows are a map height apart, where the map's rows are a
/// width apart (kept: the same on square maps).
fn open_cells(m: &Machine, x: u32, z: u32) -> bool {
    let r = m.r32(REGION);
    let (cx, cz) = cell(m, x, z);
    let up = ((m.r8(r + 0x21) as u32) << 6) as i32;
    let w = ((m.r8(r + 0x20) as u32) << 6) as i32;
    let p = m.r32(CELLS).wrapping_add(w.wrapping_mul(cz).wrapping_add(cx) as u32);
    let mut any = 0;
    for row in [0, up.wrapping_neg(), up] {
        let q = p.wrapping_add(row as u32);
        any |= m.r8(q.wrapping_sub(1)) | m.r8(q) | m.r8(q.wrapping_add(1));
    }
    any == 0
}

/// 406DC(person, near): no other of the area's people is nearer the
/// person than `near` (C7FD9).
fn clear_of_people(m: &Machine, person: u32, near: i32) -> bool {
    let (x, z) = (m.r32(person + 7), m.r32(person + 0xF));
    let mut i = 0;
    while i < m.r32(PEOPLE_COUNT) as i32 {
        let q = m.r32(PEOPLE.wrapping_add(4 * i as u32));
        i += 1;
        if q == 0 || q == person {
            continue;
        }
        if (crate::attack::across(x, z, m.r32(q + 7), m.r32(q + 0xF)) as i32) < near {
            return false;
        }
    }
    true
}

/// 23DE0(obj, at): a creature other than `obj` stands at the point `at`
/// (x, y, z): its height 0..64h above and nearer than 32h (C7FD9); it is
/// noted at [195C48]. The camera is written into the list's slot past
/// the last creature first, so it counts too.
fn creature_at(m: &mut Machine, obj: u32, at: u32) -> bool {
    let count = m.r32(CREATURE_COUNT) as i32;
    m.w32(CREATURES.wrapping_add((count as u32).wrapping_mul(4)), m.r32(CAMERA));
    let mut i = 0;
    while i <= m.r32(CREATURE_COUNT) as i32 {
        if m.faulted() {
            return false;
        }
        let c = m.r32(CREATURES.wrapping_add(4 * i as u32));
        i += 1;
        if c == obj {
            continue;
        }
        let dy = m.r32(c + 0xB).wrapping_sub(m.r32(at + 4)) as i32;
        if !(0..=0x64).contains(&dy) {
            continue;
        }
        if (crate::attack::across(m.r32(c + 7), m.r32(c + 0xF), m.r32(at), m.r32(at + 8)) as i32) < 0x32 {
            m.w32(IN_THE_WAY, c);
            return true;
        }
    }
    false
}

/// 40983(x, z): a wall (a cell of 1..63h) lies on the line from the
/// camera's cell to the point's, stepped with f32 increments (x87, 53-bit
/// precision) and chopped (A167C) to cells.
fn hidden(m: &Machine, x: u32, z: u32) -> bool {
    let (tx, tz) = cell(m, x, z);
    let (cam, world) = (m.r32(CAMERA), m.r32(WORLD));
    let (mut cx, mut cz) = cell(m, m.r32(cam + 7).wrapping_sub(m.r32(world + 7)), m.r32(cam + 0xF).wrapping_sub(m.r32(world + 0xF)));
    let (dx, dz) = (tx.wrapping_sub(cx), tz.wrapping_sub(cz));
    let len = if dx.wrapping_abs() > dz.wrapping_abs() { dx.wrapping_abs() } else { dz.wrapping_abs() };
    let sx = (dx as f64 / len as f64) as f32;
    let sz = (dz as f64 / len as f64) as f32;
    let w = ((m.r8(m.r32(REGION) + 0x20) as u32) << 6) as i32;
    let step = |c: i32, s: f32| fist(((c as f32) as f64 + s as f64) as f32 as f64);
    let mut i = 0;
    while len.wrapping_add(1) > i {
        if m.faulted() {
            return false;
        }
        let v = m.r8(m.r32(CELLS).wrapping_add(w.wrapping_mul(cz).wrapping_add(cx) as u32));
        if v != 0 && v < 0x64 {
            return true;
        }
        cx = step(cx, sx);
        cz = step(cz, sz);
        i += 1;
    }
    false
}

/// frndint chopped then fistp: out of range or NaN is the integer
/// indefinite.
fn fist(v: f64) -> i32 {
    let t = v.trunc();
    if (-2147483648.0..2147483648.0).contains(&t) { t as i32 } else { i32::MIN }
}

/// 40794(x, z): the point (absolute) is open ground a person may walk
/// to: on the ground about the camera (2021B not 0), on the map (relative
/// to the world, signed) and its cells empty (404D9).
fn walkable(m: &mut Machine, x: u32, z: u32) -> bool {
    if ground_kind(m, x, z) == 0 {
        return false;
    }
    let world = m.r32(WORLD);
    let (x, z) = (x.wrapping_sub(m.r32(world + 7)), z.wrapping_sub(m.r32(world + 0xF)));
    if (x as i32) < 0 || (z as i32) < 0 {
        return false;
    }
    let r = m.r32(REGION);
    if (x as i32) < (m.r8(r + 0x20) as i32) << 12 && (z as i32) < (m.r8(r + 0x21) as i32) << 12 {
        open_cells(m, x, z)
    } else {
        false
    }
}

/// The steps a person takes along each quarter of the compass (the
/// heading >> 9): x and z words.
const STEPS: u32 = 0x17_B657;
/// The four headings a person stuck on a wall picks from.
const HEADINGS: u32 = 0x17_B64F;
/// The picture turn for a person seen from the side (heading class 5..7).
const SIDE_LOOK: u32 = 0x17_B62F;
/// How many of the area's people walk about this frame.
const WALKING: u32 = 0x19_96EC;

/// 3FDD2(person, distance): a person of the area walks about. Near the
/// camera (`distance` under C0h) with no creatures about, the weapon
/// sheathed, [19628E] clear, fewer than 3 walking already, the person
/// not held (+19h bit 15) and the player's +43h byte under 9, it stands
/// and faces the player (look 5; picture 18Fh moved by 10) - counted, 1.
/// Else it walks: the low byte of its look (+1Bh) kept to bit 7, then
/// each try: a step of (4Bh + 100 a retry) << 8 x the frame's ticks
/// ([195AB0]) / 1000 along its heading (CE6E2). Near a cell's middle
/// (both |coordinate & 3Fh - 20h| under 8) a roll (low byte not 0) asks
/// whether the next cell along the heading is walkable (40794), else it
/// is; a stuck person picks one of four headings and turns a quarter at
/// a time (the step at 4B00h x ticks / 1000) until one is - more than 9
/// turns put its heading back and give 0. The step's fractions carried in
/// +2Bh (x's low byte, z's next) are added and it moves by the step / 256
/// (signed), set to its cell's middle across the way it walks. Its look
/// turns by how its heading (+80h) sits from the camera's bearing to it
/// (C808D; past 4 in eighths, +16h bit 6 and the side table), it stands
/// on the ground (14B45B); with nobody within 40h (406DC) it is done,
/// else it turns a quarter and tries again (eight tries). 1. CE6E2's
/// point goes to the two dwords at `step` (x, then z: the original's
/// locals at EBP-44h/-40h).
pub fn wander(m: &mut Machine, h: &mut (impl GuardHooks + ?Sized), p: u32, distance: u32, step: u32) -> u32 {
    let mut tries = 0u32;
    let mut reach: i32 = 0x4B;
    if m.r32(CREATURE_COUNT) == 0
        && (distance as i32) < 0xC0
        && m.r8(0x19_40D6) & 0x40 == 0
        && m.r8(0x19_628E) == 0
        && (m.r32(WALKING) as i32) < 3
        && m.r16(p + 0x19) & 0x8000 == 0
        && m.r8(m.r32(0x19_5BE0) + 0x43) < 9
    {
        m.w32(WALKING, m.r32(WALKING).wrapping_add(1));
        m.w16(p + 0x1B, (m.r16(p + 0x1B) & 0xFF80).wrapping_add(5));
        if (m.r16(p + 0x1B) as u32) >> 7 == 0x18F {
            m.w16(p + 0x1B, m.r16(p + 0x1B).wrapping_add(10));
        }
        return 1;
    }
    m.w8(p + 0x1B, m.r8(p + 0x1B) & 0x80);
    let heading = |m: &Machine| m.r16(p + 3) as i16 as i32;
    let turned = |m: &mut Machine| {
        let v = (heading(m) + 0x200) % 0x800;
        m.w16(p + 3, v as u16);
    };
    let ahead = |m: &mut Machine| -> bool {
        let q = ((heading(m) >> 9) * 4) as u32;
        let x = m.r32(p + 7).wrapping_add(m.r16(STEPS.wrapping_add(q)) as i16 as i32 as u32);
        let z = (m.r16(STEPS.wrapping_add(q) + 2) as i16 as i32 as u32).wrapping_add(m.r32(p + 0xF));
        walkable(m, x, z)
    };
    let (sx, sz) = (step, step.wrapping_add(4));
    loop {
        if m.faulted() {
            return 0;
        }
        let ticks = m.r32(0x19_5AB0) as i32;
        let radius = (reach << 8).wrapping_mul(ticks) / 1000;
        h.polar(m, heading(m) as u32, radius as u32, sx, sz);
        let ax = ((m.r32(p + 7) & 0x3F) as i32 - 0x20).wrapping_abs();
        let az = ((m.r32(p + 0xF) & 0x3F) as i32 - 0x20).wrapping_abs();
        let mut open = if ax < 8 && az < 8 {
            if crate::random::rand(m) & 0xFF == 0 { false } else { ahead(m) }
        } else {
            true
        };
        let mut turns = 0i32;
        let was = heading(m);
        if !open {
            let k = crate::random::rand(m) as i32 % 4;
            m.w16(p + 3, m.r16(HEADINGS.wrapping_add((k * 2) as u32)));
        }
        while !open {
            turned(m);
            let r = (ticks.wrapping_mul(0x4B00)) / 1000;
            h.polar(m, heading(m) as u32, r as u32, sx, sz);
            open = ahead(m);
            let old = turns;
            turns += 1;
            if old > 8 {
                m.w16(p + 3, was as u16);
                return 0;
            }
            if m.faulted() {
                return 0;
            }
        }
        let carry = m.r32(p + 0x2B);
        let x = m.r32(sx).wrapping_add(carry & 0xFF);
        let z = m.r32(sz).wrapping_add((carry & 0xFF00) >> 8);
        m.w32(p + 7, m.r32(p + 7).wrapping_add(((x as i32) / 256) as u32));
        m.w32(p + 0xF, m.r32(p + 0xF).wrapping_add(((z as i32) / 256) as u32));
        m.w32(p + 0x2B, x & 0xFF);
        m.w32(p + 0x2B, m.r32(p + 0x2B) | (z & 0xFF) << 8);
        if heading(m) == 0x400 || m.r16(p + 3) == 0 {
            m.w32(p + 7, (m.r32(p + 7) & 0xFFFF_FFC0).wrapping_add(0x20));
        } else {
            m.w32(p + 0xF, (m.r32(p + 0xF) & 0xFFFF_FFC0).wrapping_add(0x20));
        }
        let cam = m.r32(CAMERA);
        let bearing = h.heading(m, m.r32(p + 7), m.r32(p + 0xF), m.r32(cam + 7), m.r32(cam + 0xF));
        let facing = (heading(m) as u32).wrapping_add(0x80) & 0x7FF;
        let mut look = (facing.wrapping_sub(bearing) & 0x7FF) >> 8;
        if look as i32 > 4 {
            m.w8(p + 0x16, m.r8(p + 0x16) | 0x40);
            look = m.r8(SIDE_LOOK.wrapping_add(look)) as u32;
        } else {
            m.w8(p + 0x16, m.r8(p + 0x16) & 0xBF);
        }
        let y = h.ground(m, m.r32(p + 7), m.r32(p + 0xF));
        m.w32(p + 0xB, y);
        m.w16(p + 0x1B, m.r16(p + 0x1B).wrapping_add(look as u16));
        if clear_of_people(m, p, 0x40) {
            return 1;
        }
        turned(m);
        tries += 1;
        if tries >= 8 {
            return 1;
        }
        reach += 100;
        m.w16(p + 0x1B, m.r16(p + 0x1B).wrapping_sub(look as u16));
    }
}

/// 4083A(person, x, z): a spot (relative to the world) a person may be
/// moved to: on the map, on the ground about the camera (2021B not 0), its
/// cells empty, no other person within 40h, no creature on it - and out
/// of the camera's sight: turned more than 190h from the camera's heading
/// (C808D, 62EF7), or hidden behind a wall (40983).
pub fn free_spot(m: &mut Machine, h: &mut (impl GuardHooks + ?Sized), person: u32, x: u32, z: u32) -> u32 {
    if (x as i32) < 0 || (z as i32) < 0 {
        return 0;
    }
    let r = m.r32(REGION);
    if ((m.r8(r + 0x20) as i32) << 12) <= x as i32 || ((m.r8(r + 0x21) as i32) << 12) <= z as i32 {
        return 0;
    }
    let world = m.r32(WORLD);
    let (gx, gz) = (x.wrapping_add(m.r32(world + 7)), z.wrapping_add(m.r32(world + 0xF)));
    if ground_kind(m, gx, gz) == 0 || !open_cells(m, x, z) || !clear_of_people(m, person, 0x40) {
        return 0;
    }
    if creature_at(m, person, person + 7) {
        return 0;
    }
    let cam = m.r32(CAMERA);
    let to = h.heading(m, m.r32(cam + 7), m.r32(cam + 0xF), m.r32(person + 7), m.r32(person + 0xF));
    let facing = m.r16(m.r32(CAMERA) + 3) as i16 as i32 as u32;
    let mut side = 0;
    if turn(facing, to, &mut side) as i32 > 0x190 {
        return 1;
    }
    hidden(m, x, z) as u32
}

/// 410D7: a person's look for its new kind. One in 32 (a roll's low five
/// bits 0) gets picture 18Fh, flag +16h bit 6 cleared; else the look of
/// the climate's terrain kind (1FFF1) for a random sex (flags +15h bit
/// 14, +49h bit 4) and one of four.
pub fn dress(m: &mut Machine, p: u32) {
    let kind = crate::map::climate_kind(m);
    let sex = rand(m) & 1;
    if rand(m) & 0x1F == 0 {
        m.w16(p + 0x1B, 0xC780);
        m.w8(p + 0x16, m.r8(p + 0x16) & 0xBF);
        return;
    }
    let row = (m.r8(LOOK_ROW.wrapping_add(kind)) as u32) << 4;
    let at = row.wrapping_add(sex << 3).wrapping_add((rand(m) & 3) * 2);
    m.w16(p + 0x1B, (m.r16(LOOKS.wrapping_add(at)) as u32).wrapping_shl(7) as u16);
    m.w16(p + 0x15, m.r16(p + 0x15) | if sex != 0 { 0x4000 } else { 0 });
    m.w8(p + 0x49, m.r8(p + 0x49) | if sex != 0 { 0x10 } else { 0 });
}

/// 40B83: `o` is a guard (picture 399).
pub fn is_guard(m: &Machine, o: u32) -> bool {
    m.r16(o + 0x1B) >> 7 == 399
}

/// 41347: who of the area's people sees the camera: bit 0 a person that
/// is no guard, bit 1 a guard, each by its line of sight (`sight`, 23C72
/// with the person and the camera; its answer is or-ed in as it comes,
/// doubled for a guard). The low byte is kept in [19627F]. A dungeon
/// (area 3) has nobody: 0, and [19627F] left alone. None where the
/// original faults (a person past memory: no line of sight is asked
/// after it).
pub fn seen(m: &mut Machine, sight: &mut impl FnMut(&mut Machine, u32, u32) -> u32) -> Option<u32> {
    if m.r8(AREA) == 3 {
        return Some(0);
    }
    let mut r = 0u32;
    let mut i = 0i32;
    while i < m.r32(PEOPLE_COUNT) as i32 {
        let p = m.r32(PEOPLE.wrapping_add((i as u32).wrapping_mul(4)));
        if p != 0 {
            let guard = is_guard(m, p);
            let cam = m.r32(CAMERA);
            if m.faulted() {
                return None;
            }
            let v = sight(m, p, cam);
            r |= if guard { v.wrapping_mul(2) } else { v };
        }
        i = i.wrapping_add(1);
    }
    m.w8(REASON, r as u8);
    Some(r)
}

/// 40E9D: a guard (a 293h-byte kind-12h object under the camera's
/// parent, flag +15h bit 0, a fresh id of the world's kind, creature
/// 92h, +270h from [17B6CD]) standing where `at` stands, or (`at` 0)
/// placed by 77960 - deleted again when there is no room. Made with more
/// than 10 creatures about, it is deleted at once and [195AA8] is left.
pub fn make_guard(m: &mut Machine, h: &mut impl GuardHooks, at: u32) -> Option<()> {
    let parent = m.r32(m.r32(CAMERA) + 0x43);
    let g = create_child(m, parent, 0, 0x293)?;
    if m.r32(CREATURE_COUNT) as i32 > 10 {
        delete_tree(m, g)?;
        return Some(());
    }
    m.w8(g, 0x12);
    m.w8(g + 0x15, m.r8(g + 0x15) | 1);
    let id = new_id(m, m.r32(m.r32(WORLD) + 0x1F) >> 16);
    m.w32(g + 0x1F, id);
    create(m, h, g, 0x92, 0)?;
    m.w8(g + 0x270, m.r8(0x17_B6CD));
    let mut made = g;
    if at != 0 {
        for k in [7, 0xB, 0xF] {
            m.w32(g + k, m.r32(at + k));
        }
    } else if h.place_guard(m, g) == 0 {
        delete_tree(m, g)?;
        made = 0;
    }
    m.w32(MADE, made);
    Some(())
}

/// 401F1: the person `p` steps aside for a guard: kind 35h (flag +15h
/// bit 0), a random look (+17h: rand() mod the region's count at
/// [195BDC] +29h), a fresh id, +19h/+1Dh cleared, block +0 the region's
/// faction of type 0Fh (its +21h), dressed (410D7), and moved to a free
/// spot at 400h (600h when [CEA24] >> 8 is above 600h) from the camera in
/// a random direction - eleven tries, then the origin.
pub fn step_aside(m: &mut Machine, h: &mut impl GuardHooks, p: u32) -> Option<()> {
    m.w8(p, 0x35);
    m.w8(p + 0x15, m.r8(p + 0x15) | 1);
    let looks = m.r16(m.r32(0x19_5BDC) + 0x29) as i32;
    let r = rand(m) as i32;
    m.w16(p + 0x17, rem0(r, looks) as u16);
    let id = new_id(m, m.r32(m.r32(WORLD) + 0x1F) >> 16);
    m.w32(p + 0x1F, id);
    m.w16(p + 0x1D, 0);
    m.w16(p + 0x19, 0);
    let f = region_faction(m, m.r8(0x19_6268) as u32, 0xF)?;
    m.w16(p + 0x47, m.r16(f + 0x21));
    h.dress(m, p);
    let radius = if (m.r32(0xC_EA24) as i32 >> 8) > 0x600 { 0x600 } else { 0x400 };
    let mut tries = 0;
    loop {
        let angle = range(m, 0, 0x7FF)? as u32;
        h.polar(m, angle, radius, p + 7, p + 0xF);
        let cam = m.r32(CAMERA);
        m.w32(p + 7, m.r32(p + 7).wrapping_add(m.r32(cam + 7)));
        m.w32(p + 0xF, m.r32(p + 0xF).wrapping_add(m.r32(cam + 0xF)));
        let y = h.ground(m, m.r32(p + 7), m.r32(p + 0xF));
        m.w32(p + 0xB, y);
        let world = m.r32(WORLD);
        let (dx, dz) = (m.r32(p + 7).wrapping_sub(m.r32(world + 7)), m.r32(p + 0xF).wrapping_sub(m.r32(world + 0xF)));
        if h.free_spot(m, p, dx, dz) != 0 {
            break;
        }
        let old = tries;
        tries += 1;
        if old >= 10 {
            break;
        }
    }
    if tries == 11 {
        for k in [0xF, 0xB, 7] {
            m.w32(p + k, 0);
        }
    }
    Some(())
}

/// 40C87: send the guards (not in a dungeon, nor with more than 10
/// creatures about). `now` 0: with [19627F] bit 1 every guard among the
/// area's people is replaced by a real one (40E9D at its spot, 401F1);
/// else with bit 0 the countdown [178A14] starts at range(5, 10) times
/// [12AA04]. `now` set: every person out of sight of the camera (62EF7
/// at least 600) on a 1-in-4 roll (rand() & 3 == 0), and every guard
/// whether seen or not, is replaced so; if none was, range(2, 5) guards
/// are placed by 77960.
pub fn send(m: &mut Machine, h: &mut impl GuardHooks, now: u32) -> Option<()> {
    if m.r8(AREA) == 3 || m.r32(CREATURE_COUNT) as i32 > 10 {
        return Some(());
    }
    let person = |m: &Machine, i: i32| m.r32(PEOPLE.wrapping_add(4 * i as u32));
    if now == 0 {
        if m.r8(REASON) & 2 != 0 {
            let mut i = 0;
            while i < m.r32(PEOPLE_COUNT) as i32 {
                let p = person(m, i);
                if p != 0 && is_guard(m, p) {
                    make_guard(m, h, p)?;
                    step_aside(m, h, p)?;
                }
                i += 1;
            }
        } else if m.r8(REASON) & 1 != 0 {
            let n = range(m, 5, 10)?;
            m.w32(COUNTDOWN, (n as u32).wrapping_mul(m.r32(0x12_AA04)));
        }
        return Some(());
    }
    let mut sent = 0;
    let mut i = 0;
    while i < m.r32(PEOPLE_COUNT) as i32 {
        let p = person(m, i);
        i += 1;
        if p == 0 {
            continue;
        }
        if !is_guard(m, p) {
            let cam = m.r32(CAMERA);
            let to = h.heading(m, m.r32(cam + 7), m.r32(cam + 0xF), m.r32(p + 7), m.r32(p + 0xF));
            let facing = m.r16(m.r32(CAMERA) + 3) as i16 as i32 as u32;
            // 62EF7: how far the person is out of view (600 and more: out
            // of sight); its side goes to a local
            let mut side = 0;
            if (turn(facing, to, &mut side) as i32) < 600 {
                continue;
            }
        }
        if rand(m) & 3 == 0 || is_guard(m, p) {
            sent += 1;
            make_guard(m, h, p)?;
            step_aside(m, h, p)?;
        }
    }
    if sent == 0 {
        let n = range(m, 2, 5)?;
        for _ in 0..n {
            make_guard(m, h, 0)?;
        }
    }
    Some(())
}

/// 40F7F (each frame): the countdown runs down while not negative; at 0
/// it goes to -1 and the guards are sent (40C87(1)).
pub fn countdown(m: &mut Machine, h: &mut impl GuardHooks) -> Option<()> {
    let t = m.r32(COUNTDOWN) as i32;
    if t < 0 {
        return Some(());
    }
    m.w32(COUNTDOWN, t.wrapping_sub(1) as u32);
    if t > 0 {
        return Some(());
    }
    send(m, h, 1)
}
