//! parse.c: the text expander that fills game text in (4633F), and the
//! handlers of its %codes.
//!
//! In the source text:
//! - `%code` (letters and digits after the %): the code is looked up in
//!   the table for its first letter (count words at 17C4F2, arrays of
//!   9-byte entries - a 5-byte name, then the handler - at 17C47E). The
//!   handler returns a string, copied into the output. A code that
//!   matches nothing writes nothing (the % and the code are dropped). A %
//!   before anything but a letter or digit is plain text. Upper-case
//!   letters and digits index the tables past their 26 entries (kept: they
//!   read whatever lies there). `%z` takes three characters and then a
//!   number into [199734] (no z codes exist).
//! - `_name_`, `__name_`, `=name_`, `==name_`, `_a`b_`: a quest symbol
//!   (2CE9E, a hook) by the name's hash 998C8 and the leading run
//!   (10h per extra _, 1 per =); its text is copied in. The name runs to
//!   the next _ (or `) with no regard for the end of the text (kept).
//!
//! The expander takes a rand() first (into [19972C], which handlers use to
//! seed names). Handlers write numbers and built text into 190FE4.
//!
//! Ported handlers are listed in text_ported.txt (the generators read it);
//! those that read NAMEGEN.DAT or name buildings (text_session.txt) are
//! checked on a booted session with the disk tables (gen_textnames.py).
//! Region-faction codes (rt, t, tgm, lt1, lt2, rn) go through politics.rs's
//! 191DA. TEXT.RSC's records (4A6B5 through text.c's 3D412 and 3D9B1, at
//! the end) are behind %n (a named person) and the quest lists q1..q12b
//! (4A044); those handlers are in text_rsc.txt too, checked with TEXT.RSC
//! open (gen_textrsc.py). %hnt and %hnt2 give the conversation's answer
//! (1664A, ported as talk::hint) through TextHooks::hint, so only hooks
//! with a conversation have them (src/text_talk_ported.txt, gen_talk.py).
//! %sp (37856) opens the spellmaker's name entry (8C566's text field,
//! then the message box 3EC2A, whose EAX is the text:
//! spellmaker::name_entry) through TextHooks::spell_name, so only hooks
//! with the box have it. Any other gives None. A handler returning a pointer
//! below 1000 goes to the fatal error box (None: the game ended).

use crate::calendar::{date_string, holiday_index};
use crate::character::atoi;
use crate::faction;
use crate::guild::membership_bits;
use crate::money::carried_weight;
use crate::qinit::{building_kind, building_record};
use crate::random::range;
use crate::cstring::{memcpy_at, strcat_at, strchr, strcpy_at, strlen};
use crate::heap::mc_site;
use crate::machine::{MEM_TOP, Machine};
use crate::names;
use crate::politics::region_faction;
use crate::printf::sprintf_args;
use crate::random::{rand, srand};

const CTYPE: u32 = 0x17_8630;
const COUNTS: u32 = 0x17_C4F2;
const ARRAYS: u32 = 0x17_C47E;
const PARSE_C: u32 = 0x17_110C;
pub const WORK: u32 = 0x19_0FE4;
pub const OUT_START: u32 = 0x19_9730;
pub const SEED: u32 = 0x19_972C;
pub const Z_NUMBER: u32 = 0x19_9734;
const ABORT: u32 = 0x19_9738;

pub trait TextHooks {
    /// 2CE9E: the text of quest symbol `name` (hash), kind `kind`, second
    /// name `other` (0 if none); None where the original faults.
    fn quest_symbol(&mut self, m: &mut Machine, name: u32, kind: u32, other: u32) -> Option<u32>;
    /// 342E3: the person keeping building record `building` (0: nobody).
    fn building_npc(&mut self, m: &mut Machine, building: u32) -> u32;
    /// 50069: the fatal error box's message (Machine::fatal_box ends the
    /// game); a handler gave no text. Nothing by default (`engine::noop`).
    fn error(&mut self, _m: &mut Machine, _msg: u32) {
        crate::engine::noop(0x5_0069);
    }
    /// 1664A (%hnt, %hnt2): the conversation's answer to its topic said
    /// into 190FE4 (talk::hint, `alt` its second answer); None by default:
    /// hooks without a conversation leave the code unported.
    fn hint(&mut self, _m: &mut Machine, _alt: u32) -> Option<u32> {
        crate::engine::noop(0x1_664A);
        None
    }
    /// 37856 (%sp): the spellmaker's name entry (spellmaker::name_entry:
    /// 8C566's text field, then the box 3EC2A, whose EAX is the text);
    /// None by default: hooks without the box leave the code unported.
    fn spell_name(&mut self, _m: &mut Machine) -> Option<u32> {
        crate::engine::noop(0x3_7856);
        None
    }
    /// 3D412's directory size is read (2 bytes) into a stack local
    /// [ebp-18h]: where the read gives less, the original takes whatever
    /// that slot held - stale stack the port doesn't keep. This is the
    /// slot's word before the read (generators capture it at 3D43Ah); by
    /// default the port's stand-in slot as it is.
    fn dir_stale(&mut self, m: &mut Machine) -> u16 {
        m.r16(DIR_SIZE)
    }
}

/// 4A8B6(id): the building record of `id` - a stub that always answers 0.
pub fn no_building() -> u32 {
    0
}

fn ok(m: &Machine, a: u32, n: u32) -> Option<()> {
    if a as u64 + n as u64 <= MEM_TOP as u64 {
        return Some(());
    }
    // the original's access faults here: touch the first byte past the
    // address space so the guard's fault latches (a bare None would be a
    // stop the original doesn't make)
    m.r8(if a >= MEM_TOP { a } else { MEM_TOP });
    None
}

/// 494E1: a faction's title text: by its name byte (+2) from the table at
/// 1837B4, else its parent's, else the default ([1837E0]).
fn faction_title(m: &Machine, f: u32) -> u32 {
    let by = |m: &Machine, b: u8| m.r32(0x18_37B4 + 4 * b as u32);
    if f == 0 {
        return m.r32(0x18_37E0);
    }
    if m.r8(f + 2) != 0 {
        return by(m, m.r8(f + 2));
    }
    let p = m.r32(f + 0x58);
    if p == 0 || m.r8(p + 2) == 0 {
        return m.r32(0x18_37E0);
    }
    by(m, m.r8(p + 2))
}

/// The handlers' 4A6B5 call: TEXT.RSC's record `id` into 190FE4.
fn record(m: &mut Machine, h: &mut impl TextHooks, id: u32) -> Option<u32> {
    text_record(m, h, id, 0, 0)?;
    Some(WORK)
}

/// A faction's name (192EE + 3; 3 when there is none, which the
/// expander's error box catches).
fn faction_name(m: &Machine, id: u32) -> u32 {
    faction::find(m, id).wrapping_add(3)
}

/// An item's template (the 30h-byte records at 17D22A, by group +20 and
/// kind +22 through the table at 185F88).
fn template(m: &Machine, item: u32) -> u32 {
    let g = m.r16(item + 0x20) as u32;
    let k = m.r16(item + 0x22) as u32;
    let at = m.r32(0x18_5F88u32.wrapping_add(g * 4)).wrapping_add(k * 2);
    (m.r16(at) as i16 as i32 as u32).wrapping_mul(0x30).wrapping_add(0x17_D22A)
}

/// 4A56A: item `o`'s name: kind 1Ah (+43) its own text, an item without
/// bit 20h of +2A its template's name (both into 190FE4, whatever `dst`);
/// else its own text into `dst` with each '%' (and the two characters
/// after it) replaced by the template's name.
fn item_name(m: &mut Machine, o: u32, dst: u32) -> Option<()> {
    if m.r16(o + 0x43) as i16 == 0x1A {
        strcpy_at(m, WORK, o, 0x800, PARSE_C, 0x7AF);
        return Some(());
    }
    if m.r16(o + 0x2A) & 0x20 == 0 {
        let t = template(m, o);
        strcpy_at(m, WORK, t, 0x800, PARSE_C, 0x7B5);
        return Some(());
    }
    let (mut i, mut out) = (0u32, dst);
    loop {
        ok(m, o.wrapping_add(i), 1)?;
        let c = m.r8(o + i);
        if c == 0 {
            break;
        }
        if c == b'%' {
            let t = template(m, o);
            strcpy_at(m, out, t, 4, PARSE_C, 0x7BD);
            out = out.wrapping_add(strlen(m, out));
            i += 3;
        } else {
            m.w8(out, c);
            out += 1;
            i += 1;
        }
    }
    m.w8(out, 0);
    Some(())
}

/// 4CF37: a weapon's material bonus: of its metal (+36) when its kind of
/// material (+37) is 2, plus 2Dh; else of that kind.
fn material_bonus(m: &Machine, item: u32) -> i32 {
    if m.r8(item + 0x37) == 2 {
        m.r16(0x17_CF72 + 2 * m.r8(item + 0x36) as u32) as i16 as i32 + 0x2D
    } else {
        m.r16(0x18_5128 + 2 * m.r8(item + 0x37) as u32) as i16 as i32
    }
}

/// 4A0C0: the name (8BD50) of a building of `kind` in the town's list
/// ([195BDC] +2B, +29 records of 1Ah): none counted, the blank; one, the
/// list's first record whatever its kind; more, a roll 1..count - but the
/// search stops at the first of the kind each time (kept): always it.
fn building_of_kind(m: &mut Machine, h: &mut impl TextHooks, kind: u32) -> Option<u32> {
    let town = m.r32(0x19_5BDC);
    let mut p = m.r32(town + 0x2B);
    let mut count = 0u32;
    let mut i = 0u32;
    while (i as u16 as i16 as i32) < m.r16(town + 0x29) as i32 {
        ok(m, p.wrapping_add(0x18), 1)?;
        if m.r8(p + 0x18) as u32 == kind & 0xFFFF {
            count += 1;
        }
        i += 1;
        p = p.wrapping_add(0x1A);
    }
    if count as u16 == 0 {
        return Some(m.r32(BLANK));
    }
    let mut c = if count as u16 as i16 == 1 { 0 } else { (range(m, 0, count as u16 as i16 as i32 - 1)? + 1) as u32 };
    let mut p = m.r32(m.r32(0x19_5BDC) + 0x2B);
    while c as u16 != 0 {
        loop {
            ok(m, p, 0x1A)?;
            if m.r8(p + 0x18) as u32 == kind & 0xFFFF {
                break;
            }
            p = p.wrapping_add(0x1A);
        }
        c = c.wrapping_sub(1);
    }
    names::building_name(m, h, p)
}

/// 14BC00 (XnGine): the integer square root by bisection over the bits
/// below the highest set one (at most 15); bsr of 0 leaves `prev`, the
/// register's old value (kept).
pub(crate) fn isqrt(v: u32, prev: u32) -> u32 {
    let top = if v == 0 { prev } else { 31 - v.leading_zeros() };
    let mut sh = top.wrapping_sub(1);
    if sh as i32 > 15 {
        sh = 15;
    }
    let mut bit = 1u32 << (sh & 31);
    let mut root = 0u32;
    while bit != 0 {
        let t = root.wrapping_add(bit);
        if t.wrapping_mul(t) as i32 <= v as i32 {
            root = t;
        }
        bit >>= 1;
    }
    root
}

/// 1372F3 (XnGine): the angle (0..7FFh) whose cosine (the table at
/// 150A00, 1.0 = 10000000h) is nearest `c`: a first guess from the table
/// at 15DC00, then a walk to where the cosine crosses `c`. None where the
/// walk never crosses (the original spins).
fn arccos(m: &Machine, c: u32) -> Option<u32> {
    let cos = |m: &Machine, i: u32| m.r32(0x15_0A00 + 4 * (i & 0x7FF)) as i32;
    let c = (c as i32).clamp(-0x1000_0000, 0x1000_0000);
    let idx = (c.wrapping_add(0x40000) >> 0x13).clamp(-0x200, 0x1FF);
    let a = m.r32(0x15_DC00u32.wrapping_add((idx * 4) as u32)).wrapping_add(0x600) & 0x7FF;
    if c == cos(m, a) {
        return Some(a);
    }
    let up = c > cos(m, a);
    let (mut lo, mut hi) = if up { (a, (a + 1) & 0x7FF) } else { (a.wrapping_sub(1) & 0x7FF, a) };
    for _ in 0..0x800 {
        let x = cos(m, lo);
        if x == c {
            return Some(lo);
        }
        let (dx, dy) = (x.wrapping_sub(c), cos(m, hi).wrapping_sub(c));
        if (dx ^ dy) < 0 {
            return Some(if dx.wrapping_abs() > dy.wrapping_abs() { hi } else { lo });
        }
        if up {
            lo = (lo + 1) & 0x7FF;
            hi = (hi + 1) & 0x7FF;
        } else {
            lo = lo.wrapping_sub(1) & 0x7FF;
            hi = hi.wrapping_sub(1) & 0x7FF;
        }
    }
    None
}

/// C808D (XnGine): the heading (0..7FFh) from (x0, z0) to (x1, z1): the
/// arccosine of dz / the distance (at least 8), turned for dx >= 0. A
/// quotient past 32 bits divides by zero's handler: 0.
pub fn heading(m: &Machine, x0: u32, z0: u32, x1: u32, z1: u32) -> Option<u32> {
    let dx = x1.wrapping_sub(x0);
    let dz = z1.wrapping_sub(z0);
    let sq = dx.wrapping_mul(dx).wrapping_add(dz.wrapping_mul(dz));
    let mut r = isqrt(sq, dz << 28);
    if r <= 8 {
        r = 8;
    }
    let q = ((dz as i32 as i64) << 28) / (r as i32 as i64);
    let q = if q < i32::MIN as i64 || q > i32::MAX as i64 { 0 } else { q as i32 as u32 };
    let a = arccos(m, q)?;
    Some(if dx as i32 >= 0 { 0x7FF - a } else { a })
}

/// 17AF9 (%1com): the person's comment on the topic, from the record
/// words at 179C7C (+4 per [1966B2]): when [1966AA] has bit 2, the second
/// word's record (with the first in [195F5C] while there is no answer
/// yet, [195D34] <= 0), else the word at 179C88 (+2 per).
fn comment(m: &mut Machine, h: &mut impl TextHooks) -> Option<u32> {
    let b = m.r8(0x19_66B2) as u32;
    if m.r16(0x19_66AA) & 2 != 0 {
        if m.r32(0x19_5D34) as i32 <= 0 {
            m.w16(0x19_5F5C, m.r16(0x17_9C7C + 4 * b));
        }
        text_record(m, h, m.r16(0x17_9C7E + 4 * b) as u32, 0, 0)?;
        m.w16(0x19_5F5C, 0);
    } else {
        text_record(m, h, m.r16(0x17_9C88 + 2 * b) as u32, 0, 0)?;
    }
    Some(WORK)
}

/// 57981: the name (+2F) of the first of the 80h spell records at
/// [195B04] (59h bytes) in use (+2F set) with id `id` (+49); else 17570A.
pub fn spell_name(m: &Machine, id: u8) -> u32 {
    for j in 0..0x80u32 {
        let rec = m.r32(0x19_5B04).wrapping_add(j * 0x59);
        if m.r8(rec + 0x2F) != 0 && m.r8(rec + 0x49) == id {
            return rec + 0x2F;
        }
    }
    0x17_570A
}

/// 58B76: a magic item's powers as text at 1913E4, a line a power: of
/// the ten (type +43, subtype +45 words, 4 apart; type -1 unused), the
/// type's name (types below 0Fh from 180A7A, the rest from 180ACE) and,
/// with a subtype, its name (a spell's for types 0..2, 1830E6's for 0Fh,
/// else the type's own table: 1857A1 / 18586F), then 175738; each line
/// built in 1903A4. Past the last one byte is skipped before the NUL
/// (kept). An item without bit 20h of +2A: 175723.
fn item_powers(m: &mut Machine, item: u32) -> Option<u32> {
    const FILE: u32 = 0x17_56A3;
    const LINE: u32 = 0x19_03A4;
    if m.r16(item + 0x2A) & 0x20 == 0 {
        return Some(0x17_5723);
    }
    let mut out = 0x19_13E4u32;
    for i in 0..10u32 {
        let e = m.r16(item + 0x43 + 4 * i) as i16 as i32;
        if e == -1 {
            continue;
        }
        let sub = m.r16(item + 0x45 + 4 * i) as i16 as i32;
        let low = e < 0xF;
        mc_site(m, FILE, if low { 0x468 } else { 0x473 });
        let names: u32 = if low { 0x18_0A7A } else { 0x18_0ACE };
        let name = m.r32(names.wrapping_add((e * 4) as u32));
        sprintf_args(m, LINE, 0x17_5734, &[name])?;
        if sub != -1 {
            let (src, line) = if low && e < 3 {
                (spell_name(m, m.r8(item + 0x45 + 4 * i)), 0x46C)
            } else if low {
                (m.r32(m.r32(0x18_57A1u32.wrapping_add((e * 4) as u32)).wrapping_add((sub * 4) as u32)), 0x46E)
            } else if e == 0xF {
                (m.r32(0x18_30E6u32.wrapping_add((sub * 4) as u32)), 0x477)
            } else {
                (m.r32(m.r32(0x18_586Fu32.wrapping_add((e * 4) as u32)).wrapping_add((sub * 4) as u32)), 0x479)
            };
            strcat_at(m, LINE, src, FILE, line, 0xA0);
        }
        strcat_at(m, LINE, 0x17_5738, FILE, 0x47C, 0xA0);
        strcpy_at(m, out, LINE, 4, FILE, 0x47D);
        out = out.wrapping_add(strlen(m, out));
    }
    m.w8(out.wrapping_add(1), 0);
    Some(0x19_13E4)
}

/// 998C8: a symbol name's hash (h = 2h + byte).
pub fn hash(m: &Machine, s: u32) -> u32 {
    let mut h = 0u32;
    let mut i: i16 = 0;
    while m.r8(s.wrapping_add(i as i32 as u32)) != 0 {
        h = h.wrapping_mul(2).wrapping_add(m.r8(s.wrapping_add(i as i32 as u32)) as u32);
        i = i.wrapping_add(1);
    }
    h
}

/// A1720 strcmp, as far as the expander uses it: equal or not.
fn str_eq(m: &Machine, a: u32, b: u32) -> Option<bool> {
    let mut i = 0u32;
    loop {
        ok(m, a.wrapping_add(i), 4)?;
        ok(m, b.wrapping_add(i), 4)?;
        let (x, y) = (m.r8(a + i), m.r8(b + i));
        if x != y {
            return Some(false);
        }
        if x == 0 {
            return Some(true);
        }
        i += 1;
    }
}

/// 4A231: `v` in decimal into `buf`, led by '+' when above zero; returns
/// buf.
pub(crate) fn plus(m: &mut Machine, v: i32, buf: u32) -> u32 {
    if v > 0 {
        m.w8(buf, b'+');
        itoa(m, v, buf + 1);
    } else {
        itoa(m, v, buf);
    }
    buf
}

/// 4A07F: a hero's name: the name `seed` gives (8B43B) in the name set of
/// the region at [190D1F] (signed), of `gender` (a byte).
fn hero_name(m: &mut Machine, seed: u32, gender: u8) -> Option<u32> {
    let region = m.r8(0x19_0D1F) as i8 as i32 as u32;
    let set = m.r8(0x18_41E3u32.wrapping_add(region));
    names::seeded_name(m, set, gender, seed)
}

/// A hero's word: the dword at `table` + 4 x the gender byte at `at`
/// (signed).
fn hero_word(m: &Machine, table: u32, at: u32) -> u32 {
    let g = m.r8(at) as i8 as i32 as u32;
    m.r32(table.wrapping_add(g.wrapping_mul(4)))
}

/// CE3E3: the word at `src` (up to a byte of 20h or below) copied to `dst`
/// with a NUL; returns its length.
fn copy_word(m: &mut Machine, dst: u32, src: u32) -> u32 {
    let mut n = 0u32;
    loop {
        let c = m.r8(src.wrapping_add(n));
        if c <= 0x20 {
            break;
        }
        m.w8(dst.wrapping_add(n), c);
        n += 1;
    }
    m.w8(dst.wrapping_add(n), 0);
    n
}

/// A0DD9 itoa (base 10, signed) into `buf`; returns buf.
pub(crate) fn itoa(m: &mut Machine, v: i32, buf: u32) -> u32 {
    let s = v.to_string();
    for (i, b) in s.bytes().chain([0]).enumerate() {
        m.w8(buf + i as u32, b);
    }
    buf
}

/// A0D8F utoa (base 10).
pub fn utoa(m: &mut Machine, v: u32, buf: u32) -> u32 {
    let s = v.to_string();
    for (i, b) in s.bytes().chain([0]).enumerate() {
        m.w8(buf + i as u32, b);
    }
    buf
}

const BLANK: u32 = 0x18_467C;
const REGIONS: u32 = 0x18_37E8;
const PLAYER: u32 = 0x19_5BE0;
const ITEM: u32 = 0x19_5A80;
const TARGET: u32 = 0x19_5AA8;
const NOTHING: u32 = 0x17_115C;
const HUMANOID: u32 = 0x17_1164;
const LOWER: u32 = 0x17_1185;
const HIGHER: u32 = 0x17_118B;
const UNCHANGED: u32 = 0x17_1192;

fn word(m: &Machine, a: u32) -> i32 {
    m.r16(a) as i16 as i32
}

fn player_word(m: &Machine, off: u32) -> i32 {
    word(m, m.r32(PLAYER) + off)
}

/// The byte of the advancement table at [178A0A] (signed).
fn adv(m: &Machine, scale: u32, off: u32) -> i32 {
    let base = m.r32(0x17_8A0A);
    m.r8(base.wrapping_add(m.r32(0x19_5F30).wrapping_mul(scale)).wrapping_add(off)) as i8 as i32
}

/// The byte at `off` of the advancement table's entry for [195F30] (a
/// word here, five bytes an entry; signed).
fn class_byte(m: &Machine, off: u32) -> i32 {
    let i = (m.r16(0x19_5F30) as i16 as i32).wrapping_mul(5) as u32;
    m.r8(i.wrapping_add(m.r32(0x17_8A0A)).wrapping_add(off)) as i8 as i32
}

/// The comparison handlers r1..r5 (49647..497BF).
fn compare(m: &Machine, off: u32, then: u32) -> u32 {
    let (now, was) = (player_word(m, off), word(m, then));
    if now < was {
        LOWER
    } else if was < now {
        HIGHER
    } else {
        UNCHANGED
    }
}

/// Clock fields as the handlers take them.
const CLOCK: u32 = 0x19_5BF4;
const WEEKDAYS: u32 = 0x17_CBC7;
const SUFFIXES: u32 = 0x17_CBE3;
const MONTHS: u32 = 0x17_CB97;

/// 47164 (%dat): "<weekday>, <day><suffix> of <month>" for the clock. The
/// weekday is the day of the year mod 7 (as the original computes it).
fn date(m: &mut Machine) -> Option<u32> {
    let d = (m.r32(CLOCK) % 518_400) / 1440;
    let (month, day, weekday) = (d / 30, d % 30, d % 7);
    mc_site(m, PARSE_C, 0x1AF);
    let args = [
        m.r32(WEEKDAYS + 4 * weekday),
        day + 1,
        m.r32(SUFFIXES + 4 * day.min(3)),
        m.r32(MONTHS + 4 * month),
    ];
    sprintf_args(m, WORK, 0x17_1134, &args)?;
    Some(WORK)
}

/// The name handlers' pattern: keep a rand() aside, seed the dice, make
/// a name (8B572), put the kept value back as the seed (the output, not
/// the old seed - as in seeded_name).
fn name_seeded(m: &mut Machine, seed: u32, set_gender: impl FnOnce(&mut Machine) -> (u8, u8)) -> Option<u32> {
    let saved = rand(m);
    srand(m, seed);
    let (set, gender) = set_gender(m);
    let r = names::make_name(m, set, gender)?;
    srand(m, saved);
    Some(r)
}

/// rand() & 1 for the gender, then rand() & 7 for the set (the original
/// evaluates the second argument first).
fn random_set_gender(m: &mut Machine) -> (u8, u8) {
    let g = (rand(m) & 1) as u8;
    let s = (rand(m) & 7) as u8;
    (s, g)
}

/// 476C1/47767/488C0: a faction's leader - the faction at `at` when it is
/// regional (7) with an individual (4) as its first child: that child's
/// name; else a name seeded from the faction at [19671C] (`seed_of`).
fn leader(m: &mut Machine, at: u32, twice: bool, seed_of: impl FnOnce(&Machine) -> u32) -> Option<u32> {
    let f = m.r32(at);
    ok(m, f, 0x58)?;
    if m.r8(f) == 7 && m.r32(f + 0x54) != 0 {
        let child = m.r32(f + 0x54);
        ok(m, child, 1)?; // the original faults on a wild child
        if m.r8(child) == 4 {
            return Some(child + 3);
        }
    }
    let mut saved = rand(m);
    if twice {
        saved = rand(m);
    }
    let seed = seed_of(m);
    srand(m, seed);
    let (s, g) = random_set_gender(m);
    let r = names::make_name(m, s, g)?;
    srand(m, saved);
    Some(r)
}

/// A handler by its address; None if not ported.
/// The %code handler at `at` run on its own (as 4633F calls it): its
/// text's address; None where it faults or the port lacks it.
pub fn code_handler(m: &mut Machine, h: &mut impl TextHooks, at: u32) -> Option<u32> {
    handler(m, h, at)
}

/// [196267], the race names and provinces are picked by (0 Breton and High
/// Rock, 1 Redguard and Hammerfell): never written, always 0 (kept). The fix
/// RegionNames takes the region's, from 1841E3 as the rulers' names do.
fn name_race(m: &Machine) -> u8 {
    if m.fix(&crate::fixes::REGION_NAMES) {
        return m.r8(0x18_41E3 + m.r8(0x19_6268) as u32);
    }
    m.r8(0x19_6267)
}

fn handler(m: &mut Machine, h: &mut impl TextHooks, at: u32) -> Option<u32> {
    let blank = m.r32(BLANK);
    let p = m.r32(PLAYER);
    let seed = m.r32(SEED);
    Some(match at {
        // q1..q12b: 4A044 with their list (q1's stub is 3 bytes shorter)
        0x4_8E1D => quest_list(m, h, 0)?,
        0x4_8E42..=0x4_9392 if (at - 0x4_8E42) % 0x28 == 0 => quest_list(m, h, (at - 0x4_8E42) / 0x28 + 1)?,
        // sprintf-made
        0x4_7164 => date(m)?,
        0x4_93DD => {
            // %qdt: the date of the clock kept at 190BE4
            let kept = m.r32(CLOCK);
            let t = m.r32(0x19_0BE4);
            m.w32(CLOCK, t);
            let r = date(m);
            m.w32(CLOCK, kept);
            r?
        }
        0x4_72F6 => {
            let b = m.r8(p + 0x223) as u32;
            mc_site(m, PARSE_C, 0x1C6);
            let args = [m.r32(0x18_426D + 4 * (b >> 4)), m.r32(0x18_42A1 + 4 * (b & 0xF))];
            sprintf_args(m, WORK, 0x17_114E, &args)?;
            WORK
        }
        0x4_7B8F => {
            let r = m.r32(CLOCK) % 1440;
            mc_site(m, PARSE_C, 0x2D8);
            sprintf_args(m, WORK, 0x17_1154, &[r / 60, r % 60])?;
            WORK
        }
        0x4_8A2E => {
            mc_site(m, PARSE_C, 0x485);
            let name = m.r32(0x19_5ACC).wrapping_add(0x43);
            sprintf_args(m, WORK, 0x17_1178, &[name])?;
            WORK
        }
        0x4_9BAD => {
            // %wdm: the weapon's damage range with its material's bonus -
            // a fifth of the material's word, where the blow 2D62F adds a
            // tenth (kept; `INFO_DAMAGE_RANGE` gives the blow's)
            let item = m.r32(ITEM);
            let k = m.r16(item + 0x22) as u32;
            let mat = m.r8(item + 0x36) as u32;
            let share = if m.fix(&crate::fixes::INFO_DAMAGE_RANGE) { 10 } else { 5 };
            let bonus = (m.r16(0x17_CF72 + 2 * mat) as i16 as i32) / share;
            let lo = ((m.r16(0x17_CF86 + 4 * k) as i16 as i32) + bonus).max(0);
            let hi = ((m.r16(0x17_CF88 + 4 * k) as i16 as i32) + bonus).max(0);
            mc_site(m, PARSE_C, 0x697);
            sprintf_args(m, WORK, 0x17_119C, &[lo as u32, hi as u32])?;
            WORK
        }
        // names from NAMEGEN.DAT
        0x4_697A => {
            let (s, g) = random_set_gender(m);
            names::make_name(m, s, g)?
        }
        0x4_6C62 => name_seeded(m, seed.wrapping_add(0xD81), |m| {
            (m.r8(m.r32(PLAYER) + 0x43), m.r8(0x19_0C78) & 1)
        })?,
        0x4_751E => name_seeded(m, seed, |m| ((rand(m) & 7) as u8, 1))?,
        0x4_7572 => name_seeded(m, seed.wrapping_add(0x7B), |m| ((rand(m) & 7) as u8, 1))?,
        0x4_84EA => name_seeded(m, seed.wrapping_add(0xD81), |m| ((rand(m) & 7) as u8, 0))?,
        0x4_8540 => name_seeded(m, seed.wrapping_add(0x2547), |m| ((rand(m) & 7) as u8, 0))?,
        0x4_8596 => {
            let s = m.r16(m.r32(0x19_5B30) + 0x4E) as u32;
            name_seeded(m, s, |m| {
                let g = (rand(m) & 1) as u8;
                (name_race(m), g)
            })?
        }
        0x4_76C1 | 0x4_881C => leader(m, 0x19_671C, false, |m| m.r32(m.r32(0x19_671C) + 0x27) & 0xFFFF)?,
        // %fl2 tests the faction at 19670C but seeds from 19671C's, and
        // keeps the second of two rand()s (kept)
        0x4_7767 => leader(m, 0x19_670C, true, |m| m.r32(m.r32(0x19_671C) + 0x27) & 0xFFFF)?,
        0x4_88C0 => leader(m, 0x19_671C, false, |m| m.r32(m.r32(0x19_671C) + 0x27) >> 16)?,
        0x4_8865 => {
            // %olf: how the old leader of [19671C] died, picked with its
            // seed; the seed put back is the first rand()'s value (kept)
            let saved = rand(m);
            srand(m, m.r32(m.r32(0x19_671C).wrapping_add(0x27)) & 0xFFFF);
            let r = crate::random::range(m, 0, 5)? as u32;
            let s = m.r32(0x17_C650 + 4 * r);
            srand(m, saved);
            s
        }
        // %ptm: the name of the faction whose id the region record of
        // [19671C]'s region holds (+0)
        0x4_8D5E => {
            let region = m.r8(m.r32(0x19_671C).wrapping_add(1)) as u32;
            let id = m.r16(0x18_F090 + 0x50 * region) as i16 as i32 as u32;
            crate::faction::find(m, id).wrapping_add(3)
        }
        0x4_747E => {
            // %ef: a first name only (cut at the first space)
            let set = name_race(m);
            let r = names::make_name(m, set, 0)?;
            let q = strchr(m, r, 0x20);
            if q != 0 {
                m.w8(q, 0);
            }
            r
        }
        0x4_8BF4 => {
            let obj = m.r32(0x19_5D50);
            names::person_name(m, obj)?
        }
        0x4_878B => {
            if m.r16(0x19_5F5C) != 0 {
                text_record(m, h, m.r16(0x19_5F5C) as u32, 0, 0)?;
                return Some(WORK);
            }
            if m.r8(0x19_40D7) & 4 != 0 {
                names::make_name(m, 8, 0)?
            } else if m.r32(0x19_5A84) != 0 {
                m.r32(0x19_5A84)
            } else {
                let g = (rand(m) & 1) as u8;
                let set = m.r8(names::REGION_SET + m.r8(names::REGION) as u32);
                names::make_name(m, set, g)?
            }
        }
        // building names (8BD50)
        0x4_6EFC => {
            let b = m.r32(0x19_5A9C);
            names::building_name(m, h, b)?
        }
        0x4_82A4 => {
            let b = m.r32(m.r32(0x19_5D28) + 0x12);
            names::building_name(m, h, b)?
        }
        0x4_7271 => {
            // %dbl: the first building of the town that is a Mages Guild (6Ch)
            let town = m.r32(0x19_5BDC);
            if town == 0 {
                return Some(0x17_1146);
            }
            let mut i = 0u32;
            loop {
                if (m.r16(town + 0x29) as i32) <= i as i32 {
                    break 0x17_1146;
                }
                let rec = m.r32(town + 0x2B).wrapping_add(i * 0x1A);
                if m.r16(rec + 0x12) == 0x6C {
                    break names::building_name(m, h, rec)?;
                }
                i += 1;
            }
        }
        // nothing to say
        0x4_7D0F | 0x4_7D32 | 0x4_7D55 | 0x4_6D22 | 0x4_7141 | 0x4_74CC | 0x4_84C7 | 0x4_8034 | 0x4_8C4F
        | 0x4_8C72 | 0x4_8C95 | 0x4_8CB8 | 0x4_8CDB | 0x4_8CFE | 0x4_93BA | 0x4_99EB => blank,
        0x4_9484 => 0x17_1177,
        0x4_7F72 | 0x4_845B => m.r32(ITEM),
        0x4_6C19 => m.r32(0x19_5AD4),
        0x4_6C3C => m.r32(0x19_5AD4).wrapping_add(0x40),
        0x4_7653 | 0x4_811C => 0x19_6620,
        0x4_992E | 0x4_813E => 0x19_6661,
        0x4_7815 => 0x19_572C,
        0x4_7E86 => 0x18_DDB4,
        0x4_7EA8 => 0x18_DD94,
        0x4_9B20 => m.r32(0x19_5DB0),
        0x4_8964 => p,
        0x4_8765 => m.r32(0x19_5AC0).wrapping_add(0x1C),
        0x4_8637 => m.r32(m.r32(0x19_0EAC).wrapping_add(0x10)),
        // faction and people names: the record's name at +3
        0x4_69B4 | 0x4_69DA | 0x4_6E82 | 0x4_7458 | 0x4_7607 => m.r32(0x19_6728).wrapping_add(3),
        0x4_6EA8 | 0x4_762D => m.r32(0x19_6720).wrapping_add(3),
        0x4_6F52 | 0x4_7675 => m.r32(0x19_671C).wrapping_add(3),
        0x4_769B => m.r32(0x19_670C).wrapping_add(3),
        0x4_66C6 => m.r32(0x19_6724).wrapping_add(3),
        0x4_883F => m.r32(0x19_6714).wrapping_add(3),
        0x4_7837 => m.r32(0x19_0DE4).wrapping_add(3),
        0x4_785D => m.r32(0x19_0DE8).wrapping_add(3),
        0x4_7883 => m.r32(0x19_0DEC).wrapping_add(3),
        0x4_78A9 => m.r32(0x19_0DF0).wrapping_add(3),
        0x4_78CF => m.r32(0x19_0DF4).wrapping_add(3),
        0x4_78F5 => m.r32(0x19_0DF8).wrapping_add(3),
        0x4_791B => m.r32(0x19_0DFC).wrapping_add(3),
        // pronouns and tables
        0x4_7941 => m.r32(0x17_D01E + 4 * m.r8(0x19_628F) as u32),
        0x4_796F => m.r32(0x17_D02A + 4 * m.r8(0x19_628F) as u32),
        0x4_799D => m.r32(0x17_D036 + 4 * m.r8(0x19_628F) as u32),
        0x4_6754 => m.r32(0x17_D042 + 4 * (name_race(m) ^ 1) as u32),
        0x4_8160 => m.r32(0x17_D042 + 4 * name_race(m) as u32),
        // region-faction codes: rt (the region's type-0Eh faction), t (its
        // ruling family, type 7), lt1/lt2 (the last looked-up factions),
        // tgm (the type-0Dh faction of the target's region), rn (below)
        // (the links they follow can run off the address space, where the
        // original faults: guarded)
        0x4_94A6 => m.guard(|m| {
            let f = region_faction(m, m.r8(0x19_6268) as u32, 0xE)?;
            Some(faction_title(m, f))
        })??,
        0x4_9A42 => m.guard(|m| {
            let f = region_faction(m, m.r8(0x19_6268) as u32, 7)?;
            Some(faction_title(m, f))
        })??,
        0x4_8254 => m.guard(|m| faction_title(m, m.r32(0x19_671C)))?,
        0x4_827C => m.guard(|m| faction_title(m, m.r32(0x19_670C)))?,
        0x4_9AE7 => m.guard(|m| {
            let f = region_faction(m, m.r8(m.r32(0x19_5D28) + 7) as u32, 0xD)?;
            Some(m.r32(f.wrapping_add(0x54)).wrapping_add(3))
        })??,
        0x4_95A5 => {
            // the ruler's name: the family's first child when it is an
            // individual (type 4), else a name seeded by the type-0Eh faction
            let region = m.r8(0x19_6268) as u32;
            let pick = m.guard(|m| {
                let f = region_faction(m, region, 7)?;
                let c = m.r32(f.wrapping_add(0x54));
                if c != 0 && m.r8(c) == 4 {
                    return Some(Err(c.wrapping_add(3)));
                }
                let g = region_faction(m, region, 0xE)?;
                Some(Ok((m.r8(g.wrapping_add(1)) & 1, m.r32(g.wrapping_add(0x27)) & 0xFFFF)))
            })??;
            match pick {
                Err(name) => name,
                Ok((gender, seed)) => names::seeded_name(m, m.r8(0x18_41E3 + region), gender, seed)?,
            }
        }
        0x4_9577 => m.r32(REGIONS + 4 * m.r8(0x19_6269) as u32),
        0x4_6F24 => m.r32(REGIONS + 4 * m.r8(0x19_6268) as u32),
        0x4_9A0E => m.r32(REGIONS + 4 * m.r8(m.r32(0x19_5D28) + 7) as u32),
        0x4_6D45 => m.r32(0x18_4644 + 4 * m.r8(m.r32(0x19_5BDC) + 0x22) as u32),
        0x4_6ECE => m.r32(0x18_4229 + 4 * m.r8(0x19_0D17) as u32),
        0x4_7F44 => m.r32(0x18_432D + 4 * m.r8(0x19_6266) as u32),
        0x4_9982 => m.r32(0x17_CC27u32.wrapping_add(m.r32(0x19_9640).wrapping_mul(4))),
        0x4_9420 => {
            let race = m.r8(p + 0x43);
            let r = if race < 8 { race } else { m.r8(p + 0x1F2) };
            m.r32(0x17_CBF3 + 4 * r as u32)
        }
        0x4_7E08 => m.r32(0x17_D04A + 4 * m.r8(0x17_CC1F + m.r8(p + 0x43) as u32) as u32),
        0x4_7E47 => m.r32(0x17_D06A + 4 * m.r8(0x17_CC1F + m.r8(p + 0x43) as u32) as u32),
        0x4_7A35 => {
            let ev = m.r32(0x1A_4A14);
            if ev == 0 { blank } else { m.r32(0x17_CB8E + 4 * m.r8(ev + 2) as u32) }
        }
        0x4_81F6 => {
            let ev = m.r32(0x1A_4A14);
            if ev == 0 {
                p
            } else {
                let list = m.r32(0x17_CEF2 + 4 * (m.r8(ev + 2) & 0x3F) as u32);
                m.r32(list.wrapping_add(4 * m.r8(ev) as u32))
            }
        }
        0x4_68DC => {
            let a = m.r8(0x19_626C) as i32;
            let v = (player_word(m, 0x20 + 2 * a as u32) / 10).min(9);
            m.r32(0x17_D08A_u32.wrapping_add((v + a * 10).wrapping_mul(4) as u32))
        }
        0x4_7ECA => {
            if m.r16(p + 0x40) & 1 == 0 { m.r32(0x18_508B) } else { m.r32(0x18_508F) }
        }
        0x4_9CB9 => {
            let o = m.r32(m.r32(TARGET) + 0x3F);
            if o == 0 { NOTHING } else { m.r32(0x18_2F92 + 4 * m.r8(o + 0x47) as u32) }
        }
        0x4_7C5C => {
            let o = m.r32(m.r32(TARGET) + 0x3F);
            if o == 0 {
                NOTHING
            } else {
                let k = m.r16(o + 0x1B) as u32;
                if k < 0x2B { m.r32(0x18_30E6 + 4 * k) } else { HUMANOID }
            }
        }
        0x4_9647 => compare(m, 0x91, 0x19_6D7C),
        0x4_96A5 => compare(m, 0x93, 0x19_6D7E),
        0x4_9703 => compare(m, 0x95, 0x19_6D80),
        0x4_9761 => compare(m, 0x97, 0x19_6D82),
        0x4_97BF => compare(m, 0x99, 0x19_6D84),
        0x4_75C9 => {
            let c = m.r32(m.r32(0x19_6720) + 0x54);
            if c == 0 { blank } else { c.wrapping_add(3) }
        }
        0x4_6CC2 => {
            let name = m.r32(0x19_5D94);
            if name != 0 {
                name
            } else if m.r16(m.r32(0x19_5AC4) + 0x1B) == 0xFFFF {
                m.r32(REGIONS + 4 * m.r8(0x19_6268) as u32)
            } else {
                m.r32(0x19_5BDC)
            }
        }
        // numbers
        0x4_66EC => itoa(m, m.r32(0x19_5D30) as i32, WORK),
        0x4_671E => itoa(m, player_word(m, 0x26), WORK),
        0x4_7422 => itoa(m, player_word(m, 0x28), WORK),
        0x4_7F0E => itoa(m, player_word(m, 0x22), WORK),
        0x4_818E => itoa(m, player_word(m, 0x2E), WORK),
        0x4_89F8 => itoa(m, player_word(m, 0x2A), WORK),
        0x4_988F => itoa(m, player_word(m, 0x2C), WORK),
        0x4_98C5 => itoa(m, player_word(m, 0x20), WORK),
        0x4_9B77 => itoa(m, player_word(m, 0x24), WORK),
        0x4_9856 => itoa(m, player_word(m, 0x8F), WORK),
        0x4_981D => itoa(m, player_word(m, 0x8D), WORK),
        0x4_835A => itoa(m, player_word(m, 0x24) / 10, WORK),
        0x4_67D0 => itoa(m, adv(m, 3, 0x18), WORK),
        0x4_6813 => itoa(m, adv(m, 3, 0xF), WORK),
        0x4_6B0D => itoa(m, adv(m, 3, 0x17), WORK),
        0x4_6B50 => itoa(m, adv(m, 3, 0xE), WORK),
        0x4_6D79 => itoa(m, adv(m, 3, 0x19), WORK),
        0x4_6DBC => itoa(m, adv(m, 3, 0x10), WORK),
        0x4_6DFF => itoa(m, adv(m, 5, 0x24), WORK),
        0x4_6E42 => itoa(m, (m.r32(m.r32(ITEM) + 0x24) / 10) as i32, WORK),
        0x4_8057 => itoa(m, m.r32(m.r32(ITEM) + 0x24) as i32, WORK),
        0x4_704E => {
            let t = m.r32(m.r32(0x19_5AF0) + 2).wrapping_sub(m.r32(0x19_5BF4));
            itoa(m, (t / 0x3C) as i32, WORK)
        }
        0x4_7373 => {
            let t = m.r32(m.r32(TARGET) + 0x2B).wrapping_sub(m.r32(0x19_5BF4)).wrapping_add(0x59F);
            itoa(m, (t / 0x5A0) as i32, WORK)
        }
        0x4_723D => itoa(m, word(m, 0x19_0DC8), WORK),
        0x4_7DD1 => itoa(m, word(m, 0x19_0DC8).wrapping_mul(0x18), WORK),
        0x4_8B82 => itoa(m, word(m, 0x19_0DCA), WORK),
        0x4_73BE => itoa(m, m.r32(0x19_5D2C) as i32, WORK),
        0x4_81C4 => itoa(m, m.r32(0x19_0BEC) as i32, WORK),
        0x4_7A03 => itoa(m, m.r32(0x19_0CAC) as i32, WORK),
        0x4_85F4 => itoa(m, (m.r8(p + 0x81) as u32).wrapping_mul(50000) as i32, WORK),
        0x4_79CB => utoa(m, m.r32(p + 0x85), WORK),
        // %dam: the strength's damage modifier, %enc: the carry limit (801A4)
        0x4_7006 => plus(m, (m.r16(p + 0x20) as i16 as i32) / 10 - 5, WORK),
        0x4_73F0 => {
            let v = m.guard(|m| crate::money::carry_limit(m))?;
            itoa(m, v, WORK)
        }
        // TEXT.RSC's records (4A6B5) into 190FE4
        0x4_6947 => record(m, h, m.r16(0x19_5DC8) as u32)?,
        0x4_808C => record(m, h, 0xC8)?,
        0x4_8A7D => record(m, h, m.r16(0x19_5DCA) as u32)?,
        0x4_8AB0 => record(m, h, m.r16(0x19_5DCC) as u32)?,
        0x4_98FB => record(m, h, m.r16(0x19_5DC6) as u32)?,
        0x4_99AE => record(m, h, (m.r8(m.r32(0x19_5A84) + 0x43) as u32).wrapping_add(0xC9))?,
        0x4_8BB6 => {
            // %prn: with bit 4 of [1940D7] set while it reads
            m.w8(0x19_40D7, m.r8(0x19_40D7) | 4);
            text_record(m, h, 0x1FA4, 0, 0)?;
            m.w8(0x19_40D7, m.r8(0x19_40D7) & 0xFB);
            WORK
        }
        // %hod: today's holiday's record
        0x4_7CC7 => {
            let i = holiday_index(m, m.r32(CLOCK), m.r8(0x19_6268) as u32);
            record(m, h, i.wrapping_add(0x209E))?
        }
        // %nh: today's holiday's name, %nhd: its date
        0x4_86C2 => crate::calendar::holiday_name(m, m.r32(CLOCK), m.r8(0x19_6268) as u32),
        0x4_86F2 => {
            let i = holiday_index(m, m.r32(CLOCK), m.r8(0x19_6268) as u32);
            let day = m.r16(0x17_CA24u32.wrapping_add(2 * i)) as i16 as i32;
            date_string(m, day.wrapping_mul(0x5A0) as u32, WORK)?
        }
        // %hnt, %hnt2: the conversation's answer (1664A)
        0x4_7D78 => h.hint(m, 0)?,
        0x4_7DA3 => h.hint(m, 1)?,
        // the item's name (4A56A) unless it has none of its own (+43 -1)
        0x4_6787 | 0x4_847E | 0x4_9C70 => {
            let item = m.r32(ITEM);
            if m.r16(item + 0x43) as i16 == -1 {
                item
            } else {
                item_name(m, item, WORK)?;
                WORK
            }
        }
        // %mod: the weapon's modifier: its kind above 6 less 6, else its
        // material's (4CF37) / 10 - an armour's too, where the doll shows
        // a fifth (kept; `INFO_ARMOUR_VALUE` gives the doll's)
        0x4_6A00 => {
            let item = m.r32(ITEM);
            let k = m.r16(item + 0x22) as i32;
            if k >= 7 {
                plus(m, k - 6, WORK)
            } else {
                let armour = m.r16(item + 0x20) == 2 && m.fix(&crate::fixes::INFO_ARMOUR_VALUE);
                let v = material_bonus(m, item) / if armour { 5 } else { 10 };
                plus(m, v, WORK)
            }
        }
        // %hea/%hmd and %thd: (attribute / 10) - 5
        0x4_7C14 => plus(m, player_word(m, 0x28) / 10 - 5, WORK),
        0x4_9A77 => plus(m, player_word(m, 0x26) / 10 - 5, WORK),
        // %brd, %dnc: a name seeded from the building 4A8B6 gives - always
        // 0, so low memory's +1F and +1B (kept)
        0x4_6A7F | 0x4_6F78 => {
            let saved = rand(m);
            let b = no_building();
            let w = m.r32(b + 0x1F);
            srand(m, (w & 0xFFFF) ^ (w >> 16));
            let k = building_kind(m, m.r16(b + 0x1B) as u32);
            let gender = m.r8(k.wrapping_add(6)) & 1;
            let set = m.r8(0x18_41E3 + m.r8(0x19_6268) as u32);
            let r = names::make_name(m, set, gender)?;
            srand(m, saved);
            r
        }
        // %dpr: a random entry of 17D04A other than the player's (+42 >> 5)
        0x4_7094 => {
            let mut k = rand(m) & 7;
            while (m.r8(m.r32(PLAYER) + 0x42) >> 5) as u32 == k {
                k = rand(m) & 7;
            }
            m.r32(0x17_D04A + 4 * k)
        }
        // faction names (192EE + 3)
        0x4_74EF => faction_name(m, m.r16(m.r32(0x19_5A9C) + 0x12) as i16 as i32 as u32),
        0x4_8AE3 => faction_name(m, m.r16(m.r32(0x19_5B30) + 0x4C) as i16 as i32 as u32),
        // list 15's second %prg: never reached, the parse below takes the
        // first matching entry (48AE3)
        0x4_8D21 => {
            let r = m.r8(m.r32(0x19_671C) + 1) as u32;
            faction_name(m, m.r16(0x18_F090 + 0x50 * r) as i16 as i32 as u32)
        }
        0x4_9B43 => faction_name(m, m.r8(m.r32(PLAYER) + 0x21D) as u32),
        0x4_7A7C => {
            // %god: the temple's god (in a temple, kind 0Eh: the faction's
            // parent, else itself), else the region's temple's parent
            let at = m.r32(0x19_5A9C);
            if m.r8(0x17_89FA) == 2 && m.r8(at + 0x18) == 0xE {
                let f = faction::find(m, m.r16(at + 0x12) as i16 as i32 as u32);
                if f != 0 && m.r32(f + 0x58) != 0 {
                    m.r32(f + 0x58).wrapping_add(3)
                } else if f != 0 {
                    f + 3
                } else {
                    blank
                }
            } else {
                let id = m.r16(0x17_C912 + 4 * m.r8(0x19_6268) as u32) as i16 as i32 as u32;
                let f = faction::find(m, id);
                if f != 0 { m.r32(f + 0x58).wrapping_add(3) } else { blank }
            }
        }
        0x4_80BC => {
            // %kno: the knightly order the player belongs to (70308 bit
            // 40h), else the faction at [19671C]
            let b = membership_bits(m, 0x40);
            if b != 0 {
                faction_name(m, m.r16(b + 3) as i16 as i32 as u32)
            } else if m.r32(0x19_671C) != 0 {
                m.r32(0x19_671C) + 3
            } else {
                blank
            }
        }
        // %ltn: the region's legal reputation's word
        0x4_82CF => {
            let v = (m.r16(0x18_F08E + 0x50 * m.r8(0x19_6268) as u32) as i16 as i32).clamp(-100, 100);
            let mut i = 0u32;
            loop {
                ok(m, 0x17_C552u32.wrapping_add(8 * i), 4)?;
                let (lo, hi) = (m.r32(0x17_C54E + 8 * i) as i32, m.r32(0x17_C552 + 8 * i) as i32);
                if v >= lo && v <= hi {
                    break;
                }
                i += 1;
            }
            m.r32(0x18_509F + 4 * i)
        }
        // %mat: the item's material
        0x4_839F => {
            let item = m.r32(ITEM);
            let (g, k) = (m.r16(item + 0x20), m.r16(item + 0x22));
            if g == 2 && (k >= 7 || k == 5) {
                0x17_1177
            } else if g == 2 && m.r8(item + 0x37) != 2 {
                m.r32(0x17_CFD2 + 4 * m.r8(item + 0x37) as u32)
            } else {
                m.r32(0x17_CF4A + 4 * m.r8(item + 0x36) as u32)
            }
        }
        // %qua: the item's condition's word
        0x4_8D9B => {
            let item = m.r32(ITEM);
            let max = m.r16(item + 0x2E) as i32;
            let q = if max != 0 { ((m.r16(item + 0x2C) as i32 * 100) / max) as u8 } else { 0 };
            let mut i = 0u8;
            while q > m.r8(0x17_CFF6 + i as u32) {
                i = i.wrapping_add(1);
            }
            m.r32(0x17_CFFE + 4 * i as u32)
        }
        // %nt, %tem: a building of kind 0Fh / 0Eh (4A0C0)
        0x4_873D => building_of_kind(m, h, 0xF)?,
        0x4_9ABF => building_of_kind(m, h, 0xE)?,
        // %kg: the target's carried weight (4A3EC), in quarters
        0x4_7F95 => weight_text(m)?,
        // %pen: the pen name - expanded from [184269] when [190D16] is 2,
        // else copied from its table - into [195C44]
        0x4_8B18 => {
            let dst = m.r32(0x19_5C44);
            let k = m.r8(0x19_0D16) as i8 as i32;
            if k == 2 {
                let src = m.r32(0x18_4269);
                expand(m, h, src, dst)?;
            } else {
                let src = m.r32(0x18_4261u32.wrapping_add((k * 4) as u32));
                strcpy_at(m, dst, src, 4, PARSE_C, 0x49E);
            }
            m.r32(0x19_5C44)
        }
        // %pqp: the name of the building quest person [195D50] is in
        0x4_8C1C => {
            let b = building_record(m, m.r32(0x19_5D50));
            names::building_name(m, h, b)?
        }
        // %di: the direction of the place at (195A90, 195A94) from the
        // player (C808D's heading, in eighths)
        0x4_70EB => {
            let me = m.r32(0x19_5AA4);
            let h = heading(m, m.r32(me + 7), m.r32(me + 0xF), m.r32(0x19_5A90), m.r32(0x19_5A94))?;
            m.r32(0x17_D206 + 4 * ((((h as i32 >> 2) + 0x20) & 0x1FF) >> 6) as u32)
        }
        // %1am, %2am, %1bm, %2bm: the class's advancement bytes at
        // +22h/23h/20h/21h (by the word [195F30], five a class)
        0x4_6856 => itoa(m, class_byte(m, 0x22), WORK),
        0x4_6899 => itoa(m, class_byte(m, 0x23), WORK),
        0x4_6B93 => itoa(m, class_byte(m, 0x20), WORK),
        0x4_6BD6 => itoa(m, class_byte(m, 0x21), WORK),
        0x4_A021 => comment(m, h)?,
        // %12m, %12f, %36m, %36f: the numbers kept at 190BF4..190C00
        0x4_9D0C => itoa(m, m.r32(0x19_0BF4) as i32, WORK),
        0x4_9D3E => itoa(m, m.r32(0x19_0BF8) as i32, WORK),
        0x4_9D70 => itoa(m, m.r32(0x19_0BFC) as i32, WORK),
        0x4_9DA2 => itoa(m, m.r32(0x19_0C00) as i32, WORK),
        // %1hn: the first hero's name - with no seed kept ([190CD4]) the
        // player's (the block's first word, CE3E3), else the seeded name
        // (4A07F) of the gender at [190D20]; %2hn, %3hn the second and
        // third heroes ([190CD8]/[190D21], [190CDC]/[190D22]), always
        // seeded. (49F68's entry in the '3' table is named "1hn" - the
        // original's slip - so no text reaches it: "%3hn" matches nothing.)
        0x4_9DD4 => {
            let seed = m.r32(0x19_0CD4);
            if seed == 0 {
                let p = m.r32(PLAYER);
                copy_word(m, WORK, p);
                WORK
            } else {
                hero_name(m, seed, m.r8(0x19_0D20))?
            }
        }
        0x4_9EAF => hero_name(m, m.r32(0x19_0CD8), m.r8(0x19_0D21))?,
        0x4_9F68 => hero_name(m, m.r32(0x19_0CDC), m.r8(0x19_0D22))?,
        // %1g1..%3g3: the heroes' pronouns (17D01E, 17D02A, 17D036: three
        // forms by gender, the gender byte signed)
        0x4_9E25 => hero_word(m, 0x17_D01E, 0x19_0D20),
        0x4_9E53 => hero_word(m, 0x17_D02A, 0x19_0D20),
        0x4_9E81 => hero_word(m, 0x17_D036, 0x19_0D20),
        0x4_9EDE => hero_word(m, 0x17_D01E, 0x19_0D21),
        0x4_9F0C => hero_word(m, 0x17_D02A, 0x19_0D21),
        0x4_9F3A => hero_word(m, 0x17_D036, 0x19_0D21),
        0x4_9F97 => hero_word(m, 0x17_D01E, 0x19_0D22),
        0x4_9FC5 => hero_word(m, 0x17_D02A, 0x19_0D22),
        0x4_9FF3 => hero_word(m, 0x17_D036, 0x19_0D22),
        // %mpw: a magic item's powers: its TEXT.RSC record (+69 from
        // 21FCh) when +2A has bit 800h, else listed (58B76)
        0x4_8663 => {
            let item = m.r32(ITEM);
            if m.r16(item + 0x2A) & 0x800 != 0 {
                record(m, h, (m.r16(item + 0x69) as i16 as i32 as u32).wrapping_add(0x21FC))?
            } else {
                item_powers(m, item)?
            }
        }
        // %sp: the spellmaker's name entry, through the hooks
        0x3_7856 => h.spell_name(m)?,
        // the player's first name
        0x4_8987 => {
            let mut i = 0;
            loop {
                let c = m.r8(p + i);
                if c == 0 || c == b' ' {
                    break;
                }
                m.w8(WORK + i, c);
                i += 1;
            }
            m.w8(WORK + i, 0);
            WORK
        }
        _ => return None,
    })
}

fn is_class(m: &Machine, c: u8, mask: u8) -> bool {
    m.r8(CTYPE + c.wrapping_add(1) as u32) & mask != 0
}

/// 47F95 (%kg): the carried weight of [195AA8] (4A3EC), in quarters,
/// printed into the work buffer; returns it.
pub fn weight_text(m: &mut Machine) -> Option<u32> {
    let o = m.r32(TARGET);
    let w = m.guard(|m| carried_weight(m, o))?;
    if w & 3 != 0 {
        mc_site(m, PARSE_C, 0x34F);
        let quarter = m.r32(0x17_C52C + 4 * (w & 3));
        sprintf_args(m, WORK, 0x17_116D, &[((w as i32) >> 2) as u32, quarter])?;
    } else {
        mc_site(m, PARSE_C, 0x351);
        sprintf_args(m, WORK, 0x17_1173, &[((w as i32) >> 2) as u32])?;
    }
    Some(WORK)
}

/// 4633F: expand `src` into `dst`; returns the end of the output (its
/// NUL). None where a handler is not ported, the original reports an
/// error, or reads leave the address space.
/// The expander's nesting the port bounds: a record whose codes name
/// records that name it again (`%n` with [195F5C] naming a record holding
/// `%n`, case 978 of gen_textrsc) nests 4633F without end. The original
/// recurses (about 580h bytes of stack a level) until its stack runs into
/// the data below and a smashed return address sends it astray; the port
/// gives up on entering the 33rd level (32 active), where the original's
/// stack is still its own, and harness/bound.py `text` stops the original
/// at 4633F there too. No text the game ships nests deeper than 4.
pub const EXPAND_DEPTH: u32 = 32;

/// 4633F: expand the text at `src` into `dst` (see `expand_body`); the
/// port's bound on its nesting (EXPAND_DEPTH) stops the run there.
pub fn expand(m: &mut Machine, h: &mut impl TextHooks, src: u32, dst: u32) -> Option<u32> {
    if m.text_enter() >= EXPAND_DEPTH {
        m.text_exit();
        m.bound_stop();
        return None;
    }
    let r = expand_body(m, h, src, dst);
    m.text_exit();
    r
}

fn expand_body(m: &mut Machine, h: &mut impl TextHooks, src: u32, dst: u32) -> Option<u32> {
    let mut out = dst;
    m.w32(OUT_START, dst);
    let r = rand(m);
    m.w32(SEED, r);
    let mut p = src;
    // local buffer of the original's frame
    let mut buf: Vec<u8>;
    loop {
        ok(m, p, 1)?;
        let c = m.r8(p);
        if c == 0 {
            m.w8(out, 0);
            return Some(out);
        }
        p += 1;
        if c == b'_' || c == b'=' {
            let mut kind: u8 = (c == b'=') as u8;
            if kind == 0 {
                while m.r8(p) == b'_' {
                    kind = kind.wrapping_add(0x10);
                    p += 1;
                }
            } else {
                while m.r8(p) == b'=' {
                    kind = kind.wrapping_add(1);
                    p += 1;
                }
            }
            // the name goes into a 400h-byte frame buffer; byte 400h would
            // land on the source pointer next to it (the original runs
            // wild): a bound stop at a 401st byte that is no terminator
            const FRAME: usize = 0x400;
            buf = Vec::new();
            loop {
                ok(m, p, 1)?;
                let b = m.r8(p);
                if b == b'_' || b == b'`' {
                    break;
                }
                if buf.len() >= FRAME {
                    // a 401st byte would land on the source pointer: where
                    // the generators stop the original too
                    m.bound_stop();
                    return None;
                }
                buf.push(b);
                p += 1;
            }
            // 998C8 over the collected name: it stops at a NUL, which the
            // collector copies when the name runs past the end of the text
            let hash_of = |v: &[u8]| {
                v.iter().take_while(|&&b| b != 0).fold(0u32, |h, &b| h.wrapping_mul(2).wrapping_add(b as u32))
            };
            let text = if m.r8(p) == b'`' {
                let a = hash_of(&buf);
                p += 1;
                buf.clear();
                loop {
                    ok(m, p, 1)?;
                    let b = m.r8(p);
                    if b == b'_' {
                        break;
                    }
                    if buf.len() >= FRAME {
                        m.bound_stop();
                        return None;
                    }
                    buf.push(b);
                    p += 1;
                }
                let b = hash_of(&buf);
                h.quest_symbol(m, a, kind as u32, b)?
            } else {
                h.quest_symbol(m, hash_of(&buf), kind as u32, 0)?
            };
            let mut t = text;
            loop {
                ok(m, t, 1)?;
                let b = m.r8(t);
                if b == 0 {
                    break;
                }
                m.w8(out, b);
                out += 1;
                t += 1;
            }
            m.w8(out, 0);
            p += 1;
        } else if c == b'%' && is_class(m, m.r8(p), 0xE0) {
            let c2 = m.r8(p);
            let mut idx = (c2 as i16).wrapping_sub(0x61);
            if idx < 0 {
                idx = (c2 as i16).wrapping_sub(0x17);
            }
            let count = m.r16(COUNTS.wrapping_add((idx as i32 * 2) as u32)) as i16;
            let arr = m.r32(ARRAYS.wrapping_add((idx as i32 * 4) as u32));
            // the code, in the original's frame buffer (here: scratch)
            const TOKEN: u32 = 0x3E_8000;
            if c2 == b'z' {
                memcpy_at(m, TOKEN, p, 3, PARSE_C, 0x6C, 0x400);
                m.w8(TOKEN + 3, 0);
                p += 3;
                // 4A1A2: the digits after it, as a number
                let mut n = 0;
                const DIGITS: u32 = 0x3E_8800;
                while m.r8(p + n) != 0 && is_class(m, m.r8(p + n), 0x20) {
                    m.w8(DIGITS + n, m.r8(p + n));
                    n += 1;
                }
                m.w8(DIGITS + n, 0);
                let v = atoi(m, DIGITS);
                m.w32(Z_NUMBER, v as u32);
                p += n;
            } else {
                // CE3FD: letters and digits
                let mut n = 0;
                while m.r8(p + n).is_ascii_alphanumeric() {
                    m.w8(TOKEN + n, m.r8(p + n));
                    n += 1;
                }
                m.w8(TOKEN + n, 0);
                p += n;
            }
            let mut k: i16 = 0;
            while k < count {
                let entry = arr.wrapping_add((k as i32 * 9) as u32);
                if str_eq(m, entry, TOKEN)? {
                    ok(m, entry.wrapping_add(5), 4)?;
                    // a handler's reads through wild pointers fault where
                    // the original's do
                    let at = m.r32(entry + 5);
                    let r = m.guard(|m| handler(m, h, at)).flatten()?;
                    if r < 1000 {
                        // a handler with no text: the fatal error box
                        // naming the pointer and the code
                        mc_site(m, PARSE_C, 0x7A);
                        sprintf_args(m, 0x19_11E4, 0x17_1114, &[r, TOKEN])?;
                        if m.fatal_box(|m| h.error(m, 0x19_11E4)) {
                            return None;
                        }
                    }
                    // the copy (A8CFD, a byte read then written) faults at
                    // the first source or destination byte past the address
                    // space, the bytes before it copied (%gdd's table read
                    // one byte off always does)
                    strcpy_at(m, out, r, 4, PARSE_C, 0x7D);
                    if m.faulted() {
                        return None;
                    }
                    out = out.wrapping_add(strlen(m, out));
                    break;
                }
                k += 1;
            }
        } else {
            m.w8(out, c);
            out += 1;
        }
        if m.r8(ABORT) != 0 {
            // never set anywhere in the game
            m.w8(ABORT, 0);
            return None;
        }
    }
}

// text.c: records of TEXT.RSC (and of other files laid out like it).

/// The file 3D412 reads (a handle); 4A6B5 points it at TEXT.RSC's.
pub const RSC_HANDLE: u32 = 0x19_5D6C;
/// TEXT.RSC's handle, opened at start-up.
pub const TEXT_RSC: u32 = 0x19_5D78;
/// Where 3D412 reads the file's directory (a pointer).
pub const DIRECTORY: u32 = 0x19_5C44;
/// Set: the next missing record gives 0 rather than a message (once).
pub const QUIET: u32 = 0x19_6295;
/// 3D9B1's flags while it expands.
pub const RSC_FLAGS: u32 = 0x19_9664;
const TEXT_C: u32 = 0x17_0D55;
const FMT_NO_RECORD: u32 = 0x17_0D5C;
/// 3D412's local for the directory's size (here: scratch).
pub const DIR_SIZE: u32 = 0x3E_8C00;

fn sx16(v: u32) -> u32 {
    v as u16 as i16 as i32 as u32
}

/// 5A442: the width of character `c` in the current font: a space is
/// [12DA40]; anything else the font's word at 6 + 4 * (c - 21h) (control
/// bytes index before the table) plus the spacing [12DA48].
pub fn char_width(m: &Machine, c: u8) -> u32 {
    if c == 0x20 {
        return sx16(m.r16(0x12_DA40) as u32);
    }
    let i = sx16((c as u32).wrapping_sub(0x21));
    let at = m.r32(0x12_DA74).wrapping_add(6).wrapping_add(i << 2);
    sx16(m.r16(at) as u32).wrapping_add(sx16(m.r16(0x12_DA48) as u32))
}

/// 3D412: record `id` of the file at [195D6C] (a directory of 6-byte
/// entries - id word, offset dword - led by its size word, read into
/// [195C44]; a record runs to the next entry's offset). The record holds
/// variants split by FFh (FFh FEh is no split) and ends at FEh; one is
/// taken by rand() (with one there is no draw), moved to the front and
/// handed to 3D9B1 with `flags` (16-bit) and `width` (signed 16-bit) and
/// two work buffers (2000h, or twice the record from 1000h on). A missing
/// id gives a 400h buffer with a message naming it - or 0, once, with
/// [196295] set. The search, the size and the indexes are 16-bit (kept);
/// the read takes 8 bytes past the record. None where the original
/// faults or spins forever (a scan that wraps without a stop), or 3D9B1
/// meets an unported code.
pub fn load_record(m: &mut Machine, h: &mut impl TextHooks, id: u32, flags: u32, width: u32) -> Option<u32> {
    m.guard(|m| load_record_inner(m, h, id, flags, width))?
}

fn load_record_inner(m: &mut Machine, h: &mut impl TextHooks, id: u32, flags: u32, width: u32) -> Option<u32> {
    use crate::clib::{lseek, read};
    let fd = m.r32(RSC_HANDLE);
    lseek(m, fd, 0, 0);
    // the size's slot holds stale stack until the read overwrites it
    let stale = h.dir_stale(m);
    m.w16(DIR_SIZE, stale);
    read(m, fd, DIR_SIZE, 2);
    let size = m.r16(DIR_SIZE) as i16;
    let dir = m.r32(DIRECTORY);
    read(m, fd, dir, size as i32 as u32);
    let count = size / 6;
    let mut i: u32 = 0;
    while (i as i16) < count && m.r16(dir.wrapping_add(sx16(i).wrapping_mul(6))) != id as u16 {
        i = i.wrapping_add(1);
    }
    if (i as i16) >= count {
        if m.r8(QUIET) != 0 {
            m.w8(QUIET, 0);
            return Some(0);
        }
        let buf = crate::heap::alloc(m, 0x400, TEXT_C, 0x41);
        mc_site(m, TEXT_C, 0x42);
        sprintf_args(m, buf, FMT_NO_RECORD, &[sx16(id)])?;
        return Some(buf);
    }
    let entry = dir.wrapping_add(sx16(i).wrapping_mul(6));
    let next = dir.wrapping_add(sx16(i).wrapping_add(1).wrapping_mul(6));
    let len = m.r32(next + 2).wrapping_sub(m.r32(entry + 2));
    lseek(m, fd, m.r32(entry + 2), 0);
    let buf = crate::heap::alloc(m, len.wrapping_add(0x10), TEXT_C, 0x49);
    let work = if (len as i32) < 0x1000 { 0x2000 } else { len.wrapping_add(len) };
    let w1 = crate::heap::alloc(m, work, TEXT_C, 0x4A);
    let w2 = crate::heap::alloc(m, work, TEXT_C, 0x4B);
    read(m, fd, buf, len.wrapping_add(8));
    let at = |j: u32| buf.wrapping_add(sx16(j));
    // The indexes are 16-bit: a scan that meets no stop in the 64K bytes
    // around the record goes round forever in the original (None here).
    const ROUND: u32 = 0x1_0000;
    // the variants: FFh not followed by FEh splits
    let (mut j, mut k): (u32, u32) = (0, 1);
    loop {
        let b = m.r8(at(j));
        if b == 0xFE || m.faulted() {
            break;
        }
        if b == 0xFF && m.r8(at(j).wrapping_add(1)) != 0xFE {
            k = k.wrapping_add(1);
        }
        j = j.wrapping_add(1);
        if j == ROUND {
            // the index is back at 0: the port gives up here, and the
            // generators stop the original here too (3D5F9)
            m.bound_stop();
            return None;
        }
    }
    if k as i16 != 1 {
        let r = rand(m) as i32;
        k = crate::random::rem0(r, k as i16 as i32) as u32;
    } else {
        k = k.wrapping_sub(1);
    }
    // past k separators (FEh is no stop here)
    j = 0;
    while k as u16 != 0 {
        let from = j;
        loop {
            let b = m.r8(at(j));
            j = j.wrapping_add(1);
            if b == 0xFF || m.faulted() {
                break;
            }
            if j.wrapping_sub(from) == ROUND {
                return None;
            }
        }
        if m.faulted() {
            return None;
        }
        k = k.wrapping_sub(1);
    }
    // (the copy only moves bytes: none from FEh up appears that was not
    // there, so a round without one is forever too)
    let from = j;
    loop {
        let b = m.r8(at(j));
        if b >= 0xFE || m.faulted() {
            break;
        }
        m.w8(at(k), b);
        j = j.wrapping_add(1);
        k = k.wrapping_add(1);
        if j.wrapping_sub(from) == ROUND {
            return None;
        }
    }
    m.w8(at(k), 0);
    format_record(m, h, flags & 0xFFFF, sx16(width), buf, w1, w2)
}

fn freed(m: &mut Machine, p: u32, file: u32, line: u32) {
    if p != 0 && p != 0x9797_9797 {
        crate::heap::release(m, p, file, line);
    }
}

/// 3D9B1: a record `src` expanded into `w2` (with flag 8: copied as is),
/// [199664] holding the flags meanwhile; `src` is freed. With no flag but
/// 8 the result is `w2` (and `w1` freed). Otherwise the text is laid out
/// in `w1` as lines, each a type byte (FCh, or FDh where the text had one),
/// a byte left as it was, the text and a NUL: a character's width (5A442)
/// adds up, and past `width` (signed 16-bit) the line ends after it - no
/// word wrap. FBh/FAh/F9h take the next byte along, F8h stands alone; the
/// end is an FCh line with a second NUL (FDh just before it ends that line
/// with an empty one). `w2` is freed; the result is `w1`. None where the
/// expander meets an unported code.
pub fn format_record(m: &mut Machine, h: &mut impl TextHooks, flags: u32, width: u32, src: u32, w1: u32, w2: u32) -> Option<u32> {
    m.w16(RSC_FLAGS, flags as u16);
    let saved = m.r16(RSC_FLAGS);
    if flags & 8 == 0 {
        expand(m, h, src, w2)?;
    } else {
        strcpy_at(m, w2, src, 4, TEXT_C, 0xA9);
    }
    m.w16(RSC_FLAGS, saved);
    freed(m, src, TEXT_C, 0xAD);
    if flags & 0xFFF7 == 0 {
        freed(m, w1, TEXT_C, 0xB1);
        return Some(w2);
    }
    let (mut col, mut si, mut di): (u32, u32, u32) = (0, 0, 2);
    let mut line = w1;
    let mut done = false;
    let src_at = |si: u32| w2.wrapping_add(sx16(si));
    while !done {
        if m.faulted() {
            return None;
        }
        let c = m.r8(src_at(si));
        si = si.wrapping_add(1);
        match c {
            0 => {
                m.w8(line, 0xFC);
                m.w8(line.wrapping_add(sx16(di)), 0);
                di = di.wrapping_add(1);
                m.w8(line.wrapping_add(sx16(di)), 0);
                done = true;
                col = 0;
            }
            0xFC | 0xFD => {
                m.w8(line, c);
                m.w8(line.wrapping_add(sx16(di)), 0);
                di = di.wrapping_add(1);
                line = line.wrapping_add(sx16(di));
                di = 2;
                col = 0;
                if c == 0xFD && m.r8(src_at(si)) == 0 {
                    m.w8(line.wrapping_add(sx16(di)).wrapping_sub(2), 0);
                    done = true;
                }
            }
            0xF9..=0xFB => {
                m.w8(line.wrapping_add(sx16(di)), c);
                di = di.wrapping_add(1);
                let b = m.r8(src_at(si));
                si = si.wrapping_add(1);
                m.w8(line.wrapping_add(sx16(di)), b);
                di = di.wrapping_add(1);
            }
            0xF8 => {
                m.w8(line.wrapping_add(sx16(di)), 0xF8);
                di = di.wrapping_add(1);
            }
            _ => {
                let b = m.r8(w2.wrapping_add(sx16(si)).wrapping_sub(1));
                m.w8(line.wrapping_add(sx16(di)), b);
                di = di.wrapping_add(1);
                col = col.wrapping_add(char_width(m, b));
                if col as i16 > width as i16 {
                    m.w8(line.wrapping_add(sx16(di)), 0);
                    di = di.wrapping_add(1);
                    m.w8(line, 0xFC);
                    line = line.wrapping_add(sx16(di));
                    di = 2;
                    col = 0;
                }
            }
        }
    }
    freed(m, w2, TEXT_C, 0x109);
    Some(w1)
}

/// 4A6B5: TEXT.RSC's record `id` (3D412 on [195D78], [195D6C] put back
/// after as a sign-extended word) copied into 190FE4 and freed; `flags`
/// and `width` as 3D412 takes them (every caller passes 0, 0). None where
/// 3D412 gives None.
pub fn text_record(m: &mut Machine, h: &mut impl TextHooks, id: u32, flags: u32, width: u32) -> Option<()> {
    let saved = m.r16(RSC_HANDLE);
    m.w32(RSC_HANDLE, m.r32(TEXT_RSC));
    let p = load_record(m, h, sx16(id), sx16(flags), sx16(width))?;
    strcpy_at(m, WORK, p, 0x800, PARSE_C, 0x7D3);
    freed(m, p, PARSE_C, 0x7D4);
    m.w32(RSC_HANDLE, sx16(saved as u32));
    Some(())
}

/// 4A82A: TEXT.RSC's record `id` (3D412, flags 0, width 0) copied into
/// `buf` (the checker noting a size of 4) and freed, [195D6C] put back as
/// a sign-extended word, which is also the answer. None where 3D412 gives
/// None.
pub fn text_record_into(m: &mut Machine, h: &mut impl TextHooks, id: u32, buf: u32) -> Option<u32> {
    let saved = m.r16(RSC_HANDLE);
    m.w32(RSC_HANDLE, m.r32(TEXT_RSC));
    let p = load_record(m, h, sx16(id), 0, 0)?;
    strcpy_at(m, buf, p, 4, PARSE_C, 0x7F2);
    freed(m, p, PARSE_C, 0x7F3);
    m.w32(RSC_HANDLE, sx16(saved as u32));
    Some(sx16(saved as u32))
}

/// 3E7D7's file name (8 characters and a NUL).
const QRC_NAME: u32 = 0x19_10E4;
const FMT_QRC: u32 = 0x17_0DA7;
const QRC_PATH: u32 = 0x19_03A4;
/// The quest whose message is read (4A748 notes it).
const MESSAGE_QUEST: u32 = 0x19_9764;
const FMT_QUEST_NUMBER: u32 = 0x17_11A4;
/// 4A748's 9-byte local for the quest's file name (here: scratch).
const QUEST_NAME: u32 = crate::disk::SCRATCH + 0x7F80;

/// 3E7D7: record `id` of the file "<name>.qrc" (the first 8 characters of
/// `name`, copied to 1910E4): opened (6CD6E) into [195D6C] for 3D412
/// (flags 0, `width`), closed, and [195D6C] put back as a sign-extended
/// word; 0 when the file doesn't open. None where 3D412 gives None.
pub fn file_record(m: &mut Machine, h: &mut impl TextHooks, name: u32, id: u32, width: u32) -> Option<u32> {
    let saved = m.r16(RSC_HANDLE) as u32;
    memcpy_at(m, QRC_NAME, name, 8, TEXT_C, 0x238, 0x800);
    m.w8(QRC_NAME + 8, 0);
    mc_site(m, TEXT_C, 0x23A);
    sprintf_args(m, QRC_PATH, FMT_QRC, &[QRC_NAME])?;
    let fd = crate::disk::open(m, QRC_PATH)?;
    m.w32(RSC_HANDLE, fd);
    if fd as i32 <= 0 {
        m.w32(RSC_HANDLE, sx16(saved));
        return Some(0);
    }
    let r = load_record(m, h, sx16(id), 0, sx16(width))?;
    let fd = m.r32(RSC_HANDLE);
    crate::clib::close(m, fd);
    m.w32(RSC_HANDLE, sx16(saved));
    Some(r)
}

/// 4A748: running quest `quest`'s message `msg` into 190FE4: the quest's
/// file is "%08d" of its number (+4, signed) or, numberless, the 8
/// characters at +6; its record (3E7D7, `width`) is copied and freed.
/// Nothing is written when the file or the record is missing. [199764]
/// notes the quest. None where 3D412 gives None.
pub fn quest_message(m: &mut Machine, h: &mut impl TextHooks, quest: u32, msg: u32, width: u32) -> Option<()> {
    m.w32(MESSAGE_QUEST, quest);
    if m.r16(quest + 4) != 0 {
        mc_site(m, PARSE_C, 0x7E0);
        sprintf_args(m, QUEST_NAME, FMT_QUEST_NUMBER, &[sx16(m.r16(quest + 4) as u32)])?;
    } else {
        memcpy_at(m, QUEST_NAME, quest + 6, 8, PARSE_C, 0x7E2, 0xD);
    }
    m.w8(QUEST_NAME + 8, 0);
    let p = file_record(m, h, QUEST_NAME, msg, width)?;
    if p != 0 {
        strcpy_at(m, WORK, p, 0x800, PARSE_C, 0x7E6);
        freed(m, p, PARSE_C, 0x7E7);
    }
    Some(())
}

/// 4A044: quest list `k`'s text: the record named by the word at
/// 190BE4 + 4k, in 190FE4 (the q1..q12b codes, k = 0..23h).
pub fn quest_list(m: &mut Machine, h: &mut impl TextHooks, k: u32) -> Option<u32> {
    let id = sx16(m.r16(0x19_0BE4u32.wrapping_add(k << 2)) as u32);
    text_record(m, h, id, 0, 0)?;
    Some(WORK)
}
