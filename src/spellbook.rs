//! pickbook.c and runspell.c: casting from the spellbook - the book's
//! frame (4193C: the list of the player's spells, browsing one, choosing
//! one to cast), the spell-point price of the chosen spell (its cost, a
//! quarter for a name marked '$', nothing for the werebeast's change,
//! three quarters under an item's favourable sky - 42380), and the ready
//! spell (5AE5F): cast at once on the caster, or held for a target
//! ([195B48] touch, [195B40] at range or area); runspell.c's key for
//! casting the last spell again (5B24C with its search 5B206) and the
//! active spells' icons once a frame (5CB47, which also ends the player's
//! own effect-23h spells and drops the attributes back to their maximums
//! when no spell is on them). The screen, the input and the casting
//! itself are hooks (`BookHooks`, `IconHooks`). 5B6AE (a resistance sum)
//! has no caller anywhere in the program: dead code (lastports.rs).

use crate::cstring::{memcpy_at, strcpy_at, strlen};
use crate::disease::{ScheduleHooks, shapechange};
use crate::heap::{alloc, mc_site, release};
use crate::machine::Machine;
use crate::object::{create_child, delete_tree, find_item, new_id, post_order, swap};
use crate::picklist::{self, PickHooks};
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
    /// 69938: a sound.
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32);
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
pub fn frame(m: &mut Machine, h: &mut impl ShelfHooks) -> Option<()> {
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
        close(m, h);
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
        close(m, h);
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
            press(m, h, handler)?;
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

/// The book's own screens and input beyond BookHooks (the list is never
/// drawn, so PickHooks' blit is not reached from here).
pub trait ShelfHooks: BookHooks + PickHooks {
    /// A button handler the port does not run (37856 the name entry,
    /// 39993 the icon button).
    fn button(&mut self, m: &mut Machine, handler: u32);
    /// 3F09F: the message box with text `id` (EDX `flag`).
    fn help(&mut self, m: &mut Machine, id: u32, flag: u32);
    /// 42F0F: whether key `code` is down.
    fn key(&mut self, m: &mut Machine, code: u32) -> u32;
    /// 7CB4F: a line on the message bar.
    fn not_ready(&mut self, m: &mut Machine, text: u32);
    /// 6CB53: load the picture file `name`; its memory.
    fn load(&mut self, m: &mut Machine, name: u32) -> u32;
    /// The keyboard interrupt letting go of the key [142309] that 41D27
    /// waits on (the hook clears it).
    fn release_key(&mut self, m: &mut Machine);
    /// 12B136: the mouse read again (the hook ends with [12AC00] clear).
    fn mouse(&mut self, m: &mut Machine);
    /// 3B1F3 (1) back to the spellmaker, and the item window's unported
    /// callees (926AD runs ported, invwin): 92349 its drawing; as `addr`
    /// with its arguments.
    fn back(&mut self, m: &mut Machine, addr: u32, args: &[u32]);
}

const LIST_COUNT: u32 = 0x19_0D64;
const FLAGS4: u32 = 0x19_40D4;
const FLAGS8: u32 = 0x19_40D8;
const MODE: u32 = 0x19_6274;
const SCREEN_COPY: u32 = 0x19_96F8;
const BOOK_PIC: u32 = 0x19_5BE8;
const MASK_PIC: u32 = 0x19_5B58;
const FREED: u32 = 0x9797_9797;

/// 41672: list the object `o` if it is a spell (kind 9): "cost name"
/// (170DEFh) from its record at +47h: a name marked '$' after its end
/// costs a quarter, one starting '!' is listed without the '!' (both at
/// full cost when the mark is missing); added to the book's list
/// (8CCC8) and noted at 190DE4 + 4 x [190D64]++.
pub fn list_spell(m: &mut Machine, o: u32) -> Option<()> {
    if m.r8(o) != 9 {
        return Some(());
    }
    let rec = o + 0x47;
    let name = rec + 0x2F;
    let marked = |m: &Machine| m.r8(rec.wrapping_add(strlen(m, name)).wrapping_add(0x30)) == b'$';
    if m.r8(name) == b'!' || marked(m) {
        let mut cost = spell_cost(m, rec, m.r32(PLAYER))?;
        if marked(m) {
            cost >>= 2;
            mc_site(m, PICKBOOK_C, 0x3E);
            sprintf_args(m, 0x19_03A4, 0x17_0DEF, &[cost as u32, name])?;
        } else {
            mc_site(m, PICKBOOK_C, 0x41);
            sprintf_args(m, 0x19_03A4, 0x17_0DEF, &[cost as u32, rec + 0x30])?;
        }
    } else {
        mc_site(m, PICKBOOK_C, 0x44);
        let cost = spell_cost(m, rec, m.r32(PLAYER))?;
        sprintf_args(m, 0x19_03A4, 0x17_0DEF, &[cost as u32, name])?;
    }
    picklist::add(m, BOOK_LIST, 0x19_03A4, 0);
    let n = m.r16(LIST_COUNT);
    m.w16(LIST_COUNT, n.wrapping_add(1));
    m.w32(LISTED.wrapping_add((n as i16 as i32 as u32).wrapping_mul(4)), o);
    Some(())
}

/// 42112: the book's list: the player's spellbook (the item 1Bh/0) - 0
/// without one, or with an empty one unless the player's block +40h has
/// bit 4 - set up (8CA9A, undrawn) with each spell under it (41672,
/// post-order) and, with that bit, those under the player's first
/// kind-1Ch child. None listed: the list freed and message 0Ch, 0; else
/// [1940D8] bit 0 cleared, [1940D4] bit 4 set, 1.
pub fn list_book(m: &mut Machine, h: &mut impl ShelfHooks) -> Option<u32> {
    m.w16(LIST_COUNT, 0);
    let book = find_item(m, m.r32(PLAYER_OBJ), 0x1B, 0);
    if book == 0 {
        return Some(0);
    }
    if m.r32(book + 0x3F) == 0 && m.r16(m.r32(PLAYER) + 0x40) & 4 == 0 {
        return Some(0);
    }
    picklist::setup(
        m,
        h,
        BOOK_LIST,
        [0x1B, 0x1E, 0x6F],
        [0x83, 0x90, 0x1D, 8, 0xF, 0x90, 0x96, 8, 0xF, 0x90, 0x2D, 9, 0x68],
        [0x92, 0x92, 0xF4, 0x72],
        0,
    );
    list_under(m, m.r32(book + 0x3F))?;
    if m.r16(m.r32(PLAYER) + 0x40) & 4 != 0 {
        let mut o = m.r32(m.r32(PLAYER_OBJ) + 0x3F);
        while o != 0 {
            if m.r8(o) == 0x1C {
                list_under(m, m.r32(o + 0x3F))?;
                break;
            }
            o = m.r32(o + 0x37);
            if m.faulted() {
                return None;
            }
        }
    }
    if m.r16(LIST_COUNT) == 0 {
        picklist::free(m, BOOK_LIST);
        h.help(m, 0xC, 1);
        return Some(0);
    }
    m.w8(FLAGS8, m.r8(FLAGS8) & 0xFE);
    m.w8(FLAGS4, m.r8(FLAGS4) | 4);
    Some(1)
}

fn list_under(m: &mut Machine, first: u32) -> Option<()> {
    let mut ok = true;
    post_order(m, first, &mut |m, o| {
        if ok && list_spell(m, o).is_none() {
            ok = false;
        }
        0
    });
    if !ok || m.faulted() {
        return None;
    }
    Some(())
}

/// 4204E (by 420AF, 420CE, 420F0 for slots 0-2): the help text of the
/// browsed spell's effect in `slot` (39224 + 4B0h), unless the slot is
/// empty (type FFh); [195F30] notes the slot, [1940D5] bit 0 set.
pub fn effect_help(m: &mut Machine, h: &mut impl ShelfHooks, slot: u32) {
    let rec = m.r32(crate::spell::COST_RECORD);
    if m.r8(rec.wrapping_add((slot as i16 as i32 as u32).wrapping_mul(2))) == 0xFF {
        return;
    }
    m.w16(0x19_5F30, slot as u16);
    m.w8(0x19_40D5, m.r8(0x19_40D5) | 1);
    let id = crate::spellmaker::effect_text(m, slot).wrapping_add(0x4B0) as u16 as i16 as i32 as u32;
    h.help(m, id, 1);
}

/// 422B1: delete the browsed spell (its object, the record's owner at
/// -47h) and list the book again; the book closed when nothing is left.
pub fn delete_spell(m: &mut Machine, h: &mut impl ShelfHooks) -> Option<()> {
    let o = m.r32(crate::spell::COST_RECORD).wrapping_sub(0x47);
    delete_tree(m, o)?;
    picklist::free(m, BOOK_LIST);
    if list_book(m, h)? == 0 {
        close(m, h);
    }
    Some(())
}

/// 422EE (`up`) / 42337: swap the browsed spell with the one before (+3Bh)
/// or after (+37h) it, if any (8E152), and list the book again.
pub fn move_spell(m: &mut Machine, h: &mut impl ShelfHooks, up: bool) -> Option<()> {
    let o = m.r32(crate::spell::COST_RECORD).wrapping_sub(0x47);
    let other = m.r32(o.wrapping_add(if up { 0x3B } else { 0x37 }));
    if other != 0 {
        swap(m, o, other);
        picklist::free(m, BOOK_LIST);
        list_book(m, h)?;
    }
    Some(())
}

/// The book's buttons (the table at 17B6D0) the port runs.
pub fn press(m: &mut Machine, h: &mut impl ShelfHooks, handler: u32) -> Option<()> {
    match handler {
        0x4_20AF => effect_help(m, h, 0),
        0x4_20CE => effect_help(m, h, 1),
        0x4_20F0 => effect_help(m, h, 2),
        0x4_22B1 => delete_spell(m, h)?,
        0x4_22EE => move_spell(m, h, true)?,
        0x4_2337 => move_spell(m, h, false)?,
        0x4_1D27 => close(m, h)?,
        _ => h.button(m, handler),
    }
    Some(())
}

fn free_pic(m: &mut Machine, at: u32, line: u32) {
    let p = m.r32(at);
    if p != 0 && p != FREED {
        release(m, p, PICKBOOK_C, line);
        m.w32(at, FREED);
    }
}

/// 41D27: close the book: its list freed (when [1940D4] bit 4 says it
/// is up), the key and the mouse let go, the mode 0, the pictures and
/// the saved screen freed; back to the spellmaker ([1940D8] bit 20h,
/// 3B1F3), the inventory (bit 80h, the item window 926AD) or the game
/// ([187CA8] = 1). None where the window's object work faults.
pub fn close(m: &mut Machine, h: &mut impl ShelfHooks) -> Option<()> {
    if m.r8(FLAGS4) & 4 != 0 {
        m.w8(FLAGS4, m.r8(FLAGS4) & 0xFB);
        picklist::free(m, BOOK_LIST);
    }
    if m.r8(0x14_2309) != 0 {
        h.release_key(m);
    }
    while m.r8(BUTTONS) != 0 {
        h.mouse(m);
    }
    m.w8(FLAGS8, m.r8(FLAGS8) & 0xFD);
    m.w8(MODE, 0);
    free_pic(m, BOOK_PIC, 0xDE);
    free_pic(m, MASK_PIC, 0xDF);
    free_pic(m, SCREEN_COPY, 0xE0);
    m.w8(0x19_6272, 0);
    let f = m.r8(FLAGS8);
    if f & 0x20 != 0 {
        m.w8(FLAGS8, f & 0xDF);
        h.back(m, 0x3_B1F3, &[1]);
    } else if f & 0x80 != 0 {
        m.w8(FLAGS8, f & 0x7F);
        let (a, b) = (m.r32(0x19_5D38), m.r8(0x19_6288) as u32);
        crate::invwin::open(m, &mut Window(h), 2, a, b)?;
    } else {
        m.w8(0x18_7CA8, 1);
    }
    Some(())
}

/// The item window's callees (invwin 926AD) from the book's hooks: the
/// input read 12B136 (`mouse`), the refusal box 3EC2A (`notice`), sounds,
/// the rest by address (`back`).
struct Window<'a, H>(&'a mut H);

impl<H: ShelfHooks> crate::inventory::InvHooks for Window<'_, H> {
    fn break_item(&mut self, m: &mut Machine, item: u32) -> Option<()> {
        self.0.back(m, 0x9_6F95, &[item]);
        Some(())
    }
    fn message(&mut self, m: &mut Machine, id: u32, flag: u32) {
        self.0.back(m, 0x3_F09F, &[id, flag]);
    }
    fn quest_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.back(m, addr, args);
        0
    }
    fn remove_effect(&mut self, m: &mut Machine, effect: u32) {
        self.0.back(m, 0x8_A4E4, &[effect]);
    }
    fn start_spell(&mut self, m: &mut Machine, obj: u32) {
        self.0.back(m, 0x5_AFD5, &[obj]);
    }
}

impl<H: ShelfHooks> crate::inventory::EquipHooks for Window<'_, H> {
    fn sound(&mut self, m: &mut Machine, id: u32, at: u32, volume: u32) {
        BookHooks::sound(self.0, m, id, at, volume);
    }
}

impl<H: ShelfHooks> crate::itemgen::ItemHooks for Window<'_, H> {
    fn magic_item(&mut self, m: &mut Machine, item: u32, arg: u32) {
        self.0.back(m, 0x6_0430, &[item, arg]);
    }
    fn artifact(&mut self, m: &mut Machine, item: u32, arg: u32) {
        self.0.back(m, 0x6_077F, &[item, arg]);
    }
    fn book(&mut self, m: &mut Machine, item: u32, kind: u32) {
        self.0.back(m, 0x5_F75B, &[item, kind]);
    }
}

impl<H: ShelfHooks> crate::invuse::ActionHooks for Window<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            0x12_B136 => self.0.mouse(m),
            0x3_EC2A => self.0.notice(m, args[0], args[1]),
            _ => self.0.back(m, addr, args),
        }
        0
    }
}

/// 417C8: open the book: 1 at once in the spellmaker's view of it (the
/// previous mode 5, the mode 8); 0 while creatures are about ([195D7C] >
/// 0). Asked for (`forced`, or in the game, mode 0, by key 1Ch): refused
/// before the recovery time is up ("You are not ready yet"); else the
/// list made (none: 0) and the book set up - casting ([1940D4] bit 80h),
/// the screen saved (FA00h bytes), the mode 5, its pictures loaded, a
/// sound. Then whether the mode is 5.
pub fn open(m: &mut Machine, h: &mut impl ShelfHooks, forced: u32) -> Option<u32> {
    if m.r8(0x19_626F) == 5 && m.r8(MODE) == 8 {
        return Some(1);
    }
    if m.r32(0x19_5D7C) as i32 > 0 {
        return Some(0);
    }
    if forced as u16 != 0 || (m.r8(MODE) == 0 && h.key(m, 0x1C) != 0) {
        if m.r32(RECOVERY) != 0 {
            let text = m.r32(0x18_4876);
            h.not_ready(m, text);
            return Some(0);
        }
        h.font(m, 4);
        m.w8(FLAGS8, m.r8(FLAGS8) & 0xFE);
        if list_book(m, h)? == 0 {
            return Some(0);
        }
        m.w8(FLAGS4, m.r8(FLAGS4) | 0x80);
        m.w8(0x18_7CA8, 0);
        m.w8(FLAGS8, m.r8(FLAGS8) | 2);
        let copy = alloc(m, 0xFA00, PICKBOOK_C, 0x65);
        m.w32(SCREEN_COPY, copy);
        let screen = m.r32(0x14_3550);
        memcpy_at(m, copy, screen, 0xFA00, PICKBOOK_C, 0x66, 4);
        m.w8(MODE, 5);
        let p = h.load(m, 0x17_0DF7);
        m.w32(BOOK_PIC, p);
        let p = h.load(m, 0x17_0E04);
        m.w32(MASK_PIC, p);
        m.w8(0x19_6272, 1);
        let source = m.r32(SOUND_SOURCE);
        h.sound(m, 0xED, source, 100);
    }
    Some((m.r8(MODE) == 5) as u32)
}

/// 5A91A: cast the spell whose byte +49h is `id` from the game's spell
/// list ([195B04], 59h-byte records, the first named one; the search has
/// no end - None where it runs off memory): a kind-9 copy with a fresh
/// id under the sound source's parent, readied (5AE5F; deleted when done
/// with). Its cost (3A0C0).
pub fn cast_listed(m: &mut Machine, h: &mut impl BookHooks, id: u32) -> Option<u32> {
    let parent = m.r32(m.r32(SOUND_SOURCE).wrapping_add(0x43));
    let o = create_child(m, parent, 0, 0x59)?;
    let mut k = 0u32;
    loop {
        let rec = m.r32(0x19_5B04).wrapping_add(k.wrapping_mul(0x59));
        if m.r8(rec.wrapping_add(0x2F)) != 0 && m.r8(rec.wrapping_add(0x49)) as u32 == id {
            break;
        }
        if m.faulted() {
            return None;
        }
        k = k.wrapping_add(1);
    }
    m.w8(o, 9);
    let fresh = new_id(m, m.r32(m.r32(0x19_5AC4).wrapping_add(0x1F)) >> 16);
    m.w32(o + 0x1F, fresh);
    let rec = m.r32(0x19_5B04).wrapping_add(k.wrapping_mul(0x59));
    memcpy_at(m, o + 0x47, rec, 0x59, 0x17_57F4, 0x67, 4);
    let cost = spell_cost(m, o + 0x47, m.r32(PLAYER))?;
    if ready(m, h, o)? != 0 {
        delete_tree(m, o)?;
    }
    Some(cost as u32)
}

/// The id of the spell last readied (5AE5F sets it), FFFFh for none.
pub const LAST_SPELL: u32 = 0x18_5C14;
/// The spell 5B24C's search found (5B206 notes it).
pub const FOUND: u32 = 0x19_5B50;
const RUNSPELL_C: u32 = 0x17_57F4;
const ALREADY_LOADED: u32 = 0x17_57FF;
const NO_SPELLBOOK: u32 = 0x17_5820;
const NO_POINTS_AGAIN: u32 = 0x17_5837;

/// 5B24C: cast the last spell again (the key 1Dh, from 425F2): refused
/// while a spell is held ("You already have a spell loaded") or none was
/// readied yet ([185C14] = FFFFh, silently) or the player carries no
/// spellbook (item 1Bh/0); else the spellbook's spells are walked (8E3F7,
/// 5B206 noting each kind-9 object whose id byte matches [185C14] - the
/// last one met wins) and the price is what the last cast still owes
/// ([195F62]): refused when the spell points and the free pool together
/// fall short; else the spell is practised (3A2AD), the free pool pays
/// first - but the points pay the whole price all the same, as in the
/// book's cast - and a kind-9 copy with a fresh id under the sound
/// source's parent is readied (5AE5F; deleted when done with). 1 when cast,
/// 0 when refused. The search's result is not checked: with no match the
/// copy is made from address 47h (kept). None where it faults.
pub fn recast(m: &mut Machine, h: &mut impl BookHooks) -> Option<u32> {
    m.guard(|m| recast_(m, h))?
}

fn recast_(m: &mut Machine, h: &mut impl BookHooks) -> Option<u32> {
    if m.r32(HELD_AIMED) != 0 || m.r32(HELD_TOUCH) != 0 {
        h.say(m, ALREADY_LOADED);
        return Some(0);
    }
    if m.r16(LAST_SPELL) == 0xFFFF {
        return Some(0);
    }
    let first = m.r32(m.r32(PLAYER_OBJ).wrapping_add(0x3F));
    let book = find_item(m, first, 0x1B, 0);
    if book == 0 {
        h.say(m, NO_SPELLBOOK);
        return Some(0);
    }
    m.w32(FOUND, 0);
    let spells = m.r32(book + 0x3F);
    // 5B206
    post_order(m, spells, &mut |m, o| {
        if m.r8(o) == 9 && m.r8(o.wrapping_add(0x90)) as u16 == m.r16(LAST_SPELL) {
            m.w32(FOUND, o);
        }
        0
    });
    if m.faulted() {
        return None;
    }
    // fixes::RECAST_MISSING_SPELL: the spell gone from the book, nothing to
    // cast (the original readies a copy made from address 47h)
    if m.r32(FOUND) == 0 && m.fix(&crate::fixes::RECAST_MISSING_SPELL) {
        m.w16(LAST_SPELL, 0xFFFF);
        return Some(0);
    }
    let rec = m.r32(FOUND).wrapping_add(0x47);
    let mut price = m.r16(OWED) as i16 as i32;
    let block = m.r32(PLAYER);
    let points = (m.r16(block.wrapping_add(0x8D)) as i16 as i32).wrapping_add(m.r32(FREE_POINTS) as i32);
    if points < price {
        h.say(m, NO_POINTS_AGAIN);
        return Some(0);
    }
    practice(m, rec, 1);
    let free = m.r32(FREE_POINTS) as i32;
    if free != 0 {
        if price > free {
            price = price.wrapping_sub(free);
            m.w32(FREE_POINTS, 0);
        } else {
            m.w32(FREE_POINTS, free.wrapping_sub(price) as u32);
            m.w16(OWED, 0);
        }
    }
    let points = m.r32(PLAYER).wrapping_add(0x8D);
    m.w16(points, m.r16(points).wrapping_sub(price as u16));
    let parent = m.r32(m.r32(SOUND_SOURCE).wrapping_add(0x43));
    let copy = create_child(m, parent, 0, 0x59)?;
    m.w8(copy, 9);
    let id = new_id(m, m.r32(m.r32(0x19_5AC4).wrapping_add(0x1F)) >> 16);
    m.w32(copy + 0x1F, id);
    memcpy_at(m, copy + 0x47, rec, 0x59, RUNSPELL_C, 0x1BB, 4);
    if ready(m, h, copy)? != 0 {
        delete_tree(m, copy)?;
    }
    Some(1)
}

/// 5CB47's picture (XnGine CD20E).
pub trait IconHooks {
    /// CD20E: draw the active-effect icon `frame` at (x, y).
    fn icon(&mut self, m: &mut Machine, x: u32, y: u32, frame: u32);
}

/// The icons counted this frame (5CB47).
pub const ICONS: u32 = 0x19_9D6C;
/// Set while the player has spells on them.
const ICONS_UP: u32 = 0x19_9D71;
/// The icons' x positions, twelve words.
const ICON_X: u32 = 0x18_5CEC;
/// The address of the view's flags word (bit 0: the wide view).
const VIEW_FLAGS: u32 = 0x19_5BF8;
/// The view's picture header (+2: its height).
const VIEW: u32 = 0x19_5B68;
/// The BIOS clock's low byte.
const TICKS: u32 = 0x46C;

/// 5CB47: the active spells' icons, once a frame: each kind-9 object
/// among the player object's children counts as one icon, twelve to a
/// row 18h apart (x from the table at 185CEC, 23h further in the wide
/// view); a spell cast by someone else goes on the bottom row instead
/// (its x taken modulo eleven in the wide view), its picture byte +48h
/// (from C8h on, picture Ah). A spell whose every effect has at most one
/// round left blinks with the BIOS clock (bit 3 of 46Ch: off, it counts
/// but nothing is drawn). The player's own spell of effect 23h with no
/// second effect ends there (8A4E4), uncounted, unless the block's +219h
/// is set. With no icon counted, the eight attributes +20h.. drop back to
/// their maximums +30h.. where above them. None where it faults.
pub fn effect_icons(m: &mut Machine, h: &mut impl IconHooks) -> Option<()> {
    m.guard(|m| effect_icons_(m, h))?
}

fn effect_icons_(m: &mut Machine, h: &mut impl IconHooks) -> Option<()> {
    m.w32(ICONS, 0);
    if m.r32(m.r32(PLAYER_OBJ).wrapping_add(0x3F)) == 0 {
        return Some(());
    }
    let mut o = m.r32(m.r32(PLAYER_OBJ).wrapping_add(0x3F));
    m.w8(ICONS_UP, 1);
    while o != 0 {
        if m.faulted() {
            return None;
        }
        if m.r8(o) != 9 {
            o = m.r32(o.wrapping_add(0x37));
            continue;
        }
        let other = m.r32(o.wrapping_add(0x2F)) != m.r32(PLAYER_OBJ);
        if other {
            m.w8(ICONS_UP, 1);
        }
        let rec = o.wrapping_add(0x47);
        let mut ending = true;
        for i in 0..3 {
            if m.r8(rec.wrapping_add(2 * i)) != 0xFF && m.r16(rec.wrapping_add(2 * i + 0x4A)) > 1 {
                ending = false;
                break;
            }
        }
        let wide = m.r16(m.r32(VIEW_FLAGS)) & 1 != 0;
        let per_row = if wide && other { 0xB } else { 0xC };
        let n = m.r32(ICONS) as i32;
        let slot = n.wrapping_rem(per_row) as u32;
        let mut x = m.r16(ICON_X.wrapping_add(slot.wrapping_mul(2))) as u32;
        if wide {
            x += 0x23;
        }
        let mut y = n.wrapping_div(0xC).wrapping_mul(0x18).wrapping_add(0x10) as u32;
        if ending && m.r8(TICKS) & 8 == 0 {
            m.w32(ICONS, m.r32(ICONS).wrapping_add(1));
            o = m.r32(o.wrapping_add(0x37));
            continue;
        }
        if other {
            y = if wide { 0xB1 } else { (m.r16(m.r32(VIEW).wrapping_add(2)) as u32).wrapping_sub(0x16) };
        } else if m.r8(rec) == 0x23 && m.r8(rec.wrapping_add(2)) == 0xFF && m.r32(m.r32(PLAYER).wrapping_add(0x219)) == 0
        {
            let next = m.r32(o.wrapping_add(0x37));
            crate::effect::end_effect(m, o)?;
            o = next;
            continue;
        }
        let pic = m.r8(rec.wrapping_add(0x48));
        h.icon(m, x, y, if pic >= 0xC8 { 0xA } else { pic as u32 });
        m.w32(ICONS, m.r32(ICONS).wrapping_add(1));
        o = m.r32(o.wrapping_add(0x37));
    }
    // a link past the memory: the original stopped at that read
    if m.faulted() {
        return None;
    }
    if m.r32(ICONS) == 0 {
        for i in 0..8 {
            let at = m.r32(PLAYER).wrapping_add(2 * i);
            if m.r16(at.wrapping_add(0x20)) as i16 > m.r16(at.wrapping_add(0x30)) as i16 {
                m.w16(at.wrapping_add(0x20), m.r16(at.wrapping_add(0x30)));
            }
        }
    }
    Some(())
}

/// The element and target pictures (rows 28h apart, 280h per picture).
pub const KINDS: u32 = 0x19_5B58;
/// The spell icons: 20 across, 16 x 16 each, rows 140h apart.
pub const ICON_SHEET: u32 = 0x19_5B88;
const EFFECT_NAMES: u32 = 0x18_2686;
const SUB_NAMES: u32 = 0x18_2752;

/// XnGine CD20E: spell icon `frame` (word) of the sheet at [195B88] - 16
/// x 16 at ((frame % 20) * 16, frame / 20 * 16), the offsets words -
/// copied to (x, y) a dword at a time.
pub fn icon(m: &mut Machine, x: u32, y: u32, frame: u32) -> Option<()> {
    m.guard(|m| {
        let mut edi = x
            .wrapping_add(m.r32(crate::screen::ROWS.wrapping_add(y.wrapping_mul(4))))
            .wrapping_add(m.r32(crate::screen::SCREEN));
        let f = frame as u16;
        let (q, r) = (f / 0x14, f % 0x14);
        let mut esi = ((r << 4) as u32).wrapping_add(q.wrapping_mul(0x1400) as u32).wrapping_add(m.r32(ICON_SHEET));
        for _ in 0..0x10 {
            for _ in 0..4 {
                let v = m.r32(esi);
                m.w32(edi, v);
                esi = esi.wrapping_add(4);
                edi = edi.wrapping_add(4);
                if m.faulted() {
                    return None;
                }
            }
            esi = esi.wrapping_add(0x130);
            edi = edi.wrapping_add(0x130);
        }
        Some(())
    })
    .flatten()
}

/// 41E7D: the page of the spell `record` browsed - its icon, element and
/// target pictures, name, and each effect's name with its subtype's
/// (centred, 26h apart).
pub fn page(m: &mut Machine, record: u32) -> Option<()> {
    m.guard(|m| page_body(m, record)).flatten()
}

fn page_body(m: &mut Machine, rec: u32) -> Option<()> {
    use crate::screen::{SCREEN, text_centred_in, text_in};
    m.w8(crate::screen::COLOUR, 0x91);
    icon(m, 0xAC, 0x20, m.r8(rec.wrapping_add(0x48)) as u32)?;
    let pic = |m: &Machine, k: u32| m.r32(KINDS).wrapping_add((m.r8(rec.wrapping_add(k)) as u32).wrapping_mul(0x280));
    let src = pic(m, 6).wrapping_add(0x18);
    crate::image::copy_block(m, src, m.r32(SCREEN).wrapping_add(0x28F6), 0x10, 0x10, 0x28)?;
    let src = pic(m, 7);
    crate::image::copy_block(m, src, m.r32(SCREEN).wrapping_add(0x28CD), 0x18, 0x10, 0x28)?;
    text_in(m, rec.wrapping_add(0x2F), 0x94, 0x14, 0x91, 0x8D)?;
    for i in 0..3u32 {
        let t = m.r8(rec.wrapping_add(2 * i)) as u32;
        if t == 0xFF {
            continue;
        }
        let y = 0x26 * i as i32;
        text_centred_in(m, m.r32(EFFECT_NAMES.wrapping_add(4 * t)), 0xDB, y + 0x3F, 0x91, 0x8D)?;
        let sub = m.r8(rec.wrapping_add(2 * i + 1)) as u32;
        if sub == 0xFF {
            continue;
        }
        let name = m.r32(SUB_NAMES.wrapping_add(t * 0x30).wrapping_add(4 * sub));
        if name != 0 {
            text_centred_in(m, name, 0xDB, y + 0x4B, 0x91, 0x8D)?;
        }
    }
    if m.faulted() {
        return None;
    }
    Some(())
}
