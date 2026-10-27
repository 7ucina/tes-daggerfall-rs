//! What the services had left reached by address (STATUS.md's round 3):
//! the tavern's rented-room key (tavern.c 1FBF5, its stash 1F6E2, the
//! empty 1F4E6), haggling's offer taken back (trade.c 68731), the next
//! offer weighed (68845) and the step between offers (6899B), the bank's
//! yes/no (6C9E2) and amount (6CA5C) loops, the guild hall's menu
//! (guilds.c 7110F) and its two joins (705D9, 705FD), and inven.c's
//! cell byte (96959), screen rectangle (932C9) and reflexes' numbers
//! (98BE8).
//!
//! The x87 runs at 53-bit precision (control word 127Fh, see
//! character.rs), so each step below rounds as f64 does; a compare's
//! unordered (NaN) case is followed as SAHF leaves the flags (carry and
//! zero both set).
use crate::cstring::memcpy_at;
use crate::heap;
use crate::machine::Machine;

/// What these reach by address: 7DDC9 (the yes/no box opened: the
/// message), 12B136 (the mouse read), 6BA50 (the bank's frame), 3F358,
/// 8059B, CDD81 (a frame shown: 1), 8C566 (the amount field: buffer, 10),
/// 8C5C9 (a key into it: nonzero when done), 144F68 (a picture: x, y, w,
/// h, its pixels), 7CA85 (centred text: text, x, y, 91h, 8Dh), 425F2,
/// 81425, 69938 (a sound: CBh, the source, 64h), 7CA1F (text: text, x,
/// y, 91h, 9Ch), 3EC2A (a box: text, kind), and [`SPIN_ESCAPE`] standing
/// for the keyboard interrupt letting escape go in 7110F's spin.
pub trait ServiceHooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

/// 7110F's spin while escape is down.
pub const SPIN_ESCAPE: u32 = 0x7_1203;

const ESCAPE: u32 = 0x14_2309;
const MOUSE: u32 = 0x12_AC00;
const MOUSE_X: u32 = 0x12_AC04;
const MOUSE_Y: u32 = 0x12_AC06;
const HELD: u32 = 0x19_6279;
const SCREEN: u32 = 0x14_3550;
const FREED: u32 = 0x9797_9797;
const TAVERN_C: u32 = 0x17_0569;
const TRADE_C: u32 = 0x17_5A30;
const GUILDS_C: u32 = 0x17_5EAA;
const INVEN_C: u32 = 0x17_704C;
/// Room-key due: the time (or 7FFFFFFFh) the stashed key carries.
pub const DUE: u32 = 0x19_0BE4;
/// The haggle's doubles: the low end, the price, the near ends, the step,
/// the last offer and the merchant.
const LOW: u32 = 0x1A_3AAC;
const PRICE: u32 = 0x1A_3AB4;
const NEAR_LOW: u32 = 0x1A_3AC4;
const NEAR_HIGH: u32 = 0x1A_3ACC;
const STEP: u32 = 0x1A_3AD4;
const LAST: u32 = 0x1A_3ADC;
const MERCHANT: u32 = 0x1A_3AE0;
const BUF: u32 = 0x19_03A4;

fn s16(v: u16) -> i32 {
    v as i16 as i32
}

fn rf(m: &Machine, a: u32) -> f64 {
    f64::from_bits(m.r32(a) as u64 | (m.r32(a + 4) as u64) << 32)
}

fn wf(m: &mut Machine, a: u32, v: f64) {
    let b = v.to_bits();
    m.w32(a, b as u32);
    m.w32(a + 4, (b >> 32) as u32);
}

/// FCOMP then SAHF: (carry, zero) for a against b (both set unordered).
fn cmp(a: f64, b: f64) -> (bool, bool) {
    if a.is_nan() || b.is_nan() {
        (true, true)
    } else {
        (a < b, a == b)
    }
}

fn jae(a: f64, b: f64) -> bool {
    !cmp(a, b).0
}

fn ja(a: f64, b: f64) -> bool {
    let (c, z) = cmp(a, b);
    !c && !z
}

/// x87's FISTP of a value chopped (A167C): out of range 80000000h.
fn chop(v: f64) -> u32 {
    let t = v.trunc();
    if (-2147483648.0..2147483648.0).contains(&t) { t as i32 as u32 } else { 0x8000_0000 }
}

/// 1F4E6: nothing.
pub fn nothing() {}

/// 1FBF5(obj): is a rented room's key due a stash? Only for an object in
/// a '+' parent ([obj+43h]'s first byte 2Bh), not flagged (+26h 0), of a
/// block other than the world's (+1Fh's high word against [195AC4]'s).
/// The location's records ([195BDC] +2Bh, 1Ah bytes each, +29h of them)
/// are walked for the one whose +14h is the parent's +1Fh (the last such
/// kept); its kind (+18h) 0Fh or 1 sets [190BE4] 7FFFFFFFh, then kind 1
/// of the player's own room ([195BE0] +74h) is 1; otherwise [190BE4] the
/// record's time (+2), and 1 when it is marked (+0Fh bit 2) and later than
/// the clock [195BF4] (unsigned). 0 every other way.
pub fn room_key_due(m: &mut Machine, obj: u32) -> u32 {
    let parent = m.r32(obj.wrapping_add(0x43));
    if m.r8(parent) != 0x2B {
        return 0;
    }
    if m.r8(obj.wrapping_add(0x26)) != 0 {
        return 0;
    }
    let world = m.r32(0x19_5AC4);
    if m.r32(obj.wrapping_add(0x1F)) >> 16 == m.r32(world.wrapping_add(0x1F)) >> 16 {
        return 0;
    }
    let mut found = 0u32;
    let mut i = 0i32;
    loop {
        let loc = m.r32(0x19_5BDC);
        let n = m.r16(loc.wrapping_add(0x29)) as i32;
        if n <= i {
            break;
        }
        let rec = m.r32(loc.wrapping_add(0x2B)).wrapping_add((i as u32).wrapping_mul(0x1A));
        let id = m.r32(m.r32(obj.wrapping_add(0x43)).wrapping_add(0x1F));
        if id == m.r32(rec.wrapping_add(0x14)) {
            let loc = m.r32(0x19_5BDC);
            found = m.r32(loc.wrapping_add(0x2B)).wrapping_add((i as u32).wrapping_mul(0x1A));
        }
        i = i.wrapping_add(1);
        if m.faulted() {
            return 0;
        }
    }
    if found == 0 {
        return 0;
    }
    let kind = m.r8(found.wrapping_add(0x18));
    if kind != 0xF && kind != 1 {
        return 0;
    }
    m.w32(DUE, 0x7FFF_FFFF);
    if m.r8(found.wrapping_add(0x18)) == 1 {
        let player = m.r32(0x19_5BE0);
        if m.r32(found.wrapping_add(0x14)) == m.r32(player.wrapping_add(0x74)) {
            return 1;
        }
    }
    let time = m.r32(found.wrapping_add(2));
    m.w32(DUE, time);
    if m.r8(found.wrapping_add(0xF)) & 2 != 0 && m.r32(found.wrapping_add(2)) > m.r32(0x19_5BF4) {
        1
    } else {
        0
    }
}

/// 1F6E2(obj): an object of kind 2 whose room key is due (1FBF5) gets a
/// key in the stash container [1959A8] (8DCE3, size 6Bh): kind 3Ah, its
/// name copied (+7, 0Ch bytes, tavern.c's checked memcpy line 13Dh), +1Bh
/// word and +1Fh as the object's, +27h the parent's +1Fh, +2Bh the time
/// [190BE4], and its block (+47h, 6Bh bytes, line 142h). None where the
/// pool is exhausted (the original's box) or a read faults.
pub fn stash_room_key(m: &mut Machine, obj: u32) -> Option<()> {
    if m.r8(obj) != 2 {
        return Some(());
    }
    if room_key_due(m, obj) == 0 {
        return if m.faulted() { None } else { Some(()) };
    }
    let o = crate::object::create_child(m, m.r32(0x19_59A8), 0, 0x6B)?;
    m.w8(o, 0x3A);
    memcpy_at(m, o + 7, obj.wrapping_add(7), 0xC, TAVERN_C, 0x13D, 4);
    let v = m.r16(obj.wrapping_add(0x1B));
    m.w16(o + 0x1B, v);
    let v = m.r32(obj.wrapping_add(0x1F));
    m.w32(o + 0x1F, v);
    let v = m.r32(m.r32(obj.wrapping_add(0x43)).wrapping_add(0x1F));
    m.w32(o + 0x27, v);
    let v = m.r32(DUE);
    m.w32(o + 0x2B, v);
    memcpy_at(m, o + 0x47, obj.wrapping_add(0x47), 0x6B, TAVERN_C, 0x142, 4);
    if m.faulted() { None } else { Some(()) }
}

/// 68731: the offer taken back: [196271] 0, [12B508] 92h, the box's
/// colours (19608F.. 1, 2, 0Ch; 196033.. 1Eh, 13h, 2Eh), trade.c's
/// sprintf (A0ED9 at line 83h, A0F5C) into 1903A4 of 175A38 with the
/// price [1A3AB4] chopped, and that in a box of kind 5 (3EC2A).
pub fn offer_taken_back(m: &mut Machine, h: &mut impl ServiceHooks) -> Option<()> {
    m.w8(0x19_6271, 0);
    m.w8(0x12_B508, 0x92);
    m.w8(0x19_608F, 1);
    m.w8(0x19_6090, 2);
    m.w8(0x19_6091, 0xC);
    m.w8(0x19_6033, 0x1E);
    m.w8(0x19_6034, 0x13);
    m.w8(0x19_6035, 0x2E);
    heap::mc_site(m, TRADE_C, 0x83);
    let v = chop(rf(m, PRICE));
    crate::printf::sprintf_args(m, BUF, 0x17_5A38, &[v])?;
    if m.faulted() {
        return None;
    }
    h.call(m, 0x3_EC2A, &[BUF, 5]);
    if m.stopped() { None } else { Some(()) }
}

/// 68845(offer): the player's next offer weighed: the same as the last
/// ([1A3ADC]) is 0. Otherwise it is kept as the last and the near ends
/// set (the price less the step at [1A3ACC], the low end plus the step at
/// [1A3AC4]); an offer between them settles (the offer), one at or below
/// the low end is refused (-1), one at the near ends 0; one past them
/// moves the price and the low end a step toward each other first. Then
/// at the price (chopped) the offer is taken; otherwise the step is
/// worked out afresh (6899B) and 0.
pub fn weigh_offer(m: &mut Machine, offer: u32) -> u32 {
    if offer == m.r32(LAST) {
        return 0;
    }
    m.w32(LAST, offer);
    let high = rf(m, PRICE) - rf(m, STEP);
    wf(m, NEAR_HIGH, high);
    let near = rf(m, LOW) + rf(m, STEP);
    wf(m, NEAR_LOW, near);
    let o = offer as i32 as f64;
    let (high, near, low) = (rf(m, NEAR_HIGH), rf(m, NEAR_LOW), rf(m, LOW));
    if !jae(high, near) && ja(o, low) {
        return offer;
    }
    // 688C5: jbe (at or below the high end, or unordered) goes on
    let (c, z) = cmp(o, high);
    if !(c || z) {
        return offer;
    }
    if !jae(o, low) {
        return 0xFFFF_FFFF;
    }
    if !ja(o, near) && jae(o, low) {
        return 0;
    }
    if !jae(o, high) && ja(o, near) {
        let p = rf(m, PRICE) - rf(m, STEP);
        wf(m, PRICE, p);
        let l = rf(m, STEP) + rf(m, LOW);
        wf(m, LOW, l);
    }
    if chop(rf(m, PRICE)) == offer {
        return offer;
    }
    haggle_step(m);
    0
}

/// 6899B: the step between offers: (the price less the low end) times
/// (2C9Eh's constant less the region's byte ([195A9C] +19h) times
/// 2C96h's, plus the merchant's ([1A3AE0]) words +11Bh and +2Ah times
/// 2CA6h's and +93h times 2CAEh's) into [1A3AD4].
pub fn haggle_step(m: &mut Machine) {
    let region = m.r32(0x19_5A9C);
    let b = m.r8(region.wrapping_add(0x19)) as i16 as f64;
    let mut t = rf(m, 0x17_5A9E) - b * rf(m, 0x17_5A96);
    let who = m.r32(MERCHANT);
    t += s16(m.r16(who.wrapping_add(0x11B))) as f64 * rf(m, 0x17_5AA6);
    t += s16(m.r16(who.wrapping_add(0x2A))) as f64 * rf(m, 0x17_5AA6);
    t += s16(m.r16(who.wrapping_add(0x93))) as f64 * rf(m, 0x17_5AAE);
    let d = rf(m, PRICE) - rf(m, LOW);
    wf(m, STEP, d * t);
}

/// 6C9E2(message): the bank's yes/no: the box opened (7DDC9), then each
/// frame the button's held state kept ([196279] from [12AC00]), the
/// mouse read (12B136), the bank's frame (6BA50), 3F358, 8059B and a
/// frame shown (CDD81(1)), until the box's answer [196271] is 1 (yes:
/// 1) or 2 (no: 0). None where the run stops.
pub fn yes_no(m: &mut Machine, h: &mut impl ServiceHooks, message: u32) -> Option<u32> {
    h.call(m, 0x7_DDC9, &[message]);
    loop {
        if m.stopped() {
            return None;
        }
        let b = m.r8(MOUSE);
        m.w8(HELD, b);
        h.call(m, 0x12_B136, &[]);
        h.call(m, 0x6_BA50, &[]);
        h.call(m, 0x3_F358, &[]);
        h.call(m, 0x8_059B, &[]);
        h.call(m, 0xC_DD81, &[1]);
        if m.stopped() {
            return None;
        }
        match m.r8(0x19_6271) {
            1 => return Some(1),
            2 => return Some(0),
            _ => {}
        }
    }
}

/// 6CA5C: the amount the player types: [12B508] 92h, the work buffer
/// ([195C44] + D6D8h) and 191020 cleared, the field at 9Dh, 98h
/// (195F36/8) set up on 191020 for 10 (8C566), the keys flushed (142790),
/// the mouse let go; then each frame the bank's (6BA50), a key (8C5C9)
/// and a frame shown, until the field is done; the number read (atoi
/// A0D13). None where the run stops.
pub fn amount(m: &mut Machine, h: &mut impl ServiceHooks) -> Option<u32> {
    m.w8(0x12_B508, 0x92);
    let buf = m.r32(0x19_5C44).wrapping_add(0xD6D8);
    m.w8(buf, 0);
    m.w8(0x19_1020, 0);
    m.w16(0x19_5F36, 0x9D);
    m.w16(0x19_5F38, 0x98);
    if m.stopped() {
        return None;
    }
    h.call(m, 0x8_C566, &[0x19_1020, 10]);
    crate::textfield::flush(m);
    m.w8(HELD, 0);
    m.w8(MOUSE, 0);
    loop {
        if m.stopped() {
            return None;
        }
        h.call(m, 0x6_BA50, &[]);
        let done = h.call(m, 0x8_C5C9, &[]);
        h.call(m, 0xC_DD81, &[1]);
        if m.stopped() {
            return None;
        }
        if done != 0 {
            break;
        }
    }
    Some(crate::character::atoi(m, 0x19_1020) as u32)
}

/// 7110F(picture, no_first, text): the guild hall's menu: the screen
/// kept (guilds.c's checked alloc of FA00h at line 62Dh into [1A4A10] and
/// copy at 62Eh), shown 1; each frame the screen put back (633h), the
/// menu's picture (144F68), the text centred (7CA85 at 9Fh, 47h), 425F2,
/// 81425 and a frame shown; escape (once let go) is 3; a press not held
/// inside one of the four buttons (187509.., x0 y0 x1 y1 exclusive, 0Ch
/// each; the first not when `no_first`) sounds (69938) and picks it. Then
/// the mouse let go (12B136 while [12AC00]), shown 0, the copy freed
/// (651h). None where the run stops.
pub fn hall_menu(m: &mut Machine, h: &mut impl ServiceHooks, picture: u32, no_first: u32, text: u32) -> Option<u32> {
    let mut pick: u32 = 0xFFFF_FFFF;
    let copy = heap::alloc(m, 0xFA00, GUILDS_C, 0x62D);
    m.w32(0x1A_4A10, copy);
    let screen = m.r32(SCREEN);
    memcpy_at(m, m.r32(0x1A_4A10), screen, 0xFA00, GUILDS_C, 0x62E, 4);
    m.w8(0x19_6272, 1);
    while pick == 0xFFFF_FFFF {
        if m.stopped() {
            return None;
        }
        let (dst, src) = (m.r32(SCREEN), m.r32(0x1A_4A10));
        memcpy_at(m, dst, src, 0xFA00, GUILDS_C, 0x633, 4);
        let args = [
            m.r16(picture) as u32,
            m.r16(picture.wrapping_add(2)) as u32,
            m.r16(picture.wrapping_add(4)) as u32,
            m.r16(picture.wrapping_add(6)) as u32,
            picture.wrapping_add(0xC),
        ];
        if m.faulted() {
            return None;
        }
        h.call(m, 0x14_4F68, &args);
        h.call(m, 0x7_CA85, &[text, 0x9F, 0x47, 0x91, 0x8D]);
        h.call(m, 0x4_25F2, &[]);
        h.call(m, 0x8_1425, &[]);
        h.call(m, 0xC_DD81, &[1]);
        if m.stopped() {
            return None;
        }
        if m.r8(ESCAPE) != 0 {
            while m.r8(ESCAPE) != 0 {
                h.call(m, SPIN_ESCAPE, &[]);
                if m.stopped() {
                    return None;
                }
            }
            pick = 3;
            break;
        }
        if m.r8(MOUSE) != 0 && m.r8(HELD) == 0 {
            for i in 0..4u32 {
                let b = 0x18_7509 + i * 0xC;
                let (mx, my) = (s16(m.r16(MOUSE_X)), s16(m.r16(MOUSE_Y)));
                if mx > s16(m.r16(b))
                    && mx < s16(m.r16(b + 4))
                    && my > s16(m.r16(b + 2))
                    && my < s16(m.r16(b + 6))
                    && (i != 0 || no_first == 0)
                {
                    let src = m.r32(0x19_5AA4);
                    h.call(m, 0x6_9938, &[0xCB, src, 0x64]);
                    pick = i;
                }
            }
        }
    }
    while m.r8(MOUSE) != 0 {
        h.call(m, 0x12_B136, &[]);
        if m.stopped() {
            return None;
        }
    }
    m.w8(0x19_6272, 0);
    let p = m.r32(0x1A_4A10);
    if p != 0 && p != FREED {
        heap::release(m, p, GUILDS_C, 0x651);
        m.w32(0x1A_4A10, FREED);
    }
    if m.stopped() { None } else { Some(pick) }
}

/// 705D9: the player made a member of faction 6Ch, guild 0 (70624).
pub fn join_6c(m: &mut Machine) -> Option<()> {
    crate::guild::join(m, 0x6C, 0).map(|_| ())
}

/// 705FD: the player made a member of faction 2Ah, guild 3 (70624).
pub fn join_2a(m: &mut Machine) -> Option<()> {
    crate::guild::join(m, 0x2A, 3).map(|_| ())
}

/// 96959(x, y): the byte at [195B74] + (y - 5) * 7Dh + (x - 29h).
pub fn cell(m: &mut Machine, x: u32, y: u32) -> u32 {
    let a = m
        .r32(0x19_5B74)
        .wrapping_add(y.wrapping_sub(5).wrapping_mul(0x7D).wrapping_add(x.wrapping_sub(0x29)));
    m.r8(a) as u32
}

/// 932C9(n, from): rectangle `n` (188425.., x0 y0 x1 y1 inclusive, 0Ch
/// each) copied row by row onto the screen [143550] from `from` (both
/// 140h a row; inven.c's checked memcpy, line 277h).
pub fn rect_to_screen(m: &mut Machine, n: u32, from: u32) {
    let t = 0x18_8425u32.wrapping_add(n.wrapping_mul(0xC));
    let mut y = s16(m.r16(t.wrapping_add(2)));
    loop {
        if s16(m.r16(t.wrapping_add(6))) < y {
            break;
        }
        let x0 = s16(m.r16(t)) as u32;
        let len = (s16(m.r16(t.wrapping_add(4))) - s16(m.r16(t))).wrapping_add(1) as u32;
        let src = (y as u32).wrapping_mul(0x140).wrapping_add(from).wrapping_add(x0);
        let dst = (y as u32).wrapping_mul(0x140).wrapping_add(m.r32(SCREEN)).wrapping_add(x0);
        memcpy_at(m, dst, src, len, INVEN_C, 0x277, 4);
        if m.faulted() {
            return;
        }
        y = y.wrapping_add(1);
    }
}

/// 98BE8: the seven reflexes' numbers: (100 - the player's byte +44h..)
/// / 5 (signed) written at 190FE4 (A0DD9, base 10) and drawn there (7CA1F
/// at the table 188249.. x, y words, 8 bytes each).
pub fn reflex_numbers(m: &mut Machine, h: &mut impl ServiceHooks) {
    for i in 0..7u32 {
        let y = s16(m.r16(0x18_824D + i * 8)) as u32;
        let x = s16(m.r16(0x18_8249 + i * 8)) as u32;
        let player = m.r32(0x19_5BE0);
        let b = m.r8(player.wrapping_add(i).wrapping_add(0x44)) as i8 as i32;
        let v = (100 - b) / 5;
        let s = crate::printf::itoa(m, v as u32, 0x19_0FE4, 10);
        if m.faulted() {
            return;
        }
        h.call(m, 0x7_CA1F, &[s, x, y, 0x91, 0x9C]);
        if m.stopped() {
            return;
        }
    }
}
