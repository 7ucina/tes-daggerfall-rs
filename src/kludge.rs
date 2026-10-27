//! kludge.c's live routines: the new game's starting kit 4579D (from
//! 3B1D6) with the race's starting spells 45FFB and its spell check
//! 45EB1, and the debug pick list's handlers CAE1C dispatches (table
//! CB00C, from 44E89): 44EE0, 44EFD, 44F3A, 44F5C, 45B41, 45B60, 45B7F,
//! 45C6B. kludge.c's other routines have no reference (coverage_notes.tsv).

use crate::cstring;
use crate::heap;
use crate::machine::Machine;
use crate::random;

/// The calls by address of these routines.
pub trait KludgeHooks {
    /// The routine at `addr` with the register arguments (EAX, EDX, EBX,
    /// ECX); its EAX.
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

/// kludge.c's name, for the checker's notes.
const KLUDGE_C: u32 = 0x17_1044;
const PLAYER: u32 = 0x19_5BE0;
const FLAGS_D9: u32 = 0x19_40D9;
const RACE: u32 = 0x19_9634;
const KIT_GROUP: u32 = 0x19_5B10;
/// The race's starting item (kind, count - 1) pairs.
const RACE_ITEMS: u32 = 0x17_BABC;
/// The race's starting spells, six a race to an FFh end.
const RACE_SPELLS: u32 = 0x17_BB3F;
/// The six spells 45EB1 looks for.
const SPELL_IDS: u32 = 0x17_BB39;
/// The spell records (59h bytes, their id at +49h).
const SPELLS: u32 = 0x19_5B04;
/// The debug pick list's handlers.
const TABLE: u32 = 0xC_B00C;
const DEBUG_STEP: u32 = 0x19_0CE4;
const BUF: u32 = 0x19_03A4;

/// 3B1D6: the new game's kit (4579D).
pub fn new_game_kit(m: &mut Machine, h: &mut impl KludgeHooks) -> Option<()> {
    start_kit(m, h)
}

/// 4579D: the new game's kit. [1940D9] bit 8 while it runs; the
/// kit's group [195B10] is 0Ch for a player whose +40h word has bit 0,
/// else 6; two of it are made equipped (45A1D(parent [1959E0], group,
/// kind 8 or 0Ah by that bit, 1) and kind 18h). The race's pair at
/// 17BABC + race·2: a kind (not FFh/FEh) is made under [1959D8] (group 3,
/// [1962AB] its count + 1), its +7Fh byte its +7Dh + 10h and its +6Bh 0Fh;
/// FEh makes 3/11h and 3/0Eh ([1962AB] 1 between) and 18h arrows
/// (973B3([195AA0], 18h)); FFh nothing. Then 1Bh/0 under [1959DC], the
/// spellbook found (8E6C5 under [195AA0]'s first child, 1Bh/0) gets the
/// race's spells (45FFB), the info screen (4F3F6), and bit 8 off.
pub fn start_kit(m: &mut Machine, h: &mut impl KludgeHooks) -> Option<()> {
    m.w8(FLAGS_D9, m.r8(FLAGS_D9) | 8);
    let odd = |m: &Machine| m.r16(m.r32(PLAYER).wrapping_add(0x40)) & 1 != 0;
    let g = if odd(m) { 0xC } else { 6 };
    m.w32(KIT_GROUP, g);
    ok(m)?;
    let kind = if odd(m) { 8 } else { 0xA };
    let (parent, group) = (m.r32(0x19_59E0), m.r32(KIT_GROUP));
    h.call(m, 0x4_5A1D, &[parent, group, kind, 1]);
    ok(m)?;
    let (parent, group) = (m.r32(0x19_59E0), m.r32(KIT_GROUP));
    h.call(m, 0x4_5A1D, &[parent, group, 0x18, 1]);
    ok(m)?;
    let at = m.r32(RACE).wrapping_mul(2);
    let b = m.r8(at.wrapping_add(RACE_ITEMS));
    ok(m)?;
    if b != 0xFF && b != 0xFE {
        let n = m.r8(at.wrapping_add(RACE_ITEMS + 1)).wrapping_add(1);
        m.w8(crate::character::ITEM_COUNT, n);
        let p = m.r32(0x19_59D8);
        let o = h.call(m, 0x4_5A1D, &[p, 3, b as u32, 0]);
        ok(m)?;
        let v = m.r8(o.wrapping_add(0x7D)).wrapping_add(0x10);
        m.w8(o.wrapping_add(0x7F), v);
        m.w32(o.wrapping_add(0x6B), 0xF);
        ok(m)?;
    } else if b == 0xFE {
        let p = m.r32(0x19_59D8);
        h.call(m, 0x4_5A1D, &[p, 3, 0x11, 0]);
        ok(m)?;
        m.w8(crate::character::ITEM_COUNT, 1);
        let p = m.r32(0x19_59D8);
        h.call(m, 0x4_5A1D, &[p, 3, 0xE, 0]);
        ok(m)?;
        let owner = m.r32(0x19_5AA0);
        h.call(m, 0x9_73B3, &[owner, 0x18]);
        ok(m)?;
    }
    let p = m.r32(0x19_59DC);
    h.call(m, 0x4_5A1D, &[p, 0x1B, 0, 0]);
    ok(m)?;
    let first = m.r32(m.r32(0x19_5AA0).wrapping_add(0x3F));
    ok(m)?;
    let book = h.call(m, 0x8_E6C5, &[first, 0x1B, 0]);
    ok(m)?;
    race_spells(m, h, book)?;
    h.call(m, 0x4_F3F6, &[]);
    ok(m)?;
    m.w8(FLAGS_D9, m.r8(FLAGS_D9) & 0xF7);
    Some(())
}

fn ok(m: &Machine) -> Option<()> {
    if m.stopped() { None } else { Some(()) }
}

/// 45EB1(p): 1 when one of the twelve bytes at p + 10h is one of the six
/// at 17BB39, else 0.
pub fn has_spell(m: &mut Machine, p: u32) -> u32 {
    for i in 0..0xCu32 {
        for j in 0..6u32 {
            let a = m.r8(p.wrapping_add(i).wrapping_add(0x10));
            let b = m.r8(j + SPELL_IDS);
            if m.faulted() {
                return 0;
            }
            if a == b {
                return 1;
            }
        }
    }
    0
}

/// 45FFB(book): races up to 6, and 12h when 45EB1([195BEC]) finds one
/// (as race 1): each spell id of the race's row at 17BB3F (to FFh, past
/// the row's six when none ends it) is a spell (8DCE3(book, 0, 59h), kind
/// 9, its id 8EB88(64h)) copied from the first record at [195B04] (59h
/// apart) with that id at +49h (the search unbounded) into +47h (checked
/// memcpy, kludge.c 246h).
pub fn race_spells(m: &mut Machine, h: &mut impl KludgeHooks, book: u32) -> Option<()> {
    let race = m.r32(RACE) as i32;
    if race > 6 && race != 0x12 {
        return Some(());
    }
    if race == 0x12 {
        let p = m.r32(0x19_5BEC);
        if has_spell(m, p) == 0 {
            return if m.faulted() { None } else { Some(()) };
        }
    }
    let row = if m.r32(RACE) == 0x12 { 1 } else { m.r32(RACE) };
    let mut i = 0u32;
    loop {
        let at = row.wrapping_mul(6).wrapping_add(i).wrapping_add(RACE_SPELLS);
        let id = m.r8(at);
        ok(m)?;
        if id == 0xFF {
            return Some(());
        }
        let o = h.call(m, 0x8_DCE3, &[book, 0, 0x59]);
        ok(m)?;
        m.w8(o, 9);
        ok(m)?;
        let n = h.call(m, 0x8_EB88, &[0x64]);
        ok(m)?;
        m.w32(o.wrapping_add(0x1F), n);
        ok(m)?;
        let mut k = 0u32;
        let rec = loop {
            let rec = k.wrapping_mul(0x59).wrapping_add(m.r32(SPELLS));
            let v = m.r8(rec.wrapping_add(0x49));
            let want = m.r8(row.wrapping_mul(6).wrapping_add(i).wrapping_add(RACE_SPELLS));
            ok(m)?;
            if v == want {
                break rec;
            }
            k = k.wrapping_add(1);
        };
        cstring::memcpy_at(m, o.wrapping_add(0x47), rec, 0x59, KLUDGE_C, 0x246, 4);
        ok(m)?;
        i = i.wrapping_add(1);
    }
}

/// CAE1C(index): the debug pick list's handler for the row (table CB00C,
/// entered with EAX 1, as a jump). Ported handlers run here; the rest go
/// by address; an empty entry (0) is a jump to address 0, stopped there.
pub fn dispatch(m: &mut Machine, h: &mut impl KludgeHooks, index: u32) -> u32 {
    let target = m.r32(index.wrapping_mul(4).wrapping_add(TABLE));
    if m.faulted() {
        return 0;
    }
    match target {
        0x4_4EE0 => factions(m, h),
        0x4_4EFD => reputation(m),
        0x4_4F3A => half_month(m),
        0x4_4F5C => sheet(m, h),
        0x4_5B41 => toggle_d6_1(m),
        0x4_5B60 => toggle_d6_8(m),
        0x4_5B7F => {
            let _ = monster(m, h);
        }
        0x4_5C6B => quest_debug(m, h),
        0 => {
            m.bound_stop();
            return 0;
        }
        t => return h.call(m, t, &[1]),
    }
    0
}

/// 44EE0: 1D739 (faction.c).
pub fn factions(m: &mut Machine, h: &mut impl KludgeHooks) {
    h.call(m, 0x1_D739, &[]);
}

/// 44F3A: the clock [195BF4] a month on (A8C0h minutes).
pub fn half_month(m: &mut Machine) {
    let a = 0x19_5BF4;
    m.w32(a, m.r32(a).wrapping_add(0xA8C0));
}

/// 44F5C: [1940D9] bit 4 and the character sheet (3B1F3(1)).
pub fn sheet(m: &mut Machine, h: &mut impl KludgeHooks) {
    m.w8(FLAGS_D9, m.r8(FLAGS_D9) | 4);
    h.call(m, 0x3_B1F3, &[1]);
}

/// 45B41: [1940D6] bit 1 toggled.
pub fn toggle_d6_1(m: &mut Machine) {
    m.w8(0x19_40D6, m.r8(0x19_40D6) ^ 1);
}

/// 45B60: [1940D6] bit 8 toggled.
pub fn toggle_d6_8(m: &mut Machine) {
    m.w8(0x19_40D6, m.r8(0x19_40D6) ^ 8);
}

/// 44EFD: the player's +93h word a roll of 10..59 (rand % 50 + 10).
pub fn reputation(m: &mut Machine) {
    let v = (random::rand(m) as i32 % 0x32 + 0xA) as u16;
    let p = m.r32(PLAYER);
    m.w16(p.wrapping_add(0x93), v);
}

/// 45C6B: quest debugging toggled ([1940DA] bit 2); on, its message line.
pub fn quest_debug(m: &mut Machine, h: &mut impl KludgeHooks) {
    let v = m.r8(0x19_40DA) ^ 2;
    m.w8(0x19_40DA, v);
    if v & 2 != 0 {
        h.call(m, 0x7_CBA1, &[0x17_10A7]);
    }
}

/// 45B7F: a monster made by the debug list, [190CE4] counting its steps 1
/// to 7: the player's +F7h word 50h, a 293h-byte child of [195AC4]
/// (8DCE3) of kind 12h, a monster kind rand % 20 ([190CE5]) set up
/// (78566), "Picking from %s." with its name (183_0E6 + kind·4) on the
/// message line (sprintf into 1903A4, kludge.c 1C0h), then 1374D, 8DA1C
/// and 8DA4D on it.
pub fn monster(m: &mut Machine, h: &mut impl KludgeHooks) -> Option<()> {
    m.w8(DEBUG_STEP, 1);
    let p = m.r32(PLAYER);
    m.w16(p.wrapping_add(0xF7), 0x50);
    ok(m)?;
    let parent = m.r32(0x19_5AC4);
    let o = h.call(m, 0x8_DCE3, &[parent, 0, 0x293]);
    ok(m)?;
    m.w8(o, 0x12);
    ok(m)?;
    let k = (random::rand(m) as i32 % 0x14) as u32;
    m.w8(DEBUG_STEP, 2);
    m.w8(DEBUG_STEP + 1, k as u8);
    h.call(m, 0x7_8566, &[o, k]);
    ok(m)?;
    m.w8(DEBUG_STEP, 3);
    heap::mc_site(m, KLUDGE_C, 0x1C0);
    let name = m.r32(k.wrapping_mul(4).wrapping_add(0x18_30E6));
    crate::printf::sprintf_args(m, BUF, 0x17_1096, &[name])?;
    ok(m)?;
    h.call(m, 0x7_CBA1, &[BUF]);
    ok(m)?;
    for (step, addr) in [(4, 0x1_374D), (5, 0x8_DA1C), (6, 0x8_DA4D)] {
        m.w8(DEBUG_STEP, step);
        h.call(m, addr, &[o]);
        ok(m)?;
    }
    m.w8(DEBUG_STEP, 7);
    Some(())
}
