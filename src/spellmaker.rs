//! spells.c: the spellmaker's rules - the spell being made (effects and
//! their settings, element, target, icon), what it costs in gold and how it
//! goes into the player's spellbook, and the spell library SPELLS.STD the
//! spellmaker saves to and loads from (right-click on its buttons). The
//! screen itself (37014's drawing, 38911's setting page, the list and pick
//! windows) and its sounds and messages are hooks (`SpellmakerHooks`); a
//! test drives each rule with scripted state.
//!
//! The spell record is spell.rs's (59h bytes; at [178A0A], 196036 while
//! making one); here also:
//!   08 + 2n  word  effect n's cost as the setting page last showed it
//!   2F       name (18h bytes; empty: not named yet)
//!   48       icon (0..44h)   49  spell id (unique in the book and library)
//! Its effect slots hold a type (FFh: free) and subtype (FFh: none).
//!
//! The spellmaker's state:
//!   195F30 word  effect slot being set      19962C word  slot whose menu
//!                                                         is open (-1 none)
//!   19962E byte  the settings the effect has (1 duration, 2 chance,
//!                4 magnitude; 0: the setting page is shut)
//!   19962F byte  the effects' target class (0, 1, or 2 for any)
//!   195B7C dword the pick list's callback (38228 effect, 3817F subtype)
//! Tables by effect type: 17A8B2 the element class (0: no element but
//! magic), 17A87F the target class, 17A8E5 (words) the help text, 182686
//! the name, 182752 + 30h*type the subtype names (0-terminated pointers);
//! by type*12 + subtype: 17A94B the settings, 17AF6B the cost factor set.
//!
//! SPELLS.STD: 80h records of 59h bytes (an empty name is a free slot),
//! read whole into the work buffer [195C44] and written back 2C80h bytes
//! under the hard-disk root. [195B04] holds the library as loaded at the
//! start, which spell ids are checked against.

use crate::archive::ArchiveHooks;
use crate::character::{add_skill_uses, memchr};
use crate::cstring::{memcpy_at, memset_at, strcat_at, strcpy_at, strlen};
use crate::disk::{load_file, write_hd};
use crate::heap::release;
use crate::machine::Machine;
use crate::money::{can_afford, take_gold, wealth};
use crate::object::{count_kind, create_child, find_item, new_id, post_order};
use crate::random::rem0;
use crate::spell::{COST_RECORD, FACTORS, FOUND_OBJECT, FOUND_SLOT, cost_formula, spell_cost};
use crate::text::itoa;

pub trait SpellmakerHooks: ArchiveHooks {
    /// The keyboard interrupt letting go of the key [142309] that 37732
    /// spins on at 37740 (the hook clears it; harness: a code hook there).
    fn release_key(&mut self, m: &mut Machine);
    /// 3F09F: a message box from TEXT.RSC record `id`.
    fn message(&mut self, m: &mut Machine, id: u32, arg: u32);
    /// 3EC2A: a notice with the text at `text`.
    fn notice(&mut self, m: &mut Machine, text: u32, arg: u32);
    /// 69938: a sound.
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32);
    /// 7D24F: open the pick list `items` (names, each 0-terminated, an
    /// empty one last); the choice goes to the callback at [195B7C].
    fn list(&mut self, m: &mut Machine, items: u32);
    /// 39C09: the player picks a library spell (its record in the work
    /// buffer, as 39D24 lists them), or 0.
    fn pick(&mut self, m: &mut Machine) -> u32;
    /// 3F181: show TEXT.RSC record `id` in the help area.
    fn help_text(&mut self, m: &mut Machine, id: u32);
    /// CB552: draw the picture `pic`.
    fn blit(&mut self, m: &mut Machine, pic: u32);
    /// 3F358: redraw the screen.
    fn redraw(&mut self, m: &mut Machine);
    /// 12B49E: put the mouse cursor at (x, y).
    fn cursor(&mut self, m: &mut Machine, x: u32, y: u32);
    /// 7CA1F: draw the text at `text` at (x, y) in colours `a`, `b`.
    fn text(&mut self, m: &mut Machine, text: u32, x: u32, y: u32, a: u32, b: u32);
    /// 7CAEB: draw the number `value` in the box (x0, y0)-(x1, y1).
    fn number(&mut self, m: &mut Machine, rect: [u32; 4], value: u32);
    /// 12DB50: select font `n`.
    fn font(&mut self, m: &mut Machine, n: u32);
    /// CE31C: copy a `w` x `h` part of a picture from `src` to `dst`.
    fn image(&mut self, m: &mut Machine, src: u32, dst: u32, w: u32, h: u32);
    /// CD20E: draw spell icon `icon` at (x, y).
    fn icon(&mut self, m: &mut Machine, x: u32, y: u32, icon: u32);
    /// 5A5D2: draw the text at `text` in a field `w` wide at row `y`.
    fn label(&mut self, m: &mut Machine, text: u32, w: u32, y: u32);
    /// 7EC8F: the screen's button tips (the table at 17B23F).
    fn tips(&mut self, m: &mut Machine);
    /// 392AD: run the open pick list: the entry chosen, or negative.
    fn poll_list(&mut self, m: &mut Machine) -> u32;
    /// 7D62B: a menu from TEXT.RSC record `id` (the answer comes in
    /// [196271] on a later frame).
    fn menu(&mut self, m: &mut Machine, id: u32);
    /// A handler reached by address (37856, the name entry: name_entry), called
    /// with `arg`.
    fn button(&mut self, m: &mut Machine, handler: u32, arg: u32);
}

/// The spell record the spellmaker works on.
pub const WORK_RECORD: u32 = 0x19_6036;
pub const MENU_SLOT: u32 = 0x19_962C;
pub const SETTINGS: u32 = 0x19_962E;
pub const TARGET_CLASS: u32 = 0x19_962F;
/// The setting being dragged and how far (38911).
pub const DRAG: u32 = 0x19_9628;
pub const LIST_CALLBACK: u32 = 0x19_5B7C;
pub const WORK: u32 = 0x19_5C44;
pub const LIBRARY: u32 = 0x19_5B04;
/// Mouse buttons (1 left, 2 right).
pub const BUTTONS: u32 = 0x12_AC00;
/// Bit 1: the spell library may be used.
pub const LIBRARY_ALLOWED: u32 = 0x19_5AE8;
const SEARCH_ID: u32 = 0x19_9630;
const PLAYER_OBJ: u32 = 0x19_5AA0;
const SOUND_SOURCE: u32 = 0x19_5AA4;
const SCREEN_FLAGS: u32 = 0x19_40D5;

const ELEMENT_CLASS: u32 = 0x17_A8B2;
const TARGET_TABLE: u32 = 0x17_A87F;
const SETTINGS_TABLE: u32 = 0x17_A94B;
const HELP_TEXT: u32 = 0x17_A8E5;
const NAMES: u32 = 0x18_2686;
const SUB_NAMES: u32 = 0x18_2752;
const FACTOR_INDEX: u32 = 0x17_AF6B;
const FACTOR_SETS: u32 = 0x17_AE13;
const ELEMENT_MULT: u32 = 0x17_B235;
const SCHOOL: u32 = 0x17_A84C;
const SCHOOL_SKILL: u32 = 0x18_5C34;

/// "spells.c", "spells.std", "You do not have a spellbook."
const SPELLS_C: u32 = 0x17_0B13;
const SPELLS_STD: u32 = 0x17_0B69;
const NO_SPELLBOOK: u32 = 0x17_0B4C;
/// "info01i0.img", "mask01i0.img", "mask05i0.img".
const PICTURES: [u32; 3] = [0x17_0AEC, 0x17_0AF9, 0x17_0B06];
const PICTURE_PTRS: [u32; 3] = [0x19_5BE8, 0x19_5B58, 0x19_9624];
const FREED: u32 = 0x9797_9797;
const LIBRARY_SIZE: u32 = 0x2C80;

fn rec(m: &Machine) -> u32 {
    m.r32(COST_RECORD)
}

fn right_click(m: &Machine) -> bool {
    m.r8(BUTTONS) & 2 != 0
}

/// A right-click on a button: its help text.
fn help(m: &mut Machine, h: &mut impl SpellmakerHooks, id: u32) {
    m.w8(SCREEN_FLAGS, m.r8(SCREEN_FLAGS) | 1);
    h.message(m, id, 1);
}

/// The menu's answer for the effect in [19962C]: 1 edit, else delete.
const MENU_ANSWER: u32 = 0x19_6271;
/// Bit 4: a pick list is open.
const LIST_OPEN: u32 = 0x19_40D4;
const MODE: u32 = 0x19_6274;
/// The screen's buttons (x0, y0, x1, y1, handler), 12h of them.
const BUTTON_TABLE: u32 = 0x17_B23F;
const ELEMENT_BUTTONS: [u32; 5] = [0x3_78D1, 0x3_7934, 0x3_7997, 0x3_79FA, 0x3_7A5D];
const TARGET_BUTTONS: [u32; 5] = [0x3_7B6A, 0x3_7BCE, 0x3_7C31, 0x3_7C94, 0x3_7CF7];

/// "%s : " and the field's codes (F8h, blanks) for the name's prompt.
const NAME_FMT: u32 = 0x17_0B1E;

/// 37856: the name button (and %sp): spells.c's sprintf (A0ED9 at line
/// 2E8h, A0F5C) of the prompt [17D1F6] into [195C44] + D6D8h, a 0 one
/// past its end; the text field (8C566) on the name of the spell the
/// pointer [178A0A] holds (+2Fh), 18h long; the prompt in the box
/// (3EC2A(text, 2)), whose EAX it returns (%sp's text). None where it
/// faults.
pub fn name_entry(m: &mut Machine, h: &mut impl crate::smallbits::SmallHooks) -> Option<u32> {
    let buf = m.r32(WORK).wrapping_add(0xD6D8);
    crate::heap::mc_site(m, SPELLS_C, 0x2E8);
    let prompt = m.r32(0x17_D1F6);
    crate::printf::sprintf_args(m, buf, NAME_FMT, &[prompt])?;
    let n = crate::cstring::strlen(m, buf);
    m.w8(n.wrapping_add(buf).wrapping_add(1), 0);
    if m.faulted() {
        return None;
    }
    let name = m.r32(0x17_8A0A).wrapping_add(0x2F);
    h.call(m, 0x8_C566, &[name, 0x18]);
    let r = h.call(m, 0x3_EC2A, &[buf, 2]);
    if m.faulted() { None } else { Some(r) }
}

/// Run handler `addr` of the spellmaker's tables with `arg` (the
/// original calls through the table; 37856 goes by address, through
/// `button`, to name_entry).
fn dispatch(m: &mut Machine, h: &mut impl SpellmakerHooks, addr: u32, arg: u32) -> Option<()> {
    if let Some(e) = ELEMENT_BUTTONS.iter().position(|&a| a == addr) {
        set_element(m, h, e as u8);
    } else if let Some(t) = TARGET_BUTTONS.iter().position(|&a| a == addr) {
        set_target(m, h, t as u8);
    } else {
        match addr {
            0x3_7E07 => buy(m, h)?,
            0x3_8067 => new_spell(m, h)?,
            0x3_7732 => {
                close(m, h)?;
            }
            0x3_83CC => effect_menu(m, h),
            0x3_9993 => icon_button(m),
            0x3_99FD => cycle_icon(m, 1),
            0x3_9A46 => cycle_icon(m, -1),
            0x3_8228 => choose_effect(m, h, arg),
            0x3_817F => choose_subtype(m, arg),
            _ => h.button(m, addr, arg),
        }
    }
    Some(())
}

/// 37014: the spellmaker's frame, while it is open (36F69): the screen
/// with the spell points, the wealth, the gold price shown (the effects'
/// cost words summed to 16 bits, times the target's multiplier, halved,
/// times 4), the spell-point cost (3A0C0), name, element, target, icon
/// and effects; the effect slots' clicks (390D3); an open pick list's
/// choice to its callback; the setting page (38911); the effect menu's
/// answer (1: edit - its settings opened, or with none its cost word set
/// by its formula; else the effect deleted, its settings reset to 1);
/// the menu forgotten outside mode 8; the tips; a key closes it (37732);
/// a click on a button runs it (in mode 2, no page or list open).
pub fn frame(m: &mut Machine, h: &mut impl SpellmakerHooks) -> Option<()> {
    if open(m, h, 0)? == 0 {
        return Some(());
    }
    let pic = m.r32(PICTURE_PTRS[0]);
    h.blit(m, pic);
    h.font(m, 4);
    let r = rec(m);
    let sum = m.r16(r + 8).wrapping_add(m.r16(r + 0xA)).wrapping_add(m.r16(r + 0xC));
    let mult = m.r16(ELEMENT_MULT + 2 * m.r8(r + 7) as u32) as i16 as i32;
    let gold = (sum as i16 as i32).wrapping_mul(mult) >> 1;
    let caster = m.r32(0x19_5BE0);
    let points = m.r16(caster + 0x8D) as i16 as i32;
    let buf = 0x19_03A4;
    let s = itoa(m, points, buf);
    h.text(m, s, 0x2B, 0x95, 0x91, 0x9C);
    let w = wealth(m) as i32;
    let s = itoa(m, w, buf);
    h.text(m, s, 0x28, 0x9E, 0x91, 0x9C);
    let s = itoa(m, (gold as i16 as i32) << 2, buf);
    h.text(m, s, 0x3B, 0xA7, 0x91, 0x9C);
    let cost = spell_cost(m, r, caster)?;
    let s = itoa(m, cost, buf);
    h.text(m, s, 0x46, 0xB0, 0x91, 0x9C);
    let r = rec(m);
    h.text(m, r + 0x2F, 0x3C, 0xB9, 0x91, 0x9C);
    let (screen, masks) = (m.r32(0x14_3550), m.r32(PICTURE_PTRS[1]));
    let e = m.r8(r + 6) as u32;
    h.image(m, masks + e * 0x280 + 0x18, screen + e * 0x1400 + 0x8FAB, 0x10, 0x10);
    let t = m.r8(r + 7) as u32;
    h.image(m, masks + t * 0x280, screen + t * 0x1400 + 0x8F93, 0x18, 0x10);
    let icon = m.r8(r + 0x48) as u32;
    h.icon(m, 0x120, 0x5E, icon);
    h.font(m, 1);
    m.w8(0x12_B508, 0x92);
    for i in 0..3u32 {
        let r = rec(m);
        let ty = m.r8(r + 2 * i) as u32;
        if ty == 0xFF {
            continue;
        }
        let name = m.r32(NAMES + 4 * ty);
        strcpy_at(m, buf, name, 0xA0, SPELLS_C, 0x281);
        let sub = m.r8(r + 2 * i + 1) as u32;
        let sub_name = SUB_NAMES + ty * 0x30 + 4 * sub;
        if sub != 0xFF && m.r32(sub_name) != 0 {
            strcat_at(m, buf, 0x17_0B1C, SPELLS_C, 0x284, 0xA0);
            let n = m.r32(sub_name);
            strcat_at(m, buf, n, SPELLS_C, 0x285, 0xA0);
        }
        h.label(m, buf, 0xA0, i * 0x20 + 0x1E);
    }
    h.font(m, 4);
    if m.r8(SETTINGS) == 0 && m.r8(LIST_OPEN) & 4 == 0 {
        slot_clicks(m, h);
    }
    if m.r8(LIST_OPEN) & 4 != 0 {
        let i = h.poll_list(m) as u16 as i16;
        if i > -1 {
            let v = m.r8(m.r32(WORK).wrapping_add(i as i32 as u32) + 0x7D00) as u32;
            let cb = m.r32(LIST_CALLBACK);
            dispatch(m, h, cb, v)?;
        }
    }
    setting_page(m, h)?;
    let menu = m.r16(MENU_SLOT) as i16;
    if menu > -1 && m.r8(MENU_ANSWER) != 0 {
        let r = rec(m);
        let at = r.wrapping_add((menu as i32 as u32).wrapping_mul(2));
        if m.r8(MENU_ANSWER) == 1 {
            m.w16(FOUND_SLOT, menu as u16);
            let mut sub = m.r8(at + 1) as u32;
            if sub as i16 == 0xFF {
                sub = 0;
            }
            let ty = m.r8(at) as u32;
            m.w8(SETTINGS, m.r8(SETTINGS_TABLE + ty * 12 + sub));
            if m.r8(SETTINGS) == 0 {
                let kind = m.r8(COST_KIND + ty);
                let cost = cost_formula(m, kind)?;
                m.w16(at + 8, cost as u16);
            }
        } else {
            m.w8(at + 1, 0xFF);
            m.w8(at, 0xFF);
            let n = menu as i32 as u32;
            memset_at(m, r.wrapping_add(0xE).wrapping_add(n.wrapping_mul(3)), 1, 3, SPELLS_C, 0x2A9, 3);
            memset_at(m, r.wrapping_add(0x17).wrapping_add(n.wrapping_mul(3)), 1, 3, SPELLS_C, 0x2AA, 3);
            memset_at(m, r.wrapping_add(0x20).wrapping_add(n.wrapping_mul(5)), 1, 5, SPELLS_C, 0x2AB, 5);
            m.w16(at + 8, 0);
        }
        m.w16(MENU_SLOT, 0xFFFF);
    }
    if m.r16(MENU_SLOT) as i16 > -1 && m.r8(MODE) != 8 {
        m.w16(MENU_SLOT, 0xFFFF);
    }
    if m.r8(SETTINGS) == 0 && m.r8(LIST_OPEN) & 4 == 0 {
        h.tips(m);
    }
    if m.r8(0x14_2309) != 0 && m.r8(SETTINGS) == 0 {
        close(m, h)?;
    }
    if m.r8(BUTTONS) == 0 || m.r8(0x19_6279) != 0 {
        return Some(());
    }
    if m.r8(MODE) != 2 || m.r8(SETTINGS) != 0 || m.r8(LIST_OPEN) & 4 != 0 {
        return Some(());
    }
    for i in 0..0x12u32 {
        let b = BUTTON_TABLE + i * 0xC;
        let (x, y) = (m.r16(MOUSE_X) as i16, m.r16(MOUSE_Y) as i16);
        if x > m.r16(b) as i16 && x < m.r16(b + 4) as i16 && y > m.r16(b + 2) as i16 && y < m.r16(b + 6) as i16 {
            let source = m.r32(SOUND_SOURCE);
            h.sound(m, 0xCB, source, 0x6E);
            let handler = m.r32(b + 8);
            dispatch(m, h, handler, i * 0xC)?;
        }
    }
    Some(())
}

/// 390D3: clicks on the effect slots' rows (each 20h high from 1Eh, a
/// font line tall): a right-click shows the effect's help (4B0h + its
/// text), a left-click opens its menu (record 6ACh) for that slot.
pub fn slot_clicks(m: &mut Machine, h: &mut impl SpellmakerHooks) {
    for s in 0..3u32 {
        if m.r8(rec(m) + 2 * s) == 0xFF {
            continue;
        }
        let top = (s * 0x20 + 0x1E) as i32;
        let inside = |m: &Machine| {
            let y = m.r16(MOUSE_Y) as i16 as i32;
            top < y && y < top + m.r16(0x12_DA44) as i16 as i32
        };
        let (b, held) = (m.r8(BUTTONS), m.r8(0x19_6279));
        if b & 2 != 0 && held != b && inside(m) {
            m.w8(SCREEN_FLAGS, m.r8(SCREEN_FLAGS) | 1);
            let id = effect_text(m, s).wrapping_add(0x4B0) as u16 as i16 as i32 as u32;
            h.message(m, id, 1);
        }
        let (b, held) = (m.r8(BUTTONS), m.r8(0x19_6279));
        if b & 1 != 0 && held != b && inside(m) {
            m.w16(MENU_SLOT, s as u16);
            h.menu(m, 0x6AC);
        }
    }
}

/// 36F69: open the spellmaker (with `opening`: its three pictures, a new
/// spell); 1 while it is open. Already open (mode 2): 1.
pub fn open(m: &mut Machine, h: &mut impl SpellmakerHooks, opening: u32) -> Option<u32> {
    if m.r8(0x19_626F) == 2 {
        return Some(1);
    }
    if opening != 0 {
        m.w8(0x19_6274, 2);
        for (name, at) in PICTURES.into_iter().zip(PICTURE_PTRS) {
            let p = load_file(m, h, name, 0)?;
            m.w32(at, p);
        }
        m.w8(0x19_6272, 1);
        m.w8(0x19_40D8, m.r8(0x19_40D8) | 1);
        new_spell(m, h)?;
    }
    Some((m.r8(0x19_6274) == 2) as u32)
}

/// 37732: close the spellmaker: its pictures freed; 1. A right-click on
/// Exit deletes a library spell instead (or explains the button); 0. The
/// original first spins at 37740 until the key byte [142309] clears (the
/// keyboard interrupt: `release_key`); left down, for ever (None).
pub fn close(m: &mut Machine, h: &mut impl SpellmakerHooks) -> Option<u32> {
    if m.r8(0x14_2309) != 0 {
        h.release_key(m);
        if m.r8(0x14_2309) != 0 {
            return None;
        }
    }
    if right_click(m) {
        if m.r8(LIBRARY_ALLOWED) & 1 != 0 {
            delete_from_library(m, h)?;
        } else {
            help(m, h, 0x716);
        }
        return Some(0);
    }
    m.w8(0x19_6274, 0);
    for (at, line) in PICTURE_PTRS.into_iter().zip([0x2DC, 0x2DD, 0x2DE]) {
        let p = m.r32(at);
        if p != 0 && p != FREED {
            release(m, p, SPELLS_C, line);
            m.w32(at, FREED);
        }
    }
    m.w8(0x19_6272, 0);
    Some(1)
}

/// 378D1 / 37934 / 37997 / 379FA / 37A5D: the element buttons (fire,
/// cold, poison, shock, magic): `element` 0..4 is taken when one of the
/// effects has an element class (37AB7 above 0); magic always. A
/// right-click explains the button (texts 709h..70Dh).
pub fn set_element(m: &mut Machine, h: &mut impl SpellmakerHooks, element: u8) {
    if right_click(m) {
        help(m, h, 0x709 + element as u32);
    } else if element == 4 || element_class(m) as i32 > 0 {
        m.w8(rec(m) + 6, element);
    }
}

/// 37AB7: the highest element class among the three effect slots (a free
/// slot reads the table at FFh).
pub fn element_class(m: &Machine) -> u32 {
    let r = rec(m);
    let class = |i: u32| m.r8(ELEMENT_CLASS + m.r8(r + i) as u32);
    let a = if class(0) > class(2) { class(0) } else { class(2) } as u32;
    let c = class(4) as u32;
    if c as i16 > a as i16 { c } else { a }
}

/// 37B6A / 37BCE / 37C31 / 37C94 / 37CF7: the target buttons (caster,
/// touch, target at range, area around the caster, area at range):
/// `target` 0 is refused when the effects are for others only (class 1),
/// the others when they are for the caster only (class 0). A right-click
/// explains the button (texts 70Eh..712h).
pub fn set_target(m: &mut Machine, h: &mut impl SpellmakerHooks, target: u8) {
    if right_click(m) {
        help(m, h, 0x70E + target as u32);
        return;
    }
    let class = target_class(m);
    if (target == 0 && class != 1) || (target != 0 && class != 0) {
        m.w8(rec(m) + 7, target);
    }
}

/// 37D5A / 37DBB (37DBB for each slot): the effects' target class into
/// [19962F] - the last effect not usable either way decides; 2 (any) when
/// there is none.
pub fn target_class(m: &mut Machine) -> u32 {
    m.w8(TARGET_CLASS, 2);
    let r = rec(m);
    for i in [0, 2, 4] {
        // 37DBB
        let ty = m.r8(r + i);
        if ty != 0xFF {
            let c = m.r8(TARGET_TABLE + ty as u32);
            if c != 2 {
                m.w8(TARGET_CLASS, c);
            }
        }
    }
    m.r8(TARGET_CLASS) as u32
}

/// 37E07: buy the spell: it needs an effect and a name, the gold (the sum
/// of the effects' costs times the target's multiplier times 2), a
/// spellbook among the player's things and room in it (at most 80h
/// spells counted before). The gold is taken, the spell gets a fresh id
/// and goes into the book as a new active-spell object, and the
/// spellmaker starts a new spell. A right-click saves the spell to the
/// library instead (where allowed).
pub fn buy(m: &mut Machine, h: &mut impl SpellmakerHooks) -> Option<()> {
    let r = rec(m);
    if m.r8(r) == 0xFF && m.r8(r + 2) == 0xFF && m.r8(r + 4) == 0xFF {
        return Some(());
    }
    if m.r8(r + 0x2F) == 0 {
        h.message(m, 0x6A8, 1);
        return Some(());
    }
    if right_click(m) {
        if m.r8(LIBRARY_ALLOWED) & 1 != 0 {
            return save_to_library(m, h);
        }
        help(m, h, 0x714);
        return Some(());
    }
    let cost = (m.r16(r + 8) as u32)
        .wrapping_add(m.r16(r + 0xA) as u32)
        .wrapping_add(m.r16(r + 0xC) as u32);
    let mult = m.r16(ELEMENT_MULT + 2 * m.r8(r + 7) as u32) as i16 as i32 as u32;
    let gold = mult.wrapping_mul(cost).wrapping_mul(2);
    if can_afford(m, gold) == 0 {
        h.message(m, 0x6A6, 1);
        return Some(());
    }
    let first = m.r32(m.r32(PLAYER_OBJ) + 0x3F);
    let book = find_item(m, first, 0x1B, 0);
    if book == 0 {
        h.notice(m, NO_SPELLBOOK, 1);
        return Some(());
    }
    if count_kind(m, m.r32(book + 0x3F), 9) as i32 > 0x80 {
        h.message(m, 0x6AD, 1);
        return Some(());
    }
    take_gold(m, gold)?;
    assign_id(m)?;
    let o = create_child(m, book, 0, 0x59)?;
    m.w8(o, 9);
    let id = new_id(m, 0x64);
    m.w32(o + 0x1F, id);
    let r = rec(m);
    memcpy_at(m, o + 0x47, r, 0x59, SPELLS_C, 0x3D5, 4);
    let source = m.r32(SOUND_SOURCE);
    h.sound(m, 0xCE, source, 0x6E);
    new_spell(m, h)?;
    h.message(m, 0x6A9, 1);
    Some(())
}

/// 38067: a new spell: the work record blanked (bytes 1, no name, no
/// effects, magic, cast on the caster, no costs) and made current, no
/// menu open. A right-click loads a library spell instead (where
/// allowed).
pub fn new_spell(m: &mut Machine, h: &mut impl SpellmakerHooks) -> Option<()> {
    if right_click(m) {
        if m.r8(LIBRARY_ALLOWED) & 1 != 0 {
            return load_from_library(m, h);
        }
        help(m, h, 0x715);
        return Some(());
    }
    m.w32(COST_RECORD, WORK_RECORD);
    let r = WORK_RECORD;
    memset_at(m, r, 1, 0x59, SPELLS_C, 0x3F1, 4);
    memset_at(m, r + 0x2F, 0, 0x18, SPELLS_C, 0x3F2, 0x19);
    m.w8(r + 7, 0);
    m.w8(r + 6, 4);
    memset_at(m, r, 0xFF, 6, SPELLS_C, 0x3F7, 6);
    m.w16(r + 0xC, 0);
    m.w16(r + 0xA, 0);
    m.w16(r + 8, 0);
    m.w16(MENU_SLOT, 0xFFFF);
    Some(())
}

/// Copy cost factor set `index` (17AF6B) into FACTORS, through the
/// checked memcpy at `line`.
fn load_factors(m: &mut Machine, index: u32, line: u32) {
    let src = FACTOR_SETS + 8 * m.r8(FACTOR_INDEX.wrapping_add(index)) as u32;
    memcpy_at(m, FACTORS, src, 8, SPELLS_C, line, 8);
}

/// 3817F: the pick list's subtype choice for the effect in slot [195F30]:
/// its cost factors, the subtype into the record, its settings opened.
pub fn choose_subtype(m: &mut Machine, sub: u32) {
    let slot = m.r16(FOUND_SLOT) as i16 as i32 as u32;
    let r = rec(m);
    let ty = m.r8(r.wrapping_add(slot.wrapping_mul(2))) as i16 as i32;
    let index = (ty * 12).wrapping_add(sub as i16 as i32) as u32;
    load_factors(m, index, 0x406);
    m.w8(r.wrapping_add(slot.wrapping_mul(2)).wrapping_add(1), sub as u8);
    m.w8(SETTINGS, m.r8(SETTINGS_TABLE.wrapping_add(index)));
    m.w16(DRAG, 0);
}

/// 38228: the pick list's effect choice `ty`: it goes into the first free
/// slot (none free: the byte before the record); magic when no effect
/// has an element; the target follows the target class (0 for the
/// caster only, at least 1 for others only). An effect without subtypes
/// opens its settings; one with them lists them (callback 3817F).
pub fn choose_effect(m: &mut Machine, h: &mut impl SpellmakerHooks, ty: u32) {
    let slot = slot_of(m, 0xFF);
    m.w16(FOUND_SLOT, slot as u16);
    let r = rec(m);
    let at = r.wrapping_add((slot as u16 as i16 as i32 as u32).wrapping_mul(2));
    m.w8(at, ty as u8);
    if element_class(m) == 0 {
        m.w8(r + 6, 4);
    }
    let class = target_class(m) as i16;
    if class != 2 {
        if class == 0 && m.r8(r + 7) != 0 {
            m.w8(r + 7, 0);
        }
        if class == 1 && m.r8(r + 7) == 0 {
            m.w8(r + 7, 1);
        }
    }
    let t = ty as i16 as i32 as u32;
    let subs = SUB_NAMES.wrapping_add(t.wrapping_mul(0x30));
    if m.r32(subs) == 0 {
        load_factors(m, t.wrapping_mul(12), 0x422);
        m.w16(DRAG, 0);
        m.w8(SETTINGS, m.r8(SETTINGS_TABLE.wrapping_add(t.wrapping_mul(12))));
        return;
    }
    let buf = m.r32(WORK);
    let mut p = buf;
    m.w8(p, 0);
    let mut k: u16 = 0;
    while m.r32(subs + 4 * k as i16 as i32 as u32) != 0 {
        m.w8(m.r32(WORK).wrapping_add(k as i16 as i32 as u32) + 0x7D00, k as u8);
        let name = m.r32(subs + 4 * k as i16 as i32 as u32);
        k = k.wrapping_add(1);
        strcpy_at(m, p, name, 4, SPELLS_C, 0x42F);
        p = p.wrapping_add(strlen(m, p)).wrapping_add(1);
    }
    m.w8(p, 0);
    m.w32(LIST_CALLBACK, 0x3_817F);
    let items = m.r32(WORK);
    h.list(m, items);
}

/// 383CC: the Add Effect button: with a free slot, the list of effects
/// usable with the ones chosen (a target class of their own of 2, or the
/// same as theirs; all when theirs is 2), their types at the work buffer
/// + 7D00h; the choice goes to 38228. A right-click explains the button.
pub fn effect_menu(m: &mut Machine, h: &mut impl SpellmakerHooks) {
    if right_click(m) {
        help(m, h, 0x713);
        return;
    }
    if slot_of(m, 0xFF) == -1 {
        h.message(m, 0x6AB, 1);
        return;
    }
    let class = target_class(m) as u16;
    let buf = m.r32(WORK);
    let types = buf + 0x7D00;
    let mut p = buf;
    let mut n: u32 = 0;
    m.w8(p, 0);
    for t in 0..0x33u32 {
        let name = m.r32(NAMES + 4 * t);
        if name == 0 {
            continue;
        }
        let c = m.r8(TARGET_TABLE + t);
        if c == 2 || class as i16 == 2 || c as u16 == class {
            m.w8(types.wrapping_add(n as i16 as i32 as u32), t as u8);
            n = n.wrapping_add(1);
            strcpy_at(m, p, name, 4, SPELLS_C, 0x454);
            p = p.wrapping_add(strlen(m, p)).wrapping_add(1);
        }
    }
    m.w8(p, 0);
    m.w32(LIST_CALLBACK, 0x3_8228);
    let items = m.r32(WORK);
    h.list(m, items);
}

/// 3853C: the record's first effect slot holding type `ty` (FFh: the
/// first free one), or -1.
pub fn slot_of(m: &Machine, ty: u32) -> i32 {
    let r = rec(m);
    (0..3).find(|&s| m.r8(r + 2 * s) as u16 == ty as u16).map_or(-1, |s| s as i32)
}

/// 38872: add `delta` to the setting byte at `p`, kept within 1 and
/// `max`; its partner at p + `link` (the other end of a range) follows:
/// a minimum behind (link < 0) is lowered to it, a maximum ahead
/// (link > 0) raised to it.
pub fn adjust(m: &mut Machine, p: u32, delta: u32, max: u32, link: u32) {
    m.w8(p, m.r8(p).wrapping_add(delta as u8));
    if m.r8(p) == 0 {
        m.w8(p, 1);
    }
    if m.r8(p) as i16 > max as u16 as i16 {
        m.w8(p, max as u8);
    }
    let link = link as u16 as i16;
    let q = p.wrapping_add(link as i32 as u32);
    if link < 0 && m.r8(q) > m.r8(p) {
        m.w8(q, m.r8(p));
    }
    if link > 0 && m.r8(q) < m.r8(p) {
        m.w8(q, m.r8(p));
    }
}

/// The eleven setting arrows: (offset per slot, offset, maximum, link).
const SETTING_ARROWS: [(u32, u32, u32, u32); 11] = [
    (3, 0x0E, 0x3C, 0),
    (3, 0x0F, 0x3C, 0),
    (3, 0x10, 0x14, 0),
    (3, 0x17, 100, 0),
    (3, 0x18, 100, 0),
    (3, 0x19, 0x14, 0),
    (5, 0x20, 100, 1),
    (5, 0x21, 100, 0xFFFF_FFFF),
    (5, 0x22, 100, 1),
    (5, 0x23, 100, 0xFFFF_FFFF),
    (5, 0x24, 0x14, 0),
];

/// 3859F / 385DE / 3861E / 38660 / 3869F / 386DF / 38721 / 38763 / 387A6 / 387EB / 38830:
/// setting `which` of the effect in slot [195F30]
/// moved by `delta` (38872): duration base, plus, per levels (at most 60,
/// 60, 20), chance the same (100, 100, 20), magnitude base min/max and
/// plus min/max (100, a min pushing its max up, a max pulling its min
/// down) and per levels (20).
pub fn adjust_setting(m: &mut Machine, which: usize, delta: u32) {
    let (stride, off, max, link) = SETTING_ARROWS[which];
    let slot = m.r16(FOUND_SLOT) as i16 as i32 as u32;
    let p = rec(m).wrapping_add(off).wrapping_add(slot.wrapping_mul(stride));
    adjust(m, p, delta as i16 as i32 as u32, max, link);
}

/// The setting page's flags ([1940D5]): 4 while an arrow is dragged.
const DRAGGING: u8 = 4;
/// The drag: the arrow, the step (+1 / -1, or the arrow+1 clicked) and
/// where it started.
const DRAG_ARROW: u32 = 0x19_962A;
const STEP: u32 = 0x19_5F66;
const DRAG_X: u32 = 0x19_5F54;
const DRAG_Y: u32 = 0x19_5F52;
const MOUSE_X: u32 = 0x12_AC04;
const MOUSE_Y: u32 = 0x12_AC06;
/// The arrows' boxes (x0, y0, x1, y1, then the handler): 0-10 the
/// settings' fields (dragged), 11-21 their up halves, 22-32 down halves.
const ARROWS: u32 = 0x17_B317;
const COST_KIND: u32 = 0x17_B202;

fn in_box(m: &Machine, b: u32) -> bool {
    let (x, y) = (m.r16(MOUSE_X) as i16, m.r16(MOUSE_Y) as i16);
    x > m.r16(b) as i16 && x < m.r16(b + 4) as i16 && y > m.r16(b + 2) as i16 && y < m.r16(b + 6) as i16
}

/// Whether setting `which` (0-10) belongs to a group the effect has.
fn has_setting(m: &Machine, which: i32) -> bool {
    let s = m.r8(SETTINGS);
    (which < 3 && s & 1 != 0) || (which < 6 && s & 2 != 0) || s & 4 != 0
}

/// 38911: the setting page of the effect in slot [195F30], while it is
/// open ([19962E] its groups): its help text (unless the mode is 4); a
/// click on the close box shuts it; a click on an arrow's half moves
/// that setting a step (11-21 up, 22-32 down, each 3859F.. by the table
/// at 17B31F - here adjust_setting); a click on a field starts a drag,
/// which moves it a step per 30 pixels and puts the cursor back on
/// release. Then the effect's cost as the caster's school skill scales
/// it (shown), the settings shown, and the cost word (+8 + 2 slot) set
/// by the effect's formula (3937B..3988A by 17B202). None where that
/// dispatch leaves the seven formulas.
pub fn setting_page(m: &mut Machine, h: &mut impl SpellmakerHooks) -> Option<()> {
    if m.r8(SETTINGS) == 0 {
        return Some(());
    }
    let slot = m.r16(FOUND_SLOT) as i16 as i32 as u32;
    if m.r8(0x19_6270) != 4 {
        let id = effect_text(m, slot).wrapping_add(0x5DC);
        h.help_text(m, id);
        m.w8(0x19_6274, 2);
        m.w8(SCREEN_FLAGS, m.r8(SCREEN_FLAGS) | 0x40);
        m.w16(0x19_5F34, 0x58);
    }
    let buttons = m.r8(BUTTONS);
    let held = m.r8(0x19_6279);
    let (x, y) = (m.r16(MOUSE_X) as i16, m.r16(MOUSE_Y) as i16);
    if buttons & 1 != 0 && held != buttons && x > 0x119 && x < 0x130 && y > 0x5E && y < 0x6D {
        m.w8(SCREEN_FLAGS, m.r8(SCREEN_FLAGS) | 0x20);
        h.redraw(m);
        m.w8(SETTINGS, 0);
        return Some(());
    }
    let pic = m.r32(0x19_9624);
    h.blit(m, pic);
    h.redraw(m);
    if buttons & 1 == 0 || buttons == held {
        if buttons == 0 && m.r8(SCREEN_FLAGS) & DRAGGING != 0 {
            m.w8(SCREEN_FLAGS, m.r8(SCREEN_FLAGS) & !DRAGGING);
            let (cx, cy) = (m.r16(DRAG_X) as i16 as i32 as u32, m.r16(DRAG_Y) as i16 as i32 as u32);
            h.cursor(m, cx, cy);
        } else if m.r8(SCREEN_FLAGS) & DRAGGING != 0 {
            let d = m.r16(DRAG).wrapping_sub(m.r16(STEP));
            m.w16(DRAG, d);
            if (d as i16 as i32).wrapping_abs() > 0x1E {
                let arrow = m.r16(DRAG_ARROW) as i16 as i32;
                if has_setting(m, arrow) {
                    adjust_setting(m, arrow as usize, ((d as i16 as i32) / 0x1E) as u32);
                }
                m.w16(DRAG, 0);
            }
        }
    } else if let Some(i) = (0xB..0x21u32).find(|&i| in_box(m, ARROWS + i * 0xC)) {
        m.w16(STEP, if i < 0x16 { 1 } else { 0xFFFF });
        let k = (i % 0xB) as i32;
        if has_setting(m, k) {
            let step = m.r16(STEP) as i16 as i32 as u32;
            adjust_setting(m, k as usize, step);
        }
    } else {
        m.w16(STEP, 0);
        for i in 0..0xBu32 {
            if in_box(m, ARROWS + i * 0xC) {
                m.w16(STEP, i as u16 + 1);
            }
        }
        if m.r16(STEP) != 0 {
            m.w16(DRAG_ARROW, m.r16(STEP).wrapping_sub(1));
            m.w8(SCREEN_FLAGS, m.r8(SCREEN_FLAGS) | DRAGGING);
            m.w16(DRAG_X, m.r16(MOUSE_X));
            m.w16(DRAG_Y, m.r16(MOUSE_Y));
            m.w16(DRAG, 0);
        }
    }
    let r = rec(m);
    let at = r.wrapping_add(slot.wrapping_mul(2));
    let cost = m.r16(at + 8) as u32 as i32;
    let ty = m.r8(at) as u32;
    let skill = m.r8(SCHOOL_SKILL + m.r8(SCHOOL + ty) as u32) as u32;
    let caster = m.r32(0x19_5BE0);
    let value = m.r16(caster.wrapping_add(skill * 6 + 0x9D)) as i16 as i32;
    let shown = (0x6E - value).wrapping_mul(cost) / 100;
    let s = itoa(m, shown, 0x19_03A4);
    h.text(m, s, 0x113, 0x77, 0x91, 0x9C);
    let groups = m.r8(SETTINGS);
    let d = |o: u32| r.wrapping_add(slot.wrapping_mul(3)).wrapping_add(o);
    let g = |o: u32| r.wrapping_add(slot.wrapping_mul(5)).wrapping_add(o);
    let mut boxes = Vec::new();
    if groups & 1 != 0 {
        boxes.extend([(d(0xE), [0x40, 0x5E, 0x57, 0x6D]), (d(0xF), [0x68, 0x5E, 0x7F, 0x6D]), (d(0x10), [0xA0, 0x5E, 0xB7, 0x6D])]);
    }
    if groups & 2 != 0 {
        boxes.extend([(d(0x17), [0x40, 0x72, 0x57, 0x81]), (d(0x18), [0x68, 0x72, 0x7F, 0x81]), (d(0x19), [0xA0, 0x72, 0xB7, 0x81])]);
    }
    if groups & 4 != 0 {
        boxes.extend([
            (g(0x20), [0x40, 0x86, 0x57, 0x95]),
            (g(0x21), [0x68, 0x86, 0x7F, 0x95]),
            (g(0x22), [0x90, 0x86, 0xA7, 0x95]),
            (g(0x23), [0xB8, 0x86, 0xCF, 0x95]),
            (g(0x24), [0xF0, 0x86, 0x107, 0x95]),
        ]);
    }
    for (p, rect) in boxes {
        let v = m.r8(p) as i8 as i32 as u32;
        h.number(m, rect, v);
    }
    let r = rec(m);
    let at = r.wrapping_add((m.r16(FOUND_SLOT) as i16 as i32 as u32).wrapping_mul(2));
    let kind = m.r8(COST_KIND + m.r8(at) as u32);
    let cost = cost_formula(m, kind)?;
    let at = rec(m).wrapping_add((m.r16(FOUND_SLOT) as i16 as i32 as u32).wrapping_mul(2));
    m.w16(at + 8, cost as u16);
    Some(())
}

/// 39224: the help text of the effect in `slot`: by type, plus the
/// subtype (but for type 1Dh).
pub fn effect_text(m: &Machine, slot: u32) -> u32 {
    let at = rec(m).wrapping_add((slot as i16 as i32 as u32).wrapping_mul(2));
    let ty = m.r8(at);
    let mut v = m.r16(HELP_TEXT + 2 * ty as u32) as u32;
    let sub = m.r8(at + 1);
    if sub != 0xFF && ty != 0x1D {
        v = v.wrapping_add(sub as u32);
    }
    v as u16 as i16 as i32 as u32
}

/// 39993 / 399FD / 39A46: the icon arrows: `step` +1 or -1 (39993: -1 on
/// a right-click), modulo 45h (the C remainder: 0 - 1 gives FFh).
pub fn cycle_icon(m: &mut Machine, step: i32) {
    let r = rec(m);
    let v = rem0(step.wrapping_add(m.r8(r + 0x48) as i32), 0x45);
    m.w8(r + 0x48, v as u8);
}

/// 39993: the icon button (back on a right-click).
pub fn icon_button(m: &mut Machine) {
    let step = if right_click(m) { -1 } else { 1 };
    cycle_icon(m, step);
}

/// 39A8F: the record's spell id: the lowest not used by a named spell of
/// the library at [195B04] nor by a spell in the player's book. None
/// where the original spins for ever (all 256 taken).
pub fn assign_id(m: &mut Machine) -> Option<()> {
    let lib = m.r32(LIBRARY);
    let mut id: u8 = 0;
    for _ in 0..0x1_0000 {
        let mut done = true;
        for s in 0..0x80u32 {
            let e = lib.wrapping_add(s * 0x59);
            if m.r8(e + 0x2F) != 0 && m.r8(e + 0x49) == id {
                id = id.wrapping_add(1);
                done = false;
                break;
            }
        }
        if done && in_book(m, id) != 0 {
            id = id.wrapping_add(1);
            done = false;
        }
        if done {
            m.w8(rec(m) + 0x49, id);
            return Some(());
        }
    }
    None
}

/// 39B93 / 39B50 (its visit): 1 if a spell of the player's book has id
/// `id` (the last such in [195B50]).
pub fn in_book(m: &mut Machine, id: u8) -> u32 {
    m.w32(FOUND_OBJECT, 0);
    m.w8(SEARCH_ID, id);
    let first = m.r32(m.r32(PLAYER_OBJ) + 0x3F);
    let book = find_item(m, first, 0x1B, 0);
    let spells = m.r32(book + 0x3F);
    post_order(m, spells, &mut |m, o| {
        if m.r8(o) == 9 && m.r8(o + 0x90) == m.r8(SEARCH_ID) {
            m.w32(FOUND_OBJECT, o);
        }
        0
    });
    (m.r32(FOUND_OBJECT) != 0) as u32
}

/// The name list 39D24 / 39E5F build: pointers at the work buffer +
/// 4E20h (0-terminated), the names at + 5208h.
fn add_name(m: &mut Machine, ptrs: u32, names: &mut u32, count: &mut u16, entry: u32, line: u32) {
    strcpy_at(m, *names, entry + 0x2F, 4, SPELLS_C, line);
    m.w32(ptrs + 4 * (*count as i16 as i32 as u32), *names);
    *count = count.wrapping_add(1);
    *names = names.wrapping_add(strlen(m, *names)).wrapping_add(1);
}

/// 39D24: SPELLS.STD read into the work buffer, and the list of its named
/// spells (with `ids`, a list ended by FFh, only theirs); 0 if none.
pub fn library_names(m: &mut Machine, h: &mut impl SpellmakerHooks, ids: u32) -> Option<u32> {
    let mut len: i16 = 0;
    if ids != 0 {
        len = memchr(m, ids, 0xFF, 1000).wrapping_sub(ids) as i16;
    }
    let buf = m.r32(WORK);
    let ptrs = buf + 0x4E20;
    let mut names = buf + 0x5208;
    load_file(m, h, SPELLS_STD, buf)?;
    let mut count: u16 = 0;
    for s in 0..0x80u32 {
        let e = buf + s * 0x59;
        if m.r8(e + 0x2F) == 0 {
            continue;
        }
        if ids != 0 && memchr(m, ids, m.r8(e + 0x49), len as i32 as u32) == 0 {
            continue;
        }
        add_name(m, ptrs, &mut names, &mut count, e, 0x633);
    }
    m.w32(ptrs + 4 * (count as i16 as i32 as u32), 0);
    Some(if count == 0 { 0 } else { ptrs })
}

/// 39E5F: SPELLS.STD read into the work buffer, and the names of the
/// spells with the ids listed at `ids` (ended by FFh), in that order; an
/// id not there names the slot after the last (80h); 0 if none.
pub fn library_names_by_id(m: &mut Machine, h: &mut impl SpellmakerHooks, ids: u32) -> Option<u32> {
    let len = memchr(m, ids, 0xFF, 1000).wrapping_sub(ids) as i16;
    let buf = m.r32(WORK);
    let ptrs = buf + 0x4E20;
    let mut names = buf + 0x5208;
    load_file(m, h, SPELLS_STD, buf)?;
    let mut count: u16 = 0;
    let mut k: i16 = 0;
    while k < len {
        let want = m.r8(ids.wrapping_add(k as i32 as u32));
        let mut s = 0u32;
        while s < 0x80 {
            let e = buf + s * 0x59;
            if m.r8(e + 0x2F) != 0 && m.r8(e + 0x49) == want {
                break;
            }
            s += 1;
        }
        add_name(m, ptrs, &mut names, &mut count, buf + s * 0x59, 0x659);
        k = k.wrapping_add(1);
    }
    m.w32(ptrs + 4 * (count as i16 as i32 as u32), 0);
    Some(if count == 0 { 0 } else { ptrs })
}

/// SPELLS.STD written back from the work buffer.
fn write_library(m: &mut Machine) -> Option<()> {
    let buf = m.r32(WORK);
    write_hd(m, SPELLS_STD, buf, LIBRARY_SIZE)?;
    Some(())
}

/// 39F94: a library spell picked (39C09) is deleted: its name cleared and
/// the library written.
pub fn delete_from_library(m: &mut Machine, h: &mut impl SpellmakerHooks) -> Option<()> {
    let p = h.pick(m);
    if p != 0 {
        m.w8(p + 0x2F, 0);
        write_library(m)?;
    }
    Some(())
}

/// 39FD6: a library spell picked becomes the spell being made - and
/// leaves the library (its name cleared, the library written).
pub fn load_from_library(m: &mut Machine, h: &mut impl SpellmakerHooks) -> Option<()> {
    let p = h.pick(m);
    if p != 0 {
        let r = rec(m);
        memcpy_at(m, r, p, 0x59, SPELLS_C, 0x676, 4);
        m.w8(p + 0x2F, 0);
        write_library(m)?;
    }
    Some(())
}

/// 3A036: the spell being made goes into the library: a fresh id,
/// SPELLS.STD read, the record copied over its first unnamed slot (the
/// search does not stop at 80h), the library written; message 6AAh.
pub fn save_to_library(m: &mut Machine, h: &mut impl SpellmakerHooks) -> Option<()> {
    assign_id(m)?;
    let buf = m.r32(WORK);
    load_file(m, h, SPELLS_STD, buf)?;
    let slot = m.guard(|m| {
        let mut p = buf;
        while m.r8(p + 0x2F) != 0 && !m.faulted() {
            p = p.wrapping_add(0x59);
        }
        p
    })?;
    let r = rec(m);
    memcpy_at(m, slot, r, 0x59, SPELLS_C, 0x683, 4);
    write_library(m)?;
    h.message(m, 0x6AA, 1);
    Some(())
}

/// 3A2AD: each effect of the spell `record` counts `n` uses of its
/// school's skill.
pub fn practice(m: &mut Machine, record: u32, n: u32) {
    for i in 0..3u32 {
        let ty = m.r8(record.wrapping_add(2 * i));
        if ty != 0xFF {
            let skill = m.r8(SCHOOL_SKILL + m.r8(SCHOOL + ty as u32) as u32);
            add_skill_uses(m, skill as i32, n as i32);
        }
    }
}

/// What the library pick 39C09 reaches beyond the spellmaker's hooks.
pub trait PickHooks: SpellmakerHooks {
    /// 7D3CA: the list popup opened on the names at `list`.
    fn popup(&mut self, m: &mut Machine, list: u32);
    /// 425F2: a frame's input.
    fn input(&mut self, m: &mut Machine);
    /// 12B136: the mouse read.
    fn mouse(&mut self, m: &mut Machine);
    /// 7D5D9: the popup's answer: a row, -1 (FFFFh) still choosing, -2
    /// cancelled (a word).
    fn answer(&mut self, m: &mut Machine) -> u32;
    /// 12B2D3(x, y): the pointer drawn.
    fn pointer(&mut self, m: &mut Machine, x: u32, y: u32);
    /// A1023(dst, src, n, file) (line 618h on the stack): the screen
    /// copied to the VGA page.
    fn present(&mut self, m: &mut Machine, args: [u32; 4]);
}

/// The VGA page and the screen copy's size A1023 is given.
const VGA: u32 = 0xA_0000;
const SCREEN_PTR: u32 = 0x14_3550;
/// [1940D4] bit 0: a pick list is up.
const LISTING: u32 = 0x19_40D4;

/// 39C09: the player picks a spell from the library: its names listed
/// (39D24, none: 0), font 4, the popup opened on them (7D3CA) and run a
/// frame at a time (425F2, 12B136, 7D5D9) - still choosing (-1): the
/// pointer drawn at the mouse (12B2D3) and the screen copied to the VGA
/// page (A1023), again; cancelled (-2): 0; a row n: the work buffer's
/// n-th named record (counting from the first named; the walk does not
/// stop at 80h, nor short of the top of memory).
pub fn pick_library(m: &mut Machine, h: &mut impl PickHooks) -> Option<u32> {
    let list = library_names(m, h, 0)?;
    if list == 0 {
        return Some(0);
    }
    h.font(m, 4);
    h.popup(m, list);
    let buf = m.r32(WORK);
    m.w8(LISTING, m.r8(LISTING) | 1);
    let named = |m: &Machine, i: u32| m.r8(buf.wrapping_add((i as u16 as i16 as i32 as u32).wrapping_mul(0x59)).wrapping_add(0x2F)) != 0;
    loop {
        h.input(m);
        h.mouse(m);
        let n = h.answer(m) as u16 as i16;
        if m.stopped() {
            return None;
        }
        if n > -1 {
            let mut i: u32 = 0;
            while !named(m, i) {
                if m.faulted() {
                    return None;
                }
                i = i.wrapping_add(1);
            }
            let mut left = n as u16;
            while left != 0 {
                i = i.wrapping_add(1);
                while !named(m, i) {
                    if m.faulted() {
                        return None;
                    }
                    i = i.wrapping_add(1);
                }
                left = left.wrapping_sub(1);
            }
            return Some(buf.wrapping_add((i as u16 as i16 as i32 as u32).wrapping_mul(0x59)));
        }
        if n == -2 {
            return Some(0);
        }
        let (x, y) = (m.r16(0x12_AC04) as i16 as i32 as u32, m.r16(0x12_AC06) as i16 as i32 as u32);
        h.pointer(m, x, y);
        let screen = m.r32(SCREEN_PTR);
        h.present(m, [VGA, screen, 0xFA00, SPELLS_C]);
    }
}
