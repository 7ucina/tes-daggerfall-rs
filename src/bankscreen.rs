//! The bank's screen (bank.c 6B6BB and its drawing 6BA50 / 6C55B /
//! 6C692): the screen as the bank found it, the background, then by page
//! the account's figures, or the houses' or ships' rows and the selected
//! offer's 3D view (a hook); a key closes the bank and a click strictly
//! inside one of the page's buttons sounds and runs its handler (hooks).
//! The money rules behind the buttons are bank.rs's.
use crate::bank::{ACCOUNT, HOUSE_OFFERS, HOUSES, FIRST_ROW, PAGE, ROW, SHIP_OFFERS, SHIPS};
use crate::cstring::memcpy_at;
use crate::heap::mc_site;
use crate::machine::Machine;
use crate::printf::{itoa, sprintf_args};
use crate::screen::{self, text_in};
use crate::text::TextHooks;

/// The bank screen's hooks: opening and closing it, the sound and the
/// buttons, the 3D view of the house or ship on offer; the text expander
/// (the loan's due date) runs for real through `TextHooks`.
pub trait BankScreenHooks: TextHooks {
    /// 6B376: open the bank (`forced` 0: only if it is already up); 1
    /// while it is open.
    fn open(&mut self, m: &mut Machine, forced: u32) -> u32;
    /// 6B510: a key closes the bank.
    fn close(&mut self, m: &mut Machine);
    /// 69938: a sound.
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32);
    /// A button's handler, called with its number.
    fn button(&mut self, m: &mut Machine, handler: u32, n: u32);
    /// 6C29B(count, records): the 3D view of the selected offer (XnGine's
    /// model renderer).
    fn view(&mut self, m: &mut Machine, count: u32, records: u32);
}

/// The background and the page's picture (picture records), the arrows'
/// pictures (9 x 14h up, 9 x 10h down at +240h), the screen as it was
/// when the bank opened.
pub const BACKGROUND: u32 = 0x19_5BE8;
pub const PAGE_PIC: u32 = 0x19_5B5C;
pub const ARROWS_ON: u32 = 0x1A_41E8;
pub const ARROWS_OFF: u32 = 0x1A_4140;
pub const SAVED: u32 = 0x1A_4144;
/// The numbers' buffer (A0DD9), the line buffer (house rows), the due
/// date's text (4633F of 175CCB with [195BF4] the date).
const NUMBER: u32 = 0x19_0FE4;
const ROW_TEXT: u32 = 0x19_03A4;
const DUE_TEXT: u32 = 0x19_0B44;
const DUE_FMT: u32 = 0x17_5CCB;
const PRICE_FMT: u32 = 0x17_5CEF;
const DATE: u32 = 0x19_5BF4;
pub const BUTTONS: u32 = 0x18_6E24;
const SOUND_SOURCE: u32 = 0x19_5AA4;
const BANK_C: u32 = 0x17_5CC4;

/// 144F68 of a picture record (x, y, width, height words; the bytes
/// from +0Ch), the words zero-extended.
fn record_blit(m: &mut Machine, pic: u32) -> Option<()> {
    let w = |m: &Machine, at: u32| m.r16(pic.wrapping_add(at)) as i32;
    let (x, y, ww, hh) = (w(m, 0), w(m, 2), w(m, 4), w(m, 6));
    screen::blit(m, x, y, ww, hh, pic.wrapping_add(0xC))
}

/// 6C55B: eleven house rows from [1A413C] (the end re-read each row),
/// each its price (sprintf 175CEF of +8 of its offer) at (34h, 7 a row
/// from 26h) in F6h when selected, else 92h; then the up arrow lit while
/// rows are hidden above, the down arrow while the offers run past the
/// page.
pub fn house_rows(m: &mut Machine) -> Option<()> {
    let mut i = m.r32(FIRST_ROW);
    while (i as i32) < (m.r32(FIRST_ROW) as i32).wrapping_add(0xB) {
        let colour = if m.r8(ROW) as u32 == i { 0xF6 } else { 0x92 };
        mc_site(m, BANK_C, 0x23D);
        let price = m.r32(HOUSE_OFFERS.wrapping_add(8).wrapping_add(i.wrapping_mul(0x14)));
        sprintf_args(m, ROW_TEXT, PRICE_FMT, &[price])?;
        let y = (i as u16).wrapping_sub(m.r16(FIRST_ROW)).wrapping_mul(7).wrapping_add(0x26);
        text_in(m, ROW_TEXT, 0x34, y as i16 as i32, colour, 0x9C)?;
        i = i.wrapping_add(1);
    }
    let up = if m.r32(FIRST_ROW) == 0 { m.r32(ARROWS_OFF) } else { m.r32(ARROWS_ON) };
    screen::picture(m, 0x99, 0x26, 9, 0x14, up)?;
    let lit = (m.r32(FIRST_ROW).wrapping_add(0xB) as i32) < m.r8(HOUSES) as i32;
    let down = if lit { m.r32(ARROWS_ON) } else { m.r32(ARROWS_OFF) };
    screen::picture(m, 0x99, 0x66, 9, 0x10, down.wrapping_add(0x240))
}

/// 6C692: a row per ship on offer, its price (+46h) at (34h, 7 a row from
/// 26h), F6h when selected, else 92h.
pub fn ship_rows(m: &mut Machine) -> Option<()> {
    let mut i = 0u32;
    while (m.r8(SHIPS) as i32) > i as i32 {
        let colour = if m.r8(ROW) as u32 == i { 0xF6 } else { 0x92 };
        let price = m.r32(SHIP_OFFERS.wrapping_add(0x46).wrapping_add(i.wrapping_mul(0x4A)));
        itoa(m, price, NUMBER, 10);
        let y = i.wrapping_mul(7).wrapping_add(0x26) as i16 as i32;
        text_in(m, NUMBER, 0x34, y, colour, 0x9C)?;
        i = i.wrapping_add(1);
    }
    Some(())
}

/// 6BA50: the screen as the bank found it (A1023 of [1A4144]), the
/// background record; then by page - the account: the balance (C5h,
/// 13h), the wealth (7F349: CBh, 1Dh) and, with a loan, what is owed
/// (8Fh, 27h) and its due date (4633F of 175CCB with [195BF4] the due
/// time meanwhile: 77h, 31h), all 91h on 9Ch; the houses or the ships:
/// the page's picture, the rows and the selected offer's 3D view (a
/// house: the byte at its offer's block and the dword at +5; a ship: 1
/// and its record).
pub fn draw(m: &mut Machine, h: &mut impl BankScreenHooks) -> Option<()> {
    let pic = m.r32(BACKGROUND);
    let (scr, saved) = (m.r32(screen::SCREEN), m.r32(SAVED));
    memcpy_at(m, scr, saved, 0xFA00, BANK_C, 0xD8, 4);
    if m.stopped() {
        return None;
    }
    record_blit(m, pic)?;
    match m.r8(PAGE) {
        0 => {
            let acct = m.r32(ACCOUNT);
            itoa(m, m.r32(acct), NUMBER, 10);
            text_in(m, NUMBER, 0xC5, 0x13, 0x91, 0x9C)?;
            let w = crate::money::wealth(m);
            itoa(m, w, NUMBER, 10);
            text_in(m, NUMBER, 0xCB, 0x1D, 0x91, 0x9C)?;
            let acct = m.r32(ACCOUNT);
            if m.r32(acct.wrapping_add(8)) != 0 {
                itoa(m, m.r32(acct.wrapping_add(4)), NUMBER, 10);
                text_in(m, NUMBER, 0x8F, 0x27, 0x91, 0x9C)?;
                let date = m.r32(DATE);
                let due = m.r32(m.r32(ACCOUNT).wrapping_add(8));
                m.w32(DATE, due);
                crate::text::expand(m, h, DUE_FMT, DUE_TEXT)?;
                text_in(m, DUE_TEXT, 0x77, 0x31, 0x91, 0x9C)?;
                m.w32(DATE, date);
            }
        }
        1 => {
            record_blit(m, m.r32(PAGE_PIC))?;
            house_rows(m)?;
            let offer = m.r32(HOUSE_OFFERS + m.r8(ROW) as u32 * 0x14);
            let (count, records) = (m.r8(offer) as u32, m.r32(offer.wrapping_add(5)));
            if m.stopped() {
                return None;
            }
            h.view(m, count, records);
        }
        2 => {
            record_blit(m, m.r32(PAGE_PIC))?;
            ship_rows(m)?;
            let records = SHIP_OFFERS + m.r8(ROW) as u32 * 0x4A;
            h.view(m, 1, records);
        }
        _ => {}
    }
    Some(())
}

/// 6B6BB: the bank's frame: when open, the screen drawn; a key closes
/// it; with a button held (and [196279] clear) each of the page's
/// buttons (the account's 0..Bh, the houses' Bh..10h, the ships'
/// 10h..13h at 186E24) the mouse is strictly inside sounds CBh and runs
/// its handler. Another page leaves the range in stale locals (not
/// modelled: no button).
pub fn frame(m: &mut Machine, h: &mut impl BankScreenHooks) -> Option<()> {
    if h.open(m, 0) == 0 {
        return Some(());
    }
    draw(m, h)?;
    if m.r8(0x14_2309) != 0 {
        h.close(m);
    }
    if m.r8(0x12_AC00) == 0 || m.r8(0x19_6279) != 0 {
        return Some(());
    }
    let (lo, hi) = match m.r8(PAGE) {
        0 => (0, 0xB),
        1 => (0xB, 0x10),
        2 => (0x10, 0x13),
        _ => return Some(()),
    };
    for i in lo..hi {
        let b = BUTTONS + i * 0xC;
        let (x, y) = (m.r16(0x12_AC04) as i16, m.r16(0x12_AC06) as i16);
        let w = |m: &Machine, at: u32| m.r16(b + at) as i16;
        if x > w(m, 0) && x < w(m, 4) && y > w(m, 2) && y < w(m, 6) {
            let source = m.r32(SOUND_SOURCE);
            h.sound(m, 0xCB, source, 100);
            let handler = m.r32(b + 8);
            h.button(m, handler, i);
        }
    }
    Some(())
}

/// What the bank's opening and closing reach by address: 12B136 (the
/// mouse read, while its buttons are down), 6CB53 (a file loaded: its
/// name and 0; the block returned), 8E3F7 (the world walked with 6B7EE,
/// the knightly targets listed), 6B987 (the ships offered, bank.rs), and
/// the spin 6B51E on the key [142309], standing for the keyboard
/// interrupt letting it go.
pub trait BankOpenHooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

const MODE: u32 = 0x19_6274;
const PREV_MODE: u32 = 0x19_626F;
const SHOWN: u32 = 0x19_6272;
const PAUSED: u32 = 0x18_7CA8;
const MOUSE: u32 = 0x12_AC00;
const KEY: u32 = 0x14_2309;
const FREED: u32 = 0x9797_9797;
/// The spin on the key 6B510 waits out.
pub const SPIN_CLOSE: u32 = 0x6_B51E;
/// The knightly targets 6B7EE lists (14h each, [1A41F3] of them): the
/// object (+0) whose record's +34h 6CB02 puts back from +10h.
const TARGETS: u32 = 0x1A_3FAC;
const TARGET_COUNT: u32 = 0x1A_41F3;

/// 6B376: 1 at once while a box is up over the bank ([19626F] 0Fh under
/// mode 8). With `forced` (a dword) set it opens: once the mouse's
/// buttons are let go, [1A41E4] 0, BANK00I0, BANK01I0, BANK01I1 and
/// BANK01I2.IMG loaded, the view at (33h, 2Dh) D8h x 48h (12A2D0), shown
/// 1, mode 0Fh, not paused, the page, the offers' counts and the first
/// row cleared, [1A41E0] 5DCh, the screen saved into a new block, the
/// region's record ([195A04] + 47h + 0Dh x region) noted, the targets
/// listed (8E3F7 with 6B7EE) and the ships offered (6B987). Then whether
/// the mode is 0Fh.
pub fn open(m: &mut Machine, h: &mut impl BankOpenHooks, forced: u32) -> Option<u32> {
    if m.r8(MODE) == 8 && m.r8(PREV_MODE) == 0xF {
        return Some(1);
    }
    if forced != 0 {
        while m.r8(MOUSE) != 0 {
            h.call(m, 0x12_B136, &[]);
        }
        m.w32(0x1A_41E4, 0);
        for (name, at) in [(0x17_5C90, BACKGROUND), (0x17_5C9D, PAGE_PIC), (0x17_5CAA, ARROWS_ON), (0x17_5CB7, ARROWS_OFF)] {
            let p = h.call(m, 0x6_CB53, &[name, 0]);
            m.w32(at, p);
        }
        crate::xninit::set_view(m, 0x33, 0x2D, 0xD8, 0x48);
        m.w8(SHOWN, 1);
        m.w8(MODE, 0xF);
        m.w8(PAUSED, 0);
        for a in [0x1A_41F2, 0x1A_41F1, 0x1A_41F0, 0x1A_41F3] {
            m.w8(a, 0);
        }
        m.w32(0x1A_413C, 0);
        m.w32(0x1A_41E0, 0x5DC);
        let saved = crate::heap::alloc(m, 0xFA00, BANK_C, 0x59);
        m.w32(SAVED, saved);
        memcpy_at(m, m.r32(SAVED), m.r32(screen::SCREEN), 0xFA00, BANK_C, 0x5A, 4);
        if m.faulted() {
            return None;
        }
        let region = m.r8(0x19_6268) as u32;
        m.w32(0x1A_41EC, m.r32(0x19_5A04).wrapping_add(0x47).wrapping_add(region * 0xD));
        let world = m.r32(0x19_5AC4);
        h.call(m, 0x8_E3F7, &[world, 0x6_B7EE]);
        h.call(m, 0x6_B987, &[]);
    }
    Some((m.r8(MODE) == 0xF) as u32)
}

/// 6CB02: each listed target's object (+0, at its +5) gets its record's
/// +34h back from the list's +10h.
pub fn restore_targets(m: &mut Machine) {
    for i in 0..m.r8(TARGET_COUNT) as u32 {
        let e = TARGETS + i * 0x14;
        let o = m.r32(m.r32(e).wrapping_add(5));
        m.w32(o.wrapping_add(0x34), m.r32(e + 0x10));
    }
}

/// 6B510: once the key [142309] is let go, the view back to (A0h, 64h)
/// A0h x 64h with [195BF8] bit 0 (the large view) or (A0h, 4Dh) A0h x 4Dh,
/// the saved screen and the four pictures freed (lines 6Eh..72h), the
/// numbers' buffer cleared (800h), the targets put back (6CB02), mode 0,
/// shown 0, paused.
pub fn close(m: &mut Machine, h: &mut impl BankOpenHooks) -> Option<()> {
    if m.r8(KEY) != 0 {
        h.call(m, SPIN_CLOSE, &[]);
        if m.r8(KEY) != 0 {
            return None;
        }
    }
    let large = m.r16(m.r32(0x19_5BF8)) & 1 != 0;
    let (x, y) = if large { (0xA0, 0x64) } else { (0xA0, 0x4D) };
    crate::xninit::set_view(m, x, y, x, y);
    for (at, line) in [(SAVED, 0x6E), (BACKGROUND, 0x6F), (PAGE_PIC, 0x70), (ARROWS_ON, 0x71), (ARROWS_OFF, 0x72)] {
        let p = m.r32(at);
        if p != 0 && p != FREED {
            crate::heap::release(m, p, BANK_C, line);
            m.w32(at, FREED);
        }
    }
    crate::cstring::memset_at(m, NUMBER, 0, 0x800, BANK_C, 0x74, 0x800);
    if m.faulted() {
        return None;
    }
    restore_targets(m);
    m.w8(MODE, 0);
    m.w8(SHOWN, 0);
    m.w8(PAUSED, 1);
    if m.faulted() { None } else { Some(()) }
}
