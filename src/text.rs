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
//! Ported handlers are listed in text_ported.txt (the generator reads it);
//! any other gives None, as does a handler returning a pointer below 1000
//! (the original reports an error then).

use crate::character::atoi;
use crate::cstring::{memcpy_at, strcpy_at, strlen};
use crate::machine::{MEM_TOP, Machine};
use crate::random::rand;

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
    /// name `other` (0 if none).
    fn quest_symbol(&mut self, m: &mut Machine, name: u32, kind: u32, other: u32) -> u32;
}

fn ok(a: u32, n: u32) -> Option<()> {
    (a as u64 + n as u64 <= MEM_TOP as u64).then_some(())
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
        ok(a.wrapping_add(i), 4)?;
        ok(b.wrapping_add(i), 4)?;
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

/// A0DD9 itoa (base 10, signed) into `buf`; returns buf.
fn itoa(m: &mut Machine, v: i32, buf: u32) -> u32 {
    let s = v.to_string();
    for (i, b) in s.bytes().chain([0]).enumerate() {
        m.w8(buf + i as u32, b);
    }
    buf
}

/// A0D8F utoa (base 10).
fn utoa(m: &mut Machine, v: u32, buf: u32) -> u32 {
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

/// A handler by its address; None if not ported.
fn handler(m: &mut Machine, at: u32) -> Option<u32> {
    let blank = m.r32(BLANK);
    let p = m.r32(PLAYER);
    Some(match at {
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
        0x4_6754 => m.r32(0x17_D042 + 4 * (m.r8(0x19_6267) ^ 1) as u32),
        0x4_8160 => m.r32(0x17_D042 + 4 * m.r8(0x19_6267) as u32),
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

/// 4633F: expand `src` into `dst`; returns the end of the output (its
/// NUL). None where a handler is not ported, the original reports an
/// error, or reads leave the address space.
pub fn expand(m: &mut Machine, h: &mut impl TextHooks, src: u32, dst: u32) -> Option<u32> {
    let mut out = dst;
    m.w32(OUT_START, dst);
    let r = rand(m);
    m.w32(SEED, r);
    let mut p = src;
    // local buffer of the original's frame
    let mut buf: Vec<u8>;
    loop {
        ok(p, 1)?;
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
            // land on the source pointer next to it (the original runs wild)
            const FRAME: usize = 0x400;
            buf = Vec::new();
            loop {
                ok(p, 1)?;
                let b = m.r8(p);
                if b == b'_' || b == b'`' {
                    break;
                }
                buf.push(b);
                if buf.len() >= FRAME {
                    return None;
                }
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
                    ok(p, 1)?;
                    let b = m.r8(p);
                    if b == b'_' {
                        break;
                    }
                    buf.push(b);
                    if buf.len() >= FRAME {
                        return None;
                    }
                    p += 1;
                }
                let b = hash_of(&buf);
                h.quest_symbol(m, a, kind as u32, b)
            } else {
                h.quest_symbol(m, hash_of(&buf), kind as u32, 0)
            };
            let mut t = text;
            loop {
                ok(t, 1)?;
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
                    ok(entry.wrapping_add(5), 4)?;
                    let r = handler(m, m.r32(entry + 5))?;
                    if r < 1000 {
                        return None;
                    }
                    // the copy faults where the string leaves the address
                    // space (%gdd's table read one byte off always does)
                    let mut e = r;
                    loop {
                        ok(e, 1)?;
                        if m.r8(e) == 0 {
                            break;
                        }
                        e += 1;
                    }
                    ok(out, e - r + 1)?;
                    strcpy_at(m, out, r, 4, PARSE_C, 0x7D);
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
