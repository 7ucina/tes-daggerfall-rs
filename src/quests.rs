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
//! Picking a quest file (4C274) lists the ARENA2 quests whose names fit a
//! guild's letters and level and rolls one into [1961F5]; 4C242 then
//! starts it through the loader (qinit.rs 4BDB7). Relinking (4C759) ties
//! the quest maps' objects to their twins in the world after a quest is
//! loaded: each takes the other's address at +33h.

use crate::clib;
use crate::cstring::{memcpy_at, memset_at, stricmp, strcpy_at, strlen};
use crate::machine::Machine;
use crate::disk::sprintf_at;
use crate::object::{delete_tree, find_by_id, post_order, pre_order_open, search};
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
const FMT_QBN: u32 = 0x17_4F69; // "%s*.qbn"
const FMT_PERSON: u32 = 0x17_4F71; // "Invalid person (%d) selected."
const PATH: u32 = 0x19_03A4;
const HD_ROOT: u32 = 0x19_17E4;
const CD_ROOT: u32 = 0x19_1834;
/// The player's flags (a pointer); bit 2 keeps X/Y quests out.
const PLAYER_FLAGS: u32 = 0x19_5BF8;
/// The quest file 4C274 picked (13 bytes), 4C242 starts.
pub const PICKED: u32 = 0x19_61F5;
/// 4C588's search: the person id wanted, the person found.
const PERSON_ID: u32 = 0x19_0BE4;
const PERSON: u32 = 0x19_5AF4;
const RELINKING: u32 = 0x19_6282;
/// The find_t 4C274 keeps on its stack (the port's stand-in).
const FIND: u32 = 0x3E_C000;
/// 4BCFA's own find_t (the port's stand-in), its pattern and format.
const START_FIND: u32 = 0x3E_C080;
const STARTS: u32 = 0x17_4F50; // "_*.qbn"
const FMT_PATH: u32 = 0x17_4F57; // "%s%s"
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
/// the object belongs to (its byte +26h); returns what 2B26B returns (0
/// with no such quest). None where the original faults.
pub fn trigger(m: &mut Machine, h: &mut impl QcomHooks, kind: u32, obj: u32, other: u32) -> Option<u32> {
    m.guard(|m| {
        let id = if obj != 0 { m.r8(obj + 0x26) } else { m.r8(other + 0x26) } as u32;
        let q = find(m, id);
        if q == 0 {
            return Some(0);
        }
        m.w16(EVENT_KIND, kind as u16);
        m.w32(EVENT_OBJ, obj);
        m.w32(EVENT_OTHER, other);
        deliver(m, h, q)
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
/// error box 50069, which ends the game (None; 0 if the box returns).
pub fn new_id(m: &mut Machine, h: &mut impl QcomHooks) -> Option<u32> {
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
            return Some(id);
        }
    }
    if m.fatal_box(|m| { h.call(m, 0x5_0069, &[NO_ID]); }) {
        return None;
    }
    Some(0)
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

/// 4C274's test of one found file: the name's first letter `a` or `b`,
/// then `c` and `d`, a level digit at most `level`, and (when the player's
/// flags have bit 2) no X or Y after it.
fn fits(m: &Machine, name: u32, letters: [u8; 4], level: u8) -> bool {
    let [a, b, c, d] = letters;
    let n0 = m.r8(name);
    (n0 == a || n0 == b)
        && m.r8(name + 1) == c
        && m.r8(name + 2) == d
        && (m.r8(name + 3) as i32 - 0x30) <= level as i32
        && (m.r16(m.r32(PLAYER_FLAGS)) & 4 == 0 || !matches!(m.r8(name + 4), b'X' | b'Y'))
}

/// Has the quest file `name` its texts (the QRC of its name)?
fn has_text(m: &mut Machine, name: u32) -> bool {
    let name = crate::engine::cstr(m, name);
    let file = format!("{}QRC", &name[..name.rfind('.').map_or(name.len(), |i| i + 1)]);
    [CD_ROOT, HD_ROOT].iter().any(|&r| {
        let path = format!("{}{file}", crate::engine::cstr(m, r));
        m.dos.open(&path).map(|fh| m.dos.close(fh)).is_ok()
    })
}

/// 4C274(a, b, c, d, level): list the quest files (the CD root's first,
/// then the hard disk's) whose names fit (see `fits`) and roll one into
/// [1961F5]; 0 when none fits.
pub fn pick(m: &mut Machine, letters: [u8; 4], level: u8) -> Option<u32> {
    let mut n = 0;
    for (root, line) in [(CD_ROOT, 0x143), (HD_ROOT, 0x152)] {
        sprintf_at(m, QUESTS_C, line, PATH, FMT_QBN, &[root])?;
        let mut r = clib::dos_findfirst(m, PATH, 0, FIND);
        while r == 0 {
            let fixed = m.fix(&crate::fixes::QUEST_WITHOUT_TEXT);
            if fits(m, FIND + 0x1E, letters, level) && (!fixed || has_text(m, FIND + 0x1E)) {
                n = add_name(m, FIND + 0x1E, n);
            }
            r = clib::dos_findnext(m, FIND);
        }
    }
    if n == 0 {
        return Some(0);
    }
    let mut k = crate::random::range(m, 0, n as i32 - 1)?;
    let mut at = m.r32(SCRATCH);
    while k != 0 {
        at = at.wrapping_add(strlen(m, at) + 1);
        k -= 1;
    }
    strcpy_at(m, PICKED, at, 0xD, QUESTS_C, 0x16D);
    Some(1)
}

/// 4BCFA: a new game's start quests: every "_*.qbn" of the hard disk's
/// data directory (the CD's when it has none) loaded by 4BDB7, in the
/// directory's order. None where a load stops the game.
pub fn load_starts<H: crate::qinit::QinitHooks + QcomHooks>(m: &mut Machine, h: &mut H) -> Option<()> {
    sprintf_at(m, QUESTS_C, 0x8E, PATH, FMT_PATH, &[HD_ROOT, STARTS])?;
    let mut r = clib::dos_findfirst(m, PATH, 0, START_FIND);
    if r != 0 {
        sprintf_at(m, QUESTS_C, 0x92, PATH, FMT_PATH, &[CD_ROOT, STARTS])?;
        r = clib::dos_findfirst(m, PATH, 0, START_FIND);
    }
    while r == 0 {
        crate::qinit::load(m, h, START_FIND + 0x1E)?;
        r = clib::dos_findnext(m, START_FIND);
    }
    Some(())
}

/// 4C526, 4C588's search: a world person (kind 8) whose +47h is [190BE4].
fn is_person(m: &mut Machine, o: u32) -> u32 {
    if m.r8(o) == 8 && m.r16(o + 0x47) as u32 == m.r32(PERSON_ID) {
        m.w32(PERSON, o);
        return 1;
    }
    0
}

/// 4C588: tie the quest-map object `o` (when not tied yet) to its world
/// twin. A quest person (kind 29h, id kind 320h) takes the world person
/// numbered at +59h: its id, +07..+12h, and the quest number go across,
/// the person is marked (+49h bit 7) and, for a hidden one (+15h bit 11),
/// `o` +16h gets bit 1; a person tied already is the fatal error box
/// (false). Anything else with the world's id kind is tied to the world
/// object of its id when that has the same kind (hidden: bits 1 and 3
/// there), else handed to 310E1.
fn relink_one(m: &mut Machine, h: &mut impl QcomHooks, o: u32) -> bool {
    if m.r32(o + 0x33) != 0 {
        return true;
    }
    let world = m.r32(WORLD);
    if m.r8(o) == 0x29 && m.r32(o + 0x1F) >> 16 == 0x320 {
        m.w32(PERSON_ID, m.r16(o + 0x59) as u32);
        m.w32(PERSON, 0);
        search(m, world, &mut is_person);
        let p = m.r32(PERSON);
        if p == 0 {
            return true;
        }
        if m.r32(p + 0x33) != 0 {
            let id = m.r16(p + 0x1B) as u32;
            if sprintf_at(m, QUESTS_C, 0x1A6, PATH, FMT_PERSON, &[id]).is_some() {
                // false either way: the game ends, or (the box returning)
                // the relink stops
                m.fatal_box(|m| { h.call(m, 0x5_0069, &[PATH]); });
            }
            return false;
        }
        m.w32(o + 0x1F, m.r32(p + 0x1F));
        memcpy_at(m, o + 7, p + 7, 0xC, QUESTS_C, 0x1AB, 4);
        m.w8(p + 0x26, m.r8(o + 0x26));
        m.w32(o + 0x33, p);
        m.w32(p + 0x33, o);
        m.w8(p + 0x49, m.r8(p + 0x49) | 0x80);
        if m.r16(o + 0x15) & 0x800 != 0 {
            m.w8(o + 0x16, m.r8(o + 0x16) | 2);
        }
    } else if m.r32(world + 0x1F) >> 16 == m.r32(o + 0x1F) >> 16 {
        let p = find_by_id(m, world, m.r32(o + 0x1F));
        if p == 0 || m.r8(o) != m.r8(p) {
            if crate::qmisc::twin(m, o, p).is_none() {
                return false;
            }
        } else {
            m.w8(p + 0x26, m.r8(o + 0x26));
            m.w32(p + 0x33, o);
            m.w32(o + 0x33, p);
            if m.r16(o + 0x15) & 0x800 != 0 {
                m.w8(p + 0x16, m.r8(p + 0x16) | 0xA);
            }
        }
    }
    true
}

/// 4C759: tie every quest-map object to its world twin (4C588, over the
/// quest maps [1959A8] not descending into closed objects). The error
/// box for a person tied twice ends the game: None.
pub fn relink(m: &mut Machine, h: &mut impl QcomHooks) -> Option<()> {
    m.guard(|m| {
        m.w8(RELINKING, 0);
        let mut ok = true;
        let maps = m.r32(QUEST_MAPS);
        pre_order_open(m, maps, &mut |m, o| {
            if ok && !m.faulted() {
                ok = relink_one(m, h, o);
            }
            0
        });
        ok.then_some(())
    })?
}

/// 4CDE3: quest `q`'s faction ([q+2], a short; none when 0) gets
/// reputation event 5 (the quest done).
pub fn reputation_end(m: &mut Machine, q: u32) {
    let id = m.r16(q + 2);
    if id != 0 {
        let f = crate::faction::find(m, id as i16 as i32 as u32);
        crate::faction::rep_event(m, f, 5);
    }
}

/// 4C075: offer quest `q` to the player; 1 when it is taken. A guild or
/// temple quest (its first letter in "TUVWXYZ123456789") is offered on
/// the letter's picture screen (51DCF with the picture at 1850E5, text
/// 1000; 1 = yes), the answer shown (3EAh taken, 3E9h refused), the
/// screen cleared (the VGA page: a call, as everywhere) and restored
/// (4FF2E; [195D48] 10000, [19629B] 0). A quest whose +0Bh letter is 'Y'
/// asks in a box (7DE23 with 1000), waiting while the mode is 8 (7CD98,
/// 3F358, 81425, CDD81 with 1), takes [196271] = 1 as yes and tells the
/// quest's message 3EAh or 3E9h (3EDF4). Any other is taken unasked.
/// Word [12B508] is 92h throughout.
pub fn offer(m: &mut Machine, h: &mut impl QcomHooks, q: u32) -> u32 {
    m.w8(0x12_B508, 0x92);
    let c = crate::cstring::toupper(m.r8(q + 6) as u32);
    let at = crate::cstring::strchr(m, 0x18_50D4, c);
    if at != 0 {
        let pic = m.r32(0x18_50E5 + 4 * (at - 0x18_50D4));
        let yes = (h.call(m, 0x5_1DCF, &[pic, 1000, 1]) == 1) as u32;
        let answer = if yes != 0 { 0x3EA } else { 0x3E9 };
        h.call(m, 0x5_1DCF, &[pic, answer, 0]);
        h.call(m, 0xA_0040, &[0xA_0000, 0, 0xFA00]);
        h.call(m, 0x4_FF2E, &[]);
        m.w32(0x19_5D48, 10000);
        m.w8(0x19_629B, 0);
        return yes;
    }
    if crate::cstring::toupper(m.r8(q + 0xB) as u32) != 0x59 {
        return 1;
    }
    h.call(m, 0x7_DE23, &[1000]);
    while m.r8(0x19_6274) == 8 {
        h.call(m, 0x7_CD98, &[]);
        h.call(m, 0x3_F358, &[]);
        h.call(m, 0x8_1425, &[]);
        h.call(m, 0xC_DD81, &[1]);
    }
    let yes = (m.r8(0x19_6271) == 1) as u32;
    m.w8(0x12_B508, 0x92);
    let msg = if yes != 0 { 0x3EA } else { 0x3E9 };
    let cur = m.r32(crate::quest::CURRENT);
    h.call(m, 0x3_EDF4, &[cur, msg, 1]);
    yes
}

/// The quest a person event of 2C406 was found in (its object).
const PERSON_QUEST: u32 = 0x19_5D00;

/// 2C406(word): a person of a faction (`word`, its +47h, zero-extended)
/// talked to: in every running quest, each section-8 action of kind 4Eh
/// whose +1Ch is `word` has slot 0 set done (304C8 with 1). Each quest
/// visited is noted ([195D00] its object, [199780] and [199764] its
/// block). Returns whether any was.
pub fn person_spoken(m: &mut Machine, word: u32) -> Option<u32> {
    m.guard(|m| {
        let word = word & 0xFFFF;
        let mut any = 0;
        let mut q = m.r32(m.r32(QUEST_ROOT) + 0x3F);
        while q != 0 && !m.faulted() {
            let next = m.r32(q + 0x37);
            if m.r8(q) == 0xE {
                m.w32(PERSON_QUEST, q);
                m.w32(FOUND, q.wrapping_add(0x47));
                m.w32(CURRENT, m.r32(FOUND));
                let blk = m.r32(CURRENT);
                let mut a = section(m, blk, 8);
                let mut i: i32 = 0;
                while (m.r16(m.r32(CURRENT) + 0x20) as i16 as i32) > i && !m.faulted() {
                    if m.r16(a) as i16 as i32 == 0x4E && word == m.r32(a + 0x1C) {
                        set_slot(m, a, 0, 1);
                        any = 1;
                    }
                    i += 1;
                    a = a.wrapping_add(ACTION);
                }
            }
            q = next;
        }
        any
    })
}

/// 31843(kind, a, b): event `kind` about a person of a faction of type 4
/// (the person's +47h word - `a`'s when `a` is kind 8, else `b`'s; any
/// other: 0). In every running quest each section-3 resource (14h bytes)
/// whose record (+0Ch) is a 41h whose +19h is that word gets the event
/// (EVENT_KIND/OBJ/OTHER, 2B26B); the deliveries' results or'ed. With
/// [1962A9] set: 0.
pub fn faction_event(m: &mut Machine, h: &mut impl QcomHooks, kind: u32, a: u32, b: u32) -> Option<u32> {
    m.guard(|m| {
        if m.r8(0x19_62A9) != 0 {
            return Some(0);
        }
        let who = if m.r8(a) == 8 {
            m.r16(a.wrapping_add(0x47))
        } else if m.r8(b) == 8 {
            m.r16(b.wrapping_add(0x47))
        } else {
            return Some(0);
        };
        let id = who as i16 as i32;
        let f = crate::faction::find(m, id as u32);
        if m.r8(f) != 4 {
            return Some(0);
        }
        let mut got = 0;
        let mut q = m.r32(m.r32(QUEST_ROOT) + 0x3F);
        while q != 0 && !m.faulted() {
            if m.r8(q) == 0xE {
                m.w32(CURRENT, q.wrapping_add(0x47));
                let mut r = section(m, m.r32(CURRENT), 3);
                let mut i: i32 = 0;
                while (m.r16(m.r32(CURRENT) + 0x16) as i16 as i32) > i && !m.faulted() {
                    let rec = m.r32(r + 0xC);
                    if m.r8(rec) == 0x41 && m.r16(rec + 0x19) as i32 == id {
                        m.w16(EVENT_KIND, kind as u16);
                        m.w32(EVENT_OBJ, a);
                        m.w32(EVENT_OTHER, b);
                        got |= deliver(m, h, m.r32(CURRENT))?;
                    }
                    r = r.wrapping_add(0x14);
                    i += 1;
                }
            }
            q = m.r32(q + 0x37);
        }
        Some(got)
    })?
}
