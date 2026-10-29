//! Per-frame input (input.c's 425F2 and its key tests): the keys bound to
//! game actions read once a frame, from main's loop (10010, after the
//! frame 1025B) and from a few screens' loops. The key tables, the edge
//! latches and every state change are ported; the actions that open a
//! screen or draw (the automap, rest, the transport list, the map, the
//! status window, debug and cheat screens), the message line and XnGine's
//! mouse are hooks, called by address through `InputHooks::call`.
//!
//! Keys are game actions numbered 0..: [195EB0 + action] is the binding,
//! a scan code below C8h (its state byte at [142308 + code], 1 while
//! down) or a mouse code: C8h/C9h the buttons at [152A30]/[152A31],
//! CAh/CBh/D4h the button bits 1/2/4 of [12AC00], CCh..CFh the mouse's
//! motion left/right/up/down ([152A20]/[152A24], noted for the view by
//! 42E8C as each is read). "Pressed" is the edge: the latch [190484 +
//! code] (scan codes) or [199704 + button] is set on the first frame the
//! key is seen down and cleared once it is up; the [12AC00] bits are
//! masked by the bits held over from before ([196279]).
use crate::machine::Machine;
use crate::spellbook::{BookHooks, HELD_AIMED, HELD_TOUCH, OWED, RECOVERY};

/// The bindings: action -> scan or mouse code.
pub const BINDINGS: u32 = 0x19_5EB0;
/// XnGine's key states (1 while down), by scan code.
pub const KEYS: u32 = 0x14_2308;
/// The scan codes' edge latches.
pub const LATCH: u32 = 0x19_0484;
/// The two mouse buttons (XnGine) and their latches.
pub const BUTTONS: u32 = 0x15_2A30;
pub const BUTTON_LATCH: u32 = 0x19_9704;
/// The mouse's button bits, and those still held from before.
pub const MOUSE: u32 = 0x12_AC00;
pub const HELD_BITS: u32 = 0x19_6279;
/// The mouse's motion this frame (x, y).
pub const MOTION: u32 = 0x15_2A20;
/// The view's motion words 42E8C notes.
pub const VIEW_MOTION: u32 = 0x1A_5B24;

const PLAYER: u32 = 0x19_5BE0;
const CAMERA: u32 = 0x19_5AA4;
const HEADING: u32 = 0x19_5A98;
const WORLD: u32 = 0x19_5AC4;
const MSG: u32 = 0x19_03A4;
const INPUT_C: u32 = 0x17_0E38;
/// The interaction mode (0 grab, 1 info, 2 steal, 3 dialogue: the keys
/// 0Eh..11h).
pub const MODE: u32 = 0x19_6276;
/// The weapon hand in use (0 right, 1 left).
pub const HAND: u32 = 0x19_626A;
/// The cheat bits, and whether cheats are allowed.
pub const CHEATS: u32 = 0x19_5AE8;
pub const CHEATS_ON: u32 = 0x1A_5C27;
/// The turn rate and the two words beside it.
pub const TURN: u32 = 0x19_59B8;
/// The dungeon marker the cheat keys step to.
pub const MARKER: u32 = 0x19_9700;

/// Routines outside the state: screens, drawing, the message line and
/// XnGine's mouse. Casting the last spell again (5B24C) runs for real
/// through `BookHooks`.
pub trait InputHooks: BookHooks {
    /// The routine at `addr` with register arguments `args` (EAX, EDX,
    /// EBX, ECX, then stack): 4FF57, 7B222, 784EE, 7CBA1 (the message
    /// line), 9A993, 26904, 5D486, 717EC, 438DF, 5D74A, 98651, 12B49E
    /// (XnGine: put the mouse at x, y), 45F25, 45F8F, 7CB4F, 8DEB4 (move an
    /// object to a place: object, x, y, z, then three words on the stack).
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

/// A hook call, unless a guarded read has already run past memory: the
/// original stopped at that fault, before the call.
fn call(m: &mut Machine, h: &mut impl InputHooks, addr: u32, args: &[u32]) -> Option<u32> {
    if m.faulted() {
        return None;
    }
    Some(h.call(m, addr, args))
}

/// 42E8C: the mouse's motion `v` noted for the view: v * 100h / 1000h
/// (rounded toward zero) at [1A5B26] and [1A5B24], and -v the same way at
/// [1A5B2C] and [1A5B2E].
pub fn note_motion(m: &mut Machine, v: u32) {
    let scale = |v: u32| ((v.wrapping_shl(8) as i32) / 0x1000) as u16;
    m.w16(VIEW_MOTION + 2, scale(v));
    m.w16(VIEW_MOTION, scale(v));
    m.w16(VIEW_MOTION + 8, scale(v.wrapping_neg()));
    m.w16(VIEW_MOTION + 0xA, scale(v.wrapping_neg()));
}

/// 42F0F: whether action `a`'s key is down (the state byte or bit itself,
/// not 0/1, for scan codes, buttons and the [12AC00] bits).
pub fn down(m: &mut Machine, a: u32) -> u32 {
    let code = m.r8(BINDINGS.wrapping_add(a));
    if code < 0xC8 {
        return m.r8(KEYS + code as u32) as u32;
    }
    match code {
        0xC8 => m.r8(BUTTONS) as u32,
        0xC9 => m.r8(BUTTONS + 1) as u32,
        0xCA => (m.r8(MOUSE) & 1) as u32,
        0xCB => (m.r8(MOUSE) & 2) as u32,
        0xD4 => (m.r8(MOUSE) & 4) as u32,
        0xCC..=0xCF => {
            let at = if code < 0xCE { MOTION } else { MOTION + 4 };
            note_motion(m, m.r32(at));
            let v = m.r32(at) as i32;
            (if code & 1 == 0 { v < 0 } else { v > 0 }) as u32
        }
        _ => 0,
    }
}

/// The scan code edge (430CD's and 7D068's): 1 the first time `code` is
/// seen down.
fn edge(m: &mut Machine, code: u32) -> u32 {
    if m.r8(KEYS + code) != 0 && m.r8(LATCH + code) == 0 {
        m.w8(LATCH + code, 1);
        return 1;
    }
    if m.r8(KEYS + code) == 0 {
        m.w8(LATCH + code, 0);
    }
    0
}

/// 430CD: whether action `a`'s key was pressed this frame (the edge; the
/// mouse motion codes never are).
pub fn pressed(m: &mut Machine, a: u32) -> u32 {
    let code = m.r8(BINDINGS.wrapping_add(a));
    if code < 0xC8 {
        return edge(m, code as u32);
    }
    let bit = |m: &mut Machine, b: u8| (m.r8(MOUSE) & b != 0 && m.r8(HELD_BITS) & b == 0) as u32;
    match code {
        0xC8 | 0xC9 => {
            let i = (code != 0xC8) as u32;
            if m.r8(BUTTONS + i) != 0 && m.r8(BUTTON_LATCH + i) == 0 {
                m.w8(BUTTON_LATCH + i, 1);
                return 1;
            }
            if m.r8(BUTTONS + i) == 0 {
                m.w8(BUTTON_LATCH + i, 0);
            }
            0
        }
        0xCA => bit(m, 1),
        0xCB => bit(m, 2),
        0xD4 => bit(m, 4),
        _ => 0,
    }
}

/// 7D068: whether scan code `code` was pressed this frame (the edge).
pub fn key_pressed(m: &mut Machine, code: u8) -> u32 {
    edge(m, code as u32)
}

/// 42E24: the interaction mode stepped by `step` (mod 4) and its name shown
/// on the message line (7CB4F) from the format at [17D1EE] and the names
/// at [17D1CA + 4 * mode].
pub fn step_mode(m: &mut Machine, h: &mut impl InputHooks, step: u32) -> Option<()> {
    m.w8(MODE, m.r8(MODE).wrapping_add(step as u8) & 3);
    crate::heap::mc_site(m, INPUT_C, 0xE7);
    let name = m.r32(0x17_D1CA + 4 * m.r8(MODE) as u32);
    crate::printf::sprintf_args(m, MSG, m.r32(0x17_D1EE), &[name])?;
    call(m, h, 0x7_CB4F, &[MSG])?;
    Some(())
}

/// 425F2: one frame's keys. Debug keys first ([142325], ctrl, held: with
/// X and left shift 4FF57, with B the save screen 7B222(1));
/// nothing more while a screen is up ([196272] or [196274]). Then, by
/// action: 1Dh casts the last spell again (refused, "You are not ready
/// yet", while the last cast's recovery [195D60] runs); 1Eh lets go of a
/// held spell - the points still owed back to the player's spell points
/// (to their maximum), the spell practised once less (3A2AD with -1) and
/// its object deleted (with no aimed spell, the touch spell is deleted
/// but the record practised is at 47h: kept); 22h swaps the weapon hand
/// when the other hand is empty or holds an item whose +67h is 3,
/// with [1940D6] bit 40h set and no attack under way ([1A4A70/74]); the
/// interaction keys 0Eh..11h set the mode (named when it changed); 0Bh held
/// sets the run bit (10h of [1940D9]) unless the player is paralysed or
/// worse (+40h & 600h), levitating ([19627D]) or swimming ([1962A0]);
/// 13h toggles [195E7F]; 16h (or mouse button 1 in mouse-look) centres
/// the view; 17h held is mouse-look (the cursor's place kept, put back on
/// release); 14h/15h turn by 20h a frame (to +-100h); 9h toggles
/// [1940DB] bit 4 (unless paralysed or swimming). The cheat keys need
/// [1A5C27]: F1 (3Bh) and F4 (3Eh) toggle cheat bits, F9 (43h) adds 5000
/// gold, and in a dungeon ([1789FA] = 3) [ and ] (1Ah/1Bh) step through
/// its start and exit markers (kinds 9 and 10h), moving the camera to
/// the next. None where it faults.
pub fn frame_input(m: &mut Machine, h: &mut impl InputHooks) -> Option<()> {
    m.guard(|m| frame_input_(m, h))?
}

fn frame_input_(m: &mut Machine, h: &mut impl InputHooks) -> Option<()> {
    if m.r8(0x14_2325) != 0 && m.r8(0x14_2335) != 0 && m.r8(0x14_2332) != 0 {
        call(m, h, 0x4_FF57, &[0])?;
    }
    if m.r8(0x14_2325) != 0 && m.r8(0x14_2338) != 0 {
        // ctrl+B saves without the options screen's thumbnail (7EE38),
        // leaving [147954] + 5DC0h stale for IMAGE.RAW
        if m.fix(&crate::fixes::SHORTCUT_SAVE_THUMBNAIL) {
            crate::options::thumbnail(m)?;
        }
        call(m, h, 0x7_B222, &[1])?;
    }
    if m.r8(0x19_6272) != 0 || m.r8(0x19_6274) != 0 {
        return Some(());
    }
    if m.r8(0x14_2340) != 0 && key_pressed(m, 0x57) != 0 {
        call(m, h, 0x7_84EE, &[])?;
    }
    if pressed(m, 0x1D) != 0 {
        if m.r32(RECOVERY) == 0 {
            crate::spellbook::recast(m, h)?;
        } else {
            let text = m.r32(0x18_4876);
            call(m, h, 0x7_CBA1, &[text])?;
        }
    }
    if down(m, 0x1B) != 0 {
        call(m, h, 0x9_A993, &[1])?;
    }
    if down(m, 0x1A) != 0 {
        call(m, h, 0x2_6904, &[])?;
    }
    if down(m, 0x1E) != 0 && (m.r32(HELD_AIMED) != 0 || m.r32(HELD_TOUCH) != 0) {
        let p = m.r32(PLAYER);
        m.w16(p.wrapping_add(0x8D), m.r16(p.wrapping_add(0x8D)).wrapping_add(m.r16(OWED)));
        if m.r16(p.wrapping_add(0x8D)) as i16 > m.r16(p.wrapping_add(0x8F)) as i16 {
            m.w16(p.wrapping_add(0x8D), m.r16(p.wrapping_add(0x8F)));
        }
        let held = if m.r32(HELD_AIMED) != 0 { HELD_AIMED } else { HELD_TOUCH };
        // the practice taken back from [HELD_AIMED] + 47h even for a touch
        // spell (address 47h then): its use kept, its points back; fixed,
        // from the spell held
        let practised = if m.fix(&crate::fixes::TOUCH_CANCEL_PRACTICE) { held } else { HELD_AIMED };
        crate::spellmaker::practice(m, m.r32(practised).wrapping_add(0x47), 0xFFFF_FFFF);
        crate::object::delete_tree(m, m.r32(held))?;
        m.w32(HELD_TOUCH, 0);
        m.w32(HELD_AIMED, m.r32(HELD_TOUCH));
    }
    if pressed(m, 0x20) != 0 {
        call(m, h, 0x5_D486, &[])?;
    }
    if pressed(m, 0xC) != 0 {
        call(m, h, 0x7_17EC, &[])?;
    }
    if pressed(m, 0x22) != 0 && m.r8(0x19_40D6) & 0x40 != 0 && m.r32(0x1A_4A70) | m.r32(0x1A_4A74) == 0 {
        let slot = if m.r8(HAND) ^ 1 != 0 { 0x15 } else { 0x13 };
        let item = m.r32((slot * 4u32).wrapping_add(m.r32(PLAYER)).wrapping_add(0x16F));
        if item == 0 || m.r16(item.wrapping_add(0x67)) == 3 {
            m.w8(HAND, m.r8(HAND) ^ 1);
            crate::heap::mc_site(m, INPUT_C, 0x60);
            let name = m.r32(if m.r8(HAND) != 0 { 0x18_3240 } else { 0x18_3244 });
            crate::printf::sprintf_args(m, MSG, m.r32(0x18_323C), &[name])?;
            m.w16(0x19_5F2E, 0x14);
            m.w8(0x12_B508, 0x92);
            call(m, h, 0x7_CBA1, &[MSG])?;
        }
    }
    if key_pressed(m, 0x44) != 0 {
        call(m, h, 0x4_38DF, &[])?;
    }
    let mode = m.r8(MODE);
    for (a, v) in [(0xE, 2), (0xF, 0), (0x10, 1), (0x11, 3)] {
        if down(m, a) != 0 {
            m.w8(MODE, v);
        }
    }
    if m.r8(MODE) != mode {
        step_mode(m, h, 0)?;
    }
    if down(m, 0xB) != 0
        && m.r16(m.r32(PLAYER).wrapping_add(0x40)) & 0x600 == 0
        && m.r8(0x19_627D) == 0
        && m.r8(0x19_62A0) == 0
    {
        m.w8(0x19_40D9, m.r8(0x19_40D9) | 0x10);
    } else {
        m.w8(0x19_40D9, m.r8(0x19_40D9) & 0xEF);
    }
    if down(m, 0x1F) != 0 {
        call(m, h, 0x5_D74A, &[])?;
    }
    if pressed(m, 0x13) != 0 {
        m.w8(0x19_5E7F, m.r8(0x19_5E7F) ^ 1);
    }
    if down(m, 0xD) != 0 {
        call(m, h, 0x9_8651, &[])?;
    }
    if key_pressed(m, 2) != 0 && m.r8(CHEATS_ON) != 0 {
        m.w16(0x18_7CA9, m.r16(0x18_7CA9) ^ 0x514);
    }
    if m.r8(0x19_5E7A) == 0 {
        if pressed(m, 0x16) != 0 || (m.r8(0x19_40DA) & 0x40 != 0 && m.r8(MOUSE) & 1 != 0) {
            m.w32(TURN, 0x20);
            m.w32(TURN + 4, 0);
            m.w32(TURN + 8, 0);
            let a = m.r32(HEADING);
            m.w16(a.wrapping_add(1), 0);
            let v = m.r16(a.wrapping_add(1));
            m.w16(m.r32(CAMERA).wrapping_add(1), v);
        }
        if down(m, 0x17) != 0 {
            if m.r8(0x19_40DA) & 0x40 == 0 {
                m.w16(0x19_5F54, m.r16(0x12_AC04));
                m.w16(0x19_5F52, m.r16(0x12_AC06));
            }
            m.w8(0x19_40DA, m.r8(0x19_40DA) | 0x40);
        } else {
            if m.r8(0x19_40DA) & 0x40 != 0 {
                let (x, y) = (m.r16(0x19_5F54) as i16 as u32, m.r16(0x19_5F52) as i16 as u32);
                call(m, h, 0x12_B49E, &[x, y])?;
            }
            m.w8(0x19_40DA, m.r8(0x19_40DA) & 0xBF);
        }
    } else {
        m.w32(TURN, 0);
        m.w32(TURN + 4, 0);
        m.w32(TURN + 8, 0);
    }
    if down(m, 0x14) != 0 {
        m.w32(TURN, m.r32(TURN).wrapping_sub(0x20));
    } else if down(m, 0x15) != 0 {
        m.w32(TURN, m.r32(TURN).wrapping_add(0x20));
    }
    let turn = m.r32(TURN) as i32;
    if turn < -0x100 {
        m.w32(TURN, 0xFFFF_FF00);
    } else if turn > 0x100 {
        m.w32(TURN, 0x100);
    }
    if m.r16(m.r32(PLAYER).wrapping_add(0x40)) & 0x600 == 0 && pressed(m, 9) != 0 && m.r8(0x19_62A0) == 0 {
        m.w8(0x19_40DB, m.r8(0x19_40DB) ^ 4);
    }
    let cheats = m.r32(CHEATS);
    let debug = 0x14_2325;
    if m.r8(debug) != 0 && key_pressed(m, 0x3B) != 0 {
        m.w8(CHEATS, m.r8(CHEATS) ^ 8);
    }
    if m.r8(debug) != 0 && key_pressed(m, 0x3E) != 0 && m.r8(CHEATS_ON) != 0 {
        m.w8(CHEATS, m.r8(CHEATS) ^ 0x40);
    }
    if m.r8(debug) != 0 && key_pressed(m, 0x43) != 0 && m.r8(CHEATS_ON) != 0 {
        let gold = m.r32(PLAYER).wrapping_add(0x85);
        m.w32(gold, m.r32(gold).wrapping_add(5000));
    }
    if m.r32(CHEATS) != cheats {
        call(m, h, 0x7_CBA1, &[0x17_0E3F])?;
    }
    if m.r8(0x14_2314) != 0 && m.r8(CHEATS_ON) != 0 {
        call(m, h, 0x4_5F25, &[])?;
    }
    if m.r8(0x14_2315) != 0 && m.r8(CHEATS_ON) != 0 {
        call(m, h, 0x4_5F8F, &[])?;
    }
    for (key, back) in [(0x1Au8, true), (0x1B, false)] {
        if key_pressed(m, key) != 0 && m.r8(0x17_89FA) == 3 && m.r8(CHEATS_ON) != 0 {
            step_marker(m, h, back)?;
        }
    }
    Some(())
}

/// A dungeon's start and exit markers in turn ([1950E4] of kind 9, then
/// [1950E8] of kind 10h): [199700] stepped back or on (mod their sum; the
/// division's handler gives 0 when the sum is 0), the camera moved to
/// that marker (8DEB4) and its heading given to the view.
fn step_marker(m: &mut Machine, h: &mut impl InputHooks, back: bool) -> Option<()> {
    let starts = m.r32(0x19_50E4);
    let sum = starts.wrapping_add(m.r32(0x19_50E8)) as i32;
    let n = if back { m.r32(MARKER).wrapping_sub(1) } else { m.r32(MARKER).wrapping_add(1) };
    m.w32(MARKER, n);
    m.w32(MARKER, crate::random::rem0(n as i32, sum) as u32);
    if back && (m.r32(MARKER) as i32) < 0 {
        m.w32(MARKER, starts.wrapping_add(m.r32(0x19_50E8)).wrapping_sub(1));
    }
    let n = m.r32(MARKER);
    let rec = if (n as i32) < starts as i32 {
        crate::objcode::nth(m, m.r32(WORLD), 9, n)
    } else {
        crate::objcode::nth(m, m.r32(WORLD), 0x10, n.wrapping_sub(starts))
    };
    let word = |m: &Machine, o: u32| m.r16(rec.wrapping_add(o)) as i16 as u32;
    let args = [
        m.r32(CAMERA),
        m.r32(rec.wrapping_add(7)),
        m.r32(rec.wrapping_add(0xB)),
        m.r32(rec.wrapping_add(0xF)),
        word(m, 1),
        word(m, 3),
        word(m, 5),
    ];
    call(m, h, 0x8_DEB4, &args)?;
    let v = m.r16(m.r32(CAMERA).wrapping_add(3));
    m.w16(m.r32(HEADING).wrapping_add(3), v);
    crate::dungeonblock::clear_cache(m);
    m.w8(0x19_40D5, m.r8(0x19_40D5) | 2);
    Some(())
}
