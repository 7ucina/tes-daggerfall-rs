//! qcom.c: the quest interpreter (29958) and the small handlers around it.
//!
//! A quest block's section 8 holds its actions, [q+20h] of them, 57h bytes
//! each:
//!   +00 word  type (00..57h; the switch at 299B4)
//!   +02 word  flags: bit 0 done (most types run only once)
//!   +06       five condition slots of 0Fh bytes (slot k at +6+15k):
//!             +0 byte bit 0 negate, +1 dword the task record, +7 dword
//!             -1 'always', -2 'unused' (types 34h/35h), else in use
//!   +51 word  the message shown when the action is marked done (-1 none;
//!             bit 15: a plain message 3F09F)
//!   +53 dword type 54h's last firing time
//! Several types reuse the slots' tails as arguments: +1Ch, +2Bh, +3Ah
//! (slots 1-3's dwords) as numbers, +16h/+25h/+34h/+43h (their task
//! pointers) as records, +20h and +2Fh as objects.
//! A task record: +2 byte nonzero = its state lives in the global table
//! 1952ECh at index +3, else +3 is the state itself.
//!
//! Unported callees (presentation, the 3D world) go through
//! `QcomHooks::call`, by address, with the registers they read.
//! The routines other modules have ported run for real: faction lookup
//! 192EE and reputation event 1B470 (with the membership lookup 70308),
//! the region events 13E17/13F06 (talk.rs), the quest loader 4BDB7
//! (type 8, qinit.rs; its own unported callees through `Loader`),
//! catching disease 65937, curing diseases 8AF3E, the vampire and
//! werebeast cures 6691F/67309, the quest-object helpers 3077F/30854 and
//! the clocks 2C5ED/2C9C2 ported here (a clock's travel time through
//! travel.rs 9CEC4, which asks `terrain`), and qmisc.rs's handlers. Their own unported callees reach `call` by address too
//! (through `Ports`), so one call log covers everything.
//!
//! Kept quirks: types 13h and 14h pass 306FE a 1 or 0 it never reads;
//! 306FE marks the record after the table when no location matches; the
//! ended flag type 6 sets can only matter after the walk (the walk stops).

use crate::disease::{CurseHooks, catch_disease, cure_diseases, cure_vampire, cure_werebeast};
use crate::faction::{FactionHooks, find, rep_event};
use crate::heap::mc_site;
use crate::machine::Machine;
use crate::object::{create_child, delete_tree};
use crate::printf::sprintf_args;
use crate::quest::{CURRENT, record, section};
use crate::random::range;
use crate::talk::{end_event, start_event};

/// Task states kept outside their records, by index.
pub const TASKS: u32 = 0x19_52EC;
pub const CLOCK: u32 = 0x19_5BF4;
const LAST_STARTED: u32 = 0x19_9768;
const MODE: u32 = 0x19_6274;
const REGION: u32 = 0x19_6268;
const REGIONS: u32 = 0x18_F08C;
const FLAGS_DA: u32 = 0x19_40DA;
const PLAYER: u32 = 0x19_5BE0;
/// The player's world position (+07h x, +0Bh z).
const WHERE: u32 = 0x19_5AA4;
const ACTION: usize = 0x57;

/// The item window's view of qcom's hooks (its unported callees by
/// address).
struct Calls<'a, H>(&'a mut H);

impl<H: QcomHooks> crate::building::BuildingHooks for Calls<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.call(m, addr, args)
    }
}

/// 922F6: the item window over `pile` (shop kind `kind`, picture `pic`),
/// run for real (invwin.rs); None where it faults.
fn open_window<H: QcomHooks>(m: &mut Machine, h: &mut H, pile: u32, kind: u32, pic: u32) -> Option<()> {
    crate::invwin::open_over(m, &mut crate::building::ByCall(&mut Calls(h)), pile, kind, pic)
}

pub trait QcomHooks {
    /// An unported routine at `addr` with the given register arguments
    /// (EAX, EDX, EBX, ECX in order); its EAX.
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
    /// 20057: the terrain at world (x, z) (travel time's per-step
    /// question): map.rs's lookup by default (it needs the region tables:
    /// CLIMATE); a test may answer it without logging.
    fn terrain(&mut self, m: &mut Machine, x: u32, z: u32) -> u32 {
        crate::map::terrain_at(m, x, z)
    }
    /// 1DD39: load region `region`'s location table (map.rs), through
    /// `Enter`. Tests whose generator stubs it pass it to `call`.
    fn region_table(&mut self, m: &mut Machine, region: u32) -> Option<()>
    where
        Self: Sized,
    {
        crate::map::load_region(m, &mut Enter(self), region)
    }
    /// 876AD: put the player in `region`, outdoors state `outdoors`,
    /// location `loc`, door `door` (enter.rs), through `Enter`.
    fn relocate(&mut self, m: &mut Machine, region: u32, outdoors: u32, loc: u32, door: u32) -> Option<()>
    where
        Self: Sized,
    {
        crate::enter::relocate(m, &mut Enter(self), region, outdoors, loc, door)
    }
    /// 86794: load dungeon `n` (-1: the world's; arrive.rs), through
    /// `Enter`.
    fn load_dungeon(&mut self, m: &mut Machine, n: u32) -> Option<()>
    where
        Self: Sized,
    {
        crate::arrive::load_dungeon(m, &mut Enter(self), n)
    }
    /// 1EC32: a town's blocks, as `Enter`'s EnterHooks::town_blocks (the
    /// port's townblock.rs by default).
    fn town_blocks(&mut self, m: &mut Machine) -> Option<()>
    where
        Self: Sized,
    {
        crate::arrive::town_blocks(m, &mut Enter(self))
    }
    /// 35D6D: one dungeon block, its record at `rec`, as `Enter`'s
    /// EnterHooks::dungeon_block (the port's dungeonblock.rs by default).
    fn dungeon_block(&mut self, m: &mut Machine, rec: u32) -> Option<()>
    where
        Self: Sized,
    {
        crate::arrive::dungeon_block(m, &mut Enter(self), rec)
    }
}

/// The arrival code's hooks for a `QcomHooks`: its unported callees by
/// address (`call`), the fatal box as 50069, the discovery bits 1DC12
/// (ported, map.rs) and the new region's load 1DF7F by address; leaving
/// the region (86314) runs ported; the block builders 1EC32 and 35D6D
/// through the QcomHooks' own (the ports by default).
pub struct Enter<'a, H: QcomHooks>(pub &'a mut H);

impl<H: QcomHooks> crate::archive::ArchiveHooks for Enter<'_, H> {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.0.call(m, 0x5_0069, &[msg]);
    }
}

impl<H: QcomHooks> crate::map::RegionHooks for Enter<'_, H> {
    fn leave_area(&mut self, m: &mut Machine) {
        crate::enter::leave_region(m, self);
    }
    fn load_region(&mut self, m: &mut Machine, region: u32) {
        self.0.call(m, 0x1_DF7F, &[region]);
    }
}

impl<H: QcomHooks> crate::map::MapHooks for Enter<'_, H> {
    fn save_bits(&mut self, m: &mut Machine, region: u32) {
        crate::map::save_bits(m, self, region);
    }
    fn location_id(&mut self, m: &mut Machine, x: u32, z: u32) -> u32 {
        self.0.call(m, 0xC_2D81, &[x, z])
    }
}

impl<H: QcomHooks> crate::enter::EnterHooks for Enter<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.call(m, addr, args)
    }
    fn town_blocks(&mut self, m: &mut Machine) -> Option<()> {
        self.0.town_blocks(m)
    }
    fn dungeon_block(&mut self, m: &mut Machine, rec: u32) -> Option<()> {
        self.0.dungeon_block(m, rec)
    }
}

/// The ported routines' own unported callees, passed on to `call` by
/// address with the registers the original passes.
struct Ports<'a, H: QcomHooks>(&'a mut H);

impl<H: QcomHooks> FactionHooks for Ports<'_, H> {
    fn rumour(&mut self, m: &mut Machine, a: u32, b: u32, amount: u32, kind: u32, text: u32) -> Option<()> {
        self.0.call(m, 0x1_CF3E, &[a, b, amount, kind, text]);
        Some(())
    }
}

/// Becoming a vampire passes time for real (time.rs); its callees go to
/// `call` by address.
impl<H: QcomHooks> crate::time::TimeHooks for Ports<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.call(m, addr, args)
    }
}

/// A clock's travel time (2FF2C, travel.rs 9CEC4) asks the terrain.
impl<H: QcomHooks> crate::travel::TravelHooks for Ports<'_, H> {
    fn terrain(&mut self, m: &mut Machine, x: u32, z: u32) -> u32 {
        self.0.terrain(m, x, z)
    }
    fn terrain_here(&mut self, m: &mut Machine) {
        self.0.call(m, 0x2_001F, &[]);
    }
}

impl<H: QcomHooks> CurseHooks for Ports<'_, H> {
    fn redraw(&mut self, m: &mut Machine) {
        self.0.call(m, 0x5_8E15, &[]);
    }
    fn message(&mut self, m: &mut Machine, id: u32, flag: u32) {
        self.0.call(m, 0x3_F09F, &[id, flag]);
    }
    fn equip_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.call(m, addr, args)
    }
}

/// The quest loader's (4BDB7, qinit.rs) unported callees, passed on to
/// `call` by address with the registers the original passes (texture
/// 135D00 and its wait 135E39, pictures CDC99, animation 62700, treasure
/// 614FB/45A1D, outfitting 4D195, magic items 60430/6077F, books 5F75B,
/// placing 77960, the error box 50069); the area loaders 87F76/1E3D3/
/// 86397 run for real (area.rs); the stack word 78566 reads as its class
/// index is asked for as a call of 78566 with no arguments.
struct Loader<'a, H: QcomHooks>(&'a mut H);

impl<H: QcomHooks> QcomHooks for Loader<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.call(m, addr, args)
    }
    // a set-up's clocks ask the terrain (travel time): the caller's answer
    fn terrain(&mut self, m: &mut Machine, x: u32, z: u32) -> u32 {
        self.0.terrain(m, x, z)
    }
}

impl<H: QcomHooks> crate::itemgen::ItemHooks for Loader<'_, H> {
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

impl<H: QcomHooks> crate::monster::MonsterHooks for Loader<'_, H> {
    fn outfitted(&mut self, m: &mut Machine, creature: u32) {
        self.0.call(m, 0x4_D195, &[creature]);
    }
}

impl<H: QcomHooks> crate::archive::ArchiveHooks for Loader<'_, H> {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.0.call(m, 0x5_0069, &[msg]);
    }
}

impl<H: QcomHooks> crate::creature::CreatureHooks for Loader<'_, H> {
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

// the area hooks (86397, 1E3D3, 87F76) run the real routines (their
// defaults, area.rs), the error box through ArchiveHooks above
impl<H: QcomHooks> crate::qinit::QinitHooks for Loader<'_, H> {
    fn foe_stale(&mut self, m: &mut Machine) -> u32 {
        self.0.call(m, 0x7_8566, &[])
    }
}

/// 4BCFA, a new game's start quests (quests.rs `load_starts`), with the
/// loader's unported callees passed on to `h.call` as above.
pub fn load_starts(m: &mut Machine, h: &mut impl QcomHooks) -> Option<()> {
    crate::quests::load_starts(m, &mut Loader(h))
}

/// 4BDB7 by address (building.rs's first quest): the quest in file
/// `name` started (qinit.rs `load`), its callees as above.
pub fn load(m: &mut Machine, h: &mut impl QcomHooks, name: u32) -> Option<u32> {
    crate::qinit::load(m, &mut Loader(h), name)
}

/// 3077F: delete quest object `o` (its quest-map marker cleared first when
/// it belongs to the area [196A8C] shows); its partner (+33h) is deleted
/// too when `both`, else unlinked from it.
pub fn delete_quest_object(m: &mut Machine, h: &mut impl QcomHooks, o: u32, both: u32) -> Option<()> {
    // a stray object pointer (an item handed over, its slot reused) faults
    m.guard(|m| delete_quest_object_at(m, h, o, both)).flatten()
}

fn delete_quest_object_at(m: &mut Machine, h: &mut impl QcomHooks, o: u32, both: u32) -> Option<()> {
    if o == 0 {
        return Some(());
    }
    let partner = m.r32(o + 0x33);
    if m.r32(0x19_6A8C) != 0
        && m.r32(o + 0x1F) & 0xFFFF_0000 == m.r32(m.r32(0x19_5AC4) + 0x1F) & 0xFFFF_0000
    {
        let r = h.call(m, 0x4_5E45, &[m.r32(o + 0x1F)]);
        if r != 0 {
            m.w8(r + 3, m.r8(r + 3) & 0xF);
        }
    }
    // a garbage tree faults in the original's walk
    m.guard(|m| delete_tree(m, o)).flatten()?;
    if partner != 0 {
        if both != 0 {
            m.guard(|m| delete_tree(m, partner)).flatten()?;
        } else {
            m.w32(partner + 0x33, 0);
            m.w8(partner + 0x26, 0);
        }
    }
    Some(())
}

/// 30854: give the player a copy of quest item `item`: made (310E1) under
/// a scratch child of the item group's container (by the table at 18822C;
/// [1959DC] when the item's +8Ah word is set), then handed over
/// (inventory::give_item, 97101).
pub fn give_quest_item(m: &mut Machine, item: u32) -> Option<()> {
    let block = item.wrapping_add(0x47);
    let container = if m.r16(block + 0x43) as i16 == -1 {
        let group = m.r8(0x18_822C + m.r16(block + 0x20) as u32) as u32;
        m.r32(0x19_59D8 + 4 * group)
    } else {
        m.r32(0x19_59DC)
    };
    let scratch = create_child(m, container, 0, 0)?;
    let copy = crate::qmisc::twin(m, item, scratch)?;
    delete_tree(m, scratch)?;
    crate::inventory::give_item_checked(m, copy)
}

fn sx(v: u16) -> u32 {
    v as i16 as i32 as u32
}

/// Set a task record's state.
fn set_task(m: &mut Machine, t: u32, v: u8) {
    if m.r8(t + 2) == 0 {
        m.w8(t + 3, v);
    } else {
        let i = m.r8(t + 3) as u32;
        m.w8(TASKS + i, v);
    }
}

/// 2FFA6: does condition slot `k` of action `a` hold?
pub fn cond(m: &Machine, a: u32, k: u32) -> u32 {
    let s = a.wrapping_add((k as u16 as i16 as i32 * 0xF) as u32);
    if m.r32(s + 0xD) == 0xFFFF_FFFF {
        return 1;
    }
    let t = m.r32(s + 7);
    if t == 0 {
        return 0;
    }
    let state = if m.r8(t + 2) != 0 { m.r8(TASKS + m.r8(t + 3) as u32) } else { m.r8(t + 3) };
    if m.r8(s + 6) & 1 != 0 { (state == 0) as u32 } else { state as u32 }
}

/// 31ACA: the message `msg` (its low word) for quest `q`.
pub fn message(m: &mut Machine, h: &mut impl QcomHooks, q: u32, msg: u32) {
    m.w8(0x12_B508, 0x90);
    m.w8(0x19_40D5, m.r8(0x19_40D5) & 0xFE);
    m.w16(0x19_5F2E, 0);
    let w = msg as u16;
    if w as i16 == -1 {
        return;
    }
    if w & 0x8000 != 0 {
        h.call(m, 0x3_F09F, &[sx(w & 0x7FFF), 1]);
    } else if m.r8(FLAGS_DA) & 0x20 != 0 {
        h.call(m, 0x7_DE23, &[sx(w)]);
    } else {
        h.call(m, 0x3_EDF4, &[q, sx(w), 1]);
    }
}

/// 31B47: mark action `a` done, showing its message the first time.
pub fn mark(m: &mut Machine, h: &mut impl QcomHooks, q: u32, a: u32) {
    if m.r16(a + 2) & 1 == 0 {
        m.w8(a + 2, m.r8(a + 2) | 1);
        let msg = sx(m.r16(a + 0x51));
        message(m, h, q, msg);
    }
}

/// 3045F: set the task of `a`'s first slot to `v` (negated with it).
pub fn set_first(m: &mut Machine, a: u32, v: u8) {
    set_slot(m, a, 0, v);
}

/// 304C8: set the task of slot `k` of `a` to `v` (negated with it), unless
/// the slot is 'always'.
pub fn set_slot(m: &mut Machine, a: u32, k: u32, v: u8) {
    let s = a.wrapping_add(k.wrapping_mul(0xF));
    if m.r32(s + 0xD) == 0xFFFF_FFFF {
        return;
    }
    let t = m.r32(s + 7);
    let v = if m.r8(s + 6) & 1 != 0 { v ^ 1 } else { v };
    set_task(m, t, v);
}

/// 303F1: a pending answer (flag 20h at 1940DA) sets the chosen slot's
/// task when no mode is up.
pub fn answer(m: &mut Machine) {
    if m.r8(FLAGS_DA) & 0x20 != 0 && m.r8(MODE) == 0 {
        let a = m.r32(0x19_97A0);
        let t = m.r32(a + m.r8(0x19_6271) as u32 * 0xF + 7);
        set_task(m, t, 1);
        m.w8(FLAGS_DA, m.r8(FLAGS_DA) & 0xDF);
    }
}

/// 303A0: ask the player (the question is slot 3's message).
pub fn ask(m: &mut Machine, h: &mut impl QcomHooks, q: u32, a: u32) {
    m.w8(FLAGS_DA, m.r8(FLAGS_DA) | 0x20);
    m.w32(0x19_97A0, a);
    m.w32(0x19_97A4, q);
    mark(m, h, q, a);
    let msg = m.r32(a + 0x3A);
    message(m, h, q, msg);
    answer(m);
}

/// 306FE: mark the place's location known: the [place+1Bh]-th location
/// whose byte +0Ch isn't FFh (or the record after the table).
pub fn location_known(m: &mut Machine, a: u32) {
    let place = m.r32(a + 0x20);
    let mut n = m.r16(place + 0x1B) as u32;
    let mut rec = m.r32(0x19_6A9C);
    let count = m.r32(0x19_6A28) as i32;
    let mut i = 0i32;
    while i < count {
        if m.r8(rec + 0xC) != 0xFF {
            n = n.wrapping_sub(1);
            if n == 0xFFFF_FFFF {
                break;
            }
        }
        i += 1;
        rec = rec.wrapping_add(0x11);
    }
    if i >= count && m.fix(&crate::fixes::QUEST_MAP_MARK) {
        return;
    }
    m.w8(rec + 7, m.r8(rec + 7) | 0x40);
}

/// 308DE: slot 1's task := the person's faction's reputation (with the
/// player's own standing in its group, for groups below 5) >= [a+3Ah].
pub fn reputation_test(m: &mut Machine, a: u32) {
    if m.r32(a + 0x1C) == 0xFFFF_FFFF {
        return;
    }
    let p = m.r32(a + 0x2F);
    let t = m.r32(a + 0x16);
    if p == 0 {
        return;
    }
    let id = if m.r8(p) == b'A' {
        m.r16(p + 0x19)
    } else {
        let id = m.r16(p + 0x59);
        if id == 0 {
            return;
        }
        id
    };
    let f = find(m, sx(id));
    let mut v = m.r16(f + 0x1D) as i16 as i32;
    let group = m.r8(f + 0x36) as u32;
    if group < 5 {
        v += m.r16(m.r32(PLAYER) + 0x91 + 2 * group) as i16 as i32;
    }
    let ok = (m.r32(a + 0x3A) as i32 <= v) as u8;
    set_task(m, t, ok);
}

/// 30E92: has the person (+2Fh)'s partner object flag 200h? Then slot 1's
/// task is set (unless 'always'); 1 if so.
pub fn partner_flag(m: &mut Machine, a: u32) -> u32 {
    let o = m.r32(m.r32(a + 0x2F) + 0x33);
    if o == 0 || m.r16(o + 0x71) & 0x200 == 0 {
        return 0;
    }
    if m.r32(a + 0x1C) != 0xFFFF_FFFF {
        let t = m.r32(a + 0x16);
        set_task(m, t, 1);
    }
    1
}

/// 317AE: 0 while an action of type 4Ch is pending (flag 2 without 4).
pub fn no_pending(m: &Machine, q: u32) -> u32 {
    let mut a = section(m, q, 8);
    for _ in 0..m.r16(q + 0x20) as i16 as i32 {
        let flags = m.r16(a + 2);
        if m.r16(a) == 0x4C && flags & 2 != 0 && flags & 4 == 0 {
            return 0;
        }
        a = a.wrapping_add(ACTION as u32);
    }
    1
}

/// 2CAB0: clear the section-9 task whose symbol is the clock's.
fn clear_by_symbol(m: &mut Machine, clock: u32) -> Option<()> {
    let q = m.r32(CURRENT);
    let mut n = m.r16(q + 0x22) as i16 as i32 as u32;
    let mut rec = record(m, q, 9, 0);
    while n != 0 {
        if rec as u64 + 8 > crate::machine::MEM_TOP as u64 {
            return None; // a negative count walks off the address space
        }
        if m.r32(rec + 4) == m.r32(clock + 0x1D) {
            set_task(m, rec, 0);
            return Some(());
        }
        rec = rec.wrapping_add(8);
        n = n.wrapping_sub(1);
    }
    Some(())
}

/// 2C4FA: after a pass: clocks flagged 2 clear their task (the flag's bit
/// 80h of byte +2 is dropped), clocks flagged 40h go to 2C5ED.
pub fn clocks(m: &mut Machine, h: &mut impl QcomHooks, q: u32) -> Option<()> {
    let mut c = section(m, q, 6);
    let mut i = 0i32;
    while i < m.r16(q + 0x1C) as i16 as i32 {
        if m.r16(c + 2) & 2 != 0 {
            m.w8(c + 2, m.r8(c + 2) & 0x7F);
            clear_by_symbol(m, c)?;
        }
        if m.r16(c + 2) & 0x40 != 0 {
            m.guard(|m| clock(m, h, q, c, 0)).flatten()?;
        }
        c = c.wrapping_add(0x21);
        i += 1;
    }
    Some(())
}

/// 29958: one pass of quest `q`'s actions. None where the original faults
/// (a zero period for type 54h) or the quest loader of type 8 faults or
/// ends the game (its error box).
pub fn run(m: &mut Machine, h: &mut impl QcomHooks, q: u32) -> Option<()> {
    let mut ended = false;
    m.w32(CURRENT, q);
    let mut a = section(m, q, 8);
    let mut i: i32 = 0;
    while i < m.r16(q + 0x20) as i16 as i32 {
        let ty = m.r16(a);
        let undone = m.r16(a + 2) & 1 == 0;
        // the usual guard: not done yet and its condition holds
        let go = |m: &Machine| undone && cond(m, a, 0) != 0;
        let d = |m: &Machine, o: u32| m.r32(a + o);
        match ty {
            0 => {
                if go(m) {
                    m.guard(|m| crate::qacts::place_action(m, h, a)).flatten()?;
                    mark(m, h, q, a);
                }
            }
            4 => {
                if go(m) {
                    if m.r8(MODE) == 0x10 {
                        h.call(m, 0x7_212B, &[]);
                        m.w8(0x19_626F, 0);
                    }
                    m.w8(q + 0xF, m.r8(q + 0xF) | 2);
                    mark(m, h, q, a);
                    let cur = m.r32(CURRENT);
                    h.call(m, 0x3_EDF4, &[cur, 0x3EC, 1]);
                    m.guard(|m| crate::qmisc::hand_over(m, h, q, a)).flatten()?;
                }
            }
            6 => {
                if cond(m, a, 0) != 0 && no_pending(m, q) != 0 {
                    let last = m.r32(LAST_STARTED);
                    if last == 0 || m.r32(last + 0x3F) == 0 {
                        mark(m, h, q, a);
                        if !ended {
                            let failed = m.r8(q + 0xF) & 2;
                            if failed == 0 && m.r16(q + 2) != 0 {
                                let f = find(m, sx(m.r16(q + 2)));
                                rep_event(m, f, 0xFFFF_FFFE);
                            }
                            let msg = if failed != 0 { 0x3EF } else { 0x3EE };
                            crate::rumour::quest_rumour(m, &mut crate::rumour::ByCall(h), q, msg, 0, 8)?;
                            m.guard(|m| crate::qacts::ending_rumour(m, h, q, failed as u32)).flatten()?;
                            crate::rumour::compact(m, &mut crate::rumour::ByCall(h))?;
                        }
                        h.call(m, 0x4_BCA6, &[q]);
                        ended = true;
                        i = m.r16(q + 0x20) as i16 as i32;
                    }
                }
            }
            7 => {
                if cond(m, a, 0) != 0 {
                    for k in 1..5 {
                        let t = m.r32(a + 15 * k + 7);
                        if t != 0 {
                            if m.r8(t + 2) != 0 {
                                let x = m.r8(t + 3) as u32;
                                m.w8(TASKS + x, 0);
                            } else {
                                m.w8(t + 3, 0);
                            }
                        }
                    }
                    mark(m, h, q, a);
                }
            }
            8 => {
                if go(m) && m.r8(REGION) != 0x1F {
                    mc_site(m, 0x17_07F0, 0x40);
                    let r = range(m, d(m, 0x1C) as i32, d(m, 0x2B) as i32)?;
                    sprintf_args(m, 0x19_11E4, 0x17_07F7, &[r as u32])?;
                    crate::qinit::load(m, &mut Loader(h), 0x19_11E4)?;
                    mark(m, h, q, a);
                }
            }
            0x9 | 0x11 | 0x57 => {
                if cond(m, a, 0) != 0 {
                    // 295BE, 292C5, 29670 (qhelp.rs)
                    match ty {
                        0x9 => m.guard(|m| crate::qhelp::place_some(m, h, a)).flatten()?,
                        0x11 => crate::qhelp::lock(m, a),
                        _ => m.guard(|m| crate::qhelp::place_one(m, h, a)).flatten()?,
                    }
                    mark(m, h, q, a);
                }
            }
            0xA | 0xB => {
                if go(m) {
                    hide(m, q, a, ty == 0xB);
                    mark(m, h, q, a);
                }
            }
            0x1E | 0x22 | 0x23 | 0x27 | 0x2D | 0x2E | 0x2F | 0x30 | 0x44 | 0x45 => {
                if go(m) {
                    // 340F3, 30275, 3009A, 341E7, 4C874, 4C835, 4C8CF,
                    // 4C890, 30F63, 30FEF (qacts.rs)
                    m.guard(|m| match ty {
                        0x1E => crate::qacts::send_or_place(m, h, a),
                        0x22 => {
                            crate::qacts::random_task(m, a);
                            Some(())
                        }
                        0x23 => {
                            crate::qacts::next_task(m, a);
                            Some(())
                        }
                        0x27 => crate::qacts::carry_to(m, q, a),
                        0x2E | 0x30 => {
                            crate::qacts::hide(m, a, ty == 0x30);
                            Some(())
                        }
                        0x44 => crate::qacts::person_flags(m, q, a),
                        0x45 => crate::qacts::cast_on_people(m, h, a),
                        _ => Some(()),
                    })
                    .flatten()?;
                    mark(m, h, q, a);
                }
            }
            0xC => {
                if go(m) {
                    m.guard(|m| clock_switch(m, h, q, a, 0x40)).flatten()?;
                    mark(m, h, q, a);
                }
            }
            0xD => {
                if cond(m, a, 0) != 0 {
                    m.guard(|m| clock_switch(m, h, q, a, 0)).flatten()?;
                    mark(m, h, q, a);
                }
            }
            0x10 | 0x1F => {
                let t = m.r32(CLOCK);
                let (lo, hi) = (d(m, 0x1C) as i32, d(m, 0x2B) as i32);
                let v = if ty == 0x10 { (t / 1440) as i32 } else { (t % 1440) as i32 };
                let inside = !(v < lo || v > hi);
                let set = if ty == 0x1F && lo >= hi { !inside } else { inside };
                set_first(m, a, set as u8);
            }
            0x13 | 0x14 => {
                if go(m) {
                    location_known(m, a);
                    mark(m, h, q, a);
                }
            }
            0x16 | 0x21 => {
                if go(m) {
                    let at = d(m, 0x25);
                    m.guard(|m| crate::qacts::place_creature(m, h, a, at)).flatten()?;
                    mark(m, h, q, a);
                }
            }
            0x17 => {
                if go(m) {
                    h.call(m, 0x6_AED1, &[m.r8(q) as u32, d(m, 0x1C), d(m, 0x2B)]);
                    mark(m, h, q, a);
                }
            }
            0x18 => {
                if go(m) {
                    h.call(m, 0x6_B072, &[m.r8(q) as u32, d(m, 0x1C)]);
                    mark(m, h, q, a);
                }
            }
            0x19 => {
                if cond(m, a, 0) != 0 && countdown(m, a) != 0 {
                    mark(m, h, q, a);
                }
            }
            0x2B => {
                if cond(m, a, 0) != 0 && m.guard(|m| crate::qhelp::same_building(m, q, a)).flatten()? != 0 {
                    mark(m, h, q, a);
                }
            }
            0x1A => {
                if go(m) {
                    let item = d(m, 0x20);
                    m.guard(|m| give_quest_item(m, item)).flatten()?;
                    mark(m, h, q, a);
                }
            }
            0x1B => {
                if go(m) {
                    let (region, id) = (d(m, 0x2B), d(m, 0x3A));
                    crate::qacts::reveal(m, h, region, id);
                    mark(m, h, q, a);
                }
            }
            0x1D => {
                if go(m) {
                    ask(m, h, q, a);
                }
            }
            0x24 | 0x36 => {
                if go(m) {
                    if ty == 0x24 {
                        mark(m, h, q, a);
                        if d(m, 0x20) != 0 {
                            let o = d(m, 0x20);
                            delete_quest_object(m, h, o, 1)?;
                        }
                    } else {
                        let o = d(m, 0x20);
                        delete_quest_object(m, h, o, 0)?;
                    }
                    let r = d(m, 0x16);
                    m.w32(r + 0xB, 0);
                    if ty == 0x36 {
                        mark(m, h, q, a);
                    }
                }
            }
            0x25 => {
                if cond(m, a, 0) != 0 {
                    reputation_test(m, a);
                    mark(m, h, q, a);
                }
            }
            0x2A => {
                if go(m) && range(m, 1, 100)? < d(m, 0x1C) as i32 {
                    let reg = m.r8(REGION) as u32;
                    let (first, second) = (d(m, 0x2B), d(m, 0x3A));
                    if second == 0x8000 {
                        start_event(m, reg, first)?;
                    } else if first == second {
                        end_event(m, reg, first);
                    } else {
                        end_event(m, reg, first);
                        start_event(m, reg, second)?;
                    }
                    mark(m, h, q, a);
                }
            }
            0x2C => {
                if go(m) {
                    let o = d(m, 0x20);
                    delete_quest_object(m, h, o, 1)?;
                    let r = d(m, 0x16);
                    m.w32(r + 0xC, 0);
                    mark(m, h, q, a);
                }
            }
            0x31 => {
                if go(m) {
                    let (x, y) = (m.r32(0x19_5AA0), m.r32(PLAYER));
                    cure_diseases(m, &mut Ports(h), x, y)?;
                    mark(m, h, q, a);
                }
            }
            0x32 => {
                if go(m) {
                    mc_site(m, 0x17_07F0, 0x166);
                    sprintf_args(m, 0x19_03A4, 0x17_0801, &[d(m, 0x1C)])?;
                    while m.r8(0x12_AC00) != 0 {
                        h.call(m, 0x12_B136, &[]);
                    }
                    let path = h.call(m, 0x6_D13E, &[0x19_03A4]);
                    h.call(m, 0xC_1500, &[path, 0, 0, 1]);
                    // the screen cleared (A0040: memset of A0000h)
                    h.call(m, 0xA_0040, &[0xA_0000, 0, 0xFA00]);
                    h.call(m, 0x4_FF2E, &[]);
                    m.w32(0x19_5D48, 10000);
                    m.w8(0x19_629B, 0);
                    mark(m, h, q, a);
                }
            }
            0x33 => {
                if cond(m, a, 0) != 0 {
                    mark(m, h, q, a);
                }
            }
            0x34 | 0x35 => {
                let all = ty == 0x34;
                let mut v = all;
                for k in 1..5u32 {
                    if m.r32(a + 15 * k + 0xD) == 0xFFFF_FFFE {
                        continue;
                    }
                    let c = cond(m, a, k) != 0;
                    if all && !c {
                        v = false;
                        break;
                    }
                    if !all && c {
                        v = true;
                        break;
                    }
                }
                if !all || v {
                    set_first(m, a, v as u8);
                }
            }
            0x37 | 0x3F => {
                if go(m) {
                    let o = d(m, 0x20);
                    if o != 0 {
                        let set = m.r8(0x18_41E3 + m.r8(REGION) as u32) as u32;
                        // a stray item pointer faults
                        m.guard(|m| {
                            if ty == 0x37 {
                                let flag = (m.r16(o + 0x15) & 4) as u32;
                                let id = m.r32(o + 0x1F);
                                crate::qmisc::item_icon(m, o, set, flag, id)
                            } else {
                                let n = m.r16(o + 0x1D) as u32;
                                crate::qmisc::item_icon(m, o, set, 0, n)
                            }
                        })
                        .flatten()?;
                    }
                    mark(m, h, q, a);
                }
            }
            0x38 | 0x40 => {
                if go(m) {
                    let o = d(m, 0x20);
                    if o != 0 {
                        let id = m.r32(o + 0x1F);
                        crate::quest::item_slot_free(m, id);
                    }
                    mark(m, h, q, a);
                }
            }
            0x39 => {
                if go(m) && partner_flag(m, a) != 0 {
                    mark(m, h, q, a);
                }
            }
            0x3A | 0x3B => {
                if go(m) {
                    if ty == 0x3A {
                        cure_vampire(m, &mut Ports(h))?;
                    } else {
                        cure_werebeast(m, &mut Ports(h))?;
                    }
                    mark(m, h, q, a);
                }
            }
            0x3C => {
                if cond(m, a, 0) != 0 {
                    let who = m.r32(0x19_5AA4);
                    h.call(m, 0x6_9938, &[d(m, 0x1C), who, 0x6E]);
                    mark(m, h, q, a);
                }
            }
            0x3D => {
                if go(m) {
                    let o = d(m, 0x20);
                    let id = if o != 0 && m.r8(o) == b'A' {
                        Some(m.r16(o + 0x19))
                    } else if o != 0 && m.r16(o + 0x59) != 0 {
                        Some(m.r16(o + 0x59))
                    } else {
                        None
                    };
                    if let Some(id) = id {
                        let f = find(m, sx(id));
                        let delta = d(m, 0x2B);
                        rep_event(m, f, delta);
                    }
                    mark(m, h, q, a);
                }
            }
            0x3E => {
                if go(m) {
                    let r = if d(m, 0x1C) == 0x8000 { m.r8(REGION) as u32 } else { d(m, 0x1C) };
                    let v = m.r8(a + 0x2B);
                    m.w8(REGIONS.wrapping_add(r.wrapping_mul(0x50)), v);
                    mark(m, h, q, a);
                }
            }
            0x41 => {
                if go(m) {
                    let at = REGIONS + 2 + m.r8(REGION) as u32 * 0x50;
                    let mut v = m.r16(at).wrapping_add(m.r16(a + 0x1C));
                    m.w16(at, v);
                    if v as i16 > 100 {
                        v = 100;
                        m.w16(at, v);
                    }
                    if (v as i16) < -100 {
                        m.w16(at, (-100i16) as u16);
                    }
                    mark(m, h, q, a);
                }
            }
            0x42 => {
                if go(m) {
                    let v = m.r16(a + 0x1C);
                    m.w16(q + 4, v);
                    mark(m, h, q, a);
                }
            }
            0x43 => {
                if undone {
                    // the flag numbers are not checked: a wild one faults
                    m.guard(|m| standing(m, q, a))?;
                }
            }
            0x46 => {
                if go(m) && m.guard(|m| crate::qhelp::all_carried(m, q, a)).flatten()? != 0 {
                    mark(m, h, q, a);
                }
            }
            0x48 => {
                if go(m) {
                    let who = m.r32(0x19_5AA0);
                    let which = d(m, 0x1C);
                    catch_disease(m, who, 0, which, 1)?;
                    mark(m, h, q, a);
                }
            }
            0x4A => {
                if undone {
                    let p = m.r32(0x19_5AA4);
                    let (x, z) = (m.r32(p + 7), m.r32(p + 0xF));
                    if h.call(m, 0x8_661C, &[x, z]) != 0 {
                        let v = m.r8(m.r32(0x19_5BDC) + 0x22) as i32;
                        if v >= d(m, 0x1C) as i32 && v <= d(m, 0x2B) as i32 {
                            set_first(m, a, 1);
                            mark(m, h, q, a);
                        }
                    }
                }
            }
            0x4B => {
                if cond(m, a, 0) != 0 {
                    for (g, o) in [(0x19_5984, 0x16), (0x19_5988, 0x25), (0x19_598C, 0x34), (0x19_5990, 0x43)] {
                        let v = d(m, o);
                        m.w32(g, v);
                    }
                }
            }
            0x4C => {
                if go(m) {
                    if m.r8(MODE) == 0x13 {
                        h.call(m, 0x9_B2E2, &[100]);
                        m.guard(|m| crate::qmisc::pickpocket(m, h, q, a, 1)).flatten()?;
                    } else {
                        m.guard(|m| crate::qmisc::pickpocket(m, h, q, a, 0)).flatten()?;
                    }
                }
            }
            0x4D => {
                let lvl = m.r8(m.r32(PLAYER) + 0x81) as i32;
                set_slot(m, a, 0, (lvl >= d(m, 0x1C) as i32) as u8);
            }
            0x4F => {
                if cond(m, a, 0) == 0 && m.r8(0x19_6298) != 0 {
                    m.w8(0x19_6298, 0);
                    let f = find(m, sx(m.r16(a + 0x1C)));
                    if m.r16(f + 0x1D) as i16 as i32 >= d(m, 0x2B) as i32 {
                        set_slot(m, a, 0, 1);
                    }
                }
            }
            0x50 => {
                if cond(m, a, 0) != 0 {
                    let msg = sx(m.r16(a + 0x51));
                    message(m, h, q, msg);
                }
            }
            0x51 => {
                if go(m) {
                    for (o, off) in [(0x16, 2), (0x25, 3)] {
                        let r = d(m, o);
                        if r != 0 {
                            m.w8(r + off, m.r8(r + off) | 0x40);
                        }
                    }
                }
            }
            0x52 => {
                // slot 1's task pointer is not checked: a bad one faults
                let r = d(m, 0x16);
                let on = cond(m, a, 0) != 0;
                m.guard(|m| {
                    let at = r.wrapping_add(3);
                    m.w8(at, if on { m.r8(at) | 0x20 } else { m.r8(at) & 0xDF });
                })?;
            }
            0x53 => {
                if go(m) {
                    m.guard(|m| crate::qmisc::move_to_place(m, h, a)).flatten()?;
                }
            }
            0x54 => {
                if cond(m, a, 0) != 0 {
                    let t = m.r32(CLOCK);
                    if t != d(m, 0x53) {
                        // a period of 0 divides by zero: the divide-error
                        // handler leaves remainder 0, so it fires every minute
                        let period = d(m, 0x2B);
                        if crate::random::urem0(t, period) == 0 && range(m, 1, 100)? <= d(m, 0x3A) as i32 {
                            m.w32(a + 0x53, t);
                            let who = m.r32(0x19_5AA4);
                            h.call(m, 0x6_9938, &[d(m, 0x1C), who, 0x6E]);
                            mark(m, h, q, a);
                        }
                    }
                }
            }
            0x55 | 0x56 => {
                if go(m) {
                    let o = d(m, 0x20);
                    if o != 0 {
                        let f = find(m, sx(m.r16(o + 0x19)));
                        let b = m.r8(f + 0x26);
                        m.w8(f + 0x26, if ty == 0x55 { b | 2 } else { b & 0xFD });
                    }
                    mark(m, h, q, a);
                }
            }
            _ => {}
        }
        i += 1;
        a = a.wrapping_add(ACTION as u32);
    }
    for g in [0x19_5990, 0x19_598C, 0x19_5988, 0x19_5984] {
        m.w32(g, 0);
    }
    if !ended {
        clocks(m, h, q)?;
    }
    let last = m.r32(LAST_STARTED);
    if last != 0 && m.r32(last + 0x3F) != 0 && m.r8(MODE) != 4 {
        open_window(m, h, last, 0, 6)?;
    }
    Some(())
}

/// 2CB34: start (with bit 40h) or stop the clock [a+1Ch]; starting a
/// stopped one runs 2C5ED first.
pub fn clock_switch(m: &mut Machine, h: &mut impl QcomHooks, q: u32, a: u32, on: u32) -> Option<()> {
    let c = record(m, q, 6, sx(m.r16(a + 0x1C)));
    if on & 0x40 == 0 {
        m.w8(c + 2, m.r8(c + 2) & 0xBF);
    } else if m.r16(c + 2) & 0x40 == 0 {
        clock(m, h, q, c, 1)?;
        m.w8(c + 2, m.r8(c + 2) | 0x40);
    }
    Some(())
}

/// 2C96B: a clock's target, by the record number `index` (a short): the
/// object of place record `index` (section 3, its +0Ch) when `place` (a
/// word) is set, else of person record `index` (section 4, its +10h).
fn clock_target(m: &Machine, q: u32, index: u32, place: u32) -> u32 {
    if place as u16 == 0 {
        m.r32(record(m, q, 4, sx(index as u16)).wrapping_add(0x10))
    } else {
        m.r32(record(m, q, 3, sx(index as u16)).wrapping_add(0xC))
    }
}

/// 2FF2C: minutes of travel from `from` (0: the player's position
/// [195AA4]) to `to` (their +07h/+0Bh world x and z), plus 0B40h.
fn trip(m: &mut Machine, h: &mut impl QcomHooks, from: u32, to: u32) -> Option<u32> {
    let f = if from == 0 { m.r32(WHERE) } else { from };
    let (x0, z0) = (m.r32(f.wrapping_add(7)), m.r32(f.wrapping_add(0xB)));
    let (x1, z1) = (m.r32(to.wrapping_add(7)), m.r32(to.wrapping_add(0xB)));
    let t = crate::travel::travel_time(m, &mut Ports(h), x0, z0, x1, z1, 0)?;
    Some(t.wrapping_add(0xB40))
}

/// Whether object `p`'s +23h byte is one of the five at 17A13Ch (its
/// clock gets 2760h more minutes).
fn far(m: &Machine, p: u32) -> bool {
    crate::character::memchr(m, 0x17_A13C, m.r8(p.wrapping_add(0x23)), 5) != 0
}

/// 2C5ED: clock `c` (21h bytes) of quest `q`. With `start` (a word) set,
/// it starts: unless +2 has bit 400h its targets (+15h, +19h; kinds 2-5
/// at +4) turn from record numbers into objects (2C96B; the place bits
/// 100h/200h) and +3 gets bit 4; +0Dh takes the clock [195BF4]; the
/// length +11h is rolled between +5 and +9 (kind 0), taken from +5 (1),
/// or the travel time to the targets in minutes ×1.5 (2-5; 2760h more for
/// each target listed far), doubled by bit 10h. Word [178A0E] is 219h
/// meanwhile. Without `start`: a clock past its length runs out (2C9C2).
/// None where the travel or the walk faults.
pub fn clock(m: &mut Machine, h: &mut impl QcomHooks, q: u32, c: u32, start: u32) -> Option<()> {
    let saved = m.r16(0x17_8A0E);
    if start as u16 == 0 {
        if m.r32(CLOCK).wrapping_sub(m.r32(c + 0xD)) > m.r32(c + 0x11) {
            expire(m, h, q, c)?;
        }
        return Some(());
    }
    m.w16(0x17_8A0E, 0x219);
    if m.r16(c + 2) & 0x400 == 0 {
        m.w8(c + 3, m.r8(c + 3) | 4);
        match m.r8(c + 4).wrapping_sub(2) {
            0 | 2 => {
                let t = clock_target(m, q, m.r32(c + 0x15), (m.r16(c + 2) & 0x100) as u32);
                m.w32(c + 0x15, t);
                m.w32(c + 0x19, 0);
            }
            1 | 3 => {
                let t = clock_target(m, q, m.r32(c + 0x15), (m.r16(c + 2) & 0x100) as u32);
                m.w32(c + 0x15, t);
                let t = clock_target(m, q, m.r32(c + 0x19), (m.r16(c + 2) & 0x200) as u32);
                m.w32(c + 0x19, t);
            }
            _ => {
                m.w32(c + 0x19, 0);
                m.w32(c + 0x15, m.r32(c + 0x19));
            }
        }
    }
    m.w32(c + 0xD, m.r32(CLOCK));
    let (a, b) = (m.r32(c + 0x15), m.r32(c + 0x19));
    match m.r8(c + 4) {
        0 => {
            let v = range(m, m.r32(c + 5) as i32, m.r32(c + 9) as i32)?;
            m.w32(c + 0x11, v as u32);
        }
        1 => m.w32(c + 0x11, m.r32(c + 5)),
        2 | 4 => {
            let t = trip(m, h, 0, a)?;
            m.w32(c + 0x11, t.wrapping_mul(0x180) >> 8);
            if far(m, a) {
                m.w32(c + 0x11, m.r32(c + 0x11).wrapping_add(0x2760));
            }
        }
        3 => {
            let t = trip(m, h, a, b)?;
            m.w32(c + 0x11, t.wrapping_mul(0x180) >> 8);
            if far(m, a) || far(m, b) {
                m.w32(c + 0x11, m.r32(c + 0x11).wrapping_add(0x2760));
            }
        }
        5 => {
            let t = trip(m, h, 0, a)?;
            m.w32(c + 0x11, t.wrapping_mul(0x180) >> 8);
            let t = trip(m, h, a, b)?;
            m.w32(c + 0x11, m.r32(c + 0x11).wrapping_add(t.wrapping_mul(0x180) >> 8));
            if far(m, a) {
                m.w32(c + 0x11, m.r32(c + 0x11).wrapping_add(0x2760));
            }
            if far(m, b) {
                m.w32(c + 0x11, m.r32(c + 0x11).wrapping_add(0x2760));
            }
        }
        _ => {}
    }
    if m.r16(c + 2) & 0x10 != 0 {
        m.w32(c + 0x11, m.r32(c + 0x11) << 1);
    }
    m.w16(0x17_8A0E, saved);
    Some(())
}

/// 2C9C2: clock `c` has run out. Its flag (bit 80h of +2) is set (bits
/// 0-1) or toggled (bit 2); a repeating clock (bit 8) starts again
/// (2C5ED), any other stops (bit 40h cleared); the section-9 task of its
/// symbol (+1Dh) takes the flag.
fn expire(m: &mut Machine, h: &mut impl QcomHooks, q: u32, c: u32) -> Option<()> {
    let f = m.r16(c + 2);
    if f & 3 != 0 {
        m.w8(c + 2, m.r8(c + 2) | 0x80);
    } else if f & 4 != 0 {
        m.w8(c + 2, m.r8(c + 2) ^ 0x80);
    }
    if m.r16(c + 2) & 8 != 0 {
        clock(m, h, q, c, 1)?;
    } else {
        m.w8(c + 2, m.r8(c + 2) & 0xBF);
    }
    let mut n = m.r16(q + 0x22) as i16 as i32 as u32;
    let mut rec = record(m, q, 9, 0);
    while n != 0 {
        if rec as u64 + 8 > crate::machine::MEM_TOP as u64 {
            return None; // a negative count walks off the address space
        }
        if m.r32(rec + 4) == m.r32(c + 0x1D) {
            let flag = (m.r16(c + 2) & 0x80) as u8;
            set_task(m, rec, flag);
            break;
        }
        rec = rec.wrapping_add(8);
        n = n.wrapping_sub(1);
    }
    Some(())
}

/// 2C589: start every clock of the current quest [199764].
pub fn start_clocks(m: &mut Machine, h: &mut impl QcomHooks) -> Option<()> {
    let mut c = section(m, m.r32(CURRENT), 6);
    let mut i = 0i32;
    while i < m.r16(m.r32(CURRENT) + 0x1C) as i16 as i32 {
        let q = m.r32(CURRENT);
        clock(m, h, q, c, 1)?;
        c = c.wrapping_add(0x21);
        i += 1;
    }
    Some(())
}

/// 2CC40: while slot 1's task is clear, count [a+2Bh] down; at 0 the task
/// is set (unless 'always'): 1.
pub fn countdown(m: &mut Machine, a: u32) -> u32 {
    let t = m.r32(a + 0x16);
    let state = if m.r8(t + 2) != 0 { m.r8(TASKS + m.r8(t + 3) as u32) } else { m.r8(t + 3) };
    if state != 0 {
        return 0;
    }
    if m.r32(a + 0x2B) != 0 {
        m.w32(a + 0x2B, m.r32(a + 0x2B).wrapping_sub(1));
    }
    if m.r32(a + 0x2B) != 0 {
        return 0;
    }
    if m.r32(a + 0x1C) != 0xFFFF_FFFF {
        set_task(m, t, 1);
    }
    1
}

/// 2CD0C (hide) / 2CDD5 (show): bit 80h of the person [a+1Ch] (byte +2),
/// the place [a+2Bh] (byte +3) and the item [a+3Ah] (byte +2), for the
/// slots 1-3 that aren't 'always'.
pub fn hide(m: &mut Machine, q: u32, a: u32, on: bool) {
    for (k, kind, at) in [(1u32, 4u32, 2u32), (2, 3, 3), (3, 0, 2)] {
        if m.r32(a + 15 * k + 0xD) == 0xFFFF_FFFF {
            continue;
        }
        let r = record(m, q, kind, sx(m.r16(a + 15 * k + 0xD)));
        let b = m.r8(r + at);
        m.w8(r + at, if on { b | 0x80 } else { b & 0x7F });
    }
}

/// Type 43h: the quest's standing word (q+4) from the global flags: none
/// of the eight at [a+0Dh] set, or none of the ten at [a+1Ch]: it becomes
/// [a+3Ah]; else [a+3Ah] is added (after a faction lookup by the tenth's
/// table, whose answer goes unused).
fn standing(m: &mut Machine, q: u32, a: u32) {
    let first = TASKS.wrapping_add(m.r32(a + 0xD));
    if (0..8).all(|i| m.r8(first + i) == 0) {
        let v = m.r16(a + 0x3A);
        m.w16(q + 4, v);
        return;
    }
    let second = TASKS.wrapping_add(m.r32(a + 0x1C));
    let Some(j) = (0..10).find(|&j| m.r8(second + j) != 0) else {
        let v = m.r16(a + 0x3A);
        m.w16(q + 4, v);
        return;
    };
    if j != 9 {
        let id = sx(m.r16(0x17_A120 + 2 * j));
        find(m, id);
    }
    let v = m.r16(q + 4).wrapping_add(m.r16(a + 0x3A));
    m.w16(q + 4, v);
}
