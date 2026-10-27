//! click.c's screens and the pick popup: the repair screen (75968,
//! REPR01I0.IMG, 1Ah), the daedra's (75BF2, DAED00I0.IMG, 1Bh) and the
//! generic menu (76826, GNRC01I0.IMG, 1Ch, its title centred over it);
//! and the pick popup (7D24F set up, 392AD run, 75101 its frame) a shelf
//! of books is chosen from.
//!
//! Each screen's frame: with the screen up (building.rs opens them; asked
//! with 0 here) its picture [195BE8] (x, y, width, height words, the bytes
//! from +0Ch) is copied to the screen (144F68); escape (the scan code
//! itself) closes it; then a click with nothing held from before runs the
//! handler of every button whose rectangle (signed words, edges out)
//! holds the mouse, the mouse read again for each.
use crate::building::{self, BuildingHooks};
use crate::machine::Machine;
use crate::picklist::{self, PickHooks};
use crate::{cstring, heap, screen};

pub const PICTURE: u32 = 0x19_5BE8;
const MODE: u32 = 0x19_6274;
const SHOWN: u32 = 0x19_6272;
const MOUSE: u32 = 0x12_AC00;
const HELD: u32 = 0x19_6279;
const ESCAPE: u32 = 0x14_2309;
/// The generic menu's title.
pub const TITLE: u32 = 0x1A_4C80;
const CLICK_C: u32 = 0x17_6198;
const FREED: u32 = 0x9797_9797;

/// The three screens: their button tables (x0, y0, x1, y1 words and a
/// handler, 0Ch bytes each) and how many buttons.
pub const REPAIR_BUTTONS: u32 = 0x18_75C0;
pub const DAEDRA_BUTTONS: u32 = 0x18_75F0;
pub const MENU_BUTTONS: u32 = 0x18_7620;
/// The spins on escape still down, each standing for the keyboard
/// interrupt letting it go.
pub const SPIN_REPAIR: u32 = 0x7_5A83;
pub const SPIN_DAEDRA: u32 = 0x7_5D0D;
pub const SPIN_MENU: u32 = 0x7_6970;

/// The screens' closes (each its own last button's handler too: run for
/// real from there).
const CLOSES: [u32; 3] = [0x7_5A75, 0x7_5CFF, 0x7_6952];

#[derive(Clone, Copy)]
pub enum Screen {
    Repair,
    Daedra,
    Menu,
}

/// The spin at `at` while escape is down: the hook lets it go; left down
/// the original spins for ever (stopped).
fn key_wait(m: &mut Machine, h: &mut impl BuildingHooks, at: u32) -> Option<()> {
    if m.r8(ESCAPE) != 0 {
        h.call(m, at, &[]);
    }
    if m.r8(ESCAPE) != 0 {
        m.bound_stop();
        return None;
    }
    Some(())
}

fn mouse_wait(m: &mut Machine, h: &mut impl BuildingHooks) {
    while m.r8(MOUSE) != 0 {
        h.call(m, 0x12_B136, &[]);
    }
}

/// 75A75 / 75CFF / 76952: close the screen: escape and the buttons let go
/// (the menu waits for the buttons first), the picture freed, the screen
/// down.
pub fn close(m: &mut Machine, h: &mut impl BuildingHooks, s: Screen) -> Option<()> {
    let (spin, line) = match s {
        Screen::Repair => (SPIN_REPAIR, 0x37B),
        Screen::Daedra => (SPIN_DAEDRA, 0x3BD),
        Screen::Menu => (SPIN_MENU, 0x55C),
    };
    if let Screen::Menu = s {
        mouse_wait(m, h);
        key_wait(m, h, spin)?;
    } else {
        key_wait(m, h, spin)?;
        mouse_wait(m, h);
    }
    let p = m.r32(PICTURE);
    if p != 0 && p != FREED {
        heap::release(m, p, CLICK_C, line);
        m.w32(PICTURE, FREED);
    }
    m.w8(MODE, 0);
    m.w8(SHOWN, 0);
    Some(())
}

/// The person the generic menu is about ([1A4C84]) and what its second
/// button runs ([1A4C98]); building.rs's talk sets them.
pub const MENU_PERSON: u32 = 0x1A_4C84;
pub const MENU_ACTION: u32 = 0x1A_4C98;

/// 769C6: the menu's first button: the menu closed (76952), then plain
/// talk with its person (756C6).
pub fn menu_talk(m: &mut Machine, h: &mut impl BuildingHooks) -> Option<()> {
    close(m, h, Screen::Menu)?;
    let npc = m.r32(MENU_PERSON);
    h.call(m, 0x7_56C6, &[npc]);
    Some(())
}

/// 769ED: the menu's second button: the menu closed, then its action
/// (the shop's 76A15, the selling window).
pub fn menu_action(m: &mut Machine, h: &mut impl BuildingHooks) -> Option<()> {
    close(m, h, Screen::Menu)?;
    let f = m.r32(MENU_ACTION);
    h.call(m, f, &[]);
    Some(())
}

/// 75968 / 75BF2 / 76826: the screen's frame. None where the original
/// faults.
pub fn frame(m: &mut Machine, h: &mut impl BuildingHooks, s: Screen) -> Option<()> {
    m.guard(|m| frame_body(m, h, s)).flatten()
}

fn frame_body(m: &mut Machine, h: &mut impl BuildingHooks, s: Screen) -> Option<()> {
    let (up, table, n) = match s {
        Screen::Repair => (building::repair_screen(m, h, 0), REPAIR_BUTTONS, 4),
        Screen::Daedra => (building::daedra_screen(m, h, 0), DAEDRA_BUTTONS, 4),
        Screen::Menu => (building::menu_screen(m, h, 0), MENU_BUTTONS, 3),
    };
    if up == 0 {
        return Some(());
    }
    let p = m.r32(PICTURE);
    let (x, y, w, ht) = (m.r16(p), m.r16(p.wrapping_add(2)), m.r16(p.wrapping_add(4)), m.r16(p.wrapping_add(6)));
    screen::blit(m, x as i32, y as i32, w as i32, ht as i32, p.wrapping_add(0xC))?;
    if m.faulted() {
        return None;
    }
    if let Screen::Menu = s {
        screen::text_centred_in(m, m.r32(TITLE), 0x9F, 0x46, 0x91, 0x9C)?;
        if m.faulted() {
            return None;
        }
    }
    if m.r8(ESCAPE) != 0 {
        close(m, h, s)?;
    }
    if m.r8(MOUSE) == 0 || m.r8(HELD) != 0 {
        return Some(());
    }
    for i in 0..n {
        let b = table + i * 0xC;
        let w = |m: &Machine, at: u32| m.r16(b + at) as i16;
        let (mx, my) = (m.r16(MOUSE + 4) as i16, m.r16(MOUSE + 6) as i16);
        if mx > w(m, 0) && mx < w(m, 4) && my > w(m, 2) && my < w(m, 6) {
            let handler = m.r32(b + 8);
            if handler == CLOSES[s as usize] {
                close(m, h, s)?;
            } else {
                h.call(m, handler, &[]);
            }
        }
    }
    Some(())
}

/// The pick popup's list, its picture (PICK00I0.IMG) and where it is
/// drawn (x, y, width, height words).
pub const LIST: u32 = 0x19_5FF8;
pub const POPUP: u32 = 0x19_5AFC;
const POPUP_X: u32 = 0x19_5F40;
const POPUP_Y: u32 = 0x19_5F3E;
const POPUP_W: u32 = 0x19_5F42;
const POPUP_H: u32 = 0x19_5F3C;
const POPUP_NAME: u32 = 0x17_6A1A;
/// The flags: bit 2 the popup is up.
const FLAGS: u32 = 0x19_40D4;
/// What a choice runs ([195AE4], 0 none) and whether leaving puts the
/// shelf back ([1A4C9C]).
pub const ON_PICK: u32 = 0x19_5AE4;
pub const PUT_BACK: u32 = 0x1A_4C9C;
/// Escape on the spell maker's popup (3817F in [195B7C]) marks the
/// effect slot [178A0A] + 2 x [195F30] unused (FFh).
const MAKER: u32 = 0x19_5B7C;
const SLOTS: u32 = 0x17_8A0A;
const SLOT: u32 = 0x19_5F30;

struct Pics<'a, F>(&'a mut F);

impl<F: FnMut(&mut Machine, u32, &[u32]) -> u32> PickHooks for Pics<'_, F> {
    fn blit(&mut self, m: &mut Machine, x: u32, y: u32, w: u32, h: u32, pic: u32) {
        (self.0)(m, 0x14_4E84, &[x, y, w, h, pic, 0]);
    }
}

/// 7D24F: set the popup up with the strings at `texts` (each ended by a
/// NUL, an empty one last): the picture loaded once (6CB53), centred on
/// (A0h, 64h) by its width and height halved; the list (8CA9A) inside it
/// in the spellbook's colours; each string added (8CCC8, value 0); the
/// popup up ([1940D4] bit 2).
pub fn open(m: &mut Machine, h: &mut impl BuildingHooks, texts: u32) {
    lay_out(m, &mut |m: &mut Machine, a: u32, args: &[u32]| h.call(m, a, args));
    let mut s = texts;
    while m.r8(s) != 0 {
        picklist::add(m, LIST, s, 0);
        s = s.wrapping_add(cstring::strlen(m, s)).wrapping_add(1);
    }
    m.w8(FLAGS, m.r8(FLAGS) | 4);
}

/// 7D3CA: 7D24F for a list of string pointers (0 ends it); `call` reaches
/// the picture's load (6CB53) and its copy (144E84).
pub fn open_list(m: &mut Machine, call: &mut impl FnMut(&mut Machine, u32, &[u32]) -> u32, names: u32) {
    lay_out(m, call);
    let mut p = names;
    while m.r32(p) != 0 {
        let s = m.r32(p);
        p = p.wrapping_add(4);
        picklist::add(m, LIST, s, 0);
    }
    m.w8(FLAGS, m.r8(FLAGS) | 4);
}

/// 7D24F and 7D3CA alike: the picture loaded once and the list laid out.
fn lay_out(m: &mut Machine, call: &mut impl FnMut(&mut Machine, u32, &[u32]) -> u32) {
    if m.r32(POPUP) == 0 {
        let p = call(m, 0x6_CB53, &[POPUP_NAME, 0]);
        m.w32(POPUP, p);
    }
    let p = m.r32(POPUP);
    let (w, ht) = (m.r16(p.wrapping_add(4)), m.r16(p.wrapping_add(6)));
    m.w16(POPUP_X, 0xA0u16.wrapping_sub(w >> 1));
    m.w16(POPUP_Y, 0x64u16.wrapping_sub(ht >> 1));
    m.w16(POPUP_W, w);
    m.w16(POPUP_H, ht);
    let (x, y) = (m.r16(POPUP_X), m.r16(POPUP_Y));
    let at = |base: u16, d: u16| base.wrapping_add(d) as i16 as i32 as u32;
    picklist::setup(
        m,
        &mut Pics(call),
        LIST,
        [at(x, 0x19), at(y, 0x1A), 0x8C],
        [0x49, at(x, 0xB3), at(y, 0xB), 8, 9, at(x, 0xB3), at(y, 0x6D), 8, 9, at(x, 0xB3), at(y, 0x16), 9, 0x53],
        [0x92, 0x92, 0xF4, 0x72],
        0,
    );
}

/// 392AD: the popup's picture copied to the screen (144F68, its words
/// signed); escape leaves (-2: the spell maker's slot marked unused), an
/// entry chosen (8CFE6 less one, as a word) is returned; either takes the
/// popup down and frees the list. Else the list is drawn (8D497): -1.
pub fn run(m: &mut Machine) -> Option<u32> {
    let w = |m: &Machine, at: u32| m.r16(at) as i16 as i32;
    let p = m.r32(POPUP).wrapping_add(0xC);
    screen::blit(m, w(m, POPUP_X), w(m, POPUP_Y), w(m, POPUP_W), w(m, POPUP_H), p)?;
    if m.faulted() {
        return None;
    }
    if m.r8(ESCAPE) != 0 {
        if m.r32(MAKER) == 0x3_817F {
            let at = m.r32(SLOTS).wrapping_add((w(m, SLOT) as u32).wrapping_mul(2));
            m.w8(at, 0xFF);
        }
        m.w8(FLAGS, m.r8(FLAGS) & 0xFB);
        picklist::free(m, LIST);
        return Some(-2i32 as u32);
    }
    let r = picklist::input(m, LIST)?.wrapping_sub(1) as u16 as i16 as i32;
    if r > -1 {
        m.w8(FLAGS, m.r8(FLAGS) & 0xFB);
        picklist::free(m, LIST);
        return Some(r as u32);
    }
    picklist::draw_list(m, LIST)?;
    Some(u32::MAX)
}

/// 75101: the popup's frame: with a choice handler set, the popup up and
/// an answer from it (392AD not -1), a chosen entry runs the handler; the
/// handler and the put-back flag are then cleared. Otherwise, with the
/// put-back flag set, the shelf goes back (74C10) and the flag is cleared.
/// None where the original faults.
pub fn popup_frame(m: &mut Machine, h: &mut impl BuildingHooks) -> Option<()> {
    m.guard(|m| popup_body(m, h)).flatten()
}

fn popup_body(m: &mut Machine, h: &mut impl BuildingHooks) -> Option<()> {
    let handler = m.r32(ON_PICK);
    if handler == 0 {
        return Some(());
    }
    if m.r8(FLAGS) & 4 != 0 {
        let r = run(m)?;
        if r != u32::MAX {
            if r as i32 > -1 {
                h.call(m, m.r32(ON_PICK), &[r]);
            }
            m.w32(ON_PICK, 0);
            m.w8(PUT_BACK, 0);
            return Some(());
        }
    }
    if m.r8(PUT_BACK) != 0 {
        building::put_back(m);
        m.w8(PUT_BACK, 0);
    }
    Some(())
}
