//! sheet.c's buttons the character sheet's table reaches (and two more
//! the game calls by address): the name box 3BAD0, the inventory 3BB48,
//! the factions' list 3BC48 (with its walk 3BB8D), the spellbook 3BD06,
//! the skill lists 3BD44 / 3BD65 / 3BD89, the class's help 3C400, the
//! logbook 3C4A0, the empty button 3C522, an attribute's button
//! 3C53A, a trainer's offer 3C9C1 and TEXT.RSC's handle closed 3D3F0.

use crate::cstring;
use crate::heap;
use crate::machine::Machine;

/// The calls by address of these routines.
pub trait SheetHooks {
    /// The routine at `addr` with the register arguments (EAX, EDX, EBX);
    /// its EAX.
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

const SHEET_C: u32 = 0x17_0C67;
const PLAYER: u32 = 0x19_5BE0;
const MOUSE: u32 = 0x12_AC00;
const BUF: u32 = 0x19_03A4;
const LIST: u32 = 0x19_963C;
const COUNT: u32 = 0x19_5F36;
const SCREEN_FLAGS: u32 = 0x19_40D8;

fn ok(m: &Machine) -> Option<()> {
    if m.stopped() { None } else { Some(()) }
}

/// The work buffer: [195C44] + D6D8h.
fn work(m: &Machine) -> u32 {
    m.r32(0x19_5C44).wrapping_add(0xD6D8)
}

/// A button held: the mouse read (12B136) until [12AC00] is clear.
fn let_go(m: &mut Machine, h: &mut impl SheetHooks) -> Option<()> {
    while m.r8(MOUSE) != 0 {
        h.call(m, 0x12_B136, &[]);
        ok(m)?;
    }
    ok(m)
}

/// 3BAD0: the name box: "%s : " with the player's name ([17D1EA]) and a
/// field's room in the work buffer (sprintf, sheet.c E8h), the byte past
/// its end cleared, the text field on the player's name (8C566(player,
/// 17h)) and the box of kind 2 (3EC2A).
pub fn name_box(m: &mut Machine, h: &mut impl SheetHooks) -> Option<()> {
    let buf = work(m);
    heap::mc_site(m, SHEET_C, 0xE8);
    let name = m.r32(0x17_D1EA);
    crate::printf::sprintf_args(m, buf, 0x17_0C79, &[name])?;
    ok(m)?;
    let n = cstring::strlen(m, buf);
    ok(m)?;
    m.w8(n.wrapping_add(buf).wrapping_add(1), 0);
    ok(m)?;
    let p = m.r32(PLAYER);
    h.call(m, 0x8_C566, &[p, 0x17]);
    ok(m)?;
    h.call(m, 0x3_EC2A, &[buf, 2]);
    ok(m)
}

/// 3BB48: the inventory: the button let go, the sheet closed (3B436), the
/// inventory window (926AD(1, 0, 2)) and [1940D8] bit 20h.
pub fn inventory(m: &mut Machine, h: &mut impl SheetHooks) -> Option<()> {
    let_go(m, h)?;
    h.call(m, 0x3_B436, &[]);
    ok(m)?;
    h.call(m, 0x9_26AD, &[1, 0, 2]);
    ok(m)?;
    m.w8(SCREEN_FLAGS, m.r8(SCREEN_FLAGS) | 0x20);
    Some(())
}

/// 3BB8D(o): one of the factions' list's lines: an object of kind 0Ah
/// (its block at +47h): the faction of its +3 word (192EE, sign-extended)
/// with the rank's name ([[17CEF2 + (+2 & 1Fh)·4] + (+0)·4]) as " %s\x
/// FB\x80%s \xFC" into 1903A4 (sprintf, sheet.c FFh), added to the list
/// ([19963C], checked strcat, sheet.c 100h), [195F36] counting.
pub fn faction_line(m: &mut Machine, o: u32) {
    if m.r8(o) != 0xA {
        return;
    }
    let b = o.wrapping_add(0x47);
    let id = m.r16(b.wrapping_add(3)) as i16 as i32 as u32;
    if m.faulted() {
        return;
    }
    let rec = crate::faction::find(m, id);
    if m.faulted() {
        return;
    }
    heap::mc_site(m, SHEET_C, 0xFF);
    let row = ((m.r8(b.wrapping_add(2)) & 0x1F) as u32).wrapping_mul(4);
    let rank = (m.r8(b) as u32).wrapping_mul(4);
    let name = m.r32(m.r32(row.wrapping_add(0x17_CEF2)).wrapping_add(rank));
    if m.faulted() {
        return;
    }
    if crate::printf::sprintf_args(m, BUF, 0x17_0CA7, &[rec.wrapping_add(3), name]).is_none() || m.faulted() {
        return;
    }
    let list = m.r32(LIST);
    cstring::strcat_at(m, list, BUF, SHEET_C, 0x100, 4);
    if m.faulted() {
        return;
    }
    m.w16(COUNT, m.r16(COUNT).wrapping_add(1));
}

/// 3BC48: the factions' list: [195F36] 0, the list in the work buffer
/// ([19963C]) begun with the heading ([182682], sprintf, sheet.c 108h),
/// a line for each faction object among the player's (8E3F7 under
/// [195AA0]'s first child, 3BB8D). None: message 13h (3F09F(13h, 1));
/// else the last byte cleared and the list in a box of kind 1 (3EC2A),
/// the box's width [178A08] FAh while it shows, 136h after.
pub fn factions(m: &mut Machine, h: &mut impl SheetHooks) -> Option<()> {
    m.w16(COUNT, 0);
    let list = work(m);
    m.w32(LIST, list);
    heap::mc_site(m, SHEET_C, 0x108);
    let head = m.r32(0x18_2682);
    crate::printf::sprintf_args(m, list, 0x17_0CB1, &[head])?;
    ok(m)?;
    let first = m.r32(m.r32(0x19_5AA0).wrapping_add(0x3F));
    ok(m)?;
    crate::object::post_order(m, first, &mut |m, o| {
        faction_line(m, o);
        0
    });
    ok(m)?;
    if m.r16(COUNT) == 0 {
        h.call(m, 0x3_F09F, &[0x13, 1]);
        return ok(m);
    }
    m.w16(0x17_8A08, 0xFA);
    let list = m.r32(LIST);
    let n = cstring::strlen(m, list);
    ok(m)?;
    m.w8(n.wrapping_add(list).wrapping_sub(1), 0);
    ok(m)?;
    h.call(m, 0x3_EC2A, &[list, 1]);
    ok(m)?;
    m.w16(0x17_8A08, 0x136);
    Some(())
}

/// 3BD06: the spellbook: the button let go, the sheet closed (3B436),
/// the spellbook (417C8(1)) and [1940D8] bit 20h.
pub fn spellbook(m: &mut Machine, h: &mut impl SheetHooks) -> Option<()> {
    let_go(m, h)?;
    h.call(m, 0x3_B436, &[]);
    ok(m)?;
    h.call(m, 0x4_17C8, &[1]);
    ok(m)?;
    m.w8(SCREEN_FLAGS, m.r8(SCREEN_FLAGS) | 0x20);
    Some(())
}

/// 3BD44: the primary skills' list (3BDB0(0, 0)).
pub fn primary_skills(m: &mut Machine, h: &mut impl SheetHooks) {
    h.call(m, 0x3_BDB0, &[0, 0]);
}

/// 3BD65: the major skills' list (3BDB0(3, 0)).
pub fn major_skills(m: &mut Machine, h: &mut impl SheetHooks) {
    h.call(m, 0x3_BDB0, &[3, 0]);
}

/// 3BD89: the minor skills' list (3BDB0(6, 1)).
pub fn minor_skills(m: &mut Machine, h: &mut impl SheetHooks) {
    h.call(m, 0x3_BDB0, &[6, 1]);
}

/// 3C400: the class's help: its text (55748) in a box of kind 1 (3EC2A)
/// when not empty, the button let go before and after, the sheet's
/// picture [195BE8] freed (A0024, sheet.c 1ACh; unless 0 or 97979797h)
/// and marked, 255B7, and info00i0.img loaded again (6CB53). The free
/// goes by address (heap::release in the Engine).
pub fn class_help(m: &mut Machine, h: &mut impl SheetHooks) -> Option<()> {
    let text = h.call(m, 0x5_5748, &[]);
    ok(m)?;
    let_go(m, h)?;
    if m.r8(text) != 0 {
        ok(m)?;
        h.call(m, 0x3_EC2A, &[text, 1]);
        ok(m)?;
    }
    ok(m)?;
    let_go(m, h)?;
    let pic = m.r32(0x19_5BE8);
    if pic != 0 && pic != 0x9797_9797 {
        h.call(m, 0xA_0024, &[pic, SHEET_C, 0x1AC]);
        ok(m)?;
        m.w32(0x19_5BE8, 0x9797_9797);
    }
    h.call(m, 0x2_55B7, &[]);
    ok(m)?;
    let p = h.call(m, 0x6_CB53, &[0x17_0C40, 0]);
    ok(m)?;
    m.w32(0x19_5BE8, p);
    Some(())
}

/// 3C4A0: the logbook: the button let go, the sheet closed (3B436), the
/// logbook (6A683(1)) and [1940D8] bit 20h.
pub fn logbook(m: &mut Machine, h: &mut impl SheetHooks) -> Option<()> {
    let_go(m, h)?;
    h.call(m, 0x3_B436, &[]);
    ok(m)?;
    h.call(m, 0x6_A683, &[1]);
    ok(m)?;
    m.w8(SCREEN_FLAGS, m.r8(SCREEN_FLAGS) | 0x20);
    Some(())
}

/// 3C522: an empty button (the sheet's table reaches it; nothing done).
pub fn nothing() {}

/// 3C53A(button): an attribute's button: [19626C] its message (button -
/// 0Dh); the message shown (3F09F(the byte, 1)) unless the sheet's
/// points are being spent ([1940D9] bit 4) and the right button is not
/// down or held ([12AC00] bit 2, [196279] bit 2); then its points' picture
/// (3C5A4).
pub fn attribute(m: &mut Machine, h: &mut impl SheetHooks, button: u32) {
    m.w8(0x19_626C, (button as u8).wrapping_sub(0xD));
    let spending = m.r8(0x19_40D9) & 4 != 0;
    let quiet = spending && (m.r8(MOUSE) & 2 == 0 || m.r8(0x19_6279) & 2 != 0);
    if !quiet {
        // (AH cleared first: cwde widens a zero-extended byte)
        let id = m.r8(0x19_626C) as u32;
        h.call(m, 0x3_F09F, &[id, 1]);
        if m.stopped() {
            return;
        }
    }
    h.call(m, 0x3_C5A4, &[button]);
}

/// 3C9C1(table): a trainer's offer: within 2D0h minutes of the last
/// training (the clock [195BF4] less the player's +209h, unsigned) message
/// FB7h (3F09F(FB7h, 1)); else the table [190DE4], [190C34] 4D2h, the
/// mode 17h ([196274], [196272] 1), the price [195D30] the player's level
/// (+81h) · 100 (· 4 outside a guild, [1A4A14] 0) and 7DDC9(8).
pub fn trainer(m: &mut Machine, h: &mut impl SheetHooks, table: u32) {
    let p = m.r32(PLAYER);
    let since = m.r32(0x19_5BF4).wrapping_sub(m.r32(p.wrapping_add(0x209)));
    if m.faulted() {
        return;
    }
    if since < 0x2D0 {
        h.call(m, 0x3_F09F, &[0xFB7, 1]);
        return;
    }
    m.w32(0x19_0DE4, table);
    m.w32(0x19_0C34, 0x4D2);
    m.w8(0x19_6274, 0x17);
    m.w8(0x19_6272, 1);
    let lv = m.r8(m.r32(PLAYER).wrapping_add(0x81)) as u32;
    if m.faulted() {
        return;
    }
    m.w32(0x19_5D30, lv.wrapping_mul(0x64));
    if m.r32(0x1A_4A14) == 0 {
        m.w32(0x19_5D30, m.r32(0x19_5D30) << 2);
    }
    h.call(m, 0x7_DDC9, &[8]);
}

/// 3D3F0: TEXT.RSC's handle ([195D6C]) closed (9DEA7).
pub fn close_text(m: &mut Machine, h: &mut impl SheetHooks) {
    let f = m.r32(0x19_5D6C);
    h.call(m, 0x9_DEA7, &[f]);
}
