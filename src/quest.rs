//! The quest system's core data (qkey.c, qmisc.c; quests.c's start).
//!
//! A running quest is a kind-0Eh object (flags 3) whose block (+47h) is a
//! copy of its QBN file, loaded whole (quests.c 4BDB7); [199764] points at
//! the current one ([19976C] at the one last started). The block:
//!   +00 word  quest number (its byte also at object +26h)
//!   +06       the file's name (8 bytes, from the start's argument)
//!   +10 word  item count        +16 word  place count
//!   +18 word  person count      +1C word  clock count
//!   +1E word  foe count
//!   +24 words section offsets, by kind, from the block's start (signed);
//!             section 'kind' holds records of [199788 + 2*kind] bytes.
//! Sections and their records as 2CE9E reads them:
//!   0 items   13h bytes: +02 bit 80h 'not yet named', +07 symbol, +0B object
//!   3 places  14h bytes: +03 bit 80h, +04/+06 the place's kind and faction
//!             (-1 / id), +08 symbol, +0C object
//!   4 people  18h bytes: +02 bit 80h, +0C symbol, +10 object
//!   6 clocks  21h bytes: +11 minutes, +1D symbol
//!   7 foes    0Eh bytes: +06 symbol, +0A object (a creature)
//! Symbols are 998C8 hashes of the names in the quest's text.
//!
//! The quest-item list (the inventory icons of quest items): ten 10-byte
//! slots at 195A14: +0 picture byte, +1 quest number, +2 object (0 free),
//! +6 the picture's frame record.
//!
//! The command interpreter (qcom.c 29958..2C589) is not ported yet; see
//! docs/ROUNDS.md and the next round's notes at the end of this file.

use crate::cstring::strcpy_at;
use crate::faction;
use crate::machine::Machine;
use crate::names::{building_name, seeded_name};
use crate::printf::sprintf_args;
use crate::qinit::building_kind;
use crate::text::{TextHooks, expand, itoa};
use crate::{clib, disk};

/// The current quest's block.
pub const CURRENT: u32 = 0x19_9764;
/// Record size per section kind (words).
pub const RECORD_SIZES: u32 = 0x19_9788;
/// The last item symbol looked up (block).
const LAST_ITEM: u32 = 0x19_5A80;
const NUMBER_BUF: u32 = 0x19_0FE4;
const EXPAND_BUF: u32 = 0x19_0B44;
const PATH_BUF: u32 = 0x19_03A4;
const BLANK: u32 = 0x18_467C;
const REGION_NAMES: u32 = 0x18_37E8;
const REGION_SET: u32 = 0x18_41E3;
const REGION: u32 = 0x19_6268;
const FOE_SETS: u32 = 0x17_A144;
const QKEY_C: u32 = 0x17_08F0;
const ITEM_LIST: u32 = 0x19_5A14;

/// 342E3: the person keeping building record `building` among the quests
/// (the kind-0Eh objects in the quest list under [195A00]): each quest is
/// made current ([195D00] the object, [199780] its block); its people
/// (section 4, 18h-byte records, [+18h] of them) are matched on their
/// person object's +5Bh against the building's +14h, then its places
/// (section 3, 14h bytes, [+16h] of them) on their object's block +14h.
/// [1962A3] is left as the last record looked at's flag (people +2 bit
/// 40h, places +2 bit 4000h). The match's object, or 0.
pub fn building_keeper(m: &mut Machine, building: u32) -> u32 {
    let mut q = m.r32(m.r32(0x19_5A00).wrapping_add(0x3F));
    while q != 0 {
        let next = m.r32(q.wrapping_add(0x37));
        if m.r8(q) == 0xE {
            m.w32(0x19_5D00, q);
            let block = q.wrapping_add(0x47);
            m.w32(0x19_9780, block);
            let mut rec = section(m, m.r32(0x19_9780), 4);
            let mut i = 0i32;
            while i < m.r16(m.r32(0x19_9780).wrapping_add(0x18)) as i16 as i32 {
                let who = m.r32(rec.wrapping_add(0x10));
                m.w8(0x19_62A3, (m.r8(rec.wrapping_add(2)) & 0x40 != 0) as u8);
                if who != 0 && m.r32(building.wrapping_add(0x14)) == m.r32(who.wrapping_add(0x5B)) {
                    return who;
                }
                rec = rec.wrapping_add(0x18);
                i += 1;
            }
            let mut rec = section(m, m.r32(0x19_9780), 3);
            let mut i = 0i32;
            while i < m.r16(m.r32(0x19_9780).wrapping_add(0x16)) as i16 as i32 {
                let at = m.r32(rec.wrapping_add(0xC));
                m.w8(0x19_62A3, (m.r16(rec.wrapping_add(2)) & 0x4000 != 0) as u8);
                if m.r32(building.wrapping_add(0x14)) == m.r32(at.wrapping_add(0x47 + 0x14)) {
                    return at;
                }
                rec = rec.wrapping_add(0x14);
                i += 1;
            }
        }
        q = next;
    }
    0
}

/// 309E8: the start of section `kind` of the quest block `q`.
pub fn section(m: &Machine, q: u32, kind: u32) -> u32 {
    let off = m.r16(q.wrapping_add(0x24).wrapping_add(2 * (kind as i16 as i32 as u32))) as i16 as i32;
    q.wrapping_add(off as u32)
}

/// 30A23: record `index` of section `kind`.
pub fn record(m: &Machine, q: u32, kind: u32, index: u32) -> u32 {
    let k = kind as i16 as i32 as u32;
    let size = m.r16(RECORD_SIZES.wrapping_add(2 * k)) as i16 as i32;
    section(m, q, kind).wrapping_add(size.wrapping_mul(index as i16 as i32) as u32)
}

/// Search section `kind` (count word at `count`, records of `stride`
/// bytes, the symbol at `at`) for `sym`: (index reached, record).
fn search(m: &Machine, q: u32, kind: u32, count: u32, stride: u32, at: u32, sym: u32) -> (i32, u32) {
    let mut rec = section(m, q, kind);
    let mut i = 0;
    while (m.r16(q + count) as i16 as i32) > i && m.r32(rec + at) != sym {
        i += 1;
        rec = rec.wrapping_add(stride);
    }
    (i, rec)
}

fn found(m: &Machine, q: u32, count: u32, i: i32) -> bool {
    (m.r16(q + count) as i16 as i32) > i
}

/// 2CE9E: the text of the current quest's symbol `sym` (a name hash):
/// `flags`' low nibble and high nibble choose which text of a place,
/// person or clock; `other` a second clock to add. Items, then people,
/// places, foes and clocks are searched; finding none gives "BLANK".
pub fn symbol(m: &mut Machine, h: &mut impl TextHooks, sym: u32, flags: u32, other: u32) -> Option<u32> {
    let q = m.r32(CURRENT);
    if q == 0 {
        return Some(m.r32(BLANK));
    }
    // items
    let (i, rec) = search(m, q, 0, 0x10, 0x13, 7, sym);
    if found(m, q, 0x10, i) {
        m.w8(rec + 2, m.r8(rec + 2) & 0x7F);
        let obj = m.r32(rec + 0xB);
        if obj != 0 {
            let item = obj + 0x47;
            m.w32(LAST_ITEM, item);
            if m.r16(item + 0x20) == 0x1C && m.r16(item + 0x22) == 0 {
                return Some(itoa(m, m.r32(item + 0x24) as i32, NUMBER_BUF));
            }
            if m.r16(item + 0x20) == 7 {
                // a book: its first 0EAh bytes, read from books\bok%05d.txt
                let buf = m.r32(0x14_7954).wrapping_add(0x1_5F90);
                crate::heap::mc_site(m, QKEY_C, 0x73);
                let number = m.r16(item + 0x3F) as u32;
                sprintf_args(m, PATH_BUF, 0x17_08F7, &[number])?;
                let fh = disk::open(m, PATH_BUF)?;
                clib::read(m, fh, buf, 0xEA);
                clib::close(m, fh);
                strcpy_at(m, NUMBER_BUF, buf, 0x800, QKEY_C, 0x77);
                return Some(NUMBER_BUF);
            }
            expand(m, h, 0x17_0909, EXPAND_BUF)?;
            return Some(EXPAND_BUF);
        }
    }
    // people
    let (i, rec) = search(m, q, 4, 0x18, 0x18, 0xC, sym);
    if found(m, q, 0x18, i) {
        m.w8(rec + 2, m.r8(rec + 2) & 0x7F);
        let obj = m.r32(rec + 0x10);
        if obj != 0 {
            if flags & 0xF0 == 0 {
                return building_name(m, h, obj + 0x47);
            }
            if (flags & 0xF0) as i32 <= 0x20 {
                return Some(obj + 0x61);
            }
            return Some(m.r32(REGION_NAMES + 4 * m.r16(obj + 0x19) as u32));
        }
    }
    // places
    let (i, rec) = search(m, q, 3, 0x16, 0x14, 8, sym);
    if found(m, q, 0x16, i) {
        m.w8(rec + 3, m.r8(rec + 3) & 0x7F);
        let obj = m.r32(rec + 0xC);
        if obj != 0 {
            if let Some(r) = place_text(m, h, rec, obj, flags)? {
                return Some(r);
            }
        }
    }
    // foes
    let (i, rec) = search(m, q, 7, 0x1E, 0xE, 6, sym);
    if found(m, q, 0x1E, i) {
        let obj = m.r32(rec + 0xA);
        if obj != 0 {
            let block = obj + 0x47;
            let race = m.r8(block + 0x1FA);
            if flags & 0xF == 1 {
                if race >= 0x80 {
                    let set = m.r8(REGION_SET + m.r8(REGION) as u32);
                    return seeded_name(m, set, m.r8(block + 0x40) & 1, m.r32(obj + 0x2B));
                }
                // the quest number's signed remainder picks the set
                let n = m.r16(q) as i16 as i32;
                let set = m.r8(FOE_SETS.wrapping_add((n % 3) as u32));
                return seeded_name(m, set, 0, m.r32(obj + 0x2B));
            }
            if race >= 0x80 {
                return Some(m.r32(0x17_CAFA + 4 * race as u32));
            }
            return Some(m.r32(0x18_30E6 + 4 * m.r8(block + 0x43) as u32));
        }
    }
    // clocks: the value is read even past the last record, and with a
    // second clock the 'found' test sees the second search's index (kept)
    let (mut i, rec) = search(m, q, 6, 0x1C, 0x21, 0x1D, sym);
    let mut minutes = m.r32(rec + 0x11);
    if other != 0 {
        let (j, rec2) = search(m, q, 6, 0x1C, 0x21, 0x1D, other);
        minutes = minutes.wrapping_add(m.r32(rec2 + 0x11));
        i = j;
    }
    if found(m, q, 0x1C, i) {
        let v = if flags & 0xF != 0 { (minutes as i32).wrapping_add(0x59F) / 0x5A0 } else { minutes as i32 };
        return Some(itoa(m, v, NUMBER_BUF));
    }
    Some(m.r32(BLANK))
}

/// The place part of 2CE9E: Some(Some(text)), or Some(None) to go on to
/// the foes (flag values it has no text for).
fn place_text(m: &mut Machine, h: &mut impl TextHooks, rec: u32, obj: u32, flags: u32) -> Option<Option<u32>> {
    if m.r8(obj) == 0x41 {
        let f = faction::find(m, m.r16(obj + 0x19) as i16 as i32 as u32);
        return Some(Some(f.wrapping_add(3)));
    }
    m.w8(0x19_628F, (m.r16(obj + 0x15) & 4 != 0) as u8);
    let low = flags & 0xF;
    if low == 1 {
        let kind = building_kind(m, m.r16(obj + 0x1B) as u32);
        return Some(Some(kind.wrapping_add(9)));
    }
    if low as i32 > 1 {
        if m.r16(obj + 0x19) != 0 {
            let f = faction::find(m, m.r16(obj + 0x19) as i16 as i32 as u32);
            return Some(Some(f.wrapping_add(3)));
        }
        return Some(Some(0x17_090D)); // "an unknown"
    }
    match flags & 0xF0 {
        0 => {
            let f = faction::find(m, m.r16(obj + 0x59) as i16 as i32 as u32);
            if f != 0 && m.r8(f) == 4 {
                return Some(Some(f + 3));
            }
            if m.r16(rec + 4) as i16 == -1 {
                let f = faction::find(m, m.r16(rec + 6) as i16 as i32 as u32);
                if m.r8(f) == 4 {
                    return Some(Some(f.wrapping_add(3)));
                }
            }
            let set = m.r8(REGION_SET + m.r16(obj + 0x17) as u32);
            let r = seeded_name(m, set, m.r8(obj + 0x15) & 4, m.r32(obj + 0x2B))?;
            Some(Some(r))
        }
        0x10 => {
            let castle = match m.r32(obj + 0x1F) >> 16 {
                0xC35F => Some(0x17_0918),
                0xC36B => Some(0x17_0928),
                0xC36D => Some(0x17_093A),
                0xC371 => Some(0x17_0949),
                0xC379 => Some(0x17_0959),
                _ => None,
            };
            match castle {
                Some(c) => Some(Some(c)),
                None => Some(Some(building_name(m, h, obj + 0x47)?)),
            }
        }
        0x20 => Some(Some(obj + 0x61)),
        0x30 => Some(Some(m.r32(REGION_NAMES + 4 * m.r16(obj + 0x17) as u32))),
        _ => Some(None),
    }
}

/// 30D8E: free the quest-item slot holding `object`.
pub fn item_slot_free(m: &mut Machine, object: u32) {
    for i in 0..10 {
        if m.r32(ITEM_LIST + 2 + 10 * i) == object {
            m.w32(ITEM_LIST + 2 + 10 * i, 0);
            return;
        }
    }
}

/// 30DE1: the slot holding `object` now holds `new`.
pub fn item_slot_replace(m: &mut Machine, object: u32, new: u32) {
    for i in 0..10 {
        if m.r32(ITEM_LIST + 2 + 10 * i) == object {
            m.w32(ITEM_LIST + 2 + 10 * i, new);
            return;
        }
    }
}

/// 30E34: free every slot of quest `quest` (its number's low byte).
pub fn item_slots_end(m: &mut Machine, quest: u32) {
    for i in 0..10 {
        let at = ITEM_LIST + 10 * i;
        if m.r32(at + 2) != 0 && m.r8(at + 1) == quest as u8 {
            m.w32(at + 2, 0);
        }
    }
}

/// 30C10 (after a load): each slot's +6 made afresh - the record list at
/// [195D14] (flags bit 4) or [195D04 + 4 x (flags >> 6)], walked past
/// (flags & 0Fh) records of 0Ch bytes plus their word +0Ah - and a
/// quest with no object left among the children of the quests' parent
/// [195A00] (8EE02) loses its slots (30E34). Reads past the address
/// space fault: None.
pub fn item_slots_reload(m: &mut Machine) -> Option<()> {
    m.guard(|m| {
        for i in 0..10 {
            let at = ITEM_LIST + 10 * i;
            let flags = m.r8(at) as u32;
            let mut p = if flags & 0x10 != 0 { m.r32(0x19_5D14) } else { m.r32(0x19_5D04 + 4 * (flags >> 6)) };
            for _ in 0..flags & 0xF {
                p = (m.r16(p.wrapping_add(0xA)) as u32).wrapping_add(p).wrapping_add(0xC);
            }
            m.w32(at + 6, p);
            let quests = m.r32(m.r32(0x19_5A00).wrapping_add(0x3F));
            if crate::object::find_quest_object(m, quests, m.r8(at + 1)) == 0 {
                item_slots_end(m, m.r8(at + 1) as u32);
            }
            if m.faulted() {
                break;
            }
        }
    })
}

/// A TextHooks whose quest symbols are the real lookup (2CE9E) and whose
/// building keeper comes from `H`.
pub struct RealSymbols<H>(pub H);

impl<H: TextHooks> TextHooks for RealSymbols<H> {
    fn quest_symbol(&mut self, m: &mut Machine, name: u32, kind: u32, other: u32) -> Option<u32> {
        symbol(m, self, name, kind, other)
    }
    fn building_npc(&mut self, m: &mut Machine, building: u32) -> u32 {
        self.0.building_npc(m, building)
    }
    fn dir_stale(&mut self, m: &mut Machine) -> u16 {
        self.0.dir_stale(m)
    }
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.0.error(m, msg)
    }
    fn hint(&mut self, m: &mut Machine, alt: u32) -> Option<u32> {
        self.0.hint(m, alt)
    }
    fn spell_name(&mut self, m: &mut Machine) -> Option<u32> {
        self.0.spell_name(m)
    }
}

// Notes for the next round: the command interpreter, qcom.c 29958
// (6066 bytes), runs the quest block [199764] = its argument:
//   - it walks section 8 (the actions): [quest+20h] words, each action a
//     word type at +0, flags at +2 (bit 0: done / once), the rest per type;
//   - per action: unless done, 2FFA6(action, 0) tests its condition; then
//     the type's handler runs and 31B47(quest, action) marks it;
//   - afterwards [195984..195990] are cleared, 2C4FA(quest) runs unless a
//     handler ended the quest, and 922F6 tidies the quest-item container.
// Types and handlers (from the switch; 2FFA6/31B47 left out):
//   00 340A2   04 7212B 3EDF4 3053E (ends: rest, message 3ECh, 3053E)
//   06 317AE 192EE 1B470 1D766 4CE24 1D8AD 4BCA6 (quest done: reputation,
//      log, end)   08 7D6AE 4BDB7 (start another quest by a rolled name)
//   09 295BE   0A 2CDD5   0B 2CD0C   0C/0D 2CB34   10/1F/34/35 3045F
//   11 292C5   13/14 306FE (mark a location known)   16/21 33764
//   17 6AED1   18 6B072   19 2CC40   1A 30854 (give an item)   1B 889DD
//   1D 303A0   1E 340F3   22 30275   23 3009A   24/2C/36 3077F (remove an
//   object)   25 308DE (a faction/skill test into a flag)   27 341E7
//   2A 7D6AE 13E17 13F06   2B 290DD   2D 4C874   2E 4C835   2F 4C8CF
//   30 4C890   31 8AF3E (cure diseases)   32 sprintf+6D13E+C1500 (play a
//   file)   37/3F 30A6E (quest-item icon)   38/40 30D8E (its slot freed)
//   39 30E92   3A 6691F (cure vampirism)   3B 67309 (cure lycanthropy)
//   3C 69938 (sound)   3D 192EE 1B470 (reputation)   43/55/56 192EE
//   44 30F63   45 30FEF   46 297BA   48 65937 (give a disease)
//   4A 8661C 3045F   4C 9B2E2 31658   4D/4F 304C8   50 31ACA   53 319B6
//   54 7D6AE 69938   57 29670 2B26B
// Ported already and usable there: 306FE's neighbours 30D8E/30DE1/30E34,
// 8AF3E, 6691F, 67309, 65937, 1B470, 192EE, 7D6AE, 4BDB7's helpers in part.

// --- the quest data swizzle around saving (qcom.c 2BC80..2C0A8).

const QUEST_MAPS: u32 = 0x19_59A8;
const WORLD_ROOT: u32 = 0x19_5AC4;
const ACTION_TEXT: u32 = 0x19_5DA4;
const INVALID_ID: u32 = 0x17_0878;
const INVALID_ID2: u32 = 0x17_088A;
const BAD_3: u32 = 0x17_089B;
const BAD: u32 = 0x17_08B7;
const BAD_2: u32 = 0x17_08D1;
const LOST_PERSON: u32 = 0x17_08ED;

fn count(m: &Machine, q: u32, at: u32) -> i32 {
    m.r16(q.wrapping_add(at)) as i16 as i32
}

fn start(m: &Machine, q: u32, at: u32) -> u32 {
    q.wrapping_add(m.r16(q.wrapping_add(at)) as i16 as i32 as u32)
}

/// An action record's reference count: the digit of its text ([195DA4]
/// + word +00) less '0', stored at +04 and read back signed.
fn refs(m: &mut Machine, a: u32) -> i32 {
    let text = m.r32(ACTION_TEXT).wrapping_add(m.r16(a) as i16 as i32 as u32);
    m.w16(a.wrapping_add(4), (m.r8(text) as u32).wrapping_sub(0x30) as u16);
    m.r16(a.wrapping_add(4)) as i16 as i32
}

/// The object at `at` replaced by its id (+1Fh), after checking that it
/// belongs to quest `q` (its +26h byte against the block's number word).
/// False when the error box ends the game.
fn to_id(m: &mut Machine, err: &mut impl FnMut(&mut Machine, u32), q: u32, at: u32, msg: u32) -> bool {
    let o = m.r32(at);
    if o == 0 {
        return true;
    }
    let mine = m.r8(o.wrapping_add(0x26)) as u16 == m.r16(q);
    if m.faulted() {
        return false;
    }
    if !mine && m.fatal_box(|m| err(m, msg)) {
        return false;
    }
    m.w32(at, m.r32(m.r32(at).wrapping_add(0x1F)));
    true
}

/// 2BD1E: quest block `q` made position-free for saving: the actions'
/// references' record pointers (+01) become offsets from the block and
/// their objects (+0B) ids (unchecked); every resource object (places
/// +0C, people +10, items +0B, foes +0A, clocks' +15 and +19) becomes its
/// id, checked to be one of this quest's (else the error box). A person's
/// object must also be found in the quest maps by that id (8E925), be
/// nonzero, and for a person record with +03 = 0Ah equal the id its
/// words +04:+06 name - each failure the error box, the walk going on
/// when it returns. None where the box ends the game.
pub fn unswizzle(m: &mut Machine, err: &mut impl FnMut(&mut Machine, u32), q: u32) -> Option<()> {
    let mut a = start(m, q, 0x34);
    for _ in 0..count(m, q, 0x20) {
        let mut r = a.wrapping_add(6);
        for _ in 0..refs(m, a) {
            if m.r32(r.wrapping_add(1)) != 0 {
                m.w32(r.wrapping_add(1), m.r32(r.wrapping_add(1)).wrapping_sub(q));
            }
            if m.r32(r.wrapping_add(0xB)) != 0 {
                m.w32(r.wrapping_add(0xB), m.r32(m.r32(r.wrapping_add(0xB)).wrapping_add(0x1F)));
            }
            r = r.wrapping_add(0xF);
            if m.faulted() {
                return None;
            }
        }
        a = a.wrapping_add(0x57);
    }
    let mut p = start(m, q, 0x2A);
    for _ in 0..count(m, q, 0x16) {
        if !to_id(m, err, q, p.wrapping_add(0xC), INVALID_ID) {
            return None;
        }
        p = p.wrapping_add(0x14);
    }
    let mut p = start(m, q, 0x2C);
    for _ in 0..count(m, q, 0x18) {
        let at = p.wrapping_add(0x10);
        if m.r32(at) != 0 {
            if !to_id(m, err, q, at, INVALID_ID2) {
                return None;
            }
            let id = m.r32(at);
            if crate::object::find_by_id(m, m.r32(QUEST_MAPS), id) == 0 && m.fatal_box(|m| err(m, BAD_3)) {
                return None;
            }
            if m.r32(at) == 0 && m.fatal_box(|m| err(m, BAD)) {
                return None;
            }
            let named = (m.r16(p.wrapping_add(4)) as u32) << 16 | m.r16(p.wrapping_add(6)) as u32;
            if m.r8(p.wrapping_add(3)) == 0xA && named != m.r32(at) && m.fatal_box(|m| err(m, BAD_2)) {
                return None;
            }
        }
        p = p.wrapping_add(0x18);
    }
    let rest: [(u32, u32, u32, &[u32]); 3] =
        [(0x24, 0x10, 0x13, &[0xB]), (0x32, 0x1E, 0xE, &[0xA]), (0x30, 0x1C, 0x21, &[0x15, 0x19])];
    for (off, n, stride, fields) in rest {
        let mut p = start(m, q, off);
        for _ in 0..count(m, q, n) {
            for &f in fields {
                if !to_id(m, err, q, p.wrapping_add(f), INVALID_ID) {
                    return None;
                }
            }
            p = p.wrapping_add(stride);
        }
    }
    Some(())
}

/// The id at `at` replaced by the object of that id under `root` (8E925;
/// 0 when none), when it is not 0. Returns the new value.
fn to_object(m: &mut Machine, root: u32, at: u32) -> u32 {
    if m.r32(at) != 0 {
        let o = crate::object::find_by_id(m, root, m.r32(at));
        m.w32(at, o);
    }
    m.r32(at)
}

/// 2C0A8: quest block `q` put back together after saving or loading: the
/// references' offsets become pointers again and their objects are
/// looked up in the quest maps (8E925; 0 when gone); places' objects are
/// looked up too, and a found kind-41h ('A') one with +19h clear takes
/// the place's word +06; people's, where one is not found, give the
/// error box (the walk going on when it returns); items' are looked up
/// in the quest maps and, where that gives 0, in the world (by the id 0
/// they now hold - kept); foes' and clocks' in the quest maps. Last the
/// list at +38 (when not 0): each 1Bh-byte entry up to a 0 byte gets at
/// +17 the record of section +14, index +15 (30A23). None where the box
/// ends the game.
pub fn reswizzle(m: &mut Machine, err: &mut impl FnMut(&mut Machine, u32), q: u32) -> Option<()> {
    let maps = |m: &Machine| m.r32(QUEST_MAPS);
    let mut a = start(m, q, 0x34);
    for _ in 0..count(m, q, 0x20) {
        let mut r = a.wrapping_add(6);
        for _ in 0..refs(m, a) {
            if m.r32(r.wrapping_add(1)) != 0 {
                m.w32(r.wrapping_add(1), m.r32(r.wrapping_add(1)).wrapping_add(q));
            }
            to_object(m, maps(m), r.wrapping_add(0xB));
            r = r.wrapping_add(0xF);
        }
        a = a.wrapping_add(0x57);
    }
    let mut p = start(m, q, 0x2A);
    for _ in 0..count(m, q, 0x16) {
        let o = to_object(m, maps(m), p.wrapping_add(0xC));
        if o != 0 && m.r8(o) == 0x41 && m.r16(o.wrapping_add(0x19)) == 0 {
            m.w16(o.wrapping_add(0x19), m.r16(p.wrapping_add(6)));
        }
        p = p.wrapping_add(0x14);
    }
    let mut p = start(m, q, 0x2C);
    for _ in 0..count(m, q, 0x18) {
        if m.r32(p.wrapping_add(0x10)) != 0
            && to_object(m, maps(m), p.wrapping_add(0x10)) == 0
            && m.fatal_box(|m| err(m, LOST_PERSON))
        {
            return None;
        }
        p = p.wrapping_add(0x18);
    }
    let mut p = start(m, q, 0x24);
    for _ in 0..count(m, q, 0x10) {
        let at = p.wrapping_add(0xB);
        to_object(m, maps(m), at);
        if m.r32(at) == 0 {
            let o = crate::object::find_by_id(m, m.r32(WORLD_ROOT), 0);
            m.w32(at, o);
        }
        p = p.wrapping_add(0x13);
    }
    let rest: [(u32, u32, u32, &[u32]); 2] = [(0x32, 0x1E, 0xE, &[0xA]), (0x30, 0x1C, 0x21, &[0x15, 0x19])];
    for (off, n, stride, fields) in rest {
        let mut p = start(m, q, off);
        for _ in 0..count(m, q, n) {
            for &f in fields {
                to_object(m, maps(m), p.wrapping_add(f));
            }
            p = p.wrapping_add(stride);
        }
    }
    if m.r32(q.wrapping_add(0x38)) != 0 {
        let mut e = q.wrapping_add(m.r32(q.wrapping_add(0x38)));
        while m.r8(e) != 0 && !m.faulted() {
            let kind = m.r8(e.wrapping_add(0x14)) as u32;
            let index = m.r16(e.wrapping_add(0x15)) as i16 as i32 as u32;
            let rec = record(m, q, kind, index);
            m.w32(e.wrapping_add(0x17), rec);
            e = e.wrapping_add(0x1B);
        }
    }
    Some(())
}

/// 2BC80 (`save`) / 2BCCF: `unswizzle` / `reswizzle` every running quest,
/// the kind-0Eh children of `parent` (the quests' parent [195A00]), their
/// blocks at +47h. None where the original faults or the error box ends
/// the game.
pub fn swizzle_all(m: &mut Machine, err: &mut impl FnMut(&mut Machine, u32), parent: u32, save: bool) -> Option<()> {
    m.guard(|m| {
        let mut o = m.r32(parent.wrapping_add(0x3F));
        while o != 0 && !m.faulted() {
            if m.r8(o) == 0xE {
                let q = o.wrapping_add(0x47);
                if save { unswizzle(m, err, q) } else { reswizzle(m, err, q) }?;
            }
            o = m.r32(o.wrapping_add(0x37));
        }
        Some(())
    })?
}
