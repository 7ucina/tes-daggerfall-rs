//! The options screen's buttons and sub-screens (options.c 4374C..44CA0):
//! the ten handlers of the options screen (the table at 17B790: save and
//! load, quit, the three sliders, the two check boxes, the controls
//! screen, close), the controls screen 43CD6 (42 buttons at 17B808: the 38
//! bindings at [195EB0], each assigned by 43990, the joystick and details
//! screens, defaults and done), the details screen 43F9C (7 buttons at
//! 17BA0C: the mouse's two sensitivities, the detail level, ...) and the
//! joystick screen 445B5 (6 buttons at 17BA60: on/off, calibration 449D8,
//! the three speeds).
//!
//! What the screens reach by address goes to [`OptScreenHooks::call`]:
//! 434F2 (the options screen closed), 7B222, 7DDC9, 4FF57, 698AF, 12A2D0,
//! 12A274, 6CB53 (a file loaded: its name and 0; the block returned),
//! 12B136 (the mouse read), 8059B, 69938 (sound, source, volume), CDD81
//! (the frame shown; the hook may stop the machine, bound_stop, where the
//! original runs on for ever), 152D00, 152C40, CE88D, CE8A0 (the two
//! sensitivities written to their bytes by the hook), 6CE0D, A0B42
//! (handle, buffer, size), 9DEA7, 3EC2A, and the spin on escape 43E0F
//! (the keyboard interrupt letting it go).
use crate::machine::Machine;
use crate::{cstring, heap, input, screen};

pub trait OptScreenHooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

const MOUSE: u32 = 0x12_AC00;
const MOUSE_X: u32 = 0x12_AC04;
const MOUSE_Y: u32 = 0x12_AC06;
const HELD: u32 = 0x19_6279;
const SETTINGS: u32 = 0x19_5BF8;
const SOUND_SOURCE: u32 = 0x19_5AA4;
const BOX_ANSWER: u32 = 0x19_6271;
const OPTIONS_C: u32 = 0x17_0EE8;
const FREED: u32 = 0x9797_9797;
/// The controls' saved block (36h bytes): [195E7A] the free-look flag,
/// [195E7B] the detail (7Fh) and its high bit, [195E7C] and [195E7D] the
/// mouse's sensitivities, [195E7E] the joystick flag, the word [195E80]
/// the joystick's speed, 195E82.. 2Eh bytes of XnGine's 152A04..
pub const CTRL: u32 = 0x19_5E7A;
/// The 26h bindings, a key (or 200..D4h a mouse or joystick input) each.
pub const BINDS: u32 = 0x19_5EB0;
const DEFAULT_BINDS: u32 = 0x18_484C;
/// The controls screen's second picture (CNFG00I1.IMG), and the options
/// screen's saved screen the other sub-screens draw over.
pub const PICTURE2: u32 = 0x19_9708;
const SAVED: u32 = 0x19_9710;
/// The details' and joystick's second and third pictures.
pub const PIC_B: u32 = 0x19_5B5C;
pub const PIC_C: u32 = 0x19_5B60;
/// The buttons: x0, y0, x1, y1 (signed words) and a handler, 0Ch bytes.
pub const CONTROLS: u32 = 0x17_B808;
pub const DETAILS: u32 = 0x17_BA0C;
pub const JOYSTICK: u32 = 0x17_BA60;
const KEY_NAMES: u32 = 0x18_46FC;
const INPUT_NAMES: u32 = 0x17_B41C;
const JOY_ON: u32 = 0x15_2A02;
const JOY_X: u32 = 0x15_2A20;
const JOY_Y: u32 = 0x15_2A24;
/// The spin on escape after the controls screen.
pub const SPIN_CONTROLS: u32 = 0x4_3E0F;

fn word(m: &Machine, a: u32) -> i16 {
    m.r16(a) as i16
}

/// Whether the mouse is strictly inside button `i` of `table`.
fn inside(m: &Machine, table: u32, i: u32) -> bool {
    let b = table + i * 0xC;
    let (x, y) = (word(m, MOUSE_X), word(m, MOUSE_Y));
    word(m, b) < x && x < word(m, b + 4) && word(m, b + 2) < y && y < word(m, b + 6)
}

/// 12B136 until the mouse's buttons are let go.
fn mouse_release(m: &mut Machine, h: &mut impl OptScreenHooks) -> Option<()> {
    while m.r8(MOUSE) != 0 {
        h.call(m, 0x12_B136, &[]);
        if m.stopped() {
            return None;
        }
    }
    Some(())
}

/// CDD81, the frame shown: None where the hook stopped the machine.
fn shown(m: &mut Machine, h: &mut impl OptScreenHooks) -> Option<()> {
    h.call(m, 0xC_DD81, &[0]);
    (!m.stopped()).then_some(())
}

/// A picture freed unless 0 or already freed; the variable's new value.
fn free(m: &mut Machine, p: u32, line: u32) -> u32 {
    if p != 0 && p != FREED {
        heap::release(m, p, OPTIONS_C, line);
        return FREED;
    }
    p
}

fn blit_picture(m: &mut Machine, p: u32) -> Option<()> {
    let (x, y, w, hh) = (m.r16(p) as i32, m.r16(p + 2) as i32, m.r16(p + 4) as i32, m.r16(p + 6) as i32);
    screen::blit(m, x, y, w, hh, p.wrapping_add(0xC))
}

/// 4374C / 43783: the options screen closed (434F2), 7B222 with
/// `restart`, and the mouse let go.
pub fn save_load(m: &mut Machine, h: &mut impl OptScreenHooks, restart: u32) -> Option<()> {
    h.call(m, 0x4_34F2, &[]);
    h.call(m, 0x7_B222, &[restart]);
    mouse_release(m, h)
}

/// 437B7: the quit question (7DDC9, record 42Dh); answered 1, the options
/// screen closed and 4FF57(0).
pub fn quit(m: &mut Machine, h: &mut impl OptScreenHooks) {
    h.call(m, 0x7_DDC9, &[0x42D]);
    if m.r8(BOX_ANSWER) == 1 {
        h.call(m, 0x4_34F2, &[]);
        h.call(m, 0x4_FF57, &[0]);
    }
}

/// 43883: a slider's value from the mouse's x: (x * 80h - 2D80h) / 6Ch,
/// toward 0, held to 0..7Fh.
pub fn slider_value(m: &Machine) -> u32 {
    let x = word(m, MOUSE_X) as i32;
    ((x << 7).wrapping_sub(0x2D80) / 0x6C).clamp(0, 0x7F) as u32
}

/// 437F1, 43818, 4384D: the three sliders: the settings' word +2; +4,
/// then 698AF with it (the volume); the high byte of +0.
pub fn slider(m: &mut Machine, h: &mut impl OptScreenHooks, which: u32) {
    let v = slider_value(m);
    let set = m.r32(SETTINGS);
    match which {
        0 => m.w16(set.wrapping_add(2), v as u16),
        1 => {
            m.w16(set.wrapping_add(4), v as u16);
            let set = m.r32(SETTINGS);
            let w = m.r16(set.wrapping_add(4)) as i16 as i32 as u32;
            h.call(m, 0x6_98AF, &[w]);
        }
        _ => {
            let low = m.r16(set) & 0xFF;
            m.w16(set, ((v << 8) as u16) | low);
        }
    }
}

/// 438DF: the first check box toggled (bit 0); XnGine's view 12A2D0 and
/// 12A274 set from it.
pub fn check_view(m: &mut Machine, h: &mut impl OptScreenHooks) {
    let set = m.r32(SETTINGS);
    m.w8(set, m.r8(set) ^ 1);
    let set = m.r32(SETTINGS);
    if m.r16(set) & 1 != 0 {
        h.call(m, 0x12_A2D0, &[0xA0, 0x64, 0xA0, 0x64]);
    } else {
        h.call(m, 0x12_A2D0, &[0xA0, 0x4D, 0xA0, 0x4D]);
    }
    h.call(m, 0x12_A274, &[0xC8, 0xB4]);
}

/// 43958: the second check box toggled (bit 1).
pub fn check_two(m: &mut Machine) {
    let set = m.r32(SETTINGS);
    m.w8(set, m.r8(set) ^ 2);
}

/// 44CA0: whether binding `i` is also some other binding's.
pub fn duplicate(m: &Machine, i: u32) -> bool {
    let v = m.r8(BINDS.wrapping_add(i));
    (0..0x26u32).any(|k| k != i && v == m.r8(BINDS + k))
}

/// 43EDA: done: with no binding twice, 1; otherwise the box 3EC2A
/// ("You have multiple assignments...") and 0.
pub fn done(m: &mut Machine, h: &mut impl OptScreenHooks) -> u32 {
    for i in 0..0x26u32 {
        for k in 0..0x26u32 {
            if i != k && m.r8(BINDS + i) == m.r8(BINDS + k) {
                h.call(m, 0x3_EC2A, &[0x17_0F0C, 1]);
                return 0;
            }
        }
    }
    1
}

/// 43F64: the default bindings copied back; the copy's result returned.
pub fn defaults(m: &mut Machine) -> u32 {
    cstring::memcpy_at(m, BINDS, DEFAULT_BINDS, 0x26, OPTIONS_C, 0x1B0, 0x26)
}

/// 43B55: the controls screen drawn: CNFG00I0.IMG (`pic`, a whole
/// screen) copied over the screen, CNFG00I1.IMG on it with free look on,
/// then each binding but `skip`'s name centred in its button (in F4h when
/// another binding has it too, 92h otherwise).
pub fn draw_controls(m: &mut Machine, skip: u32, pic: u32) -> Option<()> {
    cstring::memcpy_at(m, m.r32(screen::SCREEN), pic, 0xFA00, OPTIONS_C, 0x163, 4);
    if m.faulted() {
        return None;
    }
    if m.r8(CTRL) == 1 {
        blit_picture(m, m.r32(PICTURE2))?;
    }
    for i in 0..0x26u32 {
        if i == skip {
            continue;
        }
        m.w8(screen::COLOUR, if duplicate(m, i) { 0xF4 } else { 0x92 });
        let b = CONTROLS + i * 0xC;
        let y = word(m, b + 2) as i32 + 2;
        let sum = word(m, b + 4) as i32 + word(m, b) as i32;
        let x = (sum - (sum >> 31)) >> 1;
        let key = m.r8(BINDS + i) as u32;
        let s = if key < 0xC8 { m.r32(KEY_NAMES + key * 4) } else { m.r32(INPUT_NAMES + key * 4) };
        screen::text_centred(m, x, y, s)?;
        if m.faulted() {
            return None;
        }
    }
    Some(())
}

/// 43990: binding `i` assigned: the keys cleared, the mouse let go; then
/// each frame the first key down (escape, 1, leaves the binding as it
/// was; 0 and 44h are ignored), else with the joystick on its buttons
/// (C8h, C9h) or, for the first six bindings, a push past 800h on its axes
/// (CCh..CFh), else the mouse's buttons (CAh, CBh, D4h); the screen drawn
/// without the binding between. Returns 0.
pub fn assign(m: &mut Machine, h: &mut impl OptScreenHooks, i: u32, pic: u32) -> Option<u32> {
    let mut got: i32 = -1;
    cstring::memset_at(m, input::KEYS, 0, 0x80, OPTIONS_C, 0x114, 0x80);
    if m.faulted() {
        return None;
    }
    mouse_release(m, h)?;
    loop {
        if got != -1 {
            m.w8(BINDS.wrapping_add(i), got as u8);
            return Some(0);
        }
        let found = (0..0x80u32).find(|&k| m.r8(input::KEYS + k) != 0);
        if let Some(k) = found {
            got = k as i32;
            if got == 1 {
                return Some(0);
            }
            if got < 2 || got == 0x44 {
                got = -1;
            }
        } else if m.r8(JOY_ON) == 1 {
            h.call(m, 0x15_2D00, &[]);
            if m.r8(0x15_2A30) != 0 {
                got = 0xC8;
            } else if m.r8(0x15_2A31) != 0 {
                got = 0xC9;
            } else if (i as i32) < 6 {
                let (jx, jy) = (m.r32(JOY_X) as i32, m.r32(JOY_Y) as i32);
                if jx.wrapping_abs() > 0x800 {
                    got = if jx < 0 { 0xCC } else { 0xCD };
                } else if jy.wrapping_abs() > 0x800 {
                    got = if jy < 0 { 0xCE } else { 0xCF };
                }
            }
        }
        if got == -1 {
            h.call(m, 0x12_B136, &[]);
            if m.stopped() {
                return None;
            }
            let b = m.r8(MOUSE);
            if b & 1 != 0 {
                got = 0xCA;
            } else if b & 2 != 0 {
                got = 0xCB;
            } else if b & 4 != 0 {
                got = 0xD4;
            }
        }
        draw_controls(m, i, pic)?;
        shown(m, h)?;
    }
}

/// A sub-screen's loop (43F9C, 445B5): until a handler answers nonzero,
/// the held buttons noted, the mouse read, the screen drawn (`draw`),
/// 8059B; a click (with nothing held before) on each of the `n` buttons of
/// `table` (exclusive) sounds CBh and runs its handler with its number and
/// `edx`; the frame shown.
fn sub_loop(
    m: &mut Machine,
    h: &mut impl OptScreenHooks,
    table: u32,
    n: u32,
    edx: impl Fn(u32) -> u32,
    mut draw: impl FnMut(&mut Machine) -> Option<()>,
) -> Option<()> {
    let mut answer = 0;
    while answer == 0 {
        m.w8(HELD, m.r8(MOUSE));
        h.call(m, 0x12_B136, &[]);
        if m.stopped() {
            return None;
        }
        draw(m)?;
        h.call(m, 0x8_059B, &[]);
        if m.r8(MOUSE) != 0 && m.r8(HELD) == 0 {
            for i in 0..n {
                if inside(m, table, i) {
                    let source = m.r32(SOUND_SOURCE);
                    h.call(m, 0x6_9938, &[0xCB, source, 0x64]);
                    let addr = m.r32(table + i * 0xC + 8);
                    answer = run(m, h, addr, i, edx(i))?;
                }
            }
        }
        shown(m, h)?;
    }
    Some(())
}

/// 43CD6: the controls screen: CNFG00I0.IMG and CNFG00I1.IMG loaded; the
/// loop until a handler answers, or escape is down and 43EDA finds no
/// binding twice; escape waited out (43E0F), the pictures freed, the
/// joystick's settings (152A04, 2Eh bytes) copied into the block and the
/// block and the bindings written to the controls file (6CE0D, A0B42
/// twice, 9DEA7).
pub fn controls(m: &mut Machine, h: &mut impl OptScreenHooks) -> Option<u32> {
    let pic = h.call(m, 0x6_CB53, &[0x17_0EF2, 0]);
    let p2 = h.call(m, 0x6_CB53, &[0x17_0EFF, 0]);
    m.w32(PICTURE2, p2);
    let mut answer = 0;
    loop {
        if answer != 0 {
            break;
        }
        if m.r8(input::KEYS + 1) != 0 && done(m, h) != 0 {
            break;
        }
        if m.stopped() {
            return None;
        }
        m.w8(HELD, m.r8(MOUSE));
        h.call(m, 0x12_B136, &[]);
        if m.stopped() {
            return None;
        }
        draw_controls(m, 0xFFFF_FFFF, pic)?;
        h.call(m, 0x8_059B, &[]);
        if m.r8(MOUSE) != 0 && m.r8(HELD) == 0 {
            for i in 0..0x2Au32 {
                if inside(m, CONTROLS, i) {
                    let source = m.r32(SOUND_SOURCE);
                    h.call(m, 0x6_9938, &[0xCB, source, 0x64]);
                    let addr = m.r32(CONTROLS + i * 0xC + 8);
                    answer = run(m, h, addr, i, pic)?;
                }
            }
        }
        shown(m, h)?;
    }
    while m.r8(input::KEYS + 1) != 0 {
        h.call(m, SPIN_CONTROLS, &[]);
        if m.r8(input::KEYS + 1) != 0 {
            // left down the original spins for ever
            m.bound_stop();
            return None;
        }
    }
    free(m, pic, 0x191);
    let p2 = m.r32(PICTURE2);
    if p2 != 0 && p2 != FREED {
        heap::release(m, p2, OPTIONS_C, 0x192);
        m.w32(PICTURE2, FREED);
    }
    let name = m.r32(0x17_88E4);
    let file = h.call(m, 0x6_CE0D, &[name]);
    cstring::memcpy_at(m, 0x19_5E82, 0x15_2A04, 0x2E, OPTIONS_C, 0x195, 4);
    if m.faulted() {
        return None;
    }
    h.call(m, 0xA_0B42, &[file, CTRL, 0x36]);
    h.call(m, 0xA_0B42, &[file, BINDS, 0x26]);
    Some(h.call(m, 0x9_DEA7, &[file]))
}

/// 441B6: the details screen drawn over the options screen's saved
/// screen: CNFG01I0.IMG (`pic`), the free-look mark (5 x 5 in F6h at 86h
/// or DCh, 2Fh), the two sensitivities' and the detail's ticks
/// (CNFG02I0.IMG every 7 from 8Bh at y 6Ch, 79h, 86h) and, with the
/// detail's high bit, CNFG03I0.IMG.
pub fn draw_details(m: &mut Machine, pic: u32) -> Option<()> {
    cstring::memcpy_at(m, m.r32(screen::SCREEN), m.r32(SAVED), 0xFA00, OPTIONS_C, 0x1E0, 4);
    if m.faulted() {
        return None;
    }
    blit_picture(m, pic)?;
    m.w8(screen::COLOUR, 0xF6);
    let x = if m.r8(CTRL) == 0 { 0x86 } else { 0xDC };
    screen::fill(m, x, 0x2F, 5, 5)?;
    for (n, y) in [(m.r8(CTRL + 2) as i32, 0x6C), (m.r8(CTRL + 3) as i32, 0x79), ((m.r8(CTRL + 1) & 0x7F) as i32, 0x86)] {
        for k in 0..n {
            let tick = m.r32(PIC_B);
            let (w, hh) = (m.r16(tick.wrapping_add(4)) as i32, m.r16(tick.wrapping_add(6)) as i32);
            screen::blit(m, k * 7 + 0x8B, y, w, hh, tick.wrapping_add(0xC))?;
        }
    }
    if m.r8(CTRL + 1) & 0x80 != 0 {
        blit_picture(m, m.r32(PIC_C))?;
    }
    Some(())
}

/// 4441B / 4449C: a sensitivity from the mouse's x ((x - 8Bh) / 6 + 1,
/// held to 1..0Fh), then XnGine's sensitivities set (CE88D) to both times 6.
pub fn sensitivity(m: &mut Machine, h: &mut impl OptScreenHooks, which: u32) -> u32 {
    let x = word(m, MOUSE_X) as i32 - 0x8B;
    let v = ((x / 6 + 1) as u8).clamp(1, 0xF);
    m.w8(CTRL + 2 + which, v);
    let (a, b) = (m.r8(CTRL + 2) as u32 * 6, m.r8(CTRL + 3) as u32 * 6);
    h.call(m, 0xC_E88D, &[a, b]);
    0
}

/// 43F9C: the details screen: its three pictures loaded, XnGine's
/// sensitivities read (CE8A0) and divided by 6, the loop over its seven
/// buttons, the pictures freed. Returns 0.
pub fn details(m: &mut Machine, h: &mut impl OptScreenHooks) -> Option<u32> {
    let pic = h.call(m, 0x6_CB53, &[0x17_0F2D, 0]);
    let b = h.call(m, 0x6_CB53, &[0x17_0F3A, 0]);
    m.w32(PIC_B, b);
    let c = h.call(m, 0x6_CB53, &[0x17_0F47, 0]);
    m.w32(PIC_C, c);
    h.call(m, 0xC_E8A0, &[CTRL + 2, CTRL + 3]);
    m.w8(CTRL + 2, m.r8(CTRL + 2) / 6);
    m.w8(CTRL + 3, m.r8(CTRL + 3) / 6);
    sub_loop(m, h, DETAILS, 7, |i| i * 0xC, |m| draw_details(m, pic))?;
    let c = m.r32(PIC_C);
    let v = free(m, c, 0x1D4);
    m.w32(PIC_C, v);
    let b = m.r32(PIC_B);
    let v = free(m, b, 0x1D5);
    m.w32(PIC_B, v);
    free(m, pic, 0x1D6);
    Some(0)
}

/// 44B8A: the joystick's direction 0..7 from its axes (past 800h).
pub fn direction(m: &Machine) -> u32 {
    let (x, y) = (m.r32(JOY_X) as i32, m.r32(JOY_Y) as i32);
    if x < 0 {
        if y < 0 {
            if x > -0x800 {
                0
            } else if y > -0x800 {
                6
            } else {
                7
            }
        } else if x > -0x800 {
            4
        } else if y < 0x800 {
            6
        } else {
            5
        }
    } else if y < 0 {
        if x < 0x800 {
            0
        } else if y > -0x800 {
            2
        } else {
            1
        }
    } else if x < 0x800 {
        4
    } else if y < 0x800 {
        2
    } else {
        3
    }
}

/// CB34E: `h` rows of `w` bytes from `src` (rows `stride` apart) to `dst`
/// (rows 140h apart).
fn copy_rows(m: &mut Machine, mut src: u32, mut dst: u32, w: u32, h: u32, stride: u32) -> Option<()> {
    let mut rows = h;
    loop {
        for k in 0..w {
            let b = m.r8(src.wrapping_add(k));
            if m.faulted() {
                return None;
            }
            m.w8(dst.wrapping_add(k), b);
            if m.faulted() {
                return None;
            }
        }
        dst = dst.wrapping_add(0x140);
        src = src.wrapping_add(stride);
        rows = rows.wrapping_sub(1);
        if rows == 0 {
            return Some(());
        }
    }
}

/// 4478B: the joystick screen drawn over the options screen's saved
/// screen: CNFG04I0.IMG (`pic`), the on mark (5 x 5 in F6h at 8Ah, 2Ah),
/// the chosen speed's button lit (copied from CNFG06I0.IMG, CB34E), and
/// while calibrating (`live`) with the stick off centre its direction's
/// frame of CNFG05I0.CIF.
pub fn draw_joystick(m: &mut Machine, live: u32, pic: u32) -> Option<()> {
    cstring::memcpy_at(m, m.r32(screen::SCREEN), m.r32(SAVED), 0xFA00, OPTIONS_C, 0x251, 4);
    if m.faulted() {
        return None;
    }
    blit_picture(m, pic)?;
    if m.r8(CTRL + 4) == 2 {
        m.w8(screen::COLOUR, 0xF6);
        screen::fill(m, 0x8A, 0x2A, 5, 5)?;
    }
    let speed = m.r16(CTRL + 6) as i16 as i32;
    let k = match speed {
        0xA => 0,
        0x14 => 1,
        _ => 2,
    };
    let b = JOYSTICK + (k + 2) * 0xC;
    let (x0, y0, x1, y1) = (word(m, b) as i32, word(m, b + 2) as i32, word(m, b + 4) as i32, word(m, b + 6) as i32);
    let c = m.r32(PIC_C);
    let stride = m.r16(c.wrapping_add(4)) as u32;
    let src = (x0 as u32).wrapping_add(c.wrapping_add(0xC)).wrapping_sub(0x71);
    let dst = ((y0 * 0x140) as u32).wrapping_add(x0 as u32).wrapping_add(m.r32(screen::SCREEN));
    copy_rows(m, src, dst, (x1 - x0 + 1) as u32, (y1 - y0 + 1) as u32, stride)?;
    if live != 0 && (m.r32(JOY_X) != 0 || m.r32(JOY_Y) != 0) {
        let mut f = m.r32(PIC_B);
        let mut d = direction(m);
        while d != 0 {
            f = (m.r16(f.wrapping_add(0xA)) as u32).wrapping_add(f).wrapping_add(0xC);
            if m.faulted() {
                return None;
            }
            d -= 1;
        }
        let (x, y, w, hh) = (m.r16(f) as i32, m.r16(f.wrapping_add(2)) as i32, m.r16(f.wrapping_add(4)) as i32, m.r16(f.wrapping_add(6)) as i32);
        screen::picture(m, x, y, w, hh, f.wrapping_add(0xC))?;
    }
    Some(())
}

/// 44990: the joystick on (2) or off (1), into XnGine's [152A02].
pub fn joystick_toggle(m: &mut Machine) -> u32 {
    let v = if m.r8(CTRL + 4) == 1 { 2 } else { 1 };
    m.w8(CTRL + 4, v);
    m.w8(JOY_ON, v);
    0
}

/// 44AE5 / 44B1C / 44B53: the joystick's speed (0Ah, 14h, 28h), into
/// XnGine's [152A0C].
pub fn joystick_speed(m: &mut Machine, v: u16) -> u32 {
    m.w16(CTRL + 6, v);
    m.w32(0x15_2A0C, v as i16 as i32 as u32);
    0
}

/// 449D8: calibration, unless the joystick is off (2): XnGine's limits
/// reset (152A10.. 7D00h, 0) and 152C40; then each frame 152D00, the
/// mouse read, the screen drawn live, until a click (with nothing held)
/// inside the calibration button. Returns 0.
pub fn calibrate(m: &mut Machine, h: &mut impl OptScreenHooks, pic: u32) -> Option<u32> {
    if m.r8(JOY_ON) == 2 {
        return Some(0);
    }
    m.w32(0x15_2A10, 0x7D00);
    m.w32(0x15_2A18, 0x7D00);
    m.w32(0x15_2A14, 0);
    m.w32(0x15_2A1C, 0);
    h.call(m, 0x15_2C40, &[]);
    let mut done = false;
    while !done {
        h.call(m, 0x15_2D00, &[]);
        m.w8(HELD, m.r8(MOUSE));
        h.call(m, 0x12_B136, &[]);
        if m.stopped() {
            return None;
        }
        draw_joystick(m, 1, pic)?;
        h.call(m, 0x8_059B, &[]);
        if m.r8(MOUSE) != 0 && m.r8(HELD) == 0 && inside(m, JOYSTICK, 1) {
            done = true;
        }
        shown(m, h)?;
    }
    Some(0)
}

/// 445B5: the joystick screen: its three pictures loaded, the loop over
/// its six buttons (each run with CNFG04I0.IMG in EDX), the pictures freed.
/// Returns 0.
pub fn joystick(m: &mut Machine, h: &mut impl OptScreenHooks) -> Option<u32> {
    let pic = h.call(m, 0x6_CB53, &[0x17_0F54, 0]);
    let b = h.call(m, 0x6_CB53, &[0x17_0F61, 0]);
    m.w32(PIC_B, b);
    let c = h.call(m, 0x6_CB53, &[0x17_0F6E, 0]);
    m.w32(PIC_C, c);
    sub_loop(m, h, JOYSTICK, 6, move |_| pic, |m| draw_joystick(m, 0, pic))?;
    let c = m.r32(PIC_C);
    let v = free(m, c, 0x244);
    m.w32(PIC_C, v);
    let b = m.r32(PIC_B);
    let v = free(m, b, 0x245);
    m.w32(PIC_B, v);
    free(m, pic, 0x246);
    Some(0)
}

/// The options screen's and its sub-screens' handlers by address (`eax`,
/// `edx` as the tables' loops pass them); None for an address not here,
/// or where the original faults or runs on for ever.
pub fn run(m: &mut Machine, h: &mut impl OptScreenHooks, addr: u32, eax: u32, edx: u32) -> Option<u32> {
    Some(match addr {
        0x4_374C => {
            save_load(m, h, 1)?;
            0
        }
        0x4_3783 => {
            save_load(m, h, 0)?;
            0
        }
        0x4_37B7 => {
            quit(m, h);
            0
        }
        0x4_37F1 => {
            slider(m, h, 0);
            0
        }
        0x4_3818 => {
            slider(m, h, 1);
            0
        }
        0x4_384D => {
            slider(m, h, 2);
            0
        }
        0x4_3883 => slider_value(m),
        0x4_38DF => {
            check_view(m, h);
            0
        }
        0x4_3958 => {
            check_two(m);
            0
        }
        0x4_3978 => 0,
        0x4_3990 => assign(m, h, eax, edx)?,
        0x4_3B55 => {
            draw_controls(m, eax, edx)?;
            0
        }
        0x4_3CD6 => controls(m, h)?,
        0x4_3EDA => done(m, h),
        0x4_3F64 => defaults(m),
        0x4_3F9C => details(m, h)?,
        0x4_41B6 => {
            draw_details(m, eax)?;
            0
        }
        0x4_43C9 => {
            m.w8(CTRL, 0);
            0
        }
        0x4_43F2 => {
            m.w8(CTRL, 1);
            0
        }
        0x4_441B => sensitivity(m, h, 0),
        0x4_449C => sensitivity(m, h, 1),
        0x4_451D => {
            let x = word(m, MOUSE_X) as i32 - 0x8B;
            m.w8(CTRL + 1, ((x / 7) as u8) | (m.r8(CTRL + 1) & 0x80));
            0
        }
        0x4_456A => {
            m.w8(CTRL + 1, m.r8(CTRL + 1) ^ 0x80);
            0
        }
        0x4_4593 => 1,
        0x4_45B5 => joystick(m, h)?,
        0x4_478B => {
            draw_joystick(m, eax, edx)?;
            0
        }
        0x4_4990 => joystick_toggle(m),
        0x4_49D8 => calibrate(m, h, edx)?,
        0x4_4AE5 => joystick_speed(m, 0xA),
        0x4_4B1C => joystick_speed(m, 0x14),
        0x4_4B53 => joystick_speed(m, 0x28),
        0x4_4B8A => direction(m),
        0x4_4CA0 => duplicate(m, eax) as u32,
        // a handler outside options.c (the table's 434F2): by address
        _ => h.call(m, addr, &[eax, edx]),
    })
}

/// `run` under a guard: the top of a call from the frame or the Engine.
pub fn call(m: &mut Machine, h: &mut impl OptScreenHooks, addr: u32, eax: u32, edx: u32) -> Option<u32> {
    m.guard(|m| run(m, h, addr, eax, edx)).flatten()
}
