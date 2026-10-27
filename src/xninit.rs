//! XnGine's initialisation, 4FDB8 (a step of main's boot): the tables the
//! 3D renderer reads, the screen buffer, the renderer's self-patched code
//! immediates, the shading tables loaded from LIGHT.DAT and SHADE.000, the
//! palette PAL.RAW and the world file WOODS.WLD's header and table.
//!
//! Everything it does to memory is ported; what it asks of the machine
//! goes through `XnHooks`: the interrupts (DPMI 31h, the mouse 33h, the
//! video BIOS 10h, the keyboard BIOS 16h, DOS 21h), whose defaults answer
//! as harness/dos.py's model of the extender does (the vectors were made
//! under it), and the timer wait CE918 (the default moves the BIOS clock
//! [46C] on by the ticks asked, as harness/xninit.py does).
//!
//! Environment answers that land in memory (kept, so the port is exact
//! under the same environment): [147950]/[147952] are what DPMI 0002h
//! (segment to descriptor) gave (the model fails it: 8001h); [147960] is
//! the PSP segment DOS 51h gave times 16 (the model fails 51h, leaving BX
//! at A000h: A0000h); [1997FC]/[199800] the mouse's sensitivities (int 33h
//! 1Bh; the model leaves BX/CX as the caller had them - `init`'s `ebx`,
//! `ecx`); [142304] the selector DOS 35h's ES held (the flat data
//! selector 10h); [14291F] the video mode BIOS 0Fh reported (the model
//! leaves AL 0). VESA is never found under the model (DPMI 0100h fails),
//! so 143600 takes mode 13h.
//!
//! Unchecked against the original: the out-of-memory exits (each prints its
//! message and quits; the port runs the original's clean-ups through
//! `call` and ends with exit code 0), and the file loader's fatal box
//! after a missing file (C0E8C: 50069, then the clean-up, then exit 1).

use crate::archive::ArchiveHooks;
use crate::disk;
use crate::heap::{alloc, checked_malloc};
use crate::machine::Machine;
use crate::random;

/// What an interrupt is given and gives back (the general registers and
/// the carry flag).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Regs {
    pub eax: u32,
    pub ebx: u32,
    pub ecx: u32,
    pub edx: u32,
    pub esi: u32,
    pub edi: u32,
    pub cf: bool,
}

/// The flat data selector the harness's GDT gives DS/ES (emu.SEL_DATA).
pub const SEL_DATA: u32 = 0x10;
/// The code selector (emu.SEL_CODE).
pub const SEL_CODE: u32 = 0x08;

pub trait XnHooks: ArchiveHooks {
    /// An interrupt; the default is harness/dos.py's model.
    fn int(&mut self, m: &mut Machine, n: u8, r: &mut Regs) {
        model_int(m, n, r)
    }
    /// CE918: wait `ticks` of the BIOS clock.
    fn wait(&mut self, m: &mut Machine, ticks: u32) {
        let t = m.r32(0x46C);
        m.w32(0x46C, t.wrapping_add(ticks));
    }
    /// A routine reached by address: the clean-ups of the exit paths, and
    /// a path resolver at [1A4A04] other than disk.c's 6D13E. Returns EAX.
    fn call(&mut self, m: &mut Machine, addr: u32, eax: u32) -> u32;
}

/// harness/dos.py's answers, for the interrupts XnGine's init makes.
pub fn model_int(m: &mut Machine, n: u8, r: &mut Regs) {
    match n {
        0x21 => model_int21(m, r),
        0x31 => model_int31(r),
        0x33 => r.eax &= 0xFFFF_0000,
        _ => {} // 10h video, 16h keyboard: nothing
    }
}

fn fail(r: &mut Regs, code: u32) {
    r.cf = true;
    r.eax = code;
}

fn model_int31(r: &mut Regs) {
    match r.eax & 0xFFFF {
        0x0006 => {
            r.ecx = 0;
            r.edx = 0;
            r.cf = false;
        }
        0x0202 | 0x0204 => {
            r.ecx = SEL_CODE;
            r.edx = 0;
            r.cf = false;
        }
        0x0502 | 0x0600 | 0x0601 | 0x0507 | 0x0703 | 0x0702 | 0x0203 | 0x0205 => r.cf = false,
        _ => fail(r, 0x8001),
    }
}

fn cstr(m: &Machine, mut a: u32) -> String {
    let mut s = String::new();
    loop {
        let c = m.r8(a);
        if c == 0 {
            return s;
        }
        s.push(c as char);
        a = a.wrapping_add(1);
    }
}

fn model_int21(m: &mut Machine, r: &mut Regs) {
    let ah = (r.eax >> 8) & 0xFF;
    let al = r.eax & 0xFF;
    match ah {
        0x25 => {}
        0x35 => r.ebx = 0,
        0x3D => match m.dos.open(&cstr(m, r.edx)) {
            Ok(h) => {
                r.cf = false;
                r.eax = h as u32;
            }
            Err(e) => fail(r, e as u32),
        },
        0x3E => match m.dos.close(r.ebx as u16) {
            Ok(()) => r.cf = false,
            Err(e) => fail(r, e as u32),
        },
        0x3F => match m.dos.read(r.ebx as u16, r.ecx) {
            Ok(b) => {
                for (i, &x) in b.iter().enumerate() {
                    m.w8(r.edx.wrapping_add(i as u32), x);
                }
                r.cf = false;
                r.eax = b.len() as u32;
            }
            Err(e) => fail(r, e as u32),
        },
        0x42 => {
            // an origin above 2 is DOS error 1 (C0DE7 sets only AH)
            if !m.dos.is_open(r.ebx as u16) {
                return fail(r, 6);
            }
            if al > 2 {
                return fail(r, 1);
            }
            let off = ((r.ecx & 0xFFFF) << 16) | (r.edx & 0xFFFF);
            match m.dos.seek(r.ebx as u16, off as i32, al as u8) {
                Ok(p) => {
                    r.edx = p >> 16;
                    r.cf = false;
                    r.eax = p & 0xFFFF;
                }
                Err(e) => fail(r, e as u32),
            }
        }
        _ => fail(r, 1),
    }
}

fn int(h: &mut impl XnHooks, m: &mut Machine, n: u8, r: Regs) -> Regs {
    let mut r = r;
    h.int(m, n, &mut r);
    r
}

/// x86 `div r/m32` of EDX:EAX; a zero divisor or a quotient past 32 bits
/// raises #DE, which the game's handler skips with EAX = EDX = 0.
fn udiv(hi: u32, lo: u32, d: u32) -> (u32, u32) {
    let n = ((hi as u64) << 32) | lo as u64;
    match n.checked_div(d as u64) {
        Some(q) if q <= u32::MAX as u64 => (q as u32, (n % d as u64) as u32),
        _ => (0, 0),
    }
}

/// x86 `idiv r/m32`, with the handler's 0, 0 on #DE.
fn idiv(hi: u32, lo: u32, d: u32) -> (u32, u32) {
    let n = (((hi as u64) << 32) | lo as u64) as i64;
    let d = d as i32 as i64;
    match n.checked_div(d) {
        Some(q) if q >= i32::MIN as i64 && q <= i32::MAX as i64 => (q as i32 as u32, (n % d) as i32 as u32),
        _ => (0, 0),
    }
}

/// `cdq; shld edx, eax, k; shl eax, k`: v sign-extended, shifted left k.
fn wide_shl(v: u32, k: u32) -> (u32, u32) {
    let w = ((v as i32 as i64) << k) as u64;
    ((w >> 32) as u32, w as u32)
}

// --- the exits nothing in the vectors reaches

/// An out-of-memory exit: the clean-ups by address, the message, exit 0.
fn quit(h: &mut impl XnHooks, m: &mut Machine, cleanups: &[u32]) -> Option<()> {
    for &a in cleanups {
        h.call(m, a, 0);
    }
    m.exit_code = Some(0);
    None
}

/// C0E8C: the file loader's error: [CDE2F] = EAX, the fatal box with the
/// message at `msg`, then (if it returns) the clean-up 143700, the path
/// terminated with "\r\n$" and exit 1.
fn file_error(h: &mut impl XnHooks, m: &mut Machine, eax: u32, msg: u32) -> Option<u32> {
    m.w32(0xC_DE2F, eax);
    if m.fatal_box(|m| h.error(m, msg)) {
        return None;
    }
    h.call(m, 0x14_3700, 0);
    let mut at = PATH_BUF;
    let mut n = 0x4Cu32;
    while m.r8(at) != 0 {
        at = at.wrapping_add(1);
        n = n.wrapping_sub(1);
        if n == 0 {
            break;
        }
    }
    m.w32(at, 0x24_0A0D);
    m.exit_code = Some(1);
    None
}

// --- small routines

/// CE957: clear the keyboard BIOS's bit 5 of [417], then int 16h AH=1.
fn keyboard(h: &mut impl XnHooks, m: &mut Machine, r: Regs) {
    let v = m.r8(0x417);
    m.w8(0x417, v & 0xDF);
    int(h, m, 0x16, Regs { eax: (r.eax & 0xFFFF_00FF) | 0x100, ..r });
}

/// C9F29: a DOS memory block for XnGine (DPMI 0100h), its selector kept.
fn dos_block(h: &mut impl XnHooks, m: &mut Machine, r: Regs) {
    let a = int(h, m, 0x31, Regs { eax: 0x100, ebx: 0xFFF, ..r });
    if a.cf {
        return;
    }
    m.w16(0xC_5478, a.edx as u16);
    let b = Regs { ebx: (a.ebx & 0xFFFF_0000) | (a.eax & 0xFFFF), ecx: 0xFFF0, eax: (a.eax & 0xFFFF_0000) | 0xFF26, ..a };
    int(h, m, 0x31, b);
}

/// CE8A0: the mouse's sensitivities (int 33h 1Bh): CL to [EDX], BL to [EAX].
fn sensitivity(h: &mut impl XnHooks, m: &mut Machine, r: Regs, eax: u32, edx: u32) {
    let a = int(h, m, 0x33, Regs { eax: 0x1B, edx, ..r });
    m.w8(edx, a.ecx as u8);
    m.w8(eax, a.ebx as u8);
}

/// CE8A0 for callers: `r` is the caller's registers (pushad keeps them;
/// harness/dos.py's int 33h leaves EBX/ECX as they came, so the bytes
/// stored are the caller's BL and CL).
pub fn mouse_get(h: &mut impl XnHooks, m: &mut Machine, r: Regs, x: u32, y: u32) {
    sensitivity(h, m, r, x, y);
}

/// 149F0C: lock the region `at`, `n` bytes (DPMI 0600h); a failure exits.
fn lock(h: &mut impl XnHooks, m: &mut Machine, r: Regs, at: u32, n: u32) -> Option<()> {
    let a = int(h, m, 0x31, Regs { eax: 0x600, ebx: at >> 16, ecx: at & 0xFFFF, esi: n >> 16, edi: n & 0xFFFF, ..r });
    if a.cf {
        return quit(h, m, &[0x14_2764, 0x15_2BA8, 0x14_3700]);
    }
    Some(())
}

/// 149E00: the work memory (EAX + 20h bytes, at least 10000h), the
/// selectors for 40h and A000h, the PSP, and the tables: reciprocals of
/// FFFFh and FFFFFFFFh for 0..3FEh, and the colour dwords.
fn tables(h: &mut impl XnHooks, m: &mut Machine, r: Regs, n: u32) -> Option<()> {
    let mut size = n.wrapping_add(0x20);
    if (size as i32) < 0x10000 {
        size = 0x10000;
    }
    let p = checked_malloc(m, size);
    if p == 0 {
        return quit(h, m, &[0x14_2764, 0x15_2BA8, 0x14_3700]);
    }
    m.w32(0x14_7958, p);
    m.w32(0x14_7954, p.wrapping_add(0x1F) & !0x1F);
    let a = int(h, m, 0x31, Regs { eax: (p.wrapping_add(0x1F) & 0xFFFF_0000) | 2, ebx: (r.ebx & 0xFFFF_0000) | 0x40, ..r });
    m.w16(0x14_7950, a.eax as u16);
    let b = int(h, m, 0x31, Regs { eax: (a.eax & 0xFFFF_0000) | 2, ebx: (a.ebx & 0xFFFF_0000) | 0xA000, ..a });
    m.w16(0x14_7952, b.eax as u16);
    let c = int(h, m, 0x21, Regs { eax: (b.eax & 0xFFFF_00FF) | 0x5100, ..b });
    let psp = (c.ebx & 0xFFFF) << 4;
    m.w32(0x14_7960, psp);
    m.w32(0x14_795C, psp.wrapping_add(0x80));
    m.w32(0x14_7980, 0xFFFF);
    for c in 1..0x3FFu32 {
        m.w32(0x14_7980 + 4 * c, 0xFFFF / c);
    }
    m.w32(0x14_8980, 0xFFFF_FFFF);
    for c in 1..0x3FFu32 {
        m.w32(0x14_8980 + 4 * c, 0xFFFF_FFFF / c);
    }
    for i in 0..0x100u32 {
        m.w32(0x14_9980 + 4 * i, i.wrapping_mul(0x0101_0101));
    }
    lock(h, m, c, 0xA_12B8, 0x400)
}

/// 1438FC: the clip window.
fn window(m: &mut Machine, x: u32, y: u32, w: u32, h: u32) {
    m.w32(0x14_2940, x);
    m.w32(0x14_2944, y);
    m.w32(0x14_2948, w);
    m.w32(0x14_294C, h);
}

/// 1438DC: the row offsets, 300h rows of the screen's width.
fn rows(m: &mut Machine) {
    let w = m.r32(SCREEN_W);
    let mut v = 0u32;
    for i in 0..0x300u32 {
        m.w32(0x14_2950 + 4 * i, v);
        v = v.wrapping_add(w);
    }
}

const SCREEN_W: u32 = 0x14_2930;
const SCREEN_H: u32 = 0x14_2934;
const SCREEN_SIZE: u32 = 0x14_2938;
const MODE_OLD: u32 = 0x14_291F;
const MODE: u32 = 0x14_291B;

/// 143870: mode 13h by the BIOS, the old mode kept first.
fn mode13(h: &mut impl XnHooks, m: &mut Machine, r: Regs) {
    let mut r = r;
    if m.r32(MODE_OLD) == 0 {
        r = int(h, m, 0x10, Regs { eax: 0xF00, ..r });
        m.w32(MODE_OLD, r.eax & 0xFF);
    }
    m.w32(MODE, 0x13);
    int(h, m, 0x10, Regs { eax: 0x13, ..r });
    m.w32(SCREEN_W, 0x140);
    m.w32(SCREEN_H, 0xC8);
    m.w32(SCREEN_SIZE, 0xFA00);
    window(m, 0, 0, 0x140, 0xC8);
    rows(m);
}

/// 15FE6F: a VESA call through DPMI 0300h (simulate real-mode int 10h);
/// carry unless it ran and AX came back 4Fh.
fn vesa(h: &mut impl XnHooks, m: &mut Machine, r: Regs, eax: u32) -> (Regs, bool) {
    m.w32(0x15_FA24, eax);
    m.w32(0x15_FA18, r.ebx);
    m.w32(0x15_FA20, r.ecx);
    m.w32(0x15_FA1C, r.edx);
    let a = int(h, m, 0x31, Regs { eax: 0x300, ebx: 0x10, ecx: 0, edi: 0x15_FA08, ..r });
    if a.cf {
        return (a, true);
    }
    (a, m.r16(0x15_FA24) != 0x4F)
}

/// 15FC00: look for VESA 1.02+ (a DOS block for its info, 4F00h); false
/// (carry) when there is none.
fn find_vesa(h: &mut impl XnHooks, m: &mut Machine, r: Regs) -> bool {
    m.w8(0x15_FA60, 0);
    let a = int(h, m, 0x31, Regs { eax: 0x100, ebx: 0x30, ..r });
    if a.cf {
        return false;
    }
    m.w16(0x15_FA2C, a.eax as u16);
    m.w16(0x15_FA2A, a.eax as u16);
    let sel = a.edx & 0xFFFF;
    m.w32(0x15_FA00, sel);
    let b = int(h, m, 0x31, Regs { eax: 6, ebx: sel, edx: sel, ..a });
    m.w16(0x15_FA04, b.edx as u16);
    m.w16(0x15_FA06, b.ecx as u16);
    let (c, carry) = vesa(h, m, b, 0x4F00);
    if !carry {
        let info = m.r32(0x15_FA04);
        if m.r32(info) == 0x4153_4556 && m.r16(info + 4) >= 0x102 {
            m.w8(0x15_FA60, 1);
            return true;
        }
    }
    let sel = m.r32(0x15_FA00);
    int(h, m, 0x31, Regs { eax: 0x101, edx: sel, ..c });
    m.w32(0x15_FA00, 0);
    false
}

/// 15FDAA: the mode's granularity steps (4F01h); false (carry) on failure.
fn mode_info(h: &mut impl XnHooks, m: &mut Machine, r: Regs, mode: u32) -> bool {
    let (_, carry) = vesa(h, m, Regs { ecx: mode, ..r }, 0x4F01);
    if carry {
        return false;
    }
    let info = m.r32(0x15_FA04);
    let g = m.r16(info + 4) as u32;
    if g == 0 {
        return false;
    }
    let step = 0x40 / g;
    if step == 0 {
        return false;
    }
    m.w16(0x15_FA3A, step as u16);
    let mut v = 0u32;
    for i in 0..0x10u32 {
        m.w16(0x15_FA3C + 2 * i, v as u16);
        v = v.wrapping_add(step);
    }
    true
}

/// 15FCA7: set VESA mode `mode` (4F02h, with the linear frame buffer when
/// there is one); false (carry) on failure.
fn set_vesa(h: &mut impl XnHooks, m: &mut Machine, r: Regs, mode: u32) -> bool {
    let mut r = r;
    if m.r32(MODE_OLD) == 0 {
        let (a, _) = vesa(h, m, r, 0x4F03);
        r = a;
        m.w32(MODE_OLD, m.r32(0x15_FA18) & 0xFF);
    }
    m.w32(MODE, mode);
    if !mode_info(h, m, r, mode) {
        m.w32(MODE_OLD, 0);
        return false;
    }
    let info = m.r32(0x15_FA04);
    for i in 0..0x100u32 {
        let b = m.r8(info.wrapping_add(i));
        m.w8(0x15_FA6D + i, b);
    }
    let mut bx = m.r32(MODE);
    if m.r32(0x15_FA95) != 0 {
        bx |= 0x4000;
    }
    let (a, carry) = vesa(h, m, Regs { ebx: bx, ..r }, 0x4F02);
    if carry {
        m.w32(MODE_OLD, 0);
        return false;
    }
    let w = m.r16(0x15_FA7F) as u32;
    m.w32(SCREEN_W, w);
    let ht = m.r16(0x15_FA81) as u32;
    m.w32(SCREEN_H, ht);
    m.w32(SCREEN_SIZE, w.wrapping_mul(ht));
    let lfb = m.r32(0x15_FA95);
    if lfb != 0 {
        let k = m.r8(0x15_FA8A).wrapping_add(1);
        m.w8(0x15_FA8A, k);
        let size = m.r32(SCREEN_SIZE).wrapping_mul(k as u32);
        let b = int(h, m, 0x31, Regs { eax: 0x800, ebx: lfb >> 16, ecx: lfb & 0xFFFF, esi: size >> 16, edi: size & 0xFFFF, ..a });
        if b.cf {
            m.w32(0x15_FA65, 0);
        } else {
            m.w32(0x15_FA65, (b.ebx << 16) | (b.ecx & 0xFFFF));
        }
    }
    true
}

/// 143600: the screen in mode `mode` (13h: the BIOS; else VESA), its
/// buffer (on the heap unless VESA gave a linear frame buffer), cleared;
/// [14355C] = `flag` (3 with a frame buffer). False on failure.
fn screen(h: &mut impl XnHooks, m: &mut Machine, r: Regs, mode: u32, flag: u32) -> bool {
    m.w8(0x14_355C, flag as u8);
    let have = find_vesa(h, m, r);
    let to_heap;
    if !have || mode == 0x13 {
        if mode != 0x13 {
            return false;
        }
        mode13(h, m, r);
        to_heap = true;
    } else {
        if !set_vesa(h, m, r, mode) {
            return false;
        }
        let lfb = m.r32(0x15_FA65);
        if lfb != 0 {
            m.w32(0x14_3550, lfb);
            m.w32(0x14_3554, lfb);
            m.w32(0x14_3558, 0);
            let k = m.r8(0x15_FA8A) as u32;
            m.w32(0x14_293C, k);
            let n = m.r32(SCREEN_SIZE).wrapping_mul(k) >> 2;
            for i in 0..n {
                m.w32(lfb.wrapping_add(4 * i), 0);
            }
            m.w8(0x14_355C, 3);
            m.w32(0x15_FA61, 0);
            to_heap = false;
        } else {
            to_heap = true;
        }
    }
    if to_heap {
        let size = m.r32(SCREEN_W).wrapping_mul(m.r32(SCREEN_H));
        m.w32(SCREEN_SIZE, size);
        let p = checked_malloc(m, size.wrapping_add(0x20));
        if p == 0 {
            return false;
        }
        m.w32(0x14_3558, p);
        let a = p.wrapping_add(0x1F) & !0x1F;
        m.w32(0x14_3550, a);
        m.w32(0x14_3554, a);
        for i in 0..m.r32(SCREEN_SIZE) >> 2 {
            m.w32(a.wrapping_add(4 * i), 0);
        }
        m.w32(0x14_293C, 1);
    }
    let (w, ht) = (m.r32(SCREEN_W), m.r32(SCREEN_H));
    window(m, 0, 0, w, ht);
    rows(m);
    m.w32(0x14_2923, 0);
    true
}

/// A9763: the C runtime's note after setting a vector.
fn after_setvect(m: &mut Machine) {
    if m.r8(0x18_8A42) & 8 != 0 && m.r8(0x18_8ACB) != 0 {
        m.w16(0x1A_D3D0, 0);
        let v = m.r8(0x18_8AC3);
        m.w8(0x18_8AC3, v & 0xFD);
    }
}

/// 142700: XnGine's keyboard handler on int 9 (once): the old vector kept
/// (A1272 _dos_getvect), the new one set (A12A6 _dos_setvect), both
/// regions locked.
pub fn keyboard_handler(h: &mut impl XnHooks, m: &mut Machine, r: Regs) -> Option<()> {
    if m.r8(0x14_2306) == 1 {
        return Some(());
    }
    m.w8(0x14_2306, 1);
    // A1272 _dos_getvect(9): 2502h under Phar Lap (extender 2..8), else
    // 3509h; the vector's offset (EBX after the call) and ES's selector
    let ext = m.r8(0x18_93D6);
    let call = if (2..=8).contains(&ext) {
        Regs { eax: 0x2502, ecx: (r.ecx & 0xFFFF_FF00) | 9, ebx: 9, ..r }
    } else {
        Regs { eax: 0x3509, ecx: r.ecx & 0xFFFF_FF00, ebx: 9, ..r }
    };
    let a = int(h, m, 0x21, call);
    m.w32(0x14_2300, a.ebx);
    m.w16(0x14_2304, SEL_DATA as u16);
    // A12A6 -> A970F: AH 25h (AL 4 under Phar Lap, else 9), DS = CS
    let set = if (2..=8).contains(&ext) {
        Regs { eax: 0x2504, ecx: (a.ecx & 0xFFFF_0000) | 9, ebx: 0x14_2800 | ext as u32, edx: 0x14_2840, ..a }
    } else {
        Regs { eax: 0x2509, ecx: (a.ecx & 0xFFFF_0000) | SEL_CODE, ebx: 0x14_2800 | ext as u32, edx: 0x14_2840, ..a }
    };
    let b = int(h, m, 0x21, set);
    after_setvect(m);
    lock(h, m, b, 0x14_2700, 0x1EE)?;
    lock(h, m, b, 0x14_2300, 0x397)?;
    m.w32(0x14_2393, 0x14_2397);
    Some(())
}

/// 12B100: the mouse's range (int 33h 7, 8) and position (4).
fn mouse_range(h: &mut impl XnHooks, m: &mut Machine, r: Regs) {
    let a = int(h, m, 0x33, Regs { eax: 7, ecx: 0xA, edx: 0x276, ..r });
    let b = int(h, m, 0x33, Regs { eax: 8, ecx: 0xA, edx: 0x1CC, ..a });
    int(h, m, 0x33, Regs { eax: 4, ecx: 0xA, edx: 0xA, ..b });
}

/// CE69A: the mouse's range again (7, 8), in the game's units.
fn mouse_range2(h: &mut impl XnHooks, m: &mut Machine, r: Regs) {
    let a = int(h, m, 0x33, Regs { eax: (r.eax & 0xFFFF_0000) | 7, ecx: r.ecx & 0xFFFF_0000, edx: (r.edx & 0xFFFF_0000) | 0x136, ..r });
    int(h, m, 0x33, Regs { eax: (a.eax & 0xFFFF_0000) | 8, ecx: a.ecx & 0xFFFF_0000, edx: (a.edx & 0xFFFF_0000) | 0xC2, ..a });
}

/// 12DB00: eight dwords at 12DA54 cleared, [12DA48] = [12DA4C] = 1.
fn clear_12da(m: &mut Machine) {
    for i in 0..8u32 {
        m.w32(0x12_DA54 + 4 * i, 0);
    }
    m.w32(0x12_DA48, 1);
    m.w32(0x12_DA4C, 1);
}

/// 149F4C: XnGine's divide-error handler (once): the old exception vector
/// kept (DPMI 0202h), the new one 149FC8 set (0203h), its code locked.
fn divide_handler(h: &mut impl XnHooks, m: &mut Machine, r: Regs) -> Option<()> {
    if m.r8(0x14_9D86) == 1 {
        return Some(());
    }
    m.w8(0x14_9D86, 1);
    let a = int(h, m, 0x31, Regs { eax: 0x202, ebx: 0, ..r });
    m.w16(0x14_9D84, a.ecx as u16);
    m.w32(0x14_9D80, a.edx);
    let b = int(h, m, 0x31, Regs { eax: 0x203, ebx: 0, ecx: (a.ecx & 0xFFFF_0000) | SEL_CODE, edx: 0x14_9FC8, ..a });
    lock(h, m, b, 0x14_9FC8, 0x14_A0E5 - 0x14_9FC8)
}

// --- the view: 12A2D0, 12A274, 12A3AC

const VIEW_X: u32 = 0xC_EA28;
const VIEW_Y: u32 = 0xC_EA2C;
const VIEW_W: u32 = 0xC_EA30;
const VIEW_H: u32 = 0xC_EA34;
const FOCAL_X: u32 = 0xC_EA38;
const FOCAL_Y: u32 = 0xC_EA40;

/// 12A2D0: the view's centre (x, y) and size (w, h), patched into the
/// renderer's code, then 12A3AC.
pub fn set_view(m: &mut Machine, x: u32, y: u32, w: u32, ht: u32) {
    m.w32(VIEW_X, x);
    m.w32(VIEW_Y, y);
    m.w32(VIEW_W, w);
    m.w32(VIEW_H, ht);
    for a in [0x15_83AF, 0x15_84AD, 0x15_8608, 0x14_05B4, 0x13_EA75, 0x15_BBDE, 0x15_50ED] {
        m.w32(a, x);
    }
    for a in [0x15_83C5, 0x15_84C3, 0x15_861E, 0x14_05CC, 0x13_EA8D, 0x15_BBE5, 0x15_50F7] {
        m.w32(a, y);
    }
    m.w32(0x12_A931, w);
    for a in [0x15_7622, 0x15_7802, 0x15_7B22, 0x15_7E22] {
        m.w32(a, w.wrapping_sub(1));
    }
    let wb = (w << 8).wrapping_add(0x80);
    let hb = (ht << 8).wrapping_add(0x80);
    for (a, b) in [(0x15_83B7, 0x15_83CD), (0x15_84B5, 0x15_84CB), (0x14_05BC, 0x14_05D4), (0x13_EA7D, 0x13_EA95), (0x15_8610, 0x15_8626)] {
        m.w32(a, wb);
        m.w32(b, hb);
    }
    derive(m);
}

/// 12A274: the focal lengths (x, y) and their reciprocals, then 12A3AC.
pub fn set_focal(m: &mut Machine, fx: u32, fy: u32) {
    m.w32(FOCAL_X, fx);
    m.w32(FOCAL_Y, fy);
    m.w32(0xC_EA3C, udiv(0x40, 0, fx).0);
    m.w32(0xC_EA44, udiv(0x40, 0, fy).0);
    m.w32(0x14_06E2, udiv(0x10, 0, fx).0);
    m.w32(0x14_072F, udiv(2, 0, fy).0);
    derive(m);
}

/// 14BC34: the square root (rounded down) of EDX:EAX, by bits from
/// 40000000h (or the top bit of EAX when EDX is 0). `ecx` is ECX on entry:
/// BSR of 0 leaves it.
fn isqrt(hi: u32, lo: u32, ecx: u32) -> u32 {
    let mut bit = 0x4000_0000u32;
    if hi == 0 {
        let c = if lo == 0 { ecx } else { 31 - lo.leading_zeros() };
        bit = 1u32.wrapping_shl(c.wrapping_sub(1) & 31);
    }
    let mut x = 0u32;
    loop {
        let t = x.wrapping_add(bit) as u64;
        let sq = t * t;
        let (sl, sh) = (sq as u32, (sq >> 32) as u32);
        let borrow = (sl < lo) as i64;
        let dl = sl.wrapping_sub(lo);
        let high = sh as i32 as i64 - hi as i32 as i64 - borrow;
        let dh = sh.wrapping_sub(hi).wrapping_sub(borrow as u32);
        let greater = high > 0;
        if !greater && (dh != 0 || dl == 0) {
            x = x.wrapping_add(bit);
        }
        bit >>= 1;
        if bit == 0 {
            return x;
        }
    }
}

/// 14BDF7: (a, b, c) scaled to length 10000h: each times 10000h over the
/// root of a² + b² + c²; unchanged when that root is 0.
pub fn normalise(a: u32, b: u32, c: u32) -> (u32, u32, u32) {
    let aa = (a as i32 as i64) * (a as i32 as i64);
    let bb = (b as i32 as i64) * (b as i32 as i64);
    let cc = (c as i32 as i64) * (c as i32 as i64);
    let s1 = (aa as u64).wrapping_add(bb as u64);
    let ecx = s1 as u32;
    let s = s1.wrapping_add(cc as u64);
    let len = isqrt((s >> 32) as u32, s as u32, ecx);
    if len == 0 {
        return (a, b, c);
    }
    let q = |v: u32| {
        let (hi, lo) = wide_shl(v, 16);
        idiv(hi, lo, len).0
    };
    (q(a), q(b), q(c))
}

/// 12A3AC: what the renderer derives from the view and the focal lengths:
/// scales, their reciprocals (patched into code), the normalised view
/// vectors, and the per-column and per-row slope tables 1202C0, 1212C0.
fn derive(m: &mut Machine) {
    let fx = m.r32(FOCAL_X);
    let fy = m.r32(FOCAL_Y);
    let sx = udiv(0, fx << 14, m.r32(VIEW_X)).0;
    m.w32(0xC_EA78, sx);
    let r = udiv(0x2000, 0, sx).0;
    m.w32(0xC_EA7C, r);
    m.w32(0x14_06DD, r);
    let sy = udiv(0, fy << 14, m.r32(VIEW_Y)).0;
    m.w32(0xC_EA80, sy);
    let r = udiv(0x2000, 0, sy).0;
    m.w32(0xC_EA84, r);
    m.w32(0x14_072A, r);
    m.w32(0x14_030A, udiv(0x1_0000, 0, sx.wrapping_mul(fx)).0);
    m.w32(0xC_EA99, udiv(m.r32(VIEW_X), 0, fx.wrapping_mul(fx)).0 >> 1);
    m.w32(0xC_EA9D, udiv(m.r32(VIEW_Y), 0, fy.wrapping_mul(fy)).0 >> 1);
    let (a, _, c) = normalise(fx, 0, m.r32(VIEW_X));
    m.w32(0xC_EA88, a);
    m.w32(0xC_EA8C, c);
    let (a, b, _) = normalise(fy, m.r32(VIEW_Y), 0);
    m.w32(0xC_EA90, a);
    m.w32(0xC_EA94, b);
    for (i, v) in (-0x200i32..0x200).enumerate() {
        let (hi, lo) = wide_shl(v as u32, 18);
        m.w32(0x12_02C0 + 4 * i as u32, idiv(hi, lo, fx).0);
    }
    for (i, v) in (-0x180i32..0x180).enumerate() {
        let (hi, lo) = wide_shl(v as u32, 18);
        m.w32(0x12_12C0 + 4 * i as u32, idiv(hi, lo, fy).0);
    }
    let q = udiv(0, 0x40_0000, fx).0;
    m.w32(0x15_6B74, q);
    m.w32(0x15_5996, q);
}

/// 12A254: the drawer set for mode `mode`: five dwords from the table the
/// dword at 129FC1 + `mode` points to, copied to 12A009.
pub fn set_drawers(m: &mut Machine, mode: u32) {
    m.w32(0xC_EA48, mode);
    let src = m.r32(mode.wrapping_add(0x12_9FC1));
    for i in 0..5u32 {
        let v = m.r32(src.wrapping_add(4 * i));
        m.w32(0x12_A009 + 4 * i, v);
    }
}

/// The renderer's patched code sites that get the work buffer's address.
const WORK_SITES: [u32; 26] = [
    0xC_EAA5, 0x15_6E74, 0x15_6F07, 0x15_7090, 0x15_7254, 0x15_72F4, 0x15_74B1, 0x15_5D34, 0x15_5DEC, 0x15_5EDD,
    0x15_5F84, 0x15_603C, 0x15_61AD, 0x15_647D, 0x15_6535, 0x15_6645, 0x15_66E1, 0x15_6799, 0x15_6941, 0x15_6AB7,
    0x15_6B9F, 0x15_6C40, 0x15_762E, 0x15_780E, 0x15_7B2E, 0x15_7E2E,
];

/// 12A100: the renderer's init: the divide handler, the view and focal
/// lengths as last set, the squares table 121EC0, the power-of-two masks
/// 129EC0, drawer set 8, and the 40004h-byte reciprocal buffer (its
/// address patched into the drawers).
fn renderer(h: &mut impl XnHooks, m: &mut Machine, r: Regs) -> Option<()> {
    divide_handler(h, m, r)?;
    let (x, y, w, ht) = (m.r32(VIEW_X), m.r32(VIEW_Y), m.r32(VIEW_W), m.r32(VIEW_H));
    set_view(m, x, y, w, ht);
    set_focal(m, 0xC8, 0xB4);
    for (i, c) in (-0x1000i32..0x1000).enumerate() {
        m.w32(0x12_1EC0 + 4 * i as u32, (c.wrapping_mul(c) as u32) << 8);
    }
    for b in 0..0x100u32 {
        let d = (b as u8).wrapping_sub(1);
        let v = if (b as u8) & d != 0 { 0xFF } else { d };
        m.w8(0x12_9EC0 + b, v);
    }
    set_drawers(m, 8);
    let p = checked_malloc(m, 0x4_0004);
    for a in WORK_SITES {
        m.w32(a, p);
    }
    let mut at = p.wrapping_add(0x4_0000);
    let mut d = 0x2000_0000u32;
    for _ in 0..0x1_0000 {
        m.w32(at, udiv(0x20, 0, d).0);
        at = at.wrapping_sub(4);
        d = d.wrapping_sub(0x2000);
    }
    Some(())
}

// --- XnGine's file loader (C0E24 and its helpers)

/// C0B53: the path a load is opened by.
const PATH_BUF: u32 = 0xC_0B53;
/// XnGine's data directory.
const DATA_DIR: u32 = 0x19_17E4;
/// The path resolver disk.c installs (6D13E).
const RESOLVER: u32 = 0x1A_4A04;

/// C0ED0: the data directory, a backslash unless it ends with one, then
/// `name` (at most 50h characters in all, counted on through both), into
/// C0B53.
pub fn data_path(m: &mut Machine, name: u32) -> u32 {
    let mut src = DATA_DIR;
    let mut dst = PATH_BUF;
    let mut n = 0x50u32;
    loop {
        let c = m.r8(src);
        src = src.wrapping_add(1);
        if c == 0 {
            break;
        }
        m.w8(dst, c);
        dst = dst.wrapping_add(1);
        n = n.wrapping_sub(1);
        if n == 0 {
            break;
        }
    }
    if m.r8(dst.wrapping_sub(1)) != b'\\' {
        m.w8(dst, b'\\');
        dst = dst.wrapping_add(1);
    }
    let mut src = name;
    loop {
        let c = m.r8(src);
        src = src.wrapping_add(1);
        if c == 0 {
            break;
        }
        m.w8(dst, c);
        dst = dst.wrapping_add(1);
        n = n.wrapping_sub(1);
        if n == 0 {
            break;
        }
    }
    m.w8(dst, 0);
    PATH_BUF
}

/// C0C8C: open `path` (through the resolver at [1A4A04] when set) for
/// reading; the handle, or the loader's error (exit).
fn open(h: &mut impl XnHooks, m: &mut Machine, path: u32, name: u32) -> Option<u32> {
    let mut path = path;
    let f = m.r32(RESOLVER);
    if f != 0 {
        path = if f == 0x6_D13E { disk::path(m, path)? } else { h.call(m, f, path) };
    }
    let a = int(h, m, 0x21, Regs { eax: 0x3D00, edx: path, ..Regs::default() });
    if a.cf {
        // C0CB0: EAX is the caller's (the name)
        return file_error(h, m, name, 0xC_0B00);
    }
    Some(a.eax & 0xFFFF)
}

/// C0DC4 (int 21h 3Fh): read up to `n` bytes; AX.
pub(crate) fn read(h: &mut impl XnHooks, m: &mut Machine, f: u32, to: u32, n: u32) -> u32 {
    int(h, m, 0x21, Regs { eax: 0x3F00, ebx: f, ecx: n, edx: to, ..Regs::default() }).eax
}

/// C0DE7 (int 21h AH=42h): seek; only AH is set, AL is what EAX held.
pub(crate) fn seek(h: &mut impl XnHooks, m: &mut Machine, f: u32, eax: u32, cx: u32, dx: u32) {
    int(h, m, 0x21, Regs { eax: (eax & 0xFFFF_00FF) | 0x4200, ebx: f, ecx: cx, edx: dx, ..Regs::default() });
}

/// C0E24: load the file `name` (from the data directory) into `dest` (0:
/// a new block of the file's length), 0FFFFh bytes a read; [C0BA8] gets
/// the length. The buffer.
pub fn load(h: &mut impl XnHooks, m: &mut Machine, name: u32, dest: u32) -> Option<u32> {
    m.w32(disk::LOADED_LENGTH, 0);
    let path = data_path(m, name);
    let f = open(h, m, path, name)?;
    let mut dest = dest;
    if dest == 0 {
        let n = crate::clib::filelength(m, f);
        dest = checked_malloc(m, n);
        if dest == 0 {
            return file_error(h, m, 0, 0xC_0B31);
        }
    }
    let mut at = dest;
    loop {
        let got = read(h, m, f, at, 0xFFFF) & 0xFFFF;
        let t = m.r32(disk::LOADED_LENGTH);
        m.w32(disk::LOADED_LENGTH, t.wrapping_add(got));
        at = at.wrapping_add(got);
        if got != 0xFFFF {
            break;
        }
    }
    int(h, m, 0x21, Regs { eax: 0x3E00, ebx: f, ..Regs::default() });
    Some(dest)
}

/// 136AB4: the 20h shader slots (1Dh bytes each, +0Ch = -1), [1368FD] the
/// first.
pub fn shader_slots(m: &mut Machine) {
    for i in 0..0x20u32 {
        m.w32(0x13_6540 + i * 0x1D + 0xC, 0xFFFF_FFFF);
    }
    m.w32(0x13_68FD, 0x13_6540);
}

/// 136A00: the shaders' memory (an 8000h block aligned to 4000h, a 10020h
/// block aligned to 20h, patched into the shaders' code) and LIGHT.DAT
/// loaded into the second.
fn shaders(h: &mut impl XnHooks, m: &mut Machine) -> Option<()> {
    shader_slots(m);
    let exits = [0x14_2764, 0x12_A230, 0x14_3700, 0x14_9EF8];
    let p = checked_malloc(m, 0x8000);
    if p == 0 {
        return quit(h, m, &exits);
    }
    m.w32(0x13_6919, p);
    m.w32(0x13_6915, p.wrapping_add(0x3FFF) & 0xFFFF_C000);
    let q = checked_malloc(m, 0x1_0020);
    if q == 0 {
        return quit(h, m, &exits);
    }
    m.w32(0x13_6905, q);
    let a = q.wrapping_add(0x1F) & !0x1F;
    for s in [0x13_6901, 0x13_6C67, 0x13_6CD2, 0x13_6CF3, 0x13_6D85, 0x13_6DA0, 0x13_6DBB] {
        m.w32(s, a);
    }
    load(h, m, 0x13_652F, a)?;
    Some(())
}

/// 153900: `v` as `width` decimal digits at `to` (a minus first when
/// negative), by the powers of ten at 153804; nothing for a width of 1.
pub fn digits(m: &mut Machine, v: u32, to: u32, width: u32) {
    let mut n = width.wrapping_sub(1);
    if n == 0 {
        return;
    }
    let mut at = to;
    let mut v = v;
    if (v as i32) < 0 {
        m.w8(at, b'-');
        v = v.wrapping_neg();
        at = at.wrapping_add(1);
    }
    loop {
        let p = m.r32(n.wrapping_mul(4).wrapping_add(0x15_3804));
        let (q, r) = udiv(0, v, p);
        v = r;
        m.w8(at, (q as u8).wrapping_add(0x30));
        at = at.wrapping_add(1);
        n = n.wrapping_sub(1);
        if (n as i32) < 0 {
            return;
        }
    }
}

/// 136B88: shade table `n` (SHADE.nnn) into the 4000h-aligned block, the
/// table's last row patched into the shaders' code.
fn shade(h: &mut impl XnHooks, m: &mut Machine, n: u32) -> Option<()> {
    digits(m, n, 0x13_652B, 3);
    let to = m.r32(0x13_6915);
    load(h, m, 0x13_6525, to)?;
    let a = m.r32(0x13_6915).wrapping_add(0x3F00);
    for s in [0x13_691D, 0x13_6C78, 0x13_6C7F, 0x13_6D04, 0x13_6D0B, 0x13_6DCC, 0x13_6DD3] {
        m.w32(s, a);
    }
    Some(())
}

/// CB300: the shade table's 40h rows: byte 0 = 0, byte FFh = FFh.
fn shade_edges(m: &mut Machine) {
    let mut a = m.r32(0x13_6915);
    for _ in 0..0x40 {
        m.w8(a.wrapping_add(0xFF), 0xFF);
        m.w8(a, 0);
        a = a.wrapping_add(0x100);
    }
}

/// C2D00: the world's 40020h-byte block, four 10000h quarters from its
/// 20h-aligned start.
fn world_block(h: &mut impl XnHooks, m: &mut Machine) -> Option<()> {
    let p = checked_malloc(m, 0x4_0020);
    if p == 0 {
        return quit(h, m, &[0x12_A230, 0x14_3700, 0x14_2764, 0x14_9EF8]);
    }
    m.w32(0xC_28CC, p);
    let a = p.wrapping_add(0x1F) & !0x1F;
    for i in 0..4u32 {
        m.w32(0xC_28BC + 4 * i, a.wrapping_add(0x1_0000 * i));
    }
    Some(())
}

/// C310F: the world file `name`: its handle [C233A], header (C322D), the
/// table at C23E9 (C31AE), the quarters set to -1, the origin.
fn world(h: &mut impl XnHooks, m: &mut Machine, name: u32) -> Option<()> {
    // C0C8C (its failure goes to the loader's error, so C310F's own exit
    // after it is never taken)
    let f = open(h, m, name, name)?;
    m.w32(0xC_233A, f);
    world_header(h, m)?;
    // C31AE: the seek's AL is the name's low byte (EAX held it): DOS
    // refuses an origin above 2, and the table is read from where the
    // header left the file
    let at = m.r32(0xC_27F9);
    seek(h, m, f, name, at >> 16, at & 0xFFFF);
    read(h, m, f, 0xC_23E9, 0x400);
    m.w32(0xC_2893, 0xFFFF_FFFF);
    m.w32(0xC_2897, 0xFFFF_FFFF);
    let q = m.r32(0xC_28BC);
    for i in 0..0x4000u32 {
        m.w32(q.wrapping_add(4 * i), 0xFFFF_FFFF);
    }
    m.w32(0xC_23D0, m.r32(0xC_27ED) << 15);
    m.w32(0xC_23D4, m.r32(0xC_27F1) << 15);
    for i in 0..4u32 {
        m.w32(0xC_2893 + 4 * i, 0xFFFF_FFFF);
    }
    Some(())
}

/// C322D: the world file's 90h-byte header at C27E9, then its first
/// min([C2346], [C27E9]) bytes into a new block [C27F5]; the file left at
/// [C27E9] + 90h.
fn world_header(h: &mut impl XnHooks, m: &mut Machine) -> Option<()> {
    let f = m.r32(0xC_233A);
    seek(h, m, f, 0, 0, 0);
    read(h, m, f, 0xC_27E9, 0x90);
    let mut n = m.r32(0xC_2346);
    let size = m.r32(0xC_27E9);
    if (n as i32) > (size as i32) {
        n = size;
    }
    m.w32(0xC_2342, n);
    let p = checked_malloc(m, n);
    if p == 0 {
        return quit(h, m, &[0x12_A230, 0x14_3700, 0x14_2764, 0x14_9EF8]);
    }
    m.w32(0xC_27F5, p);
    read(h, m, f, p, n);
    let at = m.r32(0xC_27E9).wrapping_add(0x90);
    seek(h, m, f, 0, at >> 16, at & 0xFFFF);
    m.w32(0xC_234A, m.r32(0xC_2342) >> 2);
    m.w32(0xC_234E, 0);
    Some(())
}

/// The file names 4FDB8 loads.
const INIT_C: u32 = 0x17_5040;
const PAL_RAW: u32 = 0x17_5214;
const WOODS_WLD: u32 = 0x17_521C;

/// 4FDB8: XnGine's init. `ebx`, `ecx` are the caller's: the mouse model
/// leaves them as the sensitivities CE8A0 stores. None where the original
/// exits (exit_code set) or faults.
pub fn init(h: &mut impl XnHooks, m: &mut Machine, ebx: u32, ecx: u32) -> Option<()> {
    let r = Regs { ebx, ecx, ..Regs::default() };
    keyboard(h, m, r);
    h.wait(m, 0x12);
    dos_block(h, m, r);
    sensitivity(h, m, r, 0x19_97FC, 0x19_9800);
    tables(h, m, r, 0x1_9000)?;
    let p = alloc(m, 0x1_3B8C, INIT_C, 0x17E);
    m.w32(0x19_5C44, p);
    disk::build_tables(m)?;
    if !screen(h, m, r, 0x13, 1) {
        // 1436F6: carry back to 4FDB8, which goes on
    }
    keyboard_handler(h, m, r)?;
    mouse_range(h, m, r);
    mouse_range2(h, m, r);
    clear_12da(m);
    renderer(h, m, r)?;
    set_view(m, 0xA0, 0x4D, 0xA0, 0x4D);
    set_focal(m, 0xC8, 0xB4);
    shaders(h, m)?;
    let t = m.r16(0x46C);
    m.w16(0xC_0030, t);
    m.w32(0x13_6911, 0x800);
    m.w32(0xC_EA20, 0xA00);
    m.w32(0xC_EA24, 0x6_0000);
    set_drawers(m, 8);
    shade(h, m, 0)?;
    shade_edges(m);
    m.w8(0x19_627C, 0);
    let p = alloc(m, 0x300, INIT_C, 0x19A);
    m.w32(0x19_97F4, p);
    disk::load_file(m, h, PAL_RAW, p)?;
    world_block(h, m)?;
    world(h, m, WOODS_WLD)
}

/// Hooks with the harness model's answers everywhere: for building XnGine's
/// tables in the port the way the vectors were made (renderer tests, the
/// Engine). A fatal box is kept in `boxes`; a routine by address panics
/// (only the out-of-memory exits reach one).
#[derive(Default)]
pub struct ModelHooks {
    pub boxes: Vec<u32>,
}

impl ArchiveHooks for ModelHooks {
    fn error(&mut self, _m: &mut Machine, msg: u32) {
        self.boxes.push(msg);
    }
}

impl XnHooks for ModelHooks {
    fn call(&mut self, _m: &mut Machine, addr: u32, _eax: u32) -> u32 {
        panic!("xninit: {addr:x} is reached only by an out-of-memory exit");
    }
}

/// XnGine's init on a machine at main (crate::boot::boot with Z.CFG): what
/// harness/xninit.py gives generators, built by the port. EBX/ECX on entry
/// 0, as emu.call passes them (the mouse model leaves them as the
/// sensitivities).
pub fn init_default(m: &mut Machine) -> Option<()> {
    init(&mut ModelHooks::default(), m, 0, 0)
}

// --- the XnGine pieces of the game's init 4ED36

/// CE66C: `v` rounded up to a multiple of the power of two `a`.
pub fn align(v: u32, a: u32) -> u32 {
    let a = a.wrapping_sub(1);
    v.wrapping_add(a) & !a
}

/// CE88D: the mouse's sensitivity (int 33h 1Ah, a double-speed of 32h).
pub fn mouse_sensitivity(h: &mut impl XnHooks, m: &mut Machine, x: u32, y: u32) {
    int(h, m, 0x33, Regs { eax: 0x1A, ebx: x, ecx: y, edx: 0x32, ..Regs::default() });
}

const SHADES: u32 = 0x13_6915;
const SEED: u32 = 0x15_3800;

/// C9EA7: the shade block's row 3Fh.
pub fn shade_row(m: &Machine) -> u32 {
    m.r32(SHADES).wrapping_add(0x3F00)
}

/// 153990: XnGine's generator, `x * 31Dh mod 1003h` on the low word.
pub fn rng(m: &mut Machine) -> u32 {
    let r = (m.r16(SEED) as u32 * 0x31D) % 0x1003;
    m.w32(SEED, r);
    r
}

/// C9EB2: the shade block's 40h rows start with 32 bytes of FFh (the
/// first then 0) and end in FFh; [195D18]'s rows end in 77h.
pub fn mark_shades(m: &mut Machine) {
    let mut s = m.r32(SHADES);
    for _ in 0..0x40 {
        for k in 0..8 {
            m.w32(s.wrapping_add(k * 4), u32::MAX);
        }
        m.w8(s.wrapping_add(0xFF), 0xFF);
        m.w8(s, 0);
        s = s.wrapping_add(0x100);
    }
    let mut s = m.r32(0x19_5D18);
    for _ in 0..0x40 {
        m.w8(s.wrapping_add(0xFF), 0x77);
        s = s.wrapping_add(0x100);
    }
}

/// CDC4B: at `to`, the identity, 0Dh shade rows from row 32h going up by
/// three, then 200h bytes of F5h.
pub fn shade_map(m: &mut Machine, to: u32) {
    let mut d = to;
    for k in 0..0x100u32 {
        m.w8(d, k as u8);
        d = d.wrapping_add(1);
    }
    let mut s = m.r32(SHADES).wrapping_add(0x3200);
    for _ in 0..0xD {
        for _ in 0..0x40 {
            let v = m.r32(s);
            m.w32(d, v);
            d = d.wrapping_add(4);
            s = s.wrapping_add(4);
        }
        s = s.wrapping_sub(0x300);
    }
    for _ in 0..0x80 {
        m.w32(d, 0xF5F5_F5F5);
        d = d.wrapping_add(4);
    }
}

/// `div cx` of a generator value (DX = 0): a zero divisor's #DE is
/// XnGine's handler 149FC8 (EAX = EDX = 0, docs/HARNESS.md's DIV0). It
/// resumes on the instruction's F1 byte, an ICEBP whose #DB returns to the
/// next instruction: the remainder is 0.
fn rem16(v: u32, d: u16) -> u16 {
    random::urem0(v, d as u32) as u16
}

/// 12B45B: the mouse pointer's picture (100h bytes at `pic`) into 12AE10
/// and its hot spot, DX and BX, as words at 12AF18/12AF1A.
pub fn set_pointer(m: &mut Machine, pic: u32, dx: u32, bx: u32) {
    for i in 0..0x40 {
        let v = m.r32(pic.wrapping_add(i * 4));
        m.w32(0x12_AE10 + i * 4, v);
    }
    m.w16(0x12_AF18, dx as u16);
    m.w16(0x12_AF1A, bx as u16);
}

/// 15C200 (texture memory's set-up calls it after its mallocs): the span
/// buffer, 4E620h bytes from the checker's malloc into [15C14C], its
/// 32-aligned start at [15C150], +10000h at [15C154], [15C158] = 0. A
/// failed malloc exits through the clean-ups by address after the message
/// at 15C100.
pub fn span_buffer(h: &mut impl XnHooks, m: &mut Machine) -> Option<()> {
    let p = checked_malloc(m, 0x4_E620);
    if p == 0 {
        for a in [0x14_2764, 0x15_2BA8, 0x12_A230, 0x14_3700, 0x14_9EF8] {
            h.call(m, a, 0);
        }
        int(h, m, 0x21, Regs { eax: 0x900, edx: 0x15_C100, ..Regs::default() });
        m.exit_code = Some(0);
        return None;
    }
    m.w32(0x15_C14C, p);
    let a = p.wrapping_add(0x1F) & !0x1F;
    m.w32(0x15_C150, a);
    m.w32(0x15_C154, a.wrapping_add(0x1_0000));
    m.w32(0x15_C158, 0);
    Some(())
}

/// C9BF7: 100 stars at C7B8B (x, y in 1/64ths inside the window
/// 142940..; y keeps 14h clear of the bottom; a direction of +-1).
pub fn stars(m: &mut Machine) {
    let mut s = 0xC_7B8Bu32;
    for _ in 0..100 {
        let r = rng(m);
        let d = (m.r32(0x14_294C) as u16).wrapping_sub(m.r16(0x14_2944)).wrapping_sub(0x14);
        let y = rem16(r, d).wrapping_add(m.r16(0x14_2944)) << 6;
        m.w16(s + 2, y);
        let d = (m.r32(0x14_2948) as u16).wrapping_sub(m.r16(0x14_2940));
        let r = rng(m);
        let x = rem16(r, d).wrapping_add(m.r16(0x14_2940)) << 6;
        m.w16(s, x);
        let dir = if rng(m) & 0x20 != 0 { 0xFFFF } else { 1 };
        m.w16(s + 4, dir);
        s += 6;
    }
}

/// 152BDC: the joystick's centres (7D00h) and sums.
pub fn joystick_centres(m: &mut Machine) {
    for a in [0x15_2A10, 0x15_2A18, 0x15_2A40, 0x15_2A48] {
        m.w32(a, 0x7D00);
    }
    for a in [0x15_2A14, 0x15_2A1C, 0x15_2A44, 0x15_2A4C] {
        m.w32(a, 0);
    }
    m.w16(0x15_2A30, 0);
    m.w16(0x15_2A60, 0);
}

/// C524A: the smoothstep table at C4904 (b from -100h to FFh):
/// `((300h - 2b) b^2 + 8000h) >> 16`.
pub fn smoothstep(m: &mut Machine) {
    for b in -0x100i32..0x100 {
        let v = (0x300i32.wrapping_sub(b.wrapping_mul(2)))
            .wrapping_mul(b.wrapping_mul(b))
            .wrapping_add(0x8000)
            >> 16;
        m.w32((0xC_4D04i32 + b * 4) as u32, v as u32);
    }
}

/// C5200: C524A, then the generator seeded with 1 fills the noise
/// permutation C4100 and its copy C4500 (one more entry wrapping round).
pub fn noise(m: &mut Machine) {
    smoothstep(m);
    m.w32(SEED, 1);
    for k in 0..0x100 {
        let v = rng(m) & 0xFF;
        m.w32(0xC_4100 + k * 4, v);
        m.w32(0xC_4500 + k * 4, v);
    }
    let v = m.r32(0xC_4100);
    m.w32(0xC_4900, v);
}

/// 12F500: from the generator, 200h steps of -1/0/1 at 12DE18, then C8h
/// triples: -4..3 at 12E938, 8..7Fh at 12EC58, +-1 at 12E618.
pub fn jitter(m: &mut Machine) {
    for k in 0..0x200 {
        let v = ((rng(m) & 0x3F) as i32 - 0x20).clamp(-1, 1);
        m.w32(0x12_DE18 + k * 4, v as u32);
    }
    for k in 0..0xC8 {
        let a = (rng(m) & 7).wrapping_sub(4);
        m.w32(0x12_E938 + k * 4, a);
        let b = (rng(m) & 0x7F).max(8);
        m.w32(0x12_EC58 + k * 4, b);
        let c = (rng(m) & 1).wrapping_sub(1) | 1;
        m.w32(0x12_E618 + k * 4, c);
    }
}

/// 12DB28: font `n` (EAX, as four digits into the name at 12DA00) loaded
/// onto the heap into slot `slot`.
pub fn load_font(h: &mut impl XnHooks, m: &mut Machine, n: u32, slot: u32) -> Option<()> {
    digits(m, n, 0x12_DA04, 4);
    let p = load(h, m, 0x12_DA00, 0)?;
    m.w32(0x12_DA54u32.wrapping_add(slot.wrapping_mul(4)), p);
    Some(())
}

/// 12DB50: select font `slot`: its address and first two words. An empty
/// slot exits through clean-ups (143700, 142764, 149EF8) by address after
/// its message.
pub fn select_font(h: &mut impl XnHooks, m: &mut Machine, slot: u32) -> Option<()> {
    let p = m.r32(0x12_DA54u32.wrapping_add(slot.wrapping_mul(4)));
    if p == 0 {
        for a in [0x14_3700, 0x14_2764, 0x14_9EF8] {
            h.call(m, a, 0);
        }
        int(h, m, 0x21, Regs { eax: 0x900, edx: 0x12_DA0D, ..Regs::default() });
        m.exit_code = Some(0);
        return None;
    }
    m.w32(0x12_DA50, slot);
    m.w32(0x12_DA74, p);
    let w = m.r16(p) as u32;
    m.w32(0x12_DA40, w);
    let w = m.r16(p.wrapping_add(2)) as u32;
    m.w32(0x12_DA44, w);
    Some(())
}

/// 12B326: the mouse pointer's 16 x 16 picture (12AE10) clipped to the
/// screen at the mouse [12AC04/06] less the hot spot into 12AD10, its
/// rows end to end; the clipped size at 12AF14/16 (words), its place at
/// 12AC08/0C. Kept: y takes the hot spot's x ([12AF18]) too.
fn clip_pointer(m: &mut Machine) {
    let (mut w, mut h) = (0x10u16, 0x10u16);
    let mut skip = 0u32;
    let mut x = (m.r16(0x12_AC04) as i16 as i32).wrapping_sub(m.r16(0x12_AF18) as i16 as i32) as u32;
    if (x as i32) < 0 {
        x = x.wrapping_neg();
        skip = x;
        w = w.wrapping_sub(x as u16);
        x = 0;
    }
    m.w32(0x12_AC08, x);
    if x >= m.r32(0x14_2930).wrapping_sub(0x10) {
        w = m.r32(0x14_2930).wrapping_sub(x) as u16;
    }
    let mut y = (m.r16(0x12_AC06) as i16 as i32).wrapping_sub(m.r16(0x12_AF18) as i16 as i32) as u32;
    if (y as i32) < 0 {
        y = y.wrapping_neg();
        h = h.wrapping_sub(y as u16);
        skip = skip.wrapping_add(y << 4);
        y = 0;
    }
    m.w32(0x12_AC0C, y);
    if y >= m.r32(0x14_2934).wrapping_sub(0x10) {
        h = m.r32(0x14_2934).wrapping_sub(y) as u16;
    }
    m.w16(0x12_AF14, w);
    m.w16(0x12_AF16, h);
    let (w, h) = (w as i16 as i32, h as i16 as i32);
    if w > 0 && h > 0 {
        let mut src = 0x12_AE10u32.wrapping_add(skip);
        let mut dst = 0x12_AD10u32;
        for _ in 0..h {
            for i in 0..w as u32 {
                let v = m.r8(src.wrapping_add(i));
                m.w8(dst, v);
                dst = dst.wrapping_add(1);
            }
            src = src.wrapping_add(0x10);
        }
    }
}

/// 12B3ED: the mouse pointer shown, unless already ([147964] bit 0, set
/// here): clipped (12B326), the screen under it kept at 12AC10 (144E9C,
/// its place also at 12AF1C/20) and the pointer drawn, 0 transparent
/// (144FC8).
pub fn show_pointer(m: &mut Machine) -> Option<()> {
    if m.r16(0x14_7964) & 1 != 0 {
        return Some(());
    }
    m.w16(0x14_7964, m.r16(0x14_7964) | 1);
    m.guard(clip_pointer)?;
    let (x, y) = (m.r32(0x12_AC08), m.r32(0x12_AC0C));
    m.w32(0x12_AF1C, x);
    m.w32(0x12_AF20, y);
    let (w, h) = (m.r16(0x12_AF14), m.r16(0x12_AF16));
    crate::screen::read_back(m, x as i32, y as i32, w as i32, h as i32, 0x12_AC10, 0)?;
    crate::screen::picture(m, x as i32, y as i32, w as i16 as i32, h as i16 as i32, 0x12_AD10)
}

/// 12B2EB: the mouse pointer hidden, if shown ([147964] bit 0, cleared
/// here): the screen kept under it (12AC10) put back where it was drawn
/// ([12AF1C/20], the clipped size at 12AF14/16: 144EF0).
pub fn hide_pointer(m: &mut Machine) -> Option<()> {
    if m.r16(0x14_7964) & 1 == 0 {
        return Some(());
    }
    m.w16(0x14_7964, m.r16(0x14_7964) & 0xFFFE);
    let (x, y) = (m.r32(0x12_AF1C), m.r32(0x12_AF20));
    let (w, h) = (m.r16(0x12_AF14), m.r16(0x12_AF16));
    crate::screen::blit_stride(m, x as i32, y as i32, w as i32, h as i32, 0x12_AC10, 0)
}

/// 12B2D3: the mouse pointer moved to (x, y) ([12AC04/06]): hidden
/// (12B2EB) and shown again there (12B3ED).
pub fn move_pointer(m: &mut Machine, x: u32, y: u32) -> Option<()> {
    m.w16(0x12_AC04, x as u16);
    m.w16(0x12_AC06, y as u16);
    hide_pointer(m)?;
    show_pointer(m)
}

/// C9F08: the BIOS clock, [46Ch].
pub fn bios_clock(m: &Machine) -> u32 {
    m.r32(0x46C)
}

/// The interrupt vectors as XnGine's start-up kept them, and the offset
/// of the one found changed.
const VECTORS_KEPT: u32 = 0xC_DE4F;
const VECTOR_CHANGED: u32 = 0xC_DE2F;

/// CE8D5 (jmem.c's check calls it, by address): the 256 interrupt vectors
/// at 0 against the copy at CDE4F, vectors 0, 1 and 8 (the timer) let
/// differ. Another that differs: its offset at [CDE2F], the copy put back
/// over all 256, and the fatal box's message CDE12 returned (the routine
/// calls 50069 with it last; the caller shows it). None when they match.
pub fn vectors_check(m: &mut Machine) -> Option<u32> {
    let changed = (0..0x100u32).find(|&i| !matches!(i, 0 | 1 | 8) && m.r32(4 * i) != m.r32(VECTORS_KEPT + 4 * i))?;
    m.w32(VECTOR_CHANGED, 4 * changed);
    for i in 0..0x100 {
        m.w32(4 * i, m.r32(VECTORS_KEPT + 4 * i));
    }
    Some(0xC_DE12)
}
