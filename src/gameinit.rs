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
//! the fatal box 50069, XnGine's span buffer 15C200 and pointer set
//! 12B45B, and the game's set-ups (setups.rs, and the ports they already
//! had: walk.rs's 8036E, newgame.rs's world 4F47C, map.rs's tables 1FE74,
//! calendar.rs's weather 3522C, factiontxt.rs's 1B69D, music.rs's 77B03,
//! save.rs's map clear 7B0FC). Through `GameInitHooks::game_call` by
//! address, only hardware and drivers: XnGine's timer driver start-ups
//! 152B00/152C40, the PIT read CE8B2 (7E066's timer start) and the sound
//! start-up 68A1D (its result: 0 ends 4ED36 in the "Unable to initialize
//! the sound" box); 153500's driver entry through
//! `GameInitHooks::driver`. main's copyfile.dat check and version read
//! 44D03 are here too (copy_check, version; tests/mainchecks.rs).
use crate::archive;
use crate::clib;
use crate::controls;
use crate::disk;
use crate::heap::{alloc, mc_site};
use crate::machine::Machine;
use crate::printf::{sprintf, SCRATCH_VA};
use crate::random;
use crate::setups;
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

/// 3522C: the weather rolled for the current climate (1FFF1's kind).
fn weather(m: &mut Machine) {
    let k = crate::map::climate_kind(m);
    crate::calendar::roll_weather(m, k);
}

/// Texture memory's hooks, with XnGine's span buffer 15C200 run for real.
struct Tex<'a, H>(&'a mut H);

impl<H: GameInitHooks> texture::TexHooks for Tex<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32) {
        if addr == 0x15_C200 {
            let _ = xninit::span_buffer(self.0, m);
        } else {
            texture::TexHooks::call(self.0, m, addr);
        }
    }
}

/// FACTION.TXT's loader's fatal box through the archive hooks' box.
struct Faction<'a, H>(&'a mut H);

impl<H: GameInitHooks> crate::factiontxt::FactionLoadHooks for Faction<'_, H> {
    fn error(&mut self, m: &mut Machine, text: u32) {
        crate::archive::ArchiveHooks::error(self.0, m, text);
    }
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
    setups::popups(h, m)?;
    setups::open_text(m)?;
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
    setups::casts(h, m)?;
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
    setups::flats(h, m)?;
    setups::magic_def(m)?;
    setups::save_dir(m)?;
    setups::dungeon_classes(m)?;
    setups::pointer(h, m)?;
    texture::init(m, &mut Tex(h), m.r32(0x18_5208) << 10)?;
    for (at, name) in [(0x1A_9444, 0x17_5184), (0x19_6AAC, 0x17_518F), (0x1A_9448, 0x17_5198), (0x19_5AC8, 0x17_51A3)] {
        let a = archive::open(m, name, 0, false)?;
        m.w32(at, a);
    }
    setups::model_pool(m, 0xC_8000)?;
    crate::walk::set_regions(m);
    setups::colours(m);
    setups::reset_7eeaf(m);
    h.game_call(m, 0x15_2B00, 0);
    xninit::joystick_centres(m);
    m.w8(0x15_2A02, 1);
    h.game_call(m, 0x15_2C40, 0);
    m.w8(0x15_2A02, 2);
    controls::load(m, h)?;
    crate::newgame::new_world(m)?;
    crate::map::load_tables(m, h)?;
    setups::sky(h, m)?;
    xninit::stars(m);
    weather(m);
    m.w32(0x19_5BF4, 0x7_FD0A);
    m.w32(0x19_5998, 0x7_FD0A);
    for _ in 0..0x14 {
        weather(m);
    }
    clib::remove(m, 0x17_51AF);
    crate::factiontxt::load_text(m, &mut Faction(h))?;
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
    setups::timer_start(h, m);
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
    crate::music::set_tables(m);
    crate::save::clear_maps(m)?;
    setups::bob_phase(m);
    setups::reset_50ffd(m);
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

/// main's "kludge.c".
const KLUDGE_C: u32 = 0x17_1044;
/// The line buffer 44D03 builds its path in and reads the version into.
const VERSION_LINE: u32 = 0x19_03A4;

/// main's check (100B2..100FB) that it runs from a writable disk: open
/// "arena2\copyfile.dat" (O_RDWR | O_CREAT | O_BINARY, 180h) and close it;
/// where it can't, the call-site note 9DA1C (main.c, 4Bh), the "You must
/// run DAGGER.EXE from the hard drive" message 9DAEE and exit 9DB11(-1).
pub fn copy_check(h: &mut impl crate::config::ConfigHooks, m: &mut Machine) -> Option<()> {
    let fd = clib::open(m, 0x17_0035, 0x222, 0x180);
    if (fd as i32) < 0 {
        crate::config::note_at(m, 0x17_0004, 0x4B);
        h.print(m, 0x17_0049);
        h.exit(m, 0xFFFF_FFFF);
        return None;
    }
    clib::close(m, fd);
    Some(())
}

/// 44D03(0), as main calls it: "verstr.dat" under the hard-disk root
/// [1917E4], else under the CD's [191834] (sprintf into 1903A4, opened
/// O_BINARY), 50h bytes of it read into 1903A4 and closed; neither there,
/// nothing more. The build number it scans from 1903BA (sscanf "%d" into
/// a stack local) only goes to the debug print A148C, which is off. (The
/// version key's 44D03(1) prints it: not ported.)
pub fn version(m: &mut Machine) -> Option<()> {
    let mut fd = FAIL;
    for (line, root) in [(0x4E, 0x19_17E4), (0x51, 0x19_1834)] {
        mc_site(m, KLUDGE_C, line);
        crate::printf::sprintf_args(m, VERSION_LINE, 0x17_104D, &[root])?;
        fd = clib::open(m, VERSION_LINE, 0x200, 0);
        if (fd as i32) >= 0 {
            break;
        }
    }
    if (fd as i32) < 0 {
        return Some(());
    }
    clib::read(m, fd, VERSION_LINE, 0x50);
    mc_site(m, KLUDGE_C, 0x5C);
    crate::object::debug_print(m)?;
    clib::close(m, fd);
    Some(())
}

const FAIL: u32 = 0xFFFF_FFFF;
