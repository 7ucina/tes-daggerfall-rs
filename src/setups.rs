//! The game's set-ups init.c's start-up 4ED36 (gameinit.rs) calls between
//! its own loads: the pop-up pictures 3F5EF, TEXT.RSC's handle 3D39D, the
//! casting animations 50A90, FLATS.CFG 503AD, MAGIC.DEF 60FC3, the save
//! directory's path 50F81, the dungeon class files 5F81F, the pointer and
//! arrow 802B2, the model cache's pool 850EF, the colour translation tables
//! 99689, the moons and sky buffers 346C4 (with XnGine's cloud field
//! C816E), and the small resets 7EEAF, 7E066, 277FC, 50FFD. Those ported
//! elsewhere are called from gameinit.rs directly.
//!
//! Hook (`GameInitHooks::game_call`, by address): XnGine's timer read
//! CE8B2 (the PIT's count, port 40h).
use crate::clib;
use crate::cstring::{memcpy_at, memset_at};
use crate::disk;
use crate::gameinit::GameInitHooks;
use crate::heap::{alloc, mc_site, release};
use crate::machine::Machine;
use crate::object;
use crate::printf::sprintf_args;
use crate::xninit::{self, align, rng};

/// 6CB53 into `dest` (0: onto the heap).
fn load(h: &mut impl GameInitHooks, m: &mut Machine, name: u32, dest: u32) -> Option<u32> {
    disk::load_file(m, h, name, dest)
}

/// 3F630: pop-up picture `n` (0 or 1) the current one, with its size from
/// the table at 17B630.
pub fn select_popup(m: &mut Machine, n: u32) {
    let n = n as u16 as i16 as i32 as u32;
    m.w32(0x19_9658, m.r32(0x19_9648u32.wrapping_add(n.wrapping_mul(4))));
    let w = m.r8(0x17_B630u32.wrapping_add(n.wrapping_mul(2))) as u16;
    m.w16(0x19_9666, w);
    let d = m.r8(0x17_B631u32.wrapping_add(n.wrapping_mul(2))) as u16;
    m.w16(0x19_9662, d);
    m.w16(0x19_9660, m.r16(0x19_9666).wrapping_mul(m.r16(0x19_9662)));
}

/// 3F5EF: SPOP.RCI and MPOP.RCI loaded, the first selected.
pub fn popups(h: &mut impl GameInitHooks, m: &mut Machine) -> Option<()> {
    let p = load(h, m, 0x17_0DAE, 0)?;
    m.w32(0x19_9648, p);
    let p = load(h, m, 0x17_0DB7, 0)?;
    m.w32(0x19_964C, p);
    select_popup(m, 0);
    Some(())
}

/// 3D39D: TEXT.RSC opened, its handle kept twice.
pub fn open_text(m: &mut Machine) -> Option<()> {
    let fd = disk::open(m, 0x17_0D4C)?;
    m.w32(0x19_5D6C, fd);
    m.w32(0x19_5D78, m.r32(0x19_5D6C));
    Some(())
}

const INIT_C: u32 = 0x17_5040;
const FREED: u32 = 0x9797_9797;
/// The five casting animations (FIRE, FRST, MJIC, POIS, SHOK00C6.CIF):
/// where each is kept and its name.
const CASTS: [(u32, u32); 5] = [
    (0x19_5CBC, 0x17_5324),
    (0x19_5CC0, 0x17_5331),
    (0x19_5CCC, 0x17_533E),
    (0x19_5CC4, 0x17_534B),
    (0x19_5CC8, 0x17_5358),
];

/// 50B02: the casting animations freed (those not 0 or already freed).
pub fn free_casts(m: &mut Machine) {
    for (k, (at, _)) in CASTS.iter().enumerate() {
        let p = m.r32(*at);
        if p != 0 && p != FREED {
            release(m, p, INIT_C, 0x2F2 + k as u32);
            m.w32(*at, FREED);
        }
    }
}

/// 50A90: the casting animations (re)loaded.
pub fn casts(h: &mut impl GameInitHooks, m: &mut Machine) -> Option<()> {
    free_casts(m);
    for (at, name) in CASTS {
        let p = load(h, m, name, 0)?;
        m.w32(at, p);
    }
    Some(())
}

/// What's left of the loaded file (6CB53's length, counted down).
const LEFT: u32 = disk::LOADED_LENGTH;

/// 50607: past the spaces (bytes up to 20h); 0 when the file runs out.
fn skip_space(m: &mut Machine, mut p: u32) -> u32 {
    while m.r8(p) <= 0x20 {
        p = p.wrapping_add(1);
        m.w32(LEFT, m.r32(LEFT).wrapping_sub(1));
        if (m.r32(LEFT) as i32) < 1 {
            return 0;
        }
        if m.faulted() {
            return 0;
        }
    }
    p
}

/// 5065A: past the word (bytes above 20h).
fn skip_word(m: &mut Machine, mut p: u32) -> u32 {
    while m.r8(p) > 0x20 {
        if m.faulted() {
            return p;
        }
        p = p.wrapping_add(1);
        m.w32(LEFT, m.r32(LEFT).wrapping_sub(1));
    }
    p
}

/// 505A3: the next number (atoi), 100000 at the end of the file.
fn number(m: &mut Machine, p: &mut u32) -> u32 {
    *p = skip_space(m, *p);
    if *p == 0 {
        return 100_000;
    }
    let v = crate::character::atoi(m, *p) as u32;
    *p = skip_word(m, *p);
    v
}

/// 50540: the rest of the line (to the CR) copied to `to`, ended.
fn line(m: &mut Machine, p: &mut u32, mut to: u32) {
    *p = skip_space(m, *p);
    while m.r8(*p) != 0xD {
        if m.faulted() {
            return;
        }
        m.w8(to, m.r8(*p));
        to = to.wrapping_add(1);
        *p = p.wrapping_add(1);
        m.w32(LEFT, m.r32(LEFT).wrapping_sub(1));
    }
    m.w8(to, 0);
}

/// The flats table: 28h-byte records from 1918D4, counted at [195C90].
const FLATS: u32 = 0x19_18D4;
const FLAT_COUNT: u32 = 0x19_5C90;
const WORK_LINE: u32 = 0x19_03A4;

/// The flat record [195C90] counts to.
fn rec(m: &Machine) -> u32 {
    FLATS.wrapping_add(m.r32(FLAT_COUNT).wrapping_mul(0x28))
}

/// 503AD: FLATS.CFG read into the work buffer [195C44] and parsed: per
/// flat its archive and record (one word, archive << 7 | record), its name,
/// the flags ('?' first: 2; a '2' after it: 1), two bytes and a word.
pub fn flats(h: &mut impl GameInitHooks, m: &mut Machine) -> Option<()> {
    let mut p = load(h, m, 0x17_531A, m.r32(0x19_5C44))?;
    m.w32(FLAT_COUNT, 0);
    loop {
        let a = number(m, &mut p);
        if a == 100_000 || m.faulted() {
            break;
        }
        let b = number(m, &mut p);
        // the record is found again from the count at each store (a long
        // line copied to 1903A4 can run over the count)
        m.w16(rec(m), (a << 7 | b) as u16);
        let name = rec(m).wrapping_add(9);
        line(m, &mut p, name);
        line(m, &mut p, WORK_LINE);
        let k = if m.r8(WORK_LINE) == 0x3F {
            let f = rec(m).wrapping_add(6);
            m.w8(f, m.r8(f) | 2);
            1
        } else {
            0
        };
        if m.r8(WORK_LINE + k) == 0x32 {
            let f = rec(m).wrapping_add(6);
            m.w8(f, m.r8(f) | 1);
        }
        let v = number(m, &mut p);
        m.w8(rec(m).wrapping_add(7), v as u8);
        let v = number(m, &mut p);
        m.w8(rec(m).wrapping_add(8), v as u8);
        let v = number(m, &mut p);
        m.w16(rec(m).wrapping_add(4), v as u16);
        m.w32(FLAT_COUNT, m.r32(FLAT_COUNT).wrapping_add(1));
        if m.faulted() {
            break;
        }
    }
    Some(())
}

/// 60FC3: MAGIC.DEF: its count (4 bytes) to [195D40], the rest onto the
/// heap at [195D4C] (equip.c's allocation).
pub fn magic_def(m: &mut Machine) -> Option<()> {
    let fd = disk::open(m, 0x17_5927)?;
    clib::read(m, fd, 0x19_5D40, 4);
    let n = clib::filelength(m, fd);
    let p = alloc(m, n.wrapping_sub(4), 0x17_58B8, 0x4B1);
    m.w32(0x19_5D4C, p);
    let n = clib::filelength(m, fd);
    clib::read(m, fd, m.r32(0x19_5D4C), n.wrapping_sub(4));
    clib::close(m, fd);
    Some(())
}

/// 50F81: the save directory ([1917E4] with "\Z.CFG" after it) opened
/// (open 200h): there, [195D80] is [1917E4]; not there, [191834].
pub fn save_dir(m: &mut Machine) -> Option<()> {
    mc_site(m, INIT_C, 0x35C);
    sprintf_args(m, WORK_LINE, 0x17_5365, &[0x19_17E4])?;
    let fd = clib::open(m, WORK_LINE, 0x200, 0);
    if (fd as i32) < 0 {
        m.w32(0x19_5D80, 0x19_1834);
    } else {
        m.w32(0x19_5D80, 0x19_17E4);
        clib::close(m, fd);
    }
    Some(())
}

/// 5F81F's find_t (a stack local in the original).
const FIND: u32 = 0x3E_D000;
const DUNGEONS: u32 = 0x19_5F22;

/// 5F81F: each dungeon class file in [195D80] (its pattern 175913 with
/// 17590A): the number in its name to the table at 18E044, the file's EAh
/// bytes read into the work buffer [195C44], and unless its +80h is set
/// with [[195BF8]] bit 2, its +E4h - 1 kept beside the number and counted
/// at [195F22].
pub fn dungeon_classes(m: &mut Machine) -> Option<()> {
    m.w16(DUNGEONS, 0);
    let buf = m.r32(0x19_5C44);
    mc_site(m, 0x17_58B8, 0x2B6);
    sprintf_args(m, WORK_LINE, 0x17_5913, &[m.r32(0x19_5D80), 0x17_590A])?;
    let mut r = clib::dos_findfirst(m, WORK_LINE, 0, FIND);
    while r == 0 {
        let v = crate::character::atoi(m, FIND + 0x21) as u32;
        let n = m.r16(DUNGEONS) as u32;
        m.w16(0x18_E044 + n * 4, v as u16);
        mc_site(m, 0x17_58B8, 0x2BB);
        sprintf_args(m, WORK_LINE, 0x17_591E, &[FIND + 0x1E])?;
        let fd = disk::open(m, WORK_LINE)?;
        clib::read(m, fd, buf, 0xEA);
        clib::close(m, fd);
        if m.r8(buf.wrapping_add(0x80)) == 0 || m.r16(m.r32(0x19_5BF8)) & 4 == 0 {
            let n = m.r16(DUNGEONS);
            m.w16(DUNGEONS, n.wrapping_add(1));
            let v = m.r16(buf.wrapping_add(0xE4)).wrapping_sub(1);
            m.w16(0x18_E046 + n as u32 * 4, v);
        }
        if m.faulted() {
            return None;
        }
        r = clib::dos_findnext(m, FIND);
    }
    Some(())
}

const INTRFACE_C: u32 = 0x17_6A7C;

/// 802B2: the pointer PNTER.CIF and ARROW.RAW loaded, the arrow's ten
/// 10-byte rows copied into a 16x16 picture in the work buffer (cleared),
/// that set as XnGine's pointer (12B45B), the steering regions (8036E)
/// and [196272] 0.
pub fn pointer(h: &mut impl GameInitHooks, m: &mut Machine) -> Option<()> {
    let p = load(h, m, 0x17_6A68, 0)?;
    m.w32(0x1A_5B18, p);
    let p = load(h, m, 0x17_6A72, 0)?;
    m.w32(0x19_5BE4, p);
    memset_at(m, m.r32(0x19_5C44), 0, 0x100, INTRFACE_C, 0x2C, 4);
    for i in 0..10u32 {
        let dst = m.r32(0x19_5C44).wrapping_add(i * 0x10);
        let src = m.r32(0x19_5BE4).wrapping_add(i * 10);
        memcpy_at(m, dst, src, 10, INTRFACE_C, 0x2E, 4);
    }
    if m.faulted() {
        return None;
    }
    xninit::set_pointer(m, m.r32(0x19_5C44), 0, 0);
    crate::walk::set_regions(m);
    m.w8(0x19_6272, 0);
    Some(())
}

/// 850EF: the model cache's pool of `size` bytes (69E9E) at 1A944C, its
/// size kept, and the cache's head record 1A5C2C (+0Ch 50000, +8 0).
pub fn model_pool(m: &mut Machine, size: u32) -> Option<()> {
    object::pool_init(m, 0x1A_944C, size)?;
    m.w32(0x1A_942C, size);
    m.w32(0x1A_9430, 0x1A_5C2C);
    m.w32(m.r32(0x1A_9430).wrapping_add(0xC), 50_000);
    m.w32(m.r32(0x1A_9430).wrapping_add(8), 0);
    Some(())
}

/// CE663: `n` bytes from `v` counting up (a byte), from `p`; n 0 runs
/// round the 32 bits.
pub fn ramp(m: &mut Machine, mut p: u32, mut v: u8, mut n: u32) {
    loop {
        m.w8(p, v);
        v = v.wrapping_add(1);
        p = p.wrapping_add(1);
        n = n.wrapping_sub(1);
        if n == 0 || m.faulted() {
            return;
        }
    }
}

const COLOR_C: u32 = 0x17_7350;

/// 99689: the colour translation tables: 2100h bytes from the heap at
/// [1AA5FC], aligned to 100h at [1AA600]; 20h rows of the identity, rows
/// 1..0Fh with a 16-colour ramp from the table at 1886A8, fixed ramps in
/// rows 1Ah..1Dh, and ten 16-byte rows from 1886D2 at row 10h + 70h.
pub fn colours(m: &mut Machine) {
    let p = alloc(m, 0x2100, COLOR_C, 0x3B);
    m.w32(0x1A_A5FC, p);
    m.w32(0x1A_A600, align(m.r32(0x1A_A5FC), 0x100));
    for i in 0..0x20u32 {
        for j in 0..0x100u32 {
            m.w8(m.r32(0x1A_A600).wrapping_add(i * 0x100 + j), j as u8);
        }
    }
    for i in 1..0x10u32 {
        let off = m.r8(0x18_86A8 + i * 2) as u32;
        let v = m.r8(0x18_86A9 + i * 2);
        let at = (i << 8).wrapping_add(m.r32(0x1A_A600)).wrapping_add(off);
        ramp(m, at, v, 0x10);
    }
    let t = m.r32(0x1A_A600);
    for (off, v, n) in [
        (0x1A21, 0xA1, 0xF),
        (0x1A41, 0xC1, 0xF),
        (0x1B21, 0x61, 0xF),
        (0x1B41, 0x81, 0xF),
        (0x1C21, 0xA1, 0xF),
        (0x1C34, 0x54, 2),
        (0x1C41, 0xC1, 0xF),
    ] {
        ramp(m, t.wrapping_add(off), v, n);
    }
    m.w8(t.wrapping_add(0x1CFD), 0xD8);
    for (off, v, n) in [(0x1D21, 0x61, 0xF), (0x1D34, 0x54, 2), (0x1D41, 0x81, 0xF)] {
        ramp(m, t.wrapping_add(off), v, n);
    }
    m.w8(t.wrapping_add(0x1DFD), 0xD8);
    for i in 0..10u32 {
        let dst = (i << 8).wrapping_add(0x1000).wrapping_add(m.r32(0x1A_A600)).wrapping_add(0x70);
        memcpy_at(m, dst, 0x18_86D2 + i * 0x10, 0x10, COLOR_C, 0x57, 4);
    }
}

/// 7EEAF: [196281] 0.
pub fn reset_7eeaf(m: &mut Machine) {
    m.w8(0x19_6281, 0);
}

/// 50FFD: [19621B] 12h, [19625E] from [195AC4].
pub fn reset_50ffd(m: &mut Machine) {
    m.w8(0x19_621B, 0x12);
    m.w32(0x19_625E, m.r32(0x19_5AC4));
}

/// 7E066: the timer's start (7F671: XnGine's PIT count CE8B2 at
/// [1A59CC], the BIOS tick count at [1A59DC]), and [195B00] at [1A59D0]
/// and [1A59C8].
pub fn timer_start(h: &mut impl GameInitHooks, m: &mut Machine) {
    let t = h.game_call(m, 0xC_E8B2, 0);
    m.w32(0x1A_59CC, t);
    m.w32(0x1A_59DC, m.r32(0x46C));
    m.w32(0x1A_59D0, m.r32(0x19_5B00));
    m.w32(0x1A_59C8, m.r32(0x19_5B00));
}

/// 277FC: unless [196279], the step bob's next phase: [196DB8] flips, and
/// the bob's words at 190BF0..190C04 set for it (a dungeon, [1789FA] 3,
/// bobs deeper).
pub fn bob_phase(m: &mut Machine) {
    if m.r8(0x19_6279) != 0 {
        return;
    }
    let dungeon = m.r8(0x17_89FA) == 3;
    if m.r8(0x19_6DB8) != 0 {
        m.w32(0x19_0BFC, 0);
        m.w32(0x19_0C00, 0xFFFF_FD00);
        m.w32(0x19_0C04, if dungeon { 0xFFFF_F800 } else { 0xFFFF_FC00 });
        m.w32(0x19_0BF0, 0x80);
        m.w32(0x19_0BF4, 0);
        m.w8(0x19_6DB8, 0);
    } else {
        m.w32(0x19_0BFC, 0);
        m.w32(0x19_0C00, if dungeon { 0xFFFF_FA00 } else { 0xFFFF_FC00 });
        m.w32(0x19_0C04, 0);
        m.w32(0x19_0BF0, 0x200);
        m.w32(0x19_0BF4, 0);
        m.w8(0x19_6DB8, 1);
    }
}

/// C82C2: a point of the cloud field from two table angles (the sine and
/// cosine tables at 150200/150A00) at distance `r`: (sin a cos b, sin a
/// sin b, cos a) scaled.
fn sphere_point(m: &Machine, a: u32, b: u32, r: u32) -> (u32, u32, u32) {
    let pa = (a & 0x7FF) * 4;
    let pb = (b & 0x7FF) * 4;
    let r = r.wrapping_shl(4) as i32 as i64;
    let mulhi = |x: i32, y: i32| -> i32 { (((x as i64) * (y as i64)) >> 28) as i32 };
    let high = |v: i32| -> u32 { (((v as i64) * r) >> 32) as u32 };
    let sa = m.r32(0x15_0200 + pa) as i32;
    let x = high(mulhi(sa, m.r32(0x15_0A00 + pb) as i32));
    let y = high(mulhi(sa, m.r32(0x15_0200 + pb) as i32));
    let z = high(m.r32(0x15_0A00 + pa) as i32);
    (x, y, z)
}

/// C816E: XnGine's cloud field, 300h points at C547A (three dwords each)
/// with a colour byte each at C787A from the table at C7B7A, drawn with
/// XnGine's generator; a draw whose second angle is under 400h or first
/// is 400h or more is drawn again (colour too).
pub fn clouds(m: &mut Machine) {
    let mut at = 0xC_547Au32;
    for i in 0..0x300u32 {
        loop {
            let c = rng(m) & 0xF;
            m.w8(0xC_787A + i, m.r8(0xC_7B7A + c));
            let a = rng(m) & 0x7FF;
            m.w32(at, a);
            let b = rng(m) & 0x7FF;
            if (b as i32) < 0x400 || (m.r32(at) as i32) >= 0x400 {
                continue;
            }
            let (x, y, z) = sphere_point(m, m.r32(at), b, 0x10_0000);
            m.w32(at, x);
            m.w32(at + 4, y);
            m.w32(at + 8, z);
            break;
        }
        at += 0xC;
    }
}

/// 346C4: the sky's state: [19629B] 0, [195D48] 10000, the moons
/// (MOON00I0/MOON01I0.CFA), two 1B800h sky buffers (sky.c), [196286] 0Dh,
/// the 20h sky colours at 17A294 times four, and the cloud field C816E.
pub fn sky(h: &mut impl GameInitHooks, m: &mut Machine) -> Option<()> {
    m.w8(0x19_629B, 0);
    m.w32(0x19_5D48, 10_000);
    let p = load(h, m, 0x17_0A6C, 0)?;
    m.w32(0x19_8500, p);
    let p = load(h, m, 0x17_0A79, 0)?;
    m.w32(0x19_8504, p);
    let p = alloc(m, 0x1_B800, 0x17_0A86, 0x5D);
    m.w32(0x19_70E0, p);
    let p = alloc(m, 0x1_B800, 0x17_0A86, 0x5E);
    m.w32(0x19_70E4, p);
    m.w8(0x19_6286, 0xD);
    for i in 0..0x20u32 {
        for k in 0..3 {
            let a = 0x17_A294 + i * 3 + k;
            m.w8(a, m.r8(a) << 2);
        }
    }
    clouds(m);
    Some(())
}
