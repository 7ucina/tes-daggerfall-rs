//! pickbook.c and runspell.c: casting from the spellbook - the book's
//! frame (4193C: the list of the player's spells, browsing one, choosing
//! one to cast), the spell-point price of the chosen spell (its cost, a
//! quarter for a name marked '$', nothing for the werebeast's change,
//! three quarters under an item's favourable sky - 42380), and the ready
//! spell (5AE5F): cast at once on the caster, or held for a target
//! ([195B48] touch, [195B40] at range or area). The screen, the input and
//! the casting itself are hooks (`BookHooks`).

use crate::cstring::{memcpy_at, strcpy_at, strlen};
use crate::disease::{ScheduleHooks, shapechange};
use crate::heap::mc_site;
use crate::machine::Machine;
use crate::object::{create_child, delete_tree, new_id};
use crate::printf::sprintf_args;
use crate::spell::spell_cost;
use crate::spellmaker::practice;

/// The werebeast's change of shape (spell 5Ch, disease::shapechange
/// 67027, run for real) reaches its callees through ScheduleHooks.
pub trait BookHooks: ScheduleHooks {
    /// 417C8: open the book (`forced` 0: only if a key asked); 1 while it
    /// is open.
    fn open(&mut self, m: &mut Machine, forced: u32) -> u32;
    /// 144FB4: draw the book's picture `pic`.
    fn picture(&mut self, m: &mut Machine, pic: u32);
    /// 7CA1F: draw the text at `text` at (x, y) in colours `a`, `b`.
    fn text(&mut self, m: &mut Machine, text: u32, x: u32, y: u32, a: u32, b: u32);
    /// 12DB50: select font `n`.
    fn font(&mut self, m: &mut Machine, n: u32);
    /// 7D53F: run the pick list `list`: the entry chosen, or -1 (still
    /// browsing), -2 (left).
    fn poll(&mut self, m: &mut Machine, list: u32) -> u32;
    /// 41E7D: draw the spell `record` browsed.
    fn show(&mut self, m: &mut Machine, record: u32);
    /// 41D27: close the book.
    fn close(&mut self, m: &mut Machine);
    /// 69938: a sound.
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32);
    /// The book's button handlers (the table at 17B6D0).
    fn button(&mut self, m: &mut Machine, handler: u32);
    /// 7CBA1: a line on the message bar.
    fn say(&mut self, m: &mut Machine, text: u32);
    /// 4BC43: event `kind` about `obj` to the running quests.
    fn broadcast(&mut self, m: &mut Machine, kind: u32, obj: u32);
    /// 5ABE6: cast the spell object `spell` on `target`.
    fn cast(&mut self, m: &mut Machine, spell: u32, target: u32, forced: u32);
}

const PLAYER_OBJ: u32 = 0x19_5AA0;
const PLAYER: u32 = 0x19_5BE0;
const SOUND_SOURCE: u32 = 0x19_5AA4;
/// The ready spell held for a touch, and for a target at range or area.
pub const HELD_TOUCH: u32 = 0x19_5B48;
pub const HELD_AIMED: u32 = 0x19_5B40;
/// Spell points still owed by the last cast, and a pool of free ones.
pub const OWED: u32 = 0x19_5F62;
pub const FREE_POINTS: u32 = 0x19_59FC;
/// Time before the next cast (5AE5F sets it).
pub const RECOVERY: u32 = 0x19_5D60;
pub const BOOK_LIST: u32 = 0x1A_9AB8;
/// The spells listed, and the entry under the cursor.
pub const LISTED: u32 = 0x19_0DE4;
pub const CURRENT: u32 = 0x1A_9AE1;
pub const LIST_ITEMS: u32 = 0x1A_9AE7;
const BUTTONS: u32 = 0x12_AC00;
const MOUSE_X: u32 = 0x12_AC04;
const MOUSE_Y: u32 = 0x12_AC06;
const BUTTON_TABLE: u32 = 0x17_B6D0;
const GAME_MINUTES: u32 = 0x19_5BF4;

/// "pickbook.c", "%d/%d", "You don't have the spell points".
const PICKBOOK_C: u32 = 0x17_0DE4;
const POINTS_FMT: u32 = 0x17_0E11;
const NO_POINTS: u32 = 0x17_0E17;
const SILENCED: u32 = 0x18_4634;
const PRESS_TO_FIRE: u32 = 0x18_42D5;

/// 4193C: the book's frame: the screen restored and the spell points
/// shown; then a spell chosen is cast (closing the book): refused when
/// the player is silenced or does not have the points (with the free
/// pool [1959FC] spent first; only while the book is for casting,
/// [1940D4] bit 80h), else the skills practised, the points taken and a
/// copy of the spell readied under the sound source's parent (deleted
/// when it is done at once). While browsing: the spell under the cursor
/// shown (renamed from the list while editing, [196270] = 2), the book
/// closed on a key or on leaving, and a click on a button runs it.
pub fn frame(m: &mut Machine, h: &mut impl BookHooks) -> Option<()> {
    if h.open(m, 0) == 0 {
        return Some(());
    }
    let (screen, saved) = (m.r32(0x14_3550), m.r32(0x19_96F8));
    memcpy_at(m, screen, saved, 0xFA00, PICKBOOK_C, 0x7B, 4);
    let pic = m.r32(0x19_5BE8);
    h.picture(m, pic);
    let block = m.r32(PLAYER);
    let (points, max) = (m.r16(block + 0x8D) as i16 as i32 as u32, m.r16(block + 0x8F) as i16 as i32 as u32);
    mc_site(m, PICKBOOK_C, 0x81);
    sprintf_args(m, 0x19_03A4, POINTS_FMT, &[points, max])?;
    h.text(m, 0x19_03A4, 0xEE, 0x14, 0x91, 0x8D);
    h.font(m, 4);
    let choice = h.poll(m, BOOK_LIST) as u16 as i16;
    if choice > -1 {
        let spell = m.r32(LISTED + 4 * m.r16(CURRENT) as u32);
        h.close(m);
        return cast_chosen(m, h, spell);
    }
    let record = m.r32(LISTED + 4 * m.r16(CURRENT) as u32).wrapping_add(0x47);
    m.w32(crate::spell::COST_RECORD, record);
    h.show(m, record);
    if m.r8(0x19_6270) == 2 {
        let entry = (m.r16(CURRENT) as u32 * 0x2C).wrapping_add(m.r32(LIST_ITEMS)).wrapping_add(4);
        strcpy_at(m, entry, record + 0x2F, 0x28, PICKBOOK_C, 0xC1);
    }
    if m.r8(0x14_2309) != 0 || choice == -2 {
        h.close(m);
    }
    if m.r8(BUTTONS) == 0 || m.r8(0x19_6279) != 0 {
        return Some(());
    }
    for i in 0..9u32 {
        let b = BUTTON_TABLE + i * 0xC;
        let (x, y) = (m.r16(MOUSE_X) as i16, m.r16(MOUSE_Y) as i16);
        if x > m.r16(b) as i16 && x < m.r16(b + 4) as i16 && y > m.r16(b + 2) as i16 && y < m.r16(b + 6) as i16 {
            let source = m.r32(SOUND_SOURCE);
            h.sound(m, 0xCD, source, 100);
            let handler = m.r32(b + 8);
            h.button(m, handler);
        }
    }
    Some(())
}

/// 4193C's cast of the chosen spell object `spell`.
fn cast_chosen(m: &mut Machine, h: &mut impl BookHooks, spell: u32) -> Option<()> {
    let block = m.r32(PLAYER);
    if m.r8(block + 0x8A) & 1 != 0 {
        let text = m.r32(SILENCED);
        h.say(m, text);
        return Some(());
    }
    if m.r8(0x19_40D4) & 0x80 == 0 {
        return Some(());
    }
    let cost = spell_cost(m, spell + 0x47, block)?;
    let percent = cost_percent(m)? as i32;
    let mut price = cost.wrapping_mul(percent) / 100;
    if m.r8(spell + 0x90) == 0x5C {
        price = 0;
    }
    let name = spell + 0x76;
    if m.r8(spell.wrapping_add(strlen(m, name)).wrapping_add(0x77)) == b'$' {
        price >>= 2;
    }
    let block = m.r32(PLAYER);
    let free = m.r32(FREE_POINTS) as i32;
    if (m.r16(block + 0x8D) as i16 as i32).wrapping_add(free) < price {
        h.say(m, NO_POINTS);
        return Some(());
    }
    m.w16(OWED, price as u16);
    m.w32(HELD_AIMED, 0);
    m.w32(HELD_TOUCH, 0);
    if free != 0 {
        if price > free {
            price = price.wrapping_sub(free);
            m.w32(FREE_POINTS, 0);
        } else {
            m.w32(FREE_POINTS, free.wrapping_sub(price) as u32);
            m.w16(OWED, 0);
        }
    }
    practice(m, spell + 0x47, 1);
    let block = m.r32(PLAYER);
    m.w16(block + 0x8D, m.r16(block + 0x8D).wrapping_sub(price as u16));
    let parent = m.r32(m.r32(SOUND_SOURCE) + 0x43);
    let copy = create_child(m, parent, 0, 0x59)?;
    m.w8(copy, 9);
    let id = new_id(m, 0x64);
    m.w32(copy + 0x1F, id);
    memcpy_at(m, copy + 0x47, spell + 0x47, 0x59, PICKBOOK_C, 0xB5, 4);
    if ready(m, h, copy)? != 0 {
        delete_tree(m, copy)?;
    }
    Some(())
}

/// 42380: the percentage of a spell's cost the player pays: 75 when an
/// item's enchantment of kind 3 (the record at block + 173h, read for
/// every item the player has in the 27 slots at block + 16Fh - always
/// the same record) matches the sky: subtype 0-3 the season's (18320A
/// by day / A8C0h), 4 the start or end of a month, 5 a quarter, 6 the
/// middle; else 100. None where the original spins for ever (subtypes
/// 7-10 with creatures about, [195B14] > 0). The record's words from
/// +43h lie inside the slots (slot 17 on), so a record in use always
/// finds a slot "filled" by itself.
pub fn cost_percent(m: &Machine) -> Option<u32> {
    let mut percent = 100;
    let t = m.r32(GAME_MINUTES);
    let day = (t / 0x5A0) & 0x1F;
    let next = (t.wrapping_add(0x1680) / 0x5A0) & 0x1F;
    let block = m.r32(PLAYER);
    let rec = block.wrapping_add(0x173);
    for i in 0..0x1Bu32 {
        if m.r32(block.wrapping_add(4 * i + 0x16F)) == 0 || m.r16(rec + 0x43) as i16 == -1 {
            continue;
        }
        for j in 0..10u32 {
            let kind = m.r16(rec + 4 * j + 0x43) as i16;
            if kind == -1 {
                break;
            }
            if kind != 3 {
                continue;
            }
            let sub = m.r16(rec + 4 * j + 0x45);
            match sub {
                0..=3 => {
                    if m.r8(0x18_320A + t / 0xA8C0) as u16 == sub {
                        percent = 75;
                    }
                }
                4 => {
                    if day == 0 || next == 0 {
                        percent = 75;
                    }
                }
                5 => {
                    if day == 8 || day == 0x18 || next == 8 || next == 0x18 {
                        percent = 75;
                    }
                }
                6 => {
                    if day == 0x10 || next == 0x10 {
                        percent = 75;
                    }
                }
                7..=10 => {
                    if m.r32(0x19_5B14) as i32 > 0 {
                        return None;
                    }
                }
                _ => {}
            }
        }
    }
    Some(percent)
}

/// 5AE5F: ready the spell object `spell` (the player its caster): the
/// werebeast's change (id 5Ch) happens at once; a silenced player
/// (unless [19629A]) readies nothing; else the recovery time is set
/// (130 - 50 x block word +22h), the quests hear of it (event 49h), and
/// by its target kind it is cast on the caster (0) or held for a touch
/// (1) or an aim (2-4, "Press button to fire spell"). 1 when it is done
/// with (the caller deletes it), 0 while held; None where the change of
/// shape faults.
pub fn ready(m: &mut Machine, h: &mut impl BookHooks, spell: u32) -> Option<u32> {
    let player = m.r32(PLAYER_OBJ);
    m.w32(spell + 0x2F, player);
    let id = m.r8(spell + 0x90);
    m.w16(0x18_5C14, id as u16);
    if id == 0x5C {
        shapechange(m, h, 0)?;
        return Some(1);
    }
    let block = m.r32(PLAYER);
    if m.r8(0x19_629A) == 0 && m.r8(block + 0x8A) & 1 != 0 {
        return Some(1);
    }
    let level = m.r16(block + 0x22) as i16 as i32;
    m.w32(RECOVERY, 0x82i32.wrapping_sub(level.wrapping_mul(0x32)) as u32);
    h.broadcast(m, 0x49, spell);
    match m.r8(spell + 0x4E) {
        0 => {
            let player = m.r32(PLAYER_OBJ);
            h.cast(m, spell, player, 0);
            Some(1)
        }
        1 => {
            let text = m.r32(PRESS_TO_FIRE);
            h.say(m, text);
            m.w32(HELD_TOUCH, spell);
            Some(0)
        }
        2..=4 => {
            let text = m.r32(PRESS_TO_FIRE);
            h.say(m, text);
            m.w32(HELD_AIMED, spell);
            Some(0)
        }
        _ => Some(1),
    }
}
