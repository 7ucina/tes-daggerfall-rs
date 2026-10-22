//! quests.c's event side: delivering game events to the running quests,
//! ending a quest, quest ids, and the quest-file name list.
//!
//! Running quests are kind-0Eh children of the quest root [195A00]; each
//! one's block (+47h) is its QBN, whose first word is the quest's number
//! (1..255). Game objects carry the number of the quest they belong to in
//! byte +26h.
//!
//! An event is delivered by 4BBD8 (to the quest owning the object) or by
//! 4BC43 (to every quest): the event kind goes to [1997AC], the objects to
//! [199778] (the one the event is about) and [199774] (the other party),
//! then 2B26B walks the quest's section-8 actions of that kind and, where
//! an action's condition holds, sets its tasks and marks it done.
//!
//! Not ported here: picking a quest file (4C274, findfirst over QUESTS/
//! with the guild's letters, and 4C242's loader 4BDB7), and relinking quest
//! objects after a load (4C526/4C588/4C759).

use crate::cstring::{memset_at, stricmp, strcpy_at, strlen};
use crate::machine::Machine;
use crate::object::{delete_tree, post_order};
use crate::qcom::{QcomHooks, cond, mark, set_first, set_slot};
use crate::quest::section;

/// The quest root: running quests are its kind-0Eh children.
pub const QUEST_ROOT: u32 = 0x19_5A00;
/// The last quest block 4BB64 found.
pub const FOUND: u32 = 0x19_9780;
/// The event being delivered: kind, the object it is about, the other one.
pub const EVENT_KIND: u32 = 0x19_97AC;
pub const EVENT_OBJ: u32 = 0x19_9778;
pub const EVENT_OTHER: u32 = 0x19_9774;
/// The current quest's block, and the number 4BCA6 last ended.
pub const CURRENT: u32 = 0x19_9764;
pub const ENDED: u32 = 0x19_9784;
pub const RUNNING_FLAG: u32 = 0x19_976C;
const PLAYER_OBJ: u32 = 0x19_5AA0;
const PLAYER_SHADOW: u32 = 0x19_5AA4;
const PLAYER: u32 = 0x19_5BE0;
const WORLD: u32 = 0x19_5AC4;
const QUEST_MAPS: u32 = 0x19_59A8;
const WALK_QUEST: u32 = 0x19_0CE4;
const MARKERS_ON: u32 = 0x19_6A8C;
/// The scratch buffer quest ids and quest-file names are listed in.
const SCRATCH: u32 = 0x19_5C44;
const QUESTS_C: u32 = 0x17_4F47;
const NO_ID: u32 = 0x17_4F8F;
const ACTION: u32 = 0x57;

/// 4BB64: the block of running quest `id`, or 0; a find is also kept in
/// [199780] (a miss leaves it).
pub fn find(m: &mut Machine, id: u32) -> u32 {
    let mut o = m.r32(m.r32(QUEST_ROOT) + 0x3F);
    while o != 0 {
        if m.r8(o) == 0x0E && m.r16(o + 0x47) as i16 as i32 as u32 == id {
            m.w32(FOUND, o + 0x47);
            return o + 0x47;
        }
        o = m.r32(o + 0x37);
    }
    0
}

/// 298F3: take `o` out of every equipment slot of the player.
pub fn unequip_everywhere(m: &mut Machine, o: u32) {
    let p = m.r32(PLAYER);
    for i in 0..0x1B {
        if m.r32(p + 0x16F + 4 * i) == o {
            m.w32(p + 0x16F + 4 * i, 0);
        }
    }
}

/// 29324 (event 1, an item handed over): the action's quest item, carried
/// by the player, given to the right person (the person resource `A`
/// itself, or its world object) is consumed.
fn handed_over(m: &mut Machine, a: u32) -> Option<bool> {
    let res = m.r32(a + 0x20);
    if res == 0 || m.r32(res + 0x33) == 0 {
        return Some(false);
    }
    let mut c = m.r32(res + 0x33);
    let player = m.r32(PLAYER_OBJ);
    while c != 0 && c != player {
        c = m.r32(c + 0x43);
    }
    if c != player {
        return Some(false);
    }
    let who = m.r32(a + 0x2F);
    let other = m.r32(EVENT_OTHER);
    let named = m.r8(who) == 0x41 && m.r16(other + 0x47) == m.r16(who + 0x19);
    if !named && m.r32(other + 0x33) != who {
        return Some(false);
    }
    set_first(m, a, 1);
    let item = m.r32(res + 0x33);
    unequip_everywhere(m, item);
    delete_tree(m, item)?;
    m.w32(res + 0x33, 0);
    m.w32(a + 0x20, 0);
    Some(true)
}

/// 294E5 (event 2): a counted event: one more of the resource's kind;
/// fires on reaching the count.
fn counted(m: &mut Machine, a: u32) -> bool {
    let t = m.r32(a + 0x16);
    let obj = m.r32(EVENT_OBJ);
    if m.r16(m.r32(a + 0x20) + 0x1D) != m.r16(obj + 0x1D) {
        return false;
    }
    let want = m.r16(a + 0x2B) as i16;
    if (m.r8(t + 5) as i16) >= want {
        return false;
    }
    m.w8(t + 5, m.r8(t + 5).wrapping_add(1));
    if m.r8(t + 5) as u16 != want as u16 {
        return false;
    }
    set_first(m, a, 1);
    true
}

/// 29441 (event 3): the event's object is the action's resource object.
fn is_resource(m: &mut Machine, a: u32) -> bool {
    let hit = m.r32(m.r32(EVENT_OBJ) + 0x33) == m.r32(a + 0x20);
    if hit {
        set_first(m, a, 1);
    }
    hit
}

/// The first ancestor of `c` (itself included) that is a kind-2Bh object
/// with flag 1, or where the walk ran out.
fn flagged_place(m: &Machine, mut c: u32) -> u32 {
    while c != 0 && !(m.r8(c) == 0x2B && m.r16(c + 0x15) & 1 != 0) {
        c = m.r32(c + 0x43);
    }
    c
}

/// 28FAD (event 5): the resource's object and the player are in the same
/// flagged place, and the event is about the action's resource.
fn same_place(m: &mut Machine, a: u32) -> bool {
    let res = m.r32(a + 0x2F);
    if m.r32(res + 0x33) == 0 {
        return false;
    }
    let c = flagged_place(m, m.r32(res + 0x33));
    if m.r8(c) != 0x2B {
        return false;
    }
    let p = flagged_place(m, m.r32(m.r32(PLAYER_SHADOW) + 0x43));
    if m.r8(p) != 0x2B {
        return false;
    }
    if m.r32(m.r32(EVENT_OBJ) + 0x33) != m.r32(a + 0x20) || c != p {
        return false;
    }
    set_first(m, a, 1);
    true
}

/// 29490 (event 15h): the resource and the event's object share +1Dh.
fn same_tag(m: &mut Machine, a: u32) -> bool {
    let hit = m.r16(m.r32(a + 0x20) + 0x1D) == m.r16(m.r32(EVENT_OBJ) + 0x1D);
    if hit {
        set_first(m, a, 1);
    }
    hit
}

/// 29738 (event 1Ch): the person resource `A` itself, or the resource's
/// object while the action's first slot is not 'always'.
fn met(m: &mut Machine, a: u32) -> bool {
    let res = m.r32(a + 0x20);
    let obj = m.r32(EVENT_OBJ);
    let named = m.r8(res) == 0x41 && m.r16(res + 0x19) == m.r16(obj + 0x47);
    let own = m.r32(obj + 0x33) == res && m.r32(a + 0xD) != 0xFFFF_FFFF;
    if named || own {
        set_first(m, a, 1);
        return true;
    }
    false
}

/// 2B26B: deliver the current event to quest block `q`. Returns whether an
/// action fired (0 when the last one that ends the delivery carries flag
/// 2000h).
pub fn deliver(m: &mut Machine, h: &mut impl QcomHooks, q: u32) -> Option<u32> {
    let mut a = section(m, q, 8);
    let (mut fired, mut ended, mut last) = (0, false, 0);
    let kind = m.r16(EVENT_KIND);
    let mut i = 0i32;
    while i < m.r16(q + 0x20) as i16 as i32 {
        if m.faulted() {
            return None;
        }
        if m.r16(a) == kind {
            match kind {
                0x47 => {
                    // a payment: the player hands over the price
                    if m.r16(a + 2) & 1 == 0 && m.r32(m.r32(EVENT_OBJ) + 0x33) == m.r32(a + 0x3E) {
                        let p = m.r32(PLAYER);
                        let price = m.r32(a + 0x2B);
                        if m.r32(p + 0x85) < price {
                            set_slot(m, a, 0, 0);
                            set_slot(m, a, 1, 1);
                        } else {
                            m.w32(p + 0x85, m.r32(p + 0x85).wrapping_sub(price));
                            set_slot(m, a, 0, 1);
                            set_slot(m, a, 1, 0);
                            m.w8(a + 2, m.r8(a + 2) | 1);
                            mark(m, h, q, a);
                            fired = 1;
                            ended = true;
                            last = m.r32(a + 0x34);
                        }
                    }
                }
                0x1C => {
                    if met(m, a) {
                        mark(m, h, q, a);
                        fired = 1;
                        ended = true;
                        last = m.r32(a + 0x16);
                    }
                }
                3 => {
                    if is_resource(m, a) {
                        mark(m, h, q, a);
                    }
                }
                5 => {
                    if same_place(m, a) {
                        mark(m, h, q, a);
                    }
                }
                1 => {
                    if handed_over(m, a)? {
                        mark(m, h, q, a);
                        fired = 1;
                        ended = true;
                        last = m.r32(a + 0x25);
                    }
                }
                2 => {
                    if counted(m, a) {
                        mark(m, h, q, a);
                    }
                }
                0x15 => {
                    if same_tag(m, a) {
                        mark(m, h, q, a);
                    }
                }
                0x49 => {
                    if m.r16(a + 2) & 1 == 0
                        && cond(m, a, 0) != 0
                        && m.r8(m.r32(EVENT_OBJ) + 0x90) as u32 == m.r32(a + 0x2B)
                    {
                        set_slot(m, a, 1, 1);
                        m.w8(a + 2, m.r8(a + 2) | 1);
                    }
                }
                0x4E => {
                    if m.r16(m.r32(EVENT_OBJ) + 0x47) as u32 == m.r32(a + 0x1C) {
                        set_slot(m, a, 1, 1);
                        mark(m, h, q, a);
                        fired = 1;
                    }
                }
                _ => {}
            }
        }
        i += 1;
        a = a.wrapping_add(ACTION);
    }
    if ended && m.r16(last + 2) & 0x2000 != 0 {
        return Some(0);
    }
    Some(fired)
}

/// 4BBD8: event `kind` about `obj` (or, when 0, `other`) goes to the quest
/// the object belongs to (its byte +26h). None where the original faults.
pub fn trigger(m: &mut Machine, h: &mut impl QcomHooks, kind: u32, obj: u32, other: u32) -> Option<()> {
    m.guard(|m| {
        let id = if obj != 0 { m.r8(obj + 0x26) } else { m.r8(other + 0x26) } as u32;
        let q = find(m, id);
        if q != 0 {
            m.w16(EVENT_KIND, kind as u16);
            m.w32(EVENT_OBJ, obj);
            m.w32(EVENT_OTHER, other);
            deliver(m, h, q)?;
        }
        Some(())
    })?
}

/// 4BC43: event `kind` about `obj` goes to every running quest.
pub fn broadcast(m: &mut Machine, h: &mut impl QcomHooks, kind: u32, obj: u32) -> Option<()> {
    m.guard(|m| {
        m.w16(EVENT_KIND, kind as u16);
        m.w32(EVENT_OBJ, obj);
        let mut o = m.r32(m.r32(QUEST_ROOT) + 0x3F);
        while o != 0 && !m.faulted() {
            if m.r8(o) == 0x0E {
                deliver(m, h, o + 0x47)?;
            }
            o = m.r32(o + 0x37);
        }
        Some(())
    })?
}

/// 8EBFD: an object of the quest being ended goes: a world person (kind 8,
/// bit 80h of +49h) only loses its quest link; anything else loses its map
/// marker (45E45, when markers are on and it is in the world's map), leaves
/// the player's hands and is deleted. The quest number compares unsigned
/// against a sign-extended byte, so quests from 80h never match (kept).
fn drop_quest_object(m: &mut Machine, h: &mut impl QcomHooks, o: u32) -> Option<()> {
    if m.r8(o + 0x26) as u32 != m.r8(WALK_QUEST) as i8 as i32 as u32 {
        return Some(());
    }
    if m.r8(o) == 8 && m.r8(o + 0x49) & 0x80 != 0 {
        let partner = m.r32(o + 0x33);
        m.w32(partner + 0x33, 0);
        m.w32(o + 0x33, 0);
        m.w8(o + 0x26, 0);
        return Some(());
    }
    if m.r32(MARKERS_ON) != 0 && m.r32(o + 0x1F) & 0xFFFF_0000 == m.r32(m.r32(WORLD) + 0x1F) & 0xFFFF_0000 {
        let marker = h.call(m, 0x4_5E45, &[m.r32(o + 0x1F)]);
        if marker != 0 {
            m.w8(marker + 3, m.r8(marker + 3) & 0xF);
        }
    }
    unequip_everywhere(m, o);
    delete_tree(m, o)?;
    Some(())
}

/// 8ECBD: drop every object of quest `id` under `root`.
fn drop_quest_objects(m: &mut Machine, h: &mut impl QcomHooks, root: u32, id: u8) -> Option<()> {
    m.w8(WALK_QUEST, id);
    let mut failed = false;
    post_order(m, root, &mut |m, o| {
        if !failed && (m.faulted() || drop_quest_object(m, h, o).is_none()) {
            failed = true;
        }
        0
    });
    if failed { None } else { Some(()) }
}

/// 4BCA6: end the current quest: its quest-item slots are freed and its
/// objects in the world and the quest maps dropped.
pub fn end_current(m: &mut Machine, h: &mut impl QcomHooks) -> Option<()> {
    m.guard(|m| {
        let q = m.r32(CURRENT);
        m.w32(ENDED, m.r16(q) as i16 as i32 as u32);
        let id = m.r8(q);
        crate::quest::item_slots_end(m, id as u32);
        // 3081B
        let world = m.r32(WORLD);
        drop_quest_objects(m, h, world, id)?;
        let maps = m.r32(QUEST_MAPS);
        drop_quest_objects(m, h, maps, id)?;
        m.w32(RUNNING_FLAG, 0);
        Some(())
    })?
}

/// 4C787: a quest number no running quest has (1..255); with none free the
/// error box 50069 and 0.
pub fn new_id(m: &mut Machine, h: &mut impl QcomHooks) -> u32 {
    let used = m.r32(SCRATCH);
    memset_at(m, used, 0, 0x100, QUESTS_C, 0x1DE, 4);
    let mut o = m.r32(m.r32(QUEST_ROOT) + 0x3F);
    while o != 0 {
        let at = used.wrapping_add(m.r16(o + 0x47) as i16 as i32 as u32);
        m.w8(at, m.r8(at).wrapping_add(1));
        o = m.r32(o + 0x37);
    }
    for id in 1..0x100 {
        if m.r8(used + id) == 0 {
            return id;
        }
    }
    h.call(m, 0x5_0069, &[NO_ID]);
    0
}

/// 4C4A0: add `name` to the `n` names listed NUL-separated in the scratch
/// buffer unless one equals it (case aside); returns the new count. The
/// copy is unbounded (the checked strcpy only notes its 4).
pub fn add_name(m: &mut Machine, name: u32, n: u32) -> u32 {
    let mut at = m.r32(SCRATCH);
    let mut i = 0i32;
    while i < n as i32 {
        if stricmp(m, at, name) == 0 {
            return n;
        }
        at = at.wrapping_add(strlen(m, at) + 1);
        i += 1;
    }
    strcpy_at(m, at, name, 4, QUESTS_C, 0x17F);
    n.wrapping_add(1)
}
