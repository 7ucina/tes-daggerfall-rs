//! The town guards (40B83..40F7F, between the flats code and people.c):
//! sending them on a crime or a bad name, and the countdown that sends
//! them after a warning.
//!
//! The area's people are listed at 199670 ([1996F4] entries, 0 for a
//! gap); a guard among them is a flat whose picture (+1Bh >> 7) is 399.
//! A guard is a kind-12h creature of class 92h made under the camera's
//! parent; the person it replaces is turned into a kind-35h one and
//! moved off out of sight around the camera.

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
    /// 62EF7(camera heading, heading, &out): how far the person is out of
    /// view (600 and more: out of sight).
    fn off_view(&mut self, m: &mut Machine, facing: u32, heading: u32) -> i32;
    /// 77960(guard, 200h, 800h): place a guard; 0 when there is no room.
    fn place_guard(&mut self, m: &mut Machine, guard: u32) -> u32;
    /// 410D7: the person's look for its new kind.
    fn dress(&mut self, m: &mut Machine, person: u32);
    /// CE6E2(angle, radius, x, z): the point at `angle` and `radius`,
    /// written to the dwords at `x` and `z`.
    fn polar(&mut self, m: &mut Machine, angle: u32, radius: u32, x: u32, z: u32);
    /// 14B45B(x, z): the ground's height there.
    fn ground(&mut self, m: &mut Machine, x: u32, z: u32) -> u32;
    /// 4083A(person, x, z): the spot (relative to the world) is free.
    fn free_spot(&mut self, m: &mut Machine, person: u32, x: u32, z: u32) -> u32;
}

/// 40B83: `o` is a guard (picture 399).
pub fn is_guard(m: &Machine, o: u32) -> bool {
    m.r16(o + 0x1B) >> 7 == 399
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
            if h.off_view(m, facing, to) < 600 {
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
