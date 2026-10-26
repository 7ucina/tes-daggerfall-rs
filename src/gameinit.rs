//! init.c's start-up 4ED36, which main runs after XnGine's init 4FDB8:
//! the fonts, the game's data files (disk.c's 6CB53 into fixed pointers),
//! the archives (ARCH3D, MAPS, DAGGER.SND, MONSTER), texture memory, the
//! key bindings, XnGine's tables (stars, jitter, shade rows and map,
//! noise) and the game's own set-ups.
//!
//! Ported and called for real: srand 9DC49, XnGine's fonts 12DB28/12DB50,
//! the file loads 6CB53, the checker's site note A0ED9, sprintf A0F5C,
//! remove A1004, the allocations A00AF, texture memory 136026, the archive
//! opens 12E04, the controls (4F07D..4F19C, controls.rs, with XnGine's
//! CE8A0/CE88D), XnGine's 152BDC, C9BF7, 7D6AE, 12F500, CE66C, CDC4B,
//! C9EA7, C9EB2, C5200, the hard-disk check 6CE7E, 153500's wrapper and
//! the fatal box 50069. Through `GameInitHooks::game_call` by address: the
//! game's set-ups not ported here (3F5EF, 3D39D, 50A90, 503AD, 60FC3,
//! 50F81, 5F81F, 802B2, 850EF, 8036E, 99689, 7EEAF, 4F47C, 1FE74, 346C4,
//! 3522C, 1B69D, 7E066, 77B03, 7B0FC, 277FC, 50FFD), XnGine's timer driver
//! start-ups 152B00/152C40 and the sound start-up 68A1D (its result: 0
//! ends 4ED36 in the "Unable to initialize the sound" box); 153500's driver
//! entry through `GameInitHooks::driver`.
use crate::archive;
use crate::clib;
use crate::controls;
use crate::disk;
use crate::heap::{alloc, mc_site};
use crate::machine::Machine;
use crate::printf::{sprintf, SCRATCH_VA};
use crate::random;
use crate::texture;
use crate::xninit::{self, XnHooks};

const INIT_C: u32 = 0x17_5040; // "init.c"
/// The "Unable to initialize the sound" message.
pub const NO_SOUND: u32 = 0x17_51DF;

pub trait GameInitHooks: XnHooks + controls::ControlsHooks + texture::TexHooks {
    /// A routine 4ED36 reaches by address, EAX in, EAX out (see the module
    /// doc for which).
    fn game_call(&mut self, m: &mut Machine, addr: u32, eax: u32) -> u32;
    /// 153500's call through XnGine's driver table ([EDX + 153419]) with
    /// EAX: true for the carry (the driver refused).
    fn driver(&mut self, m: &mut Machine, target: u32, eax: u32) -> bool;
}

/// 6CB53 with no destination (onto the heap): the loaded block.
fn lf(h: &mut impl GameInitHooks, m: &mut Machine, name: u32, dest: u32) -> Option<u32> {
    disk::load_file(m, h, name, dest)
}

fn put(h: &mut impl GameInitHooks, m: &mut Machine, at: u32, name: u32) -> Option<()> {
    let p = lf(h, m, name, 0)?;
    m.w32(at, p);
    Some(())
}

/// 153500: XnGine's driver call `edx` with `eax`; [153408] 1, or on a
/// refusal [153404] -1 and [153408] 0.
fn driver_call(h: &mut impl GameInitHooks, m: &mut Machine, eax: u32, edx: u32) {
    m.w32(0x15_3400, eax);
    m.w32(0x15_3404, edx);
    let target = m.r32(edx.wrapping_add(0x15_3419));
    if h.driver(m, target, eax) {
        m.w32(0x15_3404, u32::MAX);
        m.w8(0x15_3408, 0);
    } else {
        m.w8(0x15_3408, 1);
    }
}

/// 4ED36. None where the original faults or the game ends (a missing
/// font or file's fatal box, the sound's box: Machine::exit_code set).
pub fn init(h: &mut impl GameInitHooks, m: &mut Machine) -> Option<()> {
    random::srand(m, m.r32(0x46C));
    for n in 0..4 {
        xninit::load_font(h, m, n, n + 1)?;
    }
    xninit::select_font(h, m, 4)?;
    h.game_call(m, 0x3_F5EF, 0);
    h.game_call(m, 0x3_D39D, 0);
    m.w32(0x19_5CD0, 0x8_E4A8);
    put(h, m, 0x19_5B90, 0x17_5055)?;
    put(h, m, 0x19_5B88, 0x17_5061)?;
    put(h, m, 0x19_5B04, 0x17_506E)?;
    m.w32(0x19_5D98, random::udiv0(m.r32(0xC_0BA8), 0x59));
    for (at, name) in [
        (0x19_5B68, 0x17_5079),
        (0x19_5C7C, 0x17_5086),
        (0x19_5C80, 0x17_5093),
        (0x19_5C84, 0x17_50A0),
        (0x19_5D74, 0x17_50AD),
    ] {
        put(h, m, at, name)?;
    }
    // the temporary file in the hard-disk root: removed
    mc_site(m, INIT_C, 0x55);
    m.w32(SCRATCH_VA, 0x19_17E4);
    sprintf(m, 0x19_03A4, 0x17_50BA, SCRATCH_VA)?;
    clib::remove(m, 0x19_03A4);
    h.game_call(m, 0x5_0A90, 0);
    for (at, name) in [
        (0x19_0904, 0x17_50C6),
        (0x19_0908, 0x17_50D3),
        (0x19_090C, 0x17_50E0),
        (0x19_0910, 0x17_50ED),
        (0x19_5B6C, 0x17_50FA),
    ] {
        put(h, m, at, name)?;
    }
    let p = alloc(m, 0x800, INIT_C, 0x5F);
    m.w32(0x19_5B78, p);
    let p = alloc(m, 0x6031, INIT_C, 0x60);
    m.w32(0x19_5B64, p);
    let p = alloc(m, 0x6031, INIT_C, 0x61);
    m.w32(0x19_5B74, p);
    m.w8(0x19_40D8, m.r8(0x19_40D8) | 8);
    for (at, name) in [
        (0x19_5D04, 0x17_5107),
        (0x19_5D08, 0x17_5114),
        (0x19_5D0C, 0x17_5121),
        (0x19_5D10, 0x17_512E),
        (0x19_5D14, 0x17_513B),
        (0x19_40DC, 0x17_5148),
        (0x19_40E0, 0x17_5155),
        (0x19_5D9C, 0x17_5162),
        (0x19_5D88, 0x17_516E),
        (0x19_5DA4, 0x17_517A),
    ] {
        put(h, m, at, name)?;
    }
    for a in [0x5_03AD, 0x6_0FC3, 0x5_0F81, 0x5_F81F, 0x8_02B2] {
        h.game_call(m, a, 0);
    }
    texture::init(m, h, m.r32(0x18_5208) << 10)?;
    for (at, name) in [(0x1A_9444, 0x17_5184), (0x19_6AAC, 0x17_518F), (0x1A_9448, 0x17_5198), (0x19_5AC8, 0x17_51A3)] {
        let a = archive::open(m, name, 0, false)?;
        m.w32(at, a);
    }
    h.game_call(m, 0x8_50EF, 0xC_8000);
    for a in [0x8_036E, 0x9_9689, 0x7_EEAF, 0x15_2B00] {
        h.game_call(m, a, 0);
    }
    xninit::joystick_centres(m);
    m.w8(0x15_2A02, 1);
    h.game_call(m, 0x15_2C40, 0);
    m.w8(0x15_2A02, 2);
    controls::load(m, h)?;
    for a in [0x4_F47C, 0x1_FE74, 0x3_46C4] {
        h.game_call(m, a, 0);
    }
    xninit::stars(m);
    h.game_call(m, 0x3_522C, 0);
    m.w32(0x19_5BF4, 0x7_FD0A);
    m.w32(0x19_5998, 0x7_FD0A);
    for _ in 0..0x14 {
        h.game_call(m, 0x3_522C, 0);
    }
    clib::remove(m, 0x17_51AF);
    h.game_call(m, 0x1_B69D, 0);
    for i in 0..0x3Eu32 {
        let v = random::range(m, 0, 0x1F4)? + 0x2EE;
        m.w16(0x18_F092 + i * 0x50, v as u16);
    }
    let no_sound = h.game_call(m, 0x6_8A1D, 0) == 0;
    xninit::jitter(m);
    let p = alloc(m, 0x200, INIT_C, 0xBA);
    m.w32(0x19_9804, p);
    let a = xninit::align(p, 0x100);
    m.w32(0x13_695D, a);
    lf(h, m, 0x17_51B8, a)?;
    let p = alloc(m, 0x1100, INIT_C, 0xBE);
    m.w32(0x19_97F0, p);
    let a = xninit::align(p, 0x100);
    m.w32(0x13_6925, a);
    xninit::shade_map(m, a);
    let r = xninit::shade_row(m);
    m.w32(0x19_5D20, r);
    for (keep, at, line, name) in [(0x19_5D24, 0x19_5CF4, 0xC4, 0x17_51C2), (0x19_5CF8, 0x19_5D18, 0xC8, 0x17_51CB)] {
        let p = alloc(m, 0x4100, INIT_C, line);
        m.w32(keep, p);
        let a = xninit::align(p, 0x100);
        m.w32(at, a);
        lf(h, m, name, a)?;
    }
    xninit::mark_shades(m);
    m.w32(0x19_5C40, m.r32(0x46C));
    h.game_call(m, 0x7_E066, 0);
    match m.r32(0x15_3404) {
        0 => {}
        v => {
            driver_call(h, m, 1, if v == 1 { 4 } else { 0 });
            m.w32(0x15_3409, 4);
        }
    }
    if disk::exists_hd(m, 0x17_51D4)? != 0 {
        let b = m.r32(0x19_5BF8);
        m.w8(b, m.r8(b) | 4);
        m.w32(0x19_5DA0, 0x1B2);
    } else {
        m.w32(0x19_5DA0, 0x17C);
    }
    for a in [0x7_7B03, 0x7_B0FC, 0x2_77FC, 0x5_0FFD] {
        h.game_call(m, a, 0);
    }
    xninit::noise(m);
    if no_sound && m.fatal_box(|m| h.error(m, NO_SOUND)) {
        return None;
    }
    Some(())
}

/// 5A661: the 2D clip window main sets before the inits, as four words at
/// 12AF34 in the order EAX, EBX, EDX, ECX.
pub fn set_clip(m: &mut Machine, eax: u32, edx: u32, ebx: u32, ecx: u32) {
    m.w16(0x12_AF34, eax as u16);
    m.w16(0x12_AF36, ebx as u16);
    m.w16(0x12_AF38, edx as u16);
    m.w16(0x12_AF3A, ecx as u16);
}
