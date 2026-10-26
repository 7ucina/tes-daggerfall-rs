//! Five of the frame's small per-frame routines (1025B calls them by
//! address after the screens): none is a screen of its own.
//!
//! - 2F992: two timed flags dropped once the game's minutes pass their
//!   time ([1959FC] by [195A0C], [195A08] by [195A78]).
//! - 3CFB9 (sheet.c): the character sheet opened (3B1F3(1)) for a level
//!   gained while nothing else is up.
//! - 30D02 (qmisc.c): the ten picture slots at 195A16 drawn along the top
//!   of the view, 20h apart.
//! - 3CA57 (sheet.c): training (mode 17h): the fee checked, the skills on
//!   offer listed in the pick popup, the one picked trained.
//! - 76AF4: a dungeon's ambient sounds.
//! - 8B080 (spfx.c): a spell effect's pending step - Recall's return, or
//!   a routine waiting on the pick popup.
use crate::building::BuildingHooks;
use crate::machine::Machine;
use crate::{character, clickscreen, cstring, money, random};

// What they reach outside the port goes by address (`BuildingHooks`):
// 3B1F3 the sheet's opening, 144FB4 a picture, 69938 a sound, 3F09F a
// message box, 4AB2F time passing (main's loop reaches it the same way),
// and the pick popup's own callees.

const MODE: u32 = 0x19_6274;
const SHOWN: u32 = 0x19_6272;
const PLAYER: u32 = 0x19_5BE0;
const GAME_MINUTES: u32 = 0x19_5BF4;
/// The picture slots: ten of 10 bytes, a dword (0: empty) then the
/// picture's record (x, y, width, height words, the bytes from +0Ch).
const SLOTS: u32 = 0x19_5A16;
/// Training's state: 4D2h asking, 4D3h done, 4D4h picking.
pub const TRAINING: u32 = 0x19_0C34;
const FEE: u32 = 0x19_5D30;
/// The skills on offer (bytes, FFh-terminated) and the names' buffer.
const OFFERED: u32 = 0x19_0DE4;
const NAMES: u32 = 0x19_5C44;
const SKILL_NAMES: u32 = 0x17_CC27;
/// The uses a session of training counts, per skill (words).
const TRAINING_USES: u32 = 0x17_B4C0;
const FLAGS4: u32 = 0x19_40D4;
const FLAGS8: u32 = 0x19_40D8;
const SHEET_C: u32 = 0x17_0C67;

/// 2F992: each flag dropped once the minutes (unsigned) pass its time; a
/// time of 0 is none.
pub fn timers(m: &mut Machine) {
    for (time, flag) in [(0x19_5A0Cu32, 0x19_59FCu32), (0x19_5A78, 0x19_5A08)] {
        let t = m.r32(time);
        if t != 0 && m.r32(GAME_MINUTES) > t {
            m.w32(flag, 0);
        }
    }
}

/// 3CFB9: with a level to take up ([1940D9] bit 2), no creature about
/// ([195B14] 0), no screen up, the view mode 10h and the player's level
/// under 9: the sheet opened, forced (3B1F3(1)). None where the original
/// faults.
pub fn level_up(m: &mut Machine, h: &mut impl BuildingHooks) -> Option<()> {
    m.guard(|m| {
        if m.r8(0x19_40D9) & 4 != 0
            && m.r32(0x19_5B14) == 0
            && m.r8(MODE) == 0
            && m.r8(0x19_626F) == 0x10
            && m.r8(m.r32(PLAYER).wrapping_add(0x43)) < 9
        {
            if m.faulted() {
                return None;
            }
            h.call(m, 0x3_B1F3, &[1]);
        }
        (!m.faulted()).then_some(())
    })
    .flatten()
}

/// 76AF4: in a dungeon (area 3) with [1962A1] clear, one frame in about
/// 1640 (rand() under 14h) a sound 149h + 0..14 at the camera, volume 100.
pub fn ambience(m: &mut Machine, h: &mut impl BuildingHooks) {
    if m.r8(0x17_89FA) != 3 || m.r8(0x19_62A1) != 0 {
        return;
    }
    if (random::rand(m) as i32) < 0x14 {
        let at = m.r32(0x19_5AA4);
        let n = random::range(m, 0, 0xE).unwrap_or(0);
        h.call(m, 0x6_9938, &[(n + 0x149) as u32, at, 100]);
    }
}

/// 30D02: with no screen up, each filled slot's picture (144FB4) at y 24h,
/// the n-th drawn at x 8 + 20h n. None where the original faults.
pub fn pictures(m: &mut Machine, h: &mut impl BuildingHooks) -> Option<()> {
    m.guard(|m| pictures_body(m, h)).flatten()
}

fn pictures_body(m: &mut Machine, h: &mut impl BuildingHooks) -> Option<()> {
    if m.r8(MODE) != 0 {
        return Some(());
    }
    let mut n = 0u32;
    for i in 0..10u32 {
        if m.r32(SLOTS + i * 10) == 0 {
            continue;
        }
        let rec = m.r32(SLOTS + i * 10 + 4);
        let (w, ht) = (m.r16(rec.wrapping_add(4)) as u32, m.r16(rec.wrapping_add(6)) as u32);
        if m.faulted() {
            return None;
        }
        h.call(m, 0x14_4FB4, &[(n << 5).wrapping_add(8), 0x24, w, ht, rec.wrapping_add(0xC)]);
        if m.faulted() {
            return None;
        }
        n += 1;
    }
    Some(())
}

/// 3CA57: training, while the mode is 17h, by its state:
/// - 4D2h: from the guild's own menu ([196271] 2) done at once. Else
///   without the fee (7F2A8) the box 1C6h and done; with it, [1940D8]
///   bit 0 set, the offered skills' names copied one after another
///   (A0AD9, each with its 0) into the buffer at [195C44], an empty one
///   last, the popup opened on them (7D24F) and the state 4D4h.
/// - 4D3h: the screen and mode dropped.
/// - 4D4h: while the popup is up ([1940D4] bit 2) a pick (392AD, not
///   negative) of a skill over 50 gets the box FB6h; otherwise the fee
///   is taken (7F1E3), the time noted at the player's +209h, the skill's
///   uses raised by 10..20 times its table's count (3D01C), the colour
///   92h, the box 1465h and 3 hours pass (4AB2F(B4h)). Done after a pick
///   or once the popup is down.
///
/// Any other state does nothing. None where the original faults.
pub fn training(m: &mut Machine, h: &mut impl BuildingHooks) -> Option<()> {
    m.guard(|m| training_body(m, h)).flatten()
}

fn training_body(m: &mut Machine, h: &mut impl BuildingHooks) -> Option<()> {
    if m.r8(MODE) != 0x17 {
        return Some(());
    }
    match m.r32(TRAINING) {
        0x4D2 => {
            if m.r8(0x19_6271) == 2 {
                m.w32(TRAINING, 0x4D3);
                return Some(());
            }
            let fee = m.r32(FEE);
            if money::can_afford(m, fee) == 0 {
                h.call(m, 0x3_F09F, &[0x1C6, 1]);
                m.w32(TRAINING, 0x4D3);
                return Some(());
            }
            m.w8(FLAGS8, m.r8(FLAGS8) | 1);
            let offered = m.r32(OFFERED);
            let mut dst = m.r32(NAMES);
            let mut i = 0u32;
            loop {
                let b = m.r8(offered.wrapping_add(i));
                if m.faulted() {
                    return None;
                }
                if b == 0xFF {
                    break;
                }
                let name = m.r32(SKILL_NAMES + b as u32 * 4);
                cstring::strcpy_at(m, dst, name, 4, SHEET_C, 0x267);
                let n = cstring::strlen(m, dst);
                if m.faulted() {
                    return None;
                }
                dst = dst.wrapping_add(n).wrapping_add(1);
                i = i.wrapping_add(1);
            }
            m.w8(dst, 0);
            if m.faulted() {
                return None;
            }
            let names = m.r32(NAMES);
            clickscreen::open(m, h, names);
            if m.faulted() {
                return None;
            }
            m.w32(TRAINING, 0x4D4);
        }
        0x4D3 => {
            m.w8(SHOWN, 0);
            m.w8(MODE, 0);
        }
        0x4D4 => {
            if m.r8(FLAGS4) & 4 != 0 {
                let pick = clickscreen::run(m)?;
                if (pick as i32) > -1 {
                    let offered = m.r32(OFFERED);
                    let skill = m.r8(offered.wrapping_add(pick)) as u32;
                    let block = m.r32(PLAYER);
                    if m.r16(block.wrapping_add(skill * 6 + 0x9D)) as i16 > 0x32 {
                        if m.faulted() {
                            return None;
                        }
                        h.call(m, 0x3_F09F, &[0xFB6, 1]);
                        m.w32(TRAINING, 0x4D3);
                        return Some(());
                    }
                    if m.faulted() {
                        return None;
                    }
                    let fee = m.r32(FEE);
                    money::take_gold(m, fee)?;
                    if m.faulted() {
                        return None;
                    }
                    let block = m.r32(PLAYER);
                    m.w32(block.wrapping_add(0x209), m.r32(GAME_MINUTES));
                    let skill = m.r8(offered.wrapping_add(pick)) as u32;
                    let per = m.r16(TRAINING_USES + skill * 2) as i16 as i32;
                    let n = random::range(m, 10, 0x14).unwrap_or(10);
                    character::add_skill_uses(m, skill as i32, n.wrapping_mul(per));
                    if m.faulted() {
                        return None;
                    }
                    m.w8(0x12_B508, 0x92);
                    h.call(m, 0x3_F09F, &[0x1465, 1]);
                    m.w32(TRAINING, 0x4D3);
                    h.call(m, 0x4_AB2F, &[0xB4]);
                }
            }
            if m.r8(FLAGS4) & 4 == 0 {
                m.w32(TRAINING, 0x4D3);
            }
        }
        _ => {}
    }
    Some(())
}

/// A spell effect's pending step (spfx.c): 0 none, 1 Recall's, else a
/// routine to call with the pick popup's answer.
pub const PENDING: u32 = 0x19_5B2C;
/// Recall's anchor: the region, the area kind, the location word and the
/// dungeon's (area 2) word.
const ANCHOR_REGION: u32 = 0x1A_99FC;
const ANCHOR_AREA: u32 = 0x1A_9A04;
const ANCHOR_LOCATION: u32 = 0x1A_99F8;
const ANCHOR_INSIDE: u32 = 0x1A_9A00;
const ANCHORED: u32 = 0x18_DE20;
const ANCHOR_BLOCK: u32 = 0x18_DE14;
const SPFX_C: u32 = 0x17_6D55;

/// 8B080: with a pending step ([195B2C]) the colour is 92h and:
/// - 1, not in mode 8: with the menu's answer [196271] 1 Recall's anchor
///   is set here (the area kind [1789FA], the world's +1Bh word, the
///   region, in a dungeon (2) the camera's parent's +1Bh word) and
///   7E0FB(1); else without an anchor ([18DE20] 0) the box FA1h, else the
///   player is taken to it (876AD), 7E14E(1) and the anchor's 30h bytes
///   cleared. The step is then dropped.
/// - anything else, while the popup is up ([1940D4] bit 2): its answer
///   (392AD), when not negative, is passed to the pending routine and the
///   step dropped.
///
/// None where the original faults.
pub fn pending(m: &mut Machine, h: &mut impl BuildingHooks) -> Option<()> {
    m.guard(|m| pending_body(m, h)).flatten()
}

fn pending_body(m: &mut Machine, h: &mut impl BuildingHooks) -> Option<()> {
    let step = m.r32(PENDING);
    if step == 0 {
        return Some(());
    }
    m.w8(0x12_B508, 0x92);
    if step == 1 && m.r8(MODE) != 8 {
        if m.r8(0x19_6271) == 1 {
            let area = m.r8(0x17_89FA) as u32;
            m.w32(ANCHOR_AREA, area);
            m.w32(ANCHOR_LOCATION, m.r16(m.r32(0x19_5AC4).wrapping_add(0x1B)) as u32);
            m.w32(ANCHOR_REGION, m.r8(0x19_6268) as u32);
            let inside = if area == 2 {
                m.r16(m.r32(m.r32(0x19_5AA4).wrapping_add(0x43)).wrapping_add(0x1B)) as u32
            } else {
                0
            };
            m.w32(ANCHOR_INSIDE, inside);
            if m.faulted() {
                return None;
            }
            h.call(m, 0x7_E0FB, &[1]);
        } else if m.r32(ANCHORED) == 0 {
            h.call(m, 0x3_F09F, &[0xFA1, 1]);
        } else {
            let to = [m.r32(ANCHOR_REGION), m.r32(ANCHOR_AREA), m.r32(ANCHOR_LOCATION), m.r32(ANCHOR_INSIDE)];
            h.call(m, 0x8_76AD, &to);
            h.call(m, 0x7_E14E, &[1]);
            cstring::memset_at(m, ANCHOR_BLOCK, 0, 0x30, SPFX_C, 0x53E, 0x30);
        }
        if m.faulted() {
            return None;
        }
        m.w32(PENDING, 0);
    } else if m.r8(0x19_40D4) & 4 != 0 {
        let r = clickscreen::run(m)?;
        if (r as i32) > -1 {
            h.call(m, m.r32(PENDING), &[r]);
            if m.faulted() {
                return None;
            }
            m.w32(PENDING, 0);
        }
    }
    Some(())
}
