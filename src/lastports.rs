//! The game's last small routines (final round 2): custom.c's attribute
//! and reputation buttons, talk.c's tongue check, the number box 7CAEB,
//! a recipe's ingredients chosen 90572, a resistance sum 5B6AE, the list
//! popup's set-up 7D62B, the lock wrapper 13438, the menu's Talk button
//! 769C6 and the spell flag 390AD. What they reach beyond goes by
//! address (`LastHooks`). Three have no caller: 13438 and 5B6AE are named
//! nowhere in the image (click.rs runs 1345E itself), and 390AD is only
//! the handler of the setting page's close box (17B317's entry 21h),
//! which 38911 tests inline and never calls through - dead, ported for
//! the record and checked like the rest.

use crate::machine::Machine;

/// The routines reached by address.
pub trait LastHooks {
    /// The routine at `addr` with the register arguments (EAX, EDX, ...,
    /// then the stack ones); its EAX.
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

/// The number box's text: the port's stand-in for 7CAEB's stack buffer.
pub const NUMBER_BUF: u32 = crate::disk::SCRATCH + 0x7C00;

/// 53F1D / 53F61 / 53FE9: the custom class's attribute buttons 1, 3 and
/// 7 - the attribute selected (53E83).
pub fn attribute_button(m: &mut Machine, i: i32) {
    crate::custom::select_attribute(m, i);
}

/// 54371 / 54393 / 543B5: the reputation sliders 1, 2 and 3 - the social
/// group's reputation set from the slider (5425C).
pub fn reputation_button(m: &mut Machine, group: i32) {
    crate::custom::set_reputation(m, group);
}

/// 164CD: does the player speak the person's tongue? Always 1.
pub fn speaks() -> u32 {
    1
}

fn sx16(v: u32) -> i32 {
    v as u16 as i16 as i32
}

/// 7CAEB(x0, y0, x1, y1; value, colour, shadow): the number `value`
/// (A0DD9 into a local) centred in the box (7CA85): x the box's middle,
/// y its middle less 2, all as words.
#[allow(clippy::too_many_arguments)]
pub fn number_box(m: &mut Machine, h: &mut impl LastHooks, x0: u32, y0: u32, x1: u32, y1: u32, value: u32, colour: u32, shadow: u32) {
    let y = sx16(((sx16(y0) + sx16(y1)) >> 1).wrapping_sub(2) as u32);
    // (the halved sum of two words is a word already; y's 2 less isn't)
    let x = (sx16(x0) + sx16(x1)) >> 1;
    crate::printf::itoa(m, sx16(value) as u32, NUMBER_BUF, 10);
    h.call(m, 0x7_CA85, &[NUMBER_BUF, x as u32, y as u32, sx16(colour) as u32, sx16(shadow) as u32]);
}

/// 90572: recipe `item`'s ingredients chosen: its row (item +31h, 6Dh
/// bytes a row at 180B3A, its name at +43h into [1AA3E8]); each kind up
/// to FEh is matched against the carried ingredients ([1A9BDC], [1AA3E4]
/// of them: +67h the group, +69h the kind, words against the row's bytes
/// sign-extended) and the first found chosen (8F89A).
pub fn choose_recipe(m: &mut Machine, h: &mut impl LastHooks, item: u32) {
    let row = 0x18_0B3Au32.wrapping_add((m.r8(item.wrapping_add(0x31)) as u32).wrapping_mul(0x6D));
    m.w32(0x1A_A3E8, row.wrapping_add(0x43));
    let mut i = 0u32;
    loop {
        let kind = m.r8(row.wrapping_add(i)) as i8 as i32;
        if m.stopped() || kind == -2 {
            return;
        }
        let mut j = 0i32;
        while j < m.r32(0x1A_A3E4) as i32 {
            let obj = m.r32(0x1A_9BDCu32.wrapping_add((j as u32).wrapping_mul(4)));
            let group = m.r16(obj.wrapping_add(0x67)) as i32;
            let g = m.r8(row.wrapping_add(i).wrapping_add(0xA)) as i8 as i32;
            if m.stopped() {
                return;
            }
            if group == g {
                let k = m.r16(obj.wrapping_add(0x69)) as i32;
                let want = m.r8(row.wrapping_add(i)) as i8 as i32;
                if m.stopped() {
                    return;
                }
                if k == want {
                    h.call(m, 0x8_F89A, &[j as u32]);
                    break;
                }
            }
            j += 1;
        }
        i = i.wrapping_add(1);
    }
}

/// 5B6AE(resist, record): the sum over the three slots (bytes at
/// resist + 2i, FFh unused) of (6Eh - the record's word for the slot's
/// element) * the slot's word at +8, a hundredth each (signed).
pub fn resistance_sum(m: &mut Machine, resist: u32, record: u32) -> u32 {
    let mut sum = 0i32;
    for i in 0..3u32 {
        let slot = m.r8(resist.wrapping_add(i * 2));
        if slot == 0xFF {
            continue;
        }
        let v = m.r16(resist.wrapping_add(i * 2) + 8) as i32;
        let t = m.r8(0x17_A84Cu32.wrapping_add(slot as u32));
        let u = m.r8(0x18_5C34u32.wrapping_add(t as u32)) as u32;
        let w = m.r16(record.wrapping_add(u * 6).wrapping_add(0x9D)) as i16 as i32;
        sum = sum.wrapping_add(0x6Ei32.wrapping_sub(w).wrapping_mul(v) / 100);
    }
    sum as u32
}

/// 7D62B(id, b0, b1, b2; s0, s1, s2): the list popup's colours set and
/// its message box (3F09F(id, 5)) put up once the mouse is let go (12B136
/// while [12AC00]).
#[allow(clippy::too_many_arguments)]
pub fn list_popup(m: &mut Machine, h: &mut impl LastHooks, id: u32, b0: u32, b1: u32, b2: u32, s0: u32, s1: u32, s2: u32) {
    m.w8(0x19_6271, 0);
    m.w8(0x19_40D4, m.r8(0x19_40D4) | 1);
    while m.r8(0x12_AC00) != 0 {
        if m.stopped() {
            return;
        }
        h.call(m, 0x12_B136, &[]);
    }
    m.w8(0x12_B508, 0x92);
    m.w8(0x19_6033, s0 as u8);
    m.w8(0x19_6034, s1 as u8);
    m.w8(0x19_6035, s2 as u8);
    m.w8(0x19_608F, b0 as u8);
    m.w8(0x19_6090, b1 as u8);
    m.w8(0x19_6091, b2 as u8);
    h.call(m, 0x3_F09F, &[sx16(id) as u32, 5]);
}

/// 13438(obj): the lock picked (1345E); its answer.
pub fn pick_lock(m: &mut Machine, h: &mut impl LastHooks, obj: u32) -> u32 {
    h.call(m, 0x1_345E, &[obj])
}

/// 769C6: the menu's Talk button: the menu closed (76952), then talk to
/// the person it was for ([1A4C84], 756C6).
pub fn talk_button(m: &mut Machine, h: &mut impl LastHooks) {
    h.call(m, 0x7_6952, &[]);
    let npc = m.r32(0x1A_4C84);
    if m.stopped() {
        return;
    }
    h.call(m, 0x7_56C6, &[npc]);
}

/// 390AD: the spell flag 20h set in [1940D5] and [19962E] cleared.
pub fn spell_flag(m: &mut Machine) {
    m.w8(0x19_40D5, m.r8(0x19_40D5) | 0x20);
    m.w8(0x19_962E, 0);
}
