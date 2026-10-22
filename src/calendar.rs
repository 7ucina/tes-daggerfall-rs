//! Game time and the calendar (tamriel.c, parse.c, sky.c). The clock is
//! minutes since the start of 3E 400 in [195BF4]: 1440 to a day, 30 days
//! to a month, 12 months (518400 minutes) to a year.

use crate::heap::mc_site;
use crate::machine::Machine;
use crate::printf::sprintf_args;
use crate::random::range;

pub const CLOCK: u32 = 0x19_5BF4;
pub const DAY: u32 = 1440;
pub const MONTH: u32 = 43200;
pub const YEAR: u32 = 518_400;

/// Month names (pointers), day suffixes "st".."th", the date format.
const MONTH_NAMES: u32 = 0x17_CB97;
const SUFFIXES: u32 = 0x17_CBE3;
const DATE_FORMAT: u32 = 0x18_30E2;
/// Holidays: region byte (FFh = everywhere, list ends with FFh for the
/// index search) and day of the year (word).
const HOLIDAY_REGION: u32 = 0x17_CA8E;
const HOLIDAY_DAY: u32 = 0x17_CA24;
/// Weather: climate kind per month, then per kind 6 regions x 7 weather
/// chances (percent).
const MONTH_CLIMATE: u32 = 0x17_A288;
const WEATHER_CHANCE: u32 = 0x17_A2F4;
pub const WEATHER: u32 = 0x19_5E2A;

/// 4B0C3: the clock's derived fields: year (from 400), month, weekday,
/// hour, minute, and the day counted mod 22 and mod 16.
pub fn split_clock(m: &mut Machine) {
    let t = m.r32(CLOCK);
    m.w32(0x19_5B24, t / YEAR + 400);
    m.w32(0x19_5B38, (t % YEAR) / MONTH);
    m.w32(0x19_5B28, (t / DAY) % 7);
    m.w32(0x19_5B4C, (t / 60) % 24);
    m.w32(0x19_5B3C, t % 60);
    m.w8(0x19_5F24, ((t / DAY) % 22) as u8);
    m.w8(0x19_5F25, ((t / DAY) & 0xF) as u8);
}

/// 44F3A: a month passes.
pub fn add_month(m: &mut Machine) {
    let t = m.r32(CLOCK).wrapping_add(MONTH);
    m.w32(CLOCK, t);
}

/// 4AA7D: "<day><suffix> of <month>" into `buf` for time `t`; returns buf.
/// The suffix is the day's (0-based) index capped at 3, so the 21st,
/// 22nd and 23rd come out "21th", "22th", "23th" (kept).
pub fn date_string(m: &mut Machine, t: u32, buf: u32) -> Option<u32> {
    let day = ((t % YEAR) / DAY) % 30;
    mc_site(m, 0x17_11AC, 0x4F);
    let month = m.r32(MONTH_NAMES + 4 * ((t % YEAR) / MONTH));
    let suffix = m.r32(SUFFIXES + 4 * day.min(3));
    let fmt = m.r32(DATE_FORMAT);
    sprintf_args(m, buf, fmt, &[day + 1, suffix, month])?;
    Some(buf)
}

/// Day of the year from 1, as the 16-bit value the holiday code compares.
fn year_day(t: u32) -> i16 {
    ((t % YEAR) / DAY + 1) as u16 as i16
}

/// 4A8DB: the index of the last holiday of `region` (0-based region; the
/// table stores region + 1) on or before today's day of the year,
/// searching from the start of the list; 0 if none - indistinguishable
/// from index 0 (kept). The shipped list starts with an everywhere-holiday
/// (FFh), which this search takes for the end: it always answers 0.
pub fn holiday_index(m: &Machine, t: u32, region: u32) -> u32 {
    let day = year_day(t);
    if day as i32 > 0x163 {
        return 0;
    }
    let mut i: i16 = 0;
    loop {
        let r = m.r8(HOLIDAY_REGION.wrapping_add(i as i32 as u32)) as u32;
        if r == 0xFF {
            return 0;
        }
        let d = m.r16(HOLIDAY_DAY.wrapping_add(2 * i as i32 as u32)) as i16;
        if r == region.wrapping_add(1) && day >= d {
            return i as i32 as u32;
        }
        i = i.wrapping_add(1);
    }
}

/// 4A98C: 1 + the holiday falling today for `region` (or everywhere), 0
/// if none.
pub fn holiday_today(m: &Machine, t: u32, region: u32) -> u32 {
    let day = year_day(t);
    if day as i32 > 0x163 {
        return 0;
    }
    for i in 0..0x35u32 {
        let r = m.r8(HOLIDAY_REGION + i) as u32;
        if (r == 0xFF || r == region.wrapping_add(1)) && day as u16 == m.r16(HOLIDAY_DAY + 2 * i) {
            return i + 1;
        }
    }
    0
}

/// 3522C: roll the weather of the six weather regions for this month's
/// climate kind. A rolled 4 (rain) turns into a storm (84h) 16% of the
/// time and a 5 (snow) into a blizzard (85h) 11%. `region` is 1FFF1's
/// answer, whose current weather is read and not used.
pub fn roll_weather(m: &mut Machine, region: u32) {
    let _unused = m.r8(WEATHER.wrapping_add(region));
    let kind = m.r8(MONTH_CLIMATE + (m.r32(CLOCK) % YEAR) / MONTH) as u32;
    for i in 0..6u32 {
        let mut roll = range(m, 0, 99).unwrap();
        let mut k = 0u32;
        while roll > -1 {
            roll -= m.r8(WEATHER_CHANCE + kind * 0x2A + i * 7 + k) as i32;
            k += 1;
        }
        let mut w = (k - 1).min(6);
        if w == 4 && range(m, 0, 100).unwrap() <= 15 {
            w |= 0x80;
        }
        if w == 5 && range(m, 0, 100).unwrap() <= 10 {
            w |= 0x80;
        }
        m.w8(WEATHER + i, w as u8);
    }
}
