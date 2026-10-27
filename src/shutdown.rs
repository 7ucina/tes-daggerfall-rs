//! init.c's shut-down: 4F5F3 frees what the game's start-up made (the
//! archives closed, the blocks freed, each pointer left at 97979797h), and
//! 5003D around it (the TEXT.RSC handle closed first, XnGine's shut-downs
//! after). With them the small frees they call: jmem.c's 69F39, the
//! interface's 80446, text.c's 3F699, sky.c's 3503D and objlib.c's sample
//! pool 85CFC.
//!
//! Reached by address (`ShutdownHooks::call`): XnGine's shut-downs
//! (152BA8, 12A230, 143700, 142764, C0580, 149EF8), the mouse's
//! sensitivity put back (CE88D), the region's area left (86314), the DPMI
//! calls (7EF20, 9957D) and the sound's shut-down 68B1B. The rest runs for
//! real: the archives' close 12F27, the region tables 1FEBD, the model
//! pool 85141, the hands' pictures 73EDB, the casting animations 50B02,
//! the factions 1BB95, the disk tables 6D622 and close A3917.
use crate::archive;
use crate::clib;
use crate::factiontxt;
use crate::heap::release;
use crate::machine::Machine;
use crate::map;
use crate::model;
use crate::setups;
use crate::weapon::{self, WeaponHooks};

pub trait ShutdownHooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

/// A freed pointer.
pub const FREED: u32 = 0x9797_9797;
const INIT_C: u32 = 0x17_5040;
const JMEM_C: u32 = 0x17_5AD4;
const INTRFACE_C: u32 = 0x17_6A7C;
const TEXT_C: u32 = 0x17_0D55;
const SKY_C: u32 = 0x17_0A86;
const OBJLIB_C: u32 = 0x17_6C20;

/// The archives 4F5F3 closes, in order.
const ARCHIVES: [u32; 4] = [0x1A_9444, 0x19_6AAC, 0x1A_9448, 0x19_5AC8];
/// The 7Fh creature pictures (of the 80h at 190704) 4F5F3 frees.
const PICTURES: u32 = 0x19_0704;
/// The blocks 4F5F3 frees one by one after the factions' area, with
/// their lines (146h..162h).
const BLOCKS: [u32; 29] = [
    0x19_5B78, 0x1A_A5FC, 0x19_5B04, 0x19_5B90, 0x19_5B88, 0x19_5C7C, 0x19_5C80, 0x19_5C84, 0x19_0904,
    0x19_0908, 0x19_090C, 0x19_0910, 0x19_5D4C, 0x19_9804, 0x19_97F0, 0x19_5D24, 0x19_5CF8, 0x19_5B64,
    0x19_5B74, 0x19_5D74, 0x19_40DC, 0x19_40E0, 0x19_5D9C, 0x19_5D88, 0x19_5B6C, 0x19_5B68, 0x19_5AFC,
    0x19_5C44, 0x19_97F4,
];
/// The five blocks at 195D04 (line 168h).
const FIVE: u32 = 0x19_5D04;
/// The TEXT.RSC handle 5003D closes.
const TEXT_HANDLE: u32 = 0x19_5D6C;

/// Free `[at]` (unless 0 or already freed) at `file`'s `line`, leaving it
/// at 97979797h.
pub fn free_at(m: &mut Machine, at: u32, file: u32, line: u32) {
    let p = m.r32(at);
    if p != 0 && p != FREED {
        release(m, p, file, line);
        m.w32(at, FREED);
    }
}

/// 69F39: a pool's block (+4) back to the heap (jmem.c line 54h).
pub fn pool_done(m: &mut Machine, pool: u32) {
    free_at(m, pool + 4, JMEM_C, 0x54);
}

/// 80446: the interface's two blocks.
pub fn free_interface(m: &mut Machine) {
    free_at(m, 0x1A_5B18, INTRFACE_C, 0x43);
    free_at(m, 0x19_5BE4, INTRFACE_C, 0x44);
}

/// 3F699: text.c's two blocks.
pub fn free_text(m: &mut Machine) {
    free_at(m, 0x19_9648, TEXT_C, 0x3D1);
    free_at(m, 0x19_964C, TEXT_C, 0x3D2);
}

/// 3503D: the sky's four blocks.
pub fn free_sky(m: &mut Machine) {
    for (k, at) in [0x19_8500, 0x19_8504, 0x19_70E0, 0x19_70E4].into_iter().enumerate() {
        free_at(m, at, SKY_C, 0x170 + k as u32);
    }
}

const SAMPLES: u32 = 0x1A_8430;

/// 85CFC: objlib.c's 100h sample slots (10h bytes at 1A8430: +0 the id,
/// +4 the size, +8 the data): each one held is unlocked (9957D, by
/// address, the data and size + 400h), freed (line 570h) and emptied
/// (data 0, id -1); then the count [1A9434] = 0.
pub fn free_samples(m: &mut Machine, h: &mut impl ShutdownHooks) {
    for k in 0..0x100 {
        let s = SAMPLES + k * 0x10;
        let p = m.r32(s + 8);
        if p != 0 {
            let size = m.r32(s + 4);
            h.call(m, 0x9_957D, &[p, size.wrapping_add(0x400)]);
            free_at(m, s + 8, OBJLIB_C, 0x570);
            m.w32(s + 8, 0);
            m.w32(s, 0xFFFF_FFFF);
        }
    }
    m.w32(0x1A_9434, 0);
}

/// The hands' pictures' A0024 for real.
struct Frees;

impl WeaponHooks for Frees {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        debug_assert_eq!(addr, 0xA_0024);
        release(m, args[0], args[1], args[2]);
        0
    }
}

/// 4F5F3: the game's start-up undone.
pub fn shutdown(m: &mut Machine, h: &mut impl ShutdownHooks) {
    h.call(m, 0x15_2BA8, &[]);
    h.call(m, 0x12_A230, &[]);
    for at in ARCHIVES {
        archive::close(m, m.r32(at));
    }
    for k in 0..0x7F {
        free_at(m, PICTURES + 4 * k, INIT_C, 0x13A);
    }
    let (x, y) = (m.r32(0x19_97FC), m.r32(0x19_9800));
    h.call(m, 0xC_E88D, &[x, y]);
    free_at(m, 0x19_5DA4, INIT_C, 0x13F);
    map::free_tables(m);
    h.call(m, 0x8_6314, &[]);
    model::done(m);
    pool_done(m, 0x19_5E18);
    free_interface(m);
    h.call(m, 0x7_EF20, &[]);
    for (k, at) in BLOCKS.into_iter().enumerate() {
        free_at(m, at, INIT_C, 0x146 + k as u32);
    }
    weapon::free(m, &mut Frees);
    setups::free_casts(m);
    free_text(m);
    for k in 0..5 {
        free_at(m, FIVE + 4 * k, INIT_C, 0x168);
    }
    free_sky(m);
    factiontxt::free_factions(m);
    h.call(m, 0x6_8B1B, &[]);
    free_samples(m, h);
    crate::disk::free_tables(m);
}

/// 4FEEA: XnGine's last shut-downs (143700, 142764, C0580), by address.
pub fn xn_done(m: &mut Machine, h: &mut impl ShutdownHooks) {
    for a in [0x14_3700, 0x14_2764, 0xC_0580] {
        h.call(m, a, &[]);
    }
}

/// 5003D: TEXT.RSC's handle closed (3D3F0), the game shut down (4F5F3),
/// XnGine's (4FEEA) and 149EF8.
pub fn quit_all(m: &mut Machine, h: &mut impl ShutdownHooks) {
    clib::close(m, m.r32(TEXT_HANDLE));
    shutdown(m, h);
    xn_done(m, h);
    h.call(m, 0x14_9EF8, &[]);
}

/// 4BA70: the ten words at 199788 main sets after the game's init (13h,
/// 5Eh, 22h, 14h, 18h, 10h, 21h, 0Eh, 57h, 8).
pub fn main_tables(m: &mut Machine) {
    for (k, v) in [0x13, 0x5E, 0x22, 0x14, 0x18, 0x10, 0x21, 0x0E, 0x57, 8].into_iter().enumerate() {
        m.w16(0x19_9788 + 2 * k as u32, v);
    }
}

const KLUDGE_C: u32 = 0x17_1044;
const LINE: u32 = 0x19_03A4;

/// sscanf(s, "%d") as A16F8 reads it: blanks skipped, an optional sign,
/// the digits; None with no digit (the local is left as it was).
fn scan_int(m: &Machine, mut s: u32) -> Option<u32> {
    while matches!(m.r8(s), b' ' | b'\t' | b'\n' | b'\r' | 0x0B | 0x0C) {
        s = s.wrapping_add(1);
    }
    let neg = match m.r8(s) {
        b'-' => {
            s = s.wrapping_add(1);
            true
        }
        b'+' => {
            s = s.wrapping_add(1);
            false
        }
        _ => false,
    };
    let mut v: u32 = 0;
    let mut any = false;
    while m.r8(s).is_ascii_digit() {
        v = v.wrapping_mul(10).wrapping_add((m.r8(s) - b'0') as u32);
        any = true;
        s = s.wrapping_add(1);
    }
    any.then(|| if neg { v.wrapping_neg() } else { v })
}

/// 44D03(1), as the quit path calls it: verstr.dat read as 44D03(0) does
/// (`gameinit::version`), its build number scanned from 1903BA and shown
/// through the console (9DA1C at kludge.c line 5Ah, 9DAEE "%d.\n", by
/// address). A build that doesn't scan passes the stack local the
/// original leaves: `stale`.
pub fn version_shown(m: &mut Machine, h: &mut impl ShutdownHooks, stale: u32) -> Option<()> {
    let mut fd = 0xFFFF_FFFF;
    for (line, root) in [(0x4E, 0x19_17E4), (0x51, 0x19_1834)] {
        crate::heap::mc_site(m, KLUDGE_C, line);
        crate::printf::sprintf_args(m, LINE, 0x17_104D, &[root])?;
        fd = clib::open(m, LINE, 0x200, 0);
        if (fd as i32) >= 0 {
            break;
        }
    }
    if (fd as i32) < 0 {
        return Some(());
    }
    clib::read(m, fd, LINE, 0x50);
    let build = scan_int(m, 0x19_03BA).unwrap_or(stale);
    h.call(m, 0x9_DA1C, &[0x5A, KLUDGE_C]);
    h.call(m, 0x9_DAEE, &[0x17_105D, build]);
    clib::close(m, fd);
    Some(())
}

/// 4FF57(msg): the clean exit - the note (init.c line 1B8h) and the debug
/// print A148C ("Clean exit initiated."), [18DC24] = 0, [187CAD] = 0,
/// [1962AA] = 1, everything shut down (5003D), the console told (9DA1C
/// at line 1C1h with "TES: Daggerfall v1.07.", or at 1C3h with `msg`),
/// the version shown (44D03(1)), the hard-disk root's bethesda.inf
/// removed (line 1C7h) and exit(0) (9DB11, by address; the game has
/// ended).
pub fn quit(m: &mut Machine, h: &mut impl ShutdownHooks, msg: u32, stale: u32) -> Option<()> {
    crate::heap::mc_site(m, INIT_C, 0x1B8);
    crate::object::debug_print(m)?;
    m.w32(0x18_DC24, 0);
    m.w32(0x18_7CAD, 0);
    m.w8(0x19_62AA, 1);
    quit_all(m, h);
    if msg == 0 {
        h.call(m, 0x9_DA1C, &[0x1C1, INIT_C]);
        h.call(m, 0x9_DAEE, &[0x17_523C]);
    } else {
        h.call(m, 0x9_DA1C, &[0x1C3, INIT_C]);
        h.call(m, 0x9_DAEE, &[msg]);
    }
    version_shown(m, h, stale)?;
    crate::heap::mc_site(m, INIT_C, 0x1C7);
    crate::printf::sprintf_args(m, LINE, 0x17_5260, &[0x19_17E4, 0x17_5253])?;
    clib::remove(m, LINE);
    h.call(m, 0x9_DB11, &[0]);
    m.exit_code = Some(0);
    None
}
