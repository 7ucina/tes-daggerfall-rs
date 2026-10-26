//! args.c: reading the configuration file (Z.CFG, named on the command
//! line) at start-up, 827C3.
//!
//! The file is read as "%s %s" pairs through the C library's stdio; a
//! key that matches one of the keywords below (without regard to case)
//! sets its variable, any other pair is ignored (Z.CFG's own "type",
//! "rendergame" and "maxSpeed" among them). Keys and values go into the
//! routine's 20h-byte stack buffers with an unbounded %s: a longer key
//! runs on into the value buffer, a longer value into the saved name and
//! FILE pointers and on into the saved registers (None there).
//!
//! path (hard-disk root 1917E4, a backslash appended if missing, copied
//! to 191884; flag 1), pathcd (CD root 191834, the same; flag 1), mapfile
//! (195C50; flag 4) are needed: without flag 1 or 4 the game prints why
//! and exits with code 5. A mapfile starting with 'd' sets [1789FA] = 3.

use crate::character::atoi;
use crate::cstring::{stricmp, strcat_at, strcpy_at, strlen};
use crate::heap::{mc_enter, mc_leave, mc_site};
use crate::machine::Machine;
use crate::object::debug_print;
use crate::stdio::{fclose, fopen, fscanf};

pub const HD_ROOT: u32 = 0x19_17E4;
pub const CD_ROOT: u32 = 0x19_1834;
pub const ROOT: u32 = 0x19_1884;
pub const MAPFILE: u32 = 0x19_5C50;
/// Bits 1 (a path given) and 4 (a mapfile given).
pub const GIVEN: u32 = 0x1A_5C29;
/// "args.c", the file name the call-site notes carry.
const ARGS_C: u32 = 0x17_6A88;
const MODE_R: u32 = 0x17_6A8F;
const PAIR: u32 = 0x17_6A91;
const BACKSLASH: u32 = 0x17_6A9C;

/// The routine's stack frame, in the port's scratch area: key (20h),
/// value (20h), name, FILE, the missing flag (ebp-60h .. ebp-15h).
pub const FRAME: u32 = 0x3E_8000;
const KEY: u32 = FRAME;
const VALUE: u32 = FRAME + 0x20;
const NAME: u32 = FRAME + 0x40;
const FP: u32 = FRAME + 0x44;
const MISSING: u32 = FRAME + 0x48;
/// ebp-14h: the saved registers start here.
const FRAME_END: u32 = FRAME + 0x4C;
/// fscanf's two pointer arguments.
const ARGS: u32 = FRAME + 0x80;

pub trait ConfigHooks {
    /// 9DAEE: print a message (the missing-key complaints).
    fn print(&mut self, m: &mut Machine, msg: u32);
    /// 9DB11: exit the program with `code`.
    fn exit(&mut self, m: &mut Machine, code: u32);
}

#[derive(Clone, Copy)]
enum Set {
    Byte(u32),
    Word(u32),
    Dword(u32),
    /// atoi << 10.
    Kilo(u32),
    /// Checked strcpy: destination, size noted, line.
    Copy(u32, u32, u32),
    /// The same through the pointer at this address.
    CopyAt(u32, u32, u32),
}

/// The keywords after path and pathcd, in the original's order.
const KEYWORDS: &[(u32, Set)] = &[
    (0x17_6AA5, Set::CopyAt(0x17_88E4, 4, 0x56)), // controls
    (0x17_6AAE, Set::Byte(0x19_6278)),            // fadecolor
    (0x17_6AB8, Set::Copy(MAPFILE, 0xC, 0x5E)),   // mapfile (flag 4)
    (0x17_6AC0, Set::Word(0x1A_5BE2)),            // faction
    (0x17_6AC8, Set::Byte(0x19_62AC)),            // fpu
    (0x17_6ACC, Set::Dword(0x1A_5BDC)),           // startMap
    (0x17_6AD5, Set::Byte(0x19_62A6)),            // artifact
    (0x17_6ADE, Set::Word(0x1A_5BE0)),            // facloop
    (0x17_6AE6, Set::Copy(0x19_5C94, 0x14, 0x77)), // custom
    (0x17_6AED, Set::Copy(0x19_5C5C, 0x14, 0x7B)), // item
    (0x17_6AF2, Set::Byte(0x1A_5C28)),            // gender
    (0x17_6AF9, Set::Byte(0x19_62AD)),            // ps2fix
    (0x17_6B00, Set::Byte(0x19_626B)),            // user
    (0x17_6B05, Set::Byte(0x1A_5C2B)),            // region
    (0x17_6B0C, Set::Byte(0x1A_5C26)),            // debug
    (0x17_6B12, Set::Copy(0x1A_5B38, 0x50, 0x93)), // blockStr
    (0x17_6B1B, Set::Dword(0x15_3404)),           // helmet
    (0x17_6B22, Set::Copy(0x1A_5B88, 0x50, 0x9B)), // maps
    (0x17_6B27, Set::Byte(0x1A_5C25)),            // marker
    (0x17_6B2E, Set::Dword(0x1A_5BD8)),           // seed
    (0x17_6B33, Set::Byte(0x19_62B3)),            // stereo
    (0x17_6B3A, Set::Kilo(0x1A_9B34)),            // objmemsize
    (0x17_6B45, Set::Dword(0x18_5208)),           // TextureMemory
    (0x17_6B53, Set::Dword(0x19_5DBC)),           // MagicRepair
    (0x17_6B5F, Set::Byte(0x1A_5C27)),            // cheatMode
];

/// 9DA1C: the call-site note and the checker's operation 0Bh.
fn note(m: &mut Machine, line: u32) {
    note_at(m, ARGS_C, line);
}

/// 9DA1C with its file.
pub(crate) fn note_at(m: &mut Machine, file: u32, line: u32) {
    mc_site(m, file, line);
    mc_enter(m, 0xB);
    mc_leave(m);
}

/// A root (path or pathcd): copied, a backslash added if it does not end
/// with one, then copied again to the root in use.
fn root(m: &mut Machine, dst: u32, lines: [u32; 3]) {
    strcpy_at(m, dst, VALUE, 0x50, ARGS_C, lines[0]);
    let len = strlen(m, dst);
    if m.r8(dst.wrapping_sub(1).wrapping_add(len)) != b'\\' {
        strcat_at(m, dst, BACKSLASH, ARGS_C, lines[1], 0x50);
    }
    strcpy_at(m, ROOT, VALUE, 0x50, ARGS_C, lines[2]);
    m.w8(GIVEN, m.r8(GIVEN) | 1);
}

fn apply(m: &mut Machine) {
    if stricmp(m, KEY, 0x17_6A97) == 0 {
        root(m, HD_ROOT, [0x46, 0x48, 0x49]);
        return;
    }
    if stricmp(m, KEY, 0x17_6A9E) == 0 {
        root(m, CD_ROOT, [0x4E, 0x50, 0x51]);
        return;
    }
    for &(kw, set) in KEYWORDS {
        if stricmp(m, KEY, kw) != 0 {
            continue;
        }
        let n = atoi(m, VALUE) as u32;
        match set {
            Set::Byte(a) => m.w8(a, n as u8),
            Set::Word(a) => m.w16(a, n as u16),
            Set::Dword(a) => m.w32(a, n),
            Set::Kilo(a) => m.w32(a, n << 10),
            Set::Copy(dst, size, line) => {
                strcpy_at(m, dst, VALUE, size, ARGS_C, line);
                if dst == MAPFILE {
                    m.w8(GIVEN, m.r8(GIVEN) | 4);
                }
            }
            Set::CopyAt(ptr, size, line) => {
                let dst = m.r32(ptr);
                strcpy_at(m, dst, VALUE, size, ARGS_C, line);
            }
        }
        return;
    }
}

/// 827C3: read the configuration file named at `name`. None where the
/// game exits (a path or the mapfile missing: after the messages) or a
/// token overruns the stack frame.
pub fn load(m: &mut Machine, h: &mut impl ConfigHooks, name: u32) -> Option<()> {
    m.w32(NAME, name);
    m.w8(MISSING, 0);
    note(m, 0x3E);
    let fp = fopen(m, name, MODE_R)?;
    m.w32(FP, fp);
    if fp != 0 {
        loop {
            m.w32(ARGS, KEY);
            m.w32(ARGS + 4, VALUE);
            let fp = m.r32(FP);
            let r = m.guard(|m| fscanf(m, fp, PAIR, ARGS))??;
            // the %s fields are unbounded: past the frame's locals they
            // overwrite the saved registers
            if KEY + strlen(m, KEY) >= FRAME_END || VALUE + strlen(m, VALUE) >= FRAME_END {
                return None;
            }
            if r == 0xFFFF_FFFF {
                break;
            }
            apply(m);
        }
        note(m, 0xC4);
        let fp = m.r32(FP);
        m.guard(|m| fclose(m, fp))??;
    }
    if m.r8(GIVEN) & 1 == 0 {
        note(m, 0xC9);
        h.print(m, 0x17_6B69);
        m.w8(MISSING, 1);
    }
    if m.r8(GIVEN) & 4 == 0 {
        note(m, 0xCF);
        h.print(m, 0x17_6B82);
        m.w8(MISSING, 1);
    } else if m.r8(MAPFILE) == b'd' {
        m.w8(0x17_89FA, 3);
    }
    if m.r8(MISSING) != 0 {
        note(m, 0xD8);
        h.print(m, 0x17_6B9F);
        h.exit(m, 5);
        return None;
    }
    if m.r32(0x18_7CAD) != 0 {
        mc_site(m, ARGS_C, 0xDD);
    } else {
        mc_site(m, ARGS_C, 0xDF);
    }
    debug_print(m)
}
