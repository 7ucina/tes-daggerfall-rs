//! inven.c: the inventory window's state - opening it (926AD, 922F6),
//! a frame of it (92903: the haggle's deal, the clicks on its buttons),
//! closing it (92BF7), drawing it (92ED8, which also builds the two lists
//! and prices the basket), the clicks on the equipment slots (9401E), the
//! paper doll (94324) and the list rows (94264 → 946D4 for the player's
//! own items, 945C0 for the pile's), the action buttons (info, equip,
//! remove, use; hide), the scroll arrows, the category tabs, the wagon,
//! stealing (97E4B), dropping gold (97DE2), identifying (980DF) and the
//! repairer's clock (992FA).
//!
//! State:
//!   [195D38]      dword the shop kind: 0 the plain window, 1 a shop
//!                 selling (stealing allowed), 2 the shop buying, 3 the
//!                 repairer, 4 identifying
//!   [195D44]      dword the action button lit: 1 info, 2 equip/take,
//!                 3 remove/drop, 4 use, 5 hide
//!   [1AA57C]      the left list's container: one of the four category
//!                 containers 1959D8.. (tab [1AA5F9]) or the wagon
//!   [195B20]      the right list's container (the pile, the shop's
//!                 basket, the ground); [195B34] the pile it started from;
//!                 [195DA8] the window's first pile; [1AA45C] the ground
//!                 pile 926AD made (deleted on closing when empty)
//!   [1AA55C]      the item last clicked
//!   [1AA560], [1AA564] dword the left/right list's first row shown;
//!   [1AA586], [1AA588] word the rows counted while building, kept in
//!   [1AA58A], [1AA584]; [1AA568..] the left rows shown (four, then the
//!   container itself at 1AA578), [1AA548..] the right's (1AA558)
//!   [196274]      byte 4 while the window is up
//!
//! Drawing (the pictures, text, sounds) goes through `ActionHooks::call`
//! by address; the screen copies (A1023 into [143550]) run for real.

use crate::character::{add_skill_uses, memchr};
use crate::cstring::{memcpy_at, strcpy_at};
use crate::heap::mc_site;
use crate::inventory::{PLAYER, PLAYER_ENTITY, Quests, equip, give_item, is_arrows, unequip_effects};
use crate::invuse::{ActionHooks, OTHER, SELECTED, WAGON, describe, take, use_item};
use crate::itemgen::item_of_kind;
use crate::machine::Machine;
use crate::money::{can_afford, carried_weight, flush_deletes, queue_delete, take_gold, wealth};
use crate::object::{create_child, delete_children, delete_tree, move_to, new_id, post_order, pre_order, search};
use crate::printf::{itoa, sprintf_args};
use crate::random::{rand, range};
use crate::attack::{across, with_height};
use crate::trade::{TradeHooks, basket_price, deal, offer, remark, shop_price};

pub const SHOP_KIND: u32 = 0x19_5D38;
pub const ACTION: u32 = 0x19_5D44;
/// The right list's container and the pile it started from.
pub const PILE: u32 = 0x19_5B20;
pub const PILE_ROOT: u32 = 0x19_5B34;
pub const PILE_FIRST: u32 = 0x19_5DA8;
/// The ground pile 926AD made.
pub const GROUND: u32 = 0x1A_A45C;
pub const SAVED_PILE: u32 = 0x1A_A53C;
pub const LEFT_TOP: u32 = 0x1A_A560;
pub const RIGHT_TOP: u32 = 0x1A_A564;
pub const LEFT_ROWS: u32 = 0x1A_A568;
pub const RIGHT_ROWS: u32 = 0x1A_A548;
const LEFT_N: u32 = 0x1A_A586;
pub const LEFT_TOTAL: u32 = 0x1A_A58A;
const RIGHT_N: u32 = 0x1A_A588;
const RIGHT_TOTAL: u32 = 0x1A_A584;
/// The category tab (byte) and the four category containers.
pub const TAB: u32 = 0x1A_A5F9;
pub const CONTAINERS: u32 = 0x19_59D8;
const WAGON_PICTURE: u32 = 0x1A_A5F8;
const PILE_PICTURE: u32 = 0x19_6288;
/// The screen's mode byte (4: the window is up) and the one beneath.
pub const MODE: u32 = 0x19_6274;
const UNDER: u32 = 0x19_626F;
const CAMERA: u32 = 0x19_5AA4;
const WORLD: u32 = 0x19_5AC4;
const CLOCK: u32 = 0x19_5BF4;
const REGION: u32 = 0x19_6268;
const FLAGS: u32 = 0x19_40D8;
const FLAGS6: u32 = 0x19_40D6;
const FLAGSB: u32 = 0x19_40DB;
const ASKED: u32 = 0x19_5D2C;
const OFFERED: u32 = 0x19_5D30;
const SPELL_FACTOR: u32 = 0x17_88DF;
const SHOP: u32 = 0x19_5A9C;
const INPUT: u32 = 0x12_AC00;
const MOUSE_X: u32 = 0x12_AC04;
const MOUSE_Y: u32 = 0x12_AC06;
const HELD: u32 = 0x19_6279;
/// The Escape key's byte in the keyboard table; 92BF7 waits for it to
/// clear (the keyboard interrupt does that: KEY_WAIT).
const ESCAPE: u32 = 0x14_2309;
/// The loop in 92BF7 spinning on [142309]: a hook call that must clear it.
pub const KEY_WAIT: u32 = 0x9_2C39;
const SCREEN: u32 = 0x14_3550;
const PICTURES: u32 = 0x1A_A41C;
const INVEN_C: u32 = 0x17_704C;
const TEXT: u32 = 0x19_03A4;
const WORK: u32 = 0x19_0FE4;
const INFO_BLOCK: u32 = 0x19_5A80;
const TARGET: u32 = 0x19_5AA8;
const REPAIRER: u32 = 0x19_6120;
const CELLS: u32 = 0x18_8425;
const BUTTONS: u32 = 0x18_8281;
const CARRIED: u32 = 0x19_0CA8;
const HIDDEN: u32 = 0x19_5B84;
const WEAPON_TALLY: [u32; 2] = [0x19_597C, 0x19_5980];
const HELD_WEAPON: [u32; 2] = [0x1A_A44C, 0x1A_A450];
const HELD_KIND: [u32; 2] = [0x1A_A448, 0x1A_A444];
const WEAPON_SLOTS: [u32; 2] = [0x1BB, 0x1C3];

fn sx(v: u16) -> i32 {
    v as i16 as i32
}

fn slot_at(m: &Machine, n: u32) -> u32 {
    m.r32(m.r32(PLAYER).wrapping_add(n.wrapping_mul(4)).wrapping_add(0x16F))
}

fn set_slot(m: &mut Machine, n: u32, v: u32) {
    let a = m.r32(PLAYER).wrapping_add(n.wrapping_mul(4)).wrapping_add(0x16F);
    m.w32(a, v);
}

/// CE44C: the address of the first dword equal to `v` among `n` at `p`,
/// else 0.
pub fn find_dword(m: &Machine, p: u32, v: u32, n: u32) -> u32 {
    (0..n).map(|i| p.wrapping_add(4 * i)).find(|&a| m.r32(a) == v).unwrap_or(0)
}

/// Is `o` in one of the player's 27 equipment slots (CE44C)?
fn worn(m: &Machine, o: u32) -> bool {
    find_dword(m, m.r32(PLAYER).wrapping_add(0x16F), o, 0x1B) != 0
}

fn sound<H: ActionHooks>(m: &mut Machine, h: &mut H, id: u32) {
    let at = m.r32(CAMERA);
    h.sound(m, id, at, 100);
}

fn drain_input(m: &mut Machine, h: &mut impl ActionHooks) {
    while m.r8(INPUT) != 0 && !m.faulted() {
        h.call(m, 0x12_B136, &[]);
    }
}

/// 3F09F through the trade routines' hooks.
struct Trade<'a, H>(&'a mut H);

impl<H: ActionHooks> TradeHooks for Trade<'_, H> {
    fn message(&mut self, m: &mut Machine, n: u32, k: u32) {
        self.0.call(m, 0x3_F09F, &[n, k]);
    }
}

/// The text expander's hooks (only %it comes up).
struct Text<'a, H>(&'a mut H);

impl<H: ActionHooks> crate::text::TextHooks for Text<'_, H> {
    fn hint(&mut self, m: &mut Machine, alt: u32) -> Option<u32> {
        Some(self.0.call(m, 0x1_664A, &[alt]))
    }
    fn spell_name(&mut self, m: &mut Machine) -> Option<u32> {
        Some(self.0.call(m, 0x3_7856, &[]))
    }
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.0.call(m, 0x5_0069, &[msg]);
    }
    fn quest_symbol(&mut self, m: &mut Machine, name: u32, kind: u32, other: u32) -> Option<u32> {
        Some(self.0.call(m, 0x2_CE9E, &[name, kind, other]))
    }
    fn building_npc(&mut self, m: &mut Machine, building: u32) -> u32 {
        crate::quest::building_keeper(m, building)
    }
}

/// 922CA: back to the first category and its first row.
pub fn first_tab(m: &mut Machine) {
    m.w32(LEFT_TOP, 0);
    m.w32(OTHER, m.r32(CONTAINERS));
}

/// 922F6: open the window over `pile` (shop kind `kind`, picture `pic`);
/// when it doesn't open, the pile's contents are deleted. None where the
/// object library fails.
pub fn open_over(m: &mut Machine, h: &mut impl ActionHooks, pile: u32, kind: u32, pic: u32) -> Option<()> {
    m.guard(|m| open_over_body(m, h, pile, kind, pic)).flatten()
}

fn open_over_body(m: &mut Machine, h: &mut impl ActionHooks, pile: u32, kind: u32, pic: u32) -> Option<()> {
    m.w32(PILE, pile);
    m.w32(PILE_ROOT, pile);
    m.w32(PILE_FIRST, pile);
    if open(m, h, 2, kind, pic)? == 0 {
        delete_children(m, pile)?;
    }
    Some(())
}

/// 926AD: open the window (`how` 0: from the key bound to 25h, 1: over the
/// ground, 2: over [195B20]) as shop kind `kind` with pile picture `pic`.
/// Over the ground a new pile object is made beside the camera. 1 when the
/// window is up; None where the object library fails.
fn open_body(m: &mut Machine, h: &mut impl ActionHooks, how: u32, kind: u32, pic: u32) -> Option<u32> {
    if m.r32(0x19_5D7C) as i32 >= 1 {
        return Some(0);
    }
    if m.r8(UNDER) == 4 && m.r8(MODE) == 8 {
        return Some(1);
    }
    let asked = how != 0
        || (m.r8(MODE) == 0 && h.call(m, 0x4_2F0F, &[0x25]) != 0 && m.r32(0x19_5D7C) == 0);
    if asked {
        m.w32(GROUND, 0);
        if m.r8(m.r32(PLAYER).wrapping_add(0x43)) > 8 {
            h.call(m, 0x3_EC2A, &[0x17_7063, 1]);
            return Some(0);
        }
        let how = if how == 0 { 1 } else { how };
        if kind == 0 && how == 1 {
            let cam = m.r32(CAMERA);
            let p = create_child(m, m.r32(cam.wrapping_add(0x43)), 0, 0)?;
            m.w32(PILE, p);
            m.w32(PILE_ROOT, p);
            m.w32(GROUND, p);
            m.w8(p, 0x21);
            let r = rand(m) as i32;
            let look = m.r8(0x18_7DAC + (r % 0x14) as u32) as u16;
            m.w16(p + 0x1B, 0x6C00 | look);
            m.w16(p + 0x19, 1);
            m.w8(p + 0x15, m.r8(p + 0x15) | 5);
            for off in [7, 0xB, 0xF] {
                let v = m.r32(cam.wrapping_add(off));
                m.w32(p + off, v);
            }
            let id = new_id(m, m.r32(m.r32(WORLD).wrapping_add(0x1F)) >> 16);
            m.w32(p + 0x1F, id);
        }
        drain_input(m, h);
        m.w8(0x18_7CA8, 0);
        m.w8(MODE, 4);
        m.w8(0x19_6272, 1);
        m.w32(ACTION, 2);
        m.w32(OFFERED, 0);
        m.w32(ASKED, 0);
        m.w32(LEFT_TOP, 0);
        m.w32(RIGHT_TOP, 0);
        m.w32(SHOP_KIND, kind);
        m.w8(PILE_PICTURE, pic as u8);
        m.w8(WAGON_PICTURE, pic as u8);
        h.call(m, 0x9_2349, &[]);
        weapons_held(m, 0);
        if m.faulted() {
            return None;
        }
        refresh_values(m);
        m.w8(0x19_62A9, 1);
        m.w32(SAVED_PILE, m.r32(PILE));
    }
    Some((m.r8(MODE) == 4) as u32)
}

#[doc = "As the routine above; None where it faults (a bad pointer)."]
pub fn open(m: &mut Machine, h: &mut impl ActionHooks, how: u32, kind: u32, pic: u32) -> Option<u32> {
    m.guard(|m| open_body(m, h, how, kind, pic)).flatten()
}

/// 92903: a frame of the window: open it (as 926AD(0, 0, 2)), draw it, settle a
/// haggled deal, close on Escape, and run the button or cell under a
/// click. None where an object routine fails.
fn frame_body(m: &mut Machine, h: &mut impl ActionHooks) -> Option<()> {
    if open(m, h, 0, 0, 2)? == 0 {
        return Some(());
    }
    h.call(m, 0xC_D308, &[]);
    h.call(m, 0xC_D31A, &[]);
    h.call(m, 0x13_5E90, &[]);
    draw(m, h)?;
    let v = deal(m);
    if v > 0 {
        let kind = m.r32(SHOP_KIND);
        if kind == 2 || can_afford(m, v as u32) != 0 {
            if kind == 2 {
                crate::invuse::add_gold(m, h, v as u32)?;
                drop_wagon_unless_horse(m)?;
                delete_children(m, m.r32(PILE))?;
            } else {
                let holiday = crate::calendar::holiday_today(m, m.r32(CLOCK), m.r8(REGION) as u32);
                if kind != 4 || (holiday != 0x2B && m.r8(FLAGSB) & 0x80 == 0) {
                    take_gold(m, v as u32)?;
                }
                match kind {
                    4 => mark_identified(m),
                    1 => keep_bought(m, h)?,
                    3 => mark_repairing(m),
                    _ => {}
                }
            }
        } else {
            h.call(m, 0x3_F09F, &[0x1C6, 1]);
        }
        sound(m, h, 0xCC);
    }
    if m.r8(ESCAPE) != 0 {
        close(m, h)?;
    }
    let clicked = |m: &Machine| m.r8(INPUT) != 0 && m.r8(HELD) == 0;
    if clicked(m) && m.r8(MODE) == 4 {
        let x = m.r16(MOUSE_X) as i16;
        let y = m.r16(MOUSE_Y) as i16;
        let inside = |m: &Machine, t: u32| {
            (m.r16(t) as i16) < x
                && x < m.r16(t + 4) as i16
                && (m.r16(t + 2) as i16) < y
                && y < m.r16(t + 6) as i16
        };
        let kind = m.r32(SHOP_KIND);
        for i in 0..7u32 {
            let t = BUTTONS.wrapping_add(kind.wrapping_mul(0x54)).wrapping_add(i * 0xC);
            if inside(m, t) {
                sound(m, h, 0xCB);
                let f = m.r32(t + 8);
                return dispatch(m, h, f, i, 0x1B);
            }
        }
        if clicked(m) {
            for i in 0..0x2Du32 {
                let t = CELLS + i * 0xC;
                if inside(m, t) {
                    sound(m, h, 0xCB);
                    let f = m.r32(t + 8);
                    return dispatch(m, h, f, i, 0x1B);
                }
            }
        }
    }
    Some(())
}

#[doc = "As the routine above; None where it faults (a bad pointer)."]
pub fn frame(m: &mut Machine, h: &mut impl ActionHooks) -> Option<()> {
    m.guard(|m| frame_body(m, h)).flatten()
}

/// A button's routine, called with EAX = its index, EDX = 1Bh.
fn dispatch(m: &mut Machine, h: &mut impl ActionHooks, f: u32, i: u32, edx: u32) -> Option<()> {
    match f {
        0x9_7CC9 => show_wagon(m),
        0x9_7D5A => m.w32(ACTION, 1),
        0x9_7D7C => m.w32(ACTION, 2),
        0x9_7D9E => m.w32(ACTION, 3),
        0x9_7DC0 => m.w32(ACTION, 4),
        0x9_7DE2 => drop_gold(m, h),
        0x9_2BF7 => close(m, h)?,
        0x9_7E4B => steal(m, h)?,
        0x9_7FE2 | 0x9_8093 | 0x9_80B9 => haggle(m, h),
        0x9_8008 => give_back(m, h)?,
        0x9_80DF => identify(m, h)?,
        0x9_401E => slot_click(m, h, i)?,
        0x9_4324 => doll_click(m, h)?,
        0x9_3ECD => {}
        0x9_4264 => row_click(m, h, i, edx)?,
        0x9_3EE5 => scroll_up(m, LEFT_TOP),
        0x9_3F0C => scroll_down(m, LEFT_TOP, LEFT_TOTAL),
        0x9_3F4B => scroll_up(m, RIGHT_TOP),
        0x9_3F72 => scroll_down(m, RIGHT_TOP, RIGHT_TOTAL),
        0x9_3FB1 => pick_tab(m, i),
        _ => {
            h.call(m, f, &[i, edx]);
        }
    }
    Some(())
}

/// 92BF7: close the window: the wagon back in its tab, a shop's unbought
/// basket and the plain window's lent items given back, the pictures
/// freed, the ids renumbered, the stray piles tidied and the ground pile
/// deleted when empty, the held weapons reported ("Equipping %it").
/// None where an object routine fails.
fn close_body(m: &mut Machine, h: &mut impl ActionHooks) -> Option<()> {
    let kind = m.r32(SHOP_KIND);
    if m.r32(OTHER) == m.r32(WAGON) && kind == 1 {
        pick_tab(m, 0x29);
    }
    if m.r32(PILE) == m.r32(WAGON) {
        show_wagon(m);
    }
    while m.r8(ESCAPE) != 0 && !m.faulted() {
        h.call(m, KEY_WAIT, &[]);
    }
    if m.r32(SHOP_KIND) == 0 {
        keep_bought(m, h)?;
    }
    let kind = m.r32(SHOP_KIND);
    if kind == 2 || kind == 4 || kind == 3 {
        let mut o = m.r32(m.r32(PILE_ROOT).wrapping_add(0x3F));
        while o != 0 && m.r8(o) == 2 {
            let next = m.r32(o + 0x37);
            if m.r16(o + 0x15) & 0x20 == 0 {
                give_item(m, o);
            }
            o = next;
        }
    }
    m.w8(0x19_62B1, 0);
    m.w8(0x18_7CA8, 1);
    h.call(m, 0x9_2476, &[]);
    m.w32(0x19_9768, 0);
    h.call(m, 0x3_0F39, &[]);
    settle_lent(m, h)?;
    m.w8(FLAGS, m.r8(FLAGS) | 8);
    m.w32(SPELL_FACTOR, 0x100);
    renumber_all(m);
    if m.r8(0x19_62AF) != 0 {
        m.w8(0x19_62AF, 0);
        delete_children(m, 0x19_60D9)?;
    }
    if m.r32(PILE_ROOT) == 0x19_60D9 {
        m.w32(PILE_ROOT, 0);
        m.w32(PILE, 0);
    }
    // up from the pile to the one the window started from; one that is
    // not above it walks on (to 0, then through low memory) and goes
    // round forever in the original: a pile met twice is that hang, and
    // the port gives up there (92D42; the generator stops there too)
    let mut seen = std::collections::HashSet::new();
    while m.r32(PILE) != m.r32(PILE_ROOT) {
        let p = m.r32(PILE);
        if !seen.insert(p) {
            m.bound_stop();
            return None;
        }
        let up = m.guard(|m| m.r32(p.wrapping_add(0x43)))?;
        m.w32(PILE, up);
    }
    let p = m.r32(PILE);
    if m.r8(p) == b'!' && m.r32(p.wrapping_add(0x3F)) == 0 {
        m.w8(p.wrapping_add(0x16), m.r8(p.wrapping_add(0x16)) | 2);
    }
    if m.r8(p) == b'!' {
        m.w8(p.wrapping_add(0x15), m.r8(p.wrapping_add(0x15)) | 1);
    }
    let f = m.r32(PILE_FIRST);
    if m.r8(f) == b'!' && m.r32(f.wrapping_add(0x3F)) == 0 {
        m.w8(f.wrapping_add(0x16), m.r8(f.wrapping_add(0x16)) | 2);
    }
    let after = m.r32(0x19_5ADC);
    if after != 0 {
        h.call(m, after, &[]);
    }
    let g = m.r32(GROUND);
    if g != 0 && m.r32(g.wrapping_add(0x3F)) == 0 {
        delete_tree(m, g)?;
    }
    drain_input(m, h);
    m.w8(MODE, 0);
    m.w8(0x19_6272, 0);
    m.w8(FLAGS6, m.r8(FLAGS6) & 0x7B);
    m.w8(FLAGSB, m.r8(FLAGSB) & 0x7F);
    h.call(m, 0x7_28D2, &[]);
    weapons_held(m, 1);
    for k in 0..2 {
        let w = slot_word(m, WEAPON_SLOTS[k]);
        if (m.r32(WEAPON_TALLY[k]) as i32) > 0 && w != 0 {
            m.w32(INFO_BLOCK, w.wrapping_add(0x47));
            crate::text::expand(m, &mut Text(h), 0x17_7099, 0x19_13E4)?;
            h.call(m, 0x7_CBA1, &[0x19_13E4]);
        }
    }
    if m.r8(FLAGS) & 0x20 != 0 {
        m.w8(FLAGS, m.r8(FLAGS) & 0xDF);
        h.call(m, 0x3_B1F3, &[1]);
    }
    m.w8(0x19_62A9, 0);
    Some(())
}

#[doc = "As the routine above; None where it faults (a bad pointer)."]
pub fn close(m: &mut Machine, h: &mut impl ActionHooks) -> Option<()> {
    m.guard(|m| close_body(m, h)).flatten()
}

fn slot_word(m: &Machine, off: u32) -> u32 {
    m.r32(m.r32(PLAYER).wrapping_add(off))
}

/// Copy rows y0..=y1 of the cell rectangle at `cell` from the picture
/// `src` (laid out like the screen) to the screen ([143550]).
fn copy_cell(m: &mut Machine, cell: u32, src: u32, line: u32) {
    let (x0, y0) = (sx(m.r16(cell)), sx(m.r16(cell + 2)));
    let (x1, y1) = (sx(m.r16(cell + 4)), sx(m.r16(cell + 6)));
    let mut y = y0 as i16;
    while y as i32 <= y1 {
        let at = (y as i32).wrapping_mul(0x140);
        let dst = (at as u32).wrapping_add(m.r32(SCREEN)).wrapping_add(x0 as u32);
        memcpy_at(m, dst, (x0 as u32).wrapping_add(src).wrapping_add(at as u32), (x1 - x0 + 1) as u32, INVEN_C, line, 4);
        y = y.wrapping_add(1);
    }
}

/// 92ED8: draw the window - the back picture, the lit action button, the
/// tab, the shop's prices and the player's gold, the condition figures,
/// both lists (95D2C/95E32), the twelve slots, the arrows, the pile's
/// picture - then price the basket by the shop kind.
fn draw_body(m: &mut Machine, h: &mut impl ActionHooks) -> Option<()> {
    let screen = m.r32(SCREEN);
    memcpy_at(m, screen, m.r32(PICTURES), 64000, INVEN_C, 0x229, 4);
    let kind = m.r32(SHOP_KIND);
    if kind != 0 {
        blit(m, h, m.r32(PICTURES + 0x18));
    }
    let pic = m.r32(PICTURES + 0x1C);
    let ps = BUTTONS.wrapping_add(m.r32(ACTION).wrapping_mul(0xC)).wrapping_add(kind.wrapping_mul(0x54));
    let (x0, y0) = (sx(m.r16(ps)), sx(m.r16(ps + 2)));
    let (x1, y1) = (sx(m.r16(ps + 4)), sx(m.r16(ps + 6)));
    let mut y = y0;
    while y <= y1 {
        let dst = (x0 as u32).wrapping_add(m.r32(SCREEN)).wrapping_add((y as u32).wrapping_mul(0x140));
        let src = if kind == 0 {
            (x0 as u32).wrapping_add((y as u32).wrapping_mul(0x140)).wrapping_add(m.r32(PICTURES + 4))
        } else {
            let p = m.r32(PICTURES + 0x1C);
            pic.wrapping_add((x0 as u32).wrapping_sub(m.r16(p) as u32))
                .wrapping_add((m.r16(p + 4) as u32).wrapping_mul((y as u32).wrapping_sub(m.r16(p + 2) as u32)))
                .wrapping_add(0xC)
        };
        memcpy_at(m, dst, src, (x1 - x0 + 1) as u32, INVEN_C, if kind == 0 { 0x236 } else { 0x23E }, 4);
        y += 1;
    }
    let tab = m.r8(TAB) as u32 + 0x29;
    copy_cell(m, CELLS + tab * 0xC, m.r32(PICTURES + 4), 0x277);
    h.call(m, 0x5_8E15, &[0xFFFF_FF6D, 0]);
    let doll = m.r32(0x19_5B64).wrapping_add(0x3F0);
    let at = m.r32(SCREEN).wrapping_add(0x1071);
    h.call(m, 0xC_E31C, &[doll, at, 0x6F, 0xB8, 0x7D]);
    if kind != 0 {
        blit(m, h, m.r32(PICTURES + 0x20));
        let t = itoa(m, m.r32(ASKED), TEXT, 10);
        h.call(m, 0x7_CA1F, &[t, 0x4D, 0xF, 0x91, 0x9C]);
        let g = wealth(m);
        let t = itoa(m, g, TEXT, 10);
        h.call(m, 0x7_CA1F, &[t, 0x6B, 0xF, 0x91, 0x9C]);
    }
    for i in 0..7u32 {
        let v = (100 - m.r8(m.r32(PLAYER).wrapping_add(0x44 + i)) as i8 as i32) / 5;
        let t = itoa(m, v as u32, WORK, 10);
        let x = sx(m.r16(0x18_8249 + i * 8)) as u32;
        let y = sx(m.r16(0x18_824D + i * 8)) as u32;
        h.call(m, 0x7_CA1F, &[t, x, y, 0x91, 0x9C]);
    }
    left_list(m, h, 0x18_8569)?;
    right_list(m, h, 0x18_85A5)?;
    for i in 0..0xCu32 {
        let o = slot_at(m, i);
        if o != 0 {
            cell(m, h, o, i, CELLS)?;
        }
    }
    arrows(m, h);
    let pic = if m.r32(OTHER) == m.r32(WAGON) { m.r8(WAGON_PICTURE) } else { m.r8(PILE_PICTURE) };
    pile_picture(m, h, 0x20, pic as u32)?;
    match m.r32(SHOP_KIND) {
        1 => price_selling(m),
        2 => {
            basket_price(m);
        }
        3 => price_repair(m),
        4 => price_identify(m),
        _ => {}
    }
    Some(())
}

#[doc = "As the routine above; None where it faults (a bad pointer)."]
pub fn draw(m: &mut Machine, h: &mut impl ActionHooks) -> Option<()> {
    m.guard(|m| draw_body(m, h)).flatten()
}

/// 144F68 for a picture record (x, y, width, height words, data at +0Ch).
fn blit(m: &mut Machine, h: &mut impl ActionHooks, p: u32) {
    let a = [m.r16(p) as u32, m.r16(p + 2) as u32, m.r16(p + 4) as u32, m.r16(p + 6) as u32, p.wrapping_add(0xC)];
    h.call(m, 0x14_4F68, &a);
}

/// 93372: the pile's picture `n` (the nth record of the icons [1AA440];
/// 1 with the player's wagon flag ([195BF8] bit 2) becomes 10) centred in
/// cell `cell`; picture 3 with a wagon also prints its load (%kg).
fn pile_picture(m: &mut Machine, h: &mut impl ActionHooks, cell: u32, n: u32) -> Option<()> {
    let mut p = m.r32(PICTURES + 0x24);
    let mut n = n;
    if n == 1 && m.r8(m.r32(0x19_5BF8)) & 4 != 0 {
        n = 10;
    }
    let mut i = 0i32;
    while i < n as i32 {
        p = (m.r16(p.wrapping_add(10)) as u32).wrapping_add(p).wrapping_add(0xC);
        i += 1;
    }
    let c = CELLS + cell * 0xC;
    let (x0, y0) = (sx(m.r16(c)), sx(m.r16(c + 2)));
    let (x1, y1) = (sx(m.r16(c + 4)), sx(m.r16(c + 6)));
    let w = m.r16(p.wrapping_add(4)) as i32;
    let hgt = m.r16(p.wrapping_add(6)) as i32;
    let x = x0 + ((x1 - x0 + 1 - w) >> 1);
    let y = y0 + ((y1 - y0 + 1 - hgt) >> 1);
    h.call(m, 0x14_4FB4, &[x as u32, y as u32, w as u32, hgt as u32, p.wrapping_add(0xC)]);
    if m.r32(WAGON) != 0 && n == 3 {
        m.w8(0x19_62AE, 1);
        m.w32(TARGET, m.r32(WAGON));
        mc_site(m, INVEN_C, 0x291);
        let t = crate::text::weight_text(m)?;
        sprintf_args(m, TEXT, 0x17_70A7, &[t])?;
        let (tx, ty) = (sx((x as u16).wrapping_add(1)) as u32, sx((y as u16).wrapping_add(1)) as u32);
        h.call(m, 0x7_CA1F, &[TEXT, tx, ty, 0x91, 0x9C]);
        m.w8(0x19_62AE, 0);
    }
    Some(())
}

/// 934F6: draw `obj` in row `row` of the cell table `table`: lit when it
/// is the item clicked, the repairer's and quest items' backs, the marks
/// (magic, hidden, lent), the picture (one more frame for the arrows
/// 3/8), the arrows' count; at the repairer, the days left - or, once the
/// clock has passed its time, the item made whole (+2Ch = +2Eh) and
/// "Done". 1.
pub fn cell(m: &mut Machine, h: &mut impl ActionHooks, obj: u32, row: u32, table: u32) -> Option<u32> {
    m.w32(TARGET, obj);
    let c = (row as u16 as i16 as i32 as u32).wrapping_mul(0xC).wrapping_add(table);
    let shown = m.r8(MODE) != 0xA && m.r8(UNDER) != 0xA;
    if obj == m.r32(SELECTED) && shown {
        copy_cell(m, c, m.r32(PICTURES + 4), 0x2A9);
    }
    if m.r8(obj) == 0x36 {
        copy_cell(m, c, m.r32(PICTURES + 8), 0x2AF);
    }
    if m.r8(obj.wrapping_add(0x26)) != 0 {
        copy_cell(m, c, m.r32(PICTURES + 0xC), 0x2B5);
    }
    let r = row as u16 as i16 as i32 as u32;
    if obj != m.r32(OTHER) && obj != m.r32(PILE) && sx(m.r16(obj.wrapping_add(0x8A))) != -1 && shown {
        h.call(m, 0x9_3DCB, &[0x17C, 5, table, r]);
    }
    if m.r16(obj.wrapping_add(0x71)) & 0x40 != 0 && shown {
        h.call(m, 0x9_3DCB, &[0x17C, 7, table, r]);
    }
    if m.r16(obj.wrapping_add(0x15)) & 0x20 != 0 {
        h.call(m, 0x9_3DCB, &[0x17C, 6, table, r]);
    }
    m.w32(0x19_5B80, m.r32(0x1A_A600).wrapping_add(m.r8(obj.wrapping_add(0x7F)) as u32 * 0x100));
    let (g, k) = (m.r16(obj.wrapping_add(0x67)), m.r16(obj.wrapping_add(0x69)));
    let mut more = 0u16;
    if g == 3 && k == 8 {
        more = 1;
        m.w16(obj + 0x79, m.r16(obj + 0x79).wrapping_add(1));
    }
    let b = obj.wrapping_add(0x47);
    if g == 0x17 && k == 0 {
        h.call(m, 0x9_3BD9, &[b, table, r]);
    } else {
        h.call(m, 0x9_3A6A, &[b, table, r]);
    }
    m.w16(obj.wrapping_add(0x79), m.r16(obj.wrapping_add(0x79)).wrapping_sub(more));
    m.w32(0x19_5B80, m.r32(0x1A_A600));
    let tx = sx(m.r16(c).wrapping_add(3)) as u32;
    let ty = sx(m.r16(c.wrapping_add(2)).wrapping_add(2)) as u32;
    if m.r16(obj.wrapping_add(0x67)) == 3 && m.r16(obj.wrapping_add(0x69)) == 0x12 {
        mc_site(m, INVEN_C, 0x2D3);
        sprintf_args(m, TEXT, 0x17_70B0, &[m.r8(obj.wrapping_add(0x78)) as u32])?;
        h.call(m, 0x7_CA1F, &[TEXT, tx, ty, 0x91, 0x9C]);
    }
    if m.r32(SHOP_KIND) == 3 && m.r8(obj) == 0x36 {
        let due = m.r32(obj.wrapping_add(0x2B));
        if m.r32(CLOCK) < due {
            let mut days = due.wrapping_sub(m.r32(CLOCK)) / 0x5A0;
            if days == 0 {
                days += 1;
            }
            mc_site(m, INVEN_C, 0x2E2);
            sprintf_args(m, TEXT, 0x17_70B8, &[days])?;
        } else {
            m.w16(obj.wrapping_add(0x73), m.r16(obj.wrapping_add(0x75)));
            strcpy_at(m, TEXT, 0x17_70B3, 0xA0, INVEN_C, 0x2DC);
        }
        h.call(m, 0x7_CA1F, &[TEXT, tx, ty, 0x91, 0x9C]);
    }
    Some(1)
}

/// 9751E / 97616: the four scroll arrows, lit ([1AA42C]) where the list
/// can scroll that way, else dim ([1AA430]).
fn arrows(m: &mut Machine, h: &mut impl ActionHooks) {
    let (lit, dim) = (m.r32(PICTURES + 0x10), m.r32(PICTURES + 0x14));
    let up = |m: &Machine, top: u32| if m.r32(top) == 0 { dim } else { lit };
    let down = |m: &Machine, top: u32, total: u32| {
        let left = sx(m.r16(total)) - 4;
        if left < 1 || left <= m.r32(top) as i32 { dim } else { lit }
    };
    let p = [up(m, LEFT_TOP), up(m, RIGHT_TOP), down(m, LEFT_TOP, LEFT_TOTAL), down(m, RIGHT_TOP, RIGHT_TOTAL)];
    for (i, &p) in p.iter().enumerate() {
        let w = m.r16(p.wrapping_add(4)) as u32;
        let x = if i & 1 == 0 { 0xA3 } else { 0x105 };
        if i < 2 {
            h.call(m, 0x14_4FB4, &[x, 0x30, w, 0x14, p.wrapping_add(0xC)]);
        } else {
            let y = (m.r16(p.wrapping_add(6)) as u32).wrapping_add(m.r16(p.wrapping_add(2)) as u32).wrapping_sub(0x14);
            let src = p
                .wrapping_add(0xC)
                .wrapping_add(m.r16(p.wrapping_add(10)) as u32)
                .wrapping_add(w.wrapping_mul(0x14).wrapping_neg());
            h.call(m, 0x14_4FB4, &[x, y, w, 0x14, src]);
        }
    }
}

/// 95D2C: build the left list from [1AA57C] (rows from 1AA568, the
/// container itself in row 4 at 1AA578); the wagon shows its picture.
pub fn left_list(m: &mut Machine, h: &mut impl ActionHooks, table: u32) -> Option<()> {
    m.w16(LEFT_N, 0);
    m.w16(LEFT_TOTAL, 0);
    crate::cstring::memset_at(m, LEFT_ROWS, 0, 0x14, INVEN_C, 0x65B, 0x14);
    let other = m.r32(OTHER);
    if m.r8(other) == 2 && other != m.r32(WAGON) {
        cell(m, h, other, 0, table)?;
        m.w32(LEFT_ROWS + 0x10, other);
    } else if other == m.r32(WAGON) {
        let pic = m.r8(PILE_PICTURE) as u32;
        pile_picture(m, h, 0x1B, pic)?;
    } else if m.r8(MODE) != 4 && m.r8(UNDER) != 4 && m.r8(FLAGS) & 4 == 0 {
        return Some(());
    }
    let mut o = m.r32(m.r32(OTHER).wrapping_add(0x3F));
    while o != 0 {
        left_row(m, h, o, table.wrapping_add(0xC))?;
        o = m.r32(o.wrapping_add(0x37));
    }
    m.w16(LEFT_TOTAL, m.r16(LEFT_N));
    Some(())
}

/// 958D0: an item of the left list: shown in its row when in the window
/// (the shop's own kinds only, equipped ones only when armour, ...),
/// counted.
fn left_row(m: &mut Machine, h: &mut impl ActionHooks, o: u32, table: u32) -> Option<()> {
    if m.r8(o) != 0x32 && m.r8(o) != 2 {
        return Some(());
    }
    if m.r16(o + 0x15) & 2 != 0 {
        return Some(());
    }
    let magic = sx(m.r16(o + 0x8A)) != -1;
    let rec = m.r32(0x1A_4A14);
    let kind = m.r32(SHOP_KIND);
    let wear_check = if rec == 0 || m.r8(rec.wrapping_add(2)) != 3 {
        if kind == 2 && !shop_takes(m, m.r16(o + 0x67) as u32) {
            return Some(());
        }
        let fb = m.r8(0x19_40D4) & 2 != 0;
        if fb && m.r16(o + 0x73) == m.r16(o + 0x75) {
            return Some(());
        }
        if fb && magic {
            return Some(());
        }
        if m.r8(MODE) == 0xA || (m.r8(UNDER) == 0xA && m.r8(MODE) == 8) {
            if magic || m.r16(o + 0x84) == 0 || m.r32(0x19_990C) == o {
                return Some(());
            }
            let (g, k) = (m.r16(o + 0x67), m.r16(o + 0x69));
            if (g == 3 && k == 0x12) || (g == 0x1B && k == 1) || g == 0x17 {
                return Some(());
            }
        }
        true
    } else {
        if kind == 2 && !magic {
            return Some(());
        }
        true
    };
    if wear_check && m.r8(FLAGS) & 4 == 0 && worn(m, o) && m.r16(o + 0x67) != 1 {
        return Some(());
    }
    let n = sx(m.r16(LEFT_N));
    let top = m.r32(LEFT_TOP) as i32;
    if top <= n && n < top.wrapping_add(4) {
        m.w32(LEFT_ROWS.wrapping_add(((n - top) as u32).wrapping_mul(4)), o);
        if m.r8(o) != 0x32 {
            let r = m.r16(LEFT_N).wrapping_sub(m.r16(LEFT_TOP)) as i16 as i32 as u32;
            cell(m, h, o, r, table)?;
        }
    }
    if m.r8(MODE) != 0xA || sx(m.r16(o + 0x8A)) == -1 {
        m.w16(LEFT_N, m.r16(LEFT_N).wrapping_add(1));
    }
    Some(())
}

/// 990F0: does the shop (its kinds list [195D84], byte pairs ended by
/// FFh) take items of group `g`?
fn shop_takes(m: &Machine, g: u32) -> bool {
    let list = m.r32(0x19_5D84);
    let mut i = 0u32;
    loop {
        let b = m.r8(list.wrapping_add(i));
        if b == 0xFF {
            return false;
        }
        if b as u32 == g {
            return true;
        }
        i += 2;
    }
}

/// 95E32: build the right list from [195B20] (its own picture in row 4
/// at 1AA558 when it is not the pile the window started from).
fn right_list(m: &mut Machine, h: &mut impl ActionHooks, table: u32) -> Option<()> {
    m.w16(RIGHT_N, 0);
    m.w16(RIGHT_TOTAL, 0);
    crate::cstring::memset_at(m, RIGHT_ROWS, 0, 0x14, INVEN_C, 0x677, 0x14);
    let pile = m.r32(PILE);
    if pile != m.r32(PILE_ROOT) {
        cell(m, h, pile, 0, table)?;
        m.w32(RIGHT_ROWS + 0x10, pile);
    }
    let mut o = m.r32(m.r32(PILE).wrapping_add(0x3F));
    while o != 0 {
        right_row(m, h, o, table.wrapping_add(0xC))?;
        o = m.r32(o.wrapping_add(0x37));
    }
    m.w16(RIGHT_TOTAL, m.r16(RIGHT_N));
    Some(())
}

/// 95B81: an item of the right list: items (2) and repairs (36h) not
/// hidden; out in the world only within A0h of the camera; equipped ones
/// only when armour.
fn right_row(m: &mut Machine, h: &mut impl ActionHooks, o: u32, table: u32) -> Option<()> {
    let t = m.r8(o);
    let f = m.r16(o + 0x15);
    if !((t == 2 || t == 0x36) && f & 2 == 0 && f & 0x200 == 0) {
        return Some(());
    }
    let only_here = m.r8(FLAGS6) & 4 != 0;
    if only_here && m.r16(o + 0x17) as u32 != m.r32(0x19_5D54) {
        return Some(());
    }
    if !only_here && m.r32(o + 0x43) != m.r32(WAGON) {
        let cam = m.r32(CAMERA);
        let d = across(m.r32(o + 7), m.r32(o + 0xB), m.r32(cam.wrapping_add(7)), m.r32(cam.wrapping_add(0xB)));
        let dy = m.r32(o + 0xF).wrapping_sub(m.r32(cam.wrapping_add(0xF)));
        let dist = with_height(dy, d) as i32;
        if dist > 0xA0 {
            return Some(());
        }
    }
    let n = sx(m.r16(RIGHT_N));
    let top = m.r32(RIGHT_TOP) as i32;
    if top <= n && n < top.wrapping_add(4) {
        if m.r8(FLAGS) & 4 == 0 && worn(m, o) && m.r16(o + 0x67) != 1 {
            return Some(());
        }
        m.w32(RIGHT_ROWS.wrapping_add(((n - top) as u32).wrapping_mul(4)), o);
        let r = m.r16(RIGHT_N).wrapping_sub(m.r16(RIGHT_TOP)) as i16 as i32 as u32;
        cell(m, h, o, r, table)?;
    }
    m.w16(RIGHT_N, m.r16(RIGHT_N).wrapping_add(1));
    Some(())
}

/// 93EE5 / 93F4B: a list one row up.
pub fn scroll_up(m: &mut Machine, top: u32) {
    if m.r32(top) != 0 {
        m.w32(top, m.r32(top).wrapping_sub(1));
    }
}

/// 93F0C / 93F72: a list one row down while rows are hidden below.
pub fn scroll_down(m: &mut Machine, top: u32, total: u32) {
    let left = sx(m.r16(total).wrapping_sub(4));
    if left > 0 && (m.r32(top) as i32) < left {
        m.w32(top, m.r32(top).wrapping_add(1));
    }
}

/// 93FB1: the tab `cell` (29h..2Ch) picks its category container, when
/// there is one; in a shop the pile's picture goes back first.
pub fn pick_tab(m: &mut Machine, cell: u32) {
    let k = cell.wrapping_sub(0x29);
    if m.r32(CONTAINERS.wrapping_add(k.wrapping_mul(4))) == 0 {
        return;
    }
    if m.r32(SHOP_KIND) != 0 {
        m.w8(PILE_PICTURE, m.r8(WAGON_PICTURE));
        show_wagon(m);
    }
    m.w8(TAB, k as u8);
    m.w32(OTHER, m.r32(CONTAINERS + (k & 0xFF) * 4));
    m.w32(LEFT_TOP, 0);
}

/// 97CC9: the wagon (when there is one and it may be used) into view: in
/// the plain window it swaps with the pile on the right, in a shop it
/// takes the left list.
pub fn show_wagon(m: &mut Machine) {
    let wagon = m.r32(WAGON);
    if wagon == 0 || (m.r8(0x19_62B1) == 0 && m.r8(0x17_89FA) == 3) {
        return;
    }
    m.w8(PILE_PICTURE, 3);
    if m.r32(SHOP_KIND) == 0 {
        let p = if wagon == m.r32(PILE) { m.r32(SAVED_PILE) } else { wagon };
        m.w32(PILE_ROOT, p);
        m.w32(PILE, p);
    } else {
        m.w32(OTHER, wagon);
    }
}

/// The remove/drop placement shared by 9401E, 94324 and 946D4: the item
/// goes where the camera stands, unlinked from any spell (+2Fh), its look
/// (+1Bh) back from +7Bh when cleared.
fn place_at_camera(m: &mut Machine, o: u32) {
    let cam = m.r32(CAMERA);
    for off in [7, 0xB, 0xF] {
        let v = m.r32(cam.wrapping_add(off));
        m.w32(o.wrapping_add(off), v);
    }
    m.w32(o.wrapping_add(0x2F), 0);
    if m.r16(o.wrapping_add(0x1B)) == 0 {
        m.w16(o.wrapping_add(0x1B), m.r16(o.wrapping_add(0x7B)));
    }
}

fn world_id(m: &mut Machine) -> u32 {
    let k = m.r32(m.r32(WORLD).wrapping_add(0x1F)) >> 16;
    new_id(m, k)
}

/// 9401E: a click on equipment slot `n`: by the action button, what it
/// is, take it, take it off (onto the pile: at the identifier always, at
/// the repairer once 99211 accepts it, else onto the pile only in the
/// plain window), use it.
fn slot_click_body(m: &mut Machine, h: &mut impl ActionHooks, n: u32) -> Option<()> {
    let o = slot_at(m, n);
    m.w32(SELECTED, o);
    if o == 0 {
        return Some(());
    }
    m.w32(INFO_BLOCK, o.wrapping_add(0x47));
    m.w32(TARGET, o);
    match m.r32(ACTION) {
        1 => describe(m, h, o, o.wrapping_add(0x47))?,
        2 => {
            take(m, h, o)?;
        }
        3 => {
            let kind = m.r32(SHOP_KIND);
            if kind == 4 {
                unequip_effects(m, h, o, n);
                set_slot(m, n, 0);
                place_at_camera(m, o);
                move_to(m, m.r32(PILE), o);
                let id = new_id(m, 0);
                m.w32(o.wrapping_add(0x1F), id);
            } else if kind != 3 || repair_accepts(m, h, m.r32(INFO_BLOCK)) != 0 {
                unequip_effects(m, h, m.r32(SELECTED), n);
                set_slot(m, n, 0);
                place_at_camera(m, o);
                if m.r8(o.wrapping_add(0x26)) == 0 && m.r32(SHOP_KIND) == 0 {
                    move_to(m, m.r32(PILE), o);
                }
                if m.r32(o.wrapping_add(0x43)) == REPAIRER {
                    m.w16(o.wrapping_add(0x17), m.r16(0x19_5D54));
                }
                let id = new_id(m, 0);
                m.w32(o.wrapping_add(0x1F), id);
                crate::quests::trigger(m, &mut Quests(h), 5, o, 0)?;
                repair_due(m, h);
            }
        }
        4 => use_item(m, h)?,
        _ => {}
    }
    Some(())
}

#[doc = "As the routine above; None where it faults (a bad pointer)."]
pub fn slot_click(m: &mut Machine, h: &mut impl ActionHooks, n: u32) -> Option<()> {
    m.guard(|m| slot_click_body(m, h, n)).flatten()
}

/// 94264: a click on list row `i` (`base` 1Bh: 1Bh the left container,
/// 1Ch..1Fh its rows, 20h the right container, 21h..24h its rows).
fn row_click_body(m: &mut Machine, h: &mut impl ActionHooks, i: u32, base: u32) -> Option<()> {
    let mut l = i.wrapping_sub(base);
    if l == 0 {
        l = 4;
    } else if l < 5 {
        l -= 1;
    } else if l < 6 {
        l = 9;
    } else if l < 10 {
        l -= 1;
    }
    if (l as i32) < 5 && m.r32(LEFT_ROWS.wrapping_add(l.wrapping_mul(4))) != 0 {
        let o = m.r32(LEFT_ROWS.wrapping_add(l * 4));
        own_click(m, h, o)?;
    } else if (l as i32) > 4 && (l as i32) < 10 && m.r32(0x1A_A534 + l * 4) != 0 {
        let o = m.r32(0x1A_A534 + l * 4);
        pile_click(m, h, o)?;
    }
    Some(())
}

#[doc = "As the routine above; None where it faults (a bad pointer)."]
pub fn row_click(m: &mut Machine, h: &mut impl ActionHooks, i: u32, base: u32) -> Option<()> {
    m.guard(|m| row_click_body(m, h, i, base)).flatten()
}

/// 94324: a click on the paper doll: the slot under the pointer (the hit
/// map [195B74], 7Dh bytes a row from (29h, 5)) as 9401E, except that at
/// the repairer a magic item is refused (message 21h) and the item always
/// goes onto the pile.
fn doll_click_body(m: &mut Machine, h: &mut impl ActionHooks) -> Option<()> {
    let x = sx(m.r16(MOUSE_X));
    let y = sx(m.r16(MOUSE_Y));
    let at = m.r32(0x19_5B74).wrapping_add(((y - 5).wrapping_mul(0x7D) + x - 0x29) as u32);
    let hit = m.r8(at) as u32;
    if hit == 0 {
        return Some(());
    }
    m.w8(FLAGS, m.r8(FLAGS) | 8);
    let n = hit.wrapping_sub(0x40);
    let o = slot_at(m, n);
    m.w32(INFO_BLOCK, o.wrapping_add(0x47));
    m.w32(TARGET, o);
    m.w32(SELECTED, o);
    match m.r32(ACTION) {
        1 => describe(m, h, o, m.r32(INFO_BLOCK))?,
        2 => {
            take(m, h, o)?;
        }
        3 => {
            let kind = m.r32(SHOP_KIND);
            if kind == 4 {
                unequip_effects(m, h, o, n);
                set_slot(m, n, 0);
                place_at_camera(m, o);
                move_to(m, m.r32(PILE), o);
                let id = new_id(m, 0);
                m.w32(o.wrapping_add(0x1F), id);
            } else if kind == 3 && sx(m.r16(o.wrapping_add(0x8A))) != -1 {
                h.call(m, 0x3_F09F, &[0x21, 1]);
            } else if kind != 3 || repair_accepts(m, h, m.r32(INFO_BLOCK)) != 0 {
                unequip_effects(m, h, m.r32(SELECTED), n);
                set_slot(m, n, 0);
                place_at_camera(m, o);
                move_to(m, m.r32(PILE), o);
                if m.r32(o.wrapping_add(0x43)) == REPAIRER {
                    m.w16(o.wrapping_add(0x17), m.r16(0x19_5D54));
                }
                if m.r8(o.wrapping_add(0x26)) == 0 && m.r32(SHOP_KIND) == 0 {
                    let id = world_id(m);
                    m.w32(o.wrapping_add(0x1F), id);
                }
                crate::quests::trigger(m, &mut Quests(h), 5, o, 0)?;
                repair_due(m, h);
            }
        }
        4 => use_item(m, h)?,
        _ => {}
    }
    Some(())
}

#[doc = "As the routine above; None where it faults (a bad pointer)."]
pub fn doll_click(m: &mut Machine, h: &mut impl ActionHooks) -> Option<()> {
    m.guard(|m| doll_click_body(m, h)).flatten()
}

/// 945C0: a click on an item of the right list: what it is; take it (and
/// equip it, unless it is a lent magic item); take it; use it. A repair
/// not yet done can't be taken.
fn pile_click_body(m: &mut Machine, h: &mut impl ActionHooks, o: u32) -> Option<()> {
    m.w32(SELECTED, o);
    let ready = |m: &Machine| m.r8(o) != 0x36 || m.r32(o.wrapping_add(0x2B)) <= m.r32(CLOCK);
    match m.r32(ACTION) {
        1 => describe(m, h, o, o.wrapping_add(0x47))?,
        2 => {
            if ready(m) {
                if m.r16(o.wrapping_add(0x15)) & 0x20 == 0 || sx(m.r16(o.wrapping_add(0x8A))) == -1 {
                    if take(m, h, o)? != 0 {
                        equip(m, h, m.r32(SELECTED))?;
                    }
                } else {
                    take(m, h, o)?;
                }
            }
        }
        3 => {
            if ready(m) {
                take(m, h, o)?;
            }
        }
        4 => use_item(m, h)?,
        _ => {}
    }
    Some(())
}

#[doc = "As the routine above; None where it faults (a bad pointer)."]
pub fn pile_click(m: &mut Machine, h: &mut impl ActionHooks, o: u32) -> Option<()> {
    m.guard(|m| pile_click_body(m, h, o)).flatten()
}

/// 946D4: a click on an item of the left list (the player's own): what
/// it is; equip it (in the plain window or a selling shop; not a lent
/// magic item); drop it onto the pile (not a letter of credit unless the
/// shop buys; not onto the wagon past 3000 weight; at the repairer no
/// magic item and only what 99211 accepts); use it; hide it.
fn own_click_body(m: &mut Machine, h: &mut impl ActionHooks, o: u32) -> Option<()> {
    let b = o.wrapping_add(0x47);
    m.w32(INFO_BLOCK, b);
    m.w32(TARGET, o);
    m.w32(SELECTED, o);
    let kind = m.r32(SHOP_KIND);
    let action = m.r32(ACTION);
    match action {
        1 => return describe(m, h, o, b),
        2 if kind == 0 || kind == 1 => {
            if m.r16(o.wrapping_add(0x15)) & 0x20 != 0 && sx(m.r16(o.wrapping_add(0x8A))) != -1 {
                return Some(());
            }
            return equip(m, h, o);
        }
        2 | 3 => {}
        4 => return use_item(m, h),
        5 => {
            hide(m, h);
            return Some(());
        }
        _ => return Some(()),
    }
    let letter = m.r16(o.wrapping_add(0x67)) == 0x17;
    if letter && (kind != 2 || m.r32(PILE) == m.r32(WAGON)) {
        return Some(());
    }
    if m.r32(PILE) == m.r32(WAGON) {
        let a = carried_weight(m, o) as i32;
        m.w8(0x19_62AE, 1);
        let w = carried_weight(m, m.r32(WAGON)) as i32;
        m.w8(0x19_62AE, 0);
        if a.wrapping_add(w) > 3000 {
            m.w8(0x19_62AE, 0);
            return Some(());
        }
    }
    if kind == 3 && sx(m.r16(o.wrapping_add(0x8A))) != -1 {
        h.call(m, 0x3_F09F, &[0x21, 1]);
    } else if kind == 4 {
        place_at_camera(m, o);
        move_to(m, m.r32(PILE), o);
        let id = new_id(m, 0);
        m.w32(o.wrapping_add(0x1F), id);
    } else if kind != 3 || repair_accepts(m, h, b) != 0 {
        place_at_camera(m, o);
        move_to(m, m.r32(PILE), o);
        if m.r32(o.wrapping_add(0x43)) == REPAIRER {
            m.w16(o.wrapping_add(0x17), m.r16(0x19_5D54));
        }
        let id = world_id(m);
        m.w32(o.wrapping_add(0x1F), id);
        let partner = m.r32(o.wrapping_add(0x33));
        if partner != 0 {
            m.w32(partner.wrapping_add(0x1F), m.r32(o.wrapping_add(0x1F)));
        }
        crate::quests::trigger(m, &mut Quests(h), 5, o, 0)?;
        repair_due(m, h);
    }
    Some(())
}

#[doc = "As the routine above; None where it faults (a bad pointer)."]
pub fn own_click(m: &mut Machine, h: &mut impl ActionHooks, o: u32) -> Option<()> {
    m.guard(|m| own_click_body(m, h, o)).flatten()
}

/// 5FD36: how much the player can hide: 10 for each worn item of group 1
/// whose kind is in the list at 186583 (6 bytes), the bytes at 186578
/// for group 2 (when `weapons`), at 18654F for groups 6 and 0Ch.
pub fn hiding_room(m: &Machine, weapons: u32) -> i32 {
    let mut n = 0i32;
    for i in 0..0x1B {
        let o = slot_at(m, i);
        if o == 0 {
            continue;
        }
        let (g, k) = (m.r16(o + 0x67), m.r16(o + 0x69) as u32);
        if g == 1 && memchr(m, 0x18_6583, k as u8, 6) != 0 {
            n += 10;
        } else if g == 2 && weapons != 0 {
            n += m.r8(0x18_6578 + k) as i32;
        } else if g == 6 || g == 0xC {
            n += m.r8(0x18_654F + k) as i32;
        }
    }
    n
}

/// 91D8D: count the weight (+80h) of a hidden item.
fn count_hidden(m: &mut Machine, o: u32) -> u32 {
    if m.r8(o) == 2 && m.r16(o + 0x71) & 0x40 != 0 {
        m.w32(HIDDEN, m.r32(HIDDEN).wrapping_add(m.r32(o + 0x80)));
    }
    0
}

/// 98224: hide the item clicked (bit 40h of +71h) when it isn't worn and
/// the hidden weight stays within 5FD36(1); a hidden one comes out.
pub fn hide(m: &mut Machine, h: &mut impl ActionHooks) {
    let o = m.r32(SELECTED);
    if o == 0 {
        return;
    }
    if m.r16(o + 0x71) & 0x40 != 0 {
        m.w8(o + 0x71, m.r8(o + 0x71) & 0xBF);
        return;
    }
    if worn(m, o) {
        h.call(m, 0x3_EC2A, &[0x17_7255, 1]);
        return;
    }
    let room = hiding_room(m, 1);
    m.w32(HIDDEN, 0);
    post_order(m, m.r32(PLAYER_ENTITY), &mut count_hidden);
    let w = carried_weight(m, o) as i32;
    if room < w.wrapping_add(m.r32(HIDDEN) as i32) {
        h.call(m, 0x3_EC2A, &[0x17_727F, 1]);
    } else {
        sound(m, h, 0xEB);
        m.w8(o + 0x71, m.r8(o + 0x71) | 0x40);
    }
}

/// 94D5A: the hidden weight as a percentage of 5FD36(1), into the
/// player's +220h.
pub fn hidden_share(m: &mut Machine) {
    let room = hiding_room(m, 1);
    m.w32(HIDDEN, 0);
    post_order(m, m.r32(PLAYER_ENTITY), &mut count_hidden);
    let v = crate::random::div0((m.r32(HIDDEN) as i32).wrapping_mul(100), room);
    m.w8(m.r32(PLAYER).wrapping_add(0x220), v as u8);
}

/// 97DE2: drop gold: the amount typed (8C4E4 into [195B8C]) comes off the
/// gold carried when it is between 1 and what is carried - and is gone,
/// nothing made of it (kept). `DROPPED_GOLD_VANISHES` (fixes.rs) lays it in
/// the window's pile; over a shop's list the gold stays with the player.
pub fn drop_gold(m: &mut Machine, h: &mut impl ActionHooks) {
    let gold = m.r32(PLAYER).wrapping_add(0x85);
    if m.r32(gold) == 0 {
        return;
    }
    h.call(m, 0x8_C4E4, &[0]);
    h.call(m, 0x3_F09F, &[0x19, 2]);
    let n = m.r32(0x19_5B8C);
    let gold = m.r32(PLAYER).wrapping_add(0x85);
    if n as i32 >= 1 && n <= m.r32(gold) {
        if m.fix(&crate::fixes::DROPPED_GOLD_VANISHES) && (m.r32(SHOP_KIND) != 0 || gold_pile(m, h, n).is_none()) {
            return;
        }
        m.w32(gold, m.r32(gold).wrapping_sub(n));
    }
}

/// `n` gold pieces (1Ch/0, as 5FA0E's treasure) in the window's pile, where
/// an item dropped by 946D4 goes; None where the pool has no room.
fn gold_pile(m: &mut Machine, h: &mut impl ActionHooks, n: u32) -> Option<()> {
    let o = crate::invuse::make_carried(m, h, m.r32(PILE), 0x1C, 0)?;
    m.w32(o + 0x47 + 0x24, n);
    place_at_camera(m, o);
    let id = world_id(m);
    m.w32(o + 0x1F, id);
    Some(())
}

/// 921CC: an item handed back: an arrows stack's count cleared, a lent
/// item (+15h bit 5) unflagged and given back (not into the wagon while
/// the wagon is shown), a horse's deed bringing the wagon back (9721F).
fn hand_back(m: &mut Machine, o: u32) -> Option<u32> {
    if m.r8(o) != 2 {
        return Some(0);
    }
    if m.r16(o + 0x1D) == 0x3E6 {
        m.w16(o + 0x73, 0);
    }
    if m.r16(o + 0x15) & 0x20 != 0 {
        m.w8(o + 0x15, m.r8(o + 0x15) & 0xDF);
        if m.r32(o + 0x43) != m.r32(WAGON) || m.r32(OTHER) != m.r32(WAGON) {
            give_item(m, o);
        }
        if m.r16(o + 0x67) == 0x17 && m.r16(o + 0x69) == 0 {
            make_wagon(m)?;
        }
    }
    Some(0)
}

/// 97F6F: every item the player holds or wears handed back (921CC).
pub fn keep_bought(m: &mut Machine, _h: &mut impl ActionHooks) -> Option<()> {
    let mut failed = false;
    let root = m.r32(m.r32(PLAYER_ENTITY).wrapping_add(0x3F));
    post_order(m, root, &mut |m: &mut Machine, o| {
        if hand_back(m, o).is_none() {
            failed = true;
        }
        0
    });
    for i in 0..0x1B {
        let o = slot_at(m, i);
        if o != 0 {
            hand_back(m, o)?;
        }
    }
    (!failed).then_some(())
}

/// 97E4B: steal the basket: the chance is the pickpocket skill (+F7h)
/// less the price / 32 and the weight / 4 against rand % 101. Caught: a
/// use of the skill, the window closes, the guards come (40C87). Else
/// everything is handed back and kept.
fn steal_body(m: &mut Machine, h: &mut impl ActionHooks) -> Option<()> {
    let skill = sx(m.r16(m.r32(PLAYER).wrapping_add(0xF7)));
    let chance = skill - (m.r32(ASKED) as i32) / 32 - (m.r32(CARRIED) as i32) / 4;
    let roll = rand(m) as i32 % 0x65;
    if roll > chance {
        add_skill_uses(m, 0x10, 1);
        close(m, h)?;
        m.w8(0x19_627E, 0xD);
        h.call(m, 0x4_0C87, &[1]);
        h.call(m, 0x7_CBA1, &[0x17_71FF]);
    } else {
        h.call(m, 0x7_CBA1, &[0x17_7217]);
        let root = m.r32(m.r32(PLAYER_ENTITY).wrapping_add(0x3F));
        let mut failed = false;
        post_order(m, root, &mut |m: &mut Machine, o| {
            if hand_back(m, o).is_none() {
                failed = true;
            }
            0
        });
        if failed {
            return None;
        }
        for i in 0..0x1B {
            let o = slot_at(m, i);
            if o != 0 {
                hand_back(m, o)?;
                let o = slot_at(m, i);
                give_item(m, o);
            }
        }
        close(m, h)?;
    }
    Some(())
}

#[doc = "As the routine above; None where it faults (a bad pointer)."]
pub fn steal(m: &mut Machine, h: &mut impl ActionHooks) -> Option<()> {
    m.guard(|m| steal_body(m, h)).flatten()
}

/// 97FE2 / 98093 / 980B9: haggle (97A85) when there is a price.
pub fn haggle(m: &mut Machine, h: &mut impl ActionHooks) {
    if m.r32(ASKED) != 0 {
        remark(m, &mut Trade(h));
    }
}

/// 98008: give everything back: in a selling shop the player's lent items
/// go back to the pile (92013); elsewhere the pile's contents (repairs
/// made items again) come to the player.
fn give_back_body(m: &mut Machine, h: &mut impl ActionHooks) -> Option<()> {
    let kind = m.r32(SHOP_KIND);
    if kind == 0 {
        return Some(());
    }
    if kind < 2 {
        let root = m.r32(m.r32(PLAYER_ENTITY).wrapping_add(0x3F));
        let mut failed = false;
        post_order(m, root, &mut |m: &mut Machine, o| {
            if lend_back(m, h, o).is_none() {
                failed = true;
            }
            0
        });
        return (!failed).then_some(());
    }
    if kind < 5 {
        let mut o = m.r32(m.r32(PILE).wrapping_add(0x3F));
        while o != 0 {
            let next = m.r32(o + 0x37);
            if m.r8(o) == 0x36 {
                m.w8(o, 2);
            }
            give_item(m, o);
            o = next;
        }
    }
    Some(())
}

#[doc = "As the routine above; None where it faults (a bad pointer)."]
pub fn give_back(m: &mut Machine, h: &mut impl ActionHooks) -> Option<()> {
    m.guard(|m| give_back_body(m, h)).flatten()
}

/// 92013: an item back from the player to the shop's pile: from an
/// arrows stack the lent count (+73h) goes back (972C7) and the stack is
/// deleted once empty (7D6EA); a lent item moves to the pile, out of any
/// slot.
fn lend_back(m: &mut Machine, h: &mut impl crate::itemgen::ItemHooks, o: u32) -> Option<u32> {
    if m.r8(o) != 2 {
        return Some(0);
    }
    let arrows = m.r16(o + 0x1D) == 0x3E6 && m.r16(o + 0x67) == 3 && m.r16(o + 0x69) == 0x12;
    if arrows && m.r16(o + 0x73) == 0 {
        return Some(0);
    }
    if arrows {
        let count = m.r8(o + 0x78);
        let lent = m.r16(o + 0x73);
        m.w8(o + 0x78, m.r8(o + 0x73));
        crate::inventory::give_arrows(m, h, m.r32(PILE), o, 0)?;
        m.w8(o + 0x73, 0);
        m.w8(o + 0x74, 0);
        let left = (count as u32).wrapping_sub(lent as u32);
        m.w8(o + 0x78, left as u8);
        if left == 0 {
            queue_delete(m, o);
        }
    } else if m.r16(o + 0x15) & 0x20 != 0 {
        move_to(m, m.r32(PILE), o);
        for i in 0..0x1B {
            if slot_at(m, i) == o {
                set_slot(m, i, 0);
            }
        }
        m.w8(FLAGS, m.r8(FLAGS) | 8);
    }
    Some(0)
}

/// 96AB4: on closing, the lent items settled (92013; with [19628A] set
/// also every item given, 9219A), lent items out of the slots, the
/// queued deletions done.
fn settle_lent(m: &mut Machine, h: &mut impl ActionHooks) -> Option<()> {
    m.w32(0x19_5D68, 0);
    let root = m.r32(m.r32(PLAYER_ENTITY).wrapping_add(0x3F));
    // items moved during these walks can be met again and again: the
    // original then goes round for ever. At visit VISITS+1 (counted across
    // both walks) the port gives up - a bound stop, where gen_invwin stops
    // the original at the callback's entry.
    const VISITS: u32 = 20_000;
    let (mut failed, mut n) = (false, 0u32);
    pre_order(m, root, &mut |m: &mut Machine, o| {
        n += 1;
        if n > VISITS {
            // where gen_invwin stops the original too (the callback's
            // entry): a bound stop, and the walk ends
            m.bound_stop();
            failed = true;
        } else if !failed && lend_back(m, h, o).is_none() {
            failed = true;
        }
        0
    });
    if failed {
        return None;
    }
    if m.r8(0x19_628A) != 0 {
        let root = m.r32(m.r32(PLAYER_ENTITY).wrapping_add(0x3F));
        pre_order(m, root, &mut |m: &mut Machine, o| {
            n += 1;
            if n > VISITS {
                m.bound_stop();
                failed = true;
            } else if m.r8(o) == 2 {
                give_item(m, o);
            }
            0
        });
        if failed {
            return None;
        }
    }
    for i in 0..0x1B {
        let o = slot_at(m, i);
        if o != 0 && m.r16(o + 0x15) & 0x20 != 0 {
            set_slot(m, i, 0);
        }
    }
    flush_deletes(m)
}

/// 91DE1: an item the player took in a selling shop priced: its weight
/// counted ([190CA8]); a lent item or an arrows stack (count × value)
/// adds its value - half on the shop kind's holiday (0Dh: 31h for
/// weapons 3; 9: 1Dh) or with [1940D6] bit 80h.
fn price_taken(m: &mut Machine, o: u32) -> u32 {
    if o == 0 || m.r8(o) != 2 {
        return 0;
    }
    let arrows = m.r16(o + 0x1D) == 0x3E6;
    if arrows && m.r16(o + 0x67) == 3 && m.r16(o + 0x69) == 0x12 && m.r16(o + 0x73) == 0 {
        return 0;
    }
    let w = carried_weight(m, o);
    m.w32(CARRIED, m.r32(CARRIED).wrapping_add(w));
    let mut v = m.r32(o + 0x6B) as i32;
    if arrows {
        v = v.wrapping_mul(m.r16(o + 0x73) as i32);
    }
    if arrows || m.r16(o + 0x15) & 0x20 != 0 {
        let half = v >> 1;
        let shop = m.r8(m.r32(SHOP).wrapping_add(0x18));
        let holiday = |m: &Machine| crate::calendar::holiday_today(m, m.r32(CLOCK), m.r8(REGION) as u32);
        let add = if (shop == 0xD && holiday(m) == 0x31 && m.r16(o + 0x67) == 3) || (shop == 9 && holiday(m) == 0x1D) {
            half
        } else if m.r8(FLAGS6) & 0x80 == 0 {
            v
        } else {
            half
        };
        m.w32(ASKED, m.r32(ASKED).wrapping_add(add as u32));
    }
    0
}

fn scaled_offer(m: &mut Machine) {
    let asked = m.r32(ASKED) as i32;
    let p = offer(m, asked, 0);
    m.w32(OFFERED, (p.wrapping_mul(m.r32(SPELL_FACTOR) as i32) / 256) as u32);
}

/// 96997: a selling shop's price: what the player took (91DE1) at the
/// shop's prices, the offer scaled by [1788DF].
fn price_selling(m: &mut Machine) {
    m.w32(CARRIED, 0);
    m.w32(ASKED, 0);
    let root = m.r32(m.r32(PLAYER_ENTITY).wrapping_add(0x3F));
    post_order(m, root, &mut price_taken);
    let p = shop_price(m, m.r32(ASKED) as i32);
    m.w32(ASKED, p as u32);
    scaled_offer(m);
}

/// 91F7C: an item left with the repairer priced: 10% of its value, 75%
/// for a magic one; the price at least 1.
fn price_repair_item(m: &mut Machine, o: u32) -> u32 {
    if m.r8(o) == 2 && m.r16(o + 0x15) & 0x200 == 0 {
        let v = m.r32(o + 0x6B);
        let x = if sx(m.r16(o + 0x8A)) == -1 { v.wrapping_mul(10) } else { v.wrapping_mul(0x4B) };
        m.w32(ASKED, m.r32(ASKED).wrapping_add(x / 100));
        if (m.r32(ASKED) as i32) < 1 {
            m.w32(ASKED, 1);
        }
    }
    0
}

/// 96A14: the repairer's price for the pile (91F7C, at least 1) at the
/// shop's prices, the offer scaled.
fn price_repair(m: &mut Machine) {
    m.w32(ASKED, 0);
    let root = m.r32(m.r32(PILE).wrapping_add(0x3F));
    post_order(m, root, &mut price_repair_item);
    let a = (m.r32(ASKED) as i32).max(1);
    m.w32(ASKED, a as u32);
    let p = shop_price(m, a);
    m.w32(ASKED, p as u32);
    scaled_offer(m);
}

/// 984E0: identifying costs a tenth (×19h / 256) of each item's value.
fn price_identify(m: &mut Machine) {
    m.w32(ASKED, 0);
    let mut o = m.r32(m.r32(PILE).wrapping_add(0x3F));
    while o != 0 {
        let v = m.r32(o + 0x6B).wrapping_mul(0x19) >> 8;
        m.w32(ASKED, m.r32(ASKED).wrapping_add(v));
        o = m.r32(o + 0x37);
    }
    m.w32(OFFERED, m.r32(ASKED));
}

/// 98538: every item on the pile identified (+71h bit 5).
fn mark_identified(m: &mut Machine) {
    let mut o = m.r32(m.r32(PILE).wrapping_add(0x3F));
    while o != 0 {
        m.w8(o + 0x71, m.r8(o + 0x71) | 0x20);
        o = m.r32(o + 0x37);
    }
}

/// 99391: every item on the pile left for repair (kind 36h).
fn mark_repairing(m: &mut Machine) {
    let mut o = m.r32(m.r32(PILE).wrapping_add(0x3F));
    while o != 0 {
        m.w8(o, 0x36);
        o = m.r32(o + 0x37);
    }
}

/// 9848E: pay the identifying spell's cost [1AA458] in spell points
/// (+8Dh) when they reach it; 1 when paid.
fn pay_spell(m: &mut Machine) -> u32 {
    let sp = m.r32(PLAYER).wrapping_add(0x8D);
    let cost = m.r32(0x1A_A458) as i32;
    if sx(m.r16(sp)) < cost {
        return 0;
    }
    m.w16(sp, m.r16(sp).wrapping_sub(m.r16(0x1A_A458)));
    1
}

/// 980DF: identify by spell (the Mages Guild's 0Bh building, unless its
/// +12h is 28h: haggle instead): each item on the pile, while the spell
/// points last, identified when the skill +21Eh beats 1..100; "%d of %d
/// identified" ([1846FC]); the identified items given to the player.
fn identify_body(m: &mut Machine, h: &mut impl ActionHooks) -> Option<()> {
    let shop = m.r32(SHOP);
    if m.r8(shop.wrapping_add(0x18)) == 0xB && m.r16(shop.wrapping_add(0x12)) == 0x28 {
        remark(m, &mut Trade(h));
        return Some(());
    }
    if pay_spell(m) == 0 {
        h.call(m, 0x3_EC2A, &[0x17_722B, 1]);
        return Some(());
    }
    let (mut done, mut tried) = (0u32, 0u32);
    let mut o = m.r32(m.r32(PILE).wrapping_add(0x3F));
    while o != 0 {
        if pay_spell(m) != 0 {
            let skill = m.r8(m.r32(PLAYER).wrapping_add(0x21E)) as i32;
            if skill >= range(m, 1, 100)? {
                done += 1;
                m.w8(o + 0x71, m.r8(o + 0x71) | 0x20);
            }
        }
        tried += 1;
        o = m.r32(o + 0x37);
    }
    mc_site(m, INVEN_C, 0xA52);
    sprintf_args(m, TEXT, m.r32(0x18_46FC), &[done, tried])?;
    h.call(m, 0x3_EC2A, &[TEXT, 1]);
    let mut o = m.r32(m.r32(PILE).wrapping_add(0x3F));
    while o != 0 {
        let next = m.r32(o + 0x37);
        if m.r16(o + 0x71) & 0x20 != 0 {
            give_item(m, o);
        }
        o = next;
    }
    Some(())
}

#[doc = "As the routine above; None where it faults (a bad pointer)."]
pub fn identify(m: &mut Machine, h: &mut impl ActionHooks) -> Option<()> {
    m.guard(|m| identify_body(m, h)).flatten()
}

/// 99211: may the repairer take this item (block `b`)? Not while another
/// waits at a guild repairer (0Bh with a full pile), not holding
/// anything, not arrows 3/12h, not undamaged (message 18h). 1 when yes.
pub fn repair_accepts(m: &mut Machine, h: &mut impl ActionHooks, b: u32) -> u32 {
    if m.r32(m.r32(PILE).wrapping_add(0x3F)) != 0 && m.r8(m.r32(SHOP).wrapping_add(0x18)) == 0xB {
        h.call(m, 0x3_EC2A, &[0x17_7300, 1]);
        return 0;
    }
    if m.r32(m.r32(SELECTED).wrapping_add(0x3F)) != 0 {
        h.call(m, 0x3_EC2A, &[0x17_7323, 1]);
        return 0;
    }
    if (m.r16(b.wrapping_add(0x20)) == 3 && m.r16(b.wrapping_add(0x22)) == 0x12)
        || m.r16(b.wrapping_add(0x2C)) == m.r16(b.wrapping_add(0x2E))
    {
        h.call(m, 0x3_F09F, &[0x18, 1]);
        return 0;
    }
    1
}

/// 992FA: at the repairer, when the item clicked will be ready: at a
/// guild (0Bh) a day plus a day per [1A4A14]+1 shares of the damage
/// (in units of 23280h), else the repair schedule (9830F).
pub fn repair_due(m: &mut Machine, h: &mut impl ActionHooks) {
    if m.r32(SHOP_KIND) != 3 {
        return;
    }
    if m.r8(m.r32(SHOP).wrapping_add(0x18)) == 0xB {
        let o = m.r32(SELECTED);
        let damage = (m.r16(o.wrapping_add(0x75)) as i32).wrapping_sub(m.r16(o.wrapping_add(0x73)) as i32);
        let per = m.r8(m.r32(0x1A_4A14)) as i32 + 1;
        let t = (crate::random::div0(damage, per).wrapping_mul(0x5A0)) / 0x23280;
        m.w32(o.wrapping_add(0x2B), (t as u32).wrapping_add(0x5A0).wrapping_add(m.r32(CLOCK)));
    } else {
        // 9830F starts from two stack words it never sets: the hooks
        // answer what the original's stack holds there (0: the longest
        // time [ebp-34h], 1: its index [ebp-2Ch])
        let longest = h.call(m, 0x9_830F, &[0]) as i32;
        let index = h.call(m, 0x9_830F, &[1]) as i32;
        crate::inventory::repair_schedule(m, longest, index);
    }
}

/// 98F7A: the weapons in hand: `when` 0 notes them (slots 1BBh/1C3h and
/// their kinds); afterwards the weapon tallies [19597C]/[195980] move by
/// the speed table (17887F) of the weapon put away and the one taken up.
pub fn weapons_held(m: &mut Machine, when: u32) {
    let mut add = [0u32; 2];
    for k in 0..2 {
        let now = slot_word(m, WEAPON_SLOTS[k]);
        if when == 0 {
            if k == 0 {
                m.w32(HELD_WEAPON[0], 0);
                m.w32(HELD_WEAPON[1], 0);
            }
            if now != 0 {
                m.w32(HELD_WEAPON[k], now);
                let kind = m.r16(now.wrapping_add(0x69)) as u32;
                if m.faulted() {
                    // the original stops at the bad weapon pointer (98FDA)
                    return;
                }
                m.w32(HELD_KIND[k], kind);
            }
        } else if m.r32(HELD_WEAPON[k]) != now {
            if m.r32(HELD_WEAPON[k]) != 0 {
                add[k] = m.r32(0x17_887F + m.r32(HELD_KIND[k]).wrapping_mul(4));
            }
            if now != 0 {
                let k2 = m.r16(now.wrapping_add(0x69)) as u32;
                if m.faulted() {
                    return;
                }
                add[k] = add[k].wrapping_add(m.r32(0x17_887F + k2 * 4));
            }
        }
    }
    for k in 0..2 {
        m.w32(WEAPON_TALLY[k], m.r32(WEAPON_TALLY[k]).wrapping_add(add[k]));
    }
}

/// 98F50: every carried item gets an id of class 100 (92280).
fn renumber_all(m: &mut Machine) {
    let root = m.r32(m.r32(PLAYER_ENTITY).wrapping_add(0x3F));
    post_order(m, root, &mut |m: &mut Machine, o| {
        if m.r8(o) == 2 && m.r32(o + 0x1F) >> 16 != 100 {
            let id = new_id(m, 100);
            m.w32(o + 0x1F, id);
        }
        0
    });
}

/// The enchantment points' spell costs (3A0C0) for real.
struct Costs;

impl crate::item::ItemHooks for Costs {
    fn spell_cost(&mut self, m: &mut Machine, spell: u32, caster: u32) -> u32 {
        crate::spell::spell_cost(m, spell, caster).unwrap_or(0) as u32
    }
}

/// 991E7 / 99155: each carried magic item kept loose in the inventory
/// (no person between it and its container, the container's +1Bh below 5)
/// gets its value from its enchantment points (5879B).
pub fn refresh_values(m: &mut Machine) {
    let root = m.r32(m.r32(PLAYER_ENTITY).wrapping_add(0x3F));
    post_order(m, root, &mut |m: &mut Machine, o| {
        if m.r8(o) != 2 {
            return 0;
        }
        let mut c = m.r32(o + 0x43);
        while m.r8(c) != 0x34 {
            if m.r8(c) == 1 {
                return 0;
            }
            c = m.r32(c + 0x43);
        }
        if m.r16(c + 0x1B) < 5 && sx(m.r16(o + 0x8A)) != -1 {
            let v = crate::item::item_points(m, &mut Costs, o + 0x47);
            m.w32(o + 0x6B, v);
        }
        0
    });
}

/// 971C1 / 97271: when no horse's deed (17h/0) is carried, the wagon is
/// deleted.
pub fn drop_wagon_unless_horse(m: &mut Machine) -> Option<()> {
    m.w8(0x19_0CE4, 0);
    post_order(m, m.r32(PLAYER_ENTITY), &mut |m: &mut Machine, o| {
        if m.r8(o) == 2 && m.r16(o + 0x67) == 0x17 && m.r16(o + 0x69) == 0 {
            m.w8(0x19_0CE4, m.r8(0x19_0CE4).wrapping_add(1));
            m.w32(0x19_5B50, o);
        }
        0
    });
    if m.r8(0x19_0CE4) == 0 && m.r32(WAGON) != 0 {
        delete_tree(m, m.r32(WAGON))?;
        m.w32(WAGON, 0);
    }
    Some(())
}

/// 9721F: the wagon made when there is none (a child of the player, kind
/// 34h, +15h 3, +1Bh 4).
pub fn make_wagon(m: &mut Machine) -> Option<()> {
    if m.r32(WAGON) != 0 {
        return Some(());
    }
    let w = create_child(m, m.r32(PLAYER_ENTITY), 0, 0)?;
    m.w32(WAGON, w);
    m.w8(w, 0x34);
    m.w16(w + 0x15, 3);
    m.w16(w + 0x1B, 4);
    Some(())
}

/// 973B3: `n` more arrows for `owner`: onto the first arrows stack below
/// it (91D20), capped at 199, else a new stack (6Bh, 3/12h) holding `n`,
/// given when the owner is the player.
pub fn add_arrows(m: &mut Machine, h: &mut impl crate::itemgen::ItemHooks, owner: u32, n: u32) -> Option<()> {
    m.w32(crate::inventory::ARROWS, 0);
    let first = m.r32(owner.wrapping_add(0x3F));
    search(m, first, &mut is_arrows);
    let a = m.r32(crate::inventory::ARROWS);
    if a == 0 {
        let p = create_child(m, owner, 0, 0x6B)?;
        m.w32(crate::inventory::ARROWS, p);
        m.w8(p, 2);
        m.w16(p + 0x1D, 0x3E6);
        m.w16(p + 0x1B, 0);
        item_of_kind(m, h, 3, 0x12, p + 0x47)?;
        m.w8(p + 0x78, n as u8);
        if owner == m.r32(PLAYER_ENTITY) {
            give_item(m, p);
        }
    } else {
        let v = (n as i32).wrapping_add(m.r8(a + 0x78) as i32).min(199);
        m.w8(a + 0x78, v as u8);
    }
    Some(())
}

/// 135D00 for (archive, record), and once more after 135E39 if it gave 0:
/// the picture's record (+0Ch its header).
fn texture_record(m: &mut Machine, h: &mut impl ActionHooks, arch: u32, rec: u32) -> u32 {
    let mut r = h.call(m, 0x13_5D00, &[arch, rec, 0xFFFF_FFFF]);
    if r == 0 {
        h.call(m, 0x13_5E39, &[]);
        r = h.call(m, 0x13_5D00, &[arch, rec, 0xFFFF_FFFF]);
    }
    r
}

/// The sprite C0700 for a header `hdr` (+4 width, +6 height, +8 flags -
/// drawn shaded, 8000h - +0Eh the offset of its pixels): None where it
/// faults, or where the original runs into garbage (a modelled stop).
fn sprite_of(m: &mut Machine, hdr: u32, x: u32, y: u32, w: u32, ht: u32) -> Option<()> {
    let sw = m.r16(hdr.wrapping_add(4)) as u32;
    let sh = m.r16(hdr.wrapping_add(6)) as u32;
    let flags = (m.r16(hdr.wrapping_add(8)) | 0x8000) as u32;
    let data = hdr.wrapping_add(m.r32(hdr.wrapping_add(0xE)));
    match crate::image::sprite(m, x, y, w, ht, sw, sh, flags, data)? {
        crate::image::Sprite::Done => Some(()),
        crate::image::Sprite::Garbage => None,
    }
}

/// 93A6A: the item block `b`'s picture (archive +32h >> 7, record +32h &
/// 7Fh, through 135D00) shrunk to fit row `row` of the cell table `table`
/// less 4 each way (7D19B, on its stack words) and centred in it, shaded
/// (C0700 with flags | 8000h).
pub fn item_picture(m: &mut Machine, h: &mut impl ActionHooks, b: u32, table: u32, row: u32) -> Option<()> {
    let id = m.r16(b.wrapping_add(0x32)) as u32;
    let rec = texture_record(m, h, id >> 7, id & 0x7F);
    let hdr = m.r32(rec.wrapping_add(0xC));
    let c = row.wrapping_mul(0xC).wrapping_add(table);
    let (x0, y0) = (sx(m.r16(c)), sx(m.r16(c.wrapping_add(2))));
    let (x1, y1) = (sx(m.r16(c.wrapping_add(4))), sx(m.r16(c.wrapping_add(6))));
    let cx = (x0 + x1) >> 1;
    let cy = (y0 + y1) >> 1;
    let bw = m.r16(c.wrapping_add(4)).wrapping_sub(m.r16(c)).wrapping_sub(4);
    let bh = m.r16(c.wrapping_add(6)).wrapping_sub(m.r16(c.wrapping_add(2))).wrapping_sub(4);
    let (w, ht) = crate::image::fit_size(
        m.r16(hdr.wrapping_add(4)),
        m.r16(hdr.wrapping_add(6)),
        bw as i16 as i32 as u32,
        bh as i16 as i32 as u32,
    );
    let (w, ht) = (w as i16 as i32, ht as i16 as i32);
    if m.faulted() {
        return None;
    }
    let x = (cx as i16 as i32).wrapping_sub(w >> 1);
    let y = (cy as i16 as i32).wrapping_sub(ht >> 1);
    sprite_of(m, hdr, x as u32, y as u32, w as u32, ht as u32)
}

/// 93BD9: the gold's picture - record 3 of the CIF at [1AA440] - shrunk
/// to fit row `row` of the cell table `table` less 4 each way, its rows
/// copied into the work buffer 100h apart and drawn centred with the
/// sprite C0700 (flags 0), then the carried weight (47F95) printed into
/// [1903A4] and written in colours 91h / 9Ch at the corner of the cell
/// whose row is the picture's HEIGHT (the copy loop's counter, left over:
/// a kept bug).
pub fn gold_picture(m: &mut Machine, table: u32, row: u32) -> Option<()> {
    let c = row.wrapping_mul(0xC).wrapping_add(table);
    let cx = (sx(m.r16(c)) + sx(m.r16(c.wrapping_add(4)))) >> 1;
    let cy = (sx(m.r16(c.wrapping_add(2))) + sx(m.r16(c.wrapping_add(6)))) >> 1;
    let mut rec = m.r32(0x1A_A440);
    for _ in 0..3 {
        rec = rec.wrapping_add(m.r16(rec.wrapping_add(0xA)) as u32).wrapping_add(0xC);
    }
    let (sw, sh) = (m.r16(rec.wrapping_add(4)), m.r16(rec.wrapping_add(6)));
    let bw = m.r16(c.wrapping_add(4)).wrapping_sub(m.r16(c)).wrapping_sub(4) as i16 as i32;
    let bh = m.r16(c.wrapping_add(6)).wrapping_sub(m.r16(c.wrapping_add(2))).wrapping_sub(4) as i16 as i32;
    let (w, ht) = crate::image::fit_size(sw, sh, bw as u32, bh as u32);
    if m.faulted() {
        return None;
    }
    let mut i = 0u32;
    while (m.r16(rec.wrapping_add(6)) as i32) > i as i32 {
        let dst = (i << 8).wrapping_add(m.r32(crate::image::WORK));
        let n = m.r16(rec.wrapping_add(4)) as u32;
        let src = rec.wrapping_add(0xC).wrapping_add(n.wrapping_mul(i));
        memcpy_at(m, dst, src, n, 0x17_704C, 0x313, 4);
        if m.faulted() {
            return None;
        }
        i = i.wrapping_add(1);
    }
    let (w, ht) = (w as i16 as i32, ht as i16 as i32);
    let x = (cx as i16 as i32).wrapping_sub(w >> 1);
    let y = (cy as i16 as i32).wrapping_sub(ht >> 1);
    let data = m.r32(crate::image::WORK);
    match crate::image::sprite(m, x as u32, y as u32, w as u32, ht as u32, sw as u32, sh as u32, 0, data)? {
        crate::image::Sprite::Done => {}
        crate::image::Sprite::Garbage => return None,
    }
    mc_site(m, 0x17_704C, 0x317);
    let s = crate::text::weight_text(m)?;
    crate::printf::sprintf_args(m, 0x19_03A4, 0x17_70C0, &[s])?;
    let c = i.wrapping_mul(0xC).wrapping_add(table);
    let tx = m.r16(c).wrapping_add(3) as i16 as i32;
    let ty = m.r16(c.wrapping_add(2)).wrapping_add(2) as i16 as i32;
    if m.faulted() {
        return None;
    }
    crate::screen::text_in(m, 0x19_03A4, tx, ty, 0x91, 0x9C)
}

/// 93DCB: the mark (archive `arch`, record `rec`, through 135D00) centred
/// in row `row` of the cell table `table` at its own size, shaded.
pub fn mark(m: &mut Machine, h: &mut impl ActionHooks, arch: u32, rec: u32, table: u32, row: u32) -> Option<()> {
    let r = texture_record(m, h, arch, rec);
    let hdr = m.r32(r.wrapping_add(0xC));
    let c = row.wrapping_mul(0xC).wrapping_add(table);
    let cx = (sx(m.r16(c)) + sx(m.r16(c.wrapping_add(4)))) >> 1;
    let cy = (sx(m.r16(c.wrapping_add(2))) + sx(m.r16(c.wrapping_add(6)))) >> 1;
    let w = m.r16(hdr.wrapping_add(4)) as i32;
    let ht = m.r16(hdr.wrapping_add(6)) as i32;
    if m.faulted() {
        return None;
    }
    sprite_of(m, hdr, cx.wrapping_sub(w >> 1) as u32, cy.wrapping_sub(ht >> 1) as u32, w as u32, ht as u32)
}
