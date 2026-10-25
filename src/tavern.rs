//! Taverns (tavern.c): the tavern screen (mode 14h, picture tvrn00i0.img)
//! with its four buttons (179E24h: x0, y0, x1, y1 words and a handler,
//! 0Ch each) - a room, back to talk, food and drink, leave - and the room
//! a tavern rents out. The building record of the tavern ([195AF0], set
//! from [195A9C] on opening) keeps the rent: flag 2 at +0Fh, its end
//! (minutes) at +2, the bed's marker index at +7.
//!
//! A room costs 7 gold a day, a day less when the stay takes in Heart's
//! Day (day 46 of the year), free to a knight of the order here (71331);
//! the price is haggled (9784E/97A85, trade.rs) and paid on the next
//! frame unless refused. Food and drink (the menu 1840A0h, prices 1841D8h)
//! is refused within 240 minutes of the last meal, half price on holiday
//! 25h (at least 1), free on holiday 1; it restores twice its price in
//! fatigue, to the most.
//!
//! The rest of tavern.c (1F6E2..1FBF5: rented rooms' keys stashed and
//! restored across areas) has no caller, nor has people.c's 41455 or
//! trade.c's haggling screen 684E9 (the only routine setting screen
//! mode 0Dh, so 685EC's body never runs): none is ported.
//!
//! Everything unported goes to `BuildingHooks::call` by address.

use crate::building::{self, BuildingHooks};
use crate::calendar::holiday_today;
use crate::guildsvc::brotherhood_here;
use crate::heap;
use crate::machine::Machine;
use crate::objcode;
use crate::trade::{self, TradeHooks};

const SCREEN: u32 = 0x19_6274;
const SCREEN_WAS: u32 = 0x19_626F;
const SCREEN_UP: u32 = 0x19_6272;
/// 0: the screen; 1: a room asked for (the day count is in); 2: haggled,
/// to pay.
pub const STATE: u32 = 0x19_0D23;
const PICTURE: u32 = 0x19_6AC0;
/// The tavern's building record.
pub const ROOM: u32 = 0x19_5AF0;
const HERE: u32 = 0x19_5A9C;
const CLOCK: u32 = 0x19_5BF4;
const PLAYER: u32 = 0x19_5BE0;
const CAMERA: u32 = 0x19_5AA4;
/// The number typed in (8C4E4).
const TYPED: u32 = 0x19_5B8C;
const DAYS: u32 = 0x19_0D64;
const OFFERED: u32 = 0x19_5D30;
const ANSWER: u32 = 0x19_6271;
const MENU: u32 = 0x19_40D4;
const CLICKED: u32 = 0x12_AC00;
const MOUSE_X: u32 = 0x12_AC04;
const MOUSE_Y: u32 = 0x12_AC06;
const HELD: u32 = 0x19_6279;
const REGION: u32 = 0x19_6268;
const BUTTONS: u32 = 0x17_9E24;
const PRICES: u32 = 0x18_41D8;
const TAVERN_C: u32 = 0x17_0569;
const FREED: u32 = 0x9797_9797;
/// The original waits on the mouse or a key for ever; the port gives up.
const WAIT: u32 = 10_000;

/// The original spins at 1F107 until the key byte [142309] clears, and at
/// 1F1AA until [142324] does - the keyboard interrupt's work. With the key
/// still down a hook call at the spinning address stands for the interrupt
/// letting it go (harness: a code hook there clears the byte and logs the
/// address); if the hook leaves it down the original spins for ever.
pub const KEY_LEAVE: u32 = 0x1_F107;
pub const KEY_ROOM: u32 = 0x1_F1AA;

fn key_released(m: &mut Machine, h: &mut impl BuildingHooks, at: u32, key: u32) -> bool {
    if m.r8(key) != 0 {
        h.call(m, at, &[]);
    }
    m.r8(key) == 0
}

struct Msg<'a, H: BuildingHooks>(&'a mut H);

impl<H: BuildingHooks> TradeHooks for Msg<'_, H> {
    fn message(&mut self, m: &mut Machine, n: u32, k: u32) {
        self.0.call(m, 0x3_F09F, &[n, k]);
    }
}

/// Wait for the mouse button's release (12B136 polls it).
fn release_mouse(m: &mut Machine, h: &mut impl BuildingHooks) -> Option<()> {
    let mut n = 0;
    while m.r8(CLICKED) != 0 {
        n += 1;
        if n > WAIT {
            return None;
        }
        h.call(m, 0x12_B136, &[]);
    }
    Some(())
}

/// 1EE84: is the tavern screen up? With `first` (its low word), it is
/// put up: the mouse released, the picture loaded, the screen noted and
/// the tavern's record taken from [195A9C]. Already up (mode 8 over 14h)
/// counts.
pub fn open(m: &mut Machine, h: &mut impl BuildingHooks, first: u32) -> Option<u32> {
    if m.r8(SCREEN_WAS) == 0x14 && m.r8(SCREEN) == 8 {
        return Some(1);
    }
    if first & 0xFFFF != 0 {
        release_mouse(m, h)?;
        m.w8(STATE, 0);
        let p = h.call(m, 0x6_CB53, &[0x17_055C, 0]);
        m.w32(PICTURE, p);
        m.w8(SCREEN, 0x14);
        m.w8(SCREEN_UP, 1);
        let here = m.r32(HERE);
        m.w32(ROOM, here);
    }
    Some((m.r8(SCREEN) == 0x14) as u32)
}

/// 1F0C5: leave the screen: the mouse and the key 12h released, the
/// picture freed.
pub fn close(m: &mut Machine, h: &mut impl BuildingHooks) -> Option<()> {
    m.w8(HELD, 0);
    m.w8(CLICKED, 0);
    h.call(m, 0x12_B136, &[]);
    release_mouse(m, h)?;
    let mut n = 0;
    while h.call(m, 0x4_2F0F, &[0x12]) != 0 {
        n += 1;
        if n > WAIT {
            return None;
        }
    }
    if !key_released(m, h, KEY_LEAVE, 0x14_2309) {
        return None;
    }
    m.w8(SCREEN, 0);
    let p = m.r32(PICTURE);
    if p != 0 && p != FREED {
        heap::release(m, p, TAVERN_C, 0x75);
        m.w32(PICTURE, FREED);
    }
    m.w8(SCREEN_UP, 0);
    Some(())
}

/// 1F5FD: is the room rented (flag 2, its end still to come)?
pub fn rented(m: &Machine) -> u32 {
    let r = m.r32(ROOM);
    (m.r8(r + 0xF) & 2 != 0 && m.r32(r + 2) > m.r32(CLOCK)) as u32
}

/// 1F653: the days of the rent left, rounded up.
pub fn days_left(m: &Machine) -> u32 {
    let r = m.r32(ROOM);
    if m.r8(r + 0xF) & 2 == 0 || rented(m) == 0 {
        return 0;
    }
    m.r32(r + 2).wrapping_sub(m.r32(CLOCK)).wrapping_add(0x59F) / 0x5A0
}

/// 1F6BB: the rent runs `minutes` longer.
pub fn extend(m: &mut Machine, minutes: u32) {
    let r = m.r32(ROOM);
    m.w32(r + 2, m.r32(r + 2).wrapping_add(minutes));
}

/// The area's objects ([+43h] of the camera, its first child).
fn area(m: &Machine) -> u32 {
    let cam = m.r32(CAMERA);
    m.r32(m.r32(cam + 0x43).wrapping_add(0x3F))
}

/// 1F592: rent a room for `minutes`: one of the area's beds (markers of
/// kind 2) picked at random (9A139), its index kept at +7. None free,
/// nothing.
pub fn book(m: &mut Machine, minutes: u32) {
    let root = area(m);
    let f = objcode::random(m, root, 2);
    if f != 0 {
        let r = m.r32(ROOM);
        m.w32(r + 2, m.r32(CLOCK).wrapping_add(minutes));
        m.w8(r + 0xF, m.r8(r + 0xF) & 0xF8);
        m.w8(r + 0xF, m.r8(r + 0xF) | 2);
        m.w8(r + 7, m.r8(f + 0x17));
    }
}

/// 1F525: go to the room's bed (marker +7 of kind 2, 9A0A0): the camera
/// put at its position.
pub fn use_room(m: &mut Machine) {
    let idx = m.r8(m.r32(ROOM) + 7) as u32;
    let root = area(m);
    let f = objcode::nth(m, root, 2, idx);
    if f != 0 {
        let cam = m.r32(CAMERA);
        for k in [7, 0xB, 0xF] {
            m.w32(cam + k, m.r32(f + k));
        }
    }
}

/// The rent granted: lengthened if running, else a room booked.
fn grant(m: &mut Machine) {
    let minutes = (m.r16(DAYS) as i16 as i32).wrapping_mul(0x5A0) as u32;
    if rented(m) != 0 {
        extend(m, minutes);
    } else {
        book(m, minutes);
    }
}

/// 1F15D: the room button: the number entry for the days (8C4E4) and
/// message 13ECh (rented: how many more) or 13EEh; the original then waits
/// for [142324] to clear (KEY_ROOM).
pub fn room_button(m: &mut Machine, h: &mut impl BuildingHooks) -> Option<()> {
    h.call(m, 0x14_2790, &[]);
    h.call(m, 0x8_C4E4, &[1]);
    m.w8(STATE, 1);
    let id = if rented(m) != 0 { 0x13EC } else { 0x13EE };
    h.call(m, 0x3_F09F, &[id, 2]);
    if !key_released(m, h, KEY_ROOM, 0x14_2324) {
        return None;
    }
    h.call(m, 0x14_2790, &[]);
    Some(())
}

/// 1F1C2: the days typed in: over 350 with those left, message 10h; none,
/// nothing; else the price (7 a day, a day less over Heart's Day from
/// before it) - free to a knight here (notice 170572h) or when nothing
/// (17059Dh), the room granted - or haggled (9784E, 97A85), to pay.
pub fn rent(m: &mut Machine, h: &mut impl BuildingHooks) {
    let total = days_left(m).wrapping_add(m.r32(TYPED)) as i32;
    if total > 0x15E {
        m.w8(STATE, 0);
        h.call(m, 0x3_F09F, &[0x10, 1]);
        return;
    }
    m.w16(DAYS, m.r16(TYPED));
    if m.r16(DAYS) == 0 {
        m.w8(STATE, 0);
        return;
    }
    let day = (m.r32(CLOCK) % 0x7_E900 / 0x5A0 + 1) as i32;
    let days = m.r16(DAYS) as i16 as i32;
    let price = if day <= 0x2E && days.wrapping_add(day) > 0x2E {
        days.wrapping_sub(1).wrapping_mul(7)
    } else {
        days.wrapping_mul(7)
    };
    if brotherhood_here(m) != 0 {
        h.call(m, 0x3_EC2A, &[0x17_0572, 1]);
        m.w8(STATE, 0);
        grant(m);
    } else if price == 0 {
        h.call(m, 0x3_EC2A, &[0x17_059D, 1]);
        m.w8(STATE, 0);
        grant(m);
    } else {
        trade::offer(m, price, 0);
        trade::remark(m, &mut Msg(h));
        m.w8(STATE, 2);
    }
}

/// 1F32D: pay the haggled price ([195D30]) unless the haggle was refused
/// (answer 2); short of gold, message 1C6h.
pub fn pay(m: &mut Machine, h: &mut impl BuildingHooks) {
    m.w8(STATE, 0);
    if m.r8(ANSWER) == 2 {
        return;
    }
    let p = m.r32(PLAYER);
    let price = m.r32(OFFERED);
    if m.r32(p + 0x85) < price {
        h.call(m, 0x3_F09F, &[0x1C6, 1]);
        return;
    }
    m.w32(p + 0x85, m.r32(p + 0x85).wrapping_sub(price));
    grant(m);
}

/// 1F3BC: the food and drink button: refused within 240 minutes of the
/// last meal (+205h; notice 1705BEh), else the menu (7D3CA of 1840A0h),
/// noted in [1940D4] bit 0.
pub fn food(m: &mut Machine, h: &mut impl BuildingHooks) {
    let p = m.r32(PLAYER);
    if m.r32(CLOCK).wrapping_sub(m.r32(p + 0x205)) < 0xF0 {
        h.call(m, 0x3_EC2A, &[0x17_05BE, 1]);
    } else {
        h.call(m, 0x7_D3CA, &[0x18_40A0]);
        m.w8(MENU, m.r8(MENU) | 1);
    }
}

/// 1F40E: buy item `k` of the menu: its price (1841D8h, unchecked index),
/// halved on holiday 25h (at least 1), free on holiday 1; short of gold,
/// message 1C6h; else fatigue (+7Ch) up by twice the price, to the most
/// (+7Eh), the meal's time noted (+205h).
pub fn buy(m: &mut Machine, h: &mut impl BuildingHooks, k: u32) {
    let mut price = m.r8(PRICES.wrapping_add(k)) as u32;
    let hol = holiday_today(m, m.r32(CLOCK), m.r8(REGION) as u32);
    if hol == 0x25 {
        price = (price as i32 >> 1) as u32;
        if price == 0 {
            price = 1;
        }
    }
    let p = m.r32(PLAYER);
    if hol != 1 && m.r32(p + 0x85) < price {
        h.call(m, 0x3_F09F, &[0x1C6, 1]);
        return;
    }
    if hol != 1 {
        m.w32(p + 0x85, m.r32(p + 0x85).wrapping_sub(price));
    }
    let f = m.r16(p + 0x7C).wrapping_add(price.wrapping_add(price) as u16);
    m.w16(p + 0x7C, f);
    if m.r16(p + 0x7C) as i16 > m.r16(p + 0x7E) as i16 {
        m.w16(p + 0x7C, m.r16(p + 0x7E));
    }
    m.w32(p + 0x205, m.r32(CLOCK));
}

/// 1F4FE: back to talking to the person (756C6 of [195CE8]).
pub fn talk(m: &mut Machine, h: &mut impl BuildingHooks) -> Option<()> {
    close(m, h)?;
    let npc = m.r32(0x19_5CE8);
    building::person(m, h, npc)
}

/// A button's handler, by address.
fn button(m: &mut Machine, h: &mut impl BuildingHooks, at: u32) -> Option<()> {
    match at {
        0x1_F15D => room_button(m, h),
        0x1_F4FE => talk(m, h),
        0x1_F3BC => {
            food(m, h);
            Some(())
        }
        0x1_F0C5 => close(m, h),
        0x1_F4E6 => Some(()),
        _ => {
            h.call(m, at, &[]);
            Some(())
        }
    }
}

/// 1EF2E: the tavern screen's frame (when up): a menu pick bought; with
/// no menu, the day count (state 1) or the payment (2) dealt with, else
/// the haggle's close (97B2A), the picture drawn (144F68), a key to leave
/// ([142309]) and a click on a button (strictly inside; the sound 69938
/// CBh, then its handler). None where the original faults or waits for
/// ever.
pub fn frame(m: &mut Machine, h: &mut impl BuildingHooks) -> Option<()> {
    m.guard(|m| frame_body(m, h))?
}

fn frame_body(m: &mut Machine, h: &mut impl BuildingHooks) -> Option<()> {
    if open(m, h, 0)? == 0 {
        return Some(());
    }
    h.call(m, 0x12_DB50, &[4]);
    m.w8(0x12_B508, 0x92);
    if m.r8(MENU) & 4 != 0 {
        let k = h.call(m, 0x7_D5D9, &[]);
        if k as i32 > -1 {
            buy(m, h, k);
        }
    }
    if m.r8(MENU) & 4 != 0 {
        return Some(());
    }
    match m.r8(STATE) as i8 {
        1 => rent(m, h),
        2 => pay(m, h),
        _ => {
            trade::deal(m);
            let p = m.r32(PICTURE);
            let a = [m.r16(p) as u32, m.r16(p + 2) as u32, m.r16(p + 4) as u32, m.r16(p + 6) as u32, p.wrapping_add(0xC)];
            h.call(m, 0x14_4F68, &a);
            if m.r8(0x14_2309) != 0 {
                close(m, h)?;
            }
            if m.r8(CLICKED) == 0 || m.r8(HELD) != 0 {
                return Some(());
            }
            let x = m.r16(MOUSE_X) as i16;
            let y = m.r16(MOUSE_Y) as i16;
            for k in 0..4 {
                let b = BUTTONS + 0xC * k;
                if x > m.r16(b) as i16 && x < m.r16(b + 4) as i16 && y > m.r16(b + 2) as i16 && y < m.r16(b + 6) as i16 {
                    let cam = m.r32(CAMERA);
                    h.call(m, 0x6_9938, &[0xCB, cam, 0x6E]);
                    let at = m.r32(b + 8);
                    return button(m, h, at);
                }
            }
        }
    }
    if m.faulted() {
        return None;
    }
    Some(())
}

/// 1EE84 with `first` set, from the person-click dispatcher (751DB).
pub fn enter(m: &mut Machine, h: &mut impl BuildingHooks) -> Option<()> {
    m.guard(|m| open(m, h, 1).map(|_| ()))?
}
