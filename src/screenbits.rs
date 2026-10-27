//! The screens' small table-reached routines: icons.c's icon buttons
//! (5D3DB .. 5D583), logbook.c's page buttons 6AB2B / 6AB67 and its entry
//! cleared 6B072, pickbook.c's three picks 420AF / 420CE / 420F0, click.c's
//! buttons (75AE9 .. 7606C) and book.c's 5A54A. Their callees go by
//! address.

use crate::machine::Machine;

/// The calls by address of these routines.
pub trait ScreenHooks {
    /// The routine at `addr` with the register arguments (EAX, EDX, EBX,
    /// ECX, then the stack's); its EAX.
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

const HELD: u32 = 0x19_6279;
const SOUND_AT: u32 = 0x19_5AA4;
/// The logbook's page and its page count.
const LOG_PAGE: u32 = 0x1A_3FA0;
const LOG_PAGES: u32 = 0x1A_3FA8;

/// 5D3DB: the character sheet (3B1F3(1)).
pub fn icon_sheet(m: &mut Machine, h: &mut impl ScreenHooks) {
    h.call(m, 0x3_B1F3, &[1]);
}

/// 5D3FD: the spellbook (417C8(1)).
pub fn icon_spellbook(m: &mut Machine, h: &mut impl ScreenHooks) {
    h.call(m, 0x4_17C8, &[1]);
}

/// 5D41F: 42E24 with 1 when the left button was held ([196279] bit 1),
/// else -1.
pub fn icon_use(m: &mut Machine, h: &mut impl ScreenHooks) {
    let v = if m.r8(HELD) & 1 != 0 { 1 } else { u32::MAX };
    h.call(m, 0x4_2E24, &[v]);
}

/// 5D45D: the inventory (926AD(1, 0, 2)).
pub fn icon_inventory(m: &mut Machine, h: &mut impl ScreenHooks) {
    h.call(m, 0x9_26AD, &[1, 0, 2]);
}

/// 5D4F2: 4259C(1).
pub fn icon_4259c(m: &mut Machine, h: &mut impl ScreenHooks) {
    h.call(m, 0x4_259C, &[1]);
}

/// 5D514: 98651.
pub fn icon_98651(m: &mut Machine, h: &mut impl ScreenHooks) {
    h.call(m, 0x9_8651, &[]);
}

/// 5D531(buttons): with bit 2 9A993(1), else 26904.
pub fn icon_map(m: &mut Machine, h: &mut impl ScreenHooks, buttons: u32) {
    if buttons & 2 != 0 {
        h.call(m, 0x9_A993, &[1]);
    } else {
        h.call(m, 0x2_6904, &[]);
    }
}

/// 5D566: 717EC.
pub fn icon_717ec(m: &mut Machine, h: &mut impl ScreenHooks) {
    h.call(m, 0x7_17EC, &[]);
}

/// 5D583: 4330A(1).
pub fn icon_4330a(m: &mut Machine, h: &mut impl ScreenHooks) {
    h.call(m, 0x4_330A, &[1]);
}

/// 6AB2B: the logbook a page back unless on the first: the page's sound
/// (69938(CDh, [195AA4], 64h)) and [1A3FA0] down one.
pub fn log_back(m: &mut Machine, h: &mut impl ScreenHooks) {
    if m.r32(LOG_PAGE) == 0 {
        return;
    }
    let at = m.r32(SOUND_AT);
    h.call(m, 0x6_9938, &[0xCD, at, 0x64]);
    m.w32(LOG_PAGE, m.r32(LOG_PAGE).wrapping_sub(1));
}

/// 6AB67: the logbook a page on while before the last ([1A3FA8] - 1
/// above [1A3FA0], signed): the sound and [1A3FA0] up one.
pub fn log_on(m: &mut Machine, h: &mut impl ScreenHooks) {
    if m.r32(LOG_PAGES).wrapping_sub(1) as i32 <= m.r32(LOG_PAGE) as i32 {
        return;
    }
    let at = m.r32(SOUND_AT);
    h.call(m, 0x6_9938, &[0xCD, at, 0x64]);
    m.w32(LOG_PAGE, m.r32(LOG_PAGE).wrapping_add(1));
}

/// 6B072(id, k): the first of the log's 32 words at [1959B0] + 47h equal
/// to `id` (a byte): its entry's word `k` (+40h + i·14h + k·2) cleared.
pub fn log_clear(m: &mut Machine, id: u32, k: u32) {
    let base = m.r32(0x19_59B0).wrapping_add(0x47);
    let want = id as u8 as u16;
    let mut found = None;
    for i in 0..0x20u32 {
        let w = m.r16(i.wrapping_mul(2).wrapping_add(base));
        if m.faulted() {
            return;
        }
        if w == want {
            found = Some(i);
            break;
        }
    }
    if let Some(i) = found {
        let a = i.wrapping_mul(0x14).wrapping_add(base).wrapping_add(k.wrapping_add(k));
        m.w16(a.wrapping_add(0x40), 0);
    }
}

/// 420AF / 420CE / 420F0: pickbook's pick `n` (4204E(0), (1), (2)).
pub fn pick(m: &mut Machine, h: &mut impl ScreenHooks, n: u32) {
    h.call(m, 0x4_204E, &[n]);
}

/// 75AE9: 75A75, then 7567B([1A4C9D] byte, [1A4C90]).
pub fn click_75ae9(m: &mut Machine, h: &mut impl ScreenHooks) {
    h.call(m, 0x7_5A75, &[]);
    if m.stopped() {
        return;
    }
    let (a, b) = (m.r8(0x1A_4C9D) as u32, m.r32(0x1A_4C90));
    h.call(m, 0x7_567B, &[a, b]);
}

/// 75B18: 75A75, then 756C6([1A4C90]).
pub fn click_75b18(m: &mut Machine, h: &mut impl ScreenHooks) {
    h.call(m, 0x7_5A75, &[]);
    if m.stopped() {
        return;
    }
    let a = m.r32(0x1A_4C90);
    h.call(m, 0x7_56C6, &[a]);
}

/// 75B3F: 75A75, then 8DA1C(1960D9h) and 922F6(1960D9h, 2, 6).
pub fn click_75b3f(m: &mut Machine, h: &mut impl ScreenHooks) {
    h.call(m, 0x7_5A75, &[]);
    if m.stopped() {
        return;
    }
    h.call(m, 0x8_DA1C, &[0x19_60D9]);
    if m.stopped() {
        return;
    }
    h.call(m, 0x9_22F6, &[0x19_60D9, 2, 6]);
}

/// 75D73: 75CFF, then 756C6([1A4C88]).
pub fn click_75d73(m: &mut Machine, h: &mut impl ScreenHooks) {
    h.call(m, 0x7_5CFF, &[]);
    if m.stopped() {
        return;
    }
    let a = m.r32(0x1A_4C88);
    h.call(m, 0x7_56C6, &[a]);
}

/// 75D9A: 75CFF, then 202C5([1A4C88]).
pub fn click_75d9a(m: &mut Machine, h: &mut impl ScreenHooks) {
    h.call(m, 0x7_5CFF, &[]);
    if m.stopped() {
        return;
    }
    let a = m.r32(0x1A_4C88);
    h.call(m, 0x2_02C5, &[a]);
}

/// 75DC1: 75CFF, then 4C274(51h, 51h, 30h, 43h, the player's level +81h).
pub fn click_75dc1(m: &mut Machine, h: &mut impl ScreenHooks) {
    h.call(m, 0x7_5CFF, &[]);
    if m.stopped() {
        return;
    }
    let lv = m.r8(m.r32(0x19_5BE0).wrapping_add(0x81)) as u32;
    if m.faulted() {
        return;
    }
    h.call(m, 0x4_C274, &[0x51, 0x51, 0x30, 0x43, lv]);
}

/// 75E7B(a, b): 7653C(a, b).
pub fn click_75e7b(m: &mut Machine, h: &mut impl ScreenHooks, a: u32, b: u32) {
    h.call(m, 0x7_653C, &[a, b]);
}

/// 7606C(a, b): nothing.
pub fn click_7606c() {}

/// 5A54A(a, b, c): 12DBCC(b, c as words sign-extended, a).
pub fn book_5a54a(m: &mut Machine, h: &mut impl ScreenHooks, a: u32, b: u32, c: u32) {
    let x = b as u16 as i16 as i32 as u32;
    let y = c as u16 as i16 as i32 as u32;
    h.call(m, 0x12_DBCC, &[x, y, a]);
}
