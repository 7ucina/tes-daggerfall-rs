//! moninit.c's creature creation 78566 and what it calls besides the
//! outfitting in monster.rs: the animation-slot finder 63003, the chance
//! scroll 79867 and the treasure tables 5FA0E; and monster.c's spawn
//! 63495, which makes one beside the camera.
//!
//! Creature object (block = object + 47h), as 78566 fills it:
//!   object +1Bh  picture id << 7 (texture base + career)
//!   block +20h   16 bytes from the record (+3Ah)
//!   block +41h   bit 20h: the special class person (id 93h)
//!   block +42h   career byte 3; +43h career; +44h seven attributes
//!                (career byte 1 * 5); +4Bh animation slot
//!   block +7Ch/+7Eh health, maximum; +81h level; +8Dh/+8Fh spell points
//!   block +91h   career byte 2 (the treasure table + 1) as a word
//!   block +9Dh+6n 35 skills at level * 5 + 30 (at most 100)
//!   block +1DBh  career word 4; +1DDh ten bytes from career +6
//!   block +1F7h  picture set; +1FAh the id it was made as
//!   block +22Ah  a roll between career bytes 1Ah and 1Bh
//!   block +230h  the 4Ah-byte record: ENEMYnnn.CFG from MONSTER.BSA for
//!                monsters, CLASSnn.CFG from disk for class people (+1Ch
//!                the name, +34h the health dice, +3Ah 16 bytes)
//!   block +27Ah  the animation state (+4 the ASCRnnnn.ANC record on the
//!                heap, +0Ch its frame count from the texture)
//! Career records: 1Dh bytes at 18487A (+0 health base, +1 attribute
//! fifth, +2 treasure table + 1, +3, +4 word, +6 ten bytes, +1Ah/+1Bh a
//! range, +1Ch a monster's level).

use crate::archive::ArchiveHooks;
use crate::cstring::{memcpy_at, memset_at};
use crate::disk::sprintf_at;
use crate::itemgen::{self, ItemHooks};
use crate::machine::Machine;
use crate::monster::{MonsterHooks, PLAYER, class_health, monster_health, outfit};
use crate::object::{create_child, new_id};
use crate::random::{div0, rand, range};

/// Animation records in use, one dword per slot (0 or 97979797h: free).
pub const ANIM_SLOTS: u32 = 0x19_0704;
/// Slot marks 63003 builds (190FE4, also the text work buffer).
const SLOT_MARKS: u32 = 0x19_0FE4;
const MONSTER_C: u32 = 0x17_5934;
const MONINIT_C: u32 = 0x17_6844;
const WORLD: u32 = 0x19_5AC4;
const QUEST_ROOT: u32 = 0x19_59A8;
/// The handle of MONSTER.BSA.
pub const MONSTER_BSA: u32 = 0x19_5AC8;
/// The work buffer the record names are built in.
pub const NAME: u32 = 0x19_03A4;
/// The camera: treasure is placed at its position (+7..+12h).
const CAMERA: u32 = 0x19_5AA4;
const CAREERS: u32 = 0x18_487A;
/// Class people's career by id & 7Fh (for ids 80h and up).
const CLASS_CAREER: u32 = 0x18_78FC;
/// Class people's picture choice: 0 one of two at random, 2 the second.
pub const PICTURE_SET: u32 = 0x19_6293;
const FMT_TEXTURE: u32 = 0x17_684E;
const FMT_ANIM: u32 = 0x17_685B;
const FMT_CLASS: u32 = 0x17_6868;
const FMT_ENEMY: u32 = 0x17_6876;
/// Treasure tables: a pointer per table to 15 words (gold min/max, then
/// thirteen chances, the first four scaled by the level).
const TREASURE: u32 = 0x18_642F;
/// The item group each chance makes (FFh clothing by sex, 4 magic, 7 a
/// book of a level-based kind).
const TREASURE_GROUPS: u32 = 0x18_61AA;
/// The chance of a scroll by the creature's own id (monsters / people).
const SCROLL_CHANCE: u32 = 0x18_7A23;
const SCROLL_CHANCE_PEOPLE: u32 = 0x18_79CE;

/// What making a creature reaches outside moninit.c's rules: pictures,
/// the 3D state and two rare treasure extras.
pub trait CreatureHooks: MonsterHooks + ArchiveHooks {
    /// 135D00: the texture record `id` (args 5, 0); 0 while not loaded.
    fn texture(&mut self, m: &mut Machine, id: u32) -> u32;
    /// 135E39: let the loader run (called while 135D00 answers 0).
    fn texture_wait(&mut self, m: &mut Machine);
    /// CDC99: the extra pictures careers 12h and 17h load.
    fn extra_pictures(&mut self, m: &mut Machine, id: u32);
    /// 62700: the creature's animation state (args 0, 30h).
    fn animation(&mut self, m: &mut Machine, creature: u32);
    /// 614FB: the 3% treasure extra.
    fn treasure_extra(&mut self, m: &mut Machine, creature: u32);
    /// 77960: place a spawned creature in the world (args 60h, 12Ch);
    /// 0 when there is no room.
    fn place(&mut self, m: &mut Machine, creature: u32) -> u32;
}

/// 63003: the first free animation slot. Slots used by a kind-12h
/// creature in the world or the quest maps are marked (62FBE); every
/// other slot's record is released; the answer is the first unmarked
/// slot (the scan has no bound).
pub fn free_anim_slot(m: &mut Machine) -> u32 {
    memset_at(m, SLOT_MARKS, 0, 0x80, MONSTER_C, 0x33D, 0x800);
    let mark = &mut |m: &mut Machine, o: u32| {
        if m.r8(o) == 0x12 {
            let slot = m.r8(o + 0x92) as u32;
            m.w8(SLOT_MARKS + slot, 1);
        }
        0
    };
    let first = m.r32(m.r32(WORLD) + 0x3F);
    crate::object::post_order(m, first, mark);
    let first = m.r32(m.r32(QUEST_ROOT) + 0x3F);
    crate::object::post_order(m, first, mark);
    for i in 0..0x80 {
        let rec = m.r32(ANIM_SLOTS + 4 * i);
        if m.r8(SLOT_MARKS + i) == 0 && rec != 0 && rec != 0x9797_9797 {
            crate::heap::release(m, rec, MONSTER_C, 0x344);
            m.w32(ANIM_SLOTS + 4 * i, 0x9797_9797);
        }
    }
    let mut i = 0u32;
    while m.r8(SLOT_MARKS.wrapping_add(i)) != 0 {
        i += 1;
    }
    i
}

/// 797E2(item, obj): a 1Ah/6 weapon turns what it strikes into a random
/// creature (one of 17 at 187A12, all monsters, so 78566's stale class
/// word is never read) - unless its +40h word has bit 1000h - flag +41h
/// bit 4 set; when its health (+7Eh) went down the item gets the
/// difference back as condition (60270 with a negative wear, kept).
pub fn transform(
    m: &mut Machine,
    h: &mut (impl CreatureHooks + crate::inventory::InvHooks),
    item: u32,
    obj: u32,
) -> Option<()> {
    let b = obj + 0x47;
    if m.r16(b + 0x40) & 0x1000 != 0 {
        return Some(());
    }
    let before = m.r16(b + 0x7E) as i16 as i32;
    let k = range(m, 0, 0x10)?;
    let kind = m.r8(TURN_INTO.wrapping_add(k as u32)) as u32;
    create(m, h, obj, kind, 0)?;
    m.w8(b + 0x41, m.r8(b + 0x41) | 0x10);
    let d = (m.r16(b + 0x7E) as i16 as i32).wrapping_sub(before);
    if d < 0 {
        crate::inventory::wear(m, h, item, d as u32)?;
    }
    Some(())
}

/// The creatures a 1Ah/6 weapon turns its target into.
const TURN_INTO: u32 = 0x18_7A12;

/// 79867: by its own id's chance (percent), a creature carries a scroll
/// (item 1Bh/8).
pub fn maybe_scroll(m: &mut Machine, h: &mut impl ItemHooks, creature: u32, own: u32) -> Option<()> {
    let chance = if (own as i32) < 0x80 {
        m.r8(SCROLL_CHANCE.wrapping_add(own))
    } else {
        m.r8(SCROLL_CHANCE_PEOPLE.wrapping_add(own))
    } as i32;
    if range(m, 1, 100)? > chance {
        return Some(());
    }
    let obj = create_child(m, creature, 0, 0x6B)?;
    m.w8(obj, 2);
    let id = new_id(m, m.r32(creature + 0x1F) >> 16);
    m.w32(obj + 0x1F, id);
    itemgen::item_of_kind(m, h, 0x1B, 8, obj + 0x47)
}

/// A treasure item under `owner`, placed at the camera, with a world id.
fn treasure_item(m: &mut Machine, owner: u32, flag: bool) -> Option<u32> {
    let obj = create_child(m, owner, 0, 0x6B)?;
    m.w8(obj, 2);
    let cam = m.r32(CAMERA);
    for off in [7, 0xB, 0xF] {
        let v = m.r32(cam + off);
        m.w32(obj + off, v);
    }
    if flag {
        m.w16(obj + 0x1D, 0x3E6);
    }
    let id = new_id(m, m.r32(m.r32(WORLD) + 0x1F) >> 16);
    m.w32(obj + 0x1F, id);
    Some(obj)
}

/// 5FA0E: treasure from table `table` under `owner` for a player of
/// `level` and sex `female` (bit 0): gold (a roll times the level) when
/// the table has any, then for each of 13 chances (the first four scaled
/// by the level) items while rand() % 100 stays within the chance, which
/// halves after each; then two rare extras (3% and 2%).
pub fn treasure(m: &mut Machine, h: &mut impl CreatureHooks, table: u32, owner: u32, level: u32, _female: u32) -> Option<()> {
    let t = m.r32(TREASURE.wrapping_add(table.wrapping_mul(4)));
    if m.r16(t) != 0 || m.r16(t + 2) != 0 {
        let obj = treasure_item(m, owner, false)?;
        itemgen::item_of_kind(m, h, 0x1C, 0, obj + 0x47)?;
        let gold = range(m, m.r16(t) as i32, m.r16(t + 2) as i32)?;
        m.w32(obj + 0x47 + 0x24, level.wrapping_mul(gold as u32));
    }
    for k in 2..0xF_u32 {
        let mut chance = if k <= 5 {
            level.wrapping_mul(m.r16(t + 2 * k) as u32) as i32
        } else {
            m.r16(t + 2 * k) as i32
        };
        if (rand(m) as i32) % 100 > chance {
            continue;
        }
        loop {
            let obj = treasure_item(m, owner, true)?;
            let item = obj + 0x47;
            match m.r8(TREASURE_GROUPS + k) {
                0xFF => {
                    // the sex is read from the player again: `female`
                    // is passed and never used (kept)
                    let sex = m.r16(m.r32(PLAYER) + 0x40) & 1;
                    let g = if sex == 0 { 6 } else { 0xC };
                    itemgen::random_item(m, h, g, item)?
                }
                4 => h.magic_item(m, item, 0xFFFF_FFFF),
                7 => {
                    let kind = div0((level as i32).wrapping_add(3), 5);
                    itemgen::item_of_kind(m, h, 7, kind as u32, item)?
                }
                g => itemgen::random_item(m, h, g as u32, item)?,
            }
            if m.r16(item + 0x20) != 3 || m.r16(item + 0x22) != 0x12 {
                m.w16(obj + 0x1D, 0);
            }
            chance >>= 1;
            if (rand(m) as i32) % 100 > chance {
                break;
            }
        }
    }
    if range(m, 1, 100)? < 3 {
        h.treasure_extra(m, owner);
    }
    if range(m, 1, 100)? < 2 {
        // 45A1D: the 2% extra, a 1Bh/4 item (a potion recipe)
        crate::invuse::make_carried(m, &mut crate::itemgen::NoItemHooks, owner, 0x1B, 4)?;
    }
    Some(())
}

/// 78566: make `obj` a creature of `kind`: monsters below 2Bh (62h and 63h
/// mean 0), class people 2Bh..7Fh, and 80h+ the class person whose career
/// the table at 1878FC gives by id & 7Fh (93h: the special one, with
/// career 90h's class file, its own pictures and flag 20h). Pictures and
/// textures are hooks; the record comes from MONSTER.BSA (ENEMYnnn.CFG) or
/// disk (CLASSnn.CFG); a monster keeps its career's level, a class person
/// takes the player's (id 92h: 3..6 more); then health, attributes,
/// skills, the name, outfit 78DDD, a chance scroll, the treasure and the
/// animation state.
///
/// `stale` is the stack word 78566 reads as the class index for kinds
/// 2Bh..7Fh, which nothing in it sets (kept). The special one's career
/// 37h is written and then overwritten by the career number (kept).
pub fn create(m: &mut Machine, h: &mut impl CreatureHooks, obj: u32, kind: u32, stale: u32) -> Option<()> {
    let block = obj + 0x47;
    let res = block + 0x230;
    let anim = res + 0x4A;
    let mut special = false;
    let mut kind = if kind == 0x63 || kind == 0x62 { 0 } else { kind };
    m.w8(block + 0x1FA, kind as u8);
    let mut idx = stale;
    if kind as i32 >= 0x80 {
        if kind == 0x93 {
            special = true;
            kind = 0x90;
            idx = kind & 0x7F;
        } else {
            idx = kind & 0x7F;
            kind = m.r8(CLASS_CAREER + idx) as u32;
        }
    }
    let base: u32 = if (kind as i32) < 0x2B {
        0xFF
    } else if special {
        let b = (range(m, 0, 4)? as u32).wrapping_add(0x1EB);
        kind = 0;
        b
    } else if idx == 0x12 {
        0x154
    } else {
        match m.r8(PICTURE_SET) {
            0 => kind = kind.wrapping_add(rand(m) & 1),
            2 => kind = kind.wrapping_add(1),
            _ => {}
        }
        0x1B0
    };
    sprintf_at(m, MONINIT_C, 0x49, NAME, FMT_TEXTURE, &[kind.wrapping_add(base)])?;
    let slot = free_anim_slot(m);
    m.w8(block + 0x4B, slot as u8);
    m.w8(block + 0x1F8, 0);
    // C010F: the animation state cleared
    m.w8(anim + 0x13, 0xFF);
    m.w16(anim + 2, 0);
    m.w16(anim, 0);
    m.w16(anim + 0x10, 0);
    m.w8(anim + 0x12, 0);
    m.w8(anim + 0x15, 0);
    m.w8(anim + 0x16, 0);
    m.w32(anim + 8, 0);
    let pictures = if special {
        0x91
    } else if (kind as i32) >= 0x2B {
        kind.wrapping_add(0x55)
    } else {
        kind
    };
    m.w8(block + 0x1F7, pictures as u8);
    sprintf_at(m, MONINIT_C, 0x5B, NAME, FMT_ANIM, &[m.r8(block + 0x1F7) as u32])?;
    let bsa = m.r32(MONSTER_BSA);
    let i = crate::archive::find(m, h, bsa, NAME, 8)?;
    let rec = crate::archive::load(m, bsa, i, 0);
    m.w32(anim + 4, rec);
    let slot = m.r8(block + 0x4B) as u32;
    m.w32(ANIM_SLOTS + 4 * slot, m.r32(anim + 4));
    m.w8(anim + 0x14, 0);
    let tex = loop {
        let t = h.texture(m, base.wrapping_add(kind));
        if t != 0 {
            break t;
        }
        h.texture_wait(m);
    };
    let frames = m.r16(m.r32(tex + 0xC) + 0x16);
    m.w16(anim + 0xC, frames);
    m.w16(block + 0x8F, 0);
    m.w16(block + 0x8D, m.r16(block + 0x8F));
    if kind == 0x17 || kind == 0x12 {
        h.extra_pictures(m, base.wrapping_add(kind));
    }
    let career = CAREERS.wrapping_add(kind.wrapping_mul(0x1D));
    if (kind as i32) >= 0x2B {
        sprintf_at(m, MONINIT_C, 0x70, NAME, FMT_CLASS, &[idx])?;
        crate::disk::load_file(m, h, NAME, res)?;
    } else {
        sprintf_at(m, MONINIT_C, 0x75, NAME, FMT_ENEMY, &[kind])?;
        let bsa = m.r32(MONSTER_BSA);
        let i = crate::archive::find(m, h, bsa, NAME, 8)?;
        crate::archive::load(m, bsa, i, res);
    }
    if special {
        m.w8(block + 0x41, m.r8(block + 0x41) | 0x20);
        m.w8(block + 0x43, 0x37);
    } else {
        m.w8(block + 0x41, m.r8(block + 0x41) & 0xDF);
        m.w8(block + 0x43, kind as u8);
    }
    m.w8(block + 0x43, kind as u8);
    let hp = if (kind as i32) >= 0x2B {
        let lv = m.r8(m.r32(PLAYER) + 0x81);
        m.w8(block + 0x81, lv);
        if m.r8(block + 0x1FA) == 0x92 {
            let extra = range(m, 3, 6)? as u8;
            m.w8(block + 0x81, m.r8(block + 0x81).wrapping_add(extra));
        }
        class_health(m, m.r8(res + 0x34) as i32, m.r8(career) as i32, m.r8(block + 0x81) as i32)?
    } else {
        m.w8(block + 0x81, m.r8(career + 0x1C));
        monster_health(m, m.r8(res + 0x34) as i32, m.r8(career) as i32)
    };
    m.w16(block + 0x7E, hp as u16);
    m.w16(block + 0x7C, m.r16(block + 0x7E));
    let attr = m.r8(career + 1) as u32 * 5;
    memset_at(m, block + 0x44, attr, 7, MONINIT_C, 0x91, 7);
    m.w16(block + 0x91, m.r8(career + 2) as u16);
    m.w16(block + 0x1DB, m.r16(career + 4));
    memcpy_at(m, block + 0x1DD, career + 6, 10, MONINIT_C, 0x94, 0x14);
    m.w8(block + 0x42, m.r8(career + 3));
    memcpy_at(m, block + 0x20, res + 0x3A, 0x10, MONINIT_C, 0x96, 0x10);
    let (lo, hi) = (m.r8(career + 0x1A), m.r8(career + 0x1B));
    if lo == hi {
        m.w8(block + 0x22A, lo);
    } else {
        let v = range(m, lo as i32, hi as i32)?;
        m.w8(block + 0x22A, v as u8);
    }
    m.w8(block + 0x21E, 2);
    m.w8(block + 0x21D, 0);
    m.w8(block + 0x21F, 0xC);
    m.w8(block + 0x220, 0);
    m.w8(block + 0x1F1, 0xFF);
    m.w32(block + 0x1FD, 0);
    let skill = (m.r8(block + 0x81) as u32 * 5 + 0x1E).min(100);
    for k in 0..0x23 {
        m.w16(block + k * 6 + 0x9D, skill as u16);
    }
    crate::cstring::strcpy_at(m, block, res + 0x1C, 0x20, MONINIT_C, 0xA9);
    outfit(m, h, obj)?;
    let own = m.r8(block + 0x1FA) as u32;
    maybe_scroll(m, h, obj, own)?;
    m.w16(obj + 0x1B, (base.wrapping_add(kind) << 7) as u16);
    let table = m.r8(career + 2) as u32;
    if table != 0 {
        let player = m.r32(PLAYER);
        let level = m.r8(player + 0x81) as u32;
        let female = (m.r16(player + 0x40) & 1) as u32;
        treasure(m, h, table - 1, obj, level, female)?;
    }
    m.w32(block + 0x4C, 0);
    m.w16(block + 0x227, 0);
    h.animation(m, obj);
    Some(())
}

/// 63495: a creature of `kind` spawned under the camera's parent: a
/// 293h-byte object, placed by 77960 (60h, 12Ch); placed, it becomes a
/// kind-12h object made by 78566 with +270h cleared and is returned;
/// otherwise it is deleted again and the answer is 0.
pub fn spawn(m: &mut Machine, h: &mut impl CreatureHooks, kind: u32, stale: u32) -> Option<u32> {
    let parent = m.r32(m.r32(CAMERA) + 0x43);
    let obj = create_child(m, parent, 0, 0x293)?;
    if h.place(m, obj) == 0 {
        crate::object::delete_one(m, obj)?;
        return Some(0);
    }
    m.w8(obj, 0x12);
    create(m, h, obj, kind, stale)?;
    m.w8(obj + 0x270, 0);
    Some(obj)
}

/// The records 614FB picks from: 6Dh bytes each from 180B3A, ended by
/// one whose word +8 is 0.
const MAPS: u32 = 0x18_0B3A;

/// 614A9: a random record (7D6AE over 0 to one less than the records
/// before the first ended one; the count has no bound).
pub(crate) fn pick_map(m: &mut Machine) -> Option<u32> {
    let mut n: u32 = 0;
    while m.r16(MAPS + 8 + n.wrapping_mul(0x6D)) != 0 {
        if m.faulted() {
            return None;
        }
        n = n.wrapping_add(1);
    }
    range(m, 0, n as i32 - 1).map(|k| k as u32)
}

/// 614FB(creature): the 3% treasure extra: a picked record's item
/// (5E540 group 1 kind 1, a new 6Bh-byte child of the creature, kind 2,
/// +15h bit 0, at the camera) with +24h the record's word +8 and +31h its
/// number; under it a 6Dh-byte child of kind 1Fh holding the record
/// itself (A1023, creature.c line 556h).
pub fn treasure_extra(m: &mut Machine, h: &mut impl ItemHooks, creature: u32) -> Option<()> {
    m.guard(|m| {
        let k = pick_map(m)?;
        let obj = create_child(m, creature, 0, 0x6B)?;
        let b = obj.wrapping_add(0x47);
        m.w8(obj, 2);
        m.w8(obj + 0x15, m.r8(obj + 0x15) | 1);
        for off in [7, 0xB, 0xF] {
            let v = m.r32(m.r32(CAMERA) + off);
            m.w32(obj + off, v);
        }
        itemgen::item_of_kind(m, h, 1, 1, b)?;
        let rec = MAPS.wrapping_add(k.wrapping_mul(0x6D));
        m.w32(b + 0x24, m.r16(rec + 8) as u32);
        m.w8(b + 0x31, k as u8);
        let o2 = create_child(m, obj, 0, 0x6D)?;
        m.w8(o2, 0x1F);
        memcpy_at(m, o2 + 0x47, rec, 0x6D, 0x17_58B8, 0x556, 4);
        Some(())
    })?
}
