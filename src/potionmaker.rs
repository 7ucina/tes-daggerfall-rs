//! The potion maker's screen (potions.c 8F31F, its opening 8F246, closing
//! 8FC79, the offered ingredients' walk 8F9E1 and showing a recipe 90426):
//! MASK00I0.IMG shaded onto the screen (CB552), the potion's name and the
//! gold in font 4, the chosen ingredients (up to eight, two a row on the
//! right) and the offered ones (twelve shown, three a row on the left),
//! each its picture (CD1C5, a shadow 2 right and 2 down) with its name
//! centred under it, then the pick list, escape and the clicks. The rules
//! (choosing, mixing, the recipes) are potion.rs's.
//!
//! State besides potion.rs's:
//!   [1AA3E8]   the potion's name (176ED0 "Unnamed potion")
//!   [195BE8]   the background (MASK00I0.IMG, no header)
//!   1A9B9C     per chosen ingredient drawn: its slot (words)
//!   [196274]   byte 1 while the maker is up; [196272] shown
use crate::heap;
use crate::input;
use crate::itemgen::ItemHooks;
use crate::machine::Machine;
use crate::potion::{self, CHOSEN, CHOSEN_COUNT, FIRST_SHOWN, IDENTITY, OFFERED, OFFERED_COUNT};
use crate::printf::itoa;
use crate::screen::{self, text_centred_in, text_in};
use crate::{charsheet, cstring, objwalk};

/// What the screen reaches by address: 6CB53 (a file loaded: its name and
/// 0), 135D00 (a picture record: the archive, the record, -1), 3F09F (a
/// message: the record, 1), 392AD (the pick list run: what was picked),
/// 69938 (a sound: CBh, the source, 64h), a button's handler (the
/// button's offset, 0Ch a button), 9046D / 90572 (a recipe checked and
/// made: the recipe's item), 3EC2A (a notice: the text, 1), and the spin
/// on escape in 8FC79 ([`SPIN_CLOSE`]), standing for the keyboard
/// interrupt letting the key go.
pub trait PotionHooks: ItemHooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

const MODE: u32 = 0x19_6274;
const PREV_MODE: u32 = 0x19_626F;
const SHOWN: u32 = 0x19_6272;
pub const NAME: u32 = 0x1A_A3E8;
pub const BACKGROUND: u32 = 0x19_5BE8;
/// Per chosen ingredient drawn, its slot (a word).
pub const SLOTS: u32 = 0x1A_9B9C;
/// The recipes' items (the pick list's entries).
pub const RECIPE_ITEMS: u32 = 0x19_0BE4;
/// Checked by the frame with nothing offered and nothing chosen.
pub const RECIPE_COUNT: u32 = 0x1A_A3E0;
/// The buttons: x0, y0, x1, y1 (signed words, exclusive) and a handler,
/// 0Ch bytes each, five of them.
pub const BUTTONS: u32 = 0x18_7FE0;
const BUF: u32 = 0x19_03A4;
const POTIONS_C: u32 = 0x17_6E94;
const PLAYER: u32 = 0x19_5BE0;
const PLAYER_OBJ: u32 = 0x19_5AA0;
const MOUSE: u32 = 0x12_AC00;
const HELD: u32 = 0x19_6279;
const FLAGS_D4: u32 = 0x19_40D4;
const ESCAPE: u32 = input::KEYS + 1;
const SOUND_SOURCE: u32 = 0x19_5AA4;
const FREED: u32 = 0x9797_9797;
/// The spin in 8FC79 while escape is down.
pub const SPIN_CLOSE: u32 = 0x8_FC87;

fn s16(v: u32) -> i32 {
    v as u16 as i16 as i32
}

/// 8F246: 1 while a message box is up over the maker ([19626F] 1).
/// Otherwise, with `kind` nonzero, open it: the name "Unnamed potion",
/// mode 1, MASK00I0.IMG loaded, the first shown and the count 0, shown 1,
/// nothing chosen (the identities FEh). 1 while the mode is 1.
pub fn open(m: &mut Machine, h: &mut impl PotionHooks, kind: u32) -> u32 {
    if m.r8(PREV_MODE) == 1 {
        return 1;
    }
    if kind != 0 {
        m.w32(NAME, 0x17_6ED0);
        m.w8(MODE, 1);
        let p = h.call(m, 0x6_CB53, &[0x17_6EDF, 0]);
        m.w32(BACKGROUND, p);
        m.w32(FIRST_SHOWN, 0);
        m.w16(CHOSEN_COUNT, 0);
        m.w8(SHOWN, 1);
        cstring::memset_at(m, CHOSEN, 0, 0x20, POTIONS_C, 0x9C, 0x20);
        cstring::memset_at(m, IDENTITY, 0xFE, 8, POTIONS_C, 0x9D, 8);
    }
    (m.r8(MODE) == 1) as u32
}

/// 8FC79: close: once escape is let go, mode 0, the background freed,
/// shown 0. Returns 1. None while escape stays down (the original spins).
pub fn close(m: &mut Machine, h: &mut impl PotionHooks) -> Option<u32> {
    if m.r8(ESCAPE) != 0 {
        h.call(m, SPIN_CLOSE, &[]);
    }
    if m.r8(ESCAPE) != 0 {
        return None;
    }
    m.w8(MODE, 0);
    let p = m.r32(BACKGROUND);
    if p != 0 && p != FREED {
        heap::release(m, p, POTIONS_C, 0x167);
        m.w32(BACKGROUND, FREED);
    }
    m.w8(SHOWN, 0);
    Some(1)
}

/// 90426: show recipe `item`: the colour 92h; made (90572) when 9046D
/// allows it, else the notice 176EFB.
pub fn show_recipe(m: &mut Machine, h: &mut impl PotionHooks, item: u32) {
    m.w8(screen::COLOUR, 0x92);
    if h.call(m, 0x9_046D, &[item]) != 0 {
        h.call(m, 0x9_0572, &[item]);
    } else {
        h.call(m, 0x3_EC2A, &[0x17_6EFB, 1]);
    }
}

/// CD1C5: the w x h picture at `src` (rows 100h apart) at (x, y), unclipped
/// (the rows 140h apart from row y's start [142950 + 4y]): each nonzero
/// byte drawn and a 9Ch shadow two rows down and two right. None where it
/// faults.
pub fn picture_shadowed(m: &mut Machine, x: u32, y: u32, w: u32, h: u32, src: u32) -> Option<()> {
    m.guard(|m| {
        let mut dst = x
            .wrapping_add(m.r32(screen::ROWS.wrapping_add(y.wrapping_mul(4))))
            .wrapping_add(m.r32(screen::SCREEN));
        let mut src = src;
        let mut rows = h;
        loop {
            let (mut s, mut d, mut n) = (src, dst, w);
            loop {
                let v = m.r8(s);
                if m.faulted() {
                    return;
                }
                if v != 0 {
                    m.w8(d, v);
                    m.w8(d.wrapping_add(0x282), 0x9C);
                    if m.faulted() {
                        return;
                    }
                }
                s = s.wrapping_add(1);
                d = d.wrapping_add(1);
                n = n.wrapping_sub(1);
                if n == 0 {
                    break;
                }
            }
            src = src.wrapping_add(0x100);
            dst = dst.wrapping_add(0x140);
            rows = rows.wrapping_sub(1);
            if rows == 0 {
                break;
            }
        }
    })
}

/// An ingredient's picture: 135D00 of its item's picture word (+32h: the
/// archive above bit 7, the record below), the record's picture +0Ch.
fn picture_of(m: &mut Machine, h: &mut impl PotionHooks, item: u32) -> u32 {
    let w = m.r16(item.wrapping_add(0x32)) as u32;
    let rec = h.call(m, 0x13_5D00, &[w >> 7, w & 0x7F, 0xFFFF_FFFF]);
    m.r32(rec.wrapping_add(0xC))
}

/// The picture `p` (w +4, h +6 words, the pixels at p + [p+0Eh]) at
/// (x, y) by CD1C5.
fn draw_picture(m: &mut Machine, p: u32, x: u32, y: u32) -> Option<()> {
    let w = m.r16(p.wrapping_add(4)) as u32;
    let h = m.r16(p.wrapping_add(6)) as u32;
    let src = p.wrapping_add(m.r32(p.wrapping_add(0xE)));
    picture_shadowed(m, x, y, w, h, src)
}

fn done(r: Option<()>, m: &Machine) -> Option<()> {
    r?;
    if m.faulted() {
        return None;
    }
    Some(())
}

/// 8F9E1: an object offered (one of kind 2, not chosen, its item +43h -1,
/// an ingredient (+2Ah bit 0), fewer than 200h offered): noted; drawn when
/// among the twelve shown from the first ([1AA3DC]): its picture centred
/// on (38h col + 1Ch, 26h row + 2Ah), its name centred on (38h col + 1Eh,
/// 26h row + 3Ah, 5 lower in the middle column) in 91h on 9Ch. Offered
/// ones before the first only counted.
pub fn offer(m: &mut Machine, h: &mut impl PotionHooks, obj: u32) -> Option<()> {
    if m.r8(obj) != 2 {
        return Some(());
    }
    for i in 0..8u32 {
        if m.r32(CHOSEN + 4 * i) == obj {
            return Some(());
        }
    }
    let item = obj.wrapping_add(0x47);
    if s16(m.r16(item.wrapping_add(0x43)) as u32) != -1 || m.r16(item.wrapping_add(0x2A)) & 1 == 0 {
        return Some(());
    }
    let count = m.r32(OFFERED_COUNT);
    if count as i32 >= 0x200 {
        return Some(());
    }
    m.w32(OFFERED.wrapping_add(count.wrapping_mul(4)), obj);
    let first = m.r32(FIRST_SHOWN);
    let rel = s16((count as u16).wrapping_sub(first as u16) as u32);
    if (count as i32) < first as i32 {
        m.w32(OFFERED_COUNT, count.wrapping_add(1));
        return Some(());
    }
    if rel < 0xC {
        let (row, col) = (rel / 3, rel % 3);
        let p = picture_of(m, h, item);
        let w = m.r16(p.wrapping_add(4)) as i32;
        let ht = m.r16(p.wrapping_add(6)) as i32;
        let x = (col * 0x38 + 0x1C).wrapping_sub(w >> 1);
        let y = (row * 0x26 + 0x2A).wrapping_sub(ht >> 1);
        done(draw_picture(m, p, x as u32, y as u32), m)?;
        let off = if col == 1 { 5 } else { 0 };
        let ty = (row * 0x26 + 0x3A + off) as i16 as i32;
        let tx = (col * 0x38 + 0x1E) as i16 as i32;
        done(text_centred_in(m, item, tx, ty, 0x91, 0x9C), m)?;
    }
    m.w32(OFFERED_COUNT, m.r32(OFFERED_COUNT).wrapping_add(1));
    Some(())
}

/// 8F31F: the potion maker's frame. With it up (8F246): the background
/// shaded on (CB552); in font 4 the potion's name at (1Fh, B9h) and the
/// gold (the player +85h) at (EBh, B9h), in 91h on 9Ch; font 3; the
/// offered ingredients gathered afresh from the player's objects (8E3F7 of
/// 8F9E1) and drawn; the chosen ones drawn, two a row, their slots noted.
/// Nothing offered, no recipes and nothing chosen: the message 22h (3F09F)
/// and the maker closed. The pick list open ([1940D4] bit 4): its answer,
/// not negative, a recipe shown (90426). Escape closes it. Then a click
/// (nothing held before): each of the five buttons holding the mouse
/// (strictly inside) sounds CBh and runs its handler; a click on a chosen
/// ingredient (its picture's 1Bh x 18h) puts it back; one on an offered
/// ingredient (1Bh x 1Bh) chooses it unless eight are chosen or one of its
/// group and kind is.
pub fn frame(m: &mut Machine, h: &mut impl PotionHooks) -> Option<()> {
    m.guard(|m| frame_body(m, h)).flatten()
}

fn frame_body(m: &mut Machine, h: &mut impl PotionHooks) -> Option<()> {
    if open(m, h, 0) == 0 {
        return Some(());
    }
    done(charsheet::shade_copy(m, m.r32(BACKGROUND)), m)?;
    screen::font_select(m, 4);
    done(text_in(m, m.r32(NAME), 0x1F, 0xB9, 0x91, 0x9C), m)?;
    let gold = m.r32(m.r32(PLAYER).wrapping_add(0x85));
    let s = itoa(m, gold, BUF, 10);
    done(text_in(m, s, 0xEB, 0xB9, 0x91, 0x9C), m)?;
    screen::font_select(m, 3);
    m.w32(OFFERED_COUNT, 0);
    cstring::memset_at(m, OFFERED, 0, 0x800, POTIONS_C, 0xB6, 0x800);
    if m.faulted() {
        return None;
    }
    let first = m.r32(m.r32(PLAYER_OBJ).wrapping_add(0x3F));
    objwalk::walk(m, first, &mut |m, o| offer(m, h, o))?;
    m.w16(CHOSEN_COUNT, 0);
    for i in 0..8u32 {
        let obj = m.r32(CHOSEN + 4 * i);
        if obj == 0 {
            continue;
        }
        let item = obj.wrapping_add(0x47);
        let p = picture_of(m, h, item);
        let n = m.r16(CHOSEN_COUNT) as u32;
        let (row, col) = (s16(n) >> 1, (n & 1) as i32);
        let w = m.r16(p.wrapping_add(4)) as i32;
        let ht = m.r16(p.wrapping_add(6)) as i32;
        let y = (row.wrapping_mul(0x26) + 0x2A).wrapping_sub(ht >> 1);
        let x = (col * 0x38 + 0xE9).wrapping_sub(w >> 1);
        done(draw_picture(m, p, x as u32, y as u32), m)?;
        let ty = (row.wrapping_mul(0x28) + 0x30) as i16 as i32;
        let tx = (col * 0x38 + 0xEC) as i16 as i32;
        done(text_centred_in(m, item, tx, ty, 0x91, 0x9C), m)?;
        let n = m.r16(CHOSEN_COUNT);
        m.w16(CHOSEN_COUNT, n.wrapping_add(1));
        m.w16(SLOTS.wrapping_add((s16(n as u32) as u32).wrapping_mul(2)), i as u16);
    }
    if m.r32(OFFERED_COUNT) == 0 && m.r32(RECIPE_COUNT) == 0 && m.r16(CHOSEN_COUNT) == 0 {
        h.call(m, 0x3_F09F, &[0x22, 1]);
        close(m, h)?;
    }
    if m.r8(FLAGS_D4) & 4 != 0 {
        let r = h.call(m, 0x3_92AD, &[]);
        if s16(r) > -1 {
            let item = m.r32(RECIPE_ITEMS.wrapping_add((s16(r) as u32).wrapping_mul(4)));
            show_recipe(m, h, item);
        }
    }
    if m.r8(ESCAPE) != 0 {
        close(m, h)?;
    }
    if m.r8(MOUSE) == 0 || m.r8(HELD) != 0 {
        return Some(());
    }
    for i in 0..5u32 {
        let b = BUTTONS + i * 0xC;
        let w = |m: &Machine, at: u32| m.r16(b + at) as i16;
        let (mx, my) = (m.r16(MOUSE + 4) as i16, m.r16(MOUSE + 6) as i16);
        if mx > w(m, 0) && mx < w(m, 4) && my > w(m, 2) && my < w(m, 6) {
            let source = m.r32(SOUND_SOURCE);
            h.call(m, 0x6_9938, &[0xCB, source, 0x64]);
            let handler = m.r32(b + 8);
            h.call(m, handler, &[i * 0xC]);
        }
    }
    let (mx, my) = (m.r16(MOUSE + 4) as i16 as i32, m.r16(MOUSE + 6) as i16 as i32);
    if mx > 0xDD && mx < 0x130 && my > 0x1E && my < 0xAB {
        let (dx, dy) = (mx - 0xDD, my - 0x1E);
        if s16((dx % 0x38) as u32) > 0x1B || s16((dy % 0x26) as u32) > 0x18 {
            return Some(());
        }
        let slot = (dx / 0x38).wrapping_add((dy / 0x26) * 2);
        let at = SLOTS.wrapping_add((s16(slot as u32) as u32).wrapping_mul(2));
        let j = s16(m.r16(at) as u32) as u32;
        m.w32(CHOSEN.wrapping_add(j.wrapping_mul(4)), 0);
        let j = s16(m.r16(at) as u32) as u32;
        m.w8(IDENTITY.wrapping_add(j), 0xFE);
        return Some(());
    }
    if !(0x10..=0x9B).contains(&mx) || !(0x1E..=0xAB).contains(&my) {
        return Some(());
    }
    let (dx, dy) = (mx - 0x10, my - 0x1E);
    if s16((dx % 0x38) as u32) > 0x1B || s16((dy % 0x26) as u32) > 0x1B {
        return Some(());
    }
    let slot = (dx / 0x38).wrapping_add((dy / 0x26) * 3);
    let n = (s16(slot as u32) as u32).wrapping_add(m.r32(FIRST_SHOWN));
    let obj = m.r32(OFFERED.wrapping_add(n.wrapping_mul(4)));
    let item = obj.wrapping_add(0x47);
    if obj == 0 || s16(m.r16(CHOSEN_COUNT) as u32) == 8 {
        return Some(());
    }
    let kind = m.r16(item.wrapping_add(0x22)) as u32;
    let group = m.r16(item.wrapping_add(0x20)) as u32;
    if potion::chosen(m, group, kind) != 0 {
        return Some(());
    }
    potion::choose(m, h, n)
}
