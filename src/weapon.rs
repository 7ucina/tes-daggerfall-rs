//! The hands' pictures (weapons.c): 728D2 frees the two hands' CIF
//! pictures (73EDB) and loads them again for the weapons in the player's
//! hands (+1C3h the right, side 1; +1BBh the left, side 0) with 72916.
//!
//! 72916(item, side): a weapon (+67h word 3; its kind the +69h word's byte
//! in the table at 18754C) unless the race (+43h) is past 8 - a werewolf
//! or wereboar, whose claws are kind 0Bh (0Ah below 9) - or there is no
//! item. A bow (kind 9) gets the bow's frame script 1875B7, else none, and
//! frame 0; the hand's object is the item (0 for none). The picture is
//! named by sprintf: "weapo1%02d.cif" (176166) for a weapon whose +8Ah
//! word isn't -1 and whose type isn't 10h/11h, else "weapon%02d.cif"
//! (176175) - the checker's site noted first (weapons.c lines 55h, 57h) -
//! and loaded by 6CB53 into [1A4A58 + 4 * side].
use crate::machine::Machine;

/// What the hands' pictures ask by address: 6CB53 (load a file) and
/// A0024 (free).
pub trait WeaponHooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

const PLAYER: u32 = 0x19_5BE0;
const PICTURES: u32 = 0x1A_4A58;
const FRAMES: u32 = 0x1A_4A60;
const SCRIPTS: u32 = 0x1A_4A68;
const OBJECTS: u32 = 0x1A_4A30;
const KINDS: u32 = 0x18_754C;
const BOW_SCRIPT: u32 = 0x18_75B7;
const WEAPONS_C: u32 = 0x17_615C;
const NAMED: u32 = 0x17_6166;
const UNNAMED: u32 = 0x17_6175;
const NAME: u32 = 0x19_03A4;
/// A freed pointer.
const GONE: u32 = 0x9797_9797;

/// 728D2: the hands' pictures again.
pub fn pictures(m: &mut Machine, h: &mut impl WeaponHooks) -> Option<()> {
    free(m, h);
    let p = m.r32(PLAYER);
    hand(m, h, m.r32(p + 0x1C3), 1)?;
    let p = m.r32(PLAYER);
    hand(m, h, m.r32(p + 0x1BB), 0)
}

/// 73EDB: both hands' pictures freed (weapons.c lines 21Eh, 21Fh).
pub fn free(m: &mut Machine, h: &mut impl WeaponHooks) {
    for (i, line) in [(0, 0x21E), (1, 0x21F)] {
        let at = PICTURES + 4 * i;
        let p = m.r32(at);
        if p != 0 && p != GONE {
            h.call(m, 0xA_0024, &[p, WEAPONS_C, line]);
            m.w32(at, GONE);
        }
    }
}

/// 72916(item, side): the hand's weapon and its picture.
pub fn hand(m: &mut Machine, h: &mut impl WeaponHooks, item: u32, side: u32) -> Option<()> {
    let race = |m: &Machine| m.r8(m.r32(PLAYER) + 0x43);
    let weapon = item != 0 && race(m) <= 8 && m.r16(item + 0x47 + 0x20) == 3;
    let (obj, kind) = if weapon {
        let kind = m.r8(KINDS + m.r16(item + 0x47 + 0x22) as u32) as u32;
        m.w32(SCRIPTS + 4 * side, if kind == 9 { BOW_SCRIPT } else { 0 });
        m.w32(FRAMES + 4 * side, 0);
        (item, kind)
    } else {
        m.w32(SCRIPTS + 4 * side, 0);
        (0, if race(m) < 9 { 0xA } else { 0xB })
    };
    m.w32(OBJECTS + 4 * side, obj);
    let named = obj != 0
        && m.r16(obj + 0x47 + 0x43) as i16 != -1
        && !matches!(m.r16(obj + 0x47 + 0x22), 0x10 | 0x11);
    let (line, fmt) = if named { (0x55, NAMED) } else { (0x57, UNNAMED) };
    crate::heap::mc_site(m, WEAPONS_C, line);
    crate::printf::sprintf_args(m, NAME, fmt, &[kind])?;
    if m.faulted() {
        return None;
    }
    let p = h.call(m, 0x6_CB53, &[NAME, 0]);
    m.w32(PICTURES + 4 * side, p);
    Some(())
}
