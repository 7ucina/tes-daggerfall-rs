//! career.c: character creation rules — the custom class's nearest
//! standard class (25340) and the background questionnaire's effect lines
//! (24C88), with the C library pieces they lean on.
//!
//! Player record ([195BE0] points at it):
//!   40   word  bit 0 = female (biography "AO": enemy is the other sex)
//!   85   dword gold pieces ("GP")
//!   91   words reputation per social group, 2 bytes each ("rN")
//!   9D   skills, 6 bytes each, word at +0 = value ("N", 0..22h)
//!   224  byte  ("RR"), a reputation-like counter
//! Class record (CLASSnn.CFG, 4Ah bytes; [195BEC] = the player's):
//!   10   12 skill ids: 3 primary, 3 major, 6 minor
//! Faction record (192EE looks one up by id):
//!   1D   word  reputation ("rf")
//!
//! Globals the questionnaire writes:
//!   18DDD4..18DDE4 dwords "RD" "MR" "TH" "RP" "FT" (later read as
//!                  starting resistances/skills)
//!   18F08E + region*50h word: regional reputation ("rr"),
//!                  region = word [190D68]
//!   190BE4/190C14/190C44 + q*4: per-question "#", "!", "?" values,
//!                  q = dword [190CAC]
//!   190D6A word    cleared by "&"
//!   1962AB byte    "IT" item's count+1
//!
//! The C library's malloc-debugger wrappers (memset A0040, the file/line
//! trace A0ED9, sprintf A0F5C) also record a source file and line in its
//! own globals (188A9B..); that bookkeeping is not modelled — the harness
//! stubs them as plain memset/sprintf. memchr A1079 and atoi A0D13 are
//! ported exactly.

use crate::inventory::{give_arrows, give_item};
use crate::itemgen::item_of_kind;
use crate::machine::{MEM_TOP, Machine};
use crate::object::create_child;

pub const PLAYER: u32 = 0x19_5BE0;
pub const PLAYER_CLASS: u32 = 0x19_5BEC;
/// The scratch buffer the class records are loaded into.
pub const CLASS_RECORDS: u32 = 0x19_5C44;
/// The player's entity (item owner).
pub const PLAYER_ENTITY: u32 = 0x19_5AA0;
/// Big work buffer; the "AE/AF/AO" person is built at +11170h/+124F8h.
pub const WORK: u32 = 0x14_7954;
/// sprintf's target for file names.
pub const NAME_BUF: u32 = 0x19_03A4;
/// Watcom's ctype table (indexed by c+1): 2 = space, 20h = digit.
pub const CTYPE: u32 = 0x17_8630;

pub const CLASS_SIZE: u32 = 0x4A;
pub const CLASS_COUNT: u32 = 18;
pub const CLASS_NAME_FMT: u32 = 0x17_0765;
pub const ENEMY_NAME_FMT: u32 = 0x17_0773;
pub const ALLY_NAME_FMT: u32 = 0x17_0777;

pub const QUESTION: u32 = 0x19_0CAC;
pub const REGION: u32 = 0x19_0D68;
pub const REGION_REP: u32 = 0x18_F08E;
pub const NO_MORE: u32 = 0x19_0D6A;
pub const ITEM_COUNT: u32 = 0x19_62AB;

fn ctype(m: &Machine, c: u8) -> u8 {
    m.r8(CTYPE + ((c as u32 + 1) & 0xFF))
}

/// A0D13 atoi: leading spaces, one sign, decimal digits, wrapping.
pub fn atoi(m: &Machine, mut p: u32) -> i32 {
    while ctype(m, m.r8(p)) & 2 != 0 {
        p += 1;
    }
    let sign = m.r8(p);
    if sign == b'+' || sign == b'-' {
        p += 1;
    }
    let mut v: i32 = 0;
    while ctype(m, m.r8(p)) & 0x20 != 0 {
        v = v.wrapping_mul(10).wrapping_add(m.r8(p) as i32).wrapping_sub(0x30);
        p += 1;
    }
    if sign == b'-' { v.wrapping_neg() } else { v }
}

/// A1079 memchr: address of the first `c` in `n` bytes, else 0.
pub fn memchr(m: &Machine, p: u32, c: u8, n: u32) -> u32 {
    (0..n).find(|&i| m.r8(p + i) == c).map_or(0, |i| p + i)
}

/// sprintf(NAME_BUF, "class%02d.cfg", n) as the C library writes it.
fn class_file_name(m: &mut Machine, n: i32) {
    let s = format!("class{n:02}.cfg");
    for (i, b) in s.bytes().chain([0]).enumerate() {
        m.w8(NAME_BUF + i as u32, b);
    }
}

/// 2482A: past the current token (bytes > 20h) and the blanks after it
/// (bytes <= 20h, NUL and newline included).
pub fn skip_token(m: &Machine, mut p: u32) -> u32 {
    while m.r8(p) > 0x20 {
        p += 1;
    }
    while m.r8(p) <= 0x20 {
        p += 1;
    }
    p
}

/// 252FD: weight of a slot in a class's skill list — 3 for the primary
/// skills (0-2), 2 for the major (3-5), 1 for the minor.
pub fn slot_weight(slot: i32) -> i32 {
    if slot > 5 {
        1
    } else if slot > 2 {
        2
    } else {
        3
    }
}

/// Routines outside career.c that creation reaches; the item maker's
/// magic items, artifacts and books (ItemHooks) among them. The objects
/// (8DCE3), the item maker (5E540) and giving items (972C7, 97101) run
/// for real.
pub trait CareerHooks: crate::itemgen::ItemHooks {
    /// 6CB53 (disk.c): load the file named at `name` into `dest`.
    fn load_file(&mut self, m: &mut Machine, name: u32, dest: u32);
    /// 192EE (faction.c): the faction record for `id`, or 0.
    fn faction(&mut self, m: &mut Machine, id: i32) -> u32;
    /// 4633F (parse.c): expand the text macro at `fmt` (a name) into `dest`.
    fn expand(&mut self, m: &mut Machine, fmt: u32, dest: u32);
}

/// 25340: the standard class (0..17) nearest the player's custom class,
/// scoring each of the player's 12 skills by where it sits in each class's
/// list. Loads CLASS00..17.CFG into [195C44] first.
pub fn nearest_class(m: &mut Machine, h: &mut impl CareerHooks) -> i32 {
    let recs = m.r32(CLASS_RECORDS);
    let mut score = [0i32; CLASS_COUNT as usize];
    for i in 0..CLASS_COUNT {
        class_file_name(m, i as i32);
        h.load_file(m, NAME_BUF, recs.wrapping_add(i * CLASS_SIZE));
    }
    for q in 0..12 {
        let w = slot_weight(q);
        for c in 0..CLASS_COUNT {
            let list = recs.wrapping_add(c * CLASS_SIZE).wrapping_add(0x10);
            let skill = m.r8(m.r32(PLAYER_CLASS).wrapping_add(q as u32).wrapping_add(0x10));
            // not found: 0 - list, negative for any list below 2 GB
            let pos = memchr(m, list, skill, 12).wrapping_sub(list) as i32;
            if pos >= 0 {
                let pw = slot_weight(pos);
                score[c as usize] += if pw == w { w } else { 3 - (pw - w).abs() };
            }
        }
    }
    let (mut best, mut at) = (0, 0);
    for (i, &s) in score.iter().enumerate() {
        if s > best {
            best = s;
            at = i as i32;
        }
    }
    at
}

/// None where the original would touch memory past the address space
/// (unchecked indices in the effect lines fault there).
fn fits(a: u32, n: u32) -> Option<()> {
    (a as u64 + n as u64 <= MEM_TOP as u64).then_some(())
}

fn add16(m: &mut Machine, a: u32, v: i32) -> Option<()> {
    fits(a, 2)?;
    m.w16(a, m.r16(a).wrapping_add(v as u16));
    Some(())
}

fn add32(m: &mut Machine, a: u32, v: i32) -> Option<()> {
    fits(a, 4)?;
    m.w32(a, m.r32(a).wrapping_add(v as u32));
    Some(())
}

fn set32(m: &mut Machine, a: u32, v: i32) -> Option<()> {
    fits(a, 4)?;
    m.w32(a, v as u32);
    Some(())
}

/// 24C88: apply one effect line of a background answer (BIOGnnTx.TXT);
/// returns the address after the line's newline, None where the original
/// faults (an index sends a write outside memory).
pub fn biography_line(m: &mut Machine, h: &mut impl CareerHooks, line: u32) -> Option<u32> {
    let mut p = line;
    while m.r8(p) <= 0x20 {
        p += 1;
    }
    let player = m.r32(PLAYER);
    match m.r16(p) {
        0x5047 => {
            // "GP n": gold
            let v = atoi(m, skip_token(m, p));
            add32(m, player.wrapping_add(0x85), v)?;
        }
        0x6672 => {
            // "rf<id> n": a faction's reputation
            p += 2;
            let id = atoi(m, p) as i16 as i32;
            let f = h.faction(m, id);
            if f != 0 {
                let v = atoi(m, skip_token(m, p));
                add16(m, f.wrapping_add(0x1D), v)?;
            }
        }
        0x7272 => {
            // "rr n": reputation in the home region
            let at = REGION_REP.wrapping_add((m.r16(REGION) as i16 as i32 * 0x50) as u32);
            let v = atoi(m, skip_token(m, p));
            add16(m, at, v)?;
        }
        0x494D => {
            // "MI +n"/"MI n": both handlers are empty
            p = skip_token(m, p);
        }
        0x5252 => {
            let v = atoi(m, skip_token(m, p));
            let a = player.wrapping_add(0x224);
            m.w8(a, m.r8(a).wrapping_add(v as u8));
        }
        0x4452 => add32(m, 0x18_DDD4, atoi(m, skip_token(m, p)))?,
        0x524D => add32(m, 0x18_DDD8, atoi(m, skip_token(m, p)))?,
        0x4854 => add32(m, 0x18_DDDC, atoi(m, skip_token(m, p)))?,
        0x5052 => add32(m, 0x18_DDE0, atoi(m, skip_token(m, p)))?,
        0x5446 => add32(m, 0x18_DDE4, atoi(m, skip_token(m, p)))?,
        0x4541 | 0x4641 | 0x4F41 => {
            // "AE"/"AF"/"AO" sex class level attitude: an enemy or ally
            let kind = m.r8(p + 1);
            let work = m.r32(WORK);
            let person = work.wrapping_add(0x11170);
            let class = work.wrapping_add(0x124F8);
            for i in 0..0x230 {
                m.w8(person.wrapping_add(i), 0);
            }
            for i in 0..0x4A {
                m.w8(class.wrapping_add(i), 0);
            }
            p = skip_token(m, p);
            match m.r8(p) {
                b'F' => m.w8(person + 0x40, m.r8(person + 0x40) | 1),
                b'O' => {
                    let other = (m.r16(player.wrapping_add(0x40)) & 1) ^ 1;
                    m.w16(person + 0x40, m.r16(person + 0x40) | other);
                }
                _ => {}
            }
            p = skip_token(m, p);
            m.w8(person + 0x43, atoi(m, p) as u8);
            p = skip_token(m, p);
            let n = atoi(m, p);
            m.w16(person + 0x225, n as u16);
            p = skip_token(m, p);
            m.w8(person + 0x81, atoi(m, p) as u8);
            class_file_name(m, n);
            h.load_file(m, NAME_BUF, class);
            if kind == b'E' {
                h.expand(m, ENEMY_NAME_FMT, person);
                crate::faction::add_person(
                    m,
                    |m| {
                        let owner = m.r32(PLAYER_ENTITY);
                        create_child(m, owner, 0, 0x27A)
                    },
                    person,
                    class,
                    0,
                )?;
            } else {
                h.expand(m, ALLY_NAME_FMT, person);
                crate::faction::add_person(
                    m,
                    |m| {
                        let owner = m.r32(PLAYER_ENTITY);
                        create_child(m, owner, 0, 0x27A)
                    },
                    person,
                    class,
                    1,
                )?;
            }
        }
        0x5449 => {
            // "IT group count index": a starting item
            p = skip_token(m, p);
            let group = atoi(m, p);
            let obj = create_child(m, m.r32(PLAYER_ENTITY), 0, 0x6B)?;
            m.w8(obj, 2);
            m.w16(obj.wrapping_add(0x15), 1);
            p = skip_token(m, p);
            let item = obj.wrapping_add(0x47);
            let count = atoi(m, skip_token(m, p));
            m.w8(ITEM_COUNT, (count as u8).wrapping_add(1));
            let index = atoi(m, p);
            // 5E540: a group past the lists reads off the address space
            m.guard(|m| item_of_kind(m, h, group as u16 as u32, index as u32, item))??;
            if m.r16(item.wrapping_add(0x20)) == 3 && m.r16(item.wrapping_add(0x22)) == 0x12 {
                m.w8(item.wrapping_add(0x31), 1);
                // 972C7: onto the arrows stack, this item deleted
                give_arrows(m, h, m.r32(PLAYER_ENTITY), obj, 1)?;
            } else {
                // 97101
                give_item(m, obj);
            }
        }
        _ => {
            let c = m.r8(p);
            let q = m.r32(QUESTION) << 2;
            match c {
                b'&' => m.w16(NO_MORE, 0),
                b'#' => set32(m, 0x19_0BE4u32.wrapping_add(q), atoi(m, p + 1))?,
                b'!' => set32(m, 0x19_0C14u32.wrapping_add(q), atoi(m, p + 1))?,
                b'?' => set32(m, 0x19_0C44u32.wrapping_add(q), atoi(m, p + 1))?,
                _ if ctype(m, c) & 0x20 != 0 => {
                    // "N n": skill N (ids past 22h fall back to 0)
                    let mut n = atoi(m, p);
                    if n >= 0x23 {
                        n = 0;
                    }
                    let a = player.wrapping_add(n.wrapping_mul(6) as u32);
                    let v = atoi(m, skip_token(m, p));
                    add16(m, a.wrapping_add(0x9D), v)?;
                }
                b'r' if ctype(m, m.r8(p + 1)) & 0x20 != 0 => {
                    // "rN n": social group N's reputation (unchecked N)
                    let n = atoi(m, p + 1);
                    let a = player.wrapping_add(n.wrapping_add(n) as u32);
                    let v = atoi(m, skip_token(m, p));
                    add16(m, a.wrapping_add(0x91), v)?;
                }
                _ => {}
            }
        }
    }
    while m.r8(p) != b'\n' {
        p += 1;
    }
    Some(p + 1)
}

// ---------------------------------------------------------------------
// sheet.c: skill advancement and level (3CCA3 and its helpers).
//
// More player record fields:
//   20   8 words  attributes (with 30, both capped at 100 together)
//   30   8 words  attributes, the other copy
//   50   dword    skills raised this tally, bit per skill 0..31
//   54   dword    skills 32..34 (bit n-32)
//   58   dword    level skill sum at the start (creation)
//   81   byte     level
//   82   byte     reflexes setting (0..4); 2 = uses count once
//   9F   skill uses, word, 6 bytes per skill (beside the value at 9D)
// Class record: 36 dword advancement multiplier, 16.16 fixed point.
//
// The x87 runs with control word 127Fh (set by the runtime at AA045):
// precision control = 53 bits, so each FPU step rounds as f64 does.

/// Per-skill advancement difficulty, words.
pub const ADVANCE_TABLE: u32 = 0x17_B4C0;
/// Skill name pointers, dwords.
pub const SKILL_NAMES: u32 = 0x17_CC27;
/// Pointer to "Your %s skill has improved."
pub const IMPROVED_FMT: u32 = 0x18_5073;
/// The skill that would have passed 100 (for the popup).
pub const MAXED_SKILL: u32 = 0x19_9640;
/// Flags; 4 = level up pending.
pub const STATUS_FLAGS: u32 = 0x19_40D9;
pub const PLAYER_SOUND_ENTITY: u32 = 0x19_5AA4;
pub const SKILLS: i32 = 0x23;

fn skill_at(m: &Machine, s: u32) -> u32 {
    m.r32(PLAYER).wrapping_add(s.wrapping_mul(6))
}

fn class_skill(m: &Machine, slot: u32) -> u32 {
    m.r8(m.r32(PLAYER_CLASS).wrapping_add(slot + 0x10)) as u32
}

fn skill_value(m: &Machine, s: u32) -> i32 {
    m.r16(skill_at(m, s).wrapping_add(0x9D)) as i16 as i32
}

/// 3D01C: count `n` uses of a skill, kept within 0..20000.
pub fn add_skill_uses(m: &mut Machine, skill: i32, n: i32) {
    let a = skill_at(m, skill as u32).wrapping_add(0x9F);
    m.w16(a, m.r16(a).wrapping_add(n as u16));
    let u = m.r16(a) as i16;
    if u < 0 {
        m.w16(a, 0);
    } else if u > 20000 {
        m.w16(a, 20000);
    }
}

/// 3D0A8: is any primary or major skill at exactly 100?
pub fn any_skill_mastered(m: &Machine) -> bool {
    (0..6).any(|i| skill_value(m, class_skill(m, i)) == 100)
}

/// 3D113: the sum levels are counted from — primary and major skills,
/// less the lowest major, plus the highest minor.
pub fn level_skill_sum(m: &Machine) -> i32 {
    let mut sum = 0i32;
    for i in 0..6 {
        sum = sum.wrapping_add(skill_value(m, class_skill(m, i)));
    }
    let mut low = skill_value(m, class_skill(m, 3));
    for i in 4..6 {
        low = low.min(skill_value(m, class_skill(m, i)));
    }
    sum = sum.wrapping_sub(low);
    let mut high = skill_value(m, class_skill(m, 6));
    for i in 7..12 {
        high = high.max(skill_value(m, class_skill(m, i)));
    }
    sum.wrapping_add(high)
}

/// A1649: the C library's pow for an integer exponent, square and
/// multiply (n = 0 gives 1).
fn powi(mut x: f64, mut n: u16) -> f64 {
    loop {
        let carry = n & 1;
        n >>= 1;
        if carry == 1 {
            break;
        }
        if n == 0 {
            return 1.0;
        }
        x *= x;
    }
    let (mut r, mut p) = (x, x);
    while n != 0 {
        p *= p;
        let carry = n & 1;
        n >>= 1;
        if carry == 1 {
            r *= p;
        }
    }
    r
}

/// x87 fistp of an integral value: out of range gives the integer
/// indefinite.
fn fist(v: f64) -> i32 {
    if (-2147483648.0..2147483648.0).contains(&v) { v as i32 } else { i32::MIN }
}

/// 3D2B6: has a skill been used enough to go up a point? Uses count by
/// the reflexes setting (x1.5 .. x0.5); the bar is
/// table[skill] * value * multiplier * 1.04^level * 2/5 + 1.
pub fn skill_advances(m: &Machine, value: i32, uses: i32, skill: i32) -> bool {
    let player = m.r32(PLAYER);
    let reflex = m.r8(player.wrapping_add(0x82)) as i32;
    let scale = 0x10000i32.wrapping_sub(reflex.wrapping_sub(2) << 13);
    let prod = scale.wrapping_mul(uses) as i64;
    let counted = ((if prod < 0 { prod + 0xFFFF } else { prod }) >> 16) as i32;
    let difficulty = m.r16(ADVANCE_TABLE.wrapping_add((skill as u32).wrapping_mul(2))) as i16;
    let d1 = difficulty as f64 * value as f64;
    let mult = m.r32(m.r32(PLAYER_CLASS).wrapping_add(0x36)) as i32;
    let d2 = mult as f64 * d1 * (1.0 / 65536.0);
    let level = m.r8(player.wrapping_add(0x81));
    let d3 = powi(1.04, level as u16) * d2;
    let bar = d3 * 2.0 / 5.0 + 1.0;
    counted >= fist(bar.trunc())
}

/// Routines outside sheet.c the tally reaches.
pub trait ProgressHooks {
    /// 66B7A (disease.c): take off vampirism's/lycanthropy's skill bonuses.
    fn strip_modifiers(&mut self, m: &mut Machine);
    /// 66C5B: put them back.
    fn restore_modifiers(&mut self, m: &mut Machine);
    /// 7CBA1: show a message line.
    fn message(&mut self, m: &mut Machine, text: u32);
    /// 3F09F (text.c): a TEXT.RSC popup.
    fn popup(&mut self, m: &mut Machine, id: u32, flag: u32);
    /// 69938 (sound.c): play a sound.
    fn sound(&mut self, m: &mut Machine, id: u32, entity: u32, volume: u32);
}

/// sprintf(NAME_BUF, fmt, s) from sheet.c line 2A2h (the checker's
/// call site and operation are kept). A pointer report the port lacks
/// (sprintf_args None: fmt below 10h with the checker in an unported
/// state) is not modelled.
fn format_s(m: &mut Machine, fmt: u32, s: u32) {
    crate::heap::mc_site(m, 0x17_0C67, 0x2A2);
    let _ = crate::printf::sprintf_args(m, NAME_BUF, fmt, &[s]);
}

/// 3CCA3: the skill tally — raise every skill used enough (up to 100;
/// past 95 not while a primary or major skill sits at 100), cap
/// attributes and skills at 100, then move the level one step towards
/// (sum - start + 28) / 15.
pub fn skill_tally(m: &mut Machine, h: &mut impl ProgressHooks) {
    let mastered = any_skill_mastered(m);
    let mut maxed = false;
    let player = m.r32(PLAYER);
    m.w32(player + 0x54, 0);
    m.w32(player + 0x50, m.r32(player + 0x54));
    h.strip_modifiers(m);
    for s in 0..SKILLS {
        let at = skill_at(m, s as u32);
        let value = m.r16(at + 0x9D) as i16 as i32;
        let uses = m.r16(at + 0x9F) as i16 as i32;
        if !skill_advances(m, value, uses, s) {
            continue;
        }
        m.w16(at + 0x9F, 0);
        let v = m.r16(at + 0x9D) as i16 as i32;
        if v >= 0x5F && mastered {
            continue;
        }
        if v < 100 {
            let name = m.r32(SKILL_NAMES.wrapping_add(s as u32 * 4));
            format_s(m, m.r32(IMPROVED_FMT), name);
            h.message(m, NAME_BUF);
            let at = skill_at(m, s as u32);
            m.w16(at + 0x9D, m.r16(at + 0x9D).wrapping_add(1));
            let p = m.r32(PLAYER);
            if s < 0x20 {
                m.w32(p + 0x50, m.r32(p + 0x50) | 1 << s);
            } else {
                m.w32(p + 0x54, m.r32(p + 0x54) | 1 << (s - 0x20));
            }
        } else if (0..6).any(|i| class_skill(m, i) == s as u32) {
            m.w32(MAXED_SKILL, s as u32);
            maxed = true;
        }
    }
    let p = m.r32(PLAYER);
    for i in 0..8 {
        if m.r16(p + 0x20 + 2 * i) as i16 > 100 || m.r16(p + 0x30 + 2 * i) as i16 > 100 {
            m.w16(p + 0x30 + 2 * i, 100);
            m.w16(p + 0x20 + 2 * i, 100);
        }
    }
    for s in 0..SKILLS as u32 {
        let at = p.wrapping_add(s * 6 + 0x9D);
        if m.r16(at) as i16 > 100 {
            m.w16(at, 100);
        }
    }
    let sum = level_skill_sum(m);
    let mut level = sum.wrapping_sub(m.r32(p + 0x58) as i32).wrapping_add(0x1C) / 15;
    h.restore_modifiers(m);
    if level < 1 {
        level = 1;
    }
    if maxed {
        h.popup(m, 0xFB4, 1);
        h.sound(m, 0x22, m.r32(PLAYER_SOUND_ENTITY), 100);
    }
    let cur = m.r8(p + 0x81) as i32;
    if cur != level {
        if cur < level {
            m.w8(p + 0x81, m.r8(p + 0x81).wrapping_add(1));
            m.w8(STATUS_FLAGS, m.r8(STATUS_FLAGS) | 4);
        } else {
            m.w8(p + 0x81, m.r8(p + 0x81).wrapping_sub(1));
        }
    }
}

// career.c's questionnaire: the twelve questions of BIOGnnT0.TXT asked
// (or answered by chance), each answer's effect lines applied, then the
// class's biography from TEXT.RSC written to BIO.DAT.

/// The questionnaire's file text (in [195C44], after a leading newline).
const CAREER_C: u32 = 0x17_0738;
const BIOG_FMT: u32 = 0x17_0741;
const BIOG_PICTURE: u32 = 0x17_0750;
const BIO_DAT: u32 = 0x17_075D;
/// The answers counted for the current question (word).
const ANSWERS: u32 = 0x19_0D64;
/// The answer taken (word).
const ANSWER: u32 = 0x19_0D66;
/// Where the current question's answers begin.
const ANSWER_TEXT: u32 = 0x19_0DE4;
/// Set: the questionnaire is shown (the player answers).
const SHOWN: u32 = 0x19_6D86;
/// The question's window: an entry of 0Ch bytes per line (x, y words).
const LAYOUT: u32 = 0x17_9F74;
/// The ten region bytes 245EF picks the questionnaire's region from.
const REGION_PICKS: u32 = 0x17_9FF8;

/// What the questionnaire reaches beyond career.c's rules.
pub trait StoryHooks: CareerHooks + crate::text::TextHooks {
    /// 7CA1F: draw the text at `text` at (x, y) (colour 91h, shadow 8Dh).
    fn draw(&mut self, m: &mut Machine, text: u32, x: i32, y: i32);
    /// 24AB1: the player clicks one of the answers (its index).
    fn choose(&mut self, m: &mut Machine) -> u16;
    /// 3F09F: the message box `id` (flag `flag`).
    fn message(&mut self, m: &mut Machine, id: u32, flag: u32);
}

/// CE7A7 (XnGine): the first of `n` positions from `p` where the word
/// is `w` (stepping a byte at a time), else 0.
pub fn find_word(m: &Machine, mut p: u32, w: u16, n: u32) -> u32 {
    let mut n = n;
    loop {
        if m.r16(p) == w {
            return p;
        }
        p = p.wrapping_add(1);
        n = n.wrapping_sub(1);
        if n == 0 {
            return 0;
        }
    }
}

/// 249CE: the lines of a question or answer from `p` (each ends CR LF; a
/// question's next lines are those led by tabs, which are skipped - an
/// answer, `one`, takes one line), drawn when shown at the window's line
/// [190D64] (+15h across, +5 down past the question, 10 a line). The CR
/// is cleared while drawing and put back.
fn lines(m: &mut Machine, h: &mut impl StoryHooks, mut p: u32, one: bool) -> u32 {
    let at = LAYOUT.wrapping_add((m.r16(ANSWERS) as i16 as i32 * 0xC) as u32);
    let x = (m.r16(at) as i16 as i32).wrapping_add(0x15);
    let mut y = m.r16(at + 2) as i16 as i32;
    if m.r16(ANSWERS) != 0 {
        y = y.wrapping_add(5);
    }
    loop {
        let cr = memchr(m, p, 0xD, 2000);
        m.w8(cr, 0);
        if m.r8(SHOWN) != 0 {
            h.draw(m, p, x as i16 as i32, y as i16 as i32);
        }
        y = y.wrapping_add(10);
        m.w8(cr, 0xD);
        p = cr.wrapping_add(2);
        if one || m.r8(p) != 9 {
            return p;
        }
        while m.r8(p) == 9 {
            p = p.wrapping_add(1);
        }
    }
}

/// 248FE: question text from `p` (past its number) and its answers, each
/// counted in [190D64] and laid out by 249CE; [190DE4] keeps where the
/// answers begin. Lines that do not start with a letter or digit after an
/// answer (its effect lines) are passed over; a digit-led line (the next
/// question) or the end stops. None where it would walk for ever.
fn question(m: &mut Machine, h: &mut impl StoryHooks, p: u32) -> Option<()> {
    let p = skip_token(m, p);
    m.w16(ANSWERS, 0);
    let mut p = lines(m, h, p, false);
    m.w32(ANSWER_TEXT, p);
    let (mut steps, mut restarts) = (0u32, 0);
    while ctype(m, m.r8(p)) & 0x20 == 0 && m.r8(p) != 0 {
        steps += 1;
        if steps > WALK_LIMIT {
            m.bound_stop();
            return None;
        }
        if m.faulted() {
            return Some(());
        }
        m.w16(ANSWERS, m.r16(ANSWERS).wrapping_add(1));
        let q = skip_token(m, p);
        p = lines(m, h, q, true);
        while ctype(m, m.r8(p)) & 0xE0 == 0 && m.r8(p) != 0 {
            steps += 1;
            if steps > WALK_LIMIT {
                m.bound_stop();
                return None;
            }
            if m.faulted() {
                return Some(());
            }
            p = memchr(m, p, 10, 2000).wrapping_add(1);
            // as in 2487C: a second restart at 1 only repeats itself
            if p == 1 {
                restarts += 1;
                if restarts == 2 {
                    m.bound_stop();
                    return None;
                }
            }
        }
    }
    Some(())
}

/// How many lines a walk may pass before the port takes it as the
/// original's endless one (a backstop; the restart below catches the
/// usual case). Both are bound stops, where gen_story stops the original
/// too (2487C at 248BA, 248FE at 2495F/249A2/249BD).
const WALK_LIMIT: u32 = 0x4_0000;

/// 2487C: find question `n` (a line led by a digit whose number is `n`)
/// in the questionnaire at [195C44] and lay it out (248FE). Without one
/// the search walks on past the text: None where it faults or would walk
/// for ever.
fn find_question(m: &mut Machine, h: &mut impl StoryHooks, n: i32) -> Option<()> {
    let mut p = m.r32(CLASS_RECORDS);
    let mut restarts = 0;
    for _ in 0..WALK_LIMIT {
        p = memchr(m, p, 10, 2000).wrapping_add(1);
        if m.faulted() {
            return None;
        }
        // no newline within 2000 bytes: the walk starts again at 1; the
        // second time round it can only repeat itself (it writes nothing)
        if p == 1 {
            restarts += 1;
            if restarts == 2 {
                m.bound_stop();
                return None;
            }
        }
        if ctype(m, m.r8(p)) & 0x20 != 0 && atoi(m, p) == n {
            return question(m, h, p);
        }
    }
    m.bound_stop();
    None
}

/// 24BD9: a random answer: [190D66] = 7D6AE(0, [190D64] - 1), the answer
/// count a signed word.
fn random_answer(m: &mut Machine) -> Option<()> {
    let n = m.r16(ANSWERS) as i16 as i32;
    let pick = crate::random::range(m, 0, n - 1)?;
    m.w16(ANSWER, pick as u16);
    Some(())
}

/// 24C06: apply answer [190D66] to question `q` ([190CAC]): its line
/// ("a.", "b."... among the answers), then each tab-led effect line after
/// it (24C88).
fn apply_answer(m: &mut Machine, h: &mut impl StoryHooks, q: u32) -> Option<()> {
    m.w32(QUESTION, q);
    let w = 0x2E61u16.wrapping_add(m.r16(ANSWER));
    let at = find_word(m, m.r32(ANSWER_TEXT), w, 2000);
    let mut p = memchr(m, at, 10, 2000).wrapping_add(1);
    while m.r8(p) == 9 {
        p = biography_line(m, h, p)?;
    }
    Some(())
}

/// 245EF: the background questionnaire of class `class` (12h: the custom
/// class, taken as its nearest standard class 25340), shown and answered
/// by the player when `shown`, else answered at random (24BD9); then the
/// class's biography (TEXT.RSC record 1014h + class, its FDh/FCh made
/// line ends and FBh spaces) written to BIO.DAT and the box 23h shown.
/// Before: the player's +91h ten bytes kept at [196D7C], [196266] a roll
/// of 0..5, the region [190D68] one of ten, [190D6A] = 1, and two rolls
/// kept at [190C74] and [190C78]. None where the original faults.
pub fn questionnaire(m: &mut Machine, h: &mut impl StoryHooks, class: i32, shown: bool) -> Option<()> {
    m.guard(|m| questionnaire_inner(m, h, class, shown))?
}

fn questionnaire_inner(m: &mut Machine, h: &mut impl StoryHooks, mut class: i32, shown: bool) -> Option<()> {
    use crate::cstring::{memcpy_at, memset_at};
    use crate::random::{rand, range};
    m.w8(SHOWN, shown as u8);
    let reps = m.r32(PLAYER).wrapping_add(0x91);
    memcpy_at(m, 0x19_6D7C, reps, 10, CAREER_C, 0x30, 10);
    let roll = rand(m) as i32;
    m.w8(0x19_6266, (roll % 6) as u8);
    let k = range(m, 0, 9)?;
    m.w16(REGION, m.r8(REGION_PICKS.wrapping_add(k as u32)) as u16);
    m.w16(NO_MORE, 1);
    let a = rand(m);
    m.w32(0x19_0C74, a);
    let b = rand(m);
    m.w32(0x19_0C78, b);
    if class == 0x12 {
        class = nearest_class(m, h);
    }
    crate::disk::sprintf_at(m, CAREER_C, 0x3B, NAME_BUF, BIOG_FMT, &[class as u32])?;
    let text = m.r32(CLASS_RECORDS);
    memset_at(m, text, 0, 64000, CAREER_C, 0x3C, 4);
    h.load_file(m, NAME_BUF, text.wrapping_add(1));
    m.w8(m.r32(CLASS_RECORDS), 10);
    if shown {
        h.load_file(m, BIOG_PICTURE, m.r32(WORK));
    }
    for q in 0..12 {
        if shown {
            memcpy_at(m, m.r32(0x14_3550), m.r32(WORK), 64000, CAREER_C, 0x45, 4);
            m.w8(0x14_7964, m.r8(0x14_7964) & 0xFE);
        }
        find_question(m, h, q + 1)?;
        if m.faulted() {
            return None;
        }
        if shown {
            let pick = h.choose(m);
            m.w16(ANSWER, pick);
        } else {
            random_answer(m)?;
        }
        apply_answer(m, h, q as u32)?;
        if m.faulted() {
            return None;
        }
    }
    let id = (class + 0x1014) as i16 as i32 as u32;
    let bio = crate::text::load_record(m, h, id, 0, 0)?;
    let mut p = bio;
    while m.r8(p) != 0 {
        match m.r8(p) {
            0xFD | 0xFC => m.w8(p, 0),
            0xFB => m.w8(p, 0x20),
            _ => {}
        }
        p = p.wrapping_add(1);
        if m.faulted() {
            return None;
        }
    }
    crate::disk::write_hd(m, BIO_DAT, bio, p.wrapping_sub(bio).wrapping_add(1))?;
    if bio != 0 && bio != 0x9797_9797 {
        crate::heap::release(m, bio, CAREER_C, 0x5E);
    }
    h.message(m, 0x23, 1);
    Some(())
}
