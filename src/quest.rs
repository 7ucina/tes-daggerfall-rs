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
