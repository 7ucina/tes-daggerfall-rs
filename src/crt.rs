//! The Watcom C runtime's clock and the memory checker's report, along the
//! one path the game reaches them: a checked routine given a pointer below
//! 10h (sprintf A0F5C into a null buffer).
//!
//! The clock: time() B6E97 reads DOS's date and time (int 21h 2Ah/2Ch on
//! the DOS model's `clock`) into a struct tm and makes it a time_t with
//! mktime B8ADA; ctime B6FF9 is localtime B8C2E into the static tm at
//! 1AD4C0 and asctime B6EF7 into 1AD4A0. Time zones (tzset BA79A): with no
//! TZ in the environment the runtime's defaults stand - EST, 18000 s west
//! ([18DA3C]), daylight saving an hour ([18DA40]) named "EDT" ([18DA8A])
//! from the first Sunday in April to the last in October, 2:00 (the rule
//! records at 18D9F4 and 18DA18). A TZ to parse gives None.
//!
//! struct tm (24h bytes): +00 sec, +04 min, +08 hour, +0C mday, +10 mon
//! (0..11), +14 year - 1900, +18 wday, +1C yday, +20 isdst. A rule record
//! has the same layout with +0C the week (5 = the last), +18 the weekday,
//! +1C the day of the year and +20 its kind (0 week rule, 1 Julian day
//! without 29 February, else day of the year from 0).

use crate::cstring::{strcpy, strlen, strnicmp, toupper};
use crate::machine::Machine;

/// A struct tm held by the port (the original's are on its stack, except
/// localtime's at 1AD4C0).
#[derive(Clone, Copy, Default, Debug)]
pub struct Tm(pub [i32; 9]);

const SEC: usize = 0;
const MIN: usize = 1;
const HOUR: usize = 2;
const MDAY: usize = 3;
const MON: usize = 4;
const YEAR: usize = 5;
const WDAY: usize = 6;
const YDAY: usize = 7;
const ISDST: usize = 8;

impl Tm {
    pub fn load(m: &Machine, at: u32) -> Tm {
        let mut t = Tm::default();
        for (i, v) in t.0.iter_mut().enumerate() {
            *v = m.r32(at + 4 * i as u32) as i32;
        }
        t
    }

    pub fn store(&self, m: &mut Machine, at: u32) {
        for (i, v) in self.0.iter().enumerate() {
            m.w32(at + 4 * i as u32, *v as u32);
        }
    }
}

/// [18DA3C]: seconds west of Greenwich; [18DA40]: daylight saving's shift.
const TIMEZONE: u32 = 0x18_DA3C;
const DST_SHIFT: u32 = 0x18_DA40;
/// [18DA8A]: the daylight-saving zone's name; none, no daylight saving.
const DST_NAME: u32 = 0x18_DA8A;
const RULE_START: u32 = 0x18_D9F4;
const RULE_END: u32 = 0x18_DA18;
/// The days before each month (13 words), in a common and a leap year.
const DAYS_BEFORE: u32 = 0x17_87BC;
const DAYS_BEFORE_LEAP: u32 = 0x17_87D6;
/// localtime's and asctime's static results.
pub const LOCAL_TM: u32 = 0x1A_D4C0;
pub const ASCTIME: u32 = 0x1A_D4A0;
/// [18D768]: the environment (char *[], 0-ended).
const ENVIRON: u32 = 0x18_D768;

fn days_before(m: &Machine, table: u32, mon: i32) -> i32 {
    m.r16(table.wrapping_add((mon as u32).wrapping_mul(2))) as i16 as i32
}

/// BA230: a leap year (the full year).
fn leap(y: i32) -> bool {
    if y & 3 != 0 {
        return false;
    }
    y % 100 != 0 || y % 400 == 0
}

fn table(y: i32) -> u32 {
    if leap(y.wrapping_add(1900)) { DAYS_BEFORE_LEAP } else { DAYS_BEFORE }
}

/// A12D1 getenv: the value after `name=` (any case), or 0.
pub fn getenv(m: &Machine, name: u32) -> u32 {
    let mut at = m.r32(ENVIRON);
    if at == 0 || name == 0 {
        return 0;
    }
    let n = strlen(m, name);
    loop {
        let e = m.r32(at);
        if e == 0 {
            return 0;
        }
        if strnicmp(m, e, name, n) == 0 && m.r8(e.wrapping_add(n)) == b'=' {
            return e.wrapping_add(n).wrapping_add(1);
        }
        at = at.wrapping_add(4);
    }
}

/// BA79A tzset: TZ from the environment; None if there is one to parse
/// (BA9DB, unported).
pub fn tzset(m: &Machine) -> Option<()> {
    if getenv(m, 0x17_862C) != 0 {
        return None;
    }
    Some(())
}

/// B8A17: DOS's date and time into `tm` (isdst -1); the milliseconds. The
/// date is read again after the time and taken if the day changed and the
/// hour is not 23 (midnight passing between the two reads).
fn dos_now(m: &Machine, tm: &mut Tm) -> i32 {
    let c = m.dos.clock;
    // AH=2Ah: CX the year (CH then overwritten by AL, the weekday), DX month:day
    let date = |c: [u16; 8]| ((c[1] as u32) << 8 | c[2] as u32, c[0].wrapping_sub(0x76C) as u8 as u32);
    let (md, y) = date(c);
    tm.0[YEAR] = y as i32;
    tm.0[MON] = (md >> 8) as i32 - 1;
    tm.0[MDAY] = (md & 0xFF) as i32;
    tm.0[HOUR] = c[4] as u8 as i32;
    tm.0[MIN] = c[5] as u8 as i32;
    tm.0[SEC] = c[6] as u8 as i32;
    let ms = (c[7] as u8 as i32) * 10;
    let (md2, y2) = date(m.dos.clock);
    if (md2 & 0xFF) != (md & 0xFF) && tm.0[HOUR] != 0x17 {
        tm.0[YEAR] = y2 as i32;
        tm.0[MON] = (md2 >> 8) as i32 - 1;
        tm.0[MDAY] = (md2 & 0xFF) as i32;
    }
    tm.0[ISDST] = -1;
    ms
}

/// BA65B: `days` since 1 January 1900 and `secs` into the day, less
/// `adjust` seconds, broken down into `tm` (isdst untouched).
fn breakdown(m: &Machine, mut days: u32, secs: u32, adjust: i32, tm: &mut Tm) {
    let mut s = secs;
    if secs < 0xA8C0 && adjust > 0 {
        s = secs.wrapping_add(0x1_5180).wrapping_sub(adjust as u32);
        days = days.wrapping_add(s / 0x1_5180).wrapping_sub(1);
    } else {
        s = s.wrapping_sub(adjust as u32);
        days = days.wrapping_add(s / 0x1_5180);
    }
    let mut r = s % 0x1_5180;
    tm.0[HOUR] = (r / 0xE10) as i32;
    r %= 0xE10;
    tm.0[MIN] = (r / 0x3C) as i32;
    tm.0[SEC] = (r % 0x3C) as i32;
    let mut y = days / 0x16E;
    let mut d = days.wrapping_sub(y.wrapping_mul(365));
    if y > 0 {
        d = d.wrapping_sub((y - 1) >> 2);
    }
    // the length is that of the estimated year throughout: the loop jumps
    // back past its leap-year test (kept)
    let len = leap(y.wrapping_add(1900) as i32) as u32 + 0x16D;
    while d >= len {
        y = y.wrapping_add(1);
        d = d.wrapping_sub(len);
    }
    tm.0[YDAY] = d as i32;
    tm.0[YEAR] = y as i32;
    let t = if leap(y.wrapping_add(1900) as i32) { DAYS_BEFORE_LEAP } else { DAYS_BEFORE };
    let mut mon = d / 0x1F;
    if d >= days_before(m, t, mon as i32 + 1) as u32 {
        mon += 1;
    }
    tm.0[MON] = mon as i32;
    tm.0[MDAY] = d.wrapping_sub(days_before(m, t, mon as i32) as u32) as i32 + 1;
    tm.0[WDAY] = (days.wrapping_add(1) % 7) as i32;
}

/// B8ADA mktime: `tm` normalised, its time_t, or -1 (FFFFFFFFh) for a
/// date before 1970 (or out of range). None where tzset is unported.
pub fn mktime(m: &Machine, tm: &mut Tm) -> Option<u32> {
    let mon = tm.0[MON];
    let mut mi = mon % 12;
    let mut y = tm.0[YEAR];
    if y < -0x0B04_815F {
        return Some(u32::MAX);
    }
    y = y.wrapping_add(mon / 12);
    while mi < 0 {
        y = y.wrapping_sub(1);
        mi += 12;
    }
    if y < 0 {
        return Some(u32::MAX);
    }
    let t = table(y);
    let base = y.wrapping_mul(365).wrapping_add(y.wrapping_add(3) >> 2);
    let mut days = days_before(m, t, mi).wrapping_add(base).wrapping_add(tm.0[MDAY]).wrapping_sub(1);
    if y != 0 {
        days = days.wrapping_sub(1);
    }
    let mut secs = tm.0[HOUR].wrapping_mul(60).wrapping_add(tm.0[MIN]).wrapping_mul(60).wrapping_add(tm.0[SEC]);
    while secs < 0 {
        days = days.wrapping_sub(1);
        secs = secs.wrapping_add(0x1_5180);
    }
    breakdown(m, days as u32, secs as u32, 0, tm);
    tzset(m)?;
    let mut s = secs.wrapping_add(m.r32(TIMEZONE) as i32);
    if tm.0[ISDST] < 0 {
        is_dst(m, tm)?;
    }
    if tm.0[ISDST] > 0 {
        s = s.wrapping_sub(m.r32(DST_SHIFT) as i32);
    }
    while s < 0 {
        days = days.wrapping_sub(1);
        s = s.wrapping_add(0x1_5180);
    }
    if days < 0x63DE {
        return Some(u32::MAX);
    }
    if days == 0x63DE {
        s = s.wrapping_sub(0x1_5180);
        if m.r32(TIMEZONE) as i32 <= 0 || s < 0 {
            return Some(u32::MAX);
        }
        return Some(s as u32);
    }
    Some(s.wrapping_add(days.wrapping_sub(0x63DF).wrapping_mul(0x1_5180)) as u32)
}

fn rule(m: &Machine, at: u32) -> Tm {
    Tm::load(m, at)
}

/// BA26B: the day of the year (from 0) a rule falls on in `year`.
fn rule_day(m: &Machine, r: &Tm, year: i32) -> Option<i32> {
    match r.0[ISDST] {
        0 => {
            let t = table(year);
            let dim = days_before(m, t, r.0[MON] + 1) - days_before(m, t, r.0[MON]);
            let mut first = Tm([0, 0, 0, 1, r.0[MON], year, 0, 0, 0]);
            mktime(m, &mut first)?;
            let d = (r.0[WDAY] - first.0[WDAY] + 7) % 7;
            let w = r.0[MDAY];
            let k = if w == 5 {
                if d + 1 + (w - 1) * 7 > dim { w - 2 } else { w - 1 }
            } else {
                w - 1
            };
            Some(first.0[YDAY] + d + k * 7)
        }
        1 => Some(r.0[YDAY] - 1),
        _ => Some(r.0[YDAY]),
    }
}

/// BA62B: is `tm`'s time of day before the rule's.
fn before(tm: &Tm, r: &Tm) -> bool {
    (tm.0[HOUR], tm.0[MIN], tm.0[SEC]) < (r.0[HOUR], r.0[MIN], r.0[SEC])
}

/// The day test of a rule against `tm`: (past the rule's day, on it).
/// BA378's two copies differ only in which of the two they answer.
fn julian(m: &Machine, r: &Tm, tm: &Tm) -> i32 {
    let mut d = r.0[YDAY];
    if r.0[ISDST] == 1 {
        if leap(tm.0[YEAR] + 1900) && d > (m.r32(0x17_87BE) as i32 >> 16) {
            d += 1;
        }
        d -= 1;
    }
    d
}

/// BA378: is `tm` in daylight saving; written to its isdst.
pub fn is_dst(m: &Machine, tm: &mut Tm) -> Option<i32> {
    let mut dst = 0;
    if m.r8(m.r32(DST_NAME)) != 0 {
        let (s, e) = (rule(m, RULE_START), rule(m, RULE_END));
        let south = rule_day(m, &s, tm.0[YEAR])? > rule_day(m, &e, tm.0[YEAR])?;
        let (on, off) = if south { (e, s) } else { (s, e) };
        let mon = tm.0[MON];
        let t = table(tm.0[YEAR]);
        let dim = days_before(m, t, mon + 1) - days_before(m, t, mon);
        // past the start's day; on it, then by the time
        let mut on_day = false;
        if on.0[ISDST] == 0 {
            if mon > on.0[MON] {
                dst = 1;
            } else if mon == on.0[MON] {
                let a = tm.0[MDAY] - (tm.0[WDAY] + 7 - on.0[WDAY]) % 7;
                let b = tm.0[MDAY] - 1 - (tm.0[WDAY] + 6 - on.0[WDAY]) % 7;
                let w = if on.0[MDAY] == 5 { dim - 7 } else { (on.0[MDAY] - 1) * 7 + 1 };
                if on.0[MDAY] == 5 {
                    if w < a {
                        dst = 1;
                        on_day = w >= b;
                    }
                } else if w <= a {
                    dst = 1;
                    on_day = w > b;
                }
            }
        } else {
            let d = julian(m, &on, tm);
            if d <= tm.0[YDAY] {
                dst = 1;
                on_day = d == tm.0[YDAY];
            }
        }
        if on_day {
            dst = !before(tm, &on) as i32;
        }
        if dst == 0 {
            dst = south as i32;
        } else {
            // before the end's day; on it, then by the time
            let mut off_day = false;
            if off.0[ISDST] == 0 {
                if mon > off.0[MON] {
                    dst = 0;
                } else if mon == off.0[MON] {
                    let a = tm.0[MDAY] - (tm.0[WDAY] + 7 - off.0[WDAY]) % 7;
                    let b = tm.0[MDAY] - 1 - (tm.0[WDAY] + 6 - off.0[WDAY]) % 7;
                    dst = 0;
                    if off.0[MDAY] == 5 {
                        let w = dim - 7;
                        if w >= a {
                            dst = 1;
                        } else {
                            off_day = b <= w;
                        }
                    } else {
                        let w = (off.0[MDAY] - 1) * 7 + 1;
                        if w > a {
                            dst = 1;
                        } else {
                            off_day = b < w;
                        }
                    }
                }
            } else {
                let d = julian(m, &off, tm);
                if d <= tm.0[YDAY] {
                    dst = 0;
                    off_day = d == tm.0[YDAY];
                }
            }
            if off_day {
                dst = before(tm, &off) as i32;
            }
            if south {
                dst = 1 - dst;
            }
        }
    }
    tm.0[ISDST] = dst;
    Some(dst)
}

/// B6E97 time(t): the clock as a time_t, also stored at `t` (unless 0).
pub fn time(m: &mut Machine, t: u32) -> Option<u32> {
    let mut tm = Tm::default();
    let ms = dos_now(m, &mut tm);
    if ms >= 0x1F4 {
        tm.0[SEC] += 1;
    }
    let v = mktime(m, &mut tm)?;
    if t != 0 {
        m.w32(t, v);
    }
    Some(v)
}

/// B8C2E: `t` broken down in local time into `tm`.
pub fn localtime_r(m: &Machine, t: u32, tm: &mut Tm) -> Option<()> {
    tzset(m)?;
    let tz = m.r32(TIMEZONE) as i32;
    breakdown(m, 0x63DF, t, tz, tm);
    if is_dst(m, tm)? != 0 {
        breakdown(m, 0x63DF, t, tz.wrapping_sub(m.r32(DST_SHIFT) as i32), tm);
    }
    Some(())
}

/// B6EC4: two digits of `v` (v / 10 and v % 10, as idiv gives them).
fn two(m: &mut Machine, at: u32, v: i32) {
    m.w8(at, ((v / 10) as u8).wrapping_add(b'0'));
    m.w8(at + 1, ((v % 10) as u8).wrapping_add(b'0'));
}

/// B6EF7 asctime into `buf`: "Sun Sep  1 12:00:00 1996\n".
pub fn asctime(m: &mut Machine, tm: &Tm, buf: u32) -> u32 {
    let w = tm.0[WDAY] as u32;
    for (i, t) in [0x17_8760u32, 0x17_8767, 0x17_876E].into_iter().enumerate() {
        let c = m.r8(w.wrapping_add(t));
        m.w8(buf + i as u32, c);
    }
    m.w8(buf + 3, b' ');
    let mo = tm.0[MON] as u32;
    for (i, t) in [0x17_873Cu32, 0x17_8748, 0x17_8754].into_iter().enumerate() {
        let c = m.r8(mo.wrapping_add(t));
        m.w8(buf + 4 + i as u32, c);
    }
    m.w8(buf + 7, b' ');
    two(m, buf + 8, tm.0[MDAY]);
    if m.r8(buf + 8) == b'0' {
        m.w8(buf + 8, b' ');
    }
    m.w8(buf + 10, b' ');
    two(m, buf + 11, tm.0[HOUR]);
    m.w8(buf + 13, b':');
    two(m, buf + 14, tm.0[MIN]);
    m.w8(buf + 16, b':');
    two(m, buf + 17, tm.0[SEC]);
    m.w8(buf + 19, b' ');
    let y = tm.0[YEAR];
    two(m, buf + 20, y / 100 + 19);
    two(m, buf + 22, y % 100);
    m.w8(buf + 24, b'\n');
    m.w8(buf + 25, 0);
    buf
}

/// B6FF9 ctime(t): localtime into 1AD4C0, asctime into 1AD4A0.
pub fn ctime(m: &mut Machine, t: u32) -> Option<u32> {
    let v = m.r32(t);
    let mut tm = Tm::load(m, LOCAL_TM);
    localtime_r(m, v, &mut tm)?;
    tm.store(m, LOCAL_TM);
    Some(asctime(m, &tm, ASCTIME))
}

// ---- the memory checker's report ------------------------------------

/// Where the port keeps what the original builds on its stack (no compared
/// state lives there; below printf.rs's SCRATCH_VA).
const SCRATCH: u32 = 0x3E_D000;

/// [188A43]: the checker's options; bit 10h log to a file, 20h commit
/// (flush) each write.
const OPTIONS: u32 = 0x18_8A43;
const OPTIONS0: u32 = 0x18_8A42;
/// The log: [1AD3D4] its FILE, [1AD3D8] whether its header was written.
const LOG: u32 = 0x1A_D3D4;
const LOG_STARTED: u32 = 0x1A_D3D8;
const STDERR: u32 = 0x18_90BC;
/// The handler a report goes to ([189330]): the runtime's ADE60, or the
/// game's empty 9DBF9 once main installs it.
pub const HANDLER: u32 = 0x18_9330;

fn args(m: &mut Machine, at: u32, vals: &[u32]) -> u32 {
    for (i, &v) in vals.iter().enumerate() {
        m.w32(at + 4 * i as u32, v);
    }
    at
}

/// A0F5C on values (the header's lines; the pointers are all good).
fn sprintf_v(m: &mut Machine, buf: u32, fmt: u32, vals: &[u32]) -> Option<u32> {
    let va = args(m, SCRATCH + 0xF00, vals);
    crate::printf::sprintf(m, buf, fmt, va)
}

/// AC39E: the checker's own sprintf (no checks).
fn sprintf_raw(m: &mut Machine, buf: u32, fmt: u32, vals: &[u32]) -> Option<u32> {
    let va = args(m, SCRATCH + 0xF40, vals);
    crate::printf::vsprintf(m, buf, fmt, va)
}

fn log(m: &Machine) -> u32 {
    m.r32(LOG)
}

fn on(m: &Machine, at: u32, bit: u8) -> bool {
    m.r8(at) & bit != 0
}

fn yes(c: bool, t: u32, f: u32) -> u32 {
    if c { t } else { f }
}

const ON: u32 = 0x17_7D17;
const OFF: u32 = 0x17_7D1A;
const YES: u32 = 0x17_7D87;
const NO: u32 = 0x17_7D8B;

/// AAE54 / AAE74: a line of the log indented 2 / 5.
fn line(m: &mut Machine, indent: u32, s: u32) {
    let fp = log(m);
    crate::stdio::fputs(m, indent, fp);
    crate::stdio::fputs(m, s, fp);
}

fn line2(m: &mut Machine, s: u32) {
    line(m, 0x17_7C10, s);
}

fn line5(m: &mut Machine, s: u32) {
    line(m, 0x17_7C13, s);
}

/// AB574: flush the log (commit mode).
fn commit(m: &mut Machine) {
    if on(m, OPTIONS, 0x10) && log(m) != 0 {
        crate::stdio::flush(m, log(m));
    }
}

/// AAEAD: open the log ([18D954], MEMCHECK.LOG, for writing; stderr if it
/// will not open) and write its header: the time, the program and its
/// command line, and the checker's settings.
fn log_header(m: &mut Machine) -> Option<()> {
    if !on(m, OPTIONS, 0x10) {
        return Some(());
    }
    m.w8(LOG_STARTED, 1);
    // AAE83
    let fp = crate::stdio::fopen(m, m.r32(0x18_D954), 0x17_7C19)?;
    m.w32(LOG, fp);
    if fp == 0 {
        m.w32(LOG, STDERR);
        return Some(());
    }
    let buf = SCRATCH;
    let t = SCRATCH + 0x200;
    let v = time(m, 0)?;
    m.w32(t, v);
    let when = ctime(m, t)?;
    sprintf_v(m, buf, 0x17_7C1B, &[when])?;
    let fp = log(m);
    crate::stdio::fputs(m, buf, fp);
    line2(m, 0x17_7C4B);
    if m.r32(0x18_8A00) != 0 {
        let prog = m.r32(m.r32(0x18_8A00));
        sprintf_v(m, buf, 0x17_7C8C, &[prog])?;
        line2(m, buf);
        let argc = m.r32(0x18_89FC) as i32;
        if argc > 1 {
            line5(m, 0x17_7C99);
            for i in 1..argc as u32 {
                let fp = log(m);
                crate::stdio::fputs(m, 0x17_7CA7, fp);
                let a = m.r32(m.r32(0x18_8A00) + 4 * i);
                let fp = log(m);
                crate::stdio::fputs(m, a, fp);
            }
            let fp = log(m);
            crate::stdio::fputs(m, 0x17_7CA9, fp);
        }
        sprintf_v(m, buf, 0x17_7CC0, &[0x17_7CB0, 0x17_7CAB])?;
        line5(m, buf);
    }
    sprintf_v(m, buf, 0x17_7CEE, &[0x17_7CD8])?;
    line5(m, buf);
    line2(m, 0x17_7CFC);
    let far = yes(on(m, OPTIONS0, 8), ON, OFF);
    sprintf_v(m, buf, 0x17_7D1E, &[far, m.r16(0x18_8A4A) as u32])?;
    line5(m, buf);
    let near = yes(on(m, OPTIONS0, 0x10), ON, OFF);
    sprintf_v(m, buf, 0x17_7D4A, &[near, m.r16(0x18_8A48) as u32])?;
    line5(m, buf);
    line2(m, 0x17_7D76);
    let len = m.r32(0x1A_A6E4).wrapping_sub(m.r32(0x1A_A6E8));
    let std = yes(on(m, OPTIONS0, 0x20), YES, NO);
    sprintf_v(m, buf, 0x17_7D8E, &[len, len, std])?;
    line5(m, buf);
    let prof = yes(on(m, OPTIONS, 8), YES, NO);
    sprintf_v(m, buf, 0x17_7DC2, &[prof])?;
    line5(m, buf);
    let (zone, freq) = (SCRATCH + 0x300, SCRATCH + 0x340);
    if on(m, OPTIONS, 8) {
        sprintf_v(m, zone, 0x17_7DD7, &[m.r16(0x18_8A72) as u32])?;
        sprintf_v(m, freq, 0x17_7DE0, &[m.r16(0x18_8A74) as u32])?;
    } else {
        strcpy(m, zone, 0x17_7DE3);
        strcpy(m, freq, 0x17_7DE3);
    }
    sprintf_v(m, buf, 0x17_7DE7, &[zone, freq])?;
    line5(m, buf);
    let apv = yes(on(m, OPTIONS, 0x80), ON, OFF);
    sprintf_v(m, buf, 0x17_7E16, &[apv])?;
    line2(m, buf);
    if on(m, OPTIONS, 0x80) {
        let heap = yes(m.r8(0x18_D85C) != 0, YES, NO);
        let code = yes(m.r8(0x18_D958) != 0, YES, NO);
        sprintf_v(m, buf, 0x17_7E37, &[heap, code])?;
        line5(m, buf);
    }
    line2(m, 0x17_7E63);
    let auto = yes(on(m, OPTIONS0, 0x40), ON, OFF);
    let fast = yes(on(m, OPTIONS0, 2), ON, OFF);
    let writes = yes(on(m, OPTIONS, 0x20), 0x17_7E73, 0x17_7E7A);
    sprintf_v(m, buf, 0x17_7E80, &[auto, fast, writes])?;
    line5(m, buf);
    let rocket = yes(on(m, OPTIONS, 1), 0x17_7EB2, 0x17_7EB7);
    sprintf_v(m, buf, 0x17_7EBE, &[m.r32(0x18_D95C), rocket])?;
    line5(m, buf);
    let clear = yes(on(m, OPTIONS0, 0x80), YES, NO);
    sprintf_v(m, buf, 0x17_7EDC, &[clear, m.r8(0x18_8A76) as u32])?;
    line5(m, buf);
    let exc = yes(m.r32(0x18_929C) != 0, ON, OFF);
    sprintf_v(m, buf, 0x17_7F0C, &[exc])?;
    line2(m, buf);
    strcpy(m, buf, 0x17_7F24);
    let one = SCRATCH + 0x380;
    let mut k = 0;
    let mut at = 0x18_92F4;
    while m.r8(at) != 0xFF {
        sprintf_v(m, one, 0x17_7F39, &[m.r8(at) as u32])?;
        crate::cstring::strcat_mc(m, buf, one);
        at += 7;
        k += 1;
    }
    if k == 0 {
        crate::cstring::strcat_mc(m, buf, 0x17_7F40);
    }
    crate::cstring::strcat_mc(m, buf, 0x17_7CA9);
    line5(m, buf);
    // B700B: the build line through AB48F
    log_printf(m, 0x17_82A4, &[0x17_8298])?;
    line2(m, 0x17_7F45);
    if on(m, OPTIONS, 0x20) {
        commit(m);
    }
    Some(())
}

/// AB48F: a formatted line to the log; 1 if there is no log.
fn log_printf(m: &mut Machine, fmt: u32, vals: &[u32]) -> Option<u32> {
    if !on(m, OPTIONS, 0x10) {
        return Some(1);
    }
    if m.r8(LOG_STARTED) == 0 {
        log_header(m)?;
    }
    if log(m) != 0 {
        let text = SCRATCH + 0x400;
        let va = args(m, SCRATCH + 0xF80, vals);
        crate::printf::vsprintf(m, text, fmt, va)?;
        log_line(m, text)?;
    }
    Some((log(m) == 0) as u32)
}

/// fprintf(log, "%s\n", text), committed in commit mode.
fn log_line(m: &mut Machine, text: u32) -> Option<()> {
    let fp = log(m);
    let va = args(m, SCRATCH + 0xFC0, &[text]);
    crate::stdio::vfprintf(m, fp, 0x17_7F8B, va)?;
    if on(m, OPTIONS, 0x20) {
        commit(m);
    }
    Some(())
}

/// AB521: a message to the log, its header first.
fn log_message(m: &mut Machine, msg: u32) -> Option<()> {
    if !on(m, OPTIONS, 0x10) {
        return Some(());
    }
    if m.r8(LOG_STARTED) == 0 {
        log_header(m)?;
    }
    if log(m) != 0 {
        log_line(m, msg)?;
    }
    Some(())
}

/// A3722: the message to the handler at [189330] (not again while one
/// runs). The runtime's ADE60 (B7622) prints it to stdout (B8EB5: printf
/// "%s\n"); with the checker on it goes on to report the call stack -
/// unported, None. The game's 9DBF9 does nothing; any other, None.
fn handle(m: &mut Machine, msg: u32) -> Option<()> {
    if m.r8(0x18_932C) != 0 {
        return Some(());
    }
    m.w8(0x18_932C, 1);
    let busy = m.r8(0x18_8ACE);
    if busy != 0 {
        m.w8(0x18_8ACE, busy - 1);
    }
    match m.r32(HANDLER) {
        0xA_DE60 => {
            let va = args(m, SCRATCH + 0xFE0, &[msg]);
            crate::stdio::printf(m, 0x17_8618, va)?;
            if m.r8(crate::heap::MC_ENABLED) != 0 {
                return None;
            }
        }
        0x9_DBF9 => {}
        _ => return None,
    }
    m.w8(0x18_932C, 0);
    Some(())
}

/// A375B: report `fmt` with its arguments: formatted, its first letter
/// made a capital, logged (not again while a log write runs), handled.
fn report(m: &mut Machine, fmt: u32, vals: &[u32]) -> Option<()> {
    let (copy, msg) = (SCRATCH + 0x500, SCRATCH + 0x700);
    strcpy(m, copy, fmt);
    let va = args(m, SCRATCH + 0xFA0, vals);
    crate::printf::vsprintf(m, msg, copy, va)?;
    let c = m.r8(msg);
    if c.is_ascii_lowercase() {
        m.w8(msg, toupper(c as u32) as u8);
    }
    if m.r8(0x18_932D) == 0 {
        m.w8(0x18_932D, 1);
        log_message(m, msg)?;
        m.w8(0x18_932D, 0);
    }
    handle(m, msg)
}

/// A926C: note the checker's error `code` ([188AAE]; bit code-1 of
/// [188AB2]).
fn set_error(m: &mut Machine, code: u32) {
    m.w32(0x18_8AAE, code);
    let bits = if code == 0 { 0 } else { 1u32 << ((code - 1) & 0x1F) };
    m.w32(0x18_8AB2, m.r32(0x18_8AB2) | bits);
}

/// A915F: where the checker is, into 1AD380: the operation's name (at
/// most 13h characters, into 1AA6A8), "after" / "within" / "at", and the
/// call site ("FILE(line)", the file without its directory; "startup"
/// with no line).
fn site(m: &mut Machine) -> Option<u32> {
    let site = SCRATCH + 0x800;
    // A8E21: the file's name past its last backslash (strlen's low byte)
    let file = m.r32(0x18_8AA4);
    let mut n = strlen(m, file) & 0xFF;
    let mut at = file.wrapping_add(n);
    while n != 0 {
        at = at.wrapping_sub(1);
        n -= 1;
        if m.r8(at) == b'\\' {
            n += 1;
            break;
        }
    }
    let base = file.wrapping_add(n);
    let line = m.r32(0x18_8AA8);
    sprintf_raw(m, site, if line != 0 { 0x17_7BA4 } else { 0x17_7BAB }, &[base, line])?;
    // A9110
    let when = if m.r8(0x18_8AAD) == 0 {
        m.r32(0x18_D697)
    } else if m.r8(crate::heap::MC_NEST) > 1 {
        m.r32(0x18_D6A7)
    } else {
        m.r32(0x18_D69B)
    };
    // 9DA64
    let op = m.r8(0x18_8AAC) as u32;
    let name = m.r32(op * 4 + 0x18_8F01);
    let k = strlen(m, name).min(0x13);
    for i in 0..k {
        let c = m.r8(name.wrapping_add(i));
        m.w8(0x1A_A6A8 + i, c);
    }
    m.w8(0x1A_A6A8 + k, 0);
    sprintf_raw(m, 0x1A_D380, 0x17_7BB3, &[0x1A_A6A8, when, site])?;
    Some(0x1A_D380)
}

/// A88CD: a pointer below 10h is reported ("... invalid `what` ptr ...
/// (GPF)", error 0Eh); whether it was.
pub fn check_pointer(m: &mut Machine, what: u32, ptr: u32) -> Option<bool> {
    if ptr >= 0x10 {
        return Some(false);
    }
    set_error(m, 0xE);
    let at = site(m)?;
    let fmt = m.r32(0x18_D70F);
    report(m, fmt, &[at, what, ptr])?;
    Some(true)
}
