//! custom.c and generate.c: the rules of character creation's custom
//! class (the special advantages and disadvantages, their difficulty
//! dagger and advancement multiplier, the attribute and reputation
//! trades, the check before a class is accepted, the text describing its
//! specials) and of the attribute roll and bonus-point pool that follow.
//! Drawing is a hook (`CustomHooks`); a test scripts the player's choices
//! through them. The per-frame input 425F2 the menus run each frame is
//! the real one (input::frame_input) unless a hook set overrides
//! `CustomHooks::frame`; its own callees go by address through
//! `CustomHooks::input`.
//!
//! Class record (4Ah bytes, [195BEC]); the specials are bit fields:
//!   0    byte  resistance to (paralysis, magic, poison, fire, frost,
//!              shock, disease)          1  byte  immunity to the same
//!   2    byte  low tolerance to the same 3  byte  critical weakness to it
//!   4    word  0 acute hearing, 1 athleticism, 2 adrenaline rush,
//!              3 no spell-point regeneration, 4/5 damage from sunlight /
//!              holy places, 6/7 light-powered magery, 8/9 darkness-powered
//!              magery, 10-12 increased magery (5 = none)
//!   6    byte  rapid healing (3 places)   7  byte  regeneration (4)
//!   8    byte  (advantage 11)             9  byte  spell absorption (3)
//!   A    byte  low nibble bonus to hit vs (undead, daedra, humanoid,
//!              animals), high nibble phobia of the same
//!   B    word  forbidden materials (10)   D  byte  expertise (6 weapons)
//!   E    word  0-5 forbidden weapons, 6-8 armour, 9-12 shields
//!   10   12 skill ids (FFh = none yet)   1C  name
//!   34   byte  hit points per level (8 by default)
//!   36   dword advancement multiplier, 16.16
//!   3A   8 words attributes (custom class: 10..75, from 50)
//!
//! The custom-class screen's state:
//!   190D64 word  attribute points: 0 when every raise is paid for (the
//!                custom screen) / the bonus pool (generation)
//!   190D68 word  the difficulty dagger's y (73h = no change)
//!   190D70 word  selected attribute
//!   190D76 word  page: 0 main, 1 reputations, 2/3 advantages /
//!                disadvantages (+10h while a pick menu is open)
//!   190D7E/7F    number of advantages / disadvantages (at most 7 each)
//!   190D82 word  list shown (0 advantages, 1 disadvantages)
//!   190D84 word  list entry under the mouse (FFFFh: none)
//!   199820       advantages as (kind, option) byte pairs, 199820+0Eh the
//!                disadvantages
//!
//! Generation (generate.c): 190CE4 the rolled attributes (a lower bound
//! when trading points), 1AA400/1AA3F0/1AA418/1AA419 the saved roll.

use crate::cstring::{memcpy_at, memset_at, strcat_at, strcpy_at, strlen};
use crate::heap::mc_site;
use crate::input::InputHooks;
use crate::machine::Machine;
use crate::printf::sprintf_args;
use crate::random::range;

pub const PLAYER: u32 = 0x19_5BE0;
pub const CLASS: u32 = 0x19_5BEC;
pub const POINTS: u32 = 0x19_0D64;
pub const DAGGER: u32 = 0x19_0D68;
pub const DONE: u32 = 0x19_0D6C;
pub const ATTR: u32 = 0x19_0D70;
pub const PAGE: u32 = 0x19_0D76;
pub const COUNT: u32 = 0x19_0D7E;
pub const LIST: u32 = 0x19_0D82;
pub const HOVER: u32 = 0x19_0D84;
pub const SPECIALS: u32 = 0x19_9820;
/// The menu list a pick opens (kinds, then a kind's options).
pub const MENU: u32 = 0x19_0E0C;
/// Per-kind cost tables (a pointer per kind to dwords per option, 16.16).
pub const ADV_COSTS: u32 = 0x18_53A0;
pub const DIS_COSTS: u32 = 0x18_54C8;
/// Per-kind option-name lists (0: the kind has no options).
pub const ADV_OPTIONS: u32 = 0x18_5370;
pub const DIS_OPTIONS: u32 = 0x18_549C;
pub const ADV_NAMES: u32 = 0x18_084E;
pub const DIS_NAMES: u32 = 0x18_092E;
/// Skill name pointers, 0-terminated (35).
pub const SKILL_NAMES: u32 = 0x17_CC27;
/// The skill menu built from the skills not yet taken: ids, names.
pub const MENU_IDS: u32 = 0x19_0CE4;
pub const MENU_NAMES: u32 = 0x19_0EE4;
/// Rolled attributes in generation (bytes; a lower bound when trading).
pub const ROLLED: u32 = 0x19_0CE4;
/// The BIOS tick counter, and the last ticks a held arrow stepped at.
pub const TICKS: u32 = 0x46C;
pub const CUSTOM_TICK: u32 = 0x19_0BE8;
pub const GENERATE_TICK: u32 = 0x19_0BE4;
pub const MOUSE_BUTTONS: u32 = 0x12_AC00;
pub const MOUSE_X: u32 = 0x12_AC04;
pub const MOUSE_Y: u32 = 0x12_AC06;
pub const LINE_HEIGHT: u32 = 0x12_DA44;
pub const SCREEN: u32 = 0x14_3550;
pub const CUSTOM_C: u32 = 0x17_5420;
pub const NAME_BUF: u32 = 0x19_03A4;
pub const CLASS_FILE: u32 = 0x19_5C94;
pub const DESCRIPTION: u32 = 0x19_981C;
pub const WORK: u32 = 0x19_5C44;

/// Routines outside the rules: drawing, input and files.
pub trait CustomHooks {
    /// 3F09F: message box `id` (text resource).
    fn message(&mut self, m: &mut Machine, id: u32, kind: u32);
    /// 7D3CA: open a pop-up menu on the 0-terminated string list.
    fn open_menu(&mut self, m: &mut Machine, list: u32);
    /// 7D5D9: the open menu's choice: an index, -1 none yet, -2 cancelled.
    fn poll_menu(&mut self, m: &mut Machine) -> u32;
    /// 425F2: per-frame input - the real one by default. None where it
    /// faults (the menu's loop stops there).
    fn frame(&mut self, m: &mut Machine) -> Option<()>
    where
        Self: Sized,
    {
        frame_input(m, self)
    }
    /// A callee of the per-frame input, by address (input::InputHooks'
    /// and spellbook::BookHooks' routines, as `Via` maps them).
    fn input(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
    /// 12B136: read the mouse (updates 12AC00..).
    fn mouse(&mut self, m: &mut Machine);
    /// 12B2D3: draw the mouse cursor.
    fn cursor(&mut self, m: &mut Machine, x: i32, y: i32);
    /// 12B2EB / 12B3ED: hide / show the mouse.
    fn hide_mouse(&mut self, m: &mut Machine);
    fn show_mouse(&mut self, m: &mut Machine);
    /// 12DB50: select a font.
    fn font(&mut self, m: &mut Machine, n: u32);
    /// 144F68 / 144FB4: blit a picture (opaque / keyed).
    fn blit(&mut self, m: &mut Machine, x: u32, y: u32, w: u32, h: u32, src: u32);
    fn blit_keyed(&mut self, m: &mut Machine, x: u32, y: u32, w: u32, h: u32, src: u32);
    /// 7CA1F: draw a string (colours 91h, shadow 8Dh).
    fn text(&mut self, m: &mut Machine, s: u32, x: i32, y: i32);
    /// 3F358: present the frame.
    fn present(&mut self, m: &mut Machine);
    /// 6CB53: load a data file into `dest` (0: a new block); the block.
    fn load_file(&mut self, m: &mut Machine, name: u32, dest: u32) -> u32;
    /// 5559C: write the class to the file named at 195C94.
    fn save_class(&mut self, m: &mut Machine);
    /// 6998C: play a sound.
    fn sound(&mut self, m: &mut Machine, n: u32);
    /// The checked memcpy (A1023) of the screen `src` to the VGA page
    /// A0000h, from custom.c line `line`: the display flip. (Not modelled:
    /// in this flat layout A0000h is game code.)
    fn flip(&mut self, m: &mut Machine, src: u32, line: u32);
}

/// The input's hooks answered by address through `CustomHooks::input`
/// (the addresses src/mainloop.rs's Via uses).
pub struct Via<'a, H: CustomHooks> {
    pub h: &'a mut H,
}

impl<H: CustomHooks> crate::disease::ScheduleHooks for Via<'_, H> {
    fn message(&mut self, m: &mut Machine, text: u32) {
        self.h.input(m, 0x7_CBA1, &[text]);
    }
    fn notice(&mut self, m: &mut Machine, text: u32, _flag: u32) {
        self.h.input(m, 0x3_EC2A, &[text]);
    }
    fn paper_doll(&mut self, m: &mut Machine) {
        self.h.input(m, 0x5_8E15, &[0, 0]);
    }
    fn hands(&mut self, m: &mut Machine) {
        self.h.input(m, 0x7_28D2, &[]);
    }
}

impl<H: CustomHooks> crate::spellbook::BookHooks for Via<'_, H> {
    fn open(&mut self, m: &mut Machine, forced: u32) -> u32 {
        self.h.input(m, 0x4_17C8, &[forced])
    }
    fn picture(&mut self, m: &mut Machine, pic: u32) {
        self.h.input(m, 0x14_4FB4, &[pic]);
    }
    fn text(&mut self, m: &mut Machine, text: u32, x: u32, y: u32, a: u32, b: u32) {
        self.h.input(m, 0x7_CA1F, &[text, x, y, a, b]);
    }
    fn font(&mut self, m: &mut Machine, n: u32) {
        self.h.input(m, 0x12_DB50, &[n]);
    }
    fn poll(&mut self, m: &mut Machine, list: u32) -> u32 {
        self.h.input(m, 0x7_D53F, &[list])
    }
    fn show(&mut self, m: &mut Machine, record: u32) {
        self.h.input(m, 0x4_1E7D, &[record]);
    }
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32) {
        self.h.input(m, 0x6_9938, &[sound, source, volume]);
    }
    fn say(&mut self, m: &mut Machine, text: u32) {
        self.h.input(m, 0x7_CBA1, &[text]);
    }
    fn broadcast(&mut self, m: &mut Machine, kind: u32, obj: u32) {
        self.h.input(m, 0x4_BC43, &[kind, obj]);
    }
    fn cast(&mut self, m: &mut Machine, spell: u32, target: u32, forced: u32) {
        self.h.input(m, 0x5_ABE6, &[spell, target, forced]);
    }
}

impl<H: CustomHooks> InputHooks for Via<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.h.input(m, addr, args)
    }
}

/// 425F2 as the custom screens run it: the real per-frame input, its
/// callees through `h.input`.
pub fn frame_input(m: &mut Machine, h: &mut impl CustomHooks) -> Option<()> {
    crate::input::frame_input(m, &mut Via { h })
}

fn r16s(m: &Machine, a: u32) -> i32 {
    m.r16(a) as i16 as i32
}

fn class(m: &Machine) -> u32 {
    m.r32(CLASS)
}

fn list_at(list: i32) -> u32 {
    SPECIALS.wrapping_add((list * 0xE) as u32)
}

/// 54DC5: the class's advancement multiplier from its specials and hit
/// points per level, kept at +36h (16.16; 0.1 at least), and the dagger's
/// place on the difficulty scale (73h = 1.0, 4.5 pixels per 0.1 above,
/// 9 below, never above 2Eh). None where a junk special's cost table lies
/// past memory.
pub fn difficulty(m: &mut Machine) -> Option<i32> {
    m.guard(|m| {
        let mut gain = 0i32;
        for i in 0..m.r8(COUNT) as i32 {
            let kind = m.r8(SPECIALS + 2 * i as u32) as u32;
            let opt = m.r8(SPECIALS + 2 * i as u32 + 1) as u32;
            gain = gain.wrapping_add(m.r32(m.r32(ADV_COSTS + kind * 4).wrapping_add(opt * 4)) as i32);
        }
        let mut loss = 0i32;
        for i in 0..m.r8(COUNT + 1) as i32 {
            let kind = m.r8(SPECIALS + 0xE + 2 * i as u32) as u32;
            let opt = m.r8(SPECIALS + 0xF + 2 * i as u32) as u32;
            loss = loss.wrapping_add(m.r32(m.r32(DIS_COSTS + kind * 4).wrapping_add(opt * 4)) as i32);
        }
        let hp = m.r8(class(m) + 0x34) as i32;
        let mut hp_part = (hp - 8).wrapping_mul(0xCCD);
        if hp < 8 {
            hp_part <<= 1;
        }
        let mut mult = hp_part.wrapping_add(gain.wrapping_add(0x10000).wrapping_sub(loss));
        if mult < 0x199A {
            mult = 0x199A;
        }
        m.w32(class(m) + 0x36, mult as u32);
        // signed divisions by 2^18 / 2^16, rounding toward zero (the
        // product can wrap negative for a huge multiplier)
        let y = if mult > 0x10000 {
            0x73i32.wrapping_sub(trunc_shift((mult - 0x10000).wrapping_mul(0x45), 18))
        } else if mult < 0x10000 {
            trunc_shift((0x10000 - mult).wrapping_mul(0x45), 16).wrapping_add(0x73)
        } else {
            0x73
        };
        m.w16(DAGGER, y as u16);
        if (y as i16) < 0x2E {
            m.w16(DAGGER, 0x2E);
        }
        mult
    })
}

fn trunc_shift(v: i32, n: u32) -> i32 {
    if v < 0 { v.wrapping_add((1 << n) - 1) >> n } else { v >> n }
}

/// 5500F: is `skill` one of the class's 12 already?
pub fn skill_taken(m: &Machine, skill: u32) -> bool {
    (0..12).any(|i| m.r8(class(m) + 0x10 + i) as u16 == skill as u16)
}

/// 540F9: run a pop-up menu over the screen backup `backdrop` until a
/// choice. For the skill list it offers only the skills not yet taken and
/// returns the chosen skill's id (a menu index past the list reads on in
/// the id table); for any other list, the index. None where the per-frame
/// input faults.
pub fn choose(m: &mut Machine, h: &mut impl CustomHooks, list: u32, backdrop: u32) -> Option<i32> {
    if list == SKILL_NAMES {
        let mut n: u32 = 0;
        let mut i: u16 = 0;
        while m.r32(list.wrapping_add((i as i16 as i32 * 4) as u32)) != 0 {
            if !skill_taken(m, i as i16 as i32 as u32) {
                m.w8(MENU_IDS.wrapping_add(n as i16 as i32 as u32), i as u8);
                let name = m.r32(list.wrapping_add((i as i16 as i32 * 4) as u32));
                m.w32(MENU_NAMES.wrapping_add((n as i16 as i32 * 4) as u32), name);
                n = n.wrapping_add(1);
            }
            i = i.wrapping_add(1);
        }
        m.w32(MENU_NAMES.wrapping_add((n as i16 as i32 * 4) as u32), 0);
        h.open_menu(m, MENU_NAMES);
    } else {
        h.open_menu(m, list);
    }
    m.w8(0x19_40D4, m.r8(0x19_40D4) & 0xFE);
    let sel = loop {
        h.frame(m)?;
        h.mouse(m);
        memcpy_at(m, m.r32(SCREEN), backdrop, 0xFA00, CUSTOM_C, 0x22E, 4);
        let sel = h.poll_menu(m) as i16;
        if sel > -1 {
            break sel;
        }
        m.w8(0x14_7964, m.r8(0x14_7964) & 0xFE);
        h.cursor(m, r16s(m, MOUSE_X), r16s(m, MOUSE_Y));
        h.flip(m, m.r32(SCREEN), 0x238);
    };
    while m.r8(MOUSE_BUTTONS) != 0 {
        h.mouse(m);
    }
    Some(if list == SKILL_NAMES { m.r8(MENU_IDS.wrapping_add(sel as i32 as u32)) as i8 as i32 } else { sel as i32 })
}

/// 53B51..53D77 (twelve buttons): choose the skill for list slot `slot`
/// (0-2 primary, 3-5 major, 6-11 minor). None where the per-frame input
/// faults.
pub fn pick_skill(m: &mut Machine, h: &mut impl CustomHooks, slot: u32) -> Option<()> {
    let backdrop = m.r32(0x19_0DF4);
    let id = choose(m, h, SKILL_NAMES, backdrop)?;
    m.w8(class(m) + 0x10 + slot, id as u8);
    Some(())
}

/// 53E83: select attribute `i` (the arrows move to its row).
pub fn select_attribute(m: &mut Machine, i: i32) {
    m.w16(ATTR, i as u16);
    let y = m.r16(0x18_54F6u32.wrapping_add(((i as i16 as i32 + 0x12) * 0xC) as u32)).wrapping_add(1);
    m.w16(0x19_0D6A, y);
    m.w16(0x18_5646, y);
    m.w16(0x18_564A, y.wrapping_add(6));
    m.w16(0x18_5652, y.wrapping_add(0xD));
    m.w16(0x18_5656, y.wrapping_add(0x13));
}

/// Has a held arrow waited its 6 ticks since the last step (`last` keeps
/// the tick it last stepped at)?
fn step_due(m: &mut Machine, last: u32) -> bool {
    if m.r32(TICKS).wrapping_sub(m.r32(last)) < 6 {
        return false;
    }
    m.w32(last, m.r32(TICKS));
    true
}

/// 5400B: raise the selected attribute (75 at most); the points owed go
/// negative - nothing stops a raise but the check before acceptance.
pub fn raise_attribute(m: &mut Machine) {
    if step_due(m, CUSTOM_TICK) {
        let a = class(m).wrapping_add((r16s(m, ATTR) * 2) as u32) + 0x3A;
        if r16s(m, a) != 0x4B {
            m.w16(a, m.r16(a).wrapping_add(1));
            m.w16(POINTS, m.r16(POINTS).wrapping_sub(1));
        }
    }
}

/// 54082: lower the selected attribute (10 at least), earning a point.
pub fn lower_attribute(m: &mut Machine) {
    if step_due(m, CUSTOM_TICK) {
        let a = class(m).wrapping_add((r16s(m, ATTR) * 2) as u32) + 0x3A;
        if r16s(m, a) != 10 {
            m.w16(a, m.r16(a).wrapping_sub(1));
            m.w16(POINTS, m.r16(POINTS).wrapping_add(1));
        }
    }
}

/// 5425C: set social group `group`'s reputation from the slider's y (the
/// mouse): 5 pixels a point, 51h the middle, negated.
pub fn set_reputation(m: &mut Machine, group: i32) {
    let y = r16s(m, MOUSE_Y);
    let a = m.r32(PLAYER).wrapping_add((group as i16 as i32 * 2) as u32) + 0x91;
    let v = if y == 0x51 { 0 } else { (y - 0x51) / 5 };
    m.w16(a, (v as i16).wrapping_neg() as u16);
}

/// 543F9: leave the reputations page — only once the five reputations
/// sum to 0 (message 12Fh otherwise).
pub fn close_reputations(m: &mut Machine, h: &mut impl CustomHooks) {
    let mut sum = 0u32;
    for i in 0..5u32 {
        sum = sum.wrapping_add(m.r16(m.r32(PLAYER).wrapping_add(i * 2) + 0x91) as u32);
    }
    if sum as u16 != 0 {
        m.w8(0x12_B508, 0x91);
        h.message(m, 0x12F, 1);
    } else {
        m.w16(PAGE, 0);
        while m.r8(MOUSE_BUTTONS) != 0 {
            h.mouse(m);
        }
    }
}

/// 5559C: the class saved when a file is named at 195C94: the file
/// created on the hard disk (6CE0D), the class's 4Ah bytes at [195BEC]
/// written (A0B42) and the handle closed (9DEA7) - a handle that failed
/// goes on unchecked. None where it faults.
pub fn save_class(m: &mut Machine) -> Option<()> {
    if m.r8(0x19_5C94) == 0 {
        return Some(());
    }
    let fd = crate::rumour::create_hd(m, 0x19_5C94)?;
    crate::clib::write(m, fd, m.r32(0x19_5BEC), 0x4A);
    crate::clib::close(m, fd);
    if m.faulted() { None } else { Some(()) }
}

/// 539D2: accept the class — it needs a name (message 12Dh), all 12
/// skills (12Ch), the attribute trades balanced (12Eh) and the dagger
/// within 51h..A1h (132h, "too easy" / "too hard"); then it is saved and
/// the screen ends.
pub fn accept(m: &mut Machine, h: &mut impl CustomHooks) {
    let c = class(m);
    if m.r8(c + 0x1C) == 0 {
        h.message(m, 0x12D, 1);
    } else if crate::character::memchr(m, c + 0x10, 0xFF, 0xC) != 0 {
        h.message(m, 0x12C, 1);
    } else if m.r16(POINTS) != 0 {
        h.message(m, 0x12E, 1);
    } else if !(0x51..=0xA1).contains(&r16s(m, DAGGER)) {
        h.message(m, 0x132, 1);
    } else {
        h.save_class(m);
        m.w16(DONE, 1);
    }
}

/// 53DE6: open the advantages page.
pub fn advantages_page(m: &mut Machine) {
    m.w32(MENU, ADV_NAMES);
    m.w32(0x19_0E10, ADV_COSTS);
    m.w16(PAGE, 2);
    m.w16(LIST, 0);
}

/// 53E24: open the disadvantages page.
pub fn disadvantages_page(m: &mut Machine) {
    m.w32(MENU, DIS_NAMES);
    m.w32(0x19_0E10, DIS_COSTS);
    m.w16(PAGE, 3);
    m.w16(LIST, 1);
}

/// 53E62: open the reputations page.
pub fn reputations_page(m: &mut Machine) {
    m.w16(PAGE, 1);
}

/// 54AAF: back to the main page (waits for the button's release).
pub fn main_page(m: &mut Machine, h: &mut impl CustomHooks) {
    m.w16(PAGE, 0);
    while m.r8(MOUSE_BUTTONS) != 0 {
        h.mouse(m);
    }
}

fn count(m: &Machine, list: i32) -> u32 {
    m.r8(COUNT.wrapping_add(list as u32)) as u32
}

/// 549DB: is the entry just added to `list` (at its count) already in it?
/// Then it is dropped (the count goes down by one).
pub fn drop_duplicate(m: &mut Machine, list: i32) -> bool {
    let base = list_at(list);
    let n = count(m, list);
    let (kind, opt) = (m.r8(base + n * 2), m.r8(base + n * 2 + 1));
    for i in 0..n {
        if m.r8(base + i * 2) == kind && m.r8(base + i * 2 + 1) == opt {
            let c = COUNT.wrapping_add(list as u32);
            m.w8(c, m.r8(c).wrapping_sub(1));
            return true;
        }
    }
    false
}

/// 555E5: does option `opt` of special `kind` contradict one already
/// taken? Resistance/immunity (advantages 0-1) against low tolerance /
/// critical weakness (disadvantages 6-7) to the same thing - or a second
/// of either pair. Other kinds never conflict.
pub fn conflicts(m: &Machine, list: i32, kind: i32, opt: u32) -> bool {
    if (list == 0 && kind >= 2) || (list != 0 && kind != 6 && kind != 7) {
        return false;
    }
    for l in 0..2 {
        let base = list_at(l);
        for i in 0..count(m, l) {
            let k = m.r8(base + i * 2);
            let o = m.r8(base + i * 2 + 1) as u32;
            if l == 0 && k < 2 && o == opt {
                return true;
            }
            if l != 0 && (k == 6 || k == 7) && o == opt {
                return true;
            }
        }
    }
    false
}

/// CE4A9 / CE4B5: set (clear = 0) or clear bits of a byte / word.
fn flag8(m: &mut Machine, a: u32, bits: u32, clear: u32) {
    let b = bits as u8;
    m.w8(a, if clear != 0 { m.r8(a) & !b } else { m.r8(a) | b });
}

fn flag16(m: &mut Machine, a: u32, bits: u32, clear: u32) {
    let b = bits as u16;
    m.w16(a, if clear != 0 { m.r16(a) & !b } else { m.r16(a) | b });
}

/// The (kind, option) of entry `i` of the list shown.
fn entry(m: &Machine, i: i32) -> (u8, u32) {
    let at = list_at(r16s(m, LIST)).wrapping_add((i * 2) as u32);
    (m.r8(at), m.r8(at.wrapping_add(1)) as u32)
}

/// 551B1: set (clear = 0) or clear advantage entry `i` in the class's
/// flags. Clearing increased magery resets the whole flags word to 1400h;
/// setting it replaces the last pick (fixes::MAGERY_CLEAR_WIPES and
/// MAGERY_ONLY_LAST correct both).
pub fn apply_advantage(m: &mut Machine, i: i32, clear: u32) {
    let (kind, opt) = entry(m, i);
    let c = class(m);
    let bit = 1u32 << (opt & 0x1F);
    match kind {
        0 => flag8(m, c, bit, clear),
        1 => flag8(m, c + 1, bit, clear),
        2 => flag16(m, c + 4, 1, clear),
        3 => flag8(m, c + 9, bit, clear),
        4 => flag8(m, c + 6, bit, clear),
        5 => flag8(m, c + 7, bit, clear),
        6 => flag8(m, c + 0xA, bit, clear),
        7 => flag16(m, c + 4, 2, clear),
        8 => {
            let had = (m.r16(c + 4) as u32 >> 10) & 7;
            m.w8(c + 5, m.r8(c + 5) & 0xE3);
            let only_last = m.fix(&crate::fixes::MAGERY_ONLY_LAST);
            if clear == 0 {
                // fixes::MAGERY_ONLY_LAST: the stronger of the two picks
                let opt = if only_last && magery_factor(m, had) > magery_factor(m, opt) { had } else { opt };
                m.w16(c + 4, m.r16(c + 4) | (opt << 10) as u16);
            } else {
                // fixes::MAGERY_ONLY_LAST: the strongest pick left stands
                // (5: none); fixes::MAGERY_CLEAR_WIPES: the word's other
                // specials kept (the original sets the whole word to 1400h)
                let left = if only_last { strongest_magery(m, i) } else { 5 };
                let rest = if m.fix(&crate::fixes::MAGERY_CLEAR_WIPES) { m.r16(c + 4) } else { 0 };
                m.w16(c + 4, rest | (left << 10) as u16);
            }
        }
        9 => flag16(m, c + 4, 4, clear),
        10 => flag8(m, c + 0xD, bit, clear),
        11 => flag8(m, c + 8, bit, clear),
        _ => {}
    }
}

/// Increased Magery's option `k` as its spell points per intelligence
/// (8.8: the table 50344 and the frame read by the class's +4 bits 10..12;
/// 3x for option 0 down to 0.5x for 5, none).
fn magery_factor(m: &Machine, k: u32) -> i32 {
    m.r16(crate::newgame::WEIGHTS + 2 * (k & 7)) as i16 as i32
}

/// The strongest Increased Magery among the advantages but entry `but`
/// (5, none, where there is no other).
fn strongest_magery(m: &Machine, but: i32) -> u32 {
    let mut best = 5;
    for j in (0..m.r8(COUNT) as i32).filter(|&j| j != but) {
        let (kind, opt) = entry(m, j);
        if kind == 8 && magery_factor(m, opt) > magery_factor(m, best) {
            best = opt;
        }
    }
    best
}

/// 553B2: set or clear disadvantage entry `i` in the class's flags.
pub fn apply_disadvantage(m: &mut Machine, i: i32, clear: u32) {
    let (kind, opt) = entry(m, i);
    let c = class(m);
    let bit = 1u32 << (opt & 0x1F);
    match kind {
        0 => flag16(m, c + 4, 8, clear),
        1 => flag16(m, c + 4, bit << 4, clear),
        2 => flag16(m, c + 0xA, bit << 4, clear),
        3 => flag16(m, c + 4, bit << 6, clear),
        4 => flag16(m, c + 4, bit << 8, clear),
        5 => flag16(m, c + 0xE, bit, clear),
        6 => flag8(m, c + 2, bit, clear),
        7 => flag8(m, c + 3, bit, clear),
        8 => flag16(m, c + 0xE, bit << 6, clear),
        9 => flag16(m, c + 0xE, bit << 9, clear),
        10 => flag16(m, c + 0xB, bit, clear),
        _ => {}
    }
}

/// 550D6: remove the entry under the mouse from the list shown: its
/// flags cleared, the entries after it moved up.
pub fn remove_special(m: &mut Machine, h: &mut impl CustomHooks) {
    let i = r16s(m, HOVER);
    if i == -1 {
        return;
    }
    let list = r16s(m, LIST);
    if list == 0 {
        apply_advantage(m, i, 1);
    } else {
        apply_disadvantage(m, i, 1);
    }
    if i != 6 {
        let base = list_at(list);
        let dst = base.wrapping_add((i * 2) as u32);
        memcpy_at(m, dst, dst.wrapping_add(2), ((6 - i) * 2) as u32, CUSTOM_C, 0x3B8, 4);
    }
    let c = COUNT.wrapping_add(list as u32);
    m.w8(c, m.r8(c).wrapping_sub(1));
    while m.r8(MOUSE_BUTTONS) != 0 {
        h.mouse(m);
    }
}

/// 54D75: a pick is over: the menu goes back to the kinds and the count
/// up by one (callers that dropped the entry took one off first).
pub fn end_pick(m: &mut Machine) {
    m.w8(PAGE, m.r8(PAGE) & 0xEF);
    m.w32(MENU, if r16s(m, PAGE) == 2 { ADV_NAMES } else { DIS_NAMES });
    let c = COUNT.wrapping_add(r16s(m, LIST) as u32);
    m.w8(c, m.r8(c).wrapping_add(1));
}

/// 54AE0: open the pick menu on the current menu list - unless the list
/// shown already has 7.
pub fn open_pick(m: &mut Machine, h: &mut impl CustomHooks) {
    if count(m, r16s(m, LIST)) != 7 {
        m.w8(PAGE, m.r8(PAGE) | 0x10);
        h.open_menu(m, m.r32(MENU));
        m.w8(0x19_40D4, m.r8(0x19_40D4) | 1);
    }
}

/// 54484: wait for the open menu's choice: index + 1, 0 if cancelled.
/// None where the per-frame input faults.
pub fn menu_choice(m: &mut Machine, h: &mut impl CustomHooks) -> Option<u32> {
    loop {
        h.frame(m)?;
        h.mouse(m);
        let c = h.poll_menu(m) as i32;
        if c > -1 {
            while m.r8(MOUSE_BUTTONS) != 0 {
                h.mouse(m);
            }
            m.w8(0x14_7964, m.r8(0x14_7964) & 0xFE);
            return Some(c.wrapping_add(1) as u32);
        }
        if c == -2 {
            m.w8(0x14_7964, m.r8(0x14_7964) & 0xFE);
            return Some(0);
        }
        h.cursor(m, r16s(m, MOUSE_X), r16s(m, MOUSE_Y));
        h.flip(m, m.r32(SCREEN), 0x28F);
    }
}

/// 5506F: draw the difficulty dagger.
pub fn draw_dagger(m: &mut Machine, h: &mut impl CustomHooks) {
    h.blit(m, 0xDB, 0x2E, 0x28, 0x8A, m.r32(0x19_0DE4));
    let p = m.r32(0x19_0DEC);
    h.blit_keyed(m, 0xDB, r16s(m, DAGGER) as u32, m.r16(p + 4) as u32, m.r16(p + 6) as u32, p + 0xC);
}

/// Add the chosen kind (and option) at the end of the list shown, unless
/// it is a duplicate; set its flags.
fn take(m: &mut Machine, list: i32, at: i32) {
    if !drop_duplicate(m, list) {
        if r16s(m, LIST) == 0 {
            apply_advantage(m, at, 0);
        } else {
            apply_disadvantage(m, at, 0);
        }
    }
}

fn uncount(m: &mut Machine, list: i32) {
    let c = COUNT.wrapping_add(list as u32);
    m.w8(c, m.r8(c).wrapping_sub(1));
}

/// 54526: one frame of the advantages/disadvantages page. With a pick
/// menu open it takes the player's choice of kind, then of option (a
/// conflict is refused with message 546h); otherwise it lists the specials
/// taken and notes the one under the mouse. Then the dagger is recomputed
/// and drawn. None where a special's text pointer leads past memory.
pub fn specials_page(m: &mut Machine, h: &mut impl CustomHooks) -> Option<()> {
    m.guard(|m| {
        h.font(m, 3);
        let mut k: i16 = if m.r16(PAGE) & 0xF == 2 { 2 } else { 0 };
        if m.r16(PAGE) & 0x10 != 0 {
            k += 1;
        }
        h.hide_mouse(m);
        memcpy_at(m, m.r32(SCREEN), m.r32(0x19_0DF4), 0xFA00, CUSTOM_C, 0x2A3, 4);
        let p = m.r32(0x19_0E00);
        h.blit(m, 0, 0, m.r16(p + 4) as u32, m.r16(p + 6) as u32, p + 0xC);
        if k == 2 || k == 3 {
            let p = m.r32(0x19_0DFC);
            h.blit(m, 0, 0, m.r16(p + 4) as u32, m.r16(p + 6) as u32, p + 0xC);
        }
        if m.r16(PAGE) & 0x10 != 0 {
            pick(m, h)?;
        } else {
            list_specials(m, h);
        }
        if m.faulted() {
            return None;
        }
        h.font(m, 4);
        difficulty(m)?;
        draw_dagger(m, h);
        h.present(m);
        h.show_mouse(m);
        Some(())
    })
    .flatten()
}

fn pick(m: &mut Machine, h: &mut impl CustomHooks) -> Option<()> {
    let c = menu_choice(m, h)? as u16;
    let list = r16s(m, LIST);
    if c == 0 {
        uncount(m, list);
        end_pick(m);
        return Some(());
    }
    let kind = c.wrapping_sub(1) as i16 as i32;
    let at = count(m, list) as i32;
    let slot = list_at(list).wrapping_add((at as i16 as i32 * 2) as u32);
    m.w8(slot, kind as u8);
    m.w8(slot.wrapping_add(1), 0);
    let options = if m.r16(PAGE) & 0xF == 2 { ADV_OPTIONS } else { DIS_OPTIONS };
    m.w32(MENU, m.r32(options.wrapping_add((kind * 4) as u32)));
    if m.r32(MENU) == 0 {
        take(m, list, at as i16 as i32);
        end_pick(m);
        return Some(());
    }
    open_pick(m, h);
    let c = menu_choice(m, h)? as u16;
    let list = r16s(m, LIST);
    if c == 0 {
        uncount(m, list);
        end_pick(m);
        return Some(());
    }
    let opt = c.wrapping_sub(1) as i16 as i32;
    let at = count(m, list) as i16 as i32;
    let slot = list_at(list).wrapping_add((at * 2) as u32);
    m.w8(slot.wrapping_add(1), opt as u8);
    let kind = m.r8(slot) as i32;
    if conflicts(m, list, kind, opt as u32) {
        uncount(m, list);
        h.message(m, 0x546, 1);
    } else {
        take(m, list, at);
    }
    end_pick(m);
    Some(())
}

fn list_specials(m: &mut Machine, h: &mut impl CustomHooks) {
    m.w16(HOVER, 0xFFFF);
    let mut y: u16 = 0x24;
    let mut i: u16 = 0;
    while (count(m, r16s(m, LIST)) as u8 as i16) > i as i16 {
        let top = y;
        let advantages = r16s(m, PAGE) == 2;
        let (base, names, options) =
            if advantages { (SPECIALS, ADV_NAMES, ADV_OPTIONS) } else { (SPECIALS + 0xE, DIS_NAMES, DIS_OPTIONS) };
        let kind = m.r8(base + i as i16 as i32 as u32 * 2) as u32;
        let opt = m.r8(base + i as i16 as i32 as u32 * 2 + 1) as u32;
        h.text(m, m.r32(names + kind * 4), 10, y as i16 as i32);
        let list = m.r32(options + kind * 4);
        if list != 0 {
            y = y.wrapping_add(m.r16(LINE_HEIGHT));
            let s = m.r32(list.wrapping_add(opt * 4));
            if m.faulted() {
                return;
            }
            h.text(m, s, 10, y as i16 as i32);
        }
        let bottom = y.wrapping_add(m.r16(LINE_HEIGHT));
        let my = m.r16(MOUSE_Y) as i16;
        if my >= top as i16 && my <= bottom as i16 {
            m.w16(HOVER, i);
        }
        i = i.wrapping_add(1);
        y = y.wrapping_add(m.r16(LINE_HEIGHT).wrapping_mul(2));
    }
}

/// 55D93: append one special's line ("prefix" or "prefix option", then
/// the separator 1755E2) to the description being built at [19981C].
pub fn describe_line(m: &mut Machine, prefix: u32, opt: u32) -> Option<()> {
    if opt == 0 {
        strcpy_at(m, NAME_BUF, prefix, 0xA0, CUSTOM_C, 0x4C7);
    } else {
        mc_site(m, CUSTOM_C, 0x4C5);
        sprintf_args(m, NAME_BUF, 0x17_55DC, &[prefix, opt])?;
    }
    let out = m.r32(DESCRIPTION);
    strcat_at(m, out, NAME_BUF, CUSTOM_C, 0x4C9, 4);
    strcat_at(m, out, 0x17_55E2, CUSTOM_C, 0x4CA, 4);
    Some(())
}

/// A row of the description: `n` flags from bit `shift` of the byte or
/// word at class + `at`, each with its option name from `names`.
struct Row {
    at: u32,
    word: bool,
    shift: u32,
    n: u32,
    prefix: u32,
    names: u32,
}

const fn row(at: u32, word: bool, shift: u32, n: u32, prefix: u32, names: u32) -> Row {
    Row { at, word, shift, n, prefix, names }
}

const PARALYSIS: u32 = 0x18_087E;
const UNDEAD: u32 = 0x18_08D2;
const SHORT_BLADE: u32 = 0x18_08FE;

fn describe_rows(m: &mut Machine, rows: &[Row]) -> Option<()> {
    for r in rows {
        let v = if r.word { m.r16(class(m) + r.at) as u32 } else { m.r8(class(m) + r.at) as u32 };
        for i in 0..r.n {
            if v & (1 << (i + r.shift)) != 0 {
                let opt = if r.names == 0 { 0 } else { m.r32(r.names + i * 4) };
                describe_line(m, r.prefix, opt)?;
            }
        }
    }
    Some(())
}

/// 557A7: the advantages' lines.
pub fn describe_advantages(m: &mut Machine) -> Option<()> {
    describe_rows(m, &[
        row(0, false, 0, 7, 0x17_5477, PARALYSIS),
        row(1, false, 0, 7, 0x17_5482, PARALYSIS),
        row(4, true, 0, 1, 0x17_548B, 0),
        row(9, false, 0, 3, 0x17_5499, 0x18_089E),
        row(6, false, 0, 3, 0x17_54AA, 0x18_08AE),
        row(7, false, 0, 4, 0x17_54B8, 0x18_08BE),
        row(0xA, false, 0, 4, 0x17_54C3, UNDEAD),
        row(4, true, 1, 1, 0x17_54D0, 0),
    ])?;
    let magery = (m.r16(class(m) + 4) as u32 >> 10) & 7;
    if magery < 5 {
        let opt = m.r32(0x18_08E6 + magery * 4);
        describe_line(m, 0x17_54DD, opt)?;
    }
    describe_rows(m, &[row(4, true, 2, 1, 0x17_54EE, 0), row(0xD, false, 0, 6, 0x17_54FE, SHORT_BLADE)])
}

/// 55A5B: the disadvantages' lines.
pub fn describe_disadvantages(m: &mut Machine) -> Option<()> {
    describe_rows(m, &[
        row(4, true, 3, 1, 0x17_550B, 0),
        row(4, true, 4, 2, 0x17_5530, 0x18_096E),
        row(0xA, false, 4, 4, 0x17_5537, UNDEAD),
        row(4, true, 6, 2, 0x17_553E, 0x18_097A),
        row(4, true, 8, 2, 0x17_5553, 0x18_0986),
        row(0xE, true, 0, 6, 0x17_556B, SHORT_BLADE),
        row(2, false, 0, 7, 0x17_557E, PARALYSIS),
        row(3, false, 0, 7, 0x17_558C, PARALYSIS),
        row(0xE, true, 6, 3, 0x17_559E, 0x18_0992),
        row(0xE, true, 9, 4, 0x17_55B3, 0x18_09A2),
        row(0xB, true, 0, 10, 0x17_55C9, 0x18_09B6),
    ])
}

/// 55748: the class's specials as text (lines, then an empty one) at
/// [195C44]+55000; returns that address. None where sprintf meets a bad
/// pointer.
pub fn describe(m: &mut Machine) -> Option<u32> {
    let out = m.r32(WORK).wrapping_add(55000);
    m.w32(DESCRIPTION, out);
    m.w8(out, 0);
    describe_advantages(m)?;
    describe_disadvantages(m)?;
    let out = m.r32(DESCRIPTION);
    let n = strlen(m, out);
    m.w8(out.wrapping_add(n + 1), 0);
    Some(m.r32(WORK).wrapping_add(55000))
}

/// The set-up 52DC3 opens with: a blank custom class (no skills, 8 hit
/// points a level, no specials, every attribute 50), the screen's state
/// cleared, and the class saved earlier (file named at 195C94) loaded
/// over it if there is one.
pub fn new_class(m: &mut Machine, h: &mut impl CustomHooks) {
    let c = class(m);
    memset_at(m, c + 0x10, 0xFFFF_FFFF, 0xC, CUSTOM_C, 0x58, 0xC);
    m.w8(c + 0x34, 8);
    m.w16(c + 4, 0x1400);
    for i in 0..8 {
        m.w16(c + 0x3A + i * 2, 0x32);
    }
    for a in [POINTS, 0x19_0D66, DONE, 0x19_0D78, 0x19_0D7C] {
        m.w16(a, 0);
    }
    m.w8(COUNT + 1, 0);
    m.w8(COUNT, 0);
    m.w8(0x14_7964, m.r8(0x14_7964) & 0xFE);
    m.w16(DAGGER, 0x73);
    select_attribute(m, 0);
    m.w16(PAGE, 0);
    m.w16(HOVER, 0xFFFF);
    m.w16(0x19_0D86, 0);
    m.w8(0x19_40D8, m.r8(0x19_40D8) | 1);
    if m.r8(CLASS_FILE) != 0 {
        h.load_file(m, CLASS_FILE, class(m));
    }
}

/// The set-up 9063D (generate.c) opens with, once the class is chosen:
/// untrained skills get 3..6, the class's 12 skills a bonus by slot
/// (table 1881FC; the results noted at 190CEE), level 1, the map loaded,
/// the pools cleared, the name blanked and every attribute (base and
/// current) down 5 for the roll; up to the name screen's first picture.
pub fn start_generation(m: &mut Machine, h: &mut impl CustomHooks) {
    m.w8(0x1A_A418, 0);
    for i in 0..0x23u32 {
        let a = m.r32(PLAYER).wrapping_add(i * 6) + 0x9D;
        if m.r16(a) == 0 {
            let v = range(m, 3, 6).unwrap_or(3);
            m.w16(m.r32(PLAYER).wrapping_add(i * 6) + 0x9D, v as u16);
        }
    }
    for i in 0..0xCu32 {
        let skill = m.r8(class(m) + i + 0x10) as u32;
        let a = m.r32(PLAYER).wrapping_add(skill * 6) + 0x9D;
        m.w16(a, m.r16(a).wrapping_add(m.r8(0x18_81FC + i) as u16));
        m.w8(0x19_0CEE + i, m.r16(a) as u8);
    }
    m.w8(m.r32(PLAYER) + 0x81, 1);
    h.load_file(m, 0x17_6F28, m.r32(WORK));
    for a in [ATTR, POINTS, 0x19_0DEE, 0x19_0DEC, 0x19_0DEA] {
        m.w16(a, 0);
    }
    m.w32(CUSTOM_TICK, 0);
    m.w8(m.r32(PLAYER), 0);
    m.w8(0x12_B508, 0x92);
    for i in 0..8u32 {
        for base in [0x20, 0x30] {
            let a = m.r32(PLAYER).wrapping_add(i * 2) + base;
            m.w16(a, m.r16(a).wrapping_sub(5));
        }
    }
    // the name screen's loop opens: the screen number for 90C3A's drawing
    m.w8(0x1A_A41A, 1);
}

/// 91A99: roll the attributes — each the class's value to 10 more (100
/// at most; the unclamped roll's low byte is kept at 190CE4 as the floor
/// for trading) - and the bonus pool, 6..14. Not while the button that
/// opened it is held; on the final review it only ends the screen.
pub fn roll_attributes(m: &mut Machine, h: &mut impl CustomHooks) {
    roll_attributes_with(m, &mut |m, n| h.sound(m, n));
}

/// `roll_attributes` with its sound played by `sound`.
pub fn roll_attributes_with(m: &mut Machine, sound: &mut dyn FnMut(&mut Machine, u32)) {
    if m.r8(0x19_6279) != 0 {
        return;
    }
    if m.r8(0x1A_A41A) == 0xFF {
        m.w32(CUSTOM_TICK, 1);
        return;
    }
    for i in 0..8u32 {
        let base = r16s(m, class(m).wrapping_add(i * 2) + 0x3A);
        let v = range(m, base, base.wrapping_add(10)).unwrap_or(base);
        let a = m.r32(PLAYER).wrapping_add(i * 2) + 0x20;
        m.w16(a, v as u16);
        m.w8(ROLLED + i, m.r16(a) as u8);
        if r16s(m, a) > 100 {
            m.w16(a, 100);
        }
    }
    let pool = range(m, 6, 0xE).unwrap_or(6);
    m.w16(POINTS, pool as u16);
    sound(m, 0xDC);
}

/// 9190C: spend (button 1Eh) or take back a bonus point on the selected
/// attribute - up to 100, down to its roll (and never below at 10).
pub fn step_attribute(m: &mut Machine, button: i32) {
    if !step_due(m, GENERATE_TICK) {
        return;
    }
    let a = m.r32(PLAYER).wrapping_add((r16s(m, ATTR) * 2) as u32) + 0x20;
    if button == 0x1E {
        if m.r16(POINTS) != 0 && r16s(m, a) != 100 {
            m.w16(POINTS, m.r16(POINTS).wrapping_sub(1));
            m.w16(a, m.r16(a).wrapping_add(1));
        }
    } else {
        let floor = m.r8(ROLLED.wrapping_add(r16s(m, ATTR) as u32)) as i8 as i16;
        if floor < m.r16(a) as i16 && r16s(m, a) != 10 {
            m.w16(POINTS, m.r16(POINTS).wrapping_add(1));
            m.w16(a, m.r16(a).wrapping_sub(1));
        }
    }
}

/// 91B80: select attribute `i` on the roll screen.
pub fn select_rolled_attribute(m: &mut Machine, i: i32) {
    m.w16(ATTR, i as u16);
    let y = m.r16(0x18_801Eu32.wrapping_add(((i as i16 as i32 + 0x14) * 0xC) as u32)).wrapping_add(1);
    m.w16(0x19_0D6A, y);
    m.w16(0x18_8186, y);
    m.w16(0x18_818A, y.wrapping_add(6));
    m.w16(0x18_8192, y.wrapping_add(0xD));
    m.w16(0x18_8196, y.wrapping_add(0x13));
}

/// Swallow the click that pressed a button (it is not seen again).
fn eat_click(m: &mut Machine) {
    m.w8(0x19_6279, m.r8(MOUSE_BUTTONS));
    m.w8(MOUSE_BUTTONS, 0);
}

/// 91BFB: "restore": bring back the roll saved with 91C91, if any.
pub fn restore_roll(m: &mut Machine) {
    if m.r8(0x19_6279) != 0 {
        return;
    }
    if m.r8(0x1A_A418) != 0 {
        for i in 0..8u32 {
            m.w16(m.r32(PLAYER).wrapping_add(i * 2) + 0x20, m.r16(0x1A_A400 + i * 2));
            m.w8(ROLLED + i, m.r8(0x1A_A3F0 + i * 2));
        }
        m.w16(POINTS, m.r8(0x1A_A419) as u16);
    }
    eat_click(m);
}

/// 91C91: "save": keep the current roll (attributes, floors, the pool's
/// low byte).
pub fn save_roll(m: &mut Machine) {
    if m.r8(0x19_6279) != 0 {
        return;
    }
    m.w8(0x1A_A418, 1);
    m.w8(0x1A_A419, m.r8(POINTS));
    for i in 0..8u32 {
        m.w16(0x1A_A400 + i * 2, m.r16(m.r32(PLAYER).wrapping_add(i * 2) + 0x20));
        m.w16(0x1A_A3F0 + i * 2, m.r8(ROLLED + i) as i8 as i16 as u16);
    }
    eat_click(m);
}

/// 54F81: one more hit point per level (30 at most), then a 20-frame
/// wait before the held arrow repeats.
pub fn more_hit_points(m: &mut Machine) {
    let a = class(m) + 0x34;
    if m.r8(a) != 0x1E && m.r16(0x19_0D86) == 0 {
        m.w16(0x19_0D86, 0x14);
        m.w8(a, m.r8(a).wrapping_add(1));
    }
}

/// 54FC8: one fewer hit point per level (4 at least).
pub fn fewer_hit_points(m: &mut Machine) {
    let a = class(m) + 0x34;
    if m.r8(a) != 4 && m.r16(0x19_0D86) == 0 {
        m.w16(0x19_0D86, 0x14);
        m.w8(a, m.r8(a).wrapping_sub(1));
    }
}
