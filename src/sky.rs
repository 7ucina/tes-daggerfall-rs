//! sky.c: the sky behind the 3D view (3478D, main's frame calls it before
//! the view) and the rain and snow over it (3533F, after the view).
//!
//! 3478D, by the area kind [1789FA]:
//! - 3, a dungeon: the light [136911] eases toward the block's own
//!   (9A915 the block under the camera, objcode.rs; 8DD46 the camera
//!   moved into it, object.rs).
//! - 2, inside a building: the light from the time of day.
//! - otherwise outdoors: the time of day's palette entry FFh (359B4 when
//!   kind 1), the horizon's screen row (a point 3000 ahead through the
//!   heading-only view, 1376C8), the sun's direction (35129 into
//!   1985C8), the light, then by day the day sky (35476 loads the
//!   climate's and season's SKYnn.DAT picture when it changes, 356EF
//!   copies it behind the view) or by night the night sky (35B3A,
//!   NIGHTSKY.COL and the climate's night picture with stars, 35A7F,
//!   35CE5). Then, unless it is a cloudy night, the sun's and the moon's
//!   pictures [198500]/[198504] are placed where their directions
//!   (1985B4, 1985A8) land on the screen, and the view is turned by the
//!   time of day and season for what follows.
//!
//! The sky is drawn into the work buffer [147954] (512-wide rows of the
//! sky picture, 320 of them a row) and copied to the screen [143550]
//! for the view's rows (199 with [195BF8] bit 0, else the view's height).
//!
//! Still by address (through `PictureHooks::call`): the palette to the DAC CD33A (from index EDX, EBX entries of three bytes
//! at EAX, each shifted to six bits), and 3533F's snow C9A89 and rain
//! C9CB9 (XnGine).
//!
//! harness/gen_sky.py / tests/sky.rs compare it with the original.

use crate::archive::ArchiveHooks;
use crate::cstring::{memcpy_at, memset_at};
use crate::machine::Machine;
use crate::picture::PictureHooks;
use crate::random::{rand, range, srand};

/// What the sky reaches by address (PictureHooks::call) and the file
/// loads' fatal box.
pub trait SkyHooks: PictureHooks + ArchiveHooks {}

impl<T: PictureHooks + ArchiveHooks> SkyHooks for T {}

/// sky.c's name for the memory checker.
const SKY_C: u32 = 0x17_0A86;
/// "SKY%02d.DAT" (35476) and the night pictures' name (35A7F).
const FMT_DAY: u32 = 0x17_0A8C;
const NIGHTSKY_COL: u32 = 0x17_0A98;
const FMT_NIGHT: u32 = 0x17_0AA5;
/// Where the names are made.
const NAME: u32 = 0x19_03A4;

/// Nonzero: a 3D view to draw a sky behind.
const VIEW_ON: u32 = 0x18_7CA8;
/// The area kind (3 a dungeon, 2 inside, else outdoors).
const AREA: u32 = 0x17_89FA;
/// Minutes since the epoch.
const MINUTES: u32 = 0x19_5BF4;
/// Daylight (1 by day, 0 by night).
const DAY: u32 = 0x19_9808;
/// The light level (8.8).
const LIGHT: u32 = 0x13_6911;
/// The sun's light's strength (34EC1 adds the sun when nonzero).
const SUN: u32 = 0x19_857C;
/// The player's headings (+1 yaw, +3 pitch words).
const HEADINGS: u32 = 0x19_5A98;
/// The turns added to the headings.
const TURN_YAW: u32 = 0x19_59B8;
const TURN_PITCH: u32 = 0x19_59BC;
/// XnGine's view headings and its matrices (137000 builds 136E00, 137725
/// scales it into 136E24).
const VIEW_HEADINGS: u32 = 0xC_23B8;
const HEADING: u32 = 0x13_6E00;
const VIEW: u32 = 0x13_6E24;
/// The point 3000 ahead the horizon is found by (x, y, z; y replaced).
const AHEAD: u32 = 0x3_46B8;
/// The screen's centre (words) and the projection's x and y scales.
const CENTRE_X: u32 = 0xC_EA30;
const CENTRE_Y: u32 = 0xC_EA34;
const SCALE_X: u32 = 0xC_EA38;
const SCALE_Y: u32 = 0xC_EA40;
/// The climates' weathers (a byte per climate class: low 7 bits the kind,
/// 80h overcast), the quest's forced weather (a byte per region, 50h
/// apart, 1 more than the kind; 0 none) and the current region.
const WEATHERS: u32 = 0x19_5E2A;
const FORCED: u32 = 0x18_F08C;
const REGION: u32 = 0x19_6268;
/// A pointer to the settings word (bit 0: the view the whole screen) and
/// to the view's rectangle (+2 its height).
const SETTINGS: u32 = 0x19_5BF8;
const VIEW_RECT: u32 = 0x19_5B68;
/// The screen and the work buffer.
const SCREEN: u32 = 0x14_3550;
const WORK: u32 = 0x14_7954;
/// The sky pictures (two 512x220 halves of the turn), the ground's
/// colour picture, the sky's palette entries and the palette last sent.
const SKY_A: u32 = 0x19_70E0;
const SKY_B: u32 = 0x19_70E4;
const GROUND: u32 = 0x19_5CF4;
const SKY_PALETTE: u32 = 0x19_5C44;
const SENT: u32 = 0x12_B500;
/// The sky picture loaded (its number times 32 plus the hour's frame).
const LOADED: u32 = 0x19_5D48;
/// Nonzero: the night sky is loaded.
const NIGHT_LOADED: u32 = 0x19_629B;
/// The sun's direction (35129's x, y, z).
const SUN_DIR: u32 = 0x19_85C8;
/// The sun's and the moon's directions and their pictures (+6/+8 their
/// screen x and y words).
const SUN_AT: u32 = 0x19_85B4;
const MOON_AT: u32 = 0x19_85A8;
const SUN_PIC: u32 = 0x19_8500;
const MOON_PIC: u32 = 0x19_8504;
/// XnGine's sine and cosine tables (2048 dwords).
const SINES: u32 = 0x15_0A00;
const COSINES: u32 = 0x15_0200;
/// The time of day's sky colours (3 bytes each).
const DAY_COLOURS: u32 = 0x17_A294;
/// 35476's tables: by weather, by climate class, the pictures' numbers.
const BY_WEATHER: u32 = 0x17_A3D8;
const BY_CLASS: u32 = 0x17_A3DF;
const PICTURES: u32 = 0x17_A39C;
/// The night pictures' numbers by climate class; the stars' colours.
const NIGHT_PICTURES: u32 = 0x17_A3E5;
const STAR_COLOURS: u32 = 0x17_A3EB;
/// 3533F: the rain's and snow's bottom row (a word).
const WEATHER_BOTTOM: u32 = 0x14_294C;

const ROW: u32 = 0x140;

fn imul(a: u32, b: u32) -> (u32, u32) {
    let p = (a as i32 as i64).wrapping_mul(b as i32 as i64) as u64;
    (p as u32, (p >> 32) as u32)
}

/// C8167: a x b, bits 28..59.
fn fixmul(a: u32, b: u32) -> u32 {
    let (lo, hi) = imul(a, b);
    (lo >> 28) | (hi << 4)
}

/// 1376C8 / 1376E1: (x, y) over z onto the screen (signed, under the
/// divide-error handler); 1376C8 stores the two through its pointers
/// (ECX, the stack's), which the callers here do with the pair.
fn project(m: &Machine, x: u32, y: u32, z: u32) -> (u32, u32) {
    let (lo, hi) = imul(y, m.r32(SCALE_Y));
    let sy = crate::poly::idiv64(hi, lo, z);
    let (lo, hi) = imul(x, m.r32(SCALE_X));
    let sx = crate::poly::idiv64(hi, lo, z);
    (sx, sy)
}

/// The view's rows: 199 with the whole screen, else the view's height.
fn rows(m: &Machine) -> u32 {
    if m.r16(m.r32(SETTINGS)) & 1 != 0 {
        0xC7
    } else {
        m.r16(m.r32(VIEW_RECT).wrapping_add(2)) as u32
    }
}

/// The weather now (as the sky picks its picture): its kind in the low 7
/// bits, 80h overcast.
pub fn weather_now(m: &Machine) -> u8 {
    weather(m, crate::encounter::climate_class(m)) as u8
}

/// The weather kind byte: the climate class's, or the region's forced one.
fn weather(m: &Machine, class: u32) -> u32 {
    let forced = m.r8(FORCED + m.r8(REGION) as u32 * 0x50);
    if forced != 0 {
        forced.wrapping_sub(1) as u32
    } else {
        m.r8(WEATHERS.wrapping_add(class)) as u32
    }
}

/// The light's ramp over a day (`v`: minutes past 6:00): up over 45
/// minutes, 3Fh, down over 45 minutes from 17:15.
fn ramp(v: i32) -> i32 {
    if v < 0x2D {
        crate::random::div0(v.wrapping_mul(0x3F), 0x2D)
    } else if v > 0x2A3 {
        0x3F - crate::random::div0(v.wrapping_sub(0x2A3).wrapping_mul(0x3F), 0x2D)
    } else {
        0x3F
    }
}

/// The view turned by `yaw` and `pitch` (137000, 137725).
fn turn_view(m: &mut Machine, yaw: u32, pitch: u32) {
    m.w32(VIEW_HEADINGS, yaw);
    m.w32(VIEW_HEADINGS + 4, pitch);
    m.w32(VIEW_HEADINGS + 8, 0);
    crate::objpass::heading_matrix(m, yaw, pitch, 0, HEADING);
    crate::flats::scale_view(m, HEADING, VIEW);
}

fn yaw(m: &Machine) -> u32 {
    (m.r16(m.r32(HEADINGS).wrapping_add(1)) as i16 as u32).wrapping_add(m.r32(TURN_YAW)) & 0x7FF
}

fn pitch(m: &Machine) -> u32 {
    (m.r16(m.r32(HEADINGS).wrapping_add(3)) as i16 as u32).wrapping_add(m.r32(TURN_PITCH))
}

/// A sun or moon picture at `pic` placed where the direction at `at`
/// lands (if it is more than 100 ahead).
fn place(m: &mut Machine, at: u32, pic: u32) {
    let (x, y, z) = crate::poly::transform(m, m.r32(at), m.r32(at + 4), m.r32(at + 8), HEADING);
    if (z as i32) <= 0x64 {
        return;
    }
    let (sx, sy) = project(m, x, y, z);
    let p = m.r32(pic);
    let w = (m.r16(p) as u32) >> 1;
    let x = sx.wrapping_add(m.r16(CENTRE_X) as i16 as u32).wrapping_sub(w);
    m.w16(p.wrapping_add(6), x as u16);
    let p = m.r32(pic);
    let h = (m.r16(p.wrapping_add(2)) as u32) >> 1;
    let y = (m.r16(CENTRE_Y) as i16 as u32).wrapping_add(sy).wrapping_sub(h);
    m.w16(p.wrapping_add(8), y as u16);
}

/// 3478D (see the module doc). None where the original stops (a fault,
/// or a file load ended the game).
pub fn sky(m: &mut Machine, h: &mut impl SkyHooks) -> Option<()> {
    no_day();
    if m.r8(VIEW_ON) == 0 {
        return Some(());
    }
    // a dungeon's or a building's light: fog.rs's inside_light (9A915 by
    // address, 8DD46 object.rs's move_to)
    if crate::fog::inside_light(m, &mut Light(h)) {
        return Some(());
    }
    let area = m.r8(AREA);
    if area == 1 {
        time_palette(m, h, m.r32(MINUTES));
    }
    let mut minute = (m.r32(MINUTES) % 0x5A0) as i32;
    let day = (minute > 0x168 && minute < 0x438) as u32;
    m.w32(DAY, day);
    // the horizon: a point 3000 ahead of the turned-only view
    let ahead_y = if m.r16(m.r32(SETTINGS)) & 1 != 0 { 0x1C2 } else { 0x8C };
    turn_view(m, yaw(m), 0);
    let (x, y, _) = crate::poly::transform(m, m.r32(AHEAD), ahead_y, m.r32(AHEAD + 8), HEADING);
    let (_, horizon) = project(m, x, y, 0xBB8);
    let below = (horizon as i32).wrapping_add(0x4B).clamp(0, 0xC7);
    if m.r32(DAY) == 0 {
        m.w32(LIGHT, 0x1000);
    }
    m.w32(SUN, 0);
    let class = crate::encounter::climate_class(m);
    let kind = weather(m, class);
    minute -= 0x168;
    let mut level = ramp(minute);
    if m.r32(DAY) == 0 {
        level = 8;
    }
    turn_view(m, yaw(m), pitch(m) & 0x7FF);
    sun_direction(m, SUN_DIR, 0, minute as u32);
    m.w32(SUN, level as u32);
    if m.r8(WEATHERS.wrapping_add(class)) & 0x7F == 5 {
        level <<= 1;
    }
    m.w32(LIGHT, (((level >> 1) << 8).max(0x800)) as u32);
    if m.r32(DAY) != 0 {
        if horizon as i32 > -0x4B {
            load_day(m, h, m.r32(MINUTES))?;
            return day_sky(m, horizon, class);
        }
        let n = rows(m);
        let c = m.r8(m.r32(GROUND)) as u32;
        memset_at(m, m.r32(SCREEN), c, n * ROW, SKY_C, 0xFB, 4);
    } else {
        night_sky(m, h, horizon)?;
    }
    if m.faulted() || below == 0 {
        return Some(());
    }
    if m.r32(DAY) == 0 && kind & 0xFF > 1 {
        memset_at(m, m.r32(SCREEN), 0xDF, 0xFA00, SKY_C, 0x106, 4);
        m.w32(SUN, 0);
        return Some(());
    }
    for (at, pic, line) in [(SUN_AT, SUN_PIC, 0x10F), (MOON_AT, MOON_PIC, 0x119)] {
        // the direction copied (A1023) to a stack local: the checker's
        // notes, then the copy's dwords
        crate::heap::mc_call(m, 4, line, SKY_C);
        crate::heap::mc_enter(m, 0x11);
        crate::heap::mc_leave(m);
        place(m, at, pic);
        if m.faulted() {
            return Some(());
        }
    }
    let t = m.r32(MINUTES);
    let season = (t % 0x7_E900).wrapping_mul(0x7FF) / 0x7_E900;
    let hour = (t % 0x5A0).wrapping_mul(0x7FF) / 0x5A0;
    let p = season.wrapping_add(hour).wrapping_add(pitch(m)) & 0x7FF;
    turn_view(m, yaw(m), p);
    if m.r32(DAY) == 0 {
        m.w32(SUN, 0);
    }
    Some(())
}

/// The sky's hooks as fog.rs's: 9A915 by address, 8DD46 run (object.rs).
struct Light<'a, H>(&'a mut H);

impl<H: SkyHooks> crate::fog::LightHooks for Light<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            0x8_DD46 => crate::object::move_to(m, args[0], args[1]),
            _ => self.0.call(m, addr, args),
        }
    }
}

/// 35129: the sun's direction at `out` for `minute` (past 6:00), its z
/// `z`.
fn sun_direction(m: &mut Machine, out: u32, z: u32, minute: u32) {
    let q = crate::random::div0(minute.wrapping_mul(0x43F) as i32, 0x2D0) as u32;
    let a = 0x43Fu32.wrapping_sub(q).wrapping_add(0x7DF) & 0x7FF;
    m.w32(out.wrapping_add(8), z);
    let s = fixmul(0x2000, m.r32(SINES + a * 4));
    m.w32(out, s);
    let c = fixmul(0x2000, m.r32(COSINES + a * 4));
    m.w32(out.wrapping_add(4), c.wrapping_neg());
}

/// 359B4: the sky's colour for the time of day into the DAC's entry FFh.
fn time_palette(m: &mut Machine, h: &mut impl SkyHooks, t: u32) {
    let r = t % 0x5A0;
    let i = if !(0x168..=0x438).contains(&r) {
        0
    } else if r > 0x1E8 && r < 0x3B8 {
        0x1F
    } else if r < 0x2BC {
        (r - 0x168) >> 2
    } else {
        (0x438 - r) >> 2
    };
    h.call(m, 0xC_D33A, &[DAY_COLOURS + i * 3, 0xFF, 1]);
}

/// 35476: the day sky's picture for the time `t`, climate and weather,
/// loaded from its SKYnn.DAT if it isn't the one loaded (with its
/// palette entries 1..1Fh and its ground colours). None where a load
/// ended the game or faulted.
fn load_day(m: &mut Machine, h: &mut impl SkyHooks, t: u32) -> Option<()> {
    let r = (t as i32).wrapping_rem(0x5A0);
    let mut frame = if !(0x168..=0x438).contains(&r) {
        0
    } else if (0x1E8..=0x3B8).contains(&r) {
        0x1F
    } else if r < 0x2BC {
        (r - 0x168) >> 2
    } else {
        -(r - 0x438) >> 2
    };
    let class = crate::encounter::climate_class(m);
    let w = m.r8(WEATHERS.wrapping_add(class)) as u32;
    if w & 0x7F == 3 || w & 0x80 != 0 {
        return Some(());
    }
    let saved = rand(m);
    srand(m, m.r32(MINUTES) / 0x5A0);
    let row = m.r8(BY_WEATHER.wrapping_add(m.r8(WEATHERS.wrapping_add(class)) as u32)) as u32 * 3
        + m.r8(BY_CLASS.wrapping_add(class)) as u32 * 0xF;
    let pick = range(m, 0, 2)? as u32;
    frame = frame.wrapping_add((m.r8(PICTURES.wrapping_add(pick.wrapping_add(row))) as i32) << 5);
    srand(m, saved);
    if frame as u32 == m.r32(LOADED) {
        return Some(());
    }
    m.w32(LOADED, frame as u32);
    crate::disk::sprintf_at(m, SKY_C, 0x22E, NAME, FMT_DAY, &[(frame >> 5) as u32])?;
    let f = crate::disk::open(m, NAME)?;
    let k = frame as u32 & 0x1F;
    crate::clib::lseek(m, f, k.wrapping_mul(0x308).wrapping_add(0xB), 0);
    crate::clib::read(m, f, m.r32(SKY_PALETTE), 0x5D);
    h.call(m, 0xC_D33A, &[m.r32(SKY_PALETTE), 1, 0x1F]);
    memcpy_at(m, m.r32(SENT).wrapping_add(3), m.r32(SKY_PALETTE), 0x5D, SKY_C, 0x235, 4);
    time_palette(m, h, m.r32(MINUTES));
    crate::clib::lseek(m, f, (k << 0xE).wrapping_add(0x6100), 0);
    crate::clib::read(m, f, m.r32(GROUND), 0x4000);
    crate::clib::lseek(m, f, k.wrapping_mul(0x1_B800).wrapping_add(0x8_6100), 0);
    crate::clib::read(m, f, m.r32(SKY_A), 0x1_B800);
    crate::clib::lseek(m, f, k.wrapping_mul(0x1_B800).wrapping_add(0x3F_6100), 0);
    crate::clib::read(m, f, m.r32(SKY_B), 0x1_B800);
    crate::clib::close(m, f);
    if m.faulted() {
        return None;
    }
    Some(())
}

/// CB31E: `rows` rows of `w` bytes from the 512-wide picture at `src` to
/// the 320-wide buffer at `dst` (a count of 0 runs round the 32 bits:
/// until a write faults).
fn copy_rows(m: &mut Machine, src: u32, dst: u32, w: u32, rows: u32) {
    let (mut s, mut d, mut n) = (src, dst, rows);
    loop {
        for i in 0..w {
            m.w8(d.wrapping_add(i), m.r8(s.wrapping_add(i)));
        }
        if m.faulted() {
            return;
        }
        d = d.wrapping_add(ROW);
        s = s.wrapping_add(0x200);
        n = n.wrapping_sub(1);
        if n == 0 {
            return;
        }
    }
}

/// The sky picture's column and offset for the view's turn (356EF,
/// 35B3A): (the half the turn is in, the column in it, the first row's
/// offset for the horizon `y`).
fn sky_at(m: &Machine, y: u32) -> (u32, u32, u32) {
    let off = (0x8Bu32.wrapping_sub(y) << 9) as i32;
    let off = off.max(0) as u32;
    let turn = (m.r16(m.r32(HEADINGS).wrapping_add(3)) as i16 as u32)
        .wrapping_add(m.r32(TURN_PITCH))
        .wrapping_sub(0x2C1)
        & 0x7FF;
    (turn >> 9, turn & 0x1FF, off)
}

/// Where the day sky last drawn came from (a modern renderer's, to draw
/// the panorama past the original's 320 columns; noted, nothing written):
/// the two pictures (512 x D5h rows each), the half drawn from the second
/// (`other`), the panorama column at screen column 0 (of 2048: half << 9 |
/// column), the picture row at screen row 0, the rows drawn (the rest
/// `fill`).
#[derive(Clone, Copy, Debug)]
pub struct DaySky {
    pub pics: [u32; 2],
    pub other: u32,
    pub start: u32,
    pub off_rows: u32,
    pub down: u32,
    pub fill: u8,
}

thread_local! {
    static LAST_DAY: std::cell::Cell<Option<DaySky>> = const { std::cell::Cell::new(None) };
}

/// The sky drawn last on this thread (none overcast; the night's one
/// picture in both places).
pub fn last_day() -> Option<DaySky> {
    LAST_DAY.get()
}

/// No sky drawn: no panorama.
pub fn no_day() {
    LAST_DAY.set(None);
}

/// 356EF: the day sky behind the view, its rows below the horizon `y`
/// in the picture's last colour; an overcast or foggy sky (weather kind
/// 3, or 80h) a flat 77h.
fn day_sky(m: &mut Machine, y: u32, class: u32) -> Option<()> {
    LAST_DAY.set(None);
    m.w8(NIGHT_LOADED, 0);
    let n = rows(m);
    let w = m.r8(WEATHERS.wrapping_add(class));
    if w & 0x7F == 3 || w & 0x80 != 0 {
        memset_at(m, m.r32(SCREEN), 0x77, n * ROW, SKY_C, 0x256, 4);
        return Some(());
    }
    let (half, col, off) = sky_at(m, y);
    let other = if m.r32(MINUTES) % 0x5A0 < 0x2D0 { 0 } else { 2 };
    let down = y.wrapping_add(0x4B);
    LAST_DAY.set(Some(DaySky {
        pics: [m.r32(SKY_A), m.r32(SKY_B)],
        other,
        start: (half << 9) | col,
        off_rows: off >> 9,
        down,
        fill: m.r8(m.r32(SKY_A).wrapping_add(0x1_AA02)),
    }));
    let width = 0x1FF - col;
    let pic = |m: &Machine, h: u32| if h == other { m.r32(SKY_B) } else { m.r32(SKY_A) };
    if width >= ROW {
        let src = pic(m, half).wrapping_add(col).wrapping_add(off);
        copy_rows(m, src, m.r32(WORK), ROW, down);
    } else {
        let src = pic(m, half).wrapping_add(col).wrapping_add(off);
        copy_rows(m, src, m.r32(WORK), width, down);
        if m.faulted() {
            return None;
        }
        let src = pic(m, half + 1).wrapping_add(off);
        copy_rows(m, src, m.r32(WORK).wrapping_add(width), ROW - width, down);
    }
    if m.faulted() {
        return None;
    }
    let mut r = down;
    while (r as i32) < (n as i32) {
        let c = m.r8(m.r32(SKY_A).wrapping_add(0x1_AA02)) as u32;
        memset_at(m, r.wrapping_mul(ROW).wrapping_add(m.r32(WORK)), c, ROW, SKY_C, 0x27C, 4);
        if m.faulted() {
            return None;
        }
        r = r.wrapping_add(1);
    }
    memcpy_at(m, m.r32(SCREEN), m.r32(WORK), n * ROW, SKY_C, 0x27E, 4);
    Some(())
}

/// 35A7F: the night sky loaded: NIGHTSKY.COL's palette entries 1..1Fh
/// and the climate's night picture, with stars.
fn load_night(m: &mut Machine, h: &mut impl SkyHooks) -> Option<()> {
    crate::disk::load_file(m, h, NIGHTSKY_COL, m.r32(SKY_PALETTE))?;
    h.call(m, 0xC_D33A, &[m.r32(SKY_PALETTE).wrapping_add(0xB), 1, 0x1F]);
    let p = m.r32(SKY_PALETTE).wrapping_add(0xB);
    memcpy_at(m, m.r32(SENT).wrapping_add(3), p, 0x5D, SKY_C, 0x29F, 4);
    let class = crate::encounter::climate_class(m);
    let n = m.r8(NIGHT_PICTURES.wrapping_add(class)) as u32;
    crate::disk::sprintf_at(m, SKY_C, 0x2A1, NAME, FMT_NIGHT, &[n])?;
    crate::disk::load_file(m, h, NAME, m.r32(SKY_A))?;
    stars(m, m.r32(SKY_A))?;
    m.w8(NIGHT_LOADED, 1);
    Some(())
}

/// 35CE5: 300 tries at a star in the night picture at `pic` (where the
/// picked pixel is 10h or more).
fn stars(m: &mut Machine, pic: u32) -> Option<()> {
    for _ in 0..300 {
        let x = range(m, 0, 0x1FF)? as u32;
        let y = (range(m, 0, 0xC7)? as u32) << 9;
        let at = x.wrapping_add(y).wrapping_add(pic);
        if m.r8(at) >= 0x10 {
            let r = rand(m) & 0xF;
            let c = m.r8(STAR_COLOURS + r);
            m.w8(at, c);
        }
        if m.faulted() {
            return None;
        }
    }
    Some(())
}

/// 35B3A: the night sky behind the view (loaded first if it isn't), its
/// rows below the horizon `y` colour 0Fh.
fn night_sky(m: &mut Machine, h: &mut impl SkyHooks, y: u32) -> Option<()> {
    if m.r8(NIGHT_LOADED) == 0 {
        load_night(m, h)?;
    }
    let n = rows(m);
    let (_, col, off) = sky_at(m, y);
    let mut down = y.wrapping_add(0x4B);
    let width = 0x1FF - col;
    LAST_DAY.set(Some(DaySky {
        pics: [m.r32(SKY_A); 2],
        other: u32::MAX,
        start: col,
        off_rows: off >> 9,
        down: (down as i32).max(0) as u32,
        fill: 0xF,
    }));
    if (down as i32) > 0 {
        let src = m.r32(SKY_A).wrapping_add(col).wrapping_add(off);
        if width >= ROW {
            copy_rows(m, src, m.r32(WORK), ROW, down);
        } else {
            copy_rows(m, src, m.r32(WORK), width, down);
            if m.faulted() {
                return None;
            }
            let src = m.r32(SKY_A).wrapping_add(off);
            copy_rows(m, src, m.r32(WORK).wrapping_add(width), ROW - width, down);
        }
        if m.faulted() {
            return None;
        }
    }
    if (down as i32) < 0 {
        down = 0;
    }
    let mut r = down;
    while (r as i32) < (n as i32) {
        memset_at(m, r.wrapping_mul(ROW).wrapping_add(m.r32(WORK)), 0xF, ROW, SKY_C, 0x2C9, 4);
        if m.faulted() {
            return None;
        }
        r = r.wrapping_add(1);
    }
    memcpy_at(m, m.r32(SCREEN), m.r32(WORK), n * ROW, SKY_C, 0x2CB, 4);
    Some(())
}

/// 3533F: outdoors (kind 1) in rain (weather kind 4) or snow (5), XnGine's
/// rain C9CB9 or snow C9A89 down to the view's bottom less 2 (199 with
/// the whole screen); [14294C] kept.
pub fn weather_fall(m: &mut Machine, h: &mut impl SkyHooks) {
    let class = crate::encounter::climate_class(m);
    if m.r8(VIEW_ON) == 0 || m.r8(AREA) != 1 {
        return;
    }
    let kind = weather(m, class) & 0x7F;
    let routine = match kind {
        5 => 0xC_9A89,
        4 => 0xC_9CB9,
        _ => return,
    };
    let kept = m.r16(WEATHER_BOTTOM);
    let bottom = if m.r16(m.r32(SETTINGS)) & 1 != 0 {
        0xC7
    } else {
        (m.r16(m.r32(VIEW_RECT).wrapping_add(2)) as u32).wrapping_sub(2)
    };
    m.w16(WEATHER_BOTTOM, bottom as u16);
    h.call(m, routine, &[]);
    m.w16(WEATHER_BOTTOM, kept);
}

/// 34F3F: a minute of the sky: the view turned as the player looks
/// (137000/137725, the pitch to 11 bits here too), the sun on its orbit
/// (351B6: 1000 out, a turn every 9C4h minutes) and its phase [198580]
/// (the day, to 5 bits), the moon opposite (-1000 out, a turn every DACh
/// minutes) and its phase [198588] (from 1680h minutes on).
pub fn minute(m: &mut Machine) {
    let y = yaw(m);
    let p = pitch(m) & 0x7FF;
    turn_view(m, y, p);
    let c = m.r32(MINUTES);
    orbit(m, SUN_AT, 1000, c % 0x9C4, 0x9C4);
    m.w32(0x19_8580, (c / 0x5A0) & 0x1F);
    orbit(m, MOON_AT, (-1000i32) as u32, c % 0xDAC, 0xDAC);
    m.w32(0x19_8588, (c.wrapping_add(0x1680) / 0x5A0) & 0x1F);
}

/// 351B6: the point `t` of `period` minutes round an orbit `dist` out:
/// the angle (t x 800h / period, signed) gives x (the sine table x 2000h)
/// at +0, minus y (the cosine table's) at +4, the distance at +8.
fn orbit(m: &mut Machine, at: u32, dist: u32, t: u32, period: u32) {
    let a = ((t << 11) as i32 / period as i32) as u32;
    m.w32(at.wrapping_add(8), dist);
    m.w32(at, fixmul(0x2000, m.r32(SINES.wrapping_add(a.wrapping_mul(4)))));
    let y = fixmul(0x2000, m.r32(COSINES.wrapping_add(a.wrapping_mul(4))));
    m.w32(at.wrapping_add(4), y.wrapping_neg());
}

/// The Engine's routes: the fog 50C23 (fog.rs), the sky 3478D, the snow's
/// speeds C9C70 (pace.rs), the rain and snow 3533F and XnGine's snow C9A89
/// and rain C9CB9 (weather.rs). Some(EAX) when `addr` is one.
pub fn route(m: &mut Machine, h: &mut impl SkyHooks, addr: u32) -> Option<u32> {
    match addr {
        0x3_4F3F => {
            minute(m);
            Some(0)
        }
        0x5_0C23 => {
            crate::fog::light(m);
            Some(0)
        }
        0xC_9C70 => {
            crate::pace::speeds(m);
            Some(0)
        }
        0x3_478D => {
            let _ = sky(m, h);
            Some(0)
        }
        0x3_533F => {
            weather_fall(m, h);
            Some(0)
        }
        // XnGine's rain and snow (weather.rs)
        0xC_9A89 => {
            let _ = crate::weather::snow(m);
            Some(0)
        }
        0xC_9CB9 => {
            let _ = crate::weather::rain(m);
            Some(0)
        }
        _ => None,
    }
}
