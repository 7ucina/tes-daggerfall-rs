//! The quest actions qcom.c's interpreter (29958) hands to small routines
//! of qinit.c, qmisc.c, quests.c and maplogic.c, and the object-walk
//! visitors they use:
//!   - 33EE7(o, at): place quest object `o` at the site `at` (0: by the
//!     placement dispatch 77960 near the player), 340A2 type 0 and
//!     33764 types 16h/21h around it, 340F3 type 1Eh, 341E7 type 27h;
//!   - 4C835/4C890 types 2Eh/30h (hide or show an object and its twin;
//!     4C874/4C8CF, types 2Dh/2Fh, do nothing);
//!   - 3009A/30275 types 23h/22h (the next task of a ring, a random one);
//!   - 30F63/30FEF types 44h/45h (a world person's flag, a spell cast on
//!     the world's people of the quest) with the visitors 2FE4B/2FEBC;
//!   - 30F39 with the visitor 2FE02 (the carried items' quest marks
//!     cleared);
//!   - 889DD type 1Bh with 8824A (a map location revealed);
//!   - 4CE24 type 6's ending rumour.
//!
//! Unported callees (77960, 78DDD, 876AD, 5ABE6, 88213, the region load
//! 1DD39) go through `QcomHooks::call` by address.
//!
//! Kept quirks: 33EE7 with a site deletes the object's old twin but leaves
//! +33h pointing at it; after placing an object in the player's world it
//! answers the id of the new twin (from 310E1), +1Fh of address 0 when no
//! twin was made. 2FE4B compares the word ids, 2FEBC a zero-extended word
//! with the sign-extended word at 190D64. 30FEF searches the spell records
//! for the action's number with no bound (past the top of memory it
//! faults). 30F63 looks up a section-7 record it never uses.

use crate::cstring::memcpy_at;
use crate::machine::Machine;
use crate::object::{create_child, delete_one, delete_tree, find_by_id, move_to, new_id};
use crate::objwalk::walk;
use crate::qcom::{QcomHooks, TASKS, cond};
use crate::qmisc::twin;
use crate::quest::{record, section};

const PLAYER: u32 = 0x19_5AA4;
const WORLD: u32 = 0x19_5AC4;
const QUEST_MAPS: u32 = 0x19_59A8;
const CARRIED: u32 = 0x19_5AA0;
const CASTER: u32 = 0x19_5AA8;
const CURRENT_QUEST: u32 = 0x19_9764;
/// The quest's person id (a word) the visitors match.
const PERSON: u32 = 0x19_0D64;
/// The flag 30F63 sets or clears on the matching world people.
const PERSON_FLAG: u32 = 0x19_0CE4;
const SPELLS: u32 = 0x19_5B04;
const REGION: u32 = 0x19_6268;
const LOCATIONS: u32 = 0x19_6A9C;
const LOCATION_COUNT: u32 = 0x19_6A28;
const QINIT_C: u32 = 0x17_0A64;
const QMISC_C: u32 = 0x17_0A1A;

/// A task record's state: the global table's byte when +2 is set, else +3.
fn task_set(m: &mut Machine, t: u32, v: u8) {
    if m.r8(t.wrapping_add(2)) != 0 {
        let i = m.r8(t.wrapping_add(3)) as u32;
        m.w8(TASKS + i, v);
    } else {
        m.w8(t.wrapping_add(3), v);
    }
}

fn task_get(m: &Machine, t: u32) -> u8 {
    if m.r8(t.wrapping_add(2)) != 0 {
        m.r8(TASKS + m.r8(t.wrapping_add(3)) as u32)
    } else {
        m.r8(t.wrapping_add(3))
    }
}

/// The task records of action `a`'s condition slots 1-4 in use.
fn slot_tasks(m: &Machine, a: u32) -> Vec<u32> {
    let mut v = Vec::new();
    for i in 0..4u32 {
        let s = a.wrapping_add((i + 1) * 0xF);
        let mark = m.r32(s.wrapping_add(0xD));
        if mark == 0xFFFF_FFFF || mark == 0xFFFF_FFFE {
            continue;
        }
        v.push(m.r32(s.wrapping_add(7)));
    }
    v
}

/// 33EE7: quest object `o` placed at the site `at` (a section-1 record:
/// +10h its world object). With no site, near the player by 77960
/// (block offsets 200h/400h): on success a bare object takes o's position
/// for 310E1 to make the twin beside, and is deleted again. With a site,
/// o's old twin is deleted, o moves under the site's world object (found
/// by id in the quest maps), takes fresh ids (its children too), takes
/// the site's 1Ah-byte block head unless carried (kinds 2, 12h; its word
/// +59h kept), and gets a world twin when the site is in the player's
/// world. Answers the placed object's id (0: not placed).
pub fn place(m: &mut Machine, h: &mut impl QcomHooks, o: u32, at: u32) -> Option<u32> {
    if at == 0 {
        if h.call(m, 0x7_7960, &[o, 0x200, 0x400]) == 0 {
            return Some(0);
        }
        let parent = m.r32(m.r32(PLAYER).wrapping_add(0x43));
        let n = create_child(m, parent, 0, 0)?;
        for off in [7u32, 0xB, 0xF] {
            m.w32(n.wrapping_add(off), m.r32(o.wrapping_add(off)));
        }
        twin(m, o, n)?;
        delete_one(m, n)?;
        return Some(m.r32(o.wrapping_add(0x1F)));
    }
    let old = m.r32(o.wrapping_add(0x33));
    if old != 0 {
        delete_tree(m, old)?;
    }
    let site = m.r32(at.wrapping_add(0x10));
    let w = find_by_id(m, m.r32(QUEST_MAPS), m.r32(site.wrapping_add(0x1F)));
    if w == 0 {
        return Some(0);
    }
    move_to(m, w, o);
    let id = new_id(m, m.r32(w.wrapping_add(0x1F)) >> 16);
    m.w32(o.wrapping_add(0x1F), id);
    let mut c = m.r32(o.wrapping_add(0x3F));
    while c != 0 {
        let kind = m.r32(m.r32(c.wrapping_add(0x43)).wrapping_add(0x1F)) >> 16;
        let id = new_id(m, kind);
        m.w32(c.wrapping_add(0x1F), id);
        c = m.r32(c.wrapping_add(0x37));
    }
    let kind = m.r8(o);
    if kind != 2 && kind != 0x12 {
        let keep = m.r16(o.wrapping_add(0x59));
        let src = m.r32(at.wrapping_add(0x10)).wrapping_add(0x47);
        memcpy_at(m, o.wrapping_add(0x47), src, 0x1A, QINIT_C, 0x39C, 4);
        m.w16(o.wrapping_add(0x59), keep);
    }
    let mut p = o;
    if m.r32(p.wrapping_add(0x1F)) >> 16 == m.r32(m.r32(WORLD).wrapping_add(0x1F)) >> 16 {
        p = twin(m, p, 0)?;
    }
    Some(m.r32(p.wrapping_add(0x1F)))
}

/// 340A2, type 0: action `a`'s object (+20h) loses its twin and is placed
/// at the site in slot 2 (+25h).
pub fn place_action(m: &mut Machine, h: &mut impl QcomHooks, a: u32) -> Option<()> {
    let o = m.r32(a.wrapping_add(0x20));
    let t = m.r32(o.wrapping_add(0x33));
    if t != 0 {
        delete_tree(m, t)?;
        m.w32(o.wrapping_add(0x33), 0);
    }
    place(m, h, o, m.r32(a.wrapping_add(0x25)))?;
    Some(())
}

/// 33764, types 16h/21h: action `a`'s object placed at `at`; once placed
/// it is outfitted (78DDD), and placing near the player (no site) sets
/// [196299].
pub fn place_creature(m: &mut Machine, h: &mut impl QcomHooks, a: u32, at: u32) -> Option<()> {
    let o = m.r32(a.wrapping_add(0x20));
    if place(m, h, o, at)? != 0 {
        if at == 0 {
            m.w8(0x19_6299, 1);
        }
        h.call(m, 0x7_8DDD, &[o]);
    }
    Some(())
}

/// 340F3, type 1Eh: with slot 1's number -1, the player is sent to the
/// place in slot 2 (+2Fh: its block's words +1Bh/+1Dh, by 876AD in the
/// current region, mode 3) and, when that place has a twin, stands at
/// the twin's position facing as [195A98] does ([1940D5] bit 1 set).
/// Otherwise the action's object, unless a place (kind 41h), loses its
/// twin and is placed at slot 2's site.
pub fn send_or_place(m: &mut Machine, h: &mut impl QcomHooks, a: u32) -> Option<()> {
    if m.r32(a.wrapping_add(0x1C)) == 0xFFFF_FFFF {
        let p = m.r32(a.wrapping_add(0x2F));
        let region = m.r8(REGION) as u32;
        let (x, z) = (m.r16(p.wrapping_add(0x1B)) as u32, m.r16(p.wrapping_add(0x1D)) as u32);
        h.call(m, 0x8_76AD, &[region, 3, x, z]);
        let t = m.r32(m.r32(a.wrapping_add(0x2F)).wrapping_add(0x33));
        if t != 0 {
            for off in [7u32, 0xB, 0xF] {
                let pl = m.r32(PLAYER);
                m.w32(pl.wrapping_add(off), m.r32(t.wrapping_add(off)));
            }
            let heading = m.r16(m.r32(0x19_5A98).wrapping_add(3));
            let pl = m.r32(PLAYER);
            m.w16(pl.wrapping_add(3), heading);
            m.w8(0x19_40D5, m.r8(0x19_40D5) | 2);
        }
        return Some(());
    }
    let o = m.r32(a.wrapping_add(0x20));
    if m.r8(o) == 0x41 {
        return Some(());
    }
    let t = m.r32(o.wrapping_add(0x33));
    if t != 0 {
        delete_tree(m, t)?;
    }
    m.w32(o.wrapping_add(0x33), 0);
    place(m, h, o, m.r32(a.wrapping_add(0x25)))?;
    Some(())
}

/// 341E7, type 27h: action `a`'s object loses its twin; when the place
/// in slot 2 (+2Fh) has a twin, a carried copy (kind 2, 6Bh-byte block,
/// the quest's number at +26h) is made under it, paired with the object;
/// the object then takes a fresh id and moves under the place.
pub fn carry_to(m: &mut Machine, q: u32, a: u32) -> Option<()> {
    let o = m.r32(a.wrapping_add(0x20));
    let t = m.r32(o.wrapping_add(0x33));
    if t != 0 {
        delete_tree(m, t)?;
        m.w32(o.wrapping_add(0x33), 0);
    }
    let pt = m.r32(m.r32(a.wrapping_add(0x2F)).wrapping_add(0x33));
    if pt != 0 {
        let n = create_child(m, pt, 0, 0x6B)?;
        m.w8(n, 2);
        let id = new_id(m, m.r32(m.r32(WORLD).wrapping_add(0x1F)) >> 16);
        m.w32(n.wrapping_add(0x1F), id);
        m.w16(n.wrapping_add(0x1B), m.r16(o.wrapping_add(0x1B)));
        m.w8(n.wrapping_add(0x26), m.r8(q));
        m.w32(n.wrapping_add(0x33), o);
        m.w32(o.wrapping_add(0x33), n);
        memcpy_at(m, n.wrapping_add(0x47), o.wrapping_add(0x47), 0x6B, QINIT_C, 0x3F0, 4);
    }
    let p = m.r32(a.wrapping_add(0x2F));
    let id = new_id(m, m.r32(p.wrapping_add(0x1F)) >> 16);
    m.w32(o.wrapping_add(0x1F), id);
    move_to(m, p, o);
    Some(())
}

/// 4C835/4C890, types 2Eh/30h: action `a`'s object (and its twin) hidden
/// (+16h bits 1 and 3 set) or shown again (cleared).
pub fn hide(m: &mut Machine, a: u32, show: bool) {
    let o = m.r32(a.wrapping_add(0x20));
    let set = |m: &mut Machine, p: u32| {
        let v = m.r8(p.wrapping_add(0x16));
        m.w8(p.wrapping_add(0x16), if show { v & 0xF5 } else { v | 0xA });
    };
    set(m, o);
    let t = m.r32(o.wrapping_add(0x33));
    if t != 0 {
        set(m, t);
    }
}

/// 3009A, type 23h: the tasks of slots 1-4 as a ring: one alone is set;
/// else the first set one is cleared and the next set (the first when
/// none is set).
pub fn next_task(m: &mut Machine, a: u32) {
    let t = slot_tasks(m, a);
    let n = t.len();
    if n == 0 {
        return;
    }
    if n == 1 {
        task_set(m, t[0], 1);
        return;
    }
    let i = (0..n).find(|&i| task_get(m, t[i]) != 0);
    match i {
        None => task_set(m, t[0], 1),
        Some(i) => {
            task_set(m, t[i], 0);
            task_set(m, t[(i + 1) % n], 1);
        }
    }
}

/// 30275, type 22h: one of the tasks of slots 1-4 set at random (rand()
/// modulo their count); the others are left as they are.
pub fn random_task(m: &mut Machine, a: u32) {
    let t = slot_tasks(m, a);
    if t.is_empty() {
        return;
    }
    let r = crate::random::rand(m) as i32;
    let pick = r % t.len() as i32;
    task_set(m, t[pick as usize], 1);
}

/// 2FE4B (8E3F7's visitor): a world person (kind 12h) of the current
/// quest (+26h against [199764]'s word) and the person id [190D64] takes
/// the flag [190CE4] at +88h bit 7.
fn person_flag(m: &mut Machine, o: u32) {
    if m.r8(o) != 0x12 {
        return;
    }
    if m.r8(o.wrapping_add(0x26)) as u16 != m.r16(m.r32(CURRENT_QUEST)) {
        return;
    }
    if m.r16(o.wrapping_add(0x1D)) != m.r16(PERSON) {
        return;
    }
    let v = m.r8(o.wrapping_add(0x88));
    let v = if m.r8(PERSON_FLAG) != 0 { v | 0x80 } else { v & 0x7F };
    m.w8(o.wrapping_add(0x88), v);
}

/// 30F63, type 44h: action `a`'s person (+20h) and its world twins take
/// +88h bit 7 from condition slot 2 (2FFA6), walked from the world root.
pub fn person_flags(m: &mut Machine, q: u32, a: u32) -> Option<()> {
    record(m, q, 7, m.r16(a.wrapping_add(0x1C)) as i16 as i32 as u32);
    let o = m.r32(a.wrapping_add(0x20));
    m.w16(PERSON, m.r16(o.wrapping_add(0x1D)));
    let c = cond(m, a, 2);
    m.w8(PERSON_FLAG, c as u8);
    let v = m.r8(o.wrapping_add(0x88));
    m.w8(o.wrapping_add(0x88), if c != 0 { v | 0x80 } else { v & 0x7F });
    walk(m, m.r32(WORLD), &mut |m, o| {
        person_flag(m, o);
        Some(())
    })
}

/// 30FEF, type 45h: the spell record (59h bytes from [195B04], in use at
/// +2Fh) of number +2Bh is copied into a caster object (kind 9, under
/// the player's parent, [195AA8], carrying [195AA0] at +2Fh), cast (5ABE6,
/// with [196291] set around it) on each world person of the quest and
/// person id (2FEBC), and the caster deleted.
pub fn cast_on_people(m: &mut Machine, h: &mut impl QcomHooks, a: u32) -> Option<()> {
    let o = m.r32(a.wrapping_add(0x20));
    m.w16(PERSON, m.r16(o.wrapping_add(0x1D)));
    let mut i = 0u32;
    loop {
        let r = m.r32(SPELLS).wrapping_add(i.wrapping_mul(0x59));
        if m.r8(r.wrapping_add(0x2F)) != 0 && m.r8(r.wrapping_add(0x49)) as u32 == m.r32(a.wrapping_add(0x2B)) {
            break;
        }
        if m.stopped() {
            return None;
        }
        i = i.wrapping_add(1);
    }
    let parent = m.r32(m.r32(PLAYER).wrapping_add(0x43));
    let n = create_child(m, parent, 0, 0x59)?;
    m.w32(CASTER, n);
    m.w8(n, 9);
    m.w32(n.wrapping_add(0x2F), m.r32(CARRIED));
    let id = new_id(m, m.r32(m.r32(WORLD).wrapping_add(0x1F)) >> 16);
    m.w32(n.wrapping_add(0x1F), id);
    let rec = m.r32(SPELLS).wrapping_add(i.wrapping_mul(0x59));
    memcpy_at(m, n.wrapping_add(0x47), rec, 0x59, QMISC_C, 0x2A7, 4);
    walk(m, m.r32(WORLD), &mut |m, p| {
        if m.r8(p) == 0x12
            && m.r8(p.wrapping_add(0x26)) as u16 == m.r16(m.r32(CURRENT_QUEST))
            && m.r16(p.wrapping_add(0x1D)) as u32 == m.r16(PERSON) as i16 as i32 as u32
        {
            m.w8(0x19_6291, 1);
            let caster = m.r32(CASTER);
            h.call(m, 0x5_ABE6, &[caster, p, 1]);
            m.w8(0x19_6291, 0);
        }
        Some(())
    })?;
    delete_tree(m, n)?;
    Some(())
}

/// 30F39: the carried items ([195AA0]'s children and below) lose their
/// quest mark: +26h cleared, +16h bit 7 dropped, where +26h is set and
/// +15h bit 15.
pub fn clear_carried_marks(m: &mut Machine) -> Option<()> {
    let first = m.r32(m.r32(CARRIED).wrapping_add(0x3F));
    walk(m, first, &mut |m, o| {
        if m.r8(o.wrapping_add(0x26)) != 0 && m.r16(o.wrapping_add(0x15)) & 0x8000 != 0 {
            m.w8(o.wrapping_add(0x26), 0);
            m.w8(o.wrapping_add(0x16), m.r8(o.wrapping_add(0x16)) & 0x7F);
        }
        Some(())
    })
}

/// 8824A: map location `i` (11h-byte records at [196A9C]) unmarked
/// (+7 bit 7) then, with `flag`, marked again (+4 bit 31).
pub fn location_flag(m: &mut Machine, i: u32, flag: u32) {
    let r = m.r32(LOCATIONS).wrapping_add(i.wrapping_mul(0x11));
    m.w8(r.wrapping_add(7), m.r8(r.wrapping_add(7)) & 0x7F);
    m.w32(r.wrapping_add(4), m.r32(r.wrapping_add(4)) | ((flag & 1) << 31));
}

/// 889DD, type 1Bh: in region `region` (loaded by 1DD39, the current one
/// loaded back after), the location of id `id` (the low 20 bits of its
/// record's first dword) is revealed (88213) and unmarked (8824A).
pub fn reveal(m: &mut Machine, h: &mut impl QcomHooks, region: u32, id: u32) {
    let back = m.r8(REGION) as u32;
    h.call(m, 0x1_DD39, &[region]);
    let mut r = m.r32(LOCATIONS);
    let mut i = 0i32;
    while i < m.r32(LOCATION_COUNT) as i32 {
        if m.r32(r) & 0xF_FFFF == id {
            h.call(m, 0x8_8213, &[i as u32, 1]);
            location_flag(m, i as u32, 0);
            break;
        }
        i += 1;
        r = r.wrapping_add(0x11);
    }
    h.call(m, 0x1_DD39, &[back]);
}

/// 4CE24, type 6's ending: the first section-3 record (14h bytes) of kind
/// 15h makes the quest's rumour (1D766: message 3F0h when it failed,
/// else 3F1h, about its object +0Ch's id, flags 2).
pub fn ending_rumour(m: &mut Machine, h: &mut impl QcomHooks, q: u32, failed: u32) -> Option<()> {
    let mut s = section(m, q, 3);
    let mut i = 0i32;
    while (m.r16(q.wrapping_add(0x16)) as i16 as i32) > i {
        if m.r16(s.wrapping_add(4)) as i16 as i32 == 0x15 {
            let who = m.r32(m.r32(s.wrapping_add(0xC)).wrapping_add(0x1F));
            let msg = if failed != 0 { 0x3F0 } else { 0x3F1 };
            crate::rumour::quest_rumour(m, &mut crate::rumour::ByCall(h), q, msg, who, 2)?;
            break;
        }
        i += 1;
        s = s.wrapping_add(0x14);
    }
    Some(())
}
