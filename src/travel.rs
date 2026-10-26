//! travel.c: fast-travel rules - how long a journey takes and what it
//! costs, and finding the places to travel to.
//!
//! World positions are 32-bit, 8000h units to a map pixel. A journey
//! walks the Bresenham line between the two pixels and adds each pixel's
//! cost (minutes); options are the bits of the word at 178A0E:
//!   bits 0-1  2 = reckless? (halves the time; fatigue is kept)
//!   bit 3     by ship (sea pixels cost 33h; a ship fare is charged)
//!   bit 4     inns (a fee per night)
//!   bit 5     cautious (each pixel's cost x 300/256)
//! Transport speed [1AA69C]: 100h on foot, 0C0h with a cart, 80h with a
//! horse (item group 17h kind 0 / 1 in the player's inventory).
//! Locations: [196A28] of them; 11h-byte records at [196A9C] (+4 x and
//! +8 z in world units, masked to 25 and 24 bits; +7 bit 40h known, 80h
//! hidden) and 20h-byte names at [196A7C] (+4, after an optional "the ").

use crate::object::post_order;
use crate::cstring::{memcpy_at, stricmp, strlen, strnicmp};
use crate::guild::{membership, membership_bits};
use crate::heap::{alloc, release};
use crate::machine::Machine;
use crate::time::{TimeHooks, pass_minutes};

pub const OPTIONS: u32 = 0x17_8A0E;
pub const SPEED: u32 = 0x1A_A69C;
/// Transport bits: 1 cart, 2 horse.
pub const TRANSPORT: u32 = 0x19_0D16;
/// Sea pixels on the last journey.
pub const SEA_PIXELS: u32 = 0x1A_A674;
/// Nonzero while over water.
pub const AT_SEA: u32 = 0x19_6285;
/// The journey's duration (minutes), destination x and z.
pub const JOURNEY: u32 = 0x1A_A680;
pub const DEST_X: u32 = 0x1A_A678;
pub const DEST_Z: u32 = 0x1A_A67C;
/// Selected location (index; -1 none) and its flag byte.
pub const SELECTED: u32 = 0x18_89BD;
pub const PLAYER: u32 = 0x19_5BE0;
pub const PLAYER_OBJECT: u32 = 0x19_5AA0;
/// The player's position record: +7 x, +0Fh z.
pub const POSITION: u32 = 0x19_5AA4;
pub const CLASS: u32 = 0x19_5BEC;
pub const LOCATION_COUNT: u32 = 0x19_6A28;
pub const LOCATIONS: u32 = 0x19_6A9C;
pub const LOCATION_NAMES: u32 = 0x19_6A7C;
/// Bit 8: every location is known (the map cheat).
pub const MAP_FLAGS: u32 = 0x19_5AE8;
/// Terrain penalty per terrain kind (dwords).
const TERRAIN_PENALTY: u32 = 0x18_89C5;
const THE: u32 = 0x17_748E;
const FILE: u32 = 0x17_743D;
/// Nonzero: keep a copy of the screen [143550] while travelling.
const KEEP_SCREEN: u32 = 0x1A_A698;
const SCREEN: u32 = 0x14_3550;
const SCREEN_COPY: u32 = 0x1A_A690;
const FREED: u32 = 0x9797_9797;

/// Routines outside travel.c (TimeHooks: time passing's, the journey
/// running time.rs's 4AB2F for real).
pub trait TravelHooks: TimeHooks {
    /// 20057: terrain kind at a world position.
    fn terrain(&mut self, m: &mut Machine, x: u32, z: u32) -> u32;
    /// 2001F: terrain under the player (result unused here).
    fn terrain_here(&mut self, m: &mut Machine);
}

/// Signed division by 2^k, truncating (the original's sar/shl/sbb/sar).
fn div2k(v: i32, k: u32) -> i32 {
    v / (1 << k)
}

fn opts(m: &Machine) -> u32 {
    m.r16(OPTIONS) as u32
}

/// 9D304: a horse (group 17h kind 1) or a cart (kind 0) sets the speed.
pub fn note_transport(m: &mut Machine, obj: u32) {
    if m.r8(obj) != 2 {
        return;
    }
    let block = obj + 0x47;
    if m.r16(block + 0x20) == 0x17 && m.r16(block + 0x22) == 1 {
        m.w8(TRANSPORT, m.r8(TRANSPORT) | 2);
        m.w32(SPEED, 0x80);
    }
    if m.r16(block + 0x20) == 0x17 && m.r16(block + 0x22) == 0 {
        m.w8(TRANSPORT, m.r8(TRANSPORT) | 1);
        m.w32(SPEED, 0xC0);
    }
}

/// 9D39E: the speed of the player's best transport (the last one in the
/// inventory walk wins).
pub fn find_transport(m: &mut Machine) {
    m.w32(SPEED, 0x100);
    let first = m.r32(m.r32(PLAYER_OBJECT) + 0x3F);
    post_order(m, first, &mut |m, o| {
        note_transport(m, o);
        0
    });
}

/// 9D242: minutes to cross map pixel (x, z).
pub fn pixel_cost(m: &mut Machine, h: &mut impl TravelHooks, x: u32, z: u32) -> u32 {
    let kind = h.terrain(m, (x << 15).wrapping_add(0x4000), (z << 15).wrapping_add(0x4000));
    let speed = div2k((m.r32(SPEED) as i32).wrapping_mul(0x66), 8);
    if m.r8(AT_SEA) != 0 {
        m.w32(SEA_PIXELS, m.r32(SEA_PIXELS).wrapping_add(1));
        let own_ship = m.r32(m.r32(PLAYER) + 0x78) != 0;
        return if opts(m) & 8 != 0 || own_ship { 0x33 } else { 0xFF };
    }
    let penalty = m.r32(TERRAIN_PENALTY.wrapping_add(kind.wrapping_mul(4))) as i32;
    let factor = 0x200i32.wrapping_sub(penalty);
    div2k(factor.wrapping_mul(speed), 8) as u32
}

/// 9D515: centre the travel map's magnifier on the mouse.
pub fn place_magnifier(m: &mut Machine) {
    m.w8(0x19_0CE8, m.r8(0x19_0CE8) ^ 1);
    let mut x = (m.r16(0x12_AC04).wrapping_sub(0x28)) as i16;
    let mut y = (m.r16(0x12_AC06).wrapping_sub(0x20)) as i16;
    if x < 0 {
        x = 0;
    }
    if y < 0 {
        y = 0;
    }
    if x as i32 + 0x50 > 0x13F {
        x = 0xEF;
    }
    if y as i32 + 0x28 > 0x94 {
        y = 0x6C;
    }
    m.w16(0x19_0D64, x as u16);
    m.w16(0x19_0D66, y as u16);
}

/// 9CEC4: minutes from world position (x0, z0) to (x1, z1). With `go`
/// set (and [1AA6A6] not 'd') the journey is made: time passes and the
/// player arrives rested (unless reckless: then fatigue is as it was).
/// An item of kind 91h shortens the result by (5Fh - its byte)%. None
/// where time passing faults.
#[allow(clippy::too_many_arguments)]
pub fn travel_time(m: &mut Machine, h: &mut impl TravelHooks, x0: u32, z0: u32, x1: u32, z1: u32, go: u32) -> Option<u32> {
    if m.r32(KEEP_SCREEN) != 0 {
        let copy = alloc(m, 0xFA00, FILE, 0x3D8);
        m.w32(SCREEN_COPY, copy);
        let screen = m.r32(SCREEN);
        memcpy_at(m, copy, screen, 0xFA00, FILE, 0x3D9, 4);
    }
    let player = m.r32(PLAYER);
    let fatigue = m.r16(player + 0x9B);
    let (mut x, mut z) = (div2k(x0 as i32, 15), div2k(z0 as i32, 15));
    let (dx, dz) = (div2k(x1 as i32, 15).wrapping_sub(x), div2k(z1 as i32, 15).wrapping_sub(z));
    let (ax, az) = (dx.wrapping_abs(), dz.wrapping_abs());
    let steps = if ax > az { ax } else { az };
    let sx = if dx < 0 { -1 } else { 1 };
    let sz = if dz < 0 { -1 } else { 1 };
    find_transport(m);
    let (mut err, mut total) = (0i32, 0i32);
    m.w32(SEA_PIXELS, 0);
    let mut i = 0;
    while i < steps {
        if steps == ax {
            x = x.wrapping_add(sx);
            err = err.wrapping_add(az);
            if err > ax {
                err = err.wrapping_sub(ax);
                z = z.wrapping_add(sz);
            }
        } else {
            z = z.wrapping_add(sz);
            err = err.wrapping_add(ax);
            if err > az {
                err = err.wrapping_sub(az);
                x = x.wrapping_add(sx);
            }
        }
        let mut cost = pixel_cost(m, h, x as u32, z as u32) as i32;
        if opts(m) & 0x20 != 0 {
            cost = div2k(cost.wrapping_mul(300), 8);
        }
        total = total.wrapping_add(cost);
        i += 1;
    }
    if go != 0 && m.r8(0x1A_A6A6) != 0x64 {
        if m.r8(0x19_0CE8) != 0 {
            place_magnifier(m);
        }
        if opts(m) & 3 == 2 {
            total = div2k(total.wrapping_shl(7), 8);
        }
        pass_minutes(m, h, total as u32)?;
        let player = m.r32(PLAYER);
        if opts(m) & 3 == 2 {
            m.w16(player + 0x9B, fatigue);
        } else {
            let f = m.r16(player + 0x20).wrapping_add(m.r16(player + 0x28)).wrapping_shl(6);
            m.w16(player + 0x9B, f);
            m.w16(player + 0x7C, m.r16(player + 0x7E));
            if m.r16(m.r32(CLASS) + 4) & 8 == 0 {
                m.w16(player + 0x8D, m.r16(player + 0x8F));
            }
        }
    } else {
        h.terrain_here(m);
    }
    if m.r32(KEEP_SCREEN) != 0 {
        let copy = m.r32(SCREEN_COPY);
        if copy != 0 && copy != FREED {
            release(m, copy, FILE, 0x422);
            m.w32(SCREEN_COPY, FREED);
        }
    }
    // 702A0 with guild 91h, which (sign-extended) no guild byte matches:
    // the search finds a membership of faction 0 (kept)
    let item = membership(m, 0x91);
    if item == 0 {
        return Some(total as u32);
    }
    let pct = (0x5Fi32 - m.r8(item) as i32).wrapping_shl(8) / 100;
    Some(div2k(total.wrapping_mul(pct), 8) as u32)
}

/// 9D61E: the journey's gold: 5 a night at inns (plus 5) unless a
/// membership 40h lodges the player, and 25 a day at sea (plus 25) by
/// ship without one's own ship. Days count from the journey's hours.
pub fn journey_fare(m: &mut Machine) -> u32 {
    let hours = (m.r32(JOURNEY) as i32).wrapping_add(0x3B) / 0x3C;
    let sea = m.r32(SEA_PIXELS) as i32;
    let mut fare = 0i32;
    if opts(m) & 0x10 != 0 && membership_bits(m, 0x40) == 0 {
        fare = hours.wrapping_sub(sea) / 24 * 5 + 5;
    }
    if sea != 0 && m.r32(m.r32(PLAYER) + 0x78) == 0 && opts(m) & 8 != 0 && membership_bits(m, 0x40) == 0 {
        fare = fare.wrapping_add((sea / 24 + 1).wrapping_mul(0x19));
    }
    fare as u32
}

/// 9CC3F: the journey to the selected location from where the player
/// stands: destination, duration (halved when reckless); by ship without
/// one's own, if the fare can't be paid the options swap ship for foot
/// (bits 2 and 3 flipped).
pub fn plan_journey(m: &mut Machine, h: &mut impl TravelHooks) {
    let sel = m.r32(SELECTED);
    if sel == 0xFFFF_FFFF {
        return;
    }
    m.w8(0x19_0CE5, 1);
    let rec = m.r32(LOCATIONS).wrapping_add(sel.wrapping_mul(0x11));
    m.w32(DEST_X, m.r32(rec + 4) & 0x1FF_FFFF);
    m.w32(DEST_Z, m.r32(rec + 8) & 0xFF_FFFF);
    let pos = m.r32(POSITION);
    let (x0, z0) = (m.r32(pos + 7), m.r32(pos + 0xF));
    let (x1, z1) = (m.r32(DEST_X), m.r32(DEST_Z));
    // (no journey is made: no time passes, so never None)
    let t = travel_time(m, h, x0, z0, x1, z1, 0).unwrap_or(0);
    m.w32(JOURNEY, t);
    if opts(m) & 3 == 2 {
        m.w32(JOURNEY, div2k((m.r32(JOURNEY) as i32).wrapping_shl(7), 8) as u32);
    }
    if opts(m) & 8 != 0 && m.r32(m.r32(PLAYER) + 0x78) == 0 {
        let fare = journey_fare(m);
        if crate::money::can_afford(m, fare) == 0 {
            m.w8(OPTIONS, m.r8(OPTIONS) ^ 0xC);
        }
    }
}

/// 9CACB: the location named `name` (exactly, ignoring case and a
/// leading "the "), else the first whose name starts with it; only
/// known, unhidden locations unless the whole map is known. -1 if none
/// (and for an empty name).
pub fn find_location(m: &mut Machine, name: u32) -> u32 {
    let len = strlen(m, name);
    if len == 0 {
        return 0xFFFF_FFFF;
    }
    for exact in [true, false] {
        let mut rec = m.r32(LOCATIONS);
        for i in 0..m.r32(LOCATION_COUNT) as i32 {
            let shown = m.r8(MAP_FLAGS) & 8 != 0 || (m.r8(rec + 7) & 0x40 != 0 && m.r8(rec + 7) & 0x80 == 0);
            if shown {
                let mut s = (i as u32).wrapping_shl(5).wrapping_add(m.r32(LOCATION_NAMES)).wrapping_add(4);
                if strnicmp(m, THE, s, 4) == 0 {
                    s = s.wrapping_add(4);
                }
                let hit = if exact { stricmp(m, name, s) == 0 } else { strnicmp(m, name, s, len) == 0 };
                if hit {
                    return i as u32;
                }
            }
            rec = rec.wrapping_add(0x11);
        }
    }
    0xFFFF_FFFF
}

/// 9D986 (travel.c): the journey's "Days left: %ld" over the map - the
/// map's picture [1AA690] copied back over the screen (A1023, line 4EBh),
/// the days (`minutes` / 5A0h) printed into 1903A4 (line 4ECh), drawn at
/// 240, 2 in 91h with a 9Ch shadow (7CA1F) and the frame shown (CDD81(1)),
/// those two by `call`.
pub fn days_left(m: &mut Machine, minutes: u32, call: &mut impl FnMut(&mut Machine, u32, &[u32])) -> Option<()> {
    const FILE: u32 = 0x17_743D;
    const BUF: u32 = 0x19_03A4;
    let (scr, map) = (m.r32(crate::screen::SCREEN), m.r32(0x1A_A690));
    m.guard(|m| memcpy_at(m, scr, map, 0xFA00, FILE, 0x4EB, 4))?;
    crate::heap::mc_site(m, FILE, 0x4EC);
    crate::printf::sprintf_args(m, BUF, 0x17_74A3, &[minutes / 0x5A0])?;
    call(m, 0x7_CA1F, &[BUF, 0xF0, 2, 0x91, 0x9C]);
    call(m, 0xC_DD81, &[1]);
    Some(())
}
