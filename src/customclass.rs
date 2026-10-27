//! custom.c's screens: the custom class's driver (52DC3), its main page
//! (53494, also the name entry's redraw) and its reputations page
//! (537B6), with the name entry as the main page runs it (53A89 with
//! 53494 its callback) and the help menu (53DA9).
//!
//! The rules the buttons run are custom.rs's (by their handlers'
//! addresses in the button tables: 1854F4 the main page's 28, 18565C the
//! reputations' 6, 1856A4 the specials' 3 - one while a pick menu is
//! open - and the attribute arrows at 185644 / 185650); the advantages /
//! disadvantages page is custom.rs's 54526. Drawing runs for real (the
//! copies 144E84 / 144ED8 / 144F68 / 144FB4, the fill 144D00, the text
//! 7CA1F / 7CA85); input, the per-frame input 425F2, the menus, the text
//! field, messages, sound, the file loads and the flips to the VGA page
//! are hooks (`CustomHooks`, `ClassHooks`).

use crate::cstring::{memcpy_at, memset_at};
use crate::custom::{self, CustomHooks, CUSTOM_C};
use crate::heap::{alloc, release};
use crate::machine::Machine;

/// custom.c's name, for the checked calls' sites.
pub const CUSTOM_FILE: u32 = CUSTOM_C;
pub const PLAYER: u32 = 0x19_5BE0;
pub const CLASS: u32 = 0x19_5BEC;
pub const SCREEN: u32 = 0x14_3550;
pub const MOUSE_BUTTONS: u32 = 0x12_AC00;
pub const MOUSE_X: u32 = 0x12_AC04;
pub const MOUSE_Y: u32 = 0x12_AC06;
/// The mouse buttons as the frame began (a click is fresh when they
/// differ).
pub const HELD: u32 = 0x19_6279;
pub const NAME_BUF: u32 = 0x19_03A4;
pub const TICKS: u32 = 0x46C;
pub const TICK: u32 = 0x19_0BE4;
/// The class file to start from (CLASSnn.CFG), none when empty.
pub const CLASS_FILE: u32 = 0x19_5C94;
pub const POINTS: u32 = 0x19_0D64;
/// Bit 2: the attribute cursor's background saved at 190DE8.
pub const SAVED: u32 = 0x19_0D66;
pub const ATTR_ROW: u32 = 0x19_0D6A;
pub const DONE: u32 = 0x19_0D6C;
pub const PAGE: u32 = 0x19_0D76;
pub const REPEAT: u32 = 0x19_0D86;
/// The pictures and buffers: the dagger's background (190DE4), the
/// cursor's background (190DE8), the dagger (190DEC), the cursor
/// (190DF0), the screen as loaded (190DF4), the reputations' bar
/// (190DF8), the specials' pages (190DFC, 190E00).
pub const DAGGER_BACK: u32 = 0x19_0DE4;
pub const CURSOR_BACK: u32 = 0x19_0DE8;
pub const DAGGER_PIC: u32 = 0x19_0DEC;
pub const CURSOR_PIC: u32 = 0x19_0DF0;
pub const BACKDROP: u32 = 0x19_0DF4;
pub const REP_PIC: u32 = 0x19_0DF8;
pub const SPECIALS2: u32 = 0x19_0DFC;
pub const SPECIALS: u32 = 0x19_0E00;
/// The table the frame's clicks go through.
pub const TABLE: u32 = 0x19_983C;
pub const MAIN_BUTTONS: u32 = 0x18_54F4;
pub const REP_BUTTONS: u32 = 0x18_565C;
pub const SPECIAL_BUTTONS: u32 = 0x18_56A4;
/// The attribute arrows: raise (185644, its handler at 18564C) and lower
/// (185650, at 185658).
pub const RAISE: u32 = 0x18_5644;
pub const LOWER: u32 = 0x18_5650;
pub const SKILL_NAMES: u32 = 0x17_CC27;
/// The help menu's entries and the message each opens.
pub const HELP: u32 = 0x18_082A;
pub const HELP_MESSAGES: u32 = 0x18_56C8;
/// The pictures' names: cust00i0 the screen, cust08i0 the dagger,
/// cust09i0 the cursor, cust03i0 the reputations' bar, cust01i0 /
/// cust02i0 the specials' pages.
pub const CUST00: u32 = 0x17_5429;
pub const CUST08: u32 = 0x17_5436;
pub const CUST09: u32 = 0x17_5443;
pub const CUST03: u32 = 0x17_5450;
pub const CUST01: u32 = 0x17_545D;
pub const CUST02: u32 = 0x17_546A;

/// What the custom screens need beyond custom.rs's hooks.
pub trait ClassHooks: CustomHooks + Sized {
    /// 69938: sound `sound` from `source` at `volume` (a button's click).
    fn play(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32);
    /// 8C566: open the text field on `buf`, at most `n` characters.
    fn field_open(&mut self, m: &mut Machine, buf: u32, n: u32);
    /// 8C5C9: a frame of the text field: nonzero once Enter ends it. None
    /// where it stops.
    fn field_frame(&mut self, m: &mut Machine) -> Option<u32>;
    /// A button's handler the port doesn't know, by address.
    fn handler(&mut self, m: &mut Machine, addr: u32);
}

fn sx16(v: u16) -> i32 {
    v as i16 as i32
}

fn class(m: &Machine) -> u32 {
    m.r32(CLASS)
}

/// None once the run has stopped: a fault here or inside a drawing hook's
/// own guard (custom.rs's drawing goes through the hooks).
fn ok(m: &Machine) -> Option<()> {
    if m.faulted() || m.stopped() {
        None
    } else {
        Some(())
    }
}

/// A0DD9 then 7CA85: the signed number `v` centred on x with a shadow.
fn number(m: &mut Machine, v: i32, x: i32, y: i32) -> Option<()> {
    crate::printf::itoa(m, v as u32, NAME_BUF, 10);
    crate::screen::text_centred_in(m, NAME_BUF, x, y, 0x91, 0x8D)
}

/// A table's button `i`: (x0, y0, x1, y1), signed.
fn rect(m: &Machine, table: u32, i: u32) -> (i32, i32, i32, i32) {
    let b = table.wrapping_add(i.wrapping_mul(0xC));
    (sx16(m.r16(b)), sx16(m.r16(b + 2)), sx16(m.r16(b + 4)), sx16(m.r16(b + 6)))
}

/// Is the mouse strictly inside the rectangle at `b` (x0, y0, x1, y1)?
fn inside(m: &Machine, b: u32) -> bool {
    let (x, y) = (sx16(m.r16(MOUSE_X)), sx16(m.r16(MOUSE_Y)));
    x > sx16(m.r16(b)) && x < sx16(m.r16(b + 4)) && y > sx16(m.r16(b + 2)) && y < sx16(m.r16(b + 6))
}

/// 53494: the main page: the screen as loaded, the dagger, the attribute
/// cursor (its background saved first, the last one put back) with the
/// points owed beside it, the name (`names`), the hit points per level,
/// the 12 skills' names and the 8 attributes.
pub fn main_page(m: &mut Machine, h: &mut impl ClassHooks, names: bool) -> Option<()> {
    h.hide_mouse(m);
    let (scr, back) = (m.r32(SCREEN), m.r32(BACKDROP));
    memcpy_at(m, scr, back, 0xFA00, CUSTOM_C, 0xEB, 4);
    ok(m)?;
    custom::draw_dagger(m, h);
    ok(m)?;
    let cur = m.r32(CURSOR_PIC);
    let w = m.r16(cur.wrapping_add(4)) as i32;
    let ht = m.r16(cur.wrapping_add(6)) as i32;
    ok(m)?;
    if m.r16(SAVED) & 2 != 0 {
        crate::screen::blit_stride(m, 0x2C, sx16(m.r16(ATTR_ROW)), w, ht, m.r32(CURSOR_BACK), 0)?;
        m.w8(SAVED, m.r8(SAVED) & 0xFD);
    }
    crate::screen::read_back(m, 0x2C, sx16(m.r16(ATTR_ROW)), w, ht, m.r32(CURSOR_BACK), 0)?;
    m.w8(SAVED, m.r8(SAVED) | 2);
    crate::screen::picture(m, 0x2C, sx16(m.r16(ATTR_ROW)), w, ht, cur.wrapping_add(0xC))?;
    let y = sx16((sx16(m.r16(ATTR_ROW)) + (ht >> 1) - 3) as u16);
    let x = sx16((((w + 1) >> 1) + 0x2B) as u16);
    number(m, sx16(m.r16(POINTS)), x, y)?;
    if names {
        crate::screen::text_in(m, class(m) + 0x1C, 0x6E, 5, 0x91, 0x8D)?;
    }
    number(m, m.r8(class(m) + 0x34) as i32, 0x11F, 0x37)?;
    m.w8(0x12_B508, 0x91);
    for i in 0..12u32 {
        let skill = m.r8(class(m) + 0x10 + i) as u32;
        ok(m)?;
        if skill < 0x23 {
            let name = m.r32(SKILL_NAMES + skill * 4);
            let (x0, y0, _, _) = rect(m, MAIN_BUTTONS, i + 2);
            crate::screen::text_in(m, name, sx16((x0 + 2) as u16), sx16((y0 + 1) as u16), 0x91, 0x8D)?;
        }
    }
    let (ax0, ay0, ax1, ay1) = rect(m, MAIN_BUTTONS, 0x12);
    let mid = (ax0 + ax1) >> 1;
    let down = ((ay1 + ay0) >> 1) - ay0 + 3;
    for i in 0..8u32 {
        let (_, y0, _, _) = rect(m, MAIN_BUTTONS, i + 0x12);
        let v = sx16(m.r16(class(m).wrapping_add(i * 2) + 0x3A));
        ok(m)?;
        number(m, v, sx16(mid as u16), sx16((y0 + down) as u16))?;
    }
    h.present(m);
    h.show_mouse(m);
    ok(m)
}

/// 537B6: the reputations page: the screen as loaded, the bar, each
/// social group's reputation as a column up (green, positive) or down
/// (red) from row 51h, 5 pixels a point, with its number; the points
/// left (the sum negated).
pub fn reputations(m: &mut Machine, h: &mut impl ClassHooks) -> Option<()> {
    h.hide_mouse(m);
    let (scr, back) = (m.r32(SCREEN), m.r32(BACKDROP));
    memcpy_at(m, scr, back, 0xFA00, CUSTOM_C, 0x11B, 4);
    ok(m)?;
    let p = m.r32(REP_PIC);
    let (w, ht) = (m.r16(p.wrapping_add(4)) as i32, m.r16(p.wrapping_add(6)) as i32);
    ok(m)?;
    crate::screen::blit(m, 0x27, 5, w, ht, p.wrapping_add(0xC))?;
    let width = sx16(m.r16(REP_BUTTONS + 4).wrapping_sub(m.r16(REP_BUTTONS)).wrapping_add(1));
    let mut sum: u16 = 0;
    for i in 0..5u32 {
        let a = m.r32(PLAYER).wrapping_add(i * 2) + 0x91;
        let v = m.r16(a);
        ok(m)?;
        let v5 = v.wrapping_mul(5);
        let x0 = sx16(m.r16(REP_BUTTONS + i * 0xC));
        if (v as i16) < 0 {
            m.w8(0x12_B508, 0xF6);
            crate::screen::fill(m, x0, 0x52, width as u32, sx16(v5.wrapping_neg()) as u32)?;
        } else if (v as i16) > 0 {
            m.w8(0x12_B508, 0xC5);
            crate::screen::fill(m, x0, sx16(0x51u16.wrapping_sub(v5)), width as u32, sx16(v5) as u32)?;
        }
        number(m, sx16(v), sx16((i * 0x21 + 0x3A) as u16), 0x95)?;
        sum = sum.wrapping_add(m.r16(a));
    }
    number(m, -sx16(sum), 0x69, 0xB3)?;
    h.present(m);
    h.show_mouse(m);
    ok(m)
}

/// 53A89 as 53B22 runs it: the class's name typed into `buf` (at most
/// `n`), the text field at (100, 5) after each redraw of the main page
/// (53494 without the name) until Enter.
pub fn name_entry(m: &mut Machine, h: &mut impl ClassHooks, buf: u32, n: u32) -> Option<()> {
    h.hide_mouse(m);
    m.w16(0x19_5F36, 100);
    m.w16(0x19_5F38, 5);
    h.field_open(m, buf, sx16(n as u16) as u32);
    ok(m)?;
    loop {
        main_page(m, h, false)?;
        let done = h.field_frame(m)? != 0;
        ok(m)?;
        h.flip(m, m.r32(SCREEN), 0x16C);
        if done {
            h.show_mouse(m);
            return ok(m);
        }
    }
}

/// 53DA9: the help menu: the topic chosen opens its message.
pub fn help(m: &mut Machine, h: &mut impl ClassHooks) -> Option<()> {
    let back = m.r32(BACKDROP);
    let c = custom::choose(m, h, HELP, back)?;
    let msg = sx16(m.r16(HELP_MESSAGES.wrapping_add((c as u32).wrapping_mul(2))));
    ok(m)?;
    h.message(m, msg as u32, 1);
    ok(m)
}

/// A button's handler, by its address in the tables.
pub fn handler(m: &mut Machine, h: &mut impl ClassHooks, addr: u32) -> Option<()> {
    const SKILLS: u32 = 0x5_3B51;
    const ATTRS: [u32; 8] = [0x5_3EFE, 0x5_3F1D, 0x5_3F3F, 0x5_3F61, 0x5_3F83, 0x5_3FA5, 0x5_3FC7, 0x5_3FE9];
    const GROUPS: [u32; 5] = [0x5_4352, 0x5_4371, 0x5_4393, 0x5_43B5, 0x5_43D7];
    match addr {
        0x5_39D2 => custom::accept(m, h),
        0x5_3B22 => {
            let buf = class(m) + 0x1C;
            name_entry(m, h, buf, 0xE)?;
        }
        a if (SKILLS..=SKILLS + 11 * 0x32).contains(&a) && (a - SKILLS) % 0x32 == 0 => {
            custom::pick_skill(m, h, (a - SKILLS) / 0x32)?;
        }
        0x5_3DA9 => help(m, h)?,
        0x5_3DE6 => custom::advantages_page(m),
        0x5_3E24 => custom::disadvantages_page(m),
        0x5_3E62 => custom::reputations_page(m),
        a if ATTRS.contains(&a) => {
            let i = ATTRS.iter().position(|&x| x == a).unwrap_or(0);
            custom::select_attribute(m, i as i32);
        }
        0x5_400B => custom::raise_attribute(m),
        0x5_4082 => custom::lower_attribute(m),
        a if GROUPS.contains(&a) => {
            let i = GROUPS.iter().position(|&x| x == a).unwrap_or(0);
            custom::set_reputation(m, i as i32);
        }
        0x5_43F9 => custom::close_reputations(m, h),
        0x5_4AAF => custom::main_page(m, h),
        0x5_4AE0 => custom::open_pick(m, h),
        0x5_50D6 => custom::remove_special(m, h),
        0x5_4F81 => custom::more_hit_points(m),
        0x5_4FC8 => custom::fewer_hit_points(m),
        _ => h.handler(m, addr),
    }
    ok(m)
}

/// The click sound, then the handler of the rectangle at `b`.
fn press(m: &mut Machine, h: &mut impl ClassHooks, handler_at: u32) -> Option<()> {
    let src = m.r32(0x19_5AA4);
    h.play(m, 0xCB, src, 100);
    ok(m)?;
    let a = m.r32(handler_at);
    handler(m, h, a)
}

/// The first button of the table at [19983C] (`n` of them) the mouse is
/// inside: its handler.
fn click(m: &mut Machine, h: &mut impl ClassHooks, n: i32) -> Option<()> {
    let mut i: i16 = 0;
    while (i as i32) < sx16(n as u16) {
        let b = m.r32(TABLE).wrapping_add((i as i32 * 0xC) as u32);
        if inside(m, b) {
            let b = m.r32(TABLE).wrapping_add((i as i32 * 0xC) as u32);
            return press(m, h, b + 8);
        }
        ok(m)?;
        i = i.wrapping_add(1);
    }
    Some(())
}

/// The pictures freed (A0024 at custom.c `line`).
fn free(m: &mut Machine, ptr: u32, line: u32) -> Option<()> {
    let p = m.r32(ptr);
    release(m, p, CUSTOM_C, line);
    ok(m)
}

/// 52DC3: the custom class's screens. The class record is reset (no
/// skills, 8 hit points per level, the specials' word 1400h, the eight
/// attributes 50), or taken from the class file named at 195C94; the
/// pictures loaded; then each frame: the input, the attribute arrows held
/// (on the main page), the click on the page's buttons (a fresh one on the
/// main page, the left button held on the others or again), the page
/// drawn, the advancement multiplier recomputed, the flip; until accepted
/// ([190D6C]). The pictures freed and their pointers cleared after.
pub fn run(m: &mut Machine, h: &mut impl ClassHooks) -> Option<()> {
    let c = class(m);
    memset_at(m, c + 0x10, 0xFFFF_FFFF, 0xC, CUSTOM_C, 0x58, 0xC);
    ok(m)?;
    m.w8(class(m) + 0x34, 8);
    m.w16(class(m) + 4, 0x1400);
    let a = class(m) + 0x3A;
    for i in 0..8u32 {
        m.w16(a.wrapping_add(i * 2), 0x32);
        ok(m)?;
    }
    for w in [POINTS, SAVED, DONE, 0x19_0D78, 0x19_0D7C] {
        m.w16(w, 0);
    }
    m.w8(0x19_0D7F, 0);
    m.w8(0x19_0D7E, 0);
    m.w8(0x14_7964, m.r8(0x14_7964) & 0xFE);
    m.w16(0x19_0D68, 0x73);
    custom::select_attribute(m, 0);
    m.w16(PAGE, 0);
    m.w16(0x19_0D84, 0xFFFF);
    m.w16(REPEAT, 0);
    m.w8(0x19_40D8, m.r8(0x19_40D8) | 1);
    if m.r8(CLASS_FILE) != 0 {
        let c = class(m);
        h.load_file(m, CLASS_FILE, c);
        ok(m)?;
    }
    let scr = m.r32(SCREEN);
    h.load_file(m, CUST00, scr);
    ok(m)?;
    let back = alloc(m, 0xFA00, CUSTOM_C, 0x69);
    m.w32(BACKDROP, back);
    ok(m)?;
    let scr = m.r32(SCREEN);
    memcpy_at(m, back, scr, 0xFA00, CUSTOM_C, 0x6A, 4);
    ok(m)?;
    let p = h.load_file(m, CUST08, 0);
    m.w32(DAGGER_PIC, p);
    ok(m)?;
    let p = alloc(m, 0x1590, CUSTOM_C, 0x6D);
    m.w32(DAGGER_BACK, p);
    ok(m)?;
    crate::screen::read_back(m, 0xDB, 0x2E, 0x28, 0x8A, p, 0)?;
    let cur = h.load_file(m, CUST09, 0);
    m.w32(CURSOR_PIC, cur);
    ok(m)?;
    let size = (m.r16(cur.wrapping_add(4)) as u32).wrapping_mul(m.r16(cur.wrapping_add(6)) as u32);
    ok(m)?;
    let p = alloc(m, size, CUSTOM_C, 0x71);
    m.w32(CURSOR_BACK, p);
    ok(m)?;
    for (at, name) in [(REP_PIC, CUST03), (SPECIALS, CUST01), (SPECIALS2, CUST02)] {
        let p = h.load_file(m, name, 0);
        m.w32(at, p);
        ok(m)?;
    }
    m.w32(TICK, m.r32(TICKS));
    while m.r16(DONE) == 0 {
        h.frame(m)?;
        ok(m)?;
        m.w8(HELD, m.r8(MOUSE_BUTTONS));
        h.mouse(m);
        ok(m)?;
        h.cursor(m, sx16(m.r16(MOUSE_X)), sx16(m.r16(MOUSE_Y)));
        if m.r8(MOUSE_BUTTONS) == 0 {
            m.w16(REPEAT, 0);
            m.w16(0x19_0D72, 0x10);
            m.w16(0x19_0D74, 0x10);
        } else if m.r16(PAGE) == 0 {
            if inside(m, LOWER) {
                press(m, h, LOWER + 8)?;
            }
            if inside(m, RAISE) {
                press(m, h, RAISE + 8)?;
            }
        }
        if m.r16(REPEAT) != 0 {
            m.w16(REPEAT, m.r16(REPEAT).wrapping_sub(1));
        }
        let page = m.r16(PAGE);
        let (table, n) = if page == 0 {
            (MAIN_BUTTONS, 0x1C)
        } else if sx16(page) == 1 {
            (REP_BUTTONS, 6)
        } else if page & 0x10 != 0 {
            (SPECIAL_BUTTONS, 1)
        } else {
            (SPECIAL_BUTTONS, 3)
        };
        m.w32(TABLE, table);
        if m.r8(0x19_6274) != 8 {
            let b = m.r8(MOUSE_BUTTONS);
            // a fresh click on the main page, else the left button held
            if (m.r16(PAGE) == 0 && b != 0 && b != m.r8(HELD)) || b & 1 != 0 {
                click(m, h, n)?;
            }
        }
        let page = m.r16(PAGE);
        if page == 0 {
            main_page(m, h, true)?;
        } else if sx16(page) == 1 {
            reputations(m, h)?;
        } else {
            custom::specials_page(m, h)?;
        }
        custom::difficulty(m)?;
        h.flip(m, m.r32(SCREEN), 0xCD);
        ok(m)?;
        if m.r32(TICK) != m.r32(TICKS) {
            m.w16(0x19_0D74, m.r16(0x19_0D74).wrapping_add(1));
            m.w32(TICK, m.r32(TICKS));
        }
    }
    m.w8(0x19_40D8, m.r8(0x19_40D8) & 0xFE);
    for (ptr, line) in [
        (DAGGER_BACK, 0xD9),
        (DAGGER_PIC, 0xDA),
        (CURSOR_BACK, 0xDB),
        (CURSOR_PIC, 0xDC),
        (BACKDROP, 0xDD),
        (REP_PIC, 0xDE),
        (SPECIALS2, 0xDF),
        (SPECIALS, 0xE0),
    ] {
        free(m, ptr, line)?;
    }
    memset_at(m, DAGGER_BACK, 0, 0x200, CUSTOM_C, 0xE2, 0x200);
    ok(m)
}
