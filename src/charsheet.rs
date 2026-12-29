//! The character sheet (char.c 3B59E and its texts 3B6CF / 3C81C): the
//! background INFO00I0.IMG shaded onto the screen (XnGine CB552), the
//! paper doll (58E15, a hook), font 4, and the texts: the name, the class,
//! the level, the race, the gold, the health, the fatigue, the eight
//! attributes coloured by how they stand to their maxima, the doll's
//! figure copied back from its buffer, the encumbrance and, while points
//! are being spent ([1940D9] bit 4), the points left on their picture.
//! Then a key closes the sheet (3B436) and a click on one of the 23
//! buttons at 17B506 runs its handler (hooks). The skill buttons' list
//! (3BDB0, its rows 3C010 and the raised flags 3C3A8) is built here and
//! shown by the message box (a hook) over the sheet drawn again.
use crate::heap::mc_site;
use crate::machine::Machine;
use crate::printf::{itoa, sprintf_args};
use crate::screen::{self, text_centred_in, text_in};

/// The sheet's hooks: what it opens, the doll, and what a key or a
/// button does.
pub trait SheetHooks {
    /// 3B1F3: open the sheet (`forced` 0: only if a key asked); 1 while
    /// it is open.
    fn open(&mut self, m: &mut Machine, forced: u32) -> u32;
    /// 58E15(x, y): the paper doll.
    fn doll(&mut self, m: &mut Machine, x: u32, y: u32);
    /// 3B436: close the sheet.
    fn close(&mut self, m: &mut Machine);
    /// 69938: a sound.
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32);
    /// A button's handler, called with its number.
    fn button(&mut self, m: &mut Machine, handler: u32, n: u32);
    /// XnGine CDD81(n): the palette.
    fn palette(&mut self, m: &mut Machine, n: u32);
    /// 3EC2A(text, flag): the message box (it waits for a click).
    fn notice(&mut self, m: &mut Machine, text: u32, flag: u32);
}

const PLAYER: u32 = 0x19_5BE0;
const CLASS: u32 = 0x19_5BEC;
const BACKGROUND: u32 = 0x19_5BE8;
/// The shading table CB552 takes its dark pixels from (its row 14h).
pub const SHADES: u32 = 0x13_6915;
const DOLL: u32 = 0x19_5B64;
const POINTS_PIC: u32 = 0x19_5B5C;
const POINTS_LEFT: u32 = 0x19_0D64;
const POINTS_Y: u32 = 0x19_0D6A;
/// [1940D9] bit 4: the attributes are being raised.
const MODE: u32 = 0x19_40D9;
/// A bonus to strength shown (not while points are being spent).
const BONUS: u32 = 0x19_5A08;
const RACE_NAMES: u32 = 0x17_CBF3;
/// The buttons: x0, y0, x1, y1 (words, exclusive) and a handler, 0Ch
/// bytes each; 0Dh..14h are the attributes'.
const BUTTONS: u32 = 0x17_B506;
const BUF: u32 = 0x19_03A4;
const CHAR_C: u32 = 0x17_0C67;
const LONG_FMT: u32 = 0x17_0C6F;
const PAIR_FMT: u32 = 0x17_0C73;
const PLAYER_OBJ: u32 = 0x19_5AA0;
const SOUND_SOURCE: u32 = 0x19_5AA4;

/// CB552: the 320 x 200 picture `pic` (no header) over the whole screen
/// (the rows end to end, the pitch not used): a byte above 0Fh drawn, the
/// others darken what is there through row 14h of the table at [136915].
/// A picture already freed (97979797h: a click on the sheet in the very
/// frame Escape closed it, which the original reads past its memory for)
/// draws nothing.
pub fn shade_copy(m: &mut Machine, pic: u32) -> Option<()> {
    if pic == 0x9797_9797 {
        return Some(());
    }
    m.guard(|m| {
        let table = m.r32(SHADES).wrapping_add(0x1400);
        let dst = m.r32(screen::SCREEN);
        for i in 0..64000u32 {
            let s = m.r8(pic.wrapping_add(i));
            let d = m.r8(dst.wrapping_add(i));
            let v = if s > 0xF { s } else { m.r8(table.wrapping_add(d as u32)) };
            m.w8(dst.wrapping_add(i), v);
            if m.faulted() {
                return;
            }
        }
    })
}

fn sx(v: u16) -> u32 {
    v as i16 as i32 as u32
}

fn text(m: &mut Machine, s: u32, x: i32, y: i32) -> Option<()> {
    text_in(m, s, x, y, 0x91, 0x8D)
}

/// 3B6CF: the sheet's texts (all with shadow 8Dh; 91h unless said):
/// the name (29h, 4), the class's name (2Eh, 18h), the level (2Dh, 22h),
/// the race (29h, 0Eh), the gold and letters of credit (7F349: 27h,
/// 2Ch), health and fatigue centred ("%d/%d": 48h, 40h; 4Dh, 36h), each
/// attribute centred on the attribute buttons' middle at their bottom
/// less the font's height and 2 - F0h below its maximum, 60h above -
/// (while points are spent the attributes at player +30h are both the
/// value and the maximum; else strength gets [195A08]); the doll's figure
/// from [195B64] (C0h, 1, 7Dh x C5h), the encumbrance ("%d/%d", the
/// weight carried over 4 and the limit: 5Bh, 4Ah), then 3C81C.
pub fn texts(m: &mut Machine) -> Option<()> {
    let block = m.r32(PLAYER);
    text(m, block, 0x29, 4)?;
    text(m, m.r32(CLASS).wrapping_add(0x1C), 0x2E, 0x18)?;
    let level = m.r8(block.wrapping_add(0x81)) as u32;
    itoa(m, level, BUF, 10);
    text(m, BUF, 0x2D, 0x22)?;
    let race = m.r8(block.wrapping_add(0x43)) as u32;
    text(m, m.r32(RACE_NAMES.wrapping_add(race * 4)), 0x29, 0xE)?;
    mc_site(m, CHAR_C, 0xB4);
    let gold = crate::money::wealth(m);
    sprintf_args(m, BUF, LONG_FMT, &[gold])?;
    text(m, BUF, 0x27, 0x2C)?;
    mc_site(m, CHAR_C, 0xB7);
    let block = m.r32(PLAYER);
    let w = |m: &Machine, at: u32| sx(m.r16(block.wrapping_add(at)));
    sprintf_args(m, BUF, PAIR_FMT, &[w(m, 0x7C), w(m, 0x7E)])?;
    text_centred_in(m, BUF, 0x48, 0x40, 0x91, 0x8D)?;
    mc_site(m, CHAR_C, 0xB9);
    let fatigue = (m.r16(block.wrapping_add(0x9B)) >> 6) as u32;
    sprintf_args(m, BUF, PAIR_FMT, &[fatigue, w(m, 0x20).wrapping_add(w(m, 0x28))])?;
    text_centred_in(m, BUF, 0x4D, 0x36, 0x91, 0x8D)?;
    let b = BUTTONS + 0xD * 0xC;
    let x = ((sx(m.r16(b)) as i32).wrapping_add(sx(m.r16(b + 4)) as i32) >> 1).wrapping_add(1);
    let raising = m.r8(MODE) & 4 != 0;
    let shown = block.wrapping_add(if raising { 0x30 } else { 0x20 });
    for i in 0..8u32 {
        let bonus = i == 0 && !raising;
        let at = shown.wrapping_add(2 * i);
        let mut v16 = m.r16(at);
        let mut v = sx(v16);
        if bonus {
            v16 = v16.wrapping_add(m.r16(BONUS));
            v = v.wrapping_add(m.r32(BONUS));
        }
        let max = m.r16(m.r32(PLAYER).wrapping_add(0x30 + 2 * i)) as i16;
        let colour = match (v16 as i16).cmp(&max) {
            std::cmp::Ordering::Less => 0xF0,
            std::cmp::Ordering::Greater => 0x60,
            std::cmp::Ordering::Equal => 0x91,
        };
        let bottom = m.r16(BUTTONS + (i + 0xD) * 0xC + 6);
        let y = bottom.wrapping_sub(m.r16(screen::HEIGHT)).wrapping_sub(2) as i16 as i32;
        itoa(m, v, BUF, 10);
        text_centred_in(m, BUF, x as i16 as i32, y, colour, 0x8D)?;
    }
    let doll = m.r32(DOLL);
    screen::blit_stride(m, 0xC0, 1, 0x7D, 0xC5, doll, 0)?;
    let weight = (crate::money::carried_weight(m, m.r32(PLAYER_OBJ)) as i32 >> 2) as u32;
    mc_site(m, CHAR_C, 0xDA);
    let limit = crate::money::carry_limit(m) as u32;
    sprintf_args(m, BUF, PAIR_FMT, &[weight, limit])?;
    text(m, BUF, 0x5B, 0x4A)?;
    points(m)
}

/// 3C81C: while points are being spent, their picture [195B5C] at (B0h,
/// [190D6A]) and the points left [190D64] centred on B6h below its top.
pub fn points(m: &mut Machine) -> Option<()> {
    if m.r8(MODE) & 4 == 0 {
        return Some(());
    }
    let pic = m.r32(POINTS_PIC);
    let (w, h) = (m.r16(pic.wrapping_add(4)) as i32, m.r16(pic.wrapping_add(6)) as i32);
    let y = m.r16(POINTS_Y);
    screen::picture(m, 0xB0, y as i16 as i32, w, h, pic.wrapping_add(0xC))?;
    itoa(m, sx(m.r16(POINTS_LEFT)), BUF, 10);
    let ty = y.wrapping_add(0xD).wrapping_sub(m.r16(screen::HEIGHT)).wrapping_add(1) as i16 as i32;
    text_centred_in(m, BUF, 0xB6, ty, 0x91, 0x8D)
}

/// 3B59E: the sheet's frame: when open, the background (CB552 of
/// [195BE8]), the doll at (0, 0), font 4 and the texts; a key closes the
/// sheet; with a button held (and [196279] clear) the colours become
/// 92h / 5Ch and each button the mouse is strictly inside sounds CBh and
/// runs its handler - the first twelve not while points are spent.
pub fn frame(m: &mut Machine, h: &mut impl SheetHooks) -> Option<()> {
    if h.open(m, 0) == 0 {
        return Some(());
    }
    shade_copy(m, m.r32(BACKGROUND))?;
    h.doll(m, 0, 0);
    screen::font_select(m, 4);
    texts(m)?;
    if m.r8(0x14_2309) != 0 {
        h.close(m);
    }
    if m.r8(0x12_AC00) == 0 || m.r8(0x19_6279) != 0 {
        return Some(());
    }
    m.w8(screen::COLOUR, 0x92);
    m.w8(screen::COLOUR2, 0x5C);
    for i in 0..0x17u32 {
        let b = BUTTONS + i * 0xC;
        let (x, y) = (m.r16(0x12_AC04) as i16, m.r16(0x12_AC06) as i16);
        let w = |m: &Machine, at: u32| m.r16(b + at) as i16;
        if x > w(m, 0) && x < w(m, 4) && y > w(m, 2) && y < w(m, 6) {
            if i < 0xC && m.r8(MODE) & 4 != 0 {
                continue;
            }
            let source = m.r32(SOUND_SOURCE);
            h.sound(m, 0xCB, source, 0x6E);
            let handler = m.r32(b + 8);
            h.button(m, handler, i);
        }
    }
    Some(())
}

/// Where the skill lists are built (in the work buffer), and [199644]:
/// a row of hand-to-hand (1Eh) was in it.
const LIST_AT: u32 = 0xD6D8;
const HAND_TO_HAND: u32 = 0x19_9644;
/// The message box's width.
const BOX_WIDTH: u32 = 0x17_8A08;
const WORK: u32 = 0x19_5C44;
const SKILL_NAMES: u32 = 0x17_CC27;
const SKILL_ATTRIBUTE: u32 = 0x17_CCB7;
const ATTRIBUTE_NAMES: u32 = 0x17_CCDA;
const ROW_FMT: u32 = 0x17_0CDB;
const DAMAGE_FMT: u32 = 0x17_0CC0;

/// 3C3A8: the skill's bit in the player's raised flags (+50h for the
/// first 32, +54h for the rest; the shift taken mod 32).
pub fn raised(m: &Machine, skill: u32) -> u32 {
    let block = m.r32(PLAYER);
    if (skill as i32) < 0x20 {
        m.r32(block.wrapping_add(0x50)) & 1u32.wrapping_shl(skill)
    } else {
        m.r32(block.wrapping_add(0x54)) & 1u32.wrapping_shl(skill.wrapping_sub(0x20))
    }
}

/// 3C010: the row of `skill` (a signed word) added to `buf` (A1054):
/// "FAh, name, FBh, value %, FBh, the governing attribute's short name,
/// FCh" with the colour byte after the FAh 60h for a skill `raised`,
/// else 91h; hand-to-hand marks [199644].
pub fn row(m: &mut Machine, buf: u32, skill: u32, raised: u32) -> Option<()> {
    let skill = skill as u16 as i16 as i32 as u32;
    if skill == 0x1E {
        m.w8(HAND_TO_HAND, 1);
    }
    mc_site(m, CHAR_C, 0x15D);
    let name = m.r32(SKILL_NAMES.wrapping_add(skill.wrapping_mul(4)));
    let value = sx(m.r16(m.r32(PLAYER).wrapping_add(0x9D).wrapping_add(skill.wrapping_mul(6))));
    let attribute = m.r8(SKILL_ATTRIBUTE.wrapping_add(skill)) as u32;
    let short = m.r32(ATTRIBUTE_NAMES.wrapping_add(attribute * 4));
    sprintf_args(m, BUF, ROW_FMT, &[name, value, short])?;
    m.w8(BUF + 1, if raised != 0 { 0x60 } else { 0x91 });
    crate::cstring::strcat_at(m, buf, BUF, CHAR_C, 0x15F, 4);
    Some(())
}

/// 3BDB0: a skill button's list: three skills of the class record from
/// +10h + `first` (six when `six`, a word, is not 0), each a row (3C010
/// with 3C3A8's flag); with hand-to-hand among them its damage ("%d-%d":
/// the skill at player +151h over 10 and over 5, each plus one) in 60h;
/// the last byte cut. The sheet is drawn again under it (CB552, the doll,
/// font 4, 3B6CF), the palette set (CDD81 1) and the list shown in the
/// message box (3EC2A, 1) FAh wide, the width put back to 136h after.
pub fn skills(m: &mut Machine, h: &mut impl SheetHooks, first: u32, six: u32) -> Option<()> {
    m.w8(HAND_TO_HAND, 0);
    let buf = m.r32(WORK).wrapping_add(LIST_AT);
    m.w16(BOX_WIDTH, 0xFA);
    m.w8(buf, 0);
    let n = if six as u16 != 0 { 6 } else { 3 };
    for k in 0..n {
        let at = m.r32(CLASS).wrapping_add(sx(first as u16)).wrapping_add(0x10 + k);
        let skill = m.r8(at) as u32;
        let flag = raised(m, skill);
        row(m, buf, skill, flag)?;
    }
    if m.r8(HAND_TO_HAND) != 0 {
        mc_site(m, CHAR_C, 0x147);
        let v = sx(m.r16(m.r32(PLAYER).wrapping_add(0x151))) as i32;
        sprintf_args(m, BUF, DAMAGE_FMT, &[(v / 10 + 1) as u32, (v / 5 + 1) as u32])?;
        m.w8(BUF + 1, 0x60);
        crate::cstring::strcat_at(m, buf, BUF, CHAR_C, 0x149, 4);
    }
    let len = crate::cstring::strlen(m, buf);
    m.w8(buf.wrapping_add(len).wrapping_sub(1), 0);
    shade_copy(m, m.r32(BACKGROUND))?;
    h.doll(m, 0, 0);
    screen::font_select(m, 4);
    texts(m)?;
    h.palette(m, 1);
    h.notice(m, buf, 1);
    m.w16(BOX_WIDTH, 0x136);
    Some(())
}

/// 3C0D3: the "other skills" button's list: every skill (0..22h) not
/// among the class record's twelve at +10h (A1079), in two columns - the
/// rows alternate "%s %d%% %s" formats 170CECh / 170CFDh (3C010's shape,
/// the colour byte 60h when 3C3A8's flag has a bit in its low word, else
/// 91h); with hand-to-hand among them its damage after, as 3BDB0; an odd
/// count cuts the byte before the last too. The sheet is drawn again
/// under it (CB552, the doll, font 4, 3B6CF), the palette set (CDD81 1)
/// and the list shown in the message box (3EC2A, 1) at its current width.
pub fn other_skills(m: &mut Machine, h: &mut impl SheetHooks) -> Option<()> {
    let buf = m.r32(WORK).wrapping_add(LIST_AT);
    m.w8(HAND_TO_HAND, 0);
    m.w8(buf, 0);
    let mut shown: u32 = 0;
    for skill in 0..0x23u32 {
        let class = m.r32(CLASS).wrapping_add(0x10);
        if crate::character::memchr(m, class, skill as u8, 0xC) != 0 {
            continue;
        }
        let flag = raised(m, skill);
        let left = shown & 1 != 0;
        if skill == 0x1E {
            m.w8(HAND_TO_HAND, 1);
        }
        mc_site(m, CHAR_C, if left { 0x174 } else { 0x17B });
        let name = m.r32(SKILL_NAMES.wrapping_add(skill * 4));
        let value = sx(m.r16(m.r32(PLAYER).wrapping_add(0x9D).wrapping_add(skill * 6)));
        let attribute = m.r8(SKILL_ATTRIBUTE.wrapping_add(skill)) as u32;
        let short = m.r32(ATTRIBUTE_NAMES.wrapping_add(attribute * 4));
        let fmt = if left { 0x17_0CEC } else { 0x17_0CFD };
        sprintf_args(m, BUF, fmt, &[name, value, short])?;
        m.w8(BUF + 1, if flag as u16 != 0 { 0x60 } else { 0x91 });
        crate::cstring::strcat_at(m, buf, BUF, CHAR_C, if left { 0x176 } else { 0x17D }, 4);
        shown = shown.wrapping_add(1);
    }
    if m.r8(HAND_TO_HAND) != 0 {
        mc_site(m, CHAR_C, 0x185);
        let v = sx(m.r16(m.r32(PLAYER).wrapping_add(0x151))) as i32;
        sprintf_args(m, BUF, DAMAGE_FMT, &[(v / 10 + 1) as u32, (v / 5 + 1) as u32])?;
        m.w8(BUF + 1, 0x60);
        crate::cstring::strcat_at(m, buf, BUF, CHAR_C, 0x187, 4);
    }
    if shown & 1 != 0 {
        let len = crate::cstring::strlen(m, buf);
        m.w8(buf.wrapping_add(len).wrapping_sub(2), 0);
    }
    let len = crate::cstring::strlen(m, buf);
    m.w8(buf.wrapping_add(len).wrapping_sub(1), 0);
    shade_copy(m, m.r32(BACKGROUND))?;
    h.doll(m, 0, 0);
    screen::font_select(m, 4);
    texts(m)?;
    h.palette(m, 1);
    h.notice(m, buf, 1);
    Some(())
}

/// The BIOS tick count the attribute arrows pace themselves by.
const TICKS: u32 = 0x46C;
const ARROW_TICK: u32 = 0x19_0BE4;
const ATTRIBUTE_AT: u32 = 0x19_626C;
const ATTRIBUTE_FLOOR: u32 = 0x19_0D8C;

/// 3C8B2(button): an attribute's arrow while points are being spent
/// ([1940D9] bit 4), at most every six ticks: button 15h raises the
/// attribute [19626C] (its value +20h and maximum +30h, words) by a point
/// left (POINTS_LEFT) while the maximum is under 100; any other lowers it
/// back while the maximum is above its floor at 190D8C, the point
/// returned.
pub fn arrow(m: &mut Machine, button: u32) {
    if m.r8(MODE) & 4 == 0 {
        return;
    }
    if m.r32(TICKS).wrapping_sub(m.r32(ARROW_TICK)) < 6 {
        return;
    }
    m.w32(ARROW_TICK, m.r32(TICKS));
    let at = |m: &Machine| m.r32(PLAYER).wrapping_add(m.r8(ATTRIBUTE_AT) as u32 * 2);
    let bump = |m: &mut Machine, a: u32, d: u16| m.w16(a, m.r16(a).wrapping_add(d));
    if button == 0x15 {
        if m.r16(POINTS_LEFT) == 0 || m.r16(at(m).wrapping_add(0x30)) as i16 >= 0x64 {
            return;
        }
        bump(m, POINTS_LEFT, 0xFFFF);
        bump(m, at(m).wrapping_add(0x20), 1);
        bump(m, at(m).wrapping_add(0x30), 1);
    } else {
        let floor = m.r16(ATTRIBUTE_FLOOR.wrapping_add(m.r8(ATTRIBUTE_AT) as u32 * 2)) as i16;
        if m.r16(at(m).wrapping_add(0x30)) as i16 <= floor {
            return;
        }
        bump(m, POINTS_LEFT, 1);
        bump(m, at(m).wrapping_add(0x20), 0xFFFF);
        bump(m, at(m).wrapping_add(0x30), 0xFFFF);
    }
}

/// What opening and closing the sheet reach outside the port.
pub trait SheetOpenHooks {
    /// 42F0F: whether action `a`'s key is down.
    fn key(&mut self, m: &mut Machine, a: u32) -> u32;
    /// 6CB53(name, 0): a picture file loaded; its memory.
    fn load(&mut self, m: &mut Machine, name: u32) -> u32;
    /// 69938: a sound.
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32);
    /// 3EC2A(text, flag): the message box.
    fn notice(&mut self, m: &mut Machine, text: u32, flag: u32);
    /// The keyboard interrupt letting go of the key [142309] that 3B436
    /// waits on (the hook clears it).
    fn release_key(&mut self, m: &mut Machine);
}

/// The game's mode byte (3 while the sheet is up) and the previous one.
const GAME_MODE: u32 = 0x19_6274;
const LAST_MODE: u32 = 0x19_626F;
/// The points' frame picture.
const FRAME_PIC: u32 = 0x19_9638;
const FREED: u32 = 0x9797_9797;

/// 3C5A4: the points' picture beside attribute button `n`: its row
/// [190D6A] is the button's top plus 1, and the four arrow buttons'
/// tops (17B604, 17B608, 17B610, 17B614) follow it at 0, 6, 0Dh, 13h.
pub fn points_at(m: &mut Machine, n: u32) {
    let y = m.r16(BUTTONS.wrapping_add(2).wrapping_add(n.wrapping_mul(0xC))).wrapping_add(1);
    m.w16(POINTS_Y, y);
    for (at, d) in [(0x17_B604, 0), (0x17_B608, 6), (0x17_B610, 0xD), (0x17_B614, 0x13)] {
        m.w16(at, y.wrapping_add(d));
    }
}

/// 3B1F3: open the sheet. 0 while creatures are about ([195D7C] > 0);
/// 1 at once from the inventory's view of it (the last mode 3, the mode
/// 8). Asked for (`forced`, a word, or in the game, mode 0, by action
/// 24h with no creatures): the mode 3, INFO00I0, CUST08I0 and CUST09I0
/// loaded, the points' frame centred; while points are being spent, the
/// level's health added (endurance / 10 + 7D6AE(die / 2, die) - 5, at
/// least 1) with sound 16Ch; `forced` 32h starts spending 30 points,
/// else 4..6 are drawn; the attributes kept (190D8C) to undo, the
/// points' picture beside button 0Dh. 1 while the mode is 3.
pub fn open(m: &mut Machine, h: &mut impl SheetOpenHooks, forced: u32) -> Option<u32> {
    if m.r32(0x19_5D7C) as i32 > 0 {
        return Some(0);
    }
    if m.r8(LAST_MODE) == 3 && m.r8(GAME_MODE) == 8 {
        return Some(1);
    }
    let asked = forced as u16 != 0 || (m.r8(GAME_MODE) == 0 && h.key(m, 0x24) != 0 && m.r32(0x19_5D7C) == 0);
    if asked {
        m.w8(GAME_MODE, 3);
        let p = h.load(m, 0x17_0C40);
        m.w32(BACKGROUND, p);
        let p = h.load(m, 0x17_0C4D);
        m.w32(FRAME_PIC, p);
        let p = h.load(m, 0x17_0C5A);
        m.w32(POINTS_PIC, p);
        m.w8(0x19_6272, 1);
        let f = m.r32(FRAME_PIC);
        let w = m.r16(f.wrapping_add(4));
        m.w16(0x19_5F40, 0xA0u16.wrapping_sub(w >> 1));
        let f = m.r32(FRAME_PIC);
        let ht = m.r16(f.wrapping_add(6));
        m.w16(0x19_5F3E, 0x64u16.wrapping_sub(ht >> 1));
        m.w16(0x19_5F42, m.r16(m.r32(FRAME_PIC).wrapping_add(4)));
        m.w16(0x19_5F3C, m.r16(m.r32(FRAME_PIC).wrapping_add(6)));
        if m.r8(MODE) & 4 != 0 {
            let end = m.r16(m.r32(PLAYER).wrapping_add(0x28)) as i16 as i32 / 10;
            let die = m.r8(m.r32(CLASS).wrapping_add(0x34)) as i32;
            let mut v = crate::random::range(m, die >> 1, die)?.wrapping_add(end).wrapping_sub(5);
            if v < 1 {
                v = 1;
            }
            let pl = m.r32(PLAYER).wrapping_add(0x7E);
            m.w16(pl, m.r16(pl).wrapping_add(v as u16));
            let pl = m.r32(PLAYER).wrapping_add(0x5C);
            m.w32(pl, m.r32(pl).wrapping_add(v as u32));
            let source = m.r32(SOUND_SOURCE);
            h.sound(m, 0x16C, source, 0x64);
        }
        if forced as u16 as i16 == 0x32 {
            m.w8(MODE, m.r8(MODE) | 4);
            m.w16(POINTS_LEFT, 0x1E);
        } else {
            let n = crate::random::range(m, 4, 6)?;
            m.w16(POINTS_LEFT, n as u16);
        }
        m.w32(0x19_0BE4, 0);
        let src = m.r32(PLAYER).wrapping_add(0x30);
        crate::cstring::memcpy_at(m, 0x19_0D8C, src, 0x10, CHAR_C, 0x61, 4);
        if m.stopped() {
            return None;
        }
        points_at(m, 0xD);
        m.w8(0x19_626C, 0);
        m.w8(0x18_7CA8, 0);
    }
    if m.stopped() {
        return None;
    }
    Some((m.r8(GAME_MODE) == 3) as u32)
}

/// 3B436: close the sheet: refused (the box [184225], 1; 0) while
/// points are being spent, some are left and the eight attributes sum
/// under 800; else, the key let go, the raised-skill flags cleared, the
/// creatures moving, the spending and the mode ended and the three
/// pictures freed (A0024, lines 80h..82h; marked 97979797h). 1.
pub fn close(m: &mut Machine, h: &mut impl SheetOpenHooks) -> Option<u32> {
    if m.r8(MODE) & 4 != 0 && m.r16(POINTS_LEFT) != 0 {
        let mut sum = 0i32;
        for i in 0..8 {
            let at = m.r32(PLAYER).wrapping_add(0x20 + 2 * i);
            sum = sum.wrapping_add(m.r16(at) as i16 as i32);
        }
        if sum < 0x320 {
            let text = m.r32(0x18_4225);
            h.notice(m, text, 1);
            return if m.stopped() { None } else { Some(0) };
        }
    }
    if m.r8(0x14_2309) != 0 {
        h.release_key(m);
    }
    let pl = m.r32(PLAYER);
    m.w32(pl.wrapping_add(0x54), 0);
    let pl = m.r32(PLAYER);
    let v = m.r32(pl.wrapping_add(0x54));
    m.w32(m.r32(PLAYER).wrapping_add(0x50), v);
    m.w8(0x18_7CA8, 1);
    m.w8(MODE, m.r8(MODE) & 0xFB);
    m.w8(GAME_MODE, 0);
    for (at, line) in [(BACKGROUND, 0x80), (FRAME_PIC, 0x81), (POINTS_PIC, 0x82)] {
        let p = m.r32(at);
        if p != 0 && p != FREED {
            crate::heap::release(m, p, CHAR_C, line);
            if m.stopped() {
                return None;
            }
            m.w32(at, FREED);
        }
    }
    m.w8(0x19_6272, 0);
    if m.stopped() {
        return None;
    }
    Some(1)
}

/// The info screen's picture: [195BE8], 97979797h when freed.
pub const INFO_PIC: u32 = 0x19_5BE8;

/// 4F3F6 (init.c): the character shown on the sheet's background. The
/// player's flags [1940D8] get bit 8; 6A54B(0); INFO00I0.IMG loaded
/// (6CB53) into [195BE8], shaded on (CB552), the paper doll at 0, 0
/// (58E15), the screen shown (143914(0)); the picture freed (A0024,
/// init.c line F6h) unless 0 or already 97979797h, then marked so.
pub fn info_screen(m: &mut Machine, call: &mut impl FnMut(&mut Machine, u32, &[u32]) -> u32) {
    m.w8(0x19_40D8, m.r8(0x19_40D8) | 8);
    call(m, 0x6_A54B, &[0]);
    let pic = call(m, 0x6_CB53, &[0x17_5207, 0]);
    m.w32(INFO_PIC, pic);
    call(m, 0xC_B552, &[m.r32(INFO_PIC)]);
    call(m, 0x5_8E15, &[0, 0]);
    call(m, 0x14_3914, &[0]);
    let pic = m.r32(INFO_PIC);
    if pic != 0 && pic != 0x9797_9797 {
        call(m, 0xA_0024, &[pic, 0x17_5040, 0xF6]);
        m.w32(INFO_PIC, 0x9797_9797);
    }
}
