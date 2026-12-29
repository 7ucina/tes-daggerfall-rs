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
//!
//! The quest file loader 4BDB7 (quests.c) starts a quest by its file name:
//! the file is read whole into a new kind-0Eh child of the quest root
//! [195A00] (block +47h, flags +15h = 3), the block's header filled in
//! (+00 a fresh quest number, also the object's +26h; +02 the region for a
//! quest whose name has Y at +5, else 0; +06 the name's first 8 bytes),
//! then 332F7 sets it up. On success the offer (4C075, unless the name
//! starts with S) decides: taken, the logbook is tidied, the quest maps
//! relinked (quests.rs 4C759) and the quest told as a rumour (rumour.rs
//! 1D766); refused or
//! failed, the quest is ended again (4BCA6, and message 600 for a
//! failure).

use crate::clib;
use crate::cstring::{memcpy_at, memset_at, stricmp, strcpy_at, strncpy_at, strnicmp, tolower, toupper};
use crate::disk::{self, sprintf_at};
use crate::heap;
use crate::qcom::QcomHooks;
use crate::quests;
use crate::creature::{self, CreatureHooks};
use crate::faction;
use crate::itemgen::{item_of_kind, random_item};
use crate::machine::Machine;
use crate::object::{QUEST_MAPS, WORLD_BLOCK, create_child, move_to, new_id, post_order};
use crate::politics::region_faction;
use crate::quest::{CURRENT, RECORD_SIZES, record, section};
use crate::random::{rand, range, rem0};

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
/// The area 32A05 loads other locations into (86397 / 87F76).
pub const AREA: u32 = 0x19_70C8;
/// The current location's buildings, their count.
const BUILDINGS: u32 = 0x19_6A90;
const BUILDING_COUNT: u32 = 0x19_6A8C;
/// The running quests' objects (children, kind 0Eh).
const QUESTS: u32 = 0x19_5A00;
const SCRATCH: u32 = 0x19_5C44;
/// Which of a faction's two building kinds (+2F/+31) a place takes; also
/// what 339B2 wants of a building's 8000h flag.
pub const VARIANT: u32 = 0x19_70DD;
/// The building object the player is in (31B8A's kind 15h).
const INSIDE: u32 = 0x19_5CE8;
/// The object whose building 7DF35 looks up for kind 15h.
const PLAYER_ENTITY: u32 = 0x19_5AA4;
/// Building kinds (28h-byte records, the kind word first), their count.
const KINDS: u32 = 0x19_18D4;
const KIND_COUNT: u32 = 0x19_5C90;
/// Nine faction ids (words) for a type-10 place.
const FACTION_PICKS: u32 = 0x17_A270;
/// Building-kind low bytes (10 per [1970DD]) for a place with no faction.
const BUILDING_PICKS: u32 = 0x17_A25C;

pub trait QinitHooks: CreatureHooks {
    /// 86397: let go of the area loaded into `area` (1970C8). By default
    /// the real routine (area.rs); tests on scripted locations override
    /// the three area hooks.
    fn area_free(&mut self, m: &mut Machine, area: u32) -> Option<()> {
        crate::area::free(m, area);
        Some(())
    }
    /// 1E3D3: load location `index` of the current map (MAPS.BSA, from
    /// the open handle [196AAC]) into `area`. Fields as 87F76's.
    fn area_index(&mut self, m: &mut Machine, area: u32, index: u32) -> Option<()>
    where
        Self: Sized,
    {
        crate::area::town(m, self, area, index)
    }
    /// 87F76 (person record +04, +06, +03 as EDX, EBX, ECX: the mode, the
    /// kind, the retry): load a location into `area`: +04 its building
    /// count, +08 the buildings (6 bytes: record number, flags, id), +0C
    /// its object, +10 its block (the name; +2B the building records, 1Ah
    /// bytes each).
    fn area_load(&mut self, m: &mut Machine, area: u32, mode: u32, kind: u32, retry: u32) -> Option<()>
    where
        Self: Sized,
    {
        crate::area::load(m, self, area, mode, kind as i32, retry)
    }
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

/// 337AD: does building `b` (6-byte entry: record number, flags) suit
/// person record `rec`, given its building record `info`? Kinds 11h..14h
/// match each other; otherwise the building's kind +18 must be the
/// record's +06 (any when negative; never kind 0Bh, except a kind-0Bh
/// building whose +12 is 28h); then +08 picks the flags: -1 either of
/// 4000h/1000h (the bits, not 1), 1 the 1000h bit, else 4000h without 1000h.
pub fn building_matches(m: &Machine, b: u32, rec: u32, info: u32) -> u32 {
    let flags = m.r16(b + 2) as u32;
    let by_flags = || match m.r16(rec + 8) as i16 {
        -1 => flags & 0x5000,
        1 => flags & 0x1000,
        _ => (flags & 0x4000 != 0 && flags & 0x1000 == 0) as u32,
    };
    let want = m.r16(rec + 6) as i16 as i32;
    let kind = m.r8(info + 0x18) as i32;
    if (0x11..=0x14).contains(&want) && (0x11..=0x14).contains(&kind) {
        return by_flags();
    }
    if want > -1 && !(kind == 0xB && kind == want && m.r16(info + 0x12) == 0x28) && (want == 0xB || kind != want) {
        return 0;
    }
    by_flags()
}

/// Is the building `id` another quest's (`id_in_use`)? With
/// `QUEST_PLACE_TWICE`, any quest-map object's of that id too: a place's own
/// id is a fresh one, the building's kept by its kind-28h holder, so the
/// original's test misses it and two quests share the building - the fatal
/// box "Duplicate quest map ID." (6A1FD) at the next save.
fn building_taken(m: &mut Machine, id: u32) -> bool {
    id_in_use(m, id) != 0
        || (m.fix(&crate::fixes::QUEST_PLACE_TWICE) && crate::object::find_by_id(m, m.r32(QUEST_MAPS), id) != 0)
}

/// 345A5: is `id` the object id of a person or place in a running quest?
pub fn id_in_use(m: &Machine, id: u32) -> u32 {
    let mut o = m.r32(m.r32(QUESTS) + 0x3F);
    while o != 0 {
        if m.r8(o) == 0xE {
            let q = o + 0x47;
            let mut r = section(m, q, 4);
            for _ in 0..(m.r16(q + 0x18) as i16).max(0) {
                if m.r32(r + 0x10) != 0 && m.r32(m.r32(r + 0x10) + 0x1F) == id {
                    return 1;
                }
                r = r.wrapping_add(0x18);
            }
            let mut r = section(m, q, 3);
            for _ in 0..(m.r16(q + 0x16) as i16).max(0) {
                if m.r32(r + 0xC) != 0 && m.r32(m.r32(r + 0xC) + 0x1F) == id {
                    return 1;
                }
                r = r.wrapping_add(0x14);
            }
        }
        o = m.r32(o + 0x37);
    }
    0
}

/// 32A05: a person record's object (kind 28h). +03 says where to look:
/// 0 makes a stand-in whose id is +04:+06; otherwise, after one step
/// toward 0 when positive, 0 means the current location and anything
/// else a location 87F76 loads (+04 region, +06, +03). Its buildings are
/// filtered (+04 0: 337AD; else by +08 and the flags) into the list at
/// [195C44] - up to 100 empty tries - and one picked at random; a pick
/// another quest already uses starts over one step closer to 0 (+03
/// ends one lower each round). The person takes the location's id, the
/// building's number (FFFF when +03 ends at 1), the region and its
/// faction of type 0Fh when the block has none, the building record
/// (unless +04 is 1) and the location's name.
pub fn person(m: &mut Machine, h: &mut impl QinitHooks, rec: u32) -> Option<u32> {
    let mut tries = 0;
    let mut clashes = 0;
    loop {
        if m.r8(rec + 3) == 0 {
            m.w8(rec + 3, 0xA);
            let obj = quest_object(m, 0x1A)?;
            m.w8(obj, 0x28);
            m.w32(rec + 0x10, obj);
            m.w32(obj + 0x1F, (m.r16(rec + 4) as u32) << 16 | m.r16(rec + 6) as u32);
            m.w32(obj + 0x2B, m.r32(obj + 0x1F));
            m.w16(obj + 0x15, 0x202);
            let q = m.r32(CURRENT);
            m.w16(obj + 0x17, m.r16(q));
            m.w8(obj + 0x26, m.r8(q));
            return Some(1);
        }
        let from = m.r8(rec + 3);
        if (m.r8(rec + 3) as i8) > 0 {
            m.w8(rec + 3, m.r8(rec + 3) - 1);
        }
        let (list, count, loc, blk) = if m.r8(rec + 3) != 0 {
            h.area_free(m, AREA)?;
            let (mode, kind, retry) =
                (m.r16(rec + 4) as u32, m.r16(rec + 6) as i16 as i32 as u32, m.r8(rec + 3) as i8 as i32 as u32);
            h.area_load(m, AREA, mode, kind, retry)?;
            (m.r32(AREA + 8), m.r32(AREA + 4), m.r32(AREA + 0xC), m.r32(AREA + 0x10))
        } else {
            (m.r32(BUILDINGS), m.r32(BUILDING_COUNT), m.r32(crate::object::WORLD), m.r32(crate::object::WORLD_BLOCK))
        };
        let buf = m.r32(SCRATCH);
        let mut n: i32 = 0;
        let mut push = |m: &mut Machine, v: u32| {
            m.w32(buf.wrapping_add((n as u32).wrapping_mul(4)), v);
            n += 1;
        };
        let mut b = list;
        for _ in 0..count as i32 {
            let take = if m.r16(rec + 4) == 0 {
                let info = (m.r16(b) as u32 * 0x1A).wrapping_add(m.r32(blk + 0x2B));
                building_matches(m, b, rec, info) != 0
            } else {
                match m.r16(rec + 8) as i16 {
                    -1 => true,
                    0 => m.r16(b + 2) & 0x4000 != 0,
                    1 => m.r16(b + 2) & 0x1000 != 0,
                    _ => false,
                }
            };
            if take {
                let v = if m.r16(rec + 4) == 0 { (m.r16(b) as u32) << 16 } else { 0 };
                push(m, v.wrapping_add(m.r16(b + 4) as u32));
            }
            b = b.wrapping_add(6);
        }
        if (m.r8(rec + 3) as i8) > -1 {
            m.w8(rec + 3, m.r8(rec + 3).wrapping_add(1));
        }
        if n == 0 {
            tries += 1;
            if tries < 100 {
                continue;
            }
        }
        m.w8(rec + 3, m.r8(rec + 3).wrapping_sub(1));
        if n == 0 {
            return Some(0);
        }
        let j = (rand(m) as i32) % n;
        let pick = m.r32(buf.wrapping_add(j as u32 * 4));
        let id = (m.r32(loc + 0x1F) & 0xFFFF_0000).wrapping_add(pick & 0xFFFF);
        if building_taken(m, id) {
            // fixed: drawn again where it was looked for, not one step on
            // (from 1 that is the stand-in, of nobody's id: +04:+06)
            if m.fix(&crate::fixes::QUEST_PLACE_TWICE) {
                clashes += 1;
                if clashes >= 100 {
                    h.area_free(m, AREA)?;
                    return Some(0);
                }
                m.w8(rec + 3, from);
            }
            continue;
        }
        let obj = quest_object(m, 0x3A)?;
        m.w8(obj, 0x28);
        m.w16(obj + 0x15, 0x202);
        m.w16(obj + 0x1B, m.r16(AREA));
        let q = m.r32(CURRENT);
        m.w16(obj + 0x17, m.r16(q));
        m.w32(obj + 0x1F, id);
        m.w32(obj + 0x2B, id);
        m.w8(obj + 0x26, m.r8(q));
        m.w8(obj + 0x23, m.r8(m.r32(AREA + 0x10) + 0x22));
        m.w16(obj + 0x19, m.r8(REGION) as u16);
        m.w32(rec + 0x10, obj);
        for off in [7, 0xB, 0xF] {
            m.w32(obj + off, m.r32(loc + off));
        }
        let number = if m.r8(rec + 3) == 1 { 0xFFFF } else { (pick >> 16) as u16 };
        m.w16(obj + 0x1D, number);
        let block = obj + 0x47;
        if m.r16(block + 0x12) == 0 {
            let f = region_faction(m, m.r8(REGION) as u32, 0xF)?;
            m.w16(block + 0x12, m.r16(f + 0x21));
        }
        if m.r16(rec + 4) != 1 {
            let src = m.r32(blk + 0x2B).wrapping_add((pick >> 16).wrapping_mul(0x1A));
            memcpy_at(m, block, src, 0x1A, QINIT_C, 0x1E3, 4);
        }
        strcpy_at(m, block + 0x1A, blk, 4, QINIT_C, 0x1E5);
        h.area_free(m, AREA)?;
        return Some(1);
    }
}

/// 504D8: the building-kind record of `kind` (28h bytes from 1918D4, the
/// count at [195C90]); 0 when there is none.
pub fn building_kind(m: &Machine, kind: u32) -> u32 {
    for i in 0..m.r32(KIND_COUNT) as i32 {
        let k = KINDS.wrapping_add(i as u32 * 0x28);
        if m.r16(k) as u32 == kind {
            return k;
        }
    }
    0
}

/// 7DF35: the building record (in the world block's list at +2B) of the
/// building `o` stands in: up the parents (+43) to the first kind-2Bh
/// object with +15 bit 0; 0 when the walk meets a kind-1 object or runs
/// out, or the building has no record (+1B FFFFh). 96969696h (the
/// allocator's fill) counts as none.
pub fn building_record(m: &Machine, o: u32) -> u32 {
    if o == 0x9696_9696 {
        return 0;
    }
    let mut o = o;
    while o != 0 && m.r8(o) != 1 && !(m.r8(o) == 0x2B && m.r16(o + 0x15) & 1 != 0) {
        o = m.r32(o + 0x43);
    }
    if o == 0 || m.r8(o) == 1 || m.r16(o + 0x1B) == 0xFFFF {
        return 0;
    }
    (m.r16(o + 0x1B) as u32 * 0x1A).wrapping_add(m.r32(m.r32(WORLD_BLOCK) + 0x2B))
}

/// 344D3: the id of a random faction among those with a negative +1D
/// (the table [19672C] of [196710] 5Ch-byte records); 0 when none.
pub fn random_marked_faction(m: &mut Machine) -> Option<u32> {
    let rec = |m: &Machine, i: i32| m.r32(faction::TREE).wrapping_add(i as u32 * 0x5C);
    let count = m.r32(faction::COUNT) as i32;
    let n = (0..count).filter(|&i| (m.r16(rec(m, i) + 0x1D) as i16) < 0).count() as i32;
    if n == 0 {
        return Some(0);
    }
    let mut j = range(m, 0, n - 1)?;
    for i in 0..count {
        let r = rec(m, i);
        if (m.r16(r + 0x1D) as i16) >= 0 {
            continue;
        }
        if j == 0 {
            return Some(m.r16(r + 0x21) as u32);
        }
        j -= 1;
    }
    Some(0)
}

/// 3445C: one of the three faction links at `links` (+38 allies, +44
/// enemies): the dice count the non-zero ones but pick among the first
/// that many slots, so a gap can give 0.
pub fn random_link(m: &mut Machine, links: u32) -> Option<u32> {
    let n = (0..3).filter(|&i| m.r32(links + 4 * i) != 0).count() as i32;
    if n == 0 {
        return Some(0);
    }
    let i = range(m, 0, n - 1)?;
    Some(m.r32(links.wrapping_add(i as u32 * 4)))
}

/// 339B2: may building `b` (6-byte entry: record number, flags, id) with
/// record `info` hold place record `rec`? `strict` (the second search)
/// wants flags 4000h without 1000h, else 2000h and, when +02 has 600h,
/// the 8000h bit equal to [1970DD]. Then by +04: -6 any record kind
/// under 11h; a kind (>= 0) that kind, 11h..14h standing for each
/// other, 0Bh also matching a record +12 of 28h, 28h never; -1 (strict)
/// always, or (loose) the flags' low 10 bits equal to +06; -2 the type
/// of the faction those 10 bits name equal to +06; anything else the
/// type of the faction of the record's +12 (strict) or again the flags'
/// 10 bits (loose).
pub fn place_matches(m: &Machine, b: u32, rec: u32, info: u32, strict: u32) -> u32 {
    let flags = m.r16(b + 2) as u32;
    if strict != 0 {
        if flags & 0x5000 != 0x4000 {
            return 0;
        }
    } else {
        if flags & 0x2000 == 0 {
            return 0;
        }
        let v = m.r8(VARIANT) != 0;
        if m.r16(rec + 2) & 0x600 != 0 && v != (flags & 0x8000 != 0) {
            return 0;
        }
    }
    let want = m.r16(rec + 4) as i16 as i32;
    let kind = m.r8(info + 0x18) as i32;
    let typed = |m: &Machine, id: u32| (m.r8(faction::find(m, id)) as u16 == m.r16(rec + 6)) as u32;
    if want == -6 {
        return (kind < 0x11) as u32;
    }
    if want > -1 {
        let both = (0x11..=0x14).contains(&want);
        if kind == 0xB && kind == want && m.r16(info + 0x12) == 0x28 {
            return 1;
        }
        if want == 0x28 {
            return 0;
        }
        if both && (0x11..=0x14).contains(&kind) {
            return 1;
        }
        return (!both && kind == want) as u32;
    }
    match want {
        -1 if strict != 0 => 1,
        -1 => (flags & 0x3FF == m.r16(rec + 6) as i16 as i32 as u32) as u32,
        -2 => typed(m, flags & 0x3FF),
        _ if strict != 0 => typed(m, m.r16(info + 0x12) as i16 as i32 as u32),
        _ => typed(m, flags & 0x3FF),
    }
}

/// +15 bit 2 of a place object from its building kind's +06 bit 0.
fn kind_flag(m: &mut Machine, obj: u32, kind: u32) {
    let bit = if m.r8(kind + 6) & 1 != 0 { 4 } else { 0 };
    m.w16(obj + 0x15, m.r16(obj + 0x15) | bit);
}

/// The faction of a quest's person of faction type `kind`: any of them, in
/// the original. With the fix QuestVampireClan a vampire clan (type 6) is the
/// player's own (+21Dh) in a vampire's quests (P0..., $CUREVAM), else the
/// one of the region's ruling family (+23h, as 66352 takes it); any where
/// there is none.
pub fn faction_of_kind(m: &mut Machine, kind: u32) -> Option<u32> {
    if kind == 6 && m.fix(&crate::fixes::QUEST_VAMPIRE_CLAN) {
        let q = m.r32(CURRENT) + 6;
        let named = |s: &[u8]| s.iter().enumerate().all(|(i, &b)| m.r8(q + i as u32) == b);
        let p = m.r32(PLAYER);
        let clan = if (named(b"P0") || named(b"$CUREVAM")) && m.r8(p + 0x43) == 8 {
            m.r8(p + 0x21D) as u32
        } else {
            let family = region_faction(m, m.r8(REGION) as u32, 7)?;
            if family != 0 { m.r16(family + 0x23) as u32 } else { 0 }
        };
        let f = if clan != 0 { faction::find(m, clan) } else { 0 };
        if f != 0 && m.r8(f) == 6 {
            return Some(f);
        }
    }
    faction::random_of_kind(m, kind)
}

/// A place object's region and quest number.
fn place_owner(m: &mut Machine, obj: u32) {
    m.w16(obj + 0x17, m.r8(REGION) as u16);
    m.w8(obj + 0x26, m.r8(m.r32(CURRENT)));
}

/// 31B8A: a place record's object (kind 29h, at +0C; 1 when made or put
/// off to another pass, 0 when nothing fits). +03 keeps its low nibble.
/// By +04:
///   15h  the building the player is in ([195CE8], unless it has a
///        partner): its record (7DF35; +12 FFFFh made 1FEh, 0 the
///        region's type-0Fh faction), number, id, the location's name.
///   -8   an empty kind-41h object, +06 its faction.
///   -1   (without +02 bit 8) a faction of type 4 (+06) is placed as its
///        own building kind (+2F).
///   -2   becomes -1 with a random faction of type +06 (10: one of nine
///        from 17A270); -4 with +06 10000 becomes -1 with a random
///        marked faction (344D3), or -6 with none.
///   -7/-5/-4/-3  copy from place +06 (another pass while it has no
///        object): -7 its +15 bit 2 as +02 bit 10/9, then -6; -5 its
///        faction; -4/-3 a random enemy/ally of its faction (1FEh with
///        none; its faction gone: -5 and another pass).
/// Then a building: +02's low byte FFh becomes 0 or 1 at random; 0 the
/// current location's, else a random location's (86397, 87E68). [1970DD]
/// is +02 bit 9 when +02 has 600h, else random. The loose search
/// (339B2) runs unless +02 bit 8; the strict one when it found nothing
/// (and +04 is not -6) or with bit 8, which also lets FFFFh entries in.
/// Nothing found in the current location makes +04 -6 (a faction kept
/// for -1/-2); in another location other locations are tried, made -6
/// only after 50 collisions (the counter is not counted here) - so with
/// no location ever fitting the original never ends, nor does this. At
/// -6 with nothing, 0. A building another quest uses (strict search
/// only) draws again, up to 100 times. The object takes the location's
/// coordinates, the building's record and the name; a faction (the one
/// kept, else +06 for -1, else the record's +12 when positive) gives the
/// building kind from its +2F/+31 by [1970DD], else a random kind 5Bxxh
/// (17A25C) and faction 1FEh. From the strict search it gets a fresh id
/// with bit 8; without, a kind-28h object takes its id and holds it, and
/// it gets a fresh one.
pub fn place(m: &mut Machine, h: &mut impl QinitHooks, rec: u32) -> Option<u32> {
    m.guard(|m| place_(m, h, rec))?
}

fn place_(m: &mut Machine, h: &mut impl QinitHooks, rec: u32) -> Option<u32> {
    let s16 = |m: &Machine, a: u32| m.r16(a) as i16 as i32;
    let find16 = |m: &Machine, id: i32| faction::find(m, id as i16 as i32 as u32);
    let mut chosen: i32 = 0;
    m.w8(rec + 3, m.r8(rec + 3) & 0xF);
    if s16(m, rec + 4) == 0x15 {
        let inside = m.r32(INSIDE);
        if inside == 0 || m.r32(inside + 0x33) != 0 {
            return Some(0);
        }
        let kind = building_kind(m, m.r16(inside + 0x1B) as u32);
        let obj = quest_object(m, 0x3A)?;
        let info = building_record(m, m.r32(PLAYER_ENTITY));
        if info != 0 {
            if m.r16(info + 0x12) == 0xFFFF {
                m.w16(info + 0x12, 0x1FE);
            }
            if m.r16(info + 0x12) == 0 {
                let f = region_faction(m, m.r8(REGION) as u32, 0xF)?;
                m.w16(info + 0x12, m.r16(f + 0x21));
            }
            memcpy_at(m, obj + 0x47, info, 0x1A, QINIT_C, 0x40, 4);
        } else if m.r16(inside + 0x47) != 0 {
            m.w16(obj + 0x59, m.r16(inside + 0x47));
        }
        let owner = if m.r16(inside + 0x47) != 0 { m.r16(inside + 0x47) } else { m.r16(info + 0x12) };
        m.w16(obj + 0x19, owner);
        strcpy_at(m, obj + 0x61, m.r32(WORLD_BLOCK), 4, QINIT_C, 0x4C);
        memcpy_at(m, obj + 7, inside + 7, 0xC, QINIT_C, 0x4D, 4);
        m.w8(obj, 0x29);
        m.w16(obj + 0x1B, m.r16(inside + 0x1B));
        m.w32(rec + 0xC, obj);
        m.w16(obj + 0x15, 0x202);
        kind_flag(m, obj, kind);
        place_owner(m, obj);
        m.w32(obj + 0x1F, m.r32(inside + 0x1F));
        m.w32(obj + 0x2B, m.r32(obj + 0x1F));
        let b = m.r8(obj + 0x49);
        m.w8(obj + 0x49, if m.r16(obj + 0x15) & 4 != 0 { b | 0x10 } else { b & 0xEF });
        return Some(1);
    }
    if s16(m, rec + 4) == -8 {
        let obj = quest_object(m, 0)?;
        m.w8(obj, 0x41);
        m.w16(obj + 0x1B, 0);
        m.w32(rec + 0xC, obj);
        m.w32(obj + 0x2B, 0);
        let id = new_id(m, 0x320);
        m.w32(obj + 0x1F, id);
        m.w16(obj + 0x15, 0x202);
        m.w16(obj + 0x19, m.r16(rec + 6));
        let kind = building_kind(m, m.r16(obj + 0x1B) as u32);
        kind_flag(m, obj, kind);
        place_owner(m, obj);
        return Some(1);
    }
    if s16(m, rec + 4) == -1 && m.r16(rec + 2) & 0x100 == 0 {
        let f = find16(m, s16(m, rec + 6));
        if m.r8(f) == 4 {
            let kind = building_kind(m, m.r16(f + 0x2F) as u32);
            let obj = quest_object(m, 0x3A)?;
            m.w16(obj + 0x19, m.r16(f + 0x21));
            m.w8(obj, 0x29);
            m.w16(obj + 0x1B, m.r16(f + 0x2F));
            m.w16(obj + 0x15, 0x202);
            kind_flag(m, obj, kind);
            place_owner(m, obj);
            m.w32(rec + 0xC, obj);
            let id = new_id(m, 0x320);
            m.w32(obj + 0x1F, id);
            m.w32(obj + 0x2B, id);
            m.w16(obj + 0x59, m.r16(rec + 6));
            return Some(1);
        }
    }
    if s16(m, rec + 4) == -2 {
        chosen = if s16(m, rec + 6) == 10 {
            let i = range(m, 0, 9)?;
            s16(m, FACTION_PICKS.wrapping_add(2 * i as u32))
        } else {
            let f = faction_of_kind(m, m.r8(rec + 6) as u32)?;
            m.r16(f + 0x21) as i32
        };
        m.w16(rec + 4, 0xFFFF);
    }
    if s16(m, rec + 4) == -4 && s16(m, rec + 6) == 10000 {
        let id = random_marked_faction(m)?;
        if id == 0 {
            m.w16(rec + 4, 0xFFFA);
        } else {
            m.w16(rec + 4, 0xFFFF);
            m.w16(rec + 6, id as u16);
        }
    }
    let k = s16(m, rec + 4);
    if (-5..=-3).contains(&k) || k == -7 {
        let other = record(m, m.r32(CURRENT), 3, s16(m, rec + 6) as u32);
        let o = if other != 0 { m.r32(other + 0xC) } else { 0 };
        let again = |m: &mut Machine| {
            m.w32(rec + 0xC, 0);
            m.w8(PASSES, m.r8(PASSES).wrapping_add(1));
            Some(1)
        };
        if o == 0 {
            return again(m);
        }
        match k {
            -7 => {
                m.w8(rec + 3, m.r8(rec + 3) & 0xF9);
                let bit = if m.r16(o + 0x15) & 4 != 0 { 0x400 } else { 0x200 };
                m.w16(rec + 2, m.r16(rec + 2) | bit);
                m.w16(rec + 4, 0xFFFA);
            }
            -5 => {
                m.w16(rec + 6, m.r16(o + 0x59));
                m.w16(rec + 4, 0xFFFF);
            }
            _ => {
                let f = find16(m, s16(m, o + 0x59));
                if f == 0 {
                    m.w16(rec + 4, 0xFFFB);
                    return again(m);
                }
                let link = random_link(m, f + if k == -4 { 0x44 } else { 0x38 })?;
                m.w16(rec + 6, if link != 0 { m.r16(link + 0x21) } else { 0x1FE });
                m.w16(rec + 4, 0xFFFF);
            }
        }
    }
    if m.r16(rec + 2) & 0xFF == 0xFF {
        let r = rand(m) as u16 & 1;
        m.w16(rec + 2, (m.r16(rec + 2) & 0xFF00).wrapping_add(r));
    }
    let mut tries = 0;
    loop {
        // the original stops at a fault; past one, the zeros read here
        // could keep the draws going for ever
        if m.faulted() {
            return None;
        }
        let (list, count, loc, blk) = if m.r16(rec + 2) & 0xFF == 0 {
            (m.r32(BUILDINGS), m.r32(BUILDING_COUNT), m.r32(crate::object::WORLD), m.r32(WORLD_BLOCK))
        } else {
            h.area_free(m, AREA)?;
            area_random(m, h, AREA)?;
            (m.r32(AREA + 8), m.r32(AREA + 4), m.r32(AREA + 0xC), m.r32(AREA + 0x10))
        };
        let buf = m.r32(SCRATCH);
        let mut n: i32 = 0;
        let mut strict = false;
        let variant = if m.r16(rec + 2) & 0x600 != 0 { (m.r16(rec + 2) & 0x200 != 0) as u8 } else { rand(m) as u8 & 1 };
        m.w8(VARIANT, variant);
        let flag8 = m.r16(rec + 2) & 0x100 != 0;
        // the strict search with bit 8 tries every entry first, then (as
        // without it) the ones with a record
        let search = |m: &mut Machine, n: &mut i32, strict: u32, wild: bool| {
            let mut b = list;
            for _ in 0..count as i32 {
                let info = |m: &Machine| (m.r16(b) as u32 * 0x1A).wrapping_add(m.r32(blk + 0x2B));
                let fits = (wild && place_matches(m, b, rec, info(m), strict) != 0)
                    || (m.r16(b) != 0xFFFF && place_matches(m, b, rec, info(m), strict) != 0);
                if fits {
                    let v = ((m.r16(b) as u32) << 16).wrapping_add(m.r16(b + 4) as u32);
                    m.w32(buf.wrapping_add((*n as u32).wrapping_mul(4)), v);
                    *n += 1;
                }
                b = b.wrapping_add(6);
            }
        };
        if !flag8 {
            search(m, &mut n, 0, false);
        }
        if (s16(m, rec + 4) != -6 && n == 0) || flag8 {
            strict = true;
            search(m, &mut n, 1, flag8);
        }
        let keep = |m: &mut Machine, chosen: &mut i32| -> Option<()> {
            match s16(m, rec + 4) {
                -1 => *chosen = s16(m, rec + 6),
                -2 => {
                    let f = faction_of_kind(m, m.r8(rec + 6) as u32)?;
                    *chosen = m.r16(f + 0x21) as i32;
                }
                _ => {}
            }
            Some(())
        };
        if n == 0 && m.r16(rec + 2) & 0xFF == 0 {
            keep(m, &mut chosen)?;
            m.w16(rec + 4, 0xFFFA);
        }
        if n == 0 && s16(m, rec + 4) != -6 {
            keep(m, &mut chosen)?;
            if m.fix(&crate::fixes::QUEST_NOWHERE) {
                tries += 1;
            }
            if tries >= 0x32 {
                m.w16(rec + 4, 0xFFFA);
                tries = 0;
            }
            continue;
        }
        if n == 0 {
            return Some(0);
        }
        let j = rem0(rand(m) as i32, n);
        let pick = m.r32(buf.wrapping_add(j as u32 * 4));
        let id = (m.r32(loc + 0x1F) & 0xFFFF_0000).wrapping_add(pick & 0xFFFF);
        let fixed = m.fix(&crate::fixes::QUEST_PLACE_TWICE);
        if (strict || fixed) && building_taken(m, id) {
            tries += 1;
            if tries < 100 {
                continue;
            }
            // no building left: no quest, but where the place gets an id
            // of its own (bit 8)
            if fixed && !(strict && flag8) {
                h.area_free(m, AREA)?;
                return Some(0);
            }
        }
        let obj = quest_object(m, 0x3A)?;
        memcpy_at(m, obj + 7, loc + 7, 0xC, QINIT_C, 0x133, 4);
        let info = (pick >> 16).wrapping_mul(0x1A).wrapping_add(m.r32(blk + 0x2B));
        memcpy_at(m, obj + 0x47, info, 0x1A, QINIT_C, 0x134, 4);
        strcpy_at(m, obj + 0x61, blk, 4, QINIT_C, 0x135);
        if m.r16(obj + 0x59) == 0 {
            let f = region_faction(m, m.r8(REGION) as u32, 0xF)?;
            m.w16(obj + 0x59, m.r16(f + 0x21));
        }
        if chosen != 0 {
            m.w16(obj + 0x59, chosen as u16);
        } else if s16(m, rec + 4) == -1 {
            m.w16(obj + 0x59, m.r16(rec + 6));
        }
        m.w8(obj, 0x29);
        m.w16(obj + 0x1B, 0);
        m.w32(rec + 0xC, obj);
        let fresh = strict && flag8;
        let id = if fresh { new_id(m, m.r32(loc + 0x1F) >> 16) } else { id };
        m.w32(obj + 0x1F, id);
        m.w32(obj + 0x2B, id);
        m.w16(obj + 0x15, 0x202);
        let owner = if chosen != 0 {
            Some(chosen as u16)
        } else if s16(m, rec + 4) == -1 {
            Some(m.r16(rec + 6))
        } else if s16(m, obj + 0x59) > 0 {
            Some(m.r16(obj + 0x59))
        } else {
            None
        };
        let v = m.r8(VARIANT) as u32;
        if let Some(owner) = owner {
            let f = find16(m, owner as i32);
            m.w16(obj + 0x1B, m.r16(f.wrapping_add(2 * v) + 0x2F));
            m.w16(obj + 0x19, owner);
        } else {
            let i = range(m, 0, 9)?;
            let b = m.r8(BUILDING_PICKS.wrapping_add(v * 10).wrapping_add(i as u32));
            m.w16(obj + 0x1B, 0x5B00 | b as u16);
            m.w16(obj + 0x19, 0x1FE);
        }
        let kind = building_kind(m, m.r16(obj + 0x1B) as u32);
        kind_flag(m, obj, kind);
        place_owner(m, obj);
        if strict && !flag8 {
            let holder = quest_object(m, 0x1A)?;
            m.w8(holder, 0x28);
            m.w32(holder + 0x1F, m.r32(obj + 0x1F));
            m.w8(holder + 0x26, m.r8(m.r32(CURRENT)));
            move_to(m, holder, obj);
            let id = new_id(m, m.r32(obj + 0x1F) >> 16);
            m.w32(obj + 0x1F, id);
        }
        h.area_free(m, AREA)?;
        return Some(1);
    }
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

/// The current map's locations (11h-byte entries), their count.
/// 87E68 (area::random_with) with qinit's area hooks: a random location
/// of the current map whose type is under 3 into `area` (1E3D3), with
/// none only 86397.
pub fn area_random(m: &mut Machine, h: &mut impl QinitHooks, area: u32) -> Option<()> {
    crate::area::random_with(m, area, |m, i| match i {
        Some(i) => h.area_index(m, area, i),
        None => h.area_free(m, area),
    })
}

const LOGBOOK: u32 = 0x19_59B0;
const LOGBOOK_C: u32 = 0x17_5C86;
const QUESTS_C: u32 = 0x17_4F47;
const FMT_2S: u32 = 0x17_4F57;
/// "N0C00Y01.QBN": never loaded.
const NOT_LOADED: u32 = 0x17_4F5C;
const PATH: u32 = 0x19_03A4;
const HD_ROOT: u32 = 0x19_17E4;
const CD_ROOT: u32 = 0x19_1834;
/// The loaded quest's object.
const QUEST_OBJ: u32 = 0x19_5D00;
/// The region a Y quest takes (F0h: not known yet, then the word at
/// [195A9C] +12h).
const QUEST_REGION: u32 = 0x19_5F68;
const REGION_SOURCE: u32 = 0x19_5A9C;
/// What the freed load buffer's pointer is set to.
const FREED: u32 = 0x9797_9797;

/// 6B2E2 (logbook.c): forget the logbook's entries (32: a quest number at
/// +47h + 2i, the entry's 14h bytes at +87h + 14h*i) of quests no longer
/// running.
pub fn logbook_tidy(m: &mut Machine) {
    let book = m.r32(LOGBOOK);
    let ids = book.wrapping_add(0x47);
    for i in 0..0x20 {
        let at = ids.wrapping_add(2 * i);
        if m.r16(at) != 0 && quests::find(m, m.r16(at) as i16 as i32 as u32) == 0 {
            m.w16(at, 0);
            memset_at(m, ids.wrapping_add(0x40 + 0x14 * i), 0, 0x14, LOGBOOK_C, 0x1A6, 0x14);
        }
    }
}

/// 4CEBE: is a quest from file `name` running (its block's +06 the same
/// in the first 8 bytes, case aside)?
pub fn running(m: &Machine, name: u32) -> u32 {
    let mut o = m.r32(m.r32(QUESTS) + 0x3F);
    while o != 0 {
        if m.r8(o) == 0xE && strnicmp(m, o + 0x4D, name, 8) == 0 {
            return 1;
        }
        o = m.r32(o + 0x37);
    }
    0
}

/// 4BDB7: start the quest in file `name` (see the module doc); its block,
/// or 0 for an empty name, N0C00Y01.QBN, a quest of that file already
/// running, a file in neither data directory, or a quest failed or
/// refused. None where the original faults or the game ends (error box
/// 50069: no quest number left, a person tied twice, a load error).
pub fn load<H: QinitHooks + QcomHooks>(m: &mut Machine, h: &mut H, name: u32) -> Option<u32> {
    if m.r8(name) == 0 || stricmp(m, name, NOT_LOADED) == 0 || running(m, name) != 0 {
        return Some(0);
    }
    sprintf_at(m, QUESTS_C, 0xAC, PATH, FMT_2S, &[HD_ROOT, name])?;
    let mut f = clib::open(m, PATH, 0x200, 0);
    if (f as i32) < 0 {
        sprintf_at(m, QUESTS_C, 0xB1, PATH, FMT_2S, &[CD_ROOT, name])?;
        f = clib::open(m, PATH, 0x200, 0);
        if (f as i32) < 0 {
            return Some(0);
        }
    }
    clib::close(m, f);
    let buf = disk::load_file(m, h, name, 0)?;
    logbook_tidy(m);
    let obj = create_child(m, m.r32(QUESTS), 0, m.r32(disk::LOADED_LENGTH))?;
    m.w8(obj, 0xE);
    m.w16(obj + 0x15, 3);
    let q = obj + 0x47;
    // the copy takes the length as a short: past 32K it runs off memory
    let n = m.r16(disk::LOADED_LENGTH) as i16 as i32;
    if n < 0 {
        return None;
    }
    memcpy_at(m, q, buf, n as u32, QUESTS_C, 0xC1, 4);
    if buf != 0 && buf != FREED {
        heap::release(m, buf, QUESTS_C, 0xC2);
    }
    let id = quests::new_id(m, h)?;
    m.w16(q, id as u16);
    m.w8(obj + 0x26, id as u8);
    strncpy_at(m, q + 6, name, 8, QUESTS_C, 0xC5, 9);
    if m.r16(QUEST_REGION) as i16 == 0xF0 {
        let src = m.r32(REGION_SOURCE);
        m.w16(QUEST_REGION, m.r16(src.wrapping_add(0x12)));
    }
    let region = if toupper(m.r8(q + 0xB) as u32) == 0x59 { m.r16(QUEST_REGION) } else { 0 };
    m.w16(q + 2, region);
    m.w32(CURRENT, q);
    m.w32(QUEST_OBJ, obj);
    if init(m, h, q)? == 0 {
        quests::end_current(m, h)?;
        h.call(m, 0x3_F09F, &[600, 1]);
        return Some(0);
    }
    crate::qcom::start_clocks(m, h)?;
    if tolower(m.r8(q + 6) as u32) == 0x73 || quests::offer(m, h, q) != 0 {
        logbook_tidy(m);
        quests::relink(m, h)?;
        let cur = m.r32(CURRENT);
        m.w32(quests::RUNNING_FLAG, cur);
        crate::rumour::quest_rumour(m, &mut crate::rumour::ByCall(h), cur, 0x3ED, 0, 4)?;
        Some(q)
    } else {
        quests::end_current(m, h)?;
        Some(0)
    }
}

/// 4C242: start the quest file 4C274 picked ([1961F5]), if any, and
/// forget it.
pub fn start_picked<H: QinitHooks + QcomHooks>(m: &mut Machine, h: &mut H) -> Option<()> {
    if m.r8(quests::PICKED) != 0 {
        load(m, h, quests::PICKED)?;
        m.w8(quests::PICKED, 0);
    }
    Some(())
}

/// 332F7: set the quest block `q` up (it becomes the current quest);
/// 1 when every resource was made, else 0.
/// (Wild section numbers in the action records read past memory, where
/// the original faults: None.)
pub fn init(m: &mut Machine, h: &mut impl QinitHooks, q: u32) -> Option<u32> {
    m.guard(|m| init_(m, h, q))?
}

fn init_(m: &mut Machine, h: &mut impl QinitHooks, q: u32) -> Option<u32> {
    let s16 = |m: &Machine, a: u32| m.r16(a) as i16 as i32;
    let at = |m: &Machine, off: u32| q.wrapping_add(s16(m, q + off) as u32);
    m.w32(CURRENT, q);
    m.w8(PASSES, 0);
    let mut rec = at(m, 0x2A);
    for _ in 0..s16(m, q + 0x16).max(0) {
        m.w32(rec + 0xC, 0);
        if place_(m, h, rec)? == 0 {
            return Some(0);
        }
        rec = rec.wrapping_add(0x14);
    }
    let mut tries = 0;
    while m.r8(PASSES) != 0 {
        let mut rec = at(m, 0x2A);
        m.w8(PASSES, 0);
        for _ in 0..s16(m, q + 0x16).max(0) {
            if m.r32(rec + 0xC) == 0 && place_(m, h, rec)? == 0 {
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
        if person(m, h, rec)? == 0 {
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
