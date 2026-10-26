//! The item maker's screen (itemmakr.c 56004, its opening 55E35, drawing
//! 562A1 and closing 561D8): ITEM00I0.IMG shaded onto the screen (CB552),
//! the chosen category's tab from ITEM01I0.IMG, the gold, the item's name,
//! its cost and points, the two lists of chosen enchantments (positive on
//! the left, negative on the right), and the clicks. The item lists (95D2C,
//! 934F6), the pick list (392AD) and the buttons' handlers are hooks; the
//! enchantment rules are item.rs's.
use crate::heap::mc_site;
use crate::item::{self, ItemHooks};
use crate::machine::Machine;
use crate::printf::{itoa, sprintf_args};
use crate::screen::{self, text_in};
use crate::{charsheet, cstring, heap, input, money};

/// What the screen reaches by address: 6CB53 (a file loaded: its name
/// and 0; the block returned), 135E90, 95D2C (the item list, its cell
/// table), 934F6 (an item's cell: the object, the row, the table), 392AD
/// (the open pick list run: the entry chosen or negative), the pick
/// list's handler [195B7C] (the entry's byte), 12B136 (the mouse read),
/// 97101 (the object), 4F3F6, 69938 (sound, source, volume), a button's
/// handler (its number), and the spins on escape (56073, 560F0, 561E6),
/// each standing for the keyboard interrupt letting the key go.
pub trait MakerHooks: ItemHooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

const MODE: u32 = 0x19_6274;
const PREV_MODE: u32 = 0x19_626F;
const SHOWN: u32 = 0x19_6272;
const PAUSED: u32 = 0x18_7CA8;
const FLAGS_D4: u32 = 0x19_40D4;
const FLAGS_D8: u32 = 0x19_40D8;
/// The background (ITEM00I0.IMG, no header) and the tabs (ITEM01I0.IMG,
/// 51h x 9 each).
pub const BACKGROUND: u32 = 0x19_5BE8;
pub const TABS: u32 = 0x19_5B58;
/// The category shown (a byte) and the categories' item lists.
pub const CATEGORY: u32 = 0x1A_A5F9;
pub const CATEGORIES: u32 = 0x19_59D8;
const LIST: u32 = 0x1A_A57C;
const LIST_TOP: u32 = 0x1A_A560;
/// The item being made (its name first, its capacity a word at +3Dh) and
/// its object.
pub const ITEM: u32 = 0x19_9908;
pub const OBJECT: u32 = 0x19_990C;
/// The rows of the two lists: the enchantment shown on each (FFh ends).
pub const LEFT_ROWS: u32 = 0x19_0CEE;
pub const RIGHT_ROWS: u32 = 0x19_0D02;
/// The pick list's handler.
pub const PICKED: u32 = 0x19_5B7C;
/// The buttons: x0, y0, x1, y1 (signed words, exclusive) and a handler,
/// 0Ch bytes each, 14h of them.
pub const BUTTONS: u32 = 0x18_5AF4;
const BUF: u32 = 0x19_03A4;
const ITEMMAKR_C: u32 = 0x17_56A3;
const MOUSE: u32 = 0x12_AC00;
const HELD: u32 = 0x19_6279;
const ESCAPE: u32 = input::KEYS + 1;
const SOUND_SOURCE: u32 = 0x19_5AA4;
const WORK: u32 = 0x19_5C44;
const FREED: u32 = 0x9797_9797;
/// The spins on escape still down.
pub const SPIN_PICKED: u32 = 0x5_6073;
pub const SPIN_CANCEL: u32 = 0x5_60F0;
pub const SPIN_CLOSE: u32 = 0x5_61E6;

fn s16(v: u32) -> u32 {
    v as u16 as i16 as i32 as u32
}

/// The spin at `at` while escape is down: the hook lets it go; left down
/// the original spins for ever (None).
fn key_wait(m: &mut Machine, h: &mut impl MakerHooks, at: u32) -> Option<()> {
    if m.r8(ESCAPE) != 0 {
        h.call(m, at, &[]);
    }
    (m.r8(ESCAPE) == 0).then_some(())
}

/// 567CA: category `n` - 0Fh shown, if it has an item list.
pub fn category(m: &mut Machine, n: u32) {
    let k = n.wrapping_sub(0xF);
    if m.r32(CATEGORIES.wrapping_add(k.wrapping_mul(4))) != 0 {
        m.w8(CATEGORY, k as u8);
        m.w32(LIST, m.r32(CATEGORIES + (k & 0xFF) * 4));
        m.w32(LIST_TOP, 0);
    }
}

/// 55F0F: nothing chosen: no item, the lists and the choices cleared.
pub fn reset(m: &mut Machine) {
    m.w32(0x19_0BE4, 0);
    m.w32(0x19_0BE8, 0);
    m.w32(OBJECT, 0);
    m.w32(ITEM, 0);
    m.w32(LIST_TOP, 0);
    cstring::memset_at(m, item::SIDE, 0xFFFF_FFFF, 10, ITEMMAKR_C, 0x4D, 0x80);
    cstring::memset_at(m, LEFT_ROWS, 0xFFFF_FFFF, 0x1E, ITEMMAKR_C, 0x4E, 4);
    cstring::memset_at(m, RIGHT_ROWS, 0xFFFF_FFFF, 0x1E, ITEMMAKR_C, 0x4F, 4);
    cstring::memset_at(m, 0x19_9868, 0xFFFF_FFFF, 0x78, ITEMMAKR_C, 0x50, 0x78);
    cstring::memset_at(m, item::PAIRS, 0, 0x28, ITEMMAKR_C, 0x51, 0x28);
    cstring::memset_at(m, item::PRESET, 0, 10, ITEMMAKR_C, 0x52, 10);
}

/// 55E35: 1 while a message box is up over the item maker ([19626F] 0Ah
/// under mode 8). Otherwise, with `kind` nonzero, open it: the kind noted
/// (a word, [190D68]), the game not paused, [1940D8] bit 4 set and bit 1
/// cleared, mode 0Ah, ITEM00I0.IMG, ITEM01I0.IMG and SPELLS.STD loaded,
/// shown 1, category 0 and nothing chosen. 1 while the mode is 0Ah.
pub fn open(m: &mut Machine, h: &mut impl MakerHooks, kind: u32) -> u32 {
    if m.r8(PREV_MODE) == 0xA && m.r8(MODE) == 8 {
        return 1;
    }
    if kind != 0 {
        m.w16(0x19_0D68, kind as u16);
        m.w8(PAUSED, 0);
        m.w8(FLAGS_D8, m.r8(FLAGS_D8) | 4);
        m.w8(MODE, 0xA);
        let p = h.call(m, 0x6_CB53, &[0x17_567E, 0]);
        m.w32(BACKGROUND, p);
        let p = h.call(m, 0x6_CB53, &[0x17_568B, 0]);
        m.w32(TABS, p);
        let p = h.call(m, 0x6_CB53, &[0x17_5698, 0]);
        m.w32(0x19_0EE0, p);
        m.w8(SHOWN, 1);
        m.w8(FLAGS_D8, m.r8(FLAGS_D8) & 0xFE);
        category(m, 0xF);
        reset(m);
    }
    (m.r8(MODE) == 0xA) as u32
}

/// 561D8: close: once escape is let go, the game unpaused, the object
/// given back (97101) if an item was being made, mode 0, the pictures
/// freed, [1940D8] bit 4 cleared, shown 0, 4F3F6. Returns 1.
pub fn close(m: &mut Machine, h: &mut impl MakerHooks) -> Option<u32> {
    key_wait(m, h, SPIN_CLOSE)?;
    m.w8(PAUSED, 1);
    if m.r32(ITEM) != 0 {
        let o = m.r32(OBJECT);
        h.call(m, 0x9_7101, &[o]);
    }
    m.w8(MODE, 0);
    for (at, line) in [(BACKGROUND, 0x8D), (TABS, 0x8E)] {
        let p = m.r32(at);
        if p != 0 && p != FREED {
            heap::release(m, p, ITEMMAKR_C, line);
            m.w32(at, FREED);
        }
    }
    m.w8(FLAGS_D8, m.r8(FLAGS_D8) & 0xFB);
    m.w8(SHOWN, 0);
    h.call(m, 0x4_F3F6, &[]);
    Some(1)
}

/// A list's row `k` (a word): its y, the font's height [12DA44] apart
/// from 3Ch (16-bit).
fn row_y(m: &Machine, k: u32) -> i32 {
    (k as u16).wrapping_mul(m.r16(0x12_DA44)).wrapping_add(0x3C) as i16 as i32
}

/// A text drawn into the line buffer and shown at (x, y) in `colour`
/// (shadow 9Ch).
fn line(m: &mut Machine, x: i32, y: i32, colour: u8) -> Option<()> {
    text_in(m, BUF, x, y, colour, 0x9C)?;
    if m.faulted() {
        return None;
    }
    Some(())
}

/// 562A1: the category's tab at (AFh, 9 x category + 6), the gold at (46h,
/// Fh); with an item, its name at (33h, 3), its gold at (3Fh, 1Bh) and
/// "points/capacity" (1756AE) at (60h, 27h); the item list and the item's
/// cell (hooks); then in font 3 each chosen enchantment (by [190CE4]: 0 the
/// left list at x 0Ah, 1 the right at 6Ch; FFh none) in 92h, or C1h for a
/// preset: its type's name and, with a subtype, the subtype's on the next
/// row (a spell's name for the positive types 0..2) and a row left empty;
/// each row's enchantment noted in its list's rows.
pub fn draw(m: &mut Machine, h: &mut impl MakerHooks) -> Option<()> {
    let cat = m.r8(CATEGORY) as u32;
    let tabs = cat.wrapping_mul(0x2D9).wrapping_add(m.r32(TABS));
    screen::blit(m, 0xAF, (cat * 9 + 6) as i32, 0x51, 9, tabs)?;
    if m.faulted() {
        return None;
    }
    let gold = money::wealth(m);
    itoa(m, gold, BUF, 10);
    line(m, 0x46, 0xF, 0x91)?;
    let item = m.r32(ITEM);
    if item != 0 {
        text_in(m, item, 0x33, 3, 0x91, 0x9C)?;
        if m.faulted() {
            return None;
        }
        let gold = item::selection_gold(m, h);
        itoa(m, gold, BUF, 10);
        line(m, 0x3F, 0x1B, 0x91)?;
        mc_site(m, ITEMMAKR_C, 0xA1);
        let cap = m.r16(m.r32(ITEM).wrapping_add(0x3D)) as u32;
        let points = item::selection_points(m, h);
        sprintf_args(m, BUF, 0x17_56AE, &[points, cap])?;
        line(m, 0x60, 0x27, 0x91)?;
    }
    h.call(m, 0x9_5D2C, &[0x18_5B54]);
    if m.r32(ITEM) != 0 {
        let o = m.r32(OBJECT);
        h.call(m, 0x9_34F6, &[o, 0, 0x18_5B30]);
    }
    screen::font_select(m, 3);
    let (mut left, mut right) = (0u32, 0u32);
    for i in 0..10u32 {
        let side = m.r8(item::SIDE + i);
        if side == 0xFF {
            continue;
        }
        m.w8(screen::COLOUR, 0x92);
        if m.r8(item::PRESET + i) != 0 {
            m.w8(screen::COLOUR, 0xC1);
        }
        let kind = s16(m.r16(item::PAIRS + 4 * i) as u32);
        let sub = s16(m.r16(item::PAIRS + 4 * i + 2) as u32);
        let (rows, names, x, at) = if side == 0 {
            (LEFT_ROWS, 0x18_0A7A, 10, &mut left)
        } else {
            (RIGHT_ROWS, 0x18_0B0A, 0x6C, &mut right)
        };
        m.w8(rows.wrapping_add(s16(*at)), i as u8);
        m.w8(rows.wrapping_add(s16(*at)).wrapping_add(1), 0xFF);
        mc_site(m, ITEMMAKR_C, if side == 0 { 0xB3 } else { 0xC8 });
        let name = m.r32(names + kind.wrapping_mul(4));
        sprintf_args(m, BUF, 0x17_56B6, &[name])?;
        let c = m.r8(screen::COLOUR);
        line(m, x, row_y(m, *at), c)?;
        *at = at.wrapping_add(1);
        if sub == 0xFFFF_FFFF {
            *at = at.wrapping_add(1);
            continue;
        }
        m.w8(rows.wrapping_add(s16(*at)).wrapping_add(1), i as u8);
        m.w8(rows.wrapping_add(s16(*at)).wrapping_add(2), 0xFF);
        let text = if side == 0 {
            if (kind as i32) < 3 {
                mc_site(m, ITEMMAKR_C, 0xBD);
                let id = m.r8(m.r32(0x18_5875u32.wrapping_add(kind.wrapping_mul(4))).wrapping_add(sub));
                crate::text::spell_name(m, id)
            } else {
                mc_site(m, ITEMMAKR_C, 0xBF);
                m.r32(m.r32(0x18_57A1u32.wrapping_add(kind.wrapping_mul(4))).wrapping_add(sub.wrapping_mul(4)))
            }
        } else if m.r16(item::PAIRS + 4 * i) == 0 {
            mc_site(m, ITEMMAKR_C, 0xD2);
            m.r32(0x18_30E6u32.wrapping_add(sub.wrapping_mul(4)))
        } else {
            mc_site(m, ITEMMAKR_C, 0xD4);
            m.r32(m.r32(0x18_58ABu32.wrapping_add(kind.wrapping_mul(4))).wrapping_add(sub.wrapping_mul(4)))
        };
        sprintf_args(m, BUF, 0x17_56B9, &[text])?;
        let c = m.r8(screen::COLOUR);
        line(m, x, row_y(m, *at), c)?;
        *at = at.wrapping_add(2);
    }
    Some(())
}

/// 56004: the item maker's frame: with it open (55E35), 135E90, the
/// background shaded on (CB552), font 4, the drawing (562A1), font 3.
/// With the pick list open ([1940D4] bit 4) it runs (392AD): an entry
/// chosen (not negative) goes, once escape is let go and the mouse's
/// buttons too, to the handler [195B7C] as its byte in the work buffer
/// (+FA00h), and the frame ends. Otherwise escape closes the maker (561D8)
/// unless the pick list answered -2 (then escape is waited out); with no
/// pick list, a click (nothing held before) on each of the 14h buttons
/// whose rectangle holds the mouse (strictly inside) sounds CBh and runs
/// its handler.
pub fn frame(m: &mut Machine, h: &mut impl MakerHooks) -> Option<()> {
    m.guard(|m| frame_body(m, h)).flatten()
}

fn frame_body(m: &mut Machine, h: &mut impl MakerHooks) -> Option<()> {
    if open(m, h, 0) == 0 {
        return Some(());
    }
    h.call(m, 0x13_5E90, &[]);
    m.w8(screen::COLOUR, 0x92);
    charsheet::shade_copy(m, m.r32(BACKGROUND))?;
    if m.faulted() {
        return None;
    }
    screen::font_select(m, 4);
    draw(m, h)?;
    screen::font_select(m, 3);
    let mut pick = 0u32;
    if m.r8(FLAGS_D4) & 4 != 0 {
        pick = h.call(m, 0x3_92AD, &[]);
        if s16(pick) as i32 > -1 {
            key_wait(m, h, SPIN_PICKED)?;
            while m.r8(MOUSE) != 0 {
                h.call(m, 0x12_B136, &[]);
            }
            m.w8(MOUSE + 2, 0);
            let v = m.r8(m.r32(WORK).wrapping_add(s16(pick)).wrapping_add(0xFA00)) as u32;
            let handler = m.r32(PICKED);
            h.call(m, handler, &[v]);
            while m.r8(MOUSE) != 0 {
                h.call(m, 0x12_B136, &[]);
            }
            m.w8(MOUSE + 2, 0);
            return Some(());
        }
    }
    let cancelled = s16(pick) as i32 == -2;
    if !cancelled && m.r8(ESCAPE) != 0 {
        close(m, h)?;
    } else if cancelled {
        key_wait(m, h, SPIN_CANCEL)?;
    }
    if m.r8(FLAGS_D4) & 4 != 0 || m.r8(MOUSE) == 0 || m.r8(HELD) != 0 {
        return Some(());
    }
    for i in 0..0x14u32 {
        let b = BUTTONS + i * 0xC;
        let w = |m: &Machine, at: u32| m.r16(b + at) as i16;
        let (mx, my) = (m.r16(MOUSE + 4) as i16, m.r16(MOUSE + 6) as i16);
        if mx > w(m, 0) && mx < w(m, 4) && my > w(m, 2) && my < w(m, 6) {
            let source = m.r32(SOUND_SOURCE);
            h.call(m, 0x6_9938, &[0xCB, source, 0x64]);
            let handler = m.r32(b + 8);
            h.call(m, handler, &[i]);
        }
    }
    Some(())
}
