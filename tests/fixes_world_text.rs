//! The fix-world-text fixes (docs/fixes.md), each case run both ways: the
//! fix off gives the original's result - its recorded vectors where they
//! hold the case (gen_calendar.py), else harness/confirm_fixes.py's run of
//! FALL.EXE - and the fix on the corrected one.
use daggerfall::calendar::{DAY, MONTH, date_string, holiday_index, holiday_name};
use daggerfall::fixes;
use daggerfall::guild::{PLAYER_OBJECT, membership, membership_of_faction};
use daggerfall::machine::Machine;
mod common;

fn date(m: &mut Machine, t: u32) -> String {
    const BUF: u32 = 0x30_0000;
    m.mem[BUF as usize..BUF as usize + 64].fill(0);
    date_string(m, t, BUF).unwrap();
    m.mem[BUF as usize..].iter().take_while(|&&b| b != 0).map(|&b| b as char).collect()
}

fn cstr(m: &Machine, a: u32) -> String {
    m.mem[a as usize..].iter().take_while(|&&b| b != 0).map(|&b| b as char).collect()
}

/// DateSuffix (4AA7D): off, the original's "21th".."23th" (calendar.txt's
/// recorded cases, e.g. `date db0c3c88` "22th of Sun's Dawn", replayed
/// here); on, 21st, 22nd, 23rd, with 11th..13th and the rest unchanged.
#[test]
fn date_suffix() {
    let Some(mut m) = common::machine() else { return };
    let recorded = common::vectors("calendar.txt").lines().filter(|l| l.starts_with("date "));
    let mut buggy = 0;
    for line in recorded {
        let (head, want) = line.split_once(" | ").unwrap();
        let t = common::hex(head.split(' ').nth(1).unwrap());
        let text: String = want.split(' ').nth(1).unwrap().as_bytes().chunks(2)
            .map(|c| u8::from_str_radix(std::str::from_utf8(c).unwrap(), 16).unwrap() as char)
            .collect();
        m.fixes = 0;
        assert_eq!(date(&mut m, t), text, "off: the original's {line}");
        buggy += ["21th", "22th", "23th"].iter().any(|s| text.starts_with(s)) as u32;
    }
    assert!(buggy > 0, "the recorded cases hold the bug");
    m.fixes = 1 << fixes::DATE_SUFFIX.bit;
    let want = [(1, "1st"), (2, "2nd"), (3, "3rd"), (4, "4th"), (11, "11th"), (12, "12th"), (13, "13th"),
        (20, "20th"), (21, "21st"), (22, "22nd"), (23, "23rd"), (24, "24th"), (30, "30th")];
    for (day, suffix) in want {
        let got = date(&mut m, (day - 1) * DAY + 2 * MONTH);
        assert!(got.starts_with(&format!("{suffix} of ")), "on: day {day}: {got}");
    }
}

/// HolidayNeverNamed (4A8DB): off, 0 for every region and day (calendar.txt's
/// 4000 recorded `hindex` cases all answer 0; confirm_fixes.py `holiday`:
/// 248 of 248); on, the latest holiday of the region or everywhere on or
/// before the day.
#[test]
fn holiday_named() {
    let Some(mut m) = common::machine() else { return };
    let mut cases = 0;
    for line in common::vectors("calendar.txt").lines().filter(|l| l.starts_with("hindex ")) {
        let (head, want) = line.split_once(" | ").unwrap();
        let h: Vec<u32> = head.split(' ').skip(1).map(common::hex).collect();
        m.fixes = 0;
        assert_eq!(format!("{:x}", holiday_index(&m, h[0], h[1])), want, "off: {line}");
        assert_eq!(want, "0");
        cases += 1;
    }
    assert_eq!(cases, 4000);
    m.fixes = 1 << fixes::HOLIDAY_NEVER_NAMED.bit;
    let on = |m: &Machine, day: u32, region: u32| cstr(m, holiday_name(m, (day - 1) * DAY, region));
    // region 2 has only everywhere's: New Life (day 1), Hearts Day (46),
    // First Harvest (67) ... North Wind's Festival (345)
    assert_eq!(on(&m, 1, 2), "New Life");
    assert_eq!(on(&m, 50, 2), "Hearts Day");
    assert_eq!(on(&m, 87, 2), "First Harvest");
    assert_eq!(on(&m, 350, 2), "North Wind's Festival");
    // region 0's own (table byte 1) among them: Ovank'a (12), Festival
    // of Blades (86), Baranth Do (348); region 18h's Scour Day (2), Mad
    // Pelagius (32), Flower Day (85); region 17h's Saturalia (355)
    assert_eq!(on(&m, 12, 0), "Ovank'a");
    assert_eq!(on(&m, 87, 0), "Festival of Blades");
    assert_eq!(on(&m, 350, 0), "Baranth Do");
    assert_eq!(on(&m, 2, 0x18), "Scour Day");
    assert_eq!(on(&m, 40, 0x18), "Mad Pelagius");
    assert_eq!(on(&m, 85, 0x18), "Flower Day");
    assert_eq!(on(&m, 355, 0x17), "Saturalia");
    // from day 356 (past 163h, the original's own bound) 0 as before
    assert_eq!(holiday_index(&m, 355 * DAY, 0x17), 0);
}

const PO: u32 = 0x30_7000;
const MEMBERSHIP: u32 = 0x30_7400;

fn member(m: &mut Machine, guild: u8) {
    m.mem[PO as usize..PO as usize + 0x100].fill(0);
    m.mem[MEMBERSHIP as usize..MEMBERSHIP as usize + 0x100].fill(0);
    m.w32(PO + 0x3F, MEMBERSHIP);
    m.w8(MEMBERSHIP, 0xA);
    m.w8(MEMBERSHIP + 0x49, guild);
    m.w16(MEMBERSHIP + 0x4A, 0x1234);
    m.w8(MEMBERSHIP + 0x47, 5);
    m.w32(PLAYER_OBJECT, PO);
}

/// GuildByteSign (702A0 / 70191): off, a temple's membership (guild bytes
/// 8Eh..95h, 70EC0; made by joining at the hall, 6D91A) is never found -
/// confirm_fixes.py `guild_byte`: 11h found, 91h and 95h not; on, it is.
/// FFh, 70239's "no guild" key, matches nothing either way.
#[test]
fn guild_byte() {
    let Some(mut m) = common::machine() else { return };
    for (fix, guild, found) in [(false, 0x11, true), (false, 0x91, false), (false, 0x95, false),
        (true, 0x11, true), (true, 0x91, true), (true, 0x95, true), (true, 0x8E, true)] {
        m.fixes = if fix { 1 << fixes::GUILD_BYTE_SIGN.bit } else { 0 };
        member(&mut m, guild);
        let got = membership(&mut m, guild as u32);
        assert_eq!(got, if found { MEMBERSHIP + 0x47 } else { 0 }, "fix {fix}, guild {guild:x}");
    }
    for fix in [false, true] {
        m.fixes = if fix { 1 << fixes::GUILD_BYTE_SIGN.bit } else { 0 };
        member(&mut m, 0xFF);
        assert_eq!(membership_of_faction(&mut m, 0x4321), 0, "fix {fix}: FFh's byte, another faction");
        assert_eq!(membership_of_faction(&mut m, 0x1234), MEMBERSHIP + 0x47, "fix {fix}: by the faction word");
    }
}
