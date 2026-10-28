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
/// 22nd and 23rd come out "21th", "22th", "23th" (kept; the DateSuffix
/// fix takes it by the day's last digit, the 11th..13th aside).
pub fn date_string(m: &mut Machine, t: u32, buf: u32) -> Option<u32> {
    let day = ((t % YEAR) / DAY) % 30;
    mc_site(m, 0x17_11AC, 0x4F);
    let month = m.r32(MONTH_NAMES + 4 * ((t % YEAR) / MONTH));
    let index = if m.fix(&crate::fixes::DATE_SUFFIX) {
        match day + 1 {
            11..=13 => 3,
            n => (n % 10).wrapping_sub(1).min(3),
        }
    } else {
        day.min(3)
    };
    let suffix = m.r32(SUFFIXES + 4 * index);
    let fmt = m.r32(DATE_FORMAT);
    sprintf_args(m, buf, fmt, &[day + 1, suffix, month])?;
    Some(buf)
}

/// Day of the year from 1, as the 16-bit value the holiday code compares.
fn year_day(t: u32) -> i16 {
    ((t % YEAR) / DAY + 1) as u16 as i16
}

/// 4AA47: the name (the pointer table at 17CAC3) of holiday_index's
/// holiday for clock `t` and `region`.
pub fn holiday_name(m: &Machine, t: u32, region: u32) -> u32 {
    m.r32(0x17_CAC3u32.wrapping_add(4 * holiday_index(m, t, region)))
}

/// 4A8DB: the index of the last holiday of `region` (0-based region; the
/// table stores region + 1) on or before today's day of the year,
/// searching from the start of the list; 0 if none - indistinguishable
/// from index 0 (kept). The shipped list starts with an everywhere-holiday
/// (FFh), which this search takes for the end: it always answers 0. The
/// HolidayNeverNamed fix walks the 35h entries as 4A98C does, FFh for
/// everywhere, and takes the latest on or before today (the list is in
/// day order; the first, New Life on day 1, is everywhere's).
pub fn holiday_index(m: &Machine, t: u32, region: u32) -> u32 {
    let day = year_day(t);
    if day as i32 > 0x163 {
        return 0;
    }
    if m.fix(&crate::fixes::HOLIDAY_NEVER_NAMED) {
        let mut last = 0;
        for i in 0..0x35u32 {
            let r = m.r8(HOLIDAY_REGION + i) as u32;
            if (r == 0xFF || r == region.wrapping_add(1)) && m.r16(HOLIDAY_DAY + 2 * i) as i16 <= day {
                last = i;
            }
        }
        return last;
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

/// 4B28C: is the building with record `rec` open now? A guild hall
/// (kind word +12h: 6Ch, 2Ah) to a member, a temple (29h, 28h) to one of
/// rank 6 up (guild::membership 702A0 of 0, 3, 2, 1); in a holiday-run
/// building kind 11h..14h when [196280] is set, the ones whose number
/// (+14h, low word) ends in 00..49; else a building of kind up to 10h
/// between its opening and closing hours (bytes at 17C5B8 + 2 x kind),
/// any other never. The owner is looked up first (8E925; the result is
/// unused) and the player's area's parents climbed to a kind-2Bh one
/// (likewise unused). None where that climb faults.
pub fn building_open(m: &mut Machine, rec: u32) -> Option<u32> {
    crate::object::find_by_id(m, m.r32(0x19_5AC4), m.r32(rec + 0x14));
    let kind = m.r16(rec + 0x12);
    let member = |m: &mut Machine, g: u32| crate::guild::membership(m, g);
    if kind == 0x6C && member(m, 0) != 0 || kind == 0x2A && member(m, 3) != 0 {
        return Some(1);
    }
    for (k, g) in [(0x29, 2), (0x28, 1)] {
        if kind == k {
            let p = member(m, g);
            if p != 0 && m.r8(p) >= 6 {
                return Some(1);
            }
        }
    }
    m.guard(|m| {
        let mut o = m.r32(m.r32(0x19_5AA4) + 0x43);
        while o != 0 && m.r8(o) != 0x2B && !m.faulted() {
            o = m.r32(o + 0x43);
        }
    })?;
    let b = m.r8(rec + 0x18) as u32;
    if (0x11..=0x14).contains(&b) && m.r8(0x19_6280) != 0 && (m.r32(rec + 0x14) & 0xFFFF) % 100 < 0x32 {
        return Some(1);
    }
    if b > 0x10 {
        return Some(0);
    }
    let hour = m.r32(CLOCK) % 0x5A0 / 0x3C;
    let (open, close) = (m.r8(0x17_C5B8 + 2 * b) as u32, m.r8(0x17_C5B9 + 2 * b) as u32);
    Some((open <= hour && hour < close) as u32)
}

/// 4B5CF (after a load): in a town or building (outdoors byte up to 2),
/// the doors (kind 8) among everything under the player's area's parent
/// are locked (+16h bit 1, unless flagged +26h) when its building is
/// closed or is the player's own (+14h = [195BE0]+74h), else unlocked
/// (unless flags +15h bit 11). None where building_open faults.
pub fn lock_shop(m: &mut Machine) -> Option<()> {
    if m.r8(0x17_89FA) > 2 {
        return Some(());
    }
    let area = m.r32(m.r32(0x19_5AA4) + 0x43);
    let rec = crate::qinit::building_record(m, area);
    if rec == 0 {
        return Some(());
    }
    let open = building_open(m, rec)? != 0 && m.r32(rec + 0x14) != m.r32(m.r32(0x19_5BE0) + 0x74);
    let first = m.r32(m.r32(m.r32(0x19_5AA4) + 0x43) + 0x3F);
    crate::object::post_order(m, first, &mut |m, o| {
        if m.r8(o) == 8 {
            if open {
                if m.r16(o + 0x15) & 0x800 == 0 {
                    m.w8(o + 0x16, m.r8(o + 0x16) & 0xFD);
                }
            } else if m.r8(o + 0x26) == 0 {
                m.w8(o + 0x16, m.r8(o + 0x16) | 2);
            }
        }
        0
    });
    Some(())
}
