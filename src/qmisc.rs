//! qmisc.c: the quest-object routines the interpreter's handlers call:
//! making a quest object's world twin (310E1), handing the quest's items
//! over when it ends (3053E), the quest-item icons (30A6E), the
//! pickpocket's give (31658) and moving the player to a quest place
//! (319B6).
//!
//! Unported callees go through `QcomHooks::call` by address (the guild
//! notes 70624, the area loads 1EE84/1F0C5, the outdoors test 8661C, the
//! message box 7CBA1); 319B6's region loads 1DD39, the move 876AD and the
//! dungeon load 86794 go through `QcomHooks::region_table`, `relocate` and
//! `load_dungeon` (the ports by default, through qcom::Enter); 3053E's error
//! line reads a stack slot no earlier code sets on the first pass, asked
//! for as a call of 306C5 with no arguments.
//!
//! Kept quirks: 310E1's copy of a carried item (kinds 2, 12h) reads the
//! last child's +15h from address 15h (its loop variable ends as 0);
//! 3053E marks an item's +16h before testing it for 0; a place 319B6
//! doesn't find leaves the place's region loaded.

use crate::cstring::{memcpy_at, strnicmp};
use crate::faction;
use crate::heap::mc_site;
use crate::machine::Machine;
use crate::object::{create_child, delete_children, find_by_id, move_to, new_id};
use crate::qcom::{QcomHooks, give_quest_item, mark};
use crate::quest::{CURRENT, item_slot_replace, section};
use crate::random::range;

const WORLD: u32 = 0x19_5AC4;
const QMISC_C: u32 = 0x17_0A1A;
const WHERE: u32 = 0x19_5AA4;
const CLOCK: u32 = 0x19_5BF4;
const MODE: u32 = 0x19_6274;
const KEPT: u32 = 0x19_9768;
const SHELF: u32 = 0x19_60D9;
const MESSAGE: u32 = 0x19_03A4;
const ICONS: u32 = 0x19_5A14;

/// The block's word (the record's first) for a person: its faction when
/// unmarked (+49h bit 7), FEh/1 for a missing one; its building kind.
fn person_details(m: &mut Machine, o: u32, copy: u32) -> Option<()> {
    let rec = copy + 0x47;
    if m.r8(rec + 2) & 0x80 == 0 {
        m.w16(rec, m.r16(o + 0x59));
    }
    if m.r16(rec) == 0 {
        mc_site(m, QMISC_C, 0x333);
        crate::object::debug_print(m)?;
        m.w16(rec, 0x1FE);
    }
    if m.r16(o + 0x1B) != 0 {
        m.w16(copy + 0x1B, m.r16(o + 0x1B));
    } else {
        let f = faction::find(m, m.r16(rec) as i16 as i32 as u32);
        m.w16(copy + 0x1B, m.r16(f.wrapping_add(0x2F)));
    }
    let b = crate::qinit::building_kind(m, m.r16(copy + 0x1B) as u32);
    let bit = if m.r8(b.wrapping_add(6)) & 1 != 0 { 0x10 } else { 0 };
    m.w8(rec + 2, m.r8(rec + 2) | bit);
    if m.r16(o + 0x15) & 4 != 0 {
        m.w8(copy + 0x15, m.r8(copy + 0x15) | 4);
    } else {
        m.w8(copy + 0x15, m.r8(copy + 0x15) & 0xFB);
    }
    m.w32(copy + 0x33, o);
    m.w32(o + 0x33, copy);
    Some(())
}

/// A copy (kind 8, block 3) of `o`'s placing under `under`'s parent, at
/// `at`'s position; both take a fresh id of the world's kind (the item
/// slot holding the old one follows it).
fn person_marker(m: &mut Machine, o: u32, under: u32, at: u32) -> Option<u32> {
    let old = m.r32(o + 0x1F);
    let c = create_child(m, m.r32(under.wrapping_add(0x43)), 0, 3)?;
    m.w8(c, 8);
    m.w32(c + 7, m.r32(at.wrapping_add(7)));
    m.w32(c + 0xB, m.r32(at.wrapping_add(0xB)));
    m.w32(c + 0xF, m.r32(at.wrapping_add(0xF)));
    let id = new_id(m, m.r32(m.r32(WORLD) + 0x1F) >> 16);
    m.w32(o + 0x1F, id);
    m.w32(c + 0x1F, m.r32(o + 0x1F));
    item_slot_replace(m, old, m.r32(o + 0x1F));
    Some(c)
}

/// 310E1: quest object `o`'s world twin, made next to `target` (0: the
/// world object of the id of `o`'s parent, unless that parent is the
/// quest-map root, kind 27h). Carried items (kinds 2, 12h) are copied
/// whole (block, header words, fresh id; their children with 6Bh-byte
/// blocks) under the target's parent at its position; a place (28h) is
/// tied to the world object of its own id; a person (29h) ties to a
/// world person (target kind 8, marked +49h bit 7), or a marker (kind 8,
/// block 3) is made for one at the target's position (target kind 22h)
/// or at the world object of its id (28h). The pair is linked (+33h);
/// a hidden original (+15h bit 11) marks the twin's +16h with bits 1 and
/// 3. 0 when nothing is made.
pub fn twin(m: &mut Machine, o: u32, target: u32) -> Option<u32> {
    let mut at = target;
    if at == 0 {
        if m.r8(m.r32(o + 0x43)) == 0x27 {
            return Some(0);
        }
        let parent = m.r32(o + 0x43);
        let world = m.r32(WORLD);
        at = find_by_id(m, world, m.r32(parent + 0x1F));
        if at == 0 {
            return Some(0);
        }
    }
    let old = m.r32(o + 0x1F);
    // the original's [ebp-3Ch]: `o`, then (copying children) each child
    let mut cur = o;
    let made;
    match m.r8(o) {
        2 | 0x12 => {
            let size = m.r32(o.wrapping_sub(6)).wrapping_sub(0x47);
            let c = create_child(m, m.r32(at + 0x43), 0, size)?;
            m.w32(c + 7, m.r32(at + 7));
            m.w32(c + 0xB, m.r32(at + 0xB));
            m.w32(c + 0xF, m.r32(at + 0xF));
            memcpy_at(m, c + 0x47, o + 0x47, size, QMISC_C, 0x2DE, 4);
            copy_header(m, o, c);
            item_slot_replace(m, old, m.r32(o + 0x1F));
            m.w32(c + 0x33, o);
            m.w32(o + 0x33, c);
            cur = m.r32(o + 0x3F);
            while cur != 0 {
                let k = create_child(m, c, 0, 0x6B)?;
                m.w32(k + 7, m.r32(at + 7));
                m.w32(k + 0xB, m.r32(at + 0xB));
                m.w32(k + 0xF, m.r32(at + 0xF));
                memcpy_at(m, k + 0x47, cur + 0x47, 0x6B, QMISC_C, 0x2F2, 4);
                copy_header(m, cur, k);
                m.w32(k + 0x33, cur);
                m.w32(cur + 0x33, k);
                cur = m.r32(cur + 0x37);
            }
            made = c;
        }
        0x28 => {
            let world = m.r32(WORLD);
            let p = find_by_id(m, world, m.r32(o + 0x1F));
            if p == 0 {
                return Some(0);
            }
            m.w8(p + 0x26, m.r8(o + 0x26));
            m.w32(p + 0x33, o);
            m.w32(o + 0x33, p);
            made = p;
        }
        0x29 => {
            let c = match m.r8(at) {
                8 => {
                    m.w8(at + 0x49, m.r8(at + 0x49) | 0x80);
                    at
                }
                0x22 => person_marker(m, o, at, at)?,
                0x28 => {
                    let world = m.r32(WORLD);
                    let p = find_by_id(m, world, m.r32(at + 0x1F));
                    person_marker(m, o, p, p)?
                }
                _ => return Some(0),
            };
            m.w8(c + 0x26, m.r8(o + 0x26));
            m.w32(c + 0x2B, m.r32(o + 0x2B));
            person_details(m, o, c)?;
            made = c;
        }
        _ => return Some(0),
    }
    if m.r16(cur.wrapping_add(0x15)) & 0x800 != 0 {
        m.w8(made + 0x16, m.r8(made + 0x16) | 0xA);
    }
    Some(made)
}

/// The header a carried copy takes: kind, +15h/+1Bh/+1Dh words, a fresh
/// id of the world's kind for both, the quest number +26h.
fn copy_header(m: &mut Machine, from: u32, to: u32) {
    m.w8(to, m.r8(from));
    m.w16(to + 0x15, m.r16(from + 0x15));
    m.w16(to + 0x1B, m.r16(from + 0x1B));
    m.w16(to + 0x1D, m.r16(from + 0x1D));
    let id = new_id(m, m.r32(m.r32(WORLD) + 0x1F) >> 16);
    m.w32(from + 0x1F, id);
    m.w32(to + 0x1F, m.r32(from + 0x1F));
    m.w8(to + 0x26, m.r8(from + 0x26));
}

/// 3053E: quest `q`'s items are handed over (action `a`, type 4). The
/// two Mages Guild tutorial quests (L0A01L00, O0A0AL00) only note their
/// end (705D9, 705FD: 70624 with 6Ch/0 and 2Ah/3). Otherwise: an area
/// view up (1EE84) is closed (1F0C5); the quest's faction [q+2] gets
/// reputation event 5 (4CDE3); the kept-items container [199768] becomes
/// the shop shelf 1960D9, emptied (8DA1C), or in mode 4 [195B20]; and
/// each of the action's slots 1-4 in use names an item: marked (+16h bit
/// 7), the slot cleared, its section-0 record let go of, moved into the
/// container at the player's position. A missing item is the message
/// "ERROR: Could not retrieve quest item: %s, %d" (7CBA1).
pub fn hand_over(m: &mut Machine, h: &mut impl QcomHooks, q: u32, a: u32) -> Option<()> {
    if strnicmp(m, q + 6, 0x17_0A08, 8) == 0 {
        h.call(m, 0x7_0624, &[0x6C, 0]);
        return Some(());
    }
    if strnicmp(m, q + 6, 0x17_0A11, 8) == 0 {
        h.call(m, 0x7_0624, &[0x2A, 3]);
        return Some(());
    }
    if h.call(m, 0x1_EE84, &[0]) != 0 {
        h.call(m, 0x1_F0C5, &[]);
    }
    crate::quests::reputation_end(m, q);
    if m.r8(MODE) != 4 {
        m.w32(KEPT, SHELF);
        delete_children(m, SHELF)?;
    } else {
        m.w32(KEPT, m.r32(0x19_5B20));
    }
    let mut rec: Option<u32> = None;
    for k in 1..5u32 {
        let s = a.wrapping_add(15 * k);
        if m.r32(s.wrapping_add(0xD)) == 0xFFFF_FFFF {
            continue;
        }
        let o = m.r32(s.wrapping_add(0x11));
        m.w8(o.wrapping_add(0x16), m.r8(o.wrapping_add(0x16)) | 0x80);
        if o == 0 {
            // the error line reads [ebp-1Ch], set only by an earlier pass
            let stale = h.call(m, 0x3_06C5, &[]);
            let r = rec.unwrap_or(stale);
            mc_site(m, QMISC_C, 0x14C);
            let n = m.r32(r.wrapping_add(7));
            crate::printf::sprintf_args(m, MESSAGE, 0x17_0A22, &[q + 6, n])?;
            h.call(m, 0x7_CBA1, &[MESSAGE]);
            continue;
        }
        m.w32(s.wrapping_add(0x11), 0);
        let mut r = section(m, q, 0);
        rec = Some(r);
        let mut i = 0i32;
        while (m.r16(q + 0x10) as i16 as i32) > i {
            if m.r32(r + 0xB) == o {
                m.w32(r + 0xB, 0);
                break;
            }
            i += 1;
            r = r.wrapping_add(0x13);
            rec = Some(r);
        }
        move_to(m, m.r32(KEPT), o);
        let w = m.r32(WHERE);
        m.w32(o + 7, m.r32(w + 7));
        m.w32(o + 0xB, m.r32(w + 0xB));
        m.w32(o + 0xF, m.r32(w + 0xF));
    }
    Some(())
}

/// 30A6E: an icon for quest item `o` in the first free one of the ten
/// slots at 195A14 (0Ah bytes: +0 frame byte, +1 the quest's number,
/// +2 `value`, +6 the picture). The flag is the item's +87h bit 0 for a
/// kind-12h item, else `flag` made 0/1; the frame byte is set×40h +
/// flag×80h + a roll of 0-9, the picture the `set`/flag one of the four
/// at 195D04 - but for an item whose +59h word is 202h, frame
/// set×42h + flag×81h | 10h and the picture [195D14]. The picture is then
/// stepped (frame & 0Fh) records on (each +0Ah word + 0Ch bytes long).
pub fn item_icon(m: &mut Machine, o: u32, set: u32, flag: u32, value: u32) -> Option<()> {
    let flag = if m.r8(o) == 0x12 {
        (m.r16(o + 0x47 + 0x40) & 1 != 0) as u32
    } else if flag != 0 {
        1
    } else {
        flag
    };
    let mut i = 0u32;
    while m.r32(ICONS + 2 + 10 * i) != 0 && i < 10 {
        i += 1;
    }
    if i >= 10 {
        return Some(());
    }
    let slot = ICONS + 10 * i;
    m.w32(slot + 2, value);
    m.w8(slot + 1, m.r8(m.r32(CURRENT)));
    let mut pic;
    if m.r8(o) != 0x12 && m.r16(o + 0x59) == 0x202 {
        let b = (set as u8).wrapping_mul(0x40).wrapping_add((flag as u8).wrapping_mul(0x80));
        m.w8(slot, b.wrapping_add((set.wrapping_mul(2).wrapping_add(flag)) as u8) | 0x10);
        pic = m.r32(0x19_5D14);
    } else {
        let b = (flag as u8).wrapping_shl(7).wrapping_add((set as u8).wrapping_shl(6));
        let roll = range(m, 0, 9)?;
        m.w8(slot, b.wrapping_add(roll as u8));
        pic = m.r32(0x19_5D04 + 4 * flag.wrapping_mul(2).wrapping_add(set));
    }
    for _ in 0..(m.r8(slot) & 0xF) {
        pic = pic.wrapping_add(m.r16(pic.wrapping_add(0xA)) as u32).wrapping_add(0xC);
    }
    m.w32(slot + 6, pic);
    Some(())
}

/// 31658: action `a` (type 4Ch) of quest `q`: the pickpocket's give.
/// It is pending (+2 bit 1); with `now` set, or once a minute ([a+53h]
/// the last minute tried) with a 1 in 10 chance while the player walks
/// a town street in the open - nothing up (19629E, 195B14, 1962A8, mode
/// 196274), riding exactly as the vehicle flag 196280 says, outdoors
/// (1789FA 1 and 8661C), the town's kind (+22h of [195BDC]) not 4, 7 or
/// above 9 - the item [a+20h] is given (30854) and the action marked done.
pub fn pickpocket(m: &mut Machine, h: &mut impl QcomHooks, q: u32, a: u32, now: u32) -> Option<()> {
    m.w8(a + 2, m.r8(a + 2) | 2);
    if now == 0 {
        if m.r8(0x19_629E) != 0 || m.r32(0x19_5B14) != 0 || m.r8(0x19_62A8) != 0 || m.r8(MODE) != 0 {
            return Some(());
        }
        let riding = m.r8(m.r32(0x19_5BE0) + 0x43) == 8;
        let vehicle = m.r8(0x19_6280) != 0;
        if riding == vehicle {
            return Some(());
        }
        if m.r8(0x17_89FA) != 1 {
            return Some(());
        }
        let w = m.r32(WHERE);
        if h.call(m, 0x8_661C, &[m.r32(w + 7), m.r32(w + 0xF)]) == 0 {
            return Some(());
        }
        let kind = m.r8(m.r32(0x19_5BDC) + 0x22);
        if kind == 4 || kind == 7 || kind > 9 {
            return Some(());
        }
        if m.r32(CLOCK) == m.r32(a + 0x53) {
            return Some(());
        }
        if range(m, 1, 100)? >= 10 {
            m.w32(a + 0x53, m.r32(CLOCK));
            return Some(());
        }
    }
    m.w8(a + 2, m.r8(a + 2) | 4);
    give_quest_item(m, m.r32(a + 0x20))?;
    mark(m, h, q, a);
    m.w32(a + 0x53, m.r32(CLOCK));
    Some(())
}

/// 319B6: action `a` (type 53h): the player is moved to the location
/// [a+3Ah] of region [a+2Bh]. The region's table is loaded (1DD39) and
/// searched (196A9C, [196A28] entries of 11h bytes, the low 20 bits of
/// each); found, the player's region comes back, the place is entered
/// (876AD with 1, the index, 0; 86794 with -1), the player stands where
/// the partner of the item [a+20h] stands (+07h..+12h, and +3 from
/// [195A98]; 1940D5 bit 1), and the action is done (+2 bit 0).
pub fn move_to_place(m: &mut Machine, h: &mut impl QcomHooks, a: u32) -> Option<()> {
    let region = m.r8(0x19_6268) as u32;
    let to = m.r32(a + 0x2B);
    let place = m.r32(a + 0x3A);
    h.region_table(m, to)?;
    let mut p = m.r32(0x19_6A9C);
    let mut i = 0i32;
    loop {
        if i >= m.r32(0x19_6A28) as i32 {
            return Some(());
        }
        if m.r32(p) & 0xF_FFFF == place {
            break;
        }
        i += 1;
        p = p.wrapping_add(0x11);
    }
    h.region_table(m, region)?;
    h.relocate(m, to, 1, i as u32, 0)?;
    h.load_dungeon(m, 0xFFFF_FFFF)?;
    let partner = m.r32(m.r32(a + 0x20) + 0x33);
    if partner != 0 {
        let w = m.r32(WHERE);
        m.w32(w + 7, m.r32(partner + 7));
        m.w32(w + 0xB, m.r32(partner + 0xB));
        m.w32(w + 0xF, m.r32(partner + 0xF));
        m.w16(w + 3, m.r16(m.r32(0x19_5A98) + 3));
        m.w8(0x19_40D5, m.r8(0x19_40D5) | 2);
    }
    m.w8(a + 2, m.r8(a + 2) | 1);
    Some(())
}
