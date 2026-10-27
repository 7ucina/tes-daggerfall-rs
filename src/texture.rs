//! XnGine's texture heap: the memory the picture loader 135EAB fills and
//! 135D00/135DE4 hand out (the state the renderer draws from).
//!
//! One block, malloc'd by 136026 (size [1343C4]), carved into a doubly
//! linked list of blocks, each behind a 16h-byte header:
//!
//! | +0  | next block (0 ends the list) |
//! | +4  | previous block; the first's is &[1343E4], the head itself |
//! | +8  | size of the data after the header |
//! | +0Ch| word: bit 0 = in use |
//! | +0Eh| the owner: the slot of 135D00's record table (132F6C + 4 x n) |
//! | +12h| the tick ([46C]) of the last use (135D00 writes it) |
//!
//! [1343E0] counts the free bytes, [1343E4] is the list's head (the heap
//! block [1343DC]), [1343F0]'s bit 0 is set so the head, read as a block
//! (its +0Ch is [1343F0]), counts as in use: a free that merges backwards
//! stops there. 136026 also mallocs a 0C0000h block ([1343D0]: the
//! animation frames 1362CF carves) and the record table 132F6C (200h
//! slots) and the use counts 133F6C (200h words) start zeroed.
//!
//! Kept bugs:
//! - 136173 (the eviction victim) reads the use count at 133F6C plus the
//!   slot's BYTE offset / 4, i.e. 133F6C + n bytes, where 135D00 counts
//!   uses at 133F6C + 2n: it tests the wrong (overlapping) word.
//! - 136145 ends with `stc` then `clc`: it never reports failure, so 1360EE's
//!   "out of texture memory" exit (5 shutdowns, a DOS message, exit 0) is
//!   unreachable from there; a failed 1361B8 then sets [132F58] instead.
//! - 13622F tests the next block's in-use word even when there is none:
//!   at address 0Ch (low memory), as the original does.
//! - 1361B8 splits a free block when it's more than n + 16h bytes but
//!   carves n + 2Ch off it: for n + 17h <= size < n + 2Ch the rest is a
//!   free block of negative size whose header overlaps the next one. The
//!   list can go cyclic after that and the original's walks never end; the
//!   port's walks stop at WALK_LIMIT visits as a bound stop
//!   (Machine::count_bound), compared on the result only.
use crate::heap;
use crate::machine::Machine;

/// 135D00's record table: the loaded picture's block per slot (200h).
pub const RECORDS: u32 = 0x13_2F6C;
/// The use counts (200h words; 135D00 adds one per fetch).
pub const USES: u32 = 0x13_3F6C;
/// Set when a load failed (135D00/135DE4 return 0 from then on).
pub const FAILED: u32 = 0x13_2F58;
/// The heap's size as 136026 was given it.
pub const SIZE: u32 = 0x13_43C4;
/// 1360EE notes the free bytes it found here.
pub const LAST_FREE: u32 = 0x13_43C8;
/// The 0C0000h block of animation frames.
pub const FRAMES: u32 = 0x13_43D0;
/// The heap block (the list's first header).
pub const HEAP: u32 = 0x13_43DC;
/// Free bytes in the list.
pub const FREE: u32 = 0x13_43E0;
/// The list's head.
pub const HEAD: u32 = 0x13_43E4;
/// Flags; bit 0 makes the head read as an in-use block.
pub const FLAGS: u32 = 0x13_43F0;
/// 1362CF's frame allocator: its count and its table's end.
pub const FRAME_COUNT: u32 = 0x13_4BFA;
pub const FRAME_END: u32 = 0x13_4BFE;
/// The BIOS tick counter.
pub const TICKS: u32 = 0x46C;
const HDR: u32 = 0x16;
/// Blocks a walk visits before the port calls the list endless (a heap of
/// 3 MB holds at most ~140,000 blocks).
pub const WALK_LIMIT: u32 = 0x10_0000;
/// The one count (Machine::count_bound) these walks and the picture
/// loader's loops (picture.rs) share, each checking its own limit, as
/// gen_picture.py's bound_loops counts them.
pub const LOOPS: u32 = 0x13_5D00;

/// What the heap reaches outside itself: 15C200 (after 136026's mallocs),
/// 15C2F0 (after 135E39's reset), 15C260 (after 1360CC's frees), and the
/// failure path's shutdowns 142764, 152BA8, 12A230, 143700, 149EF8.
pub trait TexHooks {
    fn call(&mut self, m: &mut Machine, addr: u32);
}

fn used(m: &mut Machine, b: u32) -> bool {
    m.r16(b + 0xC) & 1 != 0
}

/// 135E90: clear the use counts and 1362CF's frame allocator.
pub fn clear_uses(m: &mut Machine) {
    for i in 0..0x100 {
        m.w32(USES + 4 * i, 0);
    }
    m.w32(FRAME_COUNT, 0);
    m.w32(FRAME_END, 0);
}

/// 136026: set the heap up with `size` bytes. None where a malloc failed:
/// the original shuts XnGine down, prints its message and exits (code 0).
pub fn init(m: &mut Machine, h: &mut impl TexHooks, size: u32) -> Option<()> {
    m.w32(FREE, size);
    m.w32(SIZE, size);
    m.w32(FREE, size.wrapping_sub(HDR));
    let b = heap::checked_malloc(m, size);
    if b == 0 {
        return fail(m, h);
    }
    m.w32(HEAP, b);
    m.w32(HEAD, b);
    let f = m.r16(FLAGS) | 1;
    m.w16(FLAGS, f);
    let free = m.r32(FREE);
    m.w32(b + 8, free);
    m.w32(b, 0);
    m.w32(b + 4, HEAD);
    m.w16(b + 0xC, 0);
    let fr = heap::checked_malloc(m, 0xC_0000);
    if fr == 0 {
        return fail(m, h);
    }
    m.w32(FRAMES, fr);
    m.w32(fr + 4, 0);
    for i in 0..0x200 {
        m.w32(RECORDS + 4 * i, 0);
    }
    h.call(m, 0x15_C200);
    // its failed malloc ends the game there
    if m.exit_code.is_some() {
        return None;
    }
    clear_uses(m);
    Some(())
}

/// 1360A3/13611D: shut XnGine down, print (int 21h AH 9) and exit 0.
fn fail(m: &mut Machine, h: &mut impl TexHooks) -> Option<()> {
    for a in [0x14_2764, 0x15_2BA8, 0x12_A230, 0x14_3700, 0x14_9EF8] {
        h.call(m, a);
    }
    m.exit_code = Some(0);
    None
}

/// 135E39: drop every picture: the whole heap one free block again, the
/// record table cleared, [132F58] cleared, then 15C2F0.
pub fn reset(m: &mut Machine, h: &mut impl TexHooks) {
    let b = m.r32(HEAP);
    m.w32(HEAD, b);
    let f = m.r16(FLAGS) | 1;
    m.w16(FLAGS, f);
    let free = m.r32(SIZE).wrapping_sub(HDR);
    m.w32(FREE, free);
    m.w32(b + 8, free);
    m.w32(b, 0);
    m.w32(b + 4, HEAD);
    m.w16(b + 0xC, 0);
    for i in 0..0x200 {
        m.w32(RECORDS + 4 * i, 0);
    }
    m.w8(FAILED, 0);
    h.call(m, 0x15_C2F0);
}

/// 1363F8: count the free blocks' sizes into [1343E0].
pub fn recount(m: &mut Machine) {
    let mut b = m.r32(HEAD);
    let mut n = 0u32;
    while b != 0 {
        if m.count_bound(LOOPS, WALK_LIMIT) {
            return;
        }
        if !used(m, b) {
            n = n.wrapping_add(m.r32(b + 8));
        }
        b = m.r32(b);
    }
    m.w32(FREE, n);
}

/// 136173: the eviction victim: the in-use block with the oldest last use
/// before now whose use count (read at the wrong word: see the module)
/// is 0; 0 for none. The list is taken to have a first block.
pub fn victim(m: &mut Machine) -> u32 {
    let mut oldest = m.r32(TICKS);
    let mut found = 0;
    let mut b = m.r32(HEAD);
    loop {
        if m.count_bound(LOOPS, WALK_LIMIT) {
            return 0;
        }
        if used(m, b) && oldest > m.r32(b + 0x12) {
            let k = m.r32(b + 0xE).wrapping_sub(RECORDS) >> 2;
            if m.r16(k.wrapping_add(USES)) == 0 {
                oldest = m.r32(b + 0x12);
                found = b;
            }
        }
        b = m.r32(b);
        if b == 0 {
            return found;
        }
    }
}

/// 1361B8: first fit for `n` bytes: an exactly fitting free block is
/// taken whole, one more than 16h bytes larger is split (the rest a new
/// free block after it); the data's address, or 0.
pub fn alloc(m: &mut Machine, n: u32) -> u32 {
    let mut b = m.r32(HEAD);
    while b != 0 {
        if m.count_bound(LOOPS, WALK_LIMIT) {
            return 0;
        }
        if !used(m, b) {
            let size = m.r32(b + 8);
            if size == n {
                let f = m.r32(FREE).wrapping_sub(n);
                m.w32(FREE, f);
                let w = m.r16(b + 0xC) | 1;
                m.w16(b + 0xC, w);
                return b + HDR;
            }
            if (size as i32) > n.wrapping_add(HDR) as i32 {
                // in the original's order of reads and writes: a carve of
                // less than a header (n + 2Ch wrapping small) lays the new
                // header over the old one, and the later reads see that
                let whole = n.wrapping_add(2 * HDR);
                let r = b.wrapping_add(whole);
                let f = m.r32(FREE).wrapping_sub(whole);
                m.w32(FREE, f);
                let next = m.r32(b);
                m.w32(r, next);
                m.w32(b, r);
                m.w32(r + 4, b);
                let next = m.r32(r);
                if next != 0 {
                    m.w32(next + 4, r);
                }
                let rest = m.r32(b + 8).wrapping_sub(whole);
                m.w32(r + 8, rest);
                let w = m.r16(b + 0xC) | 1;
                m.w16(b + 0xC, w);
                let w = m.r16(r + 0xC) & 0xFFFE;
                m.w16(r + 0xC, w);
                m.w32(b + 8, n.wrapping_add(HDR));
                return b + HDR;
            }
        }
        b = m.r32(b);
    }
    0
}

/// 13622F: free the block whose data is at `p`, merging it with a free
/// next block and into a free previous one.
pub fn free(m: &mut Machine, p: u32) {
    let b = p.wrapping_sub(HDR);
    let w = m.r16(b + 0xC) & 0xFFFE;
    m.w16(b + 0xC, w);
    let f = m.r32(FREE).wrapping_add(m.r32(b + 8)).wrapping_add(HDR);
    m.w32(FREE, f);
    let next = m.r32(b);
    if !used(m, next) {
        let s = m.r32(b + 8).wrapping_add(m.r32(next + 8)).wrapping_add(HDR);
        m.w32(b + 8, s);
        let nn = m.r32(next);
        m.w32(b, nn);
        if nn != 0 {
            m.w32(nn + 4, b);
        }
    }
    let prev = m.r32(b + 4);
    if !used(m, prev) {
        let s = m.r32(prev + 8).wrapping_add(m.r32(b + 8)).wrapping_add(HDR);
        m.w32(prev + 8, s);
        let nb = m.r32(b);
        m.w32(prev, nb);
        if nb != 0 {
            m.w32(nb + 4, prev);
        }
    }
}

/// 136145: free victims (clearing their owner's slot) until `need` bytes
/// are free or there is no victim. Always "succeeds" (see the module).
pub fn evict(m: &mut Machine, need: u32) {
    while (m.r32(FREE) as i32) < need as i32 {
        let v = victim(m);
        if v == 0 || m.faulted() {
            return;
        }
        let owner = m.r32(v + 0xE);
        m.w32(owner, 0);
        free(m, v + HDR);
    }
}

/// 1360EE: `n` bytes, evicting first if the recounted free bytes fall
/// short; None (with [132F58] set) where 1361B8 found no block.
pub fn alloc_or_evict(m: &mut Machine, n: u32) -> Option<u32> {
    recount(m);
    m.w32(LAST_FREE, n);
    if n as i32 > m.r32(FREE) as i32 {
        evict(m, n);
    }
    match alloc(m, n) {
        0 => {
            m.w8(FAILED, 1);
            None
        }
        p => Some(p),
    }
}

/// 1360CC: free the heap and the frames' block, then 15C260.
pub fn release(m: &mut Machine, h: &mut impl TexHooks) {
    let b = m.r32(HEAP);
    m.w32(HEAP, 0);
    heap::checked_free(m, b);
    let f = m.r32(FRAMES);
    m.w32(FRAMES, 0);
    heap::checked_free(m, f);
    h.call(m, 0x15_C260);
}
