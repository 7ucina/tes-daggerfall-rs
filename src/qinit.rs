//! qinit.c: setting a quest's resources up once its QBN is loaded
//! (332F7), and the per-resource initialisers it runs.
//!
//! The quest block's sections (layout in quest.rs's doc) and what 332F7
//! does with each, in order:
//!   3 places  (count +16, 14h bytes): object +0C cleared, then 31B8A;
//!             while one asks for another pass ([1970DC] counts them) the
//!             places still without an object are tried again, up to 21
//!             more passes before giving up.
//!   4 people  (count +18, 18h bytes): object +10 cleared, then 32A05.
//!   0 items   (count +10, 13h bytes): an unnamed (+02 bit 2 clear) item of
//!             group 100 is a quest item: its record is overwritten with
//!             the 13h bytes of the quest-item table's entry +05
//!             ([195984 + 4*n]); any other item: object +0B cleared,
//!             then 32EC8.
//!   7 foes    (count +1E, 0Eh bytes): object +0A cleared, then 3323C.
//!   8 action records (count +20, 57h bytes): +53 the clock now; +04 the
//!             number of references, the digit of the action's text
//!             ([195DA4] + word +00) less '0'; each 0Fh-byte reference
//!             from +06: dword +01 (section << 8 | index) becomes the
//!             record's address and +0B its object (336EE), unless +01
//!             is 12345678h or +07 is -1 or -2 (both cleared).
//!   +38: when not 0, the offset of a list of 1Bh-byte entries ending
//!        with a 0 byte: +17 = the record of section +14 (byte), index
//!        +15 (word).
//! Any initialiser answering 0 fails the whole set-up (0).
//!
//! Objects the initialisers make are children of the quest-map root
//! [1959A8] with ids of kind 700 and the quest number at +26.

use crate::cstring::{memcpy_at, strcpy_at};
use crate::creature::{self, CreatureHooks};
use crate::faction;
use crate::itemgen::{item_of_kind, random_item};
use crate::machine::Machine;
use crate::object::{QUEST_MAPS, create_child, new_id, post_order};
use crate::quest::{CURRENT, RECORD_SIZES, record};
use crate::random::{rand, range};

/// Places asking for another pass.
pub const PASSES: u32 = 0x19_70DC;
/// Quest items, by number (dwords: their 13h-byte records).
const QUEST_ITEMS: u32 = 0x19_5984;
/// Item groups that have templates (dwords; 0 = none).
const GROUP_LISTS: u32 = 0x18_5F88;
/// The serial the next quest object takes (+1D).
const QUEST_SERIAL: u32 = 0x17_8A10;
const CLOCK: u32 = 0x19_5BF4;
const ACTION_TEXT: u32 = 0x19_5DA4;
const PLAYER: u32 = 0x19_5BE0;
const PLAYER_OBJ: u32 = 0x19_5AA0;
const REGION: u32 = 0x19_6268;
const REGIONS: u32 = 0x18_F092;
/// The membership 1CBBD found ([1A4A14]) and its target faction.
const MEMBERSHIP: u32 = 0x1A_4A14;
const WANTED: u32 = 0x19_671C;
const FOUND: u32 = 0x19_5B84;
const QINIT_C: u32 = 0x17_0A64;

pub trait QinitHooks: CreatureHooks {
    /// 31B8A: set up a place record (its object at +0C); 0 fails.
    fn quest_place(&mut self, m: &mut Machine, rec: u32) -> u32;
    /// 32A05: set up a person record (its object at +10); 0 fails.
    fn person(&mut self, m: &mut Machine, rec: u32) -> u32;
    /// The stack word 78566 reads as its class index when 3323C calls it
    /// (residue of the calls before; see creature::create).
    fn foe_stale(&mut self, m: &mut Machine) -> u32;
}

/// 1CB3C, 1CBBD's visit: count memberships (kind 0Ah) in the wanted
/// faction or one it counts as enemy or ally, keeping the last.
fn count_membership(m: &mut Machine, o: u32) -> u32 {
    if m.r8(o) != 0xA {
        return 0;
    }
    let f = faction::find(m, m.r16(o + 0x4A) as i16 as i32 as u32);
    if f == 0 {
        return 0;
    }
    let wanted = m.r32(WANTED);
    if f == wanted || faction::is_enemy(m, f, wanted) != 0 || faction::is_ally(m, f, wanted) != 0 {
        m.w32(MEMBERSHIP, o + 0x47);
        m.w32(FOUND, m.r32(FOUND).wrapping_add(1));
    }
    0
}

/// 1CBBD: how many of the player's memberships tie them to `faction`
/// (the last at [1A4A14]); 0 for no faction.
pub fn membership(m: &mut Machine, faction: u32) -> u32 {
    if faction == 0 {
        return 0;
    }
    m.w32(WANTED, faction);
    m.w32(FOUND, 0);
    let first = m.r32(m.r32(PLAYER_OBJ) + 0x3F);
    post_order(m, first, &mut count_membership);
    m.r32(FOUND)
}

/// A quest object: a child of the quest-map root with `size` bytes of
/// block, kind `kind`, id kind 700 and the quest's number.
fn quest_object(m: &mut Machine, size: u32) -> Option<u32> {
    create_child(m, m.r32(QUEST_MAPS), 0, size)
}

/// 3323C: a foe record's creature (kind 12h, flag 1, a random word at
/// +2B), made by 78566 from the record's +03; its block +229 set.
pub fn foe(m: &mut Machine, h: &mut impl QinitHooks, rec: u32) -> Option<u32> {
    let obj = quest_object(m, 0x293)?;
    m.w8(obj, 0x12);
    m.w8(obj + 0x15, m.r8(obj + 0x15) | 1);
    let r = rand(m);
    m.w32(obj + 0x2B, r);
    let id = new_id(m, 700);
    m.w32(obj + 0x1F, id);
    m.w32(rec + 0xA, obj);
    let serial = m.r32(QUEST_SERIAL);
    m.w32(QUEST_SERIAL, serial.wrapping_add(1));
    m.w16(obj + 0x1D, serial as u16);
    m.w8(obj + 0x26, m.r8(m.r32(CURRENT)));
    let stale = h.foe_stale(m);
    creature::create(m, h, obj, m.r8(rec + 3) as u32, stale)?;
    m.w8(obj + 0x47 + 0x229, 1);
    Some(obj)
}

/// The item object 32EC8 makes in both branches.
fn item_object(m: &mut Machine, rec: u32) -> Option<u32> {
    let obj = quest_object(m, 0x6B)?;
    m.w8(obj, 2);
    m.w16(obj + 0x1D, m.r16(QUEST_SERIAL));
    m.w16(obj + 0x15, 0);
    m.w8(obj + 0x26, m.r8(m.r32(CURRENT)));
    let id = new_id(m, 700);
    m.w32(obj + 0x1F, id);
    m.w32(rec + 0xB, obj);
    Some(obj)
}

/// 32EC8: an item record's object. Gold (+02 bit 2): +05 -1 rolls an
/// amount from the quest's faction (its power, the player's membership
/// rank or level) and the region's price level, else between +05 and
/// +03; at least 1. Otherwise the item of group +03 (a random group with
/// templates when negative) and kind +05 (random when negative, then
/// written back); a group-9 kind-5 item with +11 set takes it at block
/// +3F and the quest's name at +0A.
pub fn item(m: &mut Machine, h: &mut impl QinitHooks, rec: u32) -> Option<u32> {
    if m.r8(rec + 2) & 2 != 0 {
        let amount = if m.r16(rec + 5) as i16 == -1 {
            let q = m.r32(CURRENT);
            let player_half = (m.r8(m.r32(PLAYER) + 0x81) as i32) / 2 + 1;
            let mut fac = 0;
            let mut level = player_half;
            if m.r16(q + 2) != 0 {
                fac = faction::find(m, m.r16(q + 2) as i16 as i32 as u32);
                if fac != 0 && membership(m, fac) != 0 {
                    level = m.r8(m.r32(MEMBERSHIP)) as i32 + 1;
                }
            }
            level = level.min(10);
            let power = if fac != 0 { m.r16(fac + 0x1F) as i16 as i32 } else { 0x32 };
            let price = (m.r16(REGIONS + m.r8(REGION) as u32 * 0x50) as i32) / 2;
            let roll = range(m, level.wrapping_mul(0x96), level.wrapping_mul(200))?;
            let v = crate::random::div0((price + 500).wrapping_mul(roll), 1000);
            crate::random::div0((power + 0x32).wrapping_mul(v), 100)
        } else {
            range(m, m.r16(rec + 5) as i16 as i32, m.r16(rec + 3) as i16 as i32)?
        };
        let amount = amount.max(1);
        let obj = item_object(m, rec)?;
        let block = obj + 0x47;
        item_of_kind(m, h, 0x1C, 0, block)?;
        m.w32(block + 0x24, amount as u32);
        m.w16(obj + 0x1B, m.r16(block + 0x34));
        return Some(obj);
    }
    if (m.r16(rec + 3) as i16) < 0 {
        loop {
            let g = (rand(m) as i32) % 0x1C;
            m.w16(rec + 3, g as u16);
            let g = m.r16(rec + 3) as i16 as i32;
            if m.r32(GROUP_LISTS.wrapping_add((g * 4) as u32)) != 0 {
                break;
            }
        }
    }
    let obj = item_object(m, rec)?;
    let block = obj + 0x47;
    m.w16(block + 0x3F, 0);
    let group = m.r16(rec + 3) as u32;
    if (m.r16(rec + 5) as i16) >= 0 {
        item_of_kind(m, h, group, m.r16(rec + 5) as i16 as i32 as u32, block)?;
    } else {
        random_item(m, h, group, block)?;
        m.w16(rec + 5, m.r16(block + 0x22));
    }
    m.w16(obj + 0x1B, m.r16(block + 0x34));
    if m.r16(block + 0x20) == 9 && m.r16(block + 0x22) == 5 && m.r16(rec + 0x11) != 0 {
        m.w16(block + 0x3F, m.r16(rec + 0x11));
        let q = m.r32(CURRENT);
        strcpy_at(m, block + 0xA, q + 6, 4, QINIT_C, 0x23C);
    }
    Some(obj)
}

/// 336EE: the object of a record in section `kind` (items +0B, places
/// +0C, people +10, foes +0A; others 0; the kind compared unsigned).
pub fn record_object(m: &Machine, kind: u32, rec: u32) -> u32 {
    match kind {
        0 => m.r32(rec + 0xB),
        3 => m.r32(rec + 0xC),
        4 => m.r32(rec + 0x10),
        7 => m.r32(rec + 0xA),
        _ => 0,
    }
}

/// 332F7: set the quest block `q` up (it becomes the current quest);
/// 1 when every resource was made, else 0.
pub fn init(m: &mut Machine, h: &mut impl QinitHooks, q: u32) -> Option<u32> {
    let s16 = |m: &Machine, a: u32| m.r16(a) as i16 as i32;
    let at = |m: &Machine, off: u32| q.wrapping_add(s16(m, q + off) as u32);
    m.w32(CURRENT, q);
    m.w8(PASSES, 0);
    let mut rec = at(m, 0x2A);
    for _ in 0..s16(m, q + 0x16).max(0) {
        m.w32(rec + 0xC, 0);
        if h.quest_place(m, rec) == 0 {
            return Some(0);
        }
        rec = rec.wrapping_add(0x14);
    }
    let mut tries = 0;
    while m.r8(PASSES) != 0 {
        let mut rec = at(m, 0x2A);
        m.w8(PASSES, 0);
        for _ in 0..s16(m, q + 0x16).max(0) {
            if m.r32(rec + 0xC) == 0 && h.quest_place(m, rec) == 0 {
                return Some(0);
            }
            rec = rec.wrapping_add(0x14);
        }
        let t = tries;
        tries += 1;
        if t > 0x14 {
            return Some(0);
        }
    }
    let mut rec = at(m, 0x2C);
    for _ in 0..s16(m, q + 0x18).max(0) {
        m.w32(rec + 0x10, 0);
        if h.person(m, rec) == 0 {
            return Some(0);
        }
        rec = rec.wrapping_add(0x18);
    }
    let mut rec = at(m, 0x24);
    for _ in 0..s16(m, q + 0x10).max(0) {
        if m.r8(rec + 2) & 2 == 0 && s16(m, rec + 3) == 100 {
            let src = m.r32(QUEST_ITEMS.wrapping_add((s16(m, rec + 5) << 2) as u32));
            memcpy_at(m, rec, src, 0x13, QINIT_C, 0x294, 4);
        } else {
            m.w32(rec + 0xB, 0);
            if item(m, h, rec)? == 0 {
                return Some(0);
            }
        }
        rec = rec.wrapping_add(0x13);
    }
    let mut rec = at(m, 0x32);
    for _ in 0..s16(m, q + 0x1E).max(0) {
        m.w32(rec + 0xA, 0);
        if foe(m, h, rec)? == 0 {
            return Some(0);
        }
        rec = rec.wrapping_add(0xE);
    }
    let mut act = at(m, 0x34);
    for _ in 0..s16(m, q + 0x20).max(0) {
        m.w32(act + 0x53, m.r32(CLOCK));
        let text = m.r32(ACTION_TEXT).wrapping_add(s16(m, act) as u32);
        m.w16(act + 4, (m.r8(text) as u32).wrapping_sub(0x30) as u16);
        let mut r = act + 6;
        for _ in 0..s16(m, act + 4).max(0) {
            let refer = m.r32(r + 1);
            let tail = m.r32(r + 7);
            if refer == 0x1234_5678 || tail == 0xFFFF_FFFF || tail == 0xFFFF_FFFE {
                m.w32(r + 1, 0);
                m.w32(r + 0xB, 0);
            } else {
                let index = refer & 0xFF;
                let kind = ((refer as i32) >> 8) as u32;
                let base = q.wrapping_add(s16(m, q.wrapping_add(0x24).wrapping_add(kind.wrapping_mul(2))) as u32);
                let size = s16(m, RECORD_SIZES.wrapping_add(kind.wrapping_mul(2)));
                let target = base.wrapping_add(size.wrapping_mul(index as i32) as u32);
                m.w32(r + 1, target);
                let obj = record_object(m, kind, target);
                m.w32(r + 0xB, obj);
            }
            r = r.wrapping_add(0xF);
        }
        act = act.wrapping_add(0x57);
    }
    if m.r32(q + 0x38) != 0 {
        let mut e = q.wrapping_add(m.r32(q + 0x38));
        while m.r8(e) != 0 {
            let r = record(m, q, m.r8(e + 0x14) as u32, s16(m, e + 0x15) as u32);
            m.w32(e + 0x17, r);
            e = e.wrapping_add(0x1B);
        }
    }
    Some(1)
}
