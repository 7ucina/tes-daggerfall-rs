//! Activating things in the world (click.c), and the lockpick roll it
//! leads to (13438/1345E, which sits in archive.c's range).
//!
//! The click mode byte [196276]: 0 and 3 act (use, take, talk), 1 asks
//! "what is it", 2 steals; above 3 does nothing. [120290] is the distance
//! to the clicked object (in world units): taking and opening need 80h or
//! less, talking and entering 100h, a corpse 96h, a touch spell under A0h.
//! The 3D pick, the windows, messages and sounds are hooks; the handlers
//! are given the picked object.
//!
//! Objects (object.rs): +0 kind, +15 flags (40h unlocked, for locks), +17
//! lock level (word), +19 the Lockpicking value of the last failed try
//! (word; flags word for piles, 4000h = already stolen from), +1B the
//! picture (archive << 7 | record), +3F first child, +37 next sibling;
//! block at +47h (a creature's career +8Ah, resistances +230h).
//! Player record [195BE0]: +40 flags (600h: not on foot), +74 house id,
//! +81 level, +89 flags (40h an open-lock spell is waiting, its strength
//! the byte +21E), +EB Lockpicking (skill 0Dh), +F7 Stealth (skill 13h).

use crate::attack::{self, AttackHooks};
use crate::building::{self, BuildingHooks};
use crate::character::add_skill_uses;
use crate::combat::BlowHooks;
use crate::damage::{DamageHooks, HitHooks};
use crate::cstring::strcpy_at;
use crate::guild::{membership, membership_bits};
use crate::heap::mc_site;
use crate::damage::question;
use crate::machine::Machine;
use crate::money::{carried_weight, carry_limit};
use crate::object::post_order;
use crate::printf::sprintf_args;
use crate::random::range;

pub const MODE: u32 = 0x19_6276;
pub const DISTANCE: u32 = 0x12_0290;
pub const PLAYER: u32 = 0x19_5BE0;
pub const PLAYER_OBJ: u32 = 0x19_5AA0;
/// A touch spell waiting to be laid on the next creature clicked.
pub const HELD_SPELL: u32 = 0x19_5B48;
/// The building the last click resolved to (quest building code).
pub const BUILDING_CODE: u32 = 0x19_5D3C;
/// The message buffer.
pub const MSG: u32 = 0x19_03A4;
const CLICK_C: u32 = 0x17_6198;
const TOO_FAR: u32 = 0x17_CA14;
const NO_UNLOCK: u32 = 0x18_3294;
const CLICKS_OPEN: u32 = 0x18_3298;
const TOO_HEAVY: u32 = 0x17_629C;
const CARRY_TOO_MUCH: u32 = 0x17_62B5;
const NO_TREASURE: u32 = 0x18_45CC;
const DEAD_PERSON: u32 = 0x18_5093;
const MEMBERS_ONLY_1: u32 = 0x17_622D;
const MEMBERS_ONLY_2: u32 = 0x17_6255;
const COUNT: u32 = 0x19_0BE4;

/// What click reaches unported (or ported with worlds of their own) beyond
/// these goes to `BuildingHooks::call` by address: the building flows
/// (building.rs: talking 751DB/756C6, entering 74C81/74ECA) run ported.
pub trait ClickHooks: BuildingHooks {
    /// 7CBA1: a line on the message bar (`text` points at the string).
    fn message(&mut self, m: &mut Machine, text: u32);
    /// 7CB4F: the same for "You are too far away" (given the pointer).
    fn far(&mut self, m: &mut Machine, text: u32);
    /// 3EC2A: a message box.
    fn notice(&mut self, m: &mut Machine, text: u32, flag: u32);
    /// 64589: a lock's sound (4 fail, 7 open).
    fn lock_sound(&mut self, m: &mut Machine, obj: u32, kind: u32);
    /// 69938: a sound at an object.
    fn sound(&mut self, m: &mut Machine, id: u32, obj: u32, volume: u32);
    /// The message boxes 3F09F, 3EDF4 and 7DE23: the item-taken event's
    /// (quests::trigger's) quest messages, and the break-in question.
    fn quest_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
    /// 59973: an NPC's id.
    fn npc_id(&mut self, m: &mut Machine, npc: u32) -> u32;
    /// 8B48B: a person's name (names.rs person_name, which needs NAMEGEN).
    fn person_name(&mut self, m: &mut Machine, npc: u32) -> u32;
    /// 5ABE6: cast a held spell on a creature.
    fn cast(&mut self, m: &mut Machine, spell: u32, target: u32, forced: u32);
    /// What the attack's stealing (1374D) and door or switch (7425E),
    /// run ported (attack.rs), reach that click has no hook of its own
    /// for, by address: 41347 seen by the guards, 6328F a creature hears,
    /// 401F1 a person steps aside.
    fn attack_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
    /// 7DF35: the building record a door belongs to (0 if none).
    fn building(&mut self, m: &mut Machine, obj: u32) -> u32;
    /// 1490D: is the quest building with this code here.
    fn quest_building(&mut self, m: &mut Machine, code: u32) -> u32;
    /// 40C87: send the guards.
    fn guards(&mut self, m: &mut Machine, n: u32);
    /// 7653C: a door's own click (the rest of the door handling).
    fn door(&mut self, m: &mut Machine, a: u32, obj: u32);
}

/// 1345E (13438 calls it): pick the lock of `obj`. Returns 1 when it
/// opens. A lock that remembers the player's current Lockpicking value
/// is not tried again; one of level 20 or more never opens. The chance is
/// the skill (or a waiting open-lock spell's strength, used up) plus 5 a
/// level above the lock's, 5..95, against a d0..100.
/// The failed try is remembered unless the spell flag is set - which the
/// spell path has just cleared, so it always is remembered (kept).
pub fn pick_lock(m: &mut Machine, h: &mut impl ClickHooks, obj: u32) -> u32 {
    let player = m.r32(PLAYER);
    if m.r16(obj + 0x19) as i32 == m.r16(player + 0xEB) as i16 as i32 {
        return 0;
    }
    let level = m.r16(obj + 0x17) as i32;
    if level >= 0x14 {
        let text = m.r32(NO_UNLOCK);
        h.message(m, text);
        h.lock_sound(m, obj, 4);
        return 0;
    }
    add_skill_uses(m, 0xD, 1);
    let player = m.r32(PLAYER);
    let mut chance = if m.r8(player + 0x89) & 0x40 != 0 {
        let v = m.r8(player + 0x21E) as i32;
        m.w8(player + 0x89, m.r8(player + 0x89) & 0xBF);
        v
    } else {
        m.r16(player + 0xEB) as i16 as i32
    };
    chance = chance.wrapping_add((m.r8(player + 0x81) as i32 - level).wrapping_mul(5));
    chance = chance.clamp(5, 0x5F);
    let roll = range(m, 0, 100).unwrap();
    if roll <= chance {
        m.w8(obj + 0x15, m.r8(obj + 0x15) | 0x40);
        let text = m.r32(CLICKS_OPEN);
        h.message(m, text);
        h.lock_sound(m, obj, 7);
        h.sound(m, 0x3C, obj, 100);
        1
    } else {
        let player = m.r32(PLAYER);
        if m.r8(player + 0x89) & 0x40 == 0 {
            let skill = m.r16(player + 0xEB);
            m.w16(obj + 0x19, skill);
        }
        let text = m.r32(NO_UNLOCK);
        h.message(m, text);
        h.lock_sound(m, obj, 4);
        0
    }
}

/// 75839: pick up `obj`: a container (its first child an item) opens its
/// window; otherwise it is taken unless it alone weighs more than four
/// times the carry limit, or would take the player over it. None where the
/// event faults.
pub fn pick_up(m: &mut Machine, h: &mut impl ClickHooks, obj: u32) -> Option<()> {
    let child = m.r32(obj + 0x3F);
    if child != 0 && m.r8(child) == 2 {
        return open_window(m, h, obj, 0, 5);
    }
    let w = carried_weight(m, obj) as i32;
    let player = m.r32(PLAYER_OBJ);
    let carried = carried_weight(m, player) as i32;
    let limit = carry_limit(m).wrapping_shl(2);
    if w > limit {
        h.message(m, TOO_HEAVY);
    } else if w.wrapping_add(carried) > limit {
        h.message(m, CARRY_TOO_MUCH);
    } else {
        // 4BBD8(3, obj, 0): the item-taken event
        crate::quests::trigger(m, &mut Quests(h), 3, obj, 0)?;
        // 97101
        crate::inventory::give_item(m, obj);
    }
    Some(())
}

/// The item-taken event's callees through ClickHooks.
struct Quests<'a, H>(&'a mut H);

impl<H: ClickHooks> crate::qcom::QcomHooks for Quests<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.quest_call(m, addr, args)
    }
}

/// 757F9 (with 757C9): how many items (kind 2) a corpse holds, counted in
/// [190BE4] over its whole tree.
pub fn treasure_count(m: &mut Machine, corpse: u32) -> u32 {
    m.w32(COUNT, 0);
    let first = m.r32(corpse + 0x3F);
    post_order(m, first, &mut |m: &mut Machine, o| {
        if m.r8(o) == 2 {
            m.w32(COUNT, m.r32(COUNT).wrapping_add(1));
        }
        0
    });
    m.r32(COUNT)
}

const VOWELS: u32 = 0x18_3248;
const SEE_AN: u32 = 0x18_324C;
const SEE_A: u32 = 0x18_3250;
const CAMERA: u32 = 0x19_5AA4;
const OBJCODE_C: u32 = 0x17_7358;
/// A walk of a list the original follows forever stops here (None).
const LIST_BOUND: u32 = 1 << 20;

/// "You see an %s" / "a %s" of the name at `name`: strchr in the vowels
/// string [183248] (with the whole byte, so an empty name finds the NUL
/// and takes "an", kept) picks the format; the call-site note gives
/// `lines`' first (an) or second.
fn you_see(m: &mut Machine, h: &mut impl ClickHooks, name: u32, lines: (u32, u32)) -> Option<()> {
    let vowels = m.r32(VOWELS);
    let first = m.r8(name) as u32;
    let (line, fmt) = if crate::cstring::strchr(m, vowels, first) != 0 {
        (lines.0, m.r32(SEE_AN))
    } else {
        (lines.1, m.r32(SEE_A))
    };
    mc_site(m, CLICK_C, line);
    sprintf_args(m, MSG, fmt, &[name])?;
    h.message(m, MSG);
    Some(())
}

/// 744FD: "You see a/an <item>" for an item's block (its name at +0).
pub fn describe_item(m: &mut Machine, h: &mut impl ClickHooks, block: u32) -> Option<()> {
    you_see(m, h, block, (0xCC, 0xCE))
}

/// 74589: the same for a creature. It is given the block and the
/// resistances (+230h); only the second is read - the name at its +1Ch.
pub fn describe_creature(m: &mut Machine, h: &mut impl ClickHooks, resist: u32) -> Option<()> {
    you_see(m, h, resist + 0x1C, (0xD7, 0xD9))
}

/// Move `o` to the camera's position (+7, +0Bh, +0Fh; [195AA4] read again
/// for each).
fn to_camera(m: &mut Machine, o: u32) {
    for off in [7, 0xB, 0xF] {
        let v = m.r32(m.r32(CAMERA) + off);
        m.w32(o + off, v);
    }
}

/// 612A1: every object of the list from [19615F] (next at +37h) is moved
/// to the camera; the answer is how many have the +17h word [195D54]
/// (nonzero: the door's closed quest building is the one in the list).
/// None where the list runs past memory or round forever.
pub fn to_camera_count(m: &mut Machine) -> Option<u32> {
    m.guard(to_camera_count_at).flatten()
}

fn to_camera_count_at(m: &mut Machine) -> Option<u32> {
    let mut n = 0u32;
    let mut o = m.r32(0x19_615F);
    let mut steps = 0;
    while o != 0 {
        if m.r16(o + 0x17) as u32 == m.r32(0x19_5D54) {
            n = n.wrapping_add(1);
        }
        to_camera(m, o);
        o = m.r32(o + 0x37);
        steps += 1;
        if m.faulted() || steps > LIST_BOUND {
            return None;
        }
    }
    Some(n)
}

/// 76A8F: an opened chest's contents (its children, by +37h) are moved to
/// the camera. None where the list runs past memory or round forever.
pub fn contents_to_camera(m: &mut Machine, chest: u32) -> Option<()> {
    m.guard(|m| contents_to_camera_at(m, chest)).flatten()
}

fn contents_to_camera_at(m: &mut Machine, chest: u32) -> Option<()> {
    if chest == 0 {
        return Some(());
    }
    let mut o = m.r32(chest + 0x3F);
    let mut steps = 0;
    while o != 0 {
        to_camera(m, o);
        o = m.r32(o + 0x37);
        steps += 1;
        if m.faulted() || steps > LIST_BOUND {
            return None;
        }
    }
    Some(())
}

/// A1023 of a found marker (47h bytes) into a stack buffer: only the
/// checker's notes remain of it.
fn copied(m: &mut Machine, line: u32) {
    crate::heap::mc_call(m, 4, line, OBJCODE_C);
    crate::heap::mc_enter(m, 0x11);
    crate::heap::mc_leave(m);
}

/// 9A7B8: a ship's door. Up the camera's parents (+43h) to the first with
/// +15h bit 0; a block (kind 2Bh) moves the camera to whichever of its
/// two door markers (kinds 13h and 14h, the nearest of each, 9A5EF) is
/// farther from it in height - the other side - and sets [1940D5] bit 1.
/// Nothing without both markers. None where the parents run past memory.
pub fn ship(m: &mut Machine) -> Option<()> {
    m.guard(ship_at).flatten()
}

fn ship_at(m: &mut Machine) -> Option<()> {
    let cam = m.r32(CAMERA);
    let mut o = m.r32(cam + 0x43);
    let mut steps = 0;
    while o != 0 && m.r16(o + 0x15) & 1 == 0 {
        o = m.r32(o + 0x43);
        steps += 1;
        if m.faulted() || steps > LIST_BOUND {
            return None;
        }
    }
    if o == 0 || m.r8(o) != 0x2B {
        return Some(());
    }
    let a = crate::objcode::nearest(m, m.r32(o + 0x3F), 0x13);
    if a == 0 {
        return Some(());
    }
    let pa = (m.r32(a + 7), m.r32(a + 0xB), m.r32(a + 0xF));
    copied(m, 0x209);
    let b = crate::objcode::nearest(m, m.r32(o + 0x3F), 0x14);
    if b == 0 {
        return Some(());
    }
    let pb = (m.r32(b + 7), m.r32(b + 0xB), m.r32(b + 0xF));
    copied(m, 0x20D);
    let y = m.r32(m.r32(CAMERA) + 0xB);
    let da = (y.wrapping_sub(pa.1) as i32).wrapping_abs();
    let db = (y.wrapping_sub(pb.1) as i32).wrapping_abs();
    let p = if da > db { pa } else { pb };
    m.w32(m.r32(CAMERA) + 7, p.0);
    m.w32(m.r32(CAMERA) + 0xB, p.1);
    m.w32(m.r32(CAMERA) + 0xF, p.2);
    m.w8(0x19_40D5, m.r8(0x19_40D5) | 2);
    Some(())
}

/// 5FE55's treasure callees (5FA0E's, creature.rs) by address through
/// `BuildingHooks::call`: magic items 60430, artifacts 6077F, books 5F75B,
/// the 3% extra 614FB (and what 5FA0E never reaches: 4D195, the textures,
/// pictures, animation, placing and the error box 50069).
struct Treasure<'a, H: ClickHooks>(&'a mut H);

impl<H: ClickHooks> crate::itemgen::ItemHooks for Treasure<'_, H> {
    fn magic_item(&mut self, m: &mut Machine, item: u32, arg: u32) {
        self.0.call(m, 0x6_0430, &[item, arg]);
    }
    fn artifact(&mut self, m: &mut Machine, item: u32, arg: u32) {
        self.0.call(m, 0x6_077F, &[item, arg]);
    }
    fn book(&mut self, m: &mut Machine, item: u32, kind: u32) {
        self.0.call(m, 0x5_F75B, &[item, kind]);
    }
}

impl<H: ClickHooks> crate::monster::MonsterHooks for Treasure<'_, H> {
    fn outfitted(&mut self, m: &mut Machine, creature: u32) {
        self.0.call(m, 0x4_D195, &[creature]);
    }
}

impl<H: ClickHooks> crate::archive::ArchiveHooks for Treasure<'_, H> {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.0.call(m, 0x5_0069, &[msg]);
    }
}

impl<H: ClickHooks> crate::creature::CreatureHooks for Treasure<'_, H> {
    fn texture(&mut self, m: &mut Machine, id: u32) -> u32 {
        self.0.call(m, 0x13_5D00, &[id, 5, 0])
    }
    fn texture_wait(&mut self, m: &mut Machine) {
        self.0.call(m, 0x13_5E39, &[]);
    }
    fn extra_pictures(&mut self, m: &mut Machine, id: u32) {
        self.0.call(m, 0xC_DC99, &[id]);
    }
    fn animation(&mut self, m: &mut Machine, creature: u32) {
        self.0.call(m, 0x6_2700, &[creature, 0, 0x30]);
    }
    fn treasure_extra(&mut self, m: &mut Machine, creature: u32) {
        self.0.call(m, 0x6_14FB, &[creature]);
    }
    fn place(&mut self, m: &mut Machine, creature: u32) -> u32 {
        self.0.call(m, 0x7_7960, &[creature, 0x60, 0x12C])
    }
}

/// One 5FA0E of treasure table `table` into `chest`, for the player's
/// level (+81h) and sex (+40h bit 0), read again each time.
fn chest_treasure(m: &mut Machine, h: &mut impl ClickHooks, table: u32, chest: u32) -> Option<()> {
    let p = m.r32(PLAYER);
    let female = (m.r16(p + 0x40) & 1) as u32;
    let level = m.r8(p + 0x81) as u32;
    crate::creature::treasure(m, &mut Treasure(h), table, chest, level, female)
}

/// 5FE55: fill an empty treasure chest. In a dungeon ([1789FA] = 1) by the
/// kind of the building record its door belongs to (7DF35; +18h, 0 with
/// none) through the table at 186605; elsewhere by the world block's
/// +22h through 1865F2. 5FA0E runs until the chest holds something (the
/// original forever: None past a bound). Outside a dungeon, tables 9..0Eh
/// add: within the chance at 186610 a new 1Bh/8 item object (8DCE3, 6Bh) -
/// which from then on stands in for the chest (kept): the 4% extra 614FB
/// and the 2% 1Bh/4 item (45A1D) go to it.
pub fn fill_chest(m: &mut Machine, h: &mut impl ClickHooks, chest: u32) -> Option<()> {
    m.guard(|m| fill_chest_at(m, h, chest)).flatten()
}

fn fill_chest_at(m: &mut Machine, h: &mut impl ClickHooks, chest: u32) -> Option<()> {
    let mut steps = 0;
    if m.r8(0x17_89FA) == 1 {
        let rec = h.building(m, chest);
        let kind = if rec == 0 { 0 } else { m.r8(rec + 0x18) as u32 };
        while m.r32(chest + 0x3F) == 0 {
            let table = (m.r8(0x18_6605 + kind) as u32).wrapping_sub(1);
            chest_treasure(m, h, table, chest)?;
            steps += 1;
            if m.faulted() || steps > LIST_BOUND {
                return None;
            }
        }
        return Some(());
    }
    let world = m.r32(0x19_5BDC);
    let at = m.r8(world + 0x22) as u32;
    let table = (m.r8(0x18_65F2 + at) as u32).wrapping_sub(1);
    while m.r32(chest + 0x3F) == 0 {
        chest_treasure(m, h, table, chest)?;
        steps += 1;
        if m.faulted() || steps > LIST_BOUND {
            return None;
        }
    }
    if !(9..=0xE).contains(&(table as i32)) {
        return Some(());
    }
    let mut obj = chest;
    let chance = m.r8(0x18_6610 + table) as i32;
    if range(m, 1, 100)? <= chance {
        obj = crate::object::create_child(m, obj, 0, 0x6B)?;
        m.w8(obj, 2);
        crate::itemgen::item_of_kind(m, &mut Treasure(h), 0x1B, 8, obj + 0x47)?;
    }
    if range(m, 1, 100)? < 4 {
        h.call(m, 0x6_14FB, &[obj]);
    }
    if range(m, 1, 100)? < 2 {
        crate::invuse::make_carried(m, &mut Treasure(h), obj, 0x1B, 4)?;
    }
    Some(())
}

/// 922F6: open `obj`'s item window (invwin.rs; its drawing and the rest
/// it reaches unported go to `BuildingHooks::call` by address).
fn open_window(m: &mut Machine, h: &mut impl ClickHooks, obj: u32, arg: u32, kind: u32) -> Option<()> {
    crate::invwin::open_over(m, &mut crate::building::ByCall(h), obj, arg, kind)
}

fn mode(m: &Machine) -> u8 {
    m.r8(MODE)
}

fn distance(m: &Machine) -> i32 {
    m.r32(DISTANCE) as i32
}

/// 75E08: click on an item lying about: describe (mode 1), else take it
/// within reach (modes 0, 2, 3). None where taking it faults.
pub fn click_item(m: &mut Machine, h: &mut impl ClickHooks, obj: u32) -> Option<()> {
    match mode(m) {
        1 => describe_item(m, h, obj + 0x47)?,
        0 | 2 | 3 => {
            if distance(m) > 0x80 {
                let text = m.r32(TOO_FAR);
                h.far(m, text);
            } else {
                return pick_up(m, h, obj);
            }
        }
        _ => {}
    }
    Some(())
}

/// 75EA2: click on an NPC: note its id in [195A84]; mode 1 says its name
/// ("%s" through [183254]); otherwise talk within 100h.
pub fn click_npc(m: &mut Machine, h: &mut impl ClickHooks, npc: u32) -> Option<()> {
    let id = h.npc_id(m, npc);
    m.w32(0x19_5A84, id);
    match mode(m) {
        1 => {
            mc_site(m, CLICK_C, 0x3FD);
            let name = h.person_name(m, npc);
            let fmt = m.r32(0x18_3254);
            sprintf_args(m, MSG, fmt, &[name])?;
            h.message(m, MSG);
        }
        0 | 2 | 3 => {
            if distance(m) > 0x100 {
                let text = m.r32(TOO_FAR);
                h.far(m, text);
            } else {
                building::talk(m, h, npc)?;
            }
        }
        _ => {}
    }
    Some(())
}

/// 75F48: click on a creature: a held touch spell lands first (under A0h:
/// cast, the spell object and its tree deleted, 8DA91); then mode 2
/// steals within reach, modes 0, 1, 3 describe it. None where the
/// deletion meets a broken pool (the original faults).
pub fn click_creature(m: &mut Machine, h: &mut impl ClickHooks, obj: u32) -> Option<()> {
    let block = obj + 0x47;
    let spell = m.r32(HELD_SPELL);
    if spell != 0 && distance(m) < 0xA0 {
        h.cast(m, spell, obj, 0);
        let spell = m.r32(HELD_SPELL);
        crate::object::delete_tree(m, spell)?;
        m.w32(HELD_SPELL, 0);
    }
    match mode(m) {
        0 | 1 | 3 => describe_creature(m, h, block + 0x230)?,
        2 => {
            if distance(m) > 0x80 {
                let text = m.r32(TOO_FAR);
                h.far(m, text);
            } else {
                attack::steal(m, &mut Attack(h), obj)?;
            }
        }
        _ => {}
    }
    Some(())
}

/// 75FFF: click on a switch within reach: mode 2 works it as a theft
/// (7425E, attack.rs). None where that faults.
pub fn click_switch(m: &mut Machine, h: &mut impl ClickHooks, obj: u32) -> Option<()> {
    if distance(m) > 0x80 {
        let text = m.r32(TOO_FAR);
        h.far(m, text);
        return Some(());
    }
    match mode(m) {
        0 | 1 | 3 => attack::use_door(m, &mut Attack(h), obj, 0),
        2 => attack::use_door(m, &mut Attack(h), obj, 1),
        _ => Some(()),
    }
}

/// Is the clicked building record a ship's door (code 19Eh, kind 9).
fn ship_door(m: &Machine, rec: u32) -> bool {
    let code = m.r32(BUILDING_CODE);
    rec != 0 && code != 0 && m.r16(code) == 0x19E && m.r8(code + 2) == 9
}

/// 76088: click on a building's door. Acting on a closed building that is
/// a quest building (code 1A2h, or 19Ah when 1490D says so): the player's
/// own house opens; any other is a break-in (crime 25h) - caught (the
/// court's mode [196271] = 1) it brings the guards 108-Stealth in 256
/// outdoors, and the house opens anyway. Otherwise a ship's door is a
/// ship's door. Mode 1 tests the building record of the last acting click,
/// a stack word it never sets (`stale`, kept), before handing over to the
/// door's own click. None where the item window's object work faults.
pub fn click_door(m: &mut Machine, h: &mut impl ClickHooks, a: u32, obj: u32, stale: u32) -> Option<()> {
    match mode(m) {
        1 => {
            if ship_door(m, stale) {
                ship(m)?;
            } else {
                h.door(m, a, obj);
            }
        }
        0 | 2 | 3 => {
            if distance(m) > 0x80 {
                let text = m.r32(TOO_FAR);
                h.far(m, text);
                return Some(());
            }
            let rec = h.building(m, obj);
            let code = m.r32(BUILDING_CODE);
            let quest = rec != 0
                && code != 0
                && (m.r16(code) == 0x1A2
                    || (m.r16(code) == 0x19A
                        && h.quest_building(m, (m.r16(code) as u32) << 7 | m.r8(code + 2) as u32) != 0));
            let closed = if quest { to_camera_count(m)? } else { 0 };
            if closed == 0 {
                if ship_door(m, rec) {
                    ship(m)?;
                }
                return Some(());
            }
            let player = m.r32(PLAYER);
            if m.r32(rec + 0x14) == m.r32(player + 0x74) {
                m.w8(0x19_40D6, m.r8(0x19_40D6) | 4);
                return open_window(m, h, 0x19_6092, 0, 4);
            }
            // 7DDC9 (damage::question 25h, breaking and entering) and its
            // box, which answers into [196271]
            let id = question(m, 0x25);
            h.quest_call(m, 0x3_F09F, &[id, 5]);
            if m.r8(0x19_6271) != 1 {
                return Some(());
            }
            if m.r8(0x17_89FA) == 2 {
                let stealth = m.r16(m.r32(PLAYER) + 0xF7) as i16 as i32;
                let roll = range(m, 0, 0xFF).unwrap();
                if roll >= 0x6C - stealth {
                    m.w8(0x19_627E, 0xD);
                    h.guards(m, 1);
                }
            }
            m.w8(0x19_40D6, m.r8(0x19_40D6) | 4);
            open_window(m, h, 0x19_6120, 0, 4)?;
        }
        _ => {}
    }
    Some(())
}

/// 762B6: click on a corpse: mode 1 names what it was (a monster's name
/// below career 2Bh, else "a dead person"); otherwise within 96h its
/// treasure opens, or there is none.
pub fn click_corpse(m: &mut Machine, h: &mut impl ClickHooks, obj: u32) -> Option<()> {
    match mode(m) {
        1 => {
            let career = m.r8(obj + 0x47 + 0x43) as u32;
            if career < 0x2B {
                mc_site(m, CLICK_C, 0x481);
                let name = m.r32(0x18_30E6 + 4 * career);
                let fmt = m.r32(0x18_4329);
                sprintf_args(m, MSG, fmt, &[name])?;
            } else {
                let text = m.r32(DEAD_PERSON);
                strcpy_at(m, MSG, text, 0xA0, CLICK_C, 0x483);
            }
            h.message(m, MSG);
        }
        0 | 2 | 3 => {
            if distance(m) > 0x96 {
                let text = m.r32(TOO_FAR);
                h.far(m, text);
            } else if treasure_count(m, obj) != 0 {
                open_window(m, h, obj, 0, 1)?;
            } else {
                let text = m.r32(NO_TREASURE);
                h.message(m, text);
            }
        }
        _ => {}
    }
    Some(())
}

/// 763C6: click on a person-like flat: stealing (mode 2, 1374D in
/// attack.rs) within reach marks it (+1A bit 40h) unless already stolen
/// from (+19 bit 4000h); otherwise talk within 100h. None where the theft
/// faults.
pub fn click_person(m: &mut Machine, h: &mut impl ClickHooks, obj: u32) -> Option<()> {
    match mode(m) {
        2 => {
            if distance(m) > 0x80 {
                let text = m.r32(TOO_FAR);
                h.far(m, text);
            } else if m.r16(obj + 0x19) & 0x4000 == 0 {
                m.w8(obj + 0x1A, m.r8(obj + 0x1A) | 0x40);
                attack::steal(m, &mut Attack(h), obj)?;
            }
        }
        0 | 1 | 3 => {
            if distance(m) > 0x100 {
                let text = m.r32(TOO_FAR);
                h.far(m, text);
            } else {
                building::person(m, h, obj)?;
            }
        }
        _ => {}
    }
    Some(())
}

/// 76460: click on a treasure chest (picture from archive D8h, or 6600h)
/// within reach: an empty one is filled first, it opens, and if it holds
/// anything its window opens. None where the window's object work faults.
pub fn click_chest(m: &mut Machine, h: &mut impl ClickHooks, obj: u32) -> Option<()> {
    if distance(m) > 0x80 {
        let text = m.r32(TOO_FAR);
        h.far(m, text);
        return Some(());
    }
    if mode(m) > 3 {
        return Some(());
    }
    let pic = m.r16(obj + 0x1B) as u32;
    if pic >> 7 != 0xD8 && pic != 0x6600 {
        return Some(());
    }
    if m.r32(obj + 0x3F) == 0 {
        fill_chest(m, h, obj)?;
    }
    contents_to_camera(m, obj)?;
    if m.r32(obj + 0x3F) != 0 {
        open_window(m, h, obj, 0, 5)?;
    }
    Some(())
}

/// 7499C: entering building record `rec` by its kind (+18h): shops (5, 10)
/// and the members-only halls (11: guild 1's members; 14: a membership
/// with bit 80h; else the notice 3EC2A) through 74C81, houses and the rest
/// (0, 2-4, 6, 8, 9, 12, 13) through 74ECA (building.rs); 1, 7 and 15 up
/// go nowhere. None where the original faults.
pub fn enter_building(m: &mut Machine, h: &mut impl BuildingHooks, a: u32, rec: u32, b: u32) -> Option<()> {
    match m.r8(rec + 0x18) {
        5 | 10 => building::enter_shop(m, h, a, rec, b)?,
        11 => {
            if membership(m, 1) == 0 {
                h.call(m, 0x3_EC2A, &[MEMBERS_ONLY_1, 1]);
            } else {
                building::enter_shop(m, h, a, rec, b)?;
            }
        }
        14 => {
            if membership_bits(m, 0x80) == 0 {
                h.call(m, 0x3_EC2A, &[MEMBERS_ONLY_2, 1]);
            } else {
                building::enter_shop(m, h, a, rec, b)?;
            }
        }
        0 | 2..=4 | 6 | 8 | 9 | 12 | 13 => building::enter_house(m, h, a, rec, b)?,
        _ => {}
    }
    Some(())
}

/// 7667A: does the list under [195A00] hold an object whose +49h word is
/// `id` (compared as 16 bits).
pub fn has_id(m: &Machine, id: u32) -> u32 {
    let mut o = m.r32(m.r32(0x19_5A00) + 0x3F);
    while o != 0 {
        if m.r16(o + 0x49) == id as u16 {
            return 1;
        }
        o = m.r32(o + 0x37);
    }
    0
}

/// 766D1: one of the region's 29 features (the bytes at 18F061 + 50h x
/// region [196268]) at random, as 41h + its index; none 10% of the time
/// or when the region has none.
pub fn region_feature(m: &mut Machine) -> u32 {
    let base = 0x18_F061 + 0x50 * m.r8(0x19_6268) as u32;
    let count = (0..0x1D).filter(|&i| m.r8(base + i) != 0).count() as i32;
    if count == 0 {
        return 0;
    }
    if range(m, 1, 100).unwrap() <= 9 {
        return 0;
    }
    let mut pick = range(m, 0, count - 1).unwrap();
    for i in 0..0x1D {
        if m.r8(base + i) != 0 {
            if pick == 0 {
                return i + 0x41;
            }
            pick -= 1;
        }
    }
    0
}

/// The attack's stealing (1374D) and door or switch (7425E) on click's
/// hooks: what they reach goes to click's own hooks (7CBA1, 7CB4F, 3EC2A,
/// 64589, 69938, 3F09F, the guards 40C87), else by address to
/// `attack_call`; 67270 (is the player infected, for 70370's thieves'
/// invitation) runs ported. They reach nothing else of the attack's hook
/// set.
struct Attack<'a, H>(&'a mut H);

impl<H: ClickHooks> HitHooks for Attack<'_, H> {
    fn disease(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!("no blow")
    }
    fn has_effect(&mut self, _: &mut Machine, _: u32, _: u32) -> u32 {
        unreachable!("no blow")
    }
    fn add_effect(&mut self, _: &mut Machine, _: u32, _: u32, _: u32) {
        unreachable!("no blow")
    }
    fn black_out(&mut self, _: &mut Machine, _: u32) {
        unreachable!("no blow")
    }
}

impl<H: ClickHooks> DamageHooks for Attack<'_, H> {
    fn guards_near(&mut self, _: &mut Machine) -> u32 {
        unreachable!("no damage")
    }
    fn surrender(&mut self, _: &mut Machine, _: u32) -> Option<()> {
        unreachable!("no damage")
    }
    fn open_case(&mut self, _: &mut Machine, _: u32) -> Option<()> {
        unreachable!("no damage")
    }
    fn screen(&mut self, _: &mut Machine, _: u32, _: &[u32]) -> u32 {
        unreachable!("no damage")
    }
    fn faction_event(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!("no damage")
    }
    fn message_id(&mut self, m: &mut Machine, id: u32, flag: u32) {
        self.0.quest_call(m, 0x3_F09F, &[id, flag]);
    }
    fn hurt_effect(&mut self, _: &mut Machine, _: u32) {
        unreachable!("no damage")
    }
    fn player_hurt(&mut self, _: &mut Machine, _: i32) {
        unreachable!("no damage")
    }
    fn transform(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!("no damage")
    }
    fn quest_call(&mut self, _: &mut Machine, _: u32, _: &[u32]) -> u32 {
        unreachable!("no damage")
    }
    fn sound(&mut self, m: &mut Machine, id: u32, obj: u32, vol: u32) {
        self.0.sound(m, id, obj, vol);
    }
    fn message(&mut self, m: &mut Machine, text: u32) {
        self.0.message(m, text);
    }
    fn loot(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!("no damage")
    }
    fn break_item(&mut self, _: &mut Machine, _: u32) -> Option<()> {
        unreachable!("no damage")
    }
    fn infected(&mut self, m: &mut Machine) -> u32 {
        crate::disease::is_werebeast(m) as u32
    }
    fn strike_cast(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!("no blow")
    }
    fn strike_effect(&mut self, _: &mut Machine, _: u32, _: u32, _: u32) {
        unreachable!("no blow")
    }
}

impl<H: ClickHooks> BlowHooks for Attack<'_, H> {
    fn splash(&mut self, _: &mut Machine, _: u32, _: i32, _: u32, _: i32) {
        unreachable!("no blow")
    }
    fn wear(&mut self, _: &mut Machine, _: u32, _: i32) {
        unreachable!("no blow")
    }
}

impl<H: ClickHooks> AttackHooks for Attack<'_, H> {
    /// 287BD by its address (this caller's generator stubs it)
    fn mark_place(&mut self, m: &mut Machine, door: u32, rec: u32) -> Option<()> {
        self.call(m, 0x2_87BD, &[door, rec]);
        Some(())
    }
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            0x7_CB4F => self.0.far(m, args[0]),
            0x3_EC2A => self.0.notice(m, args[0], args[1]),
            0x6_4589 => self.0.lock_sound(m, args[0], args[1]),
            0x4_0C87 => self.0.guards(m, args[0]),
            _ => return self.0.attack_call(m, addr, args),
        }
        0
    }
    fn heading(&mut self, _: &mut Machine, _: u32, _: u32, _: u32, _: u32) -> u32 {
        unreachable!("no swing")
    }
    fn pick(&mut self, _: &mut Machine) -> (u32, u32) {
        unreachable!("no swing")
    }
    fn ahead(&mut self, _: &mut Machine, _: u32, _: u32, _: u32) -> [u32; 3] {
        unreachable!("no swing")
    }
    fn aim(&mut self, _: &mut Machine, _: u32, _: [u32; 3], _: u32) {
        unreachable!("no swing")
    }
    fn stale(&mut self, _: &mut Machine) -> i32 {
        unreachable!("no swing")
    }
}
