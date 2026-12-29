//! init.c's controls (4F07D..4F19C, in main's start-up 4ED36): the key
//! bindings and the control settings.
//!
//! The 26h-byte binding table (`input::BINDINGS`, 195EB0) starts as the
//! defaults at 18484C (checked memcpy, init.c line 91h). Then the file
//! named by [1788E4] ("controls.dat", Z.CFG's `controls` can rename it) is
//! opened where 6D13E says (6CD6E):
//!
//! - opened: 36h bytes of settings into 195E7A (195E7C/195E7D the mouse's
//!   two sensitivities, 195E7E a flag for XnGine's [152A02], 195E82.. 2Eh
//!   bytes for XnGine's 152A04..) then 26h bytes of bindings over the
//!   defaults; XnGine's sensitivity set (CE88D) to each times 6, at least
//!   6; the file closed; 152A04 <- 195E82 (2Eh bytes, checked memcpy, line
//!   9Eh) and [152A02] <- [195E7E];
//! - not opened (the shipped game has no CONTROLS.DAT): XnGine's
//!   sensitivities read into 195E7C/195E7D (CE8A0), each divided by 6.
//!
//! The two XnGine calls are hooks.
use crate::clib;
use crate::cstring::memcpy_at;
use crate::machine::Machine;

/// The settings block (36h bytes).
pub const SETTINGS: u32 = 0x19_5E7A;
pub const BINDINGS: u32 = crate::input::BINDINGS;
/// The default bindings (26h bytes, DGROUP data).
pub const DEFAULTS: u32 = 0x18_484C;
/// The pointer to the controls file's name.
pub const NAME: u32 = 0x17_88E4;
const SENS_X: u32 = 0x19_5E7C;
const SENS_Y: u32 = 0x19_5E7D;
const XN_BLOCK: u32 = 0x15_2A04;
const XN_FLAG: u32 = 0x15_2A02;
const INIT_C: u32 = 0x17_5040; // "init.c"

/// The controls file's name as the game has it (Z.CFG's `controls`).
pub fn file_name(m: &Machine) -> String {
    crate::engine::cstr(m, m.r32(NAME))
}

pub trait ControlsHooks {
    /// CE8A0: XnGine's two mouse sensitivities into the bytes at `x`, `y`.
    fn mouse_get(&mut self, m: &mut Machine, x: u32, y: u32);
    /// CE88D(x, y): set XnGine's mouse sensitivities.
    fn mouse_set(&mut self, m: &mut Machine, x: u32, y: u32);
}

/// 4F07D..4F19C. None where the original faults (a name or file path
/// past memory).
pub fn load(m: &mut Machine, h: &mut impl ControlsHooks) -> Option<()> {
    memcpy_at(m, BINDINGS, DEFAULTS, 0x26, INIT_C, 0x91, 0x26);
    let fd = crate::disk::open(m, m.r32(NAME))?;
    if (fd as i32) < 1 {
        h.mouse_get(m, SENS_X, SENS_Y);
        m.w8(SENS_X, m.r8(SENS_X) / 6);
        m.w8(SENS_Y, m.r8(SENS_Y) / 6);
        return Some(());
    }
    clib::read(m, fd, SETTINGS, 0x36);
    clib::read(m, fd, BINDINGS, 0x26);
    // imul by 6 kept as a dword, compared as a signed word: never below 6
    let scale = |v: u8| {
        let w = (v as u32 * 6) as u16 as i16;
        if (w as i32) < 6 { 6 } else { w as i32 }
    };
    let (x, y) = (scale(m.r8(SENS_X)), scale(m.r8(SENS_Y)));
    h.mouse_set(m, x as u32, y as u32);
    clib::close(m, fd);
    memcpy_at(m, XN_BLOCK, 0x19_5E82, 0x2E, INIT_C, 0x9E, 4);
    m.w8(XN_FLAG, m.r8(0x19_5E7E));
    Some(())
}
