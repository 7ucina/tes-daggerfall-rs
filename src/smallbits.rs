//! Small routines the Engine still answered by default (defaults-8): the
//! left-behind notice 3C4DE, an action's binding held 42F0F (with the
//! joystick's axis split 42E8C), a recipe's ingredients all chosen 9046D
//! (potions.c), haggling's counter offer 687C5, the number field 8C4E4
//! and XnGine's table marks CDC99.

use crate::cstring;
use crate::machine::Machine;

/// The calls by address of these routines.
pub trait SmallHooks {
    /// The routine at `addr` with the register arguments (EAX, EDX, ...);
    /// its EAX.
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

/// 3C4DE: what a journey would leave behind (3C6F1): none - TEXT.RSC's
/// message 12h (3F09F(12h, 1)); else its text in the box (3EC2A(text, 1)).
pub fn left_notice(m: &mut Machine, h: &mut impl SmallHooks) {
    let r = h.call(m, 0x3_C6F1, &[]);
    if r == 0 {
        h.call(m, 0x3_F09F, &[0x12, 1]);
    } else {
        h.call(m, 0x3_EC2A, &[r, 1]);
    }
}

/// (v << 8) / 1000h, truncated toward zero (sar after the sbb round-up of
/// a negative), as a word.
fn sixteenth(v: u32) -> u16 {
    let x = (v << 8) as i32;
    (x / 0x1000) as u16
}

/// 42E8C(v): the joystick axis's split [1A5B24] = [1A5B26] = v·100h/1000h
/// and [1A5B2C] = [1A5B2E] = -v·100h/1000h.
pub fn axis_split(m: &mut Machine, v: u32) {
    let p = sixteenth(v);
    m.w16(0x1A_5B26, p);
    m.w16(0x1A_5B24, p);
    let n = sixteenth(v.wrapping_neg());
    m.w16(0x1A_5B2C, n);
    m.w16(0x1A_5B2E, n);
}

/// 42F0F(action): whether the action's binding ([195EB0 + action]) is
/// held: below 200 the key's state [142308 + binding]; 200/201 the
/// joystick's buttons [152A30]/[152A31]; 202/203/212 the mouse's buttons
/// ([12AC00] & 1/2/4); 204..207 the axes [152A20] < 0, > 0, [152A24] < 0,
/// > 0 (each after 42E8C on that axis); 208..211 and past 212 none.
pub fn binding_held(m: &mut Machine, action: u32) -> u32 {
    let b = m.r8(action.wrapping_add(0x19_5EB0)) as u32;
    if b < 200 {
        return m.r8(b + 0x14_2308) as u32;
    }
    let axis = |m: &mut Machine, at: u32, below: bool| {
        let v = m.r32(at);
        axis_split(m, v);
        let v = m.r32(at) as i32;
        (if below { v < 0 } else { v > 0 }) as u32
    };
    match b - 200 {
        0 => m.r8(0x15_2A30) as u32,
        1 => m.r8(0x15_2A31) as u32,
        2 => (m.r8(0x12_AC00) & 1) as u32,
        3 => (m.r8(0x12_AC00) & 2) as u32,
        4 => axis(m, 0x15_2A20, true),
        5 => axis(m, 0x15_2A20, false),
        6 => axis(m, 0x15_2A24, true),
        7 => axis(m, 0x15_2A24, false),
        12 => (m.r8(0x12_AC00) & 4) as u32,
        _ => 0,
    }
}

/// potions.c, for A0040's checks.
const POTIONS_C: u32 = 0x17_6E94;

/// 9046D(recipe item): the chosen-ingredients table [1A9BBC] cleared (20h,
/// checked memset), [1AA3E8] the recipe's name (recipe +31h's row of 6Dh
/// bytes at 180B3A, +43h); then each ingredient of the row (kind byte at
/// +i, group at +i+0Ah, to an FEh end) must be among the [1AA3E4] chosen
/// items at [1A9BDC] (their +67h group, +69h kind words against the
/// sign-extended bytes): 1 all there, 0 at the first missing.
pub fn recipe_ready(m: &mut Machine, item: u32) -> u32 {
    cstring::memset_at(m, 0x1A_9BBC, 0, 0x20, POTIONS_C, 0x236, 0x20);
    let row = (m.r8(item.wrapping_add(0x31)) as u32) * 0x6D + 0x18_0B3A;
    m.w32(0x1A_A3E8, row + 0x43);
    let mut i = 0u32;
    loop {
        if m.faulted() {
            return 0;
        }
        let kind = m.r8(row.wrapping_add(i)) as i8 as i32;
        if kind == -2 {
            return 1;
        }
        let mut found = false;
        let mut k: i32 = 0;
        while k < m.r32(0x1A_A3E4) as i32 {
            let o = m.r32((k as u32).wrapping_mul(4).wrapping_add(0x1A_9BDC));
            let g = m.r16(o.wrapping_add(0x67)) as i32;
            if g == m.r8(row.wrapping_add(i).wrapping_add(0xA)) as i8 as i32 {
                let kk = m.r16(o.wrapping_add(0x69)) as i32;
                if kk == m.r8(row.wrapping_add(i)) as i8 as i32 {
                    found = true;
                    break;
                }
            }
            if m.faulted() {
                return 0;
            }
            k += 1;
        }
        if !found {
            return 0;
        }
        i += 1;
    }
}

/// x87's FISTP of a value chopped (A167C): out of range 80000000h.
fn chop(v: f64) -> u32 {
    let t = v.trunc();
    if (-2147483648.0..2147483648.0).contains(&t) { t as i32 as u32 } else { 0x8000_0000 }
}

/// 687C5: haggling's counter offer: [12B508] 92h; into [195C44] + D6D8h
/// trade.c's sprintf (A0ED9 at line 8Dh, A0F5C) of "Enter counter offer :
/// ..." and a 0 one past its end; that in the box (3EC2A(text, 2)); the
/// amount field (8C4E4) at the price [1A3AB4] chopped. None where it
/// faults.
pub fn counter_offer(m: &mut Machine, h: &mut impl SmallHooks) -> Option<()> {
    m.w8(0x12_B508, 0x92);
    let buf = m.r32(0x19_5C44).wrapping_add(0xD6D8);
    crate::heap::mc_site(m, 0x17_5A30, 0x8D);
    crate::printf::sprintf_args(m, buf, 0x17_5A6A, &[])?;
    let n = cstring::strlen(m, buf);
    m.w8(n.wrapping_add(buf).wrapping_add(1), 0);
    if m.faulted() {
        return None;
    }
    h.call(m, 0x3_EC2A, &[buf, 2]);
    let bits = m.r32(0x1A_3AB4) as u64 | (m.r32(0x1A_3AB8) as u64) << 32;
    let v = chop(f64::from_bits(bits));
    h.call(m, 0x8_C4E4, &[v]);
    if m.faulted() { None } else { Some(()) }
}

/// 8C4E4(v): the number field set up: the keys flushed (142790), [1A9AB0]
/// 1, `v` written at 1A9AA0 (A0DD9, base 10, signed) and [195B94] that
/// buffer, copied before the edit to 190B44 (inpstr.c's checked strcpy
/// A0AD9, A0h, line 6Eh), [1A9AAE] its length, [1A9AAC] 8 the room, and
/// [1A9AB1] the cursor's colour [12DA50].
pub fn number_field(m: &mut Machine, v: u32) {
    crate::textfield::flush(m);
    m.w8(0x1A_9AB0, 1);
    crate::printf::itoa(m, v, 0x1A_9AA0, 10);
    m.w32(0x19_5B94, 0x1A_9AA0);
    cstring::strcpy_at(m, 0x19_0B44, 0x1A_9AA0, 0xA0, 0x17_6E2C, 0x6E);
    let n = cstring::strlen(m, 0x1A_9AA0);
    m.w16(0x1A_9AAE, n as u16);
    m.w16(0x1A_9AAC, 8);
    m.w8(0x1A_9AB1, m.r8(0x12_DA50));
}

/// CDC99(n): every entry of XnGine's table [132F6C + 4n] (a word count,
/// then 14h-byte entries from +1Ah) marked: its word +0Ah set to 1. The
/// count is the `loop` instruction's ECX: 0 runs 2^32 times (here, until
/// a write faults). Returns the EAX left: 0 for no table, else the
/// pointer past the last entry.
pub fn mark_table(m: &mut Machine, n: u32) -> u32 {
    let mut p = m.r32(n.wrapping_mul(4).wrapping_add(0x13_2F6C));
    if m.faulted() || p == 0 {
        return p;
    }
    let mut c = m.r16(p) as u32;
    p = p.wrapping_add(0x1A);
    loop {
        m.w16(p.wrapping_add(0xA), 1);
        if m.faulted() {
            return p;
        }
        p = p.wrapping_add(0x14);
        c = c.wrapping_sub(1);
        if c == 0 {
            return p;
        }
    }
}

/// 4B796: today's holiday told: the holiday falling today (4A98C, on the
/// clock [195BF4] and the region byte [196268]); if any, [12B508] = 92h
/// and its TEXT.RSC record 209Dh + n shown (3F09F, the word sign-extended,
/// EDX 1).
pub fn holiday_notice(m: &mut Machine, h: &mut impl SmallHooks) {
    let n = crate::calendar::holiday_today(m, m.r32(0x19_5BF4), m.r8(0x19_6268) as u32);
    if n != 0 {
        m.w8(0x12_B508, 0x92);
        let rec = n.wrapping_add(0x209D) as u16 as i16 as i32 as u32;
        h.call(m, 0x3_F09F, &[rec, 1]);
    }
}

/// 82487: the riding sound's channel let go: [1A5AD0] set to -1 first,
/// then that -1 asked whether it has finished (696F9) and, if not,
/// stopped (696A3) - the channel it held is never the one let go.
pub fn ride_sound_release(m: &mut Machine, h: &mut impl SmallHooks) {
    m.w32(0x1A_5AD0, 0xFFFF_FFFF);
    if h.call(m, 0x6_96F9, &[0xFFFF_FFFF]) == 0 {
        h.call(m, 0x6_96A3, &[0xFFFF_FFFF]);
    }
}
