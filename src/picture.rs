//! XnGine's picture path: loading a TEXTURE.nnn file into the texture heap
//! (src/texture.rs), handing its records out (135D00, 135DE4), decoding an
//! animated record's frame into the frame atlas (136282, 1362CF), and the
//! per-picture span drawer each record gets (15C274): a copy of the code
//! template at 15C300 with the picture's pixel base and size mask patched
//! into its immediates. Ported from the disassembly (registers carry the
//! arguments; the decompile hides them).
//!
//! A TEXTURE file as 135EAB reads it, whole, into one heap block:
//! - +0: word, the record count;
//! - +1Ah + 14h x n: the records; +2 the picture header's offset in the
//!   file (fixed up to an address; 0 = no picture), +0Ch the header
//!   135D00 last handed out, +10h a flag word (4 once a drawer was made).
//!
//! A picture header: +0 dword the drawer's mask (135EAB writes it), +4 the
//! width, +6 the height, +8 flags (100h: a pixel is 0 somewhere, i.e.
//! see-through - no drawer; 1000h: a special picture, no scan, no drawer),
//! +0Ah the drawer's code, +0Eh the pixels' offset from the header, +14h
//! the frame count, +16h the frame time, +1Ch the frames' offsets (from
//! +1Ch). Pixels are stored in rows of 256 bytes; frames are run-length
//! coded: per row, (zeros, literal bytes) pairs until the row's width is
//! met.
//!
//! The frame atlas (1362CF): decoded frames are packed into bands of the
//! 0C0000h block [1343D0], 256 bytes wide; the band table at 1343FA (8
//! bytes each: word free width, dword base, word height; [134BFA] bands)
//! and a cache of (key, pixels) pairs at 134C02 ([134BFE] bytes used) whose
//! key is ((slot << 7 | record) << 16) | (135D00's frame argument & FFFFh).
//!
//! Kept bugs:
//! - the frame cache keys on 135D00's frame ARGUMENT, not the frame it
//!   picks: every time-picked frame (a negative argument) of one record
//!   shares a key, so within a frame (135E90 clears the cache) the first
//!   frame decoded is the one handed out again;
//! - 135FCF's `repne scasb` leaves ECX 0 when the zero it finds is the
//!   row's last byte: a see-through pixel in the last column isn't seen;
//! - a record count, scan height or frame height of 0 counts down from
//!   FFFFFFFFh; a run that overshoots the row's width goes on until the
//!   remaining width wraps to 0 exactly: the walks run on through memory
//!   until a read faults, as the original's do;
//! - 135EAB copies the file name into its path buffer without the NUL:
//!   whatever the buffer held after it ends the path;
//! - 1363D9 compares the cache's first entry before checking the used
//!   bytes, and only stops at an exact match of [134BFE];
//! - 15C274 patches the template at 15C300 itself, then copies it: the
//!   template keeps the last picture's values.
use crate::machine::Machine;
use crate::texture;

/// 135D00's arguments as it saved them (1362CF builds its key from them).
pub const ARG_SLOT: u32 = 0x13_2F5C;
pub const ARG_RECORD: u32 = 0x13_2F60;
pub const ARG_FRAME: u32 = 0x13_2F64;
/// The animation clock 135D00 divides by a record's frame time.
pub const CLOCK: u32 = 0x13_43C0;
/// The file's size as 135EAB read it.
pub const FILE_SIZE: u32 = 0x13_43B9;
/// The file name template ("TEXTURE.nnn"; 135EAB writes the digits at
/// +8..+0Ah) and the path buffer.
pub const NAME: u32 = 0x13_436C;
pub const PATH: u32 = 0x13_4378;
/// The texture directory (a string, not a pointer).
pub const DIR: u32 = 0x19_1884;
/// The record offsets from the file's +1Ah, per record index.
pub const OFFSETS: u32 = 0x13_5402;
/// The scratch buffer 13641D decodes a first frame into.
pub const SCRATCH: u32 = 0x14_7954;
/// A size per dimension: the mask byte 135EAB takes for a width or height.
pub const SIZE_BITS: u32 = 0x12_9EC0;
/// The frame atlas's band table and cache.
pub const BANDS: u32 = 0x13_43FA;
pub const CACHE: u32 = 0x13_4C02;
/// The drawer pool: the malloc'd block, its 32-aligned base, base +
/// 10000h, the count; the template.
pub const POOL_BLOCK: u32 = 0x15_C14C;
pub const POOL: u32 = 0x15_C150;
pub const POOL_HI: u32 = 0x15_C154;
pub const POOL_COUNT: u32 = 0x15_C158;
pub const TEMPLATE: u32 = 0x15_C300;
const DRAWER: u32 = 0x1A2;
/// Visits of the scan's row loop and the decoders' run loops a run allows
/// before the port gives up (Machine::count_bound; the generator stops the
/// original at the same visit): a height or count of 0 wraps to
/// FFFFFFFFh, and a run that overshoots the width goes on until the width
/// left wraps to 0 exactly. A real call needs at most 1812h (measured over
/// gen_picture's random cases); the limit is ten times that. The count is
/// Machine's one per run, shared with the texture heap's walks
/// (texture::WALK_LIMIT, counted per block): a load's heap walks count too.
pub const LOOP_LIMIT: u32 = 0x1_0000;
/// The DOS path translator XnGine calls before an open, when set.
pub const TRANSLATE: u32 = 0x1A_4A04;

/// What the picture path reaches outside itself: the path translator (by
/// its pointer), the fatal box 50069 (with its message), the shutdowns
/// 142764, 152BA8, 12A230, 143700, 149EF8 and the exit helper 9DB11.
pub trait PictureHooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

fn cstr(m: &Machine, mut a: u32) -> String {
    let mut s = String::new();
    while s.len() < 0x200 {
        let c = m.r8(a);
        if c == 0 || m.faulted() {
            break;
        }
        s.push(c as char);
        a = a.wrapping_add(1);
    }
    s
}

/// The shutdowns before a DOS message and exit (1363B1, 15C235, 1360A3).
fn shut_down(m: &mut Machine, h: &mut impl PictureHooks, code: u32) {
    for a in [0x14_2764, 0x15_2BA8, 0x12_A230, 0x14_3700, 0x14_9EF8] {
        h.call(m, a, &[]);
    }
    m.exit_code = Some(code);
}

/// 15C200: the drawer pool: 4E620h bytes, the base aligned to 32. None
/// where the malloc failed (shut down, message, exit 0).
pub fn pool_init(m: &mut Machine, h: &mut impl PictureHooks) -> Option<()> {
    let b = crate::heap::checked_malloc(m, 0x4_E620);
    if b == 0 {
        shut_down(m, h, 0);
        return None;
    }
    m.w32(POOL_BLOCK, b);
    let base = b.wrapping_add(0x1F) & !0x1F;
    m.w32(POOL, base);
    m.w32(POOL_HI, base.wrapping_add(0x1_0000));
    m.w32(POOL_COUNT, 0);
    Some(())
}

/// 15C260: free the pool's block (when there is one).
pub fn pool_free(m: &mut Machine) {
    let b = m.r32(POOL_BLOCK);
    if b != 0 {
        crate::heap::checked_free(m, b);
    }
}

/// 15C2F0: the pool empty again.
pub fn pool_reset(m: &mut Machine) {
    m.w32(POOL_COUNT, 0);
}

/// 15C274: a drawer for the record at `rec`: the template's eight unrolled
/// pieces get the picture's pixel base (at +0Fh and +29h) and `mask` (at
/// +7 and +21h), then the template is copied to the pool's next slot. None
/// (with [132F58] set) when the pool already holds 2FFh drawers.
pub fn drawer(m: &mut Machine, rec: u32, mask: u32) -> Option<u32> {
    let n = m.r32(POOL_COUNT);
    let at = n.wrapping_mul(DRAWER);
    m.w32(POOL_COUNT, n.wrapping_add(1));
    if n.wrapping_add(1) >= 0x300 {
        m.w8(texture::FAILED, 1);
        return None;
    }
    let dst = at.wrapping_add(m.r32(POOL));
    let hdr = m.r32(rec.wrapping_add(2));
    let pixels = hdr.wrapping_add(m.r32(hdr.wrapping_add(0xE)));
    let mut t = TEMPLATE;
    for _ in 0..8 {
        m.w32(t + 0xF, pixels);
        m.w32(t + 7, mask);
        m.w32(t + 0x29, pixels);
        m.w32(t + 0x21, mask);
        t += 0x34;
    }
    for i in 0..DRAWER {
        let b = m.r8(TEMPLATE + i);
        m.w8(dst.wrapping_add(i), b);
    }
    Some(dst)
}

/// 15C2DC: point a drawer at other pixels (an animation frame).
pub fn drawer_patch(m: &mut Machine, code: u32, pixels: u32) {
    let mut c = code;
    for _ in 0..8 {
        m.w32(c.wrapping_add(0xF), pixels);
        m.w32(c.wrapping_add(0x29), pixels);
        c = c.wrapping_add(0x34);
    }
}

/// The run-length decoder 136282 and 13641D share: `height` rows of
/// `width`, 256 bytes apart from `dst`, from `src`. Each row: (zeros,
/// literal bytes) pairs until the width left reaches 0 exactly.
fn decode_rows(m: &mut Machine, mut src: u32, mut dst: u32, width: u32, height: u32) -> Option<()> {
    let mut rows = height;
    loop {
        let row = dst;
        let mut left = width;
        loop {
            if m.count_bound(LOOP_LIMIT) {
                return None;
            }
            let zeros = m.r8(src) as u32;
            src = src.wrapping_add(1);
            left = left.wrapping_sub(zeros);
            for i in 0..zeros {
                m.w8(dst.wrapping_add(i), 0);
            }
            dst = dst.wrapping_add(zeros);
            let lit = m.r8(src) as u32;
            src = src.wrapping_add(1);
            left = left.wrapping_sub(lit);
            for i in 0..lit {
                let b = m.r8(src.wrapping_add(i));
                m.w8(dst.wrapping_add(i), b);
            }
            src = src.wrapping_add(lit);
            dst = dst.wrapping_add(lit);
            if left == 0 || m.faulted() {
                break;
            }
        }
        dst = row.wrapping_add(0x100);
        rows = rows.wrapping_sub(1);
        if rows == 0 || m.faulted() {
            return Some(());
        }
    }
}

/// 13641D: a frame (width, height, runs) decoded into the scratch buffer.
pub fn decode_scratch(m: &mut Machine, src: u32) -> Option<()> {
    let w = m.r16(src) as u32;
    let h = m.r16(src.wrapping_add(2)) as u32;
    let dst = m.r32(SCRATCH);
    decode_rows(m, src.wrapping_add(4), dst, w, h)
}

/// 135FCF: does the picture have a 0 pixel (its first frame's, for an
/// animated one)? Sets or clears the header's flag 100h. None where a
/// loop ran into LOOP_LIMIT.
pub fn scan(m: &mut Machine, hdr: u32) -> Option<()> {
    let mut rows = m.r16(hdr.wrapping_add(6)) as u32;
    let mut p = hdr.wrapping_add(m.r32(hdr.wrapping_add(0xE)));
    let w = m.r16(hdr.wrapping_add(4)) as u32;
    // bp only: EBP keeps its upper half (100h has none)
    let skip = 0x100u32.wrapping_sub(w) & 0xFFFF;
    if m.r16(hdr.wrapping_add(0x14)) as i16 > 1 {
        let first = hdr.wrapping_add(0x1C).wrapping_add(m.r32(hdr.wrapping_add(0x1C)));
        decode_scratch(m, first)?;
        p = m.r32(SCRATCH);
    }
    let f = m.r16(hdr.wrapping_add(8)) & 0xFEFF;
    m.w16(hdr.wrapping_add(8), f);
    loop {
        if m.count_bound(LOOP_LIMIT) {
            return None;
        }
        // repne scasb over the row's width; ECX is what's left after the
        // byte that matched (0 when it was the last one)
        let mut ecx = w;
        let mut found = false;
        while ecx != 0 {
            let b = m.r8(p);
            p = p.wrapping_add(1);
            ecx -= 1;
            if b == 0 {
                found = true;
                break;
            }
            if m.faulted() {
                return Some(());
            }
        }
        if found && ecx != 0 {
            let f = m.r16(hdr.wrapping_add(8)) | 0x100;
            m.w16(hdr.wrapping_add(8), f);
            return Some(());
        }
        p = p.wrapping_add(skip);
        rows = rows.wrapping_sub(1);
        if rows == 0 || m.faulted() {
            return Some(());
        }
    }
}

/// 1363D9: the cache's pixels for `key`, if it holds them.
fn cached(m: &mut Machine, key: u32) -> Option<u32> {
    let mut i = 0u32;
    loop {
        if m.r32(CACHE.wrapping_add(i)) == key {
            return Some(m.r32(CACHE.wrapping_add(i).wrapping_add(4)));
        }
        if m.faulted() {
            return None;
        }
        i = i.wrapping_add(8);
        if i == m.r32(texture::FRAME_END) {
            return None;
        }
    }
}

/// 1362CF: where a `w` x `h` frame goes: (pixels, already decoded). None
/// where the cache's table or the frames' block is full: shut down,
/// message, exit 0.
pub fn frame_place(m: &mut Machine, hk: &mut impl PictureHooks, w: u32, h: u32) -> Option<(u32, bool)> {
    let arg = m.r32(ARG_FRAME) & 0xFFFF;
    m.w32(ARG_FRAME, arg);
    let key = ((m.r32(ARG_SLOT) << 7 | m.r32(ARG_RECORD)) << 16) | arg;
    let count = m.r32(texture::FRAME_COUNT);
    let mut e = BANDS;
    let dst;
    if count == 0 {
        let base = m.r32(texture::FRAMES);
        m.w16(e + 6, h as u16);
        m.w32(e + 2, base);
        m.w16(e, 0x100u32.wrapping_sub(w) as u16);
        dst = base;
        m.w32(texture::FRAME_COUNT, 1);
    } else {
        if let Some(p) = cached(m, key) {
            return Some((p, true));
        }
        if m.faulted() {
            return None;
        }
        let mut n = count;
        let mut fit = None;
        loop {
            if m.r16(e) as u32 >= w & 0xFFFF && m.r16(e + 6) as u32 >= h & 0xFFFF {
                let used = 0x100u32.wrapping_sub(m.r16(e) as u32) & 0xFFFF;
                let p = used.wrapping_add(m.r32(e + 2));
                let left = m.r16(e).wrapping_sub(w as u16);
                m.w16(e, left);
                fit = Some(p);
                break;
            }
            e = e.wrapping_add(8);
            n = n.wrapping_sub(1);
            if n == 0 || m.faulted() {
                break;
            }
        }
        dst = match fit {
            Some(p) => p,
            None => {
                m.w32(texture::FRAME_COUNT, m.r32(texture::FRAME_COUNT).wrapping_add(1));
                let base = ((m.r16(e.wrapping_sub(2)) as u32) << 8).wrapping_add(m.r32(e.wrapping_sub(6)));
                m.w16(e.wrapping_add(6), h as u16);
                m.w32(e.wrapping_add(2), base);
                m.w16(e, 0x100);
                let left = m.r16(e).wrapping_sub(w as u16);
                m.w16(e, left);
                base
            }
        };
    }
    let at = m.r32(texture::FRAME_END);
    m.w32(texture::FRAME_END, at.wrapping_add(8));
    if at.wrapping_add(8) >= 0x800 {
        shut_down(m, hk, 0);
        return None;
    }
    m.w32(CACHE.wrapping_add(at), key);
    m.w32(CACHE.wrapping_add(at).wrapping_add(4), dst);
    if dst >= m.r32(texture::FRAMES).wrapping_add(0xC_0000) {
        shut_down(m, hk, 0);
        return None;
    }
    Some((dst, false))
}

/// 136282: a frame (width, height, runs at `src`) decoded into the atlas,
/// unless the cache has it: its pixels. None where 1362CF ended the game.
pub fn frame(m: &mut Machine, h: &mut impl PictureHooks, src: u32) -> Option<u32> {
    let w = m.r16(src) as u32;
    let ht = m.r16(src.wrapping_add(2)) as u32;
    let (dst, done) = frame_place(m, h, w, ht)?;
    if !done {
        decode_rows(m, src.wrapping_add(4), dst, w, ht)?;
    }
    Some(dst)
}

/// 135EAB: load TEXTURE.<slot> into the heap and prepare its records.
/// Some(true) when loaded, Some(false) where the heap or the drawer pool
/// failed ([132F58] set: CF), None where the open failed (the fatal box)
/// or the scan ran into LOOP_LIMIT.
pub fn load(m: &mut Machine, h: &mut impl PictureHooks, slot: u32) -> Option<bool> {
    // the three digits, from AX (16-bit divisions)
    let mut ax = slot & 0xFFFF;
    m.w8(NAME + 0xA, (ax % 10) as u8 + b'0');
    ax /= 10;
    m.w8(NAME + 9, (ax % 10) as u8 + b'0');
    ax /= 10;
    m.w8(NAME + 8, (ax as u8).wrapping_add(b'0'));
    let mut d = PATH;
    let mut s = DIR;
    loop {
        let c = m.r8(s);
        s += 1;
        if c == 0 {
            break;
        }
        m.w8(d, c);
        d += 1;
    }
    if m.r8(d - 1) != b'\\' {
        m.w8(d, b'\\');
        d += 1;
    }
    let mut s = NAME;
    loop {
        let c = m.r8(s);
        s += 1;
        if c == 0 {
            break;
        }
        m.w8(d, c);
        d += 1;
    }
    let mut path = PATH;
    let t = m.r32(TRANSLATE);
    if t != 0 {
        path = h.call(m, t, &[path]);
    }
    let name = cstr(m, path);
    let handle = match m.dos.open(&name) {
        Ok(hd) => hd as u32,
        Err(_) => {
            // C0CB0 pops EAX before C0E8C notes it: what 135EAB left there,
            // not DOS's error code - the slot's upper half, AH from the
            // 16-bit quotient slot / 100, AL the name's NUL
            let q = (slot & 0xFFFF) / 100;
            m.w32(0xC_DE2F, (slot & 0xFFFF_0000) | (q & 0xFF00));
            if m.fatal_box(|m| {
                h.call(m, 0x5_0069, &[0xC_0B00]);
            }) {
                return None;
            }
            h.call(m, 0x14_3700, &[]);
            h.call(m, 0x9_DB11, &[]);
            m.exit_code = Some(1);
            return None;
        }
    };
    let size = crate::clib::filelength(m, handle);
    m.w32(FILE_SIZE, size);
    let Some(block) = texture::alloc_or_evict(m, size) else {
        let _ = m.dos.close(handle as u16);
        m.w8(texture::FAILED, 1);
        return Some(false);
    };
    let at = texture::RECORDS.wrapping_add(slot.wrapping_mul(4));
    m.w32(at, block);
    m.w32(block.wrapping_sub(8), at);
    let n = m.r32(FILE_SIZE);
    if let Ok(bytes) = m.dos.read(handle as u16, n) {
        for (i, b) in bytes.iter().enumerate() {
            m.w8(block.wrapping_add(i as u32), *b);
        }
    }
    let _ = m.dos.close(handle as u16);
    let mut count = m.r16(block) as u32;
    let mut rec = block.wrapping_add(0x1A);
    loop {
        m.w32(rec.wrapping_add(0x10), 0);
        let off = m.r32(rec.wrapping_add(2));
        if off != 0 {
            m.w32(rec.wrapping_add(2), off.wrapping_add(block));
            let hdr = m.r32(rec.wrapping_add(2));
            if m.r16(hdr.wrapping_add(8)) & 0x1000 == 0 {
                scan(m, hdr)?;
                if m.r16(hdr.wrapping_add(8)) & 0x100 == 0 {
                    let hb = m.r8(SIZE_BITS.wrapping_add(m.r16(hdr.wrapping_add(6)) as u32)) as u32;
                    let wb = m.r8(SIZE_BITS.wrapping_add(m.r16(hdr.wrapping_add(4)) as u32)) as u32;
                    let mut e = (hb << 24) | (wb << 8) | 0xFF_00FF;
                    m.w32(hdr, e);
                    e >>= 8;
                    e = (e & 0xFFFF_0000) | ((e << 8) & 0xFFFF);
                    e >>= 8;
                    let code = drawer(m, rec, e);
                    m.w32(hdr.wrapping_add(0xA), code.unwrap_or(0));
                    m.w32(rec.wrapping_add(0x10), 4);
                    if code.is_none() {
                        return Some(false);
                    }
                }
            }
        }
        rec = rec.wrapping_add(0x14);
        count = count.wrapping_sub(1);
        if count == 0 || m.faulted() {
            break;
        }
    }
    Some(true)
}

/// 135D00: the record `rec` of picture file `slot`, loaded if need be, its
/// use counted and its tick noted; an animated record's frame (`frame`,
/// or by the clock when negative) decoded and its drawer pointed at it.
/// The record's address, or 0 where loading failed (or had failed before).
/// None where the game ended.
pub fn fetch(m: &mut Machine, h: &mut impl PictureHooks, slot: u32, rec: u32, frame_arg: u32) -> Option<u32> {
    if m.r8(texture::FAILED) != 0 {
        return Some(0);
    }
    m.w32(ARG_SLOT, slot);
    m.w32(ARG_RECORD, rec);
    m.w32(ARG_FRAME, frame_arg);
    let at = texture::RECORDS.wrapping_add(slot.wrapping_mul(4));
    let mut block = m.r32(at);
    let u = texture::USES.wrapping_add(slot.wrapping_mul(2));
    m.w16(u, m.r16(u).wrapping_add(1));
    if block == 0 {
        if !load(m, h, slot)? {
            return Some(0);
        }
        block = m.r32(at);
    }
    let tick = m.r32(texture::TICKS);
    m.w32(block.wrapping_sub(4), tick);
    let r = block.wrapping_add(0x1A).wrapping_add(m.r32(OFFSETS.wrapping_add(rec.wrapping_mul(4))));
    let hdr = m.r32(r.wrapping_add(2));
    if hdr != 0 && m.r16(hdr.wrapping_add(0x14)) as i16 > 1 {
        let frames = m.r16(hdr.wrapping_add(0x14)) as u32;
        let mut f = frame_arg;
        if (f as i32) < 0 {
            let q = crate::random::udiv0(m.r32(CLOCK), m.r16(hdr.wrapping_add(0x16)) as u32);
            f = q;
            if frames <= q & 0xFFFF {
                f = q % frames;
            }
        }
        let src = m.r32(hdr.wrapping_add(0x1C).wrapping_add(f.wrapping_mul(4)));
        let src = src.wrapping_add(hdr).wrapping_add(0x1C);
        let px = frame(m, h, src)?;
        let fl = m.r16(hdr.wrapping_add(8));
        if fl & 0x1000 == 0 && fl & 0x100 == 0 {
            let code = m.r32(hdr.wrapping_add(0xA));
            if code != 0 {
                drawer_patch(m, code, px);
            }
        }
        m.w32(hdr.wrapping_add(0xE), px.wrapping_sub(hdr));
    }
    m.w32(r.wrapping_add(0xC), hdr);
    Some(r)
}

/// 135DE4: the header of record `rec` of picture file `slot` (loading it if
/// need be; no use counted, no tick). 0 where loading failed. None where
/// the game ended. `ebx` is only saved, as 135D00 saves its frame argument
/// (1362CF reads it when a load decodes a first frame).
pub fn header(m: &mut Machine, h: &mut impl PictureHooks, slot: u32, rec: u32, ebx: u32) -> Option<u32> {
    if m.r8(texture::FAILED) != 0 {
        return Some(0);
    }
    m.w32(ARG_SLOT, slot);
    m.w32(ARG_RECORD, rec);
    m.w32(ARG_FRAME, ebx);
    let at = texture::RECORDS.wrapping_add(slot.wrapping_mul(4));
    let mut block = m.r32(at);
    if block == 0 {
        if !load(m, h, slot)? {
            return Some(0);
        }
        block = m.r32(at);
    }
    let r = block.wrapping_add(0x1A).wrapping_add(m.r32(OFFSETS.wrapping_add(rec.wrapping_mul(4))));
    Some(m.r32(r.wrapping_add(2)))
}
