//! intro.c's new game (3A3CE): the main menu (pick03i0.img, "LSE": load,
//! start, exit), then a new character: the records cleared, the home
//! province picked on the map (tamriel2.img's pixel under the click is the
//! province, offered in a box [17B4B7]), the sex asked (3B0B4), the class
//! by the questionnaire (51026) or from the list (7D3CA / 7D5D9, the
//! custom class 52DC3), its CLASSnn.CFG, the background's two-button
//! choice (butn02i0.img), the background (245EF), generate.c's screens
//! (9063D: back to the province when its roll ends it), then the start:
//! the intro film (3AF3F), 3B1D6, the derived figures (50220), the start
//! position (4F4B7), the time noted, 4BCFA. With support.c's key menu
//! 7CF6D and the yes/no box 3B0B4.
//!
//! Drawing runs for real (the map copies, the text 7CA85, the buttons'
//! picture copy 144F68); input, the palette, the flips and clears of the
//! VGA page A0000h (the game's code in this memory layout), the screen
//! clear, sound, the message boxes and the other screens go through
//! hooks.

use crate::cstring::{memcpy_at, memset_at, toupper};
use crate::heap::{mc_site, release};
use crate::machine::Machine;
use crate::printf::sprintf_args;

/// The mouse: its buttons (byte), x and y (words).
pub const BUTTONS: u32 = 0x12_AC00;
pub const MOUSE_X: u32 = 0x12_AC04;
pub const MOUSE_Y: u32 = 0x12_AC06;
/// Bit 0: escape answers the key menu (-1).
const ESCAPABLE: u32 = 0x19_40D4;
const BOX_FLAGS: u32 = 0x19_40D5;
const FLAGS: u32 = 0x14_7964;
const COLOUR: u32 = 0x12_B508;
/// The message box's buttons and its place (3F09F reads them).
const BOX_BUTTON1: u32 = 0x19_608F;
const BOX_BUTTON2: u32 = 0x19_6090;
const BOX_BUTTON3: u32 = 0x19_6091;
const BOX_X: u32 = 0x19_6033;
const BOX_Y: u32 = 0x19_6034;
/// The box's answer (1 yes, 2 no; 0 none yet).
pub const ANSWER: u32 = 0x19_6271;
const REMOVING: u32 = 0x19_6273;
const CLICK_SEEN: u32 = 0x19_6279;
/// 7B222's answer: nonzero to go back to the menu.
pub const LOAD_BACK: u32 = 0x19_0D16;
/// The class picked (12h the custom class).
pub const CLASS_PICKED: u32 = 0x19_9634;
const START_TICKS: u32 = 0x19_5C40;
const TICKS: u32 = 0x46C;
pub const PLAYER: u32 = 0x19_5BE0;
pub const CLASS: u32 = 0x19_5BEC;
const WORK: u32 = 0x19_5C44;
const SCREEN: u32 = 0x14_3550;
const NAME_BUF: u32 = 0x19_03A4;
const INTRO_C: u32 = 0x17_0B88;
const SUPPORT_C: u32 = 0x17_6A10;
const PICK03: u32 = 0x17_0B90;
const COPYFILE_FMT: u32 = 0x17_0B9D;
const SAVE_ROOT: u32 = 0x19_17E4;
const MAP_PAL: u32 = 0x17_0BAD;
const MAP100: u32 = 0x17_0BB5;
const PLEASE: u32 = 0x17_0BC2;
const TAMRIEL2: u32 = 0x17_0BE6;
const BUTN01: u32 = 0x17_0BF3;
const CLASS_FMT: u32 = 0x17_0C00;
const BUTN02: u32 = 0x17_0C0E;
/// The menu's keys ("LSE").
const MENU_KEYS: u32 = 0x17_B4B0;
/// Each province's message (2000 + the byte), by the map's pixel.
const PROVINCES: u32 = 0x17_B4B7;
/// The class list's names.
const CLASS_LIST: u32 = 0x17_CCFA;
const FREED: u32 = 0x9797_9797;

pub trait IntroHooks {
    /// 6CB53: load the data file named at `name` into `dest` (0: a new
    /// block); the block. None where the original stops.
    fn load_file(&mut self, m: &mut Machine, name: u32, dest: u32) -> Option<u32>;
    /// The checked memcpy (A1023) of the screen to the VGA page A0000h
    /// at `file`'s line `line`.
    fn flip(&mut self, m: &mut Machine, file: u32, line: u32);
    /// The checked memset (A0040) of the VGA page to 0 at intro.c's `line`.
    fn vga_clear(&mut self, m: &mut Machine, line: u32);
    /// 12B136: read the mouse (12AC00..). False when no more input comes
    /// (the screen waits for ever: the port stops there).
    fn mouse(&mut self, m: &mut Machine) -> bool;
    /// 12B2D3: draw the mouse cursor at (x, y).
    fn cursor(&mut self, m: &mut Machine, x: i32, y: i32);
    /// 1427A8: the last key typed (its character), 0 when none.
    fn key(&mut self, m: &mut Machine) -> u8;
    /// CD367: the 256-colour palette at `pal`.
    fn palette(&mut self, m: &mut Machine, pal: u32);
    /// CD33A: `n` palette entries from `first`, from the bytes at `rgb`.
    fn colours(&mut self, m: &mut Machine, rgb: u32, first: u32, n: u32);
    /// 143914(0): clear the screen.
    fn clear(&mut self, m: &mut Machine);
    /// The other routines, by address: 4FF57 (the quit), 4FF2E (the
    /// palette back), 7B222 (the load screen), 425F2 (a frame's input),
    /// 3F358, 3F09F (a message box), 6998C (sound), 7D3CA / 7D5D9 (the
    /// class list), 52DC3 (the custom class), 51026 (the questionnaire),
    /// 245EF (the background), 9063D (generate.c's screens), 3AF3F,
    /// 3B1D6, 50220, 4F4B7, 4BCFA. None where the original stops.
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> Option<u32>;
}

fn ok(m: &Machine) -> Option<()> {
    if m.faulted() {
        None
    } else {
        Some(())
    }
}

fn mouse(m: &mut Machine, h: &mut impl IntroHooks) -> Option<()> {
    if !h.mouse(m) {
        return None;
    }
    ok(m)
}

/// The mouse buttons let go.
fn release_buttons(m: &mut Machine, h: &mut impl IntroHooks) -> Option<()> {
    while m.r8(BUTTONS) != 0 {
        mouse(m, h)?;
    }
    Some(())
}

fn mouse_xy(m: &Machine) -> (i32, i32) {
    (m.r16(MOUSE_X) as i16 as i32, m.r16(MOUSE_Y) as i16 as i32)
}

fn cursor(m: &mut Machine, h: &mut impl IntroHooks) {
    let (x, y) = mouse_xy(m);
    h.cursor(m, x, y);
}

fn load(m: &mut Machine, h: &mut impl IntroHooks, name: u32, dest: u32) -> Option<u32> {
    let v = h.load_file(m, name, dest)?;
    ok(m)?;
    Some(v)
}

fn call(m: &mut Machine, h: &mut impl IntroHooks, addr: u32, args: &[u32]) -> Option<u32> {
    let v = h.call(m, addr, args)?;
    ok(m)?;
    Some(v)
}

/// 7CF6D: wait for the buttons let go, then for a click (-2) or a key:
/// escape (-1, when [1940D4] bit 0 allows it), or one of the `n` keys at
/// `keys` (upper case: its index); each frame the cursor drawn and the
/// screen shown (support.c line EAh).
pub fn menu_key(m: &mut Machine, h: &mut impl IntroHooks, keys: u32, n: u32) -> Option<i32> {
    release_buttons(m, h)?;
    loop {
        if m.r8(BUTTONS) != 0 {
            return Some(-2);
        }
        mouse(m, h)?;
        cursor(m, h);
        let c = h.key(m);
        ok(m)?;
        if c != 0 {
            if m.r8(ESCAPABLE) & 1 != 0 && c == 0x1B {
                return Some(-1);
            }
            if n as u16 != 0 {
                let c = toupper(c as u32) as u8;
                let mut i = 0u32;
                while (i as u16 as i16) < n as u16 as i16 {
                    let at = keys.wrapping_add(i as u16 as i16 as i32 as u32);
                    if c == m.r8(at) {
                        return Some(i as u16 as i16 as i32);
                    }
                    ok(m)?;
                    i = i.wrapping_add(1);
                }
            }
        }
        h.flip(m, SUPPORT_C, 0xEA);
        ok(m)?;
    }
}

/// 3B0B4: text `id` in a message box (kind 5) with the buttons `b1`, `b2`
/// at (`x`, `y`) over the picture named at `pic` (0: the screen cleared),
/// until it is answered ([196271], set by a frame's input); 0 for the
/// first button, 1 for the second.
#[allow(clippy::too_many_arguments)]
pub fn yes_no(m: &mut Machine, h: &mut impl IntroHooks, id: u32, b1: u8, b2: u8, pic: u32, x: u8, y: u8) -> Option<u32> {
    m.w8(ANSWER, 0);
    m.w8(ESCAPABLE, m.r8(ESCAPABLE) & 0xFE);
    release_buttons(m, h)?;
    m.w8(COLOUR, 0x92);
    m.w8(BOX_X, x);
    m.w8(BOX_Y, y);
    m.w8(BOX_BUTTON1, b1);
    m.w8(BOX_BUTTON2, b2);
    m.w8(BOX_BUTTON3, 0);
    if pic == 0 {
        h.clear(m);
        ok(m)?;
    } else {
        let work = m.r32(WORK);
        load(m, h, pic, work)?;
        let (screen, work) = (m.r32(SCREEN), m.r32(WORK));
        memcpy_at(m, screen, work, 64000, INTRO_C, 0x18F, 4);
        ok(m)?;
    }
    m.w8(BOX_FLAGS, m.r8(BOX_FLAGS) | 0x80);
    call(m, h, 0x3_F09F, &[id as u16 as i16 as i32 as u32, 5])?;
    m.w8(FLAGS, m.r8(FLAGS) & 0xFE);
    while m.r8(ANSWER) == 0 {
        call(m, h, 0x4_25F2, &[])?;
        mouse(m, h)?;
        call(m, h, 0x3_F358, &[])?;
        cursor(m, h);
        h.flip(m, INTRO_C, 0x19C);
        ok(m)?;
    }
    Some((m.r8(ANSWER) as u32).wrapping_sub(1))
}

/// The 768 palette bytes at `p` times four (6 bits to 8).
fn brighten(m: &mut Machine, p: u32) -> Option<()> {
    for i in 0..0x300u32 {
        let a = p.wrapping_add(i);
        m.w8(a, m.r8(a) << 2);
        ok(m)?;
    }
    Some(())
}

/// map.pal loaded into the work buffer, brightened and set.
fn map_palette(m: &mut Machine, h: &mut impl IntroHooks) -> Option<()> {
    let work = m.r32(WORK);
    load(m, h, MAP_PAL, work)?;
    let work = m.r32(WORK);
    brighten(m, work)?;
    let work = m.r32(WORK);
    h.palette(m, work);
    ok(m)
}

/// map100i0.img loaded into the work buffer and copied to the screen
/// (intro.c's `line`).
fn map_screen(m: &mut Machine, h: &mut impl IntroHooks, line: u32) -> Option<()> {
    let work = m.r32(WORK);
    load(m, h, MAP100, work)?;
    let (screen, work) = (m.r32(SCREEN), m.r32(WORK));
    memcpy_at(m, screen, work, 64000, INTRO_C, line, 4);
    ok(m)
}

/// The player's and the class's records cleared (intro.c's lines), the
/// player's +83h, +82h and +1FAh set.
fn clear_records(m: &mut Machine, line: u32, class_line: u32) -> Option<()> {
    let p = m.r32(PLAYER);
    memset_at(m, p, 0, 0x230, INTRO_C, line, 4);
    ok(m)?;
    let p = m.r32(PLAYER);
    m.w16(p.wrapping_add(0x83), 1);
    m.w8(p.wrapping_add(0x82), 2);
    m.w8(p.wrapping_add(0x1FA), 0xC8);
    let c = m.r32(CLASS);
    memset_at(m, c, 0, 0x4A, INTRO_C, class_line, 4);
    ok(m)
}

/// A picture loaded as a new block, drawn at (x, y) w x h from `src`
/// (144F68), freed at intro.c's `line` (unless 0 or freed already).
fn button_picture(m: &mut Machine, p: u32, at: (i32, i32, i32, i32, u32), line: u32) -> Option<()> {
    crate::screen::blit(m, at.0, at.1, at.2, at.3, at.4)?;
    ok(m)?;
    if p != 0 && p != FREED {
        release(m, p, INTRO_C, line);
        ok(m)?;
    }
    Some(())
}

/// A click strictly inside one of two boxes (x0 < x < x1 for both, then
/// each's y range): its answer; each frame the input, the mouse, the
/// cursor and the screen shown (intro.c's `line`).
fn two_buttons(m: &mut Machine, h: &mut impl IntroHooks, x: (i32, i32), a: (i32, i32, u32), b: (i32, i32, u32), line: u32) -> Option<u32> {
    release_buttons(m, h)?;
    m.w8(FLAGS, m.r8(FLAGS) & 0xFE);
    loop {
        call(m, h, 0x4_25F2, &[])?;
        mouse(m, h)?;
        cursor(m, h);
        h.flip(m, INTRO_C, line);
        ok(m)?;
        if m.r8(BUTTONS) & 1 != 0 {
            let (mx, my) = mouse_xy(m);
            let across = mx > x.0 && mx < x.1;
            if across && my > a.0 && my < a.1 {
                return Some(a.2);
            }
            if across && my > b.0 && my < b.1 {
                return Some(b.2);
            }
        }
    }
}

/// The province under a click on the map: the menu's clicks (escape goes
/// back to the main menu: None inside Some), the pixel of tamriel2.img
/// (0 none), each pick offered in its box.
fn province(m: &mut Machine, h: &mut impl IntroHooks) -> Option<Option<i8>> {
    let mut v: i8 = -1;
    while v < 0 {
        while v != -2 {
            v = menu_key(m, h, 0, 0)? as u8 as i8;
            if v == -1 {
                return Some(None);
            }
        }
        let (mx, my) = mouse_xy(m);
        let at = (my.wrapping_mul(0x140).wrapping_add(mx) as u32).wrapping_add(m.r32(WORK));
        v = m.r8(at) as i8;
        ok(m)?;
        if v == 0 {
            v = -1;
        }
        if v > 0 {
            release_buttons(m, h)?;
            m.w8(COLOUR, 0x92);
            m.w8(BOX_BUTTON1, 4);
            m.w8(BOX_BUTTON2, 5);
            m.w8(BOX_X, 0x15);
            m.w8(BOX_Y, 0x31);
            map_screen(m, h, 0xBA)?;
            m.w8(CLICK_SEEN, 0);
            m.w8(BUTTONS, m.r8(CLICK_SEEN));
            mouse(m, h)?;
            release_buttons(m, h)?;
            call(m, h, 0x6_998C, &[(v as i32 + 0xD0) as u32])?;
            m.w8(BOX_FLAGS, m.r8(BOX_FLAGS) | 0x80);
            let msg = m.r8(PROVINCES.wrapping_add(v as i32 as u32)) as u32 + 0x7D0;
            ok(m)?;
            call(m, h, 0x3_F09F, &[msg, 5])?;
        }
    }
    Some(Some(v))
}

/// The class list (7D3CA of 17CCFAh) until a class is taken: the custom
/// class (12h, 52DC3) or one confirmed (3B0B4) and its CLASSnn.CFG
/// loaded.
fn class_list(m: &mut Machine, h: &mut impl IntroHooks) -> Option<()> {
    map_palette(m, h)?;
    map_screen(m, h, 0xFB)?;
    call(m, h, 0x7_D3CA, &[CLASS_LIST])?;
    loop {
        call(m, h, 0x4_25F2, &[])?;
        mouse(m, h)?;
        let (screen, work) = (m.r32(SCREEN), m.r32(WORK));
        memcpy_at(m, screen, work, 64000, INTRO_C, 0x102, 4);
        ok(m)?;
        let c = call(m, h, 0x7_D5D9, &[])?;
        let c16 = c as u16 as i16 as i32;
        if c16 > -1 {
            m.w32(CLASS_PICKED, c16 as u32);
            if c16 == 0x12 {
                call(m, h, 0x5_2DC3, &[])?;
                return Some(());
            }
            call(m, h, 0x6_998C, &[0xD9])?;
            let id = c.wrapping_add(0x834) as u16 as i16 as i32 as u32;
            if yes_no(m, h, id, 4, 5, MAP100, 0x15, 0x31)? == 0 {
                mc_site(m, INTRO_C, 0x110);
                sprintf_args(m, NAME_BUF, CLASS_FMT, &[c16 as u32])?;
                ok(m)?;
                let cls = m.r32(CLASS);
                load(m, h, NAME_BUF, cls)?;
                return Some(());
            }
            map_screen(m, h, 0x116)?;
            call(m, h, 0x7_D3CA, &[CLASS_LIST])?;
        }
        m.w8(FLAGS, m.r8(FLAGS) & 0xFE);
        cursor(m, h);
        h.flip(m, INTRO_C, 0x11B);
        ok(m)?;
    }
}

/// What the main menu leads to.
enum Menu {
    /// Load (7B222): back to the menu, or the game loaded.
    Loaded,
    Start,
}

/// The main menu's picture and its loop; 4FF57(0) for exit (the key, the
/// rectangle (7Dh, 91h)-(A5h, 9Eh)) and escape.
fn main_menu(m: &mut Machine, h: &mut impl IntroHooks) -> Option<Menu> {
    release_buttons(m, h)?;
    let work = m.r32(WORK);
    load(m, h, PICK03, work)?;
    let (screen, work) = (m.r32(SCREEN), m.r32(WORK));
    memcpy_at(m, screen, work, 64000, INTRO_C, 0x37, 4);
    ok(m)?;
    h.flip(m, INTRO_C, 0x38);
    ok(m)?;
    let pal = m.r32(WORK).wrapping_add(0xFA00);
    brighten(m, pal)?;
    let pal = m.r32(WORK).wrapping_add(0xFA00);
    h.colours(m, pal, 0, 0x100);
    ok(m)?;
    m.w8(FLAGS, m.r8(FLAGS) & 0xFE);
    loop {
        release_buttons(m, h)?;
        m.w8(ESCAPABLE, m.r8(ESCAPABLE) & 0xFE);
        let keys = m.r32(MENU_KEYS);
        let v = menu_key(m, h, keys, 3)? as u8 as i8;
        let clicked = |m: &Machine, r: (u32, u32, u32, u32)| {
            let (x, y) = mouse_xy(m);
            v == -2 && crate::rest::in_rect(x as u32, y as u32, r.0, r.1, r.2, r.3)
        };
        if v == -1 || v == 2 || clicked(m, (0x7D, 0x91, 0xA5, 0x9E)) {
            call(m, h, 0x4_FF57, &[0])?;
        }
        if v == 0 || clicked(m, (0x48, 0x2E, 0xD9, 0x3A)) {
            return Some(Menu::Loaded);
        }
        if v == 1 || clicked(m, (0x4A, 0x64, 0xD9, 0x70)) {
            return Some(Menu::Start);
        }
    }
}

/// The player's entity (the owner of the items career.c gives).
const PLAYER_ENTITY: u32 = 0x19_5AA0;

/// The children of the player's entity: its items.
fn items(m: &Machine) -> Vec<u32> {
    let mut out = Vec::new();
    let mut c = m.r32(m.r32(PLAYER_ENTITY) + 0x3F);
    while c != 0 && out.len() < 10_000 {
        out.push(c);
        c = m.r32(c + 0x37);
    }
    out
}

/// 3A3CE: the main menu until a game is loaded or a new character made
/// and started. None where the original stops.
pub fn new_game(m: &mut Machine, h: &mut impl IntroHooks) -> Option<()> {
    'menu: loop {
        match main_menu(m, h)? {
            Menu::Loaded => {
                h.vga_clear(m, 0x48);
                ok(m)?;
                call(m, h, 0x4_FF2E, &[])?;
                // fixes::LOAD_SCREEN_BACK: back to the menu unless a slot
                // loads (which clears the byte)
                if m.fix(&crate::fixes::LOAD_SCREEN_BACK) {
                    m.w8(LOAD_BACK, 1);
                }
                call(m, h, 0x7_B222, &[0])?;
                if m.r8(LOAD_BACK) != 0 {
                    continue 'menu;
                }
                return Some(());
            }
            Menu::Start => {}
        }
        m.w8(REMOVING, 1);
        mc_site(m, INTRO_C, 0x61);
        sprintf_args(m, NAME_BUF, COPYFILE_FMT, &[SAVE_ROOT])?;
        ok(m)?;
        crate::clib::remove(m, NAME_BUF);
        m.w8(REMOVING, 0);
        clear_records(m, 0x7A, 0x7E)?;
        let p = m.r32(PLAYER);
        m.w8(p.wrapping_add(0x81), 1);
        crate::save::clear_maps(m)?;
        ok(m)?;
        h.vga_clear(m, 0x8B);
        ok(m)?;
        call(m, h, 0x4_FF2E, &[])?;
        loop {
            m.w8(ANSWER, 0);
            clear_records(m, 0x94, 0x98)?;
            map_palette(m, h)?;
            while m.r8(ANSWER) != 1 {
                map_screen(m, h, 0xA1)?;
                crate::screen::text_centred_in(m, PLEASE, 0xA0, 0x10, 0x91, 0x9C)?;
                ok(m)?;
                let work = m.r32(WORK);
                load(m, h, TAMRIEL2, work)?;
                m.w8(FLAGS, m.r8(FLAGS) & 0xFE);
                m.w8(ESCAPABLE, m.r8(ESCAPABLE) | 1);
                let Some(v) = province(m, h)? else { continue 'menu };
                let p = m.r32(PLAYER);
                m.w8(p.wrapping_add(0x43), (v as u8).wrapping_sub(1));
            }
            let sex = yes_no(m, h, 0x898, 7, 8, MAP100, 0x32, 0x21)?;
            let p = m.r32(PLAYER).wrapping_add(0x40);
            if sex == 0 {
                m.w8(p, m.r8(p) & 0xFE);
            } else {
                m.w8(p, m.r8(p) | 1);
            }
            map_screen(m, h, 0xD5)?;
            let b = load(m, h, BUTN01, 0)?;
            button_picture(m, b, (0x44, 0x1C, 0xB8, 0x90, b), 0xD9)?;
            let how = two_buttons(m, h, (0x44, 0xFB), (0x3C, 0x6F, 2), (0x70, 0xAB, 1), 0xE2)?;
            let mut listed = how == 2;
            if !listed {
                let q = call(m, h, 0x5_1026, &[])?;
                m.w32(CLASS_PICKED, q);
                if (q as i32) < 0 {
                    listed = true;
                } else {
                    map_palette(m, h)?;
                }
            }
            if listed {
                class_list(m, h)?;
            }
            map_screen(m, h, 0x12B)?;
            let b = load(m, h, BUTN02, 0)?;
            let rec = (m.r16(b) as i32, m.r16(b.wrapping_add(2)) as i32, m.r16(b.wrapping_add(4)) as i32);
            let at = (rec.0, rec.1, rec.2, m.r16(b.wrapping_add(6)) as i32, b.wrapping_add(0xC));
            ok(m)?;
            button_picture(m, b, at, 0x12F)?;
            let pick = two_buttons(m, h, (0x4C, 0xF3), (0x3A, 0x6F, 0), (0x82, 0xB0, 1), 0x137)?;
            let p = m.r32(PLAYER);
            m.w32(p.wrapping_add(0x85), 100);
            let cls = m.r32(CLASS_PICKED);
            let before = if m.fix(&crate::fixes::RESTART_KEEPS_ITEMS) { items(m) } else { Vec::new() };
            call(m, h, 0x2_45EF, &[cls, pick])?;
            call(m, h, 0x4_FF2E, &[])?;
            if call(m, h, 0x9_063D, &[])? == 0 {
                break;
            }
            // RESTART: the loop clears the record and the class, never the
            // background's items (children of the player's entity), which
            // pile up pass by pass; fixed, this pass's are deleted
            if m.fix(&crate::fixes::RESTART_KEEPS_ITEMS) {
                for o in items(m).into_iter().filter(|o| !before.contains(o)) {
                    crate::object::delete_tree(m, o)?;
                }
            }
        }
        h.vga_clear(m, 0x14F);
        ok(m)?;
        let screen = m.r32(SCREEN);
        memset_at(m, screen, 0, 64000, INTRO_C, 0x150, 4);
        ok(m)?;
        call(m, h, 0x3_AF3F, &[])?;
        call(m, h, 0x3_B1D6, &[])?;
        call(m, h, 0x5_0220, &[])?;
        h.clear(m);
        ok(m)?;
        h.vga_clear(m, 0x157);
        ok(m)?;
        call(m, h, 0x4_FF2E, &[])?;
        call(m, h, 0x4_F4B7, &[])?;
        m.w32(START_TICKS, m.r32(TICKS));
        call(m, h, 0x4_BCFA, &[])?;
        return Some(());
    }
}
