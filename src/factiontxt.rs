//! faction.c proper: loading FACTION.TXT (1B69D) into the faction tree,
//! and laying a save's faction records over it (1CA8C).
//!
//! The text: '#' and an id start a record; the tabs before the '#' on its
//! line give its depth in the tree. Keywords, hashed as `h = h*2 +
//! tolower(c)` and looked up in the table at 179D9C, set its fields:
//!   0 type (+0)  1 name (+3, to the end of the line)  2 rep (+1Dh)
//!   3/15/16 ignored numbers  4 region (+1, minus 1 unless FFh)
//!   5 power (+1Fh)  6 flags (+25h, OR)  7 ally (+38h list)
//!   8 enemy (+44h list)  9 +2  10 +33h  11 the "a b" pair at +2Fh/+31h
//!   12/13/14 +35h/+36h/+37h  17 ignored line  18 +23h
//! ';' comments to the end of the line; ':' and spaces are skipped.

use crate::faction::{COUNT, TREE, find};
use crate::machine::Machine;

pub trait FactionLoadHooks {
    /// 50069: the fatal error box's message (Machine::fatal_box ends the game).
    fn error(&mut self, m: &mut Machine, text: u32);
    /// 1CA8C reads its count into a stack local [ebp-1Ch] and each record
    /// into another [ebp-80h] (5Ch bytes): where a read gives less (the
    /// save gone) the original keeps what the stack held there, which the
    /// port doesn't. These are the count and record before the count's
    /// read (generators capture them at 1CAA7). None, the default: a
    /// failed count read stops the load.
    fn saved_stale(&mut self, _m: &mut Machine) -> Option<(u32, [u8; 0x5C])> {
        None
    }
}

const REP: u32 = 0x1D;
const ID: u32 = 0x21;
const NEXT: u32 = 0x50;
const CHILD: u32 = 0x54;
const PARENT: u32 = 0x58;

const FACTION_TXT: u32 = 0x17_043C;
const READ_ERROR: u32 = 0x17_0448;
const SOURCE: u32 = 0x17_0464; // "faction.c"
const UNKNOWN_COMMAND: u32 = 0x17_046E; // with the line number
const MESSAGE: u32 = 0x19_03A4;
/// The 90000-byte work buffer the file is read into (pointer).
pub const WORK: u32 = 0x14_7954;
/// The last record committed at each depth (dwords).
pub const DEPTHS: u32 = 0x19_66BC;
/// Which of the two words at +2Fh the pair field fills next.
pub const PAIR_SLOT: u32 = 0x19_6732;
const KEYWORDS: u32 = 0x17_9D9C;
const PAIR_PICKS: u32 = 0x17_A25C;
const CTYPE: u32 = 0x17_8630;

/// The port's stand-in for the loader's stack record (5Ch bytes).
pub const RECORD: u32 = 0x3E_D000;
/// The port's stand-in for 1CA8C's stack count and record.
pub const SAVED: u32 = 0x3E_D100;

fn is_digit(m: &Machine, c: u8) -> bool {
    m.r8(CTYPE + ((c as u32 + 1) & 0xFF)) & 0x20 != 0
}

/// The handlers' "skip the number": digits, '-' and '+'.
fn skip_number(m: &Machine, mut p: u32) -> u32 {
    loop {
        let c = m.r8(p);
        if is_digit(m, c) || c == b'-' || c == b'+' {
            p += 1;
        } else {
            return p;
        }
    }
}

fn skip_to_cr(m: &Machine, mut p: u32) -> u32 {
    while m.r8(p) != 0x0D {
        p += 1;
    }
    p
}

/// The 19 field handlers (1BD1A..1C6CE) by keyword index: the field at
/// `p` into the record `rec`; returns where the text goes on.
fn field(
    m: &mut Machine,
    i: u32,
    rec: u32,
    p: u32,
    allies: &mut u32,
    enemies: &mut u32,
) -> Option<u32> {
    let num = |m: &Machine| crate::character::atoi(m, p) as u32;
    let next = match i {
        0 => {
            m.w8(rec, num(m) as u8);
            skip_number(m, p)
        }
        1 => {
            // the name, to the end of the line, unbounded and unterminated
            let mut q = p;
            let mut k = 0u32;
            while !matches!(m.r8(q), 0x0D | 0x0A) {
                let c = m.r8(q);
                m.w8(rec.wrapping_add(k).wrapping_add(3), c);
                q += 1;
                k += 1;
            }
            q
        }
        2 => {
            m.w16(rec + REP, num(m) as u16);
            skip_number(m, p)
        }
        4 => {
            m.w8(rec + 1, num(m) as u8);
            if m.r8(rec + 1) != 0xFF {
                m.w8(rec + 1, m.r8(rec + 1).wrapping_sub(1));
            }
            skip_number(m, p)
        }
        5 => {
            m.w16(rec + 0x1F, num(m) as u16);
            skip_number(m, p)
        }
        6 => {
            m.w16(rec + 0x25, m.r16(rec + 0x25) | num(m) as u16);
            skip_number(m, p)
        }
        7 | 8 => {
            // the "too many" check compares the counter's address with 4,
            // so it never fires: a fourth ally lands in the first enemy
            // slot, and further ones run on through the record (kept)
            let (count, base) = if i == 7 { (allies, 0x38) } else { (enemies, 0x44) };
            // past the 5Ch record the original writes over its own frame's
            // locals (the text pointer among them): not modelled
            if base + 4 * *count + 4 > 0x5C {
                return None;
            }
            let v = num(m);
            m.w32(rec.wrapping_add(base).wrapping_add(count.wrapping_mul(4)), v);
            *count = count.wrapping_add(1);
            skip_number(m, p)
        }
        9 => {
            m.w8(rec + 2, num(m) as u8);
            skip_number(m, p)
        }
        10 => {
            m.w16(rec + 0x33, num(m) as u16);
            skip_to_cr(m, p)
        }
        18 => {
            m.w16(rec + 0x23, num(m) as u16);
            skip_to_cr(m, p)
        }
        11 => {
            // "a b": (a << 7) | b into the next of the two words at +2Fh
            // (the first copied to +31h); a of -1 picks 5Bxxh at random
            let a = num(m);
            let mut q = skip_number(m, p);
            while m.r8(q) <= 0x20 {
                q += 1;
            }
            let b = crate::character::atoi(m, q) as u32;
            let mut v = (a << 7) | b;
            let slot = rec + 0x2F + 2 * m.r8(PAIR_SLOT) as u32;
            m.w16(slot, v as u16);
            q = skip_number(m, q);
            if a == 0xFFFF_FFFF {
                let r = crate::random::range(m, 0, 9)?;
                v = 0x5B00 | m.r8(PAIR_PICKS.wrapping_add(r as u32)) as u32;
                m.w16(slot, v as u16);
            }
            if m.r8(PAIR_SLOT) == 0 {
                m.w16(rec + 0x31, m.r16(rec + 0x2F));
            }
            m.w8(PAIR_SLOT, m.r8(PAIR_SLOT) ^ 1);
            q
        }
        12 => {
            m.w8(rec + 0x35, num(m) as u8);
            skip_number(m, p)
        }
        13 => {
            m.w8(rec + 0x36, num(m) as u8);
            skip_number(m, p)
        }
        14 => {
            m.w8(rec + 0x37, num(m) as u8);
            skip_number(m, p)
        }
        17 => skip_to_cr(m, p),
        _ => skip_number(m, p), // 3, 15, 16
    };
    Some(next)
}

/// 1BBE2: commit the record at `rec` (read at tab depth `depth`) into the
/// tree slot `dest`: a random 32-bit value at +27h and 20..70 at +2Bh,
/// linked under the nearest shallower record and after the last one at
/// its depth. None for a depth past 15 (the original's clearing of the
/// deeper slots then runs over gigabytes).
pub fn commit(m: &mut Machine, rec: u32, depth: u32, dest: u32) -> Option<()> {
    m.w8(PAIR_SLOT, 0);
    let from = DEPTHS.wrapping_add(depth.wrapping_mul(4)).wrapping_add(4);
    let n = 0x10u32.wrapping_sub(depth).wrapping_mul(4).wrapping_sub(4);
    if n > 0x40 {
        return None; // a depth past 15 clears gigabytes
    }
    crate::cstring::memset_at(m, from, 0, n, SOURCE, 0x443, 4);
    let hi = crate::random::rand(m) << 16;
    let v = hi | crate::random::rand(m);
    m.w32(rec + 0x27, v);
    let r = crate::random::range(m, 0, 0x32)?;
    m.w32(rec + 0x2B, (r + 0x14) as u32);
    crate::cstring::memcpy_at(m, dest, rec, 0x5C, SOURCE, 0x449, 4);
    let slot = |d: u32| DEPTHS.wrapping_add(d.wrapping_mul(4));
    if depth == 0 {
        m.w32(dest + PARENT, 0);
    } else {
        // searches down past the table when no shallower record is open,
        // to the first nonzero dword below it (a run off the address space
        // is caught by load_text's guard)
        let mut i = depth.wrapping_sub(1);
        while m.r32(slot(i)) == 0 {
            i = i.wrapping_sub(1);
        }
        m.w32(dest + PARENT, m.r32(slot(i)));
        if m.r32(slot(depth)) == 0 {
            let up = m.r32(slot(i));
            m.w32(up + CHILD, dest);
        }
    }
    if m.r32(slot(depth)) != 0 {
        let prev = m.r32(slot(depth));
        m.w32(prev + NEXT, dest);
    }
    m.w32(slot(depth), dest);
    Some(())
}

/// The faction block freed (1BB95 at its line 43Ah, 1B69D at 3CDh).
fn free_block(m: &mut Machine, line: u32) {
    let t = m.r32(TREE);
    if t != 0 && t != 0x9797_9797 {
        crate::heap::release(m, t, SOURCE, line);
        m.w32(TREE, 0x9797_9797);
    }
}

/// 1BB95: free the faction block.
pub fn free_factions(m: &mut Machine) {
    free_block(m, 0x43A);
}

/// 1B69D: load FACTION.TXT into a fresh block (one 5Ch record per '#' in
/// the file, comments included), then put the links back. An unknown
/// keyword (or no file) shows the fatal error box: None, the game ended.
/// None also where the original faults.
pub fn load_text(m: &mut Machine, h: &mut impl FactionLoadHooks) -> Option<()> {
    m.guard(|m| load_text_inner(m, h))?
}

fn load_text_inner(m: &mut Machine, h: &mut impl FactionLoadHooks) -> Option<()> {
    let mut line = 1u32;
    let mut have = false;
    let (mut enemies, mut allies) = (0u32, 0u32);
    let mut tabs = 0u32;
    let mut depth = 0u32;
    m.w8(PAIR_SLOT, 0);
    let fd = crate::disk::open(m, FACTION_TXT)?;
    if (fd as i32) < 1 && m.fatal_box(|m| h.error(m, READ_ERROR)) {
        return None;
    }
    let work = m.r32(WORK);
    let len = crate::clib::read(m, fd, work, 90000);
    crate::clib::close(m, fd);
    m.w32(COUNT, 0);
    let mut i = 0u32;
    while (i as i32) < len as i32 {
        if m.r8(work.wrapping_add(i)) == b'#' {
            m.w32(COUNT, m.r32(COUNT).wrapping_add(1));
        }
        i += 1;
    }
    free_block(m, 0x3CD);
    let size = m.r32(COUNT).wrapping_mul(0x5C);
    let block = crate::heap::alloc(m, size, SOURCE, 0x3CF);
    m.w32(TREE, block);
    let mut dest = block;
    crate::cstring::memset_at(m, dest, 0, size, SOURCE, 0x3D0, 4);
    crate::cstring::memset_at(m, RECORD, 0, 0x5C, SOURCE, 0x3D1, 4);
    let mut p = work;
    m.w8(work.wrapping_add(len), 0);
    loop {
        let c = m.r8(p);
        if c == 0 {
            break;
        }
        match c {
            b' ' | 0x0D | b':' => p += 1,
            0x0A => {
                line = line.wrapping_add(1);
                p += 1;
                tabs = 0;
            }
            0x09 => {
                tabs = tabs.wrapping_add(1);
                p += 1;
            }
            b'#' => {
                if have {
                    commit(m, RECORD, depth, dest)?;
                    dest = dest.wrapping_add(0x5C);
                    depth = tabs;
                    tabs = 0;
                    crate::cstring::memset_at(m, RECORD, 0, 0x5C, SOURCE, 0x3F4, 4);
                    enemies = 0;
                    allies = 0;
                }
                have = true;
                p += 1;
                let id = crate::character::atoi(m, p);
                m.w16(RECORD + ID, id as u16);
                while is_digit(m, m.r8(p)) {
                    p += 1;
                }
            }
            b';' => {
                while !matches!(m.r8(p), 0x0D | 0x0A) {
                    p += 1;
                }
            }
            _ => {
                let mut hash = 0u32;
                while m.r8(p) > 0x20 && m.r8(p) != b':' {
                    let c = m.r8(p) as u32;
                    p += 1;
                    hash = (hash << 1).wrapping_add(crate::cstring::tolower(c));
                }
                match (0..0x13u32).find(|&k| m.r16(KEYWORDS + 6 * k) as u32 == hash) {
                    Some(k) => {
                        while m.r8(p) <= 0x20 || m.r8(p) == b':' {
                            p += 1;
                        }
                        p = field(m, k, RECORD, p, &mut allies, &mut enemies)?;
                    }
                    None => {
                        crate::heap::mc_site(m, SOURCE, 0x419);
                        crate::printf::sprintf_args(m, MESSAGE, UNKNOWN_COMMAND, &[line])?;
                        if m.fatal_box(|m| h.error(m, MESSAGE)) {
                            return None;
                        }
                    }
                }
            }
        }
    }
    if have {
        commit(m, RECORD, depth, dest)?;
    }
    crate::save::relink(m, m.r32(TREE));
    Some(())
}

/// 1CA8C: the factions of a save: FACTION.TXT afresh (1BB95, 1B69D),
/// then each saved record's first 50h bytes laid over the faction with
/// its id (reputation clamped to -100..100; a saved id no longer in the
/// tree writes at address 0, as the original does), links put back. A
/// count or record a read doesn't fill keeps the stack's stale bytes
/// (FactionLoadHooks::saved_stale; None there stops at a failed count).
pub fn load_saved(m: &mut Machine, h: &mut impl FactionLoadHooks, fd: u32) -> Option<()> {
    free_factions(m);
    load_text(m, h)?;
    // the count's and record's slots hold stale stack until read
    let stale = h.saved_stale(m);
    if let Some((count, rec)) = stale {
        m.w32(SAVED, count);
        m.mem[(SAVED + 4) as usize..(SAVED + 4 + 0x5C) as usize].copy_from_slice(&rec);
    }
    if crate::clib::read(m, fd, SAVED, 4) != 4 && stale.is_none() {
        return None;
    }
    let n = m.r32(SAVED) as i32;
    let rec = SAVED + 4;
    let mut i = 0;
    while i < n {
        crate::clib::read(m, fd, rec, 0x5C);
        if m.r16(rec + REP) as i16 > 100 {
            m.w16(rec + REP, 100);
        }
        if (m.r16(rec + REP) as i16) < -100 {
            m.w16(rec + REP, (-100i16) as u16);
        }
        let to = find(m, m.r16(rec + ID) as i16 as i32 as u32);
        crate::cstring::memcpy_at(m, to, rec, 0x50, SOURCE, 0x59C, 4);
        i += 1;
    }
    crate::save::relink(m, m.r32(TREE));
    Some(())
}
