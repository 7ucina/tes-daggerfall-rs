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
    /// The word 77960 returns when no branch sets it (its stack slot
    /// ebp-14h, left by whatever ran there before).
    fn stale(&mut self, _m: &mut Machine) -> u32 {
        crate::engine::noop(0x7_7960);
        0
    }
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

/// The mouse's position (XnGine's words).
const MOUSE_X: u32 = 0x12_AC04;
const MOUSE_Y: u32 = 0x12_AC06;

/// The pointer inside a hot box of words x0, y0, x1, y1 (signed, open at
/// every edge).
fn inside(m: &Machine, t: u32) -> bool {
    let (x, y) = (m.r16(MOUSE_X) as i16, m.r16(MOUSE_Y) as i16);
    x > m.r16(t) as i16
        && x < m.r16(t.wrapping_add(4)) as i16
        && y > m.r16(t.wrapping_add(2)) as i16
        && y < m.r16(t.wrapping_add(6)) as i16
}

/// The list popup's picture, its place and the list window.
const POPUP_PIC: u32 = 0x19_5AFC;
const POPUP_X: u32 = 0x19_5F40;
const POPUP_Y: u32 = 0x19_5F3E;
const POPUP_W: u32 = 0x19_5F42;
const POPUP_H: u32 = 0x19_5F3C;
const LIST: u32 = 0x19_5FF8;

/// 7D3CA: the list popup set up: its picture (the file 176A1A, loaded
/// once into [195AFC]) centred and kept at [195F40] x, [195F3E] y,
/// [195F42] w, [195F3C] h; the list window 195FF8 opened inside it
/// (8CA9A) and filled with `list`'s strings up to a 0 (8CCC8); [1940D4]
/// bit 2 set.
pub fn popup(m: &mut Machine, h: &mut impl SupportHooks, mut list: u32) {
    if m.r32(POPUP_PIC) == 0 {
        let p = h.call(m, 0x6_CB53, &[0x17_6A1A, 0]);
        m.w32(POPUP_PIC, p);
    }
    let pic = m.r32(POPUP_PIC);
    let x = 0xA0u32.wrapping_sub(m.r16(pic.wrapping_add(4)) as u32 >> 1) as u16;
    m.w16(POPUP_X, x);
    let y = 0x64u32.wrapping_sub(m.r16(pic.wrapping_add(6)) as u32 >> 1) as u16;
    m.w16(POPUP_Y, y);
    let w = m.r16(pic.wrapping_add(4));
    m.w16(POPUP_W, w);
    let hh = m.r16(pic.wrapping_add(6));
    m.w16(POPUP_H, hh);
    let (x, y) = (m.r16(POPUP_X), m.r16(POPUP_Y));
    let at = |v: u16, d: u16| v.wrapping_add(d) as i16 as i32 as u32;
    h.call(
        m,
        0x8_CA9A,
        &[
            LIST,
            at(x, 0x19),
            at(y, 0x1A),
            0x8C,
            0x49,
            at(x, 0xB3),
            at(y, 0xB),
            8,
            9,
            at(x, 0xB3),
            at(y, 0x6D),
            8,
            9,
            at(x, 0xB3),
            at(y, 0x16),
            9,
            0x53,
            0x92,
            0x92,
            0xF4,
            0x72,
            0,
        ],
    );
    while m.r32(list) != 0 {
        if m.faulted() {
            return;
        }
        let s = m.r32(list);
        list = list.wrapping_add(4);
        h.call(m, 0x8_CCC8, &[LIST, s, 0]);
    }
    m.w8(0x19_40D4, m.r8(0x19_40D4) | 4);
}

/// 7D5D9: the list popup shown (its picture's pixels, +0Ch, by 144F68)
/// and run (7D53F); its answer.
pub fn popup_run(m: &mut Machine, h: &mut impl SupportHooks) -> u32 {
    let w = |m: &Machine, a: u32| m.r16(a) as i16 as i32 as u32;
    let pixels = m.r32(POPUP_PIC).wrapping_add(0xC);
    let (x, y, ww, hh) = (w(m, POPUP_X), w(m, POPUP_Y), w(m, POPUP_W), w(m, POPUP_H));
    h.call(m, 0x14_4F68, &[x, y, ww, hh, pixels]);
    h.call(m, 0x7_D53F, &[LIST])
}

/// 7E350: of the building record `rec` (0: the one the camera stands in,
/// 7DF35), its byte +8 when flagged (+0Fh bit 0) and its dword +2 is past
/// [195BF4]; 0 otherwise.
pub fn building_byte(m: &mut Machine, rec: u32) -> u32 {
    let b = if rec == 0 { crate::encounter::building(m, m.r32(CAMERA)) } else { rec };
    if b == 0 {
        return 0;
    }
    if m.r8(b.wrapping_add(0xF)) & 1 != 0 && m.r32(b.wrapping_add(2)) > m.r32(0x19_5BF4) {
        m.r8(b.wrapping_add(8)) as u32
    } else {
        0
    }
}

/// 7E441: the nearest marker's byte: up the camera's parents (+43h) to a
/// kind 1 or one flagged +15h bit 0; if that is a 2Bh block, its first
/// 2Bh child's marker list (+47h: count byte +2, list +0Dh of 10h each:
/// x, y, z, value) searched for the one nearest the camera (C7FD9 across,
/// then C7FF4 with the height): its value's low byte (the second with
/// `which` 2).
pub fn nearest_marker(m: &mut Machine, which: u32) -> u32 {
    let cam = m.r32(CAMERA);
    let mut p = m.r32(cam.wrapping_add(0x43));
    while m.r8(p) != 1 && m.r16(p.wrapping_add(0x15)) & 1 == 0 {
        if m.faulted() {
            return 0;
        }
        p = m.r32(p.wrapping_add(0x43));
    }
    if m.r8(p) != 0x2B {
        return 0;
    }
    let d = |m: &Machine, k: u32| m.r32(cam.wrapping_add(k)).wrapping_sub(m.r32(p.wrapping_add(k)));
    let (dx, dy, dz) = (d(m, 7), d(m, 0xB), d(m, 0xF));
    let shift = if which == 2 { 8 } else { 0 };
    let mut c = m.r32(p.wrapping_add(0x3F));
    while m.r8(c) != 0x2B {
        if m.faulted() {
            return 0;
        }
        c = m.r32(c.wrapping_add(0x37));
    }
    let b = c.wrapping_add(0x47);
    let mut q = m.r32(b.wrapping_add(0xD));
    let mut best = 0x186A0i32;
    let mut res = 0;
    let mut i = 0i32;
    while (m.r8(b.wrapping_add(2)) as i32) > i {
        if m.faulted() {
            return 0;
        }
        let a = crate::attack::across(dx, dz, m.r32(q), m.r32(q.wrapping_add(8)));
        let v = crate::attack::with_height(m.r32(q.wrapping_add(4)).wrapping_sub(dy), a) as i32;
        if v < best {
            best = v;
            res = (m.r32(q.wrapping_add(0xC)) as i32 >> shift) as u32 & 0xFF;
        }
        i += 1;
        q = q.wrapping_add(0x10);
    }
    res
}

/// 7EC8F: of `count` hot boxes (0Ch apart from `boxes`), each the pointer
/// is in has its string from `texts` drawn centred at (x, y) (7CA1F,
/// colours 91h and 9Ch).
pub fn hot_texts(m: &mut Machine, h: &mut impl SupportHooks, x: u32, y: u32, count: u32, boxes: u32, texts: u32) {
    let mut i = 0u32;
    while (i as i32) < count as i32 {
        if m.faulted() {
            return;
        }
        if inside(m, boxes.wrapping_add(i.wrapping_mul(0xC))) {
            let s = m.r32(texts.wrapping_add(i << 2));
            h.call(m, 0x7_CA1F, &[s, x as u16 as i16 as i32 as u32, y as u16 as i16 as i32 as u32, 0x91, 0x9C]);
        }
        i += 1;
    }
}

/// The icons' hot boxes (the routine at +8) and the one pressed.
pub const ICONS: u32 = 0x18_5C58;
const PRESSED: u32 = 0x19_9D70;

/// 5D2DE: the icons' clicks (unless [195E7A] is 1 with [195E7F] 0): over
/// the 11 hot boxes at 185C58, a press (`up` 0) on one remembers it in
/// [199D70]; a let-go (`up` nonzero) on the one remembered plays sound
/// CBh, runs its routine with [196279] and forgets it (FFh).
pub fn icon_click(m: &mut Machine, h: &mut impl SupportHooks, up: u32) {
    if m.r8(0x19_5E7A) == 1 && m.r8(0x19_5E7F) == 0 {
        return;
    }
    for i in 0..0xBu32 {
        let t = ICONS + i * 0xC;
        if !inside(m, t) {
            continue;
        }
        if up != 0 && m.r8(PRESSED) as u32 == i {
            let cam = m.r32(CAMERA);
            h.call(m, 0x6_9938, &[0xCB, cam, 0x64]);
            let f = m.r32(t + 8);
            let a = m.r8(0x19_6279) as u32;
            h.call(m, f, &[a]);
            m.w8(PRESSED, 0xFF);
            return;
        }
        if up == 0 {
            m.w8(PRESSED, i as u8);
        }
    }
}

/// 80727: [C5400] 8; [1A5AF4] minus [1A5B2C] * 64 * [1A5AFC] * [195AB0]
/// / 1000 / 256; [178A01] scaled by [1A5B2E] / 256 (each division toward
/// 0).
pub fn scale_view(m: &mut Machine) {
    m.w32(0xC_5400, 8);
    let a = ((m.r16(0x1A_5B2C) as i16 as i32) << 6).wrapping_mul(m.r32(0x1A_5AFC) as i32);
    let q = (m.r32(0x19_5AB0) as i32).wrapping_mul(a) / 1000;
    m.w32(0x1A_5AF4, (q / 256).wrapping_neg() as u32);
    let v = (m.r16(0x1A_5B2E) as i16 as i32).wrapping_mul(m.r16(0x17_8A01) as i16 as i32);
    m.w16(0x17_8A01, (v / 256) as u16);
}

/// 45E45: of the [196A8C] entries of 6 bytes at [196A90], the first whose
/// word +4 is `id`'s; 0 when none.
pub fn find_entry(m: &mut Machine, id: u32) -> u32 {
    let mut t = m.r32(0x19_6A90);
    let mut i = 0i32;
    while i < m.r32(0x19_6A8C) as i32 {
        if m.faulted() {
            return 0;
        }
        if id as u16 == m.r16(t.wrapping_add(4)) {
            return t;
        }
        i += 1;
        t = t.wrapping_add(6);
    }
    0
}

/// 46114: a walk's visit: a kind 20h object at height (+0Bh) -1300 to
/// -1200 nearer (C7FD9 across) to the point (298h, 7F3h) off the player
/// object ([195AC4]) than [199718] becomes the nearest ([199714]).
pub fn nearer_20(m: &mut Machine, o: u32) {
    if m.r8(o) != 0x20 {
        return;
    }
    let y = m.r32(o.wrapping_add(0xB)) as i32;
    if !(-1300..=-1200).contains(&y) {
        return;
    }
    let p = m.r32(0x19_5AC4);
    let z1 = m.r32(p.wrapping_add(0xF)).wrapping_add(0x7F3);
    let x1 = m.r32(p.wrapping_add(7)).wrapping_add(0x298);
    let d = crate::attack::across(m.r32(o.wrapping_add(7)), m.r32(o.wrapping_add(0xF)), x1, z1);
    if (d as i32) < m.r32(0x19_9718) as i32 {
        m.w32(0x19_9714, o);
        m.w32(0x19_9718, d);
    }
}

/// 77960: an object placed by the place kind [1789FA]: 1 by 76FF2 when
/// the player object's +1Bh word is FFFFh, else 7716B; 2 by 77412; 3 by
/// 777B8; other kinds leave the answer unset (`stale`). A 0 answer zeroes
/// the object's position.
pub fn place(m: &mut Machine, h: &mut impl SupportHooks, o: u32, a: u32, b: u32) -> u32 {
    let r = match m.r8(0x17_89FA) {
        1 => {
            if m.r16(m.r32(0x19_5AC4).wrapping_add(0x1B)) == 0xFFFF {
                h.call(m, 0x7_6FF2, &[o])
            } else {
                h.call(m, 0x7_716B, &[o, a, b])
            }
        }
        2 => h.call(m, 0x7_7412, &[o]),
        3 => h.call(m, 0x7_77B8, &[o, a, b]),
        _ => h.stale(m),
    };
    if r == 0 {
        m.w32(o.wrapping_add(0xF), 0);
        m.w32(o.wrapping_add(0xB), 0);
        m.w32(o.wrapping_add(7), 0);
    }
    r
}

/// 7567B(_, o): a container clicked: [1940D4] bit 1 cleared, its first
/// content (+3Fh) flagged +15h bit 0, its window opened (922F6, 3, 7).
pub fn open_container(m: &mut Machine, h: &mut impl SupportHooks, _a: u32, o: u32) {
    m.w8(0x19_40D4, m.r8(0x19_40D4) & 0xFD);
    let c = m.r32(o.wrapping_add(0x3F));
    if c != 0 {
        m.w8(c.wrapping_add(0x15), m.r8(c.wrapping_add(0x15)) | 1);
    }
    h.call(m, 0x9_22F6, &[o, 3, 7]);
}

/// 757C9: a walk's visit counting kind 2 objects in [190BE4].
pub fn count_items(m: &mut Machine, o: u32) {
    if m.r8(o) == 2 {
        m.w32(0x19_0BE4, m.r32(0x19_0BE4).wrapping_add(1));
    }
}

/// 76503: a click passed on (7653C) unless the mode [196276] is past 3.
pub fn click_low_modes(m: &mut Machine, h: &mut impl SupportHooks, a: u32, b: u32) {
    if m.r8(0x19_6276) <= 3 {
        h.call(m, 0x7_653C, &[a, b]);
    }
}

/// The camera's position words (+7 x, +0Bh y, +0Fh z).
fn at(m: &Machine, o: u32) -> (u32, u32, u32) {
    (m.r32(o.wrapping_add(7)), m.r32(o.wrapping_add(0xB)), m.r32(o.wrapping_add(0xF)))
}

/// `o` put at the camera plus (dx, dz), on the ground there (14B45B).
fn beside_camera(m: &mut Machine, h: &mut impl SupportHooks, o: u32, dx: u32, dz: u32) {
    let (cx, _, _) = at(m, m.r32(CAMERA));
    m.w32(o.wrapping_add(7), cx.wrapping_add(dx));
    let (_, _, cz) = at(m, m.r32(CAMERA));
    m.w32(o.wrapping_add(0xF), cz.wrapping_add(dz));
    let (x, _, z) = at(m, o);
    let y = h.call(m, 0x14_B45B, &[x, z]);
    m.w32(o.wrapping_add(0xB), y);
}

/// 76FF2(o): `o` put 1EF..2EFh (7D6AE(1, 200h) + [CEA24] - 100h) out from
/// the camera, its heading within 2Dh either way (the camera's +3 word +
/// rand % 5Ah - 2Dh, 11 bits): 1. (A second way, a 50-try search, is
/// never reached: its guard compares a counter just set to 0.)
pub fn place_ahead(m: &mut Machine, h: &mut impl SupportHooks, o: u32) -> u32 {
    let heading = m.r16(m.r32(CAMERA).wrapping_add(3)) as i16 as i32;
    let r = crate::random::rand(m) as i32;
    let angle = ((r % 0x5A).wrapping_add(heading).wrapping_sub(0x2D) as u32) & 0x7FF;
    let d = crate::random::range(m, 1, 0x200).unwrap_or(1) as u32;
    let d = d.wrapping_add(m.r32(0xC_EA24)).wrapping_sub(0x100);
    let (dx, dz) = crate::ai::polar(m, angle, d);
    beside_camera(m, h, o, dx, dz);
    1
}

/// The ring's table (1A4CA0: x, y, z, 0Ch each) and its count.
const RING: u32 = 0x1A_4CA0;
const RING_COUNT: u32 = 0x1A_4FB8;

/// 7716B(o, lo, hi): `o` put somewhere `lo`..`hi` (80h..C18h for `lo` 0)
/// from the camera a person may stand (4083A, relative to the player
/// object [195AC4]): 50 tries at random headings; then, with 20 or more
/// in the ring [1A4FB8], 20 tries of its points (rand % 20h) strictly
/// between `lo` and `hi` across (C7FD9) from the camera (4083A at the
/// point itself). 1 placed, else 0.
pub fn place_near(m: &mut Machine, h: &mut impl SupportHooks, o: u32, lo: u32, hi: u32) -> u32 {
    let (lo, hi) = if lo == 0 { (0x80, 0xC18) } else { (lo, hi) };
    for _ in 0..0x32 {
        let d = crate::random::range(m, lo as i32, hi as i32).unwrap_or(lo as i32) as u32;
        let angle = ((crate::random::rand(m) as i32) % 0x800) as u32;
        let (dx, dz) = crate::ai::polar(m, angle, d);
        beside_camera(m, h, o, dx, dz);
        let p = m.r32(0x19_5AC4);
        let (x, _, z) = at(m, o);
        let (px, _, pz) = at(m, p);
        if h.call(m, 0x4_083A, &[o, x.wrapping_sub(px), z.wrapping_sub(pz)]) != 0 {
            return 1;
        }
    }
    if (m.r32(RING_COUNT) as i32) < 0x14 {
        return 0;
    }
    for _ in 0..0x14 {
        let k = ((crate::random::rand(m) as i32) % 0x20) as u32;
        let e = RING.wrapping_add(k * 0xC);
        let (cx, _, cz) = at(m, m.r32(CAMERA));
        let d = crate::attack::across(cx, cz, m.r32(e), m.r32(e + 8)) as i32;
        if d <= lo as i32 || d >= hi as i32 {
            continue;
        }
        m.w32(o.wrapping_add(7), m.r32(e));
        m.w32(o.wrapping_add(0xB), m.r32(e + 4));
        m.w32(o.wrapping_add(0xF), m.r32(e + 8));
        let (x, _, z) = at(m, o);
        if h.call(m, 0x4_083A, &[o, x, z]) != 0 {
            return 1;
        }
    }
    0
}

/// 76E98(o): 1 when `o` is in front of the camera: [19629D] clear, in
/// sight (23C72 from the camera), and its heading (+3) within 190h of the
/// camera's bearing to it (C808D, 62EF7).
pub fn in_front(m: &mut Machine, h: &mut impl SupportHooks, o: u32) -> Option<u32> {
    if m.r8(0x19_629D) != 0 {
        return Some(0);
    }
    let cam = m.r32(CAMERA);
    if h.call(m, 0x2_3C72, &[cam, o]) == 0 {
        return Some(0);
    }
    let (cx, _, cz) = at(m, m.r32(CAMERA));
    let (x, _, z) = at(m, o);
    let b = crate::text::heading(m, cx, cz, x, z)?;
    let mut side = 0;
    let d = crate::attack::turn(m.r16(o.wrapping_add(3)) as i16 as i32 as u32, b, &mut side);
    Some(((d as i32) < 0x190) as u32)
}

/// 77412(o): `o` put at a kind-6 marker of the camera's block (+43h's
/// +3Fh): from a random one (rand % the count, 9A663 / 9A0A0) on, the
/// first within 40h in height of the camera, over 50h across from it and
/// not in front of it (76E98); then the first more than 40h off in
/// height likewise; else the one it started from. 0 with no markers.
pub fn place_at_marker(m: &mut Machine, h: &mut impl SupportHooks, o: u32) -> Option<u32> {
    let root = |m: &Machine| m.r32(m.r32(m.r32(CAMERA).wrapping_add(0x43)).wrapping_add(0x3F));
    let r0 = root(m);
    let n = crate::objcode::count(m, r0, 6);
    if n == 0 {
        return Some(0);
    }
    let start = crate::random::rem0(crate::random::rand(m) as i32, n as i32) as u32;
    let mut k = start;
    for near in [true, false] {
        for _ in 0..n as i32 {
            let r0 = root(m);
            let p = crate::objcode::nth(m, r0, 6, k);
            let (_, cy, _) = at(m, m.r32(CAMERA));
            let gap = (cy.wrapping_sub(m.r32(p.wrapping_add(0xB))) as i32).wrapping_abs();
            let level = if near { gap < 0x40 } else { gap > 0x40 };
            if level {
                let (cx, _, cz) = at(m, m.r32(CAMERA));
                let (px, _, pz) = at(m, p);
                if crate::attack::across(cx, cz, px, pz) as i32 > 0x50 && in_front(m, h, o)? == 0 {
                    let (px, py, pz) = at(m, p);
                    m.w32(o.wrapping_add(7), px);
                    m.w32(o.wrapping_add(0xF), pz);
                    m.w32(o.wrapping_add(0xB), py);
                    return Some(1);
                }
            }
            k = crate::random::rem0(k.wrapping_add(1) as i32, n as i32) as u32;
        }
    }
    let r0 = root(m);
    let p = crate::objcode::nth(m, r0, 6, k);
    let (px, py, pz) = at(m, p);
    m.w32(o.wrapping_add(7), px);
    m.w32(o.wrapping_add(0xF), pz);
    m.w32(o.wrapping_add(0xB), py);
    Some(1)
}

/// 97D5A / 97D7C / 97D9E / 97DC0: the inventory's tab buttons, each
/// setting the tab [195D44] to 1..4 (`tab`). (93ECD, a button with no
/// effect, does nothing.)
pub fn inventory_tab(m: &mut Machine, tab: u32) {
    m.w32(0x19_5D44, tab);
}

/// 7DE82(a, text): a message built and shown: [12B508] 92h; the call site
/// (support.c, 262h) noted, "%s : ..." (176A27) printed with `text` into
/// [195C44] + D6D8h, a NUL put past the one ending it (the string's
/// length + 1), 8C4E4(a) and the box 3EC2A(the text, 2).
pub fn message_box(m: &mut Machine, h: &mut impl SupportHooks, a: u32, text: u32) -> Option<()> {
    m.w8(0x12_B508, 0x92);
    let buf = m.r32(0x19_5C44).wrapping_add(0xD6D8);
    crate::heap::mc_site(m, 0x17_6A10, 0x262);
    crate::printf::sprintf_args(m, buf, 0x17_6A27, &[text])?;
    let end = crate::cstring::strlen(m, buf).wrapping_add(buf);
    m.w8(end.wrapping_add(1), 0);
    if m.faulted() {
        return None;
    }
    h.call(m, 0x8_C4E4, &[a]);
    h.call(m, 0x3_EC2A, &[buf, 2]);
    Some(())
}
