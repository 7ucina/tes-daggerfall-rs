//! Small interface routines the ported code reaches by address
//! (support.c, click.c+, icons.c, kludge.c): the message line's text
//! (7CB4F), the camera's saved views (7E0FB, 7E14E) and the trail's step
//! back (784EE), the light toggle (5D486), the two debug keys (45F25,
//! 45F8F) and the guild message (7DE23).
use crate::cstring;
use crate::machine::Machine;

/// What these reach by address: 69938 (a sound: id, source, volume),
/// 7CBA1 (a message line's text), 3EDF4 (a record's box: the file, the
/// record, 5).
pub trait SupportHooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

/// The message line's text, its time and the text shown.
pub const MESSAGE: u32 = 0x1A_5928;
pub const MESSAGE_TIME: u32 = 0x19_5BD8;
pub const MESSAGE_SHOWN: u32 = 0x19_5C3C;
/// The BIOS's tick count.
const TICKS: u32 = 0x46C;
const SUPPORT_C: u32 = 0x17_6A10;
/// The camera ([195AA4]): its position, three dwords at +7.
const CAMERA: u32 = 0x19_5AA4;
/// The saved views: three dwords each.
pub const VIEWS: u32 = 0x18_DE14;
/// The trail: 20h steps of three dwords, its index.
pub const TRAIL: u32 = 0x1A_4E20;
pub const TRAIL_AT: u32 = 0x1A_4FC8;
const FLAGS_D5: u32 = 0x19_40D5;
const FLAGS_D6: u32 = 0x19_40D6;
const PLAYER: u32 = 0x19_5BE0;

/// 7CB4F: `text` copied (A0AD9, 5A0h) into the message line, shown from
/// the next 24h ticks.
pub fn message(m: &mut Machine, text: u32) {
    cstring::strcpy_at(m, MESSAGE, text, 0x5A0, SUPPORT_C, 0x61);
    m.w32(MESSAGE_TIME, m.r32(TICKS).wrapping_add(0x24));
    m.w32(MESSAGE_SHOWN, MESSAGE);
}

/// 7E0FB: the camera's position kept as view `slot`.
pub fn keep_view(m: &mut Machine, slot: u32) {
    for k in 0..3u32 {
        let v = m.r32(m.r32(CAMERA).wrapping_add(7 + 4 * k));
        m.w32(VIEWS.wrapping_add(slot.wrapping_mul(0xC)).wrapping_add(4 * k), v);
    }
}

/// 7E14E: the camera put back at view `slot`; [1940D5] bit 1 set.
pub fn restore_view(m: &mut Machine, slot: u32) {
    for k in 0..3u32 {
        let v = m.r32(VIEWS.wrapping_add(slot.wrapping_mul(0xC)).wrapping_add(4 * k));
        m.w32(m.r32(CAMERA).wrapping_add(7 + 4 * k), v);
    }
    m.w8(FLAGS_D5, m.r8(FLAGS_D5) | 2);
}

/// 784EE: a step back along the trail (its index down, -1 wrapping to
/// 1Fh): the camera put at it; [1940D5] bit 1 set.
pub fn trail_back(m: &mut Machine) {
    let mut i = m.r32(TRAIL_AT).wrapping_sub(1);
    m.w32(TRAIL_AT, i);
    if i == 0xFFFF_FFFF {
        i = 0x1F;
        m.w32(TRAIL_AT, i);
    }
    for k in 0..3u32 {
        let v = m.r32(TRAIL.wrapping_add(m.r32(TRAIL_AT).wrapping_mul(0xC)).wrapping_add(4 * k));
        m.w32(m.r32(CAMERA).wrapping_add(7 + 4 * k), v);
    }
    m.w8(FLAGS_D5, m.r8(FLAGS_D5) | 2);
}

/// 5D486: [1940D6] bit 6 flipped; turned on with a light held (the player
/// +1BBh), its sound (the word at 188208 by its kind +22h) played.
pub fn light(m: &mut Machine, h: &mut impl SupportHooks) {
    m.w8(FLAGS_D6, m.r8(FLAGS_D6) ^ 0x40);
    if m.r8(FLAGS_D6) & 0x40 == 0 {
        return;
    }
    let held = m.r32(m.r32(PLAYER).wrapping_add(0x1BB));
    if held == 0 {
        return;
    }
    let item = held.wrapping_add(0x47);
    let k = (m.r16(item.wrapping_add(0x22)) as u32).wrapping_mul(2);
    let id = m.r16(0x18_8208u32.wrapping_add(k)) as i16 as i32 as u32;
    let source = m.r32(0x19_5AA4);
    h.call(m, 0x6_9938, &[id, source, 0x64]);
}

/// 45F25: debug key: the message 1710D6; each of the [196710] records of
/// 5Ch from [19672C] with its word +1Dh at most 5Ah raised by 10; the key
/// [142314] let go.
pub fn raise_records(m: &mut Machine, h: &mut impl SupportHooks) {
    let mut p = m.r32(0x19_672C);
    h.call(m, 0x7_CBA1, &[0x17_10D6]);
    let mut i = 0u32;
    while (i as i32) < m.r32(0x19_6710) as i32 {
        let w = m.r16(p.wrapping_add(0x1D));
        if m.faulted() {
            return;
        }
        if (w as i16 as i32) <= 0x5A {
            m.w16(p.wrapping_add(0x1D), w.wrapping_add(10));
        }
        i += 1;
        p = p.wrapping_add(0x5C);
    }
    m.w8(0x14_2314, 0);
}

/// 45F8F: debug key: the message 1710EB; each of the player's 23h skills
/// (+9Dh, 6 bytes apart) not at 100 raised by one; the key [142315] let
/// go.
pub fn raise_skills(m: &mut Machine, h: &mut impl SupportHooks) {
    h.call(m, 0x7_CBA1, &[0x17_10EB]);
    for i in 0..0x23u32 {
        let at = m.r32(PLAYER).wrapping_add(i * 6).wrapping_add(0x9D);
        let w = m.r16(at);
        if (w as i16 as i32) != 0x64 {
            m.w16(at, w.wrapping_add(1));
        }
    }
    m.w8(0x14_2315, 0);
}

/// 7DE23: record `n` of the guild's file ([199764]) in a box (3EDF4, 5):
/// the box's settings first ([196271] 0, [19608F] 4, [196090] 5, [196091]
/// 0, [196033] 15h, [196034] 31h, the colour 92h).
pub fn guild_box(m: &mut Machine, h: &mut impl SupportHooks, n: u32) {
    m.w8(0x19_6271, 0);
    m.w8(0x19_608F, 4);
    m.w8(0x19_6090, 5);
    m.w8(0x19_6091, 0);
    m.w8(0x19_6033, 0x15);
    m.w8(0x19_6034, 0x31);
    m.w8(crate::screen::COLOUR, 0x92);
    let file = m.r32(0x19_9764);
    h.call(m, 0x3_EDF4, &[file, n as u16 as i16 as i32 as u32, 5]);
}
