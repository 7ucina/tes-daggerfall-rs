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

use crate::machine::{MEM_TOP, Machine};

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

/// Routines outside career.c that creation reaches.
pub trait CareerHooks {
    /// 6CB53 (disk.c): load the file named at `name` into `dest`.
    fn load_file(&mut self, m: &mut Machine, name: u32, dest: u32);
    /// 192EE (faction.c): the faction record for `id`, or 0.
    fn faction(&mut self, m: &mut Machine, id: i32) -> u32;
    /// 4633F (parse.c): expand the text macro at `fmt` (a name) into `dest`.
    fn expand(&mut self, m: &mut Machine, fmt: u32, dest: u32);
    /// 1C713 (faction.c): add the background's person (0 enemy, 1 ally).
    fn add_person(&mut self, m: &mut Machine, person: u32, class: u32, ally: u32);
    /// 8DCE3 (object.c): a new object owned by `owner`.
    fn new_object(&mut self, m: &mut Machine, owner: u32, a: u32, kind: u32) -> u32;
    /// 5E540 (equip.c): make an item of `group`/`index` at `dest`.
    fn make_item(&mut self, m: &mut Machine, group: u32, index: i32, dest: u32);
    /// 972C7 (inven.c): give `object` to `owner` (equipped).
    fn give_item(&mut self, m: &mut Machine, owner: u32, object: u32, flag: u32);
    /// 97101 (inven.c): put `object` into the player's inventory.
    fn stow_item(&mut self, m: &mut Machine, object: u32);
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
                h.add_person(m, person, class, 0);
            } else {
                h.expand(m, ALLY_NAME_FMT, person);
                h.add_person(m, person, class, 1);
            }
        }
        0x5449 => {
            // "IT group count index": a starting item
            p = skip_token(m, p);
            let group = atoi(m, p);
            let obj = h.new_object(m, m.r32(PLAYER_ENTITY), 0, 0x6B);
            m.w8(obj, 2);
            m.w16(obj.wrapping_add(0x15), 1);
            p = skip_token(m, p);
            let item = obj.wrapping_add(0x47);
            let count = atoi(m, skip_token(m, p));
            m.w8(ITEM_COUNT, (count as u8).wrapping_add(1));
            let index = atoi(m, p);
            h.make_item(m, group as u16 as u32, index, item);
            if m.r16(item.wrapping_add(0x20)) == 3 && m.r16(item.wrapping_add(0x22)) == 0x12 {
                m.w8(item.wrapping_add(0x31), 1);
                h.give_item(m, m.r32(PLAYER_ENTITY), obj, 1);
            } else {
                h.stow_item(m, obj);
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
