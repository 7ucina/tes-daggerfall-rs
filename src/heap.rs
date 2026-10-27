//! The Watcom C runtime's near heap (FALL.EXE links the 32-bit flat
//! version), under the memory checker the game was built with, which is
//! switched off in the shipped game ([188ACB] = 0) and only leaves its
//! bookkeeping bytes behind.
//!
//! The heap is a list of miniheaps (blocks from DPMI), sorted by address:
//!   +00 size            +04 prev heap      +08 next heap
//!   +0C rover (free)    +10 largest free before the rover
//!   +14 largest free    +18 allocated blocks  +1C free blocks
//!   +20 free-list sentinel (len 0, +24 last free, +28 first free)
//!   +2C first block: dword length (bit 0 = in use), then the data;
//!       the heap ends with a dword FFFFFFFF.
//! Free blocks carry +04 prev / +08 next free links.
//!
//! Heap memory comes from DPMI 0501h; the extender is modelled as handing
//! out page-aligned blocks upward from 1000000h and never reusing them
//! (harness/dos.py does the same).

use crate::machine::Machine;

/// First miniheap.
pub const HEAP_FIRST: u32 = 0x18_D75C;
/// Miniheap the last allocation was tried in.
pub const HEAP_ROVER: u32 = 0x18_D760;
/// Largest free block seen in the heaps before the rover.
pub const HEAP_LARGEST: u32 = 0x18_D764;
/// _amblksiz: least DPMI request when the heap grows.
pub const AMBLKSIZ: u32 = 0x18_D9DC;
/// Heap may grow (nonzero).
pub const GROWABLE: u32 = 0x18_D9E4;
/// Top of the program's memory; FFFFFFFE stops growth.
pub const MEM_END: u32 = 0x18_93A8;
/// Extender kind (1 = DOS/4G) and its flavour byte; 1/0 grows by DPMI.
pub const EXTENDER: u32 = 0x18_93D6;
pub const EXTENDER_SUB: u32 = 0x18_93D7;
/// Cleared by every heap call ("heap busy" byte).
pub const HEAP_BUSY: u32 = 0x1A_D41D;
/// Memory checker state: enabled, nesting, last operation, call site.
pub const MC_ENABLED: u32 = 0x18_8ACB;
pub const MC_NEST: u32 = 0x18_8ACC;
pub const MC_OP: u32 = 0x18_8AA3;
pub const MC_FLAGS: u32 = 0x18_8AC3;
pub const MC_FILE: u32 = 0x18_8A9B;
pub const MC_LINE: u32 = 0x18_8A9F;
pub const MC_HOOK: u32 = 0x18_D754;
pub const MC_HOOK_BUSY: u32 = 0x18_D758;

const DPMI_BASE: u32 = 0x100_0000;
const DPMI_TOP: u32 = 0x200_0000;

/// DPMI 0501h as modelled: page-aligned, upward, never reused.
pub fn dpmi_alloc(m: &mut Machine, size: u32) -> Option<u32> {
    if m.dpmi_top == 0 {
        m.dpmi_top = DPMI_BASE;
    }
    let a = (m.dpmi_top + 0xFFF) & !0xFFF;
    if a as u64 + size as u64 > DPMI_TOP as u64 {
        return None;
    }
    m.dpmi_top = a + size;
    Some(a)
}

/// B2F8E: carve `size` bytes from one miniheap; 0 if it has no room.
fn mem_alloc(m: &mut Machine, size: u32, heap: u32) -> u32 {
    if size == 0 {
        return 0;
    }
    let Some(s) = size.checked_add(7) else { return 0 };
    let sz = (s & !3).max(0xC);
    if sz > m.r32(heap + 0x14) {
        return 0;
    }
    let mut blk = m.r32(heap + 0xC);
    let mut best = m.r32(heap + 0x10);
    if sz <= best {
        blk = m.r32(heap + 0x28);
        best = 0;
    }
    let len = loop {
        let len = m.r32(blk);
        if sz <= len {
            break len;
        }
        best = best.max(len);
        blk = m.r32(blk + 8);
        if blk == heap + 0x20 {
            m.w32(heap + 0x14, best);
            return 0;
        }
    };
    let rest = len - sz;
    m.w32(heap + 0x10, best);
    m.w32(heap + 0x18, m.r32(heap + 0x18).wrapping_add(1));
    let next = m.r32(blk + 8);
    if rest >= 0xC {
        let split = blk.wrapping_add(sz);
        m.w32(heap + 0xC, split);
        m.w32(split, rest);
        m.w32(blk, sz);
        let prev = m.r32(blk + 4);
        m.w32(split + 4, prev);
        m.w32(split + 8, next);
        m.w32(prev + 8, split);
        m.w32(next + 4, split);
    } else {
        m.w32(heap + 0x1C, m.r32(heap + 0x1C).wrapping_sub(1));
        let prev = m.r32(blk + 4);
        m.w32(prev + 8, next);
        m.w32(next + 4, prev);
        m.w32(heap + 0xC, prev);
    }
    m.w32(blk, m.r32(blk) | 1);
    blk + 4
}

/// B3036: return a block to its miniheap, coalescing with free neighbours.
fn mem_free(m: &mut Machine, ptr: u32, heap: u32) {
    if ptr == 0 {
        return;
    }
    let mut blk = ptr.wrapping_sub(4);
    let mut len = m.r32(blk);
    if len & 1 == 0 {
        return;
    }
    len &= !1;
    let mut at = blk.wrapping_add(len); // the free block we insert before
    if m.r32(at) & 1 == 0 {
        // the next block is free: absorb it and take its place in the list
        if at == m.r32(heap + 0xC) {
            m.w32(heap + 0xC, blk);
        }
        len = len.wrapping_add(m.r32(at));
        m.w32(blk, len);
        let (p, n) = (m.r32(at + 4), m.r32(at + 8));
        m.w32(p + 8, n);
        m.w32(n + 4, p);
        m.w32(heap + 0x1C, m.r32(heap + 0x1C).wrapping_sub(1));
        at = n;
    } else {
        m.w32(blk, len);
        at = find_place(m, blk, heap);
    }
    // B30F4: link before `at`, or merge into the free block just below
    let prev = m.r32(at + 4);
    let next = at;
    let mut size = m.r32(blk);
    if prev.wrapping_add(m.r32(prev)) == blk {
        size = size.wrapping_add(m.r32(prev));
        m.w32(prev, size);
        if blk == m.r32(heap + 0xC) {
            m.w32(heap + 0xC, prev);
        }
        blk = prev;
    } else {
        m.w32(heap + 0x1C, m.r32(heap + 0x1C).wrapping_add(1));
        m.w32(blk + 8, next);
        m.w32(blk + 4, prev);
        m.w32(prev + 8, blk);
        m.w32(next + 4, blk);
    }
    m.w32(heap + 0x18, m.r32(heap + 0x18).wrapping_sub(1));
    if blk < m.r32(heap + 0xC) && size > m.r32(heap + 0x10) {
        m.w32(heap + 0x10, size);
    }
    if size > m.r32(heap + 0x14) {
        m.w32(heap + 0x14, size);
    }
}

/// B3078..B30F2: the free block a freed `blk` goes in front of.
fn find_place(m: &mut Machine, blk: u32, heap: u32) -> u32 {
    let rover = m.r32(heap + 0xC);
    if blk < rover {
        if blk > m.r32(rover + 4) {
            return rover;
        }
        let first = m.r32(heap + 0x28);
        if blk < first {
            return first;
        }
    } else {
        let after = m.r32(rover + 8);
        if blk < after {
            return after;
        }
        if blk > m.r32(heap + 0x24) {
            return heap + 0x20;
        }
    }
    // B309E: when blocks are mostly in use, look for a free one physically
    // after this block for a while before walking the free list
    let nfree = m.r32(heap + 0x1C);
    let nalloc = m.r32(heap + 0x18);
    let q = crate::random::udiv0(nalloc, nfree.wrapping_add(1));
    if q < nfree {
        let mut n = q.wrapping_add(q);
        if nalloc.wrapping_sub(nfree) <= nfree {
            n = 0;
        }
        let mut p = blk.wrapping_add(m.r32(blk));
        loop {
            let len = m.r32(p);
            if len & 1 == 0 {
                return p;
            }
            if len == 0xFFFF_FFFF {
                break;
            }
            p = p.wrapping_add(len & !1);
            n = n.wrapping_sub(1);
            if n == 0 {
                break;
            }
        }
    }
    // B30D3
    let mut p = m.r32(heap + 0xC);
    if blk < p {
        p = m.r32(heap + 0x28);
    }
    while blk >= p {
        p = m.r32(p + 8);
    }
    p
}

/// B3141: unlink a miniheap from the list.
fn unlink_heap(m: &mut Machine, heap: u32) {
    if heap == m.r32(HEAP_ROVER) {
        let n = m.r32(heap + 8);
        m.w32(HEAP_ROVER, n);
    }
    if heap == m.r32(HEAP_FIRST) {
        let n = m.r32(heap + 8);
        m.w32(HEAP_FIRST, n);
    }
    let (p, n) = (m.r32(heap + 4), m.r32(heap + 8));
    if p != 0 {
        m.w32(p + 8, n);
    }
    if n != 0 {
        m.w32(n + 4, p);
    }
}

/// B3180: give empty miniheaps back to the extender (a no-op there).
fn release_empty(m: &mut Machine) {
    let mut h = m.r32(HEAP_FIRST);
    while h != 0 {
        let last_free = m.r32(h + 0x24);
        if m.r32(last_free).wrapping_add(0x2C) == m.r32(h) {
            let next = m.r32(h + 8);
            unlink_heap(m, h);
            h = next;
        } else {
            h = m.r32(h + 8);
        }
    }
}

/// B32E1: link a new miniheap (address order) and format it as one block.
/// Returns the first block.
fn link_heap(m: &mut Machine, heap: u32) -> u32 {
    let mut prev = 0;
    let mut next = m.r32(HEAP_FIRST);
    while next != 0 && heap >= next {
        prev = next;
        next = m.r32(next + 8);
    }
    m.w32(heap + 4, prev);
    m.w32(heap + 8, next);
    if prev != 0 {
        m.w32(prev + 8, heap);
    } else {
        m.w32(HEAP_FIRST, heap);
    }
    if next != 0 {
        m.w32(next + 4, heap);
    }
    let sentinel = heap + 0x20;
    let size = m.r32(heap);
    m.w32(heap + 0x20, 0);
    m.w32(heap + 0x10, 0);
    m.w32(heap + 0x18, 0);
    m.w32(heap + 0x1C, 0);
    m.w32(heap + 0x24, sentinel);
    m.w32(heap + 0x28, sentinel);
    m.w32(heap + 0xC, sentinel);
    let first = heap + 0x2C;
    let len = size.wrapping_sub(0x2C);
    m.w32(first, len);
    m.w32(first.wrapping_add(len), 0xFFFF_FFFF);
    first
}

/// B3669: how much to ask DPMI for to satisfy `size`; None = can't.
fn grow_size(m: &Machine, size: u32) -> Option<u32> {
    let mut s = size.wrapping_add(3) & !3;
    if s == 0 {
        return None;
    }
    // DOS/4G proper: room for the DPMI block header
    s = s.wrapping_add(8);
    let first = s;
    let mut t = s.wrapping_add(0x3C);
    if t < first {
        return None;
    }
    let min = m.r32(AMBLKSIZ);
    if t < min {
        t = min & !1;
    }
    let before = t;
    let t2 = t.wrapping_add(0xFFF);
    if t2 < before {
        return None;
    }
    let t2 = t2 & !0xFFF;
    if t2 == 0 { None } else { Some(t2) }
}

/// B3525: grow the heap for `size`. DOS/4G (extender 1, flavour 0) and
/// kind 9 add a DPMI miniheap (B3476); the others extend the program's
/// own block through DOS (B836B, int 21h 4Ah/EDh), which is not modelled:
/// a booted session is DOS/4G (src/boot_table.rs), and an unbooted image
/// (extender 0, as gen_text.py runs the text handlers on) stops there.
fn grow(m: &mut Machine, size: u32) -> bool {
    let ext = m.r8(EXTENDER);
    if ext == 1 && m.r8(EXTENDER_SUB) == 0 || ext == 9 {
        return grow_dpmi(m, size);
    }
    if m.r32(GROWABLE) == 0 || m.r32(MEM_END) == 0xFFFF_FFFE || grow_size(m, size).is_none() {
        return false;
    }
    m.bound_stop();
    false
}

/// B3476: add a miniheap big enough for `size`. False when it can't.
fn grow_dpmi(m: &mut Machine, size: u32) -> bool {
    if m.r32(GROWABLE) == 0 || m.r32(MEM_END) == 0xFFFF_FFFE {
        return false;
    }
    let Some(total) = grow_size(m, size) else { return false };
    // B33A3: DPMI block; its first dword holds the handle, +4 zero
    release_empty(m);
    let Some(block) = dpmi_alloc(m, total) else { return false };
    m.w32(block, block); // handle SI:DI, which the model makes the address
    let heap = block + 8;
    m.w32(heap, total - 8);
    m.w32(block + 4, 0);
    let size = m.r32(heap).wrapping_sub(4);
    if size < 0x38 {
        return false;
    }
    m.w32(heap, size);
    let first = link_heap(m, heap);
    let len = m.r32(first);
    m.w32(first, len | 1);
    m.w32(heap + 0x14, 0xFFFF_FFFF);
    m.w32(heap + 0x18, m.r32(heap + 0x18).wrapping_add(1));
    free(m, first + 4);
    true
}

/// A95CE _nmalloc.
pub fn nmalloc(m: &mut Machine, size: u32) -> u32 {
    if size == 0 || size > 0xFFFF_FFD4 {
        return 0;
    }
    let want = size.wrapping_add(3) & !3;
    let mut grown = false;
    let mut got = 0;
    loop {
        let need = want.max(0xC);
        let mut h = if need > m.r32(HEAP_LARGEST) { m.r32(HEAP_ROVER) } else { 0 };
        if h == 0 {
            m.w32(HEAP_LARGEST, 0);
            h = m.r32(HEAP_FIRST);
        }
        while h != 0 {
            m.w32(HEAP_ROVER, h);
            got = mem_alloc(m, size, h);
            if got != 0 {
                m.w8(HEAP_BUSY, 0);
                return got;
            }
            let largest = m.r32(h + 0x14);
            if largest > m.r32(HEAP_LARGEST) {
                m.w32(HEAP_LARGEST, largest);
            }
            h = m.r32(h + 8);
        }
        if grown || !grow(m, size) {
            break;
        }
        grown = true;
    }
    // B36E0 (__nmemneed) always says no
    m.w8(HEAP_BUSY, 0);
    got
}

/// A96B1 _nfree.
pub fn nfree(m: &mut Machine, ptr: u32) {
    let mut h = m.r32(HEAP_FIRST);
    loop {
        let next = m.r32(h.wrapping_add(8));
        if next == 0 || (h <= ptr && ptr < next) {
            break;
        }
        h = next;
    }
    mem_free(m, ptr, h);
    if h != m.r32(HEAP_ROVER) {
        let largest = m.r32(h.wrapping_add(0x14));
        if largest > m.r32(HEAP_LARGEST) {
            m.w32(HEAP_LARGEST, largest);
        }
    }
    m.w8(HEAP_BUSY, 0);
}

/// A34B8 with the checker off: note the operation and nest.
pub(crate) fn mc_enter(m: &mut Machine, op: u8) {
    m.w8(MC_OP, op);
    m.w8(MC_NEST, m.r8(MC_NEST).wrapping_add(1));
}

/// A351E with the checker off.
pub(crate) fn mc_leave(m: &mut Machine) {
    let n = m.r8(MC_NEST);
    if n != 0 {
        m.w8(MC_NEST, n - 1);
    }
}

/// B8191 malloc (the checker's).
pub fn malloc(m: &mut Machine, size: u32) -> u32 {
    mc_enter(m, if m.r8(MC_FLAGS) & 0x20 != 0 { 0x24 } else { 0x4D });
    let p = nmalloc(m, size);
    mc_leave(m);
    p
}

/// B828B free (the checker's).
pub fn free(m: &mut Machine, ptr: u32) {
    mc_enter(m, if m.r8(MC_FLAGS) & 0x40 != 0 { 0x1C } else { 0x4C });
    nfree(m, ptr);
    mc_leave(m);
}

/// A0ED9: record the call site (file string, line).
pub fn mc_site(m: &mut Machine, file: u32, line: u32) {
    m.w32(MC_FILE, file);
    m.w32(MC_LINE, line);
}

/// A0ED9(line, file) by address (stack, ret 8), in full: with a
/// checker's hook in [18D754] not already running ([18D758] clear), the
/// hook A8DB9(0) first (`hook`); then the site (`mc_site`), and with the
/// checker on ([188ACB]) and not nested ([188ACC]) the site kept again at
/// [188AA4] / [188AA8] and the depth [188AAD] up one.
pub fn site_call(m: &mut Machine, line: u32, file: u32, hook: impl FnOnce(&mut Machine)) {
    if m.r32(MC_HOOK) != 0 && m.r32(MC_HOOK_BUSY) == 0 {
        hook(m);
    }
    mc_site(m, file, line);
    if m.r8(MC_ENABLED) != 0 && m.r8(MC_NEST) == 0 {
        m.w32(0x18_8AA4, file);
        m.w32(0x18_8AA8, line);
        m.w8(0x18_8AAD, m.r8(0x18_8AAD).wrapping_add(1));
    }
}

/// A0F39(value, line, file) (stack, ret 0Ch): the call-site note the
/// runtime's checked memset/memcpy/sprintf wrappers make before the real
/// routine (e.g. A0040 memset, A1023 memcpy). The value is kept only at
/// checker depth 1, which needs the checker on.
pub fn mc_call(m: &mut Machine, value: u32, line: u32, file: u32) {
    mc_site(m, file, line);
    if m.r8(0x18_8AAD) == 1 {
        m.w32(0x18_8ABA, value);
    }
}

/// A10A8: the checker's malloc as the game's wrapper and the runtime's
/// argv set-up call it.
pub fn checked_malloc(m: &mut Machine, size: u32) -> u32 {
    mc_enter(m, if m.r8(MC_FLAGS) & 0x20 != 0 { 0x24 } else { 0x10 });
    let p = nmalloc(m, size);
    mc_leave(m);
    p
}

/// A117E: the checker's free behind the game's wrapper.
pub fn checked_free(m: &mut Machine, ptr: u32) {
    mc_enter(m, if m.r8(MC_FLAGS) & 0x40 != 0 { 0x1C } else { 0x0F });
    nfree(m, ptr);
    mc_leave(m);
}

/// A00AF: the game's allocation, tagged with its source file and line.
pub fn alloc(m: &mut Machine, size: u32, file: u32, line: u32) -> u32 {
    mc_site(m, file, line);
    checked_malloc(m, size)
}

/// A0024: the game's free.
pub fn release(m: &mut Machine, ptr: u32, file: u32, line: u32) {
    mc_site(m, file, line);
    checked_free(m, ptr);
}

/// _heapwalk's answers.
pub const HEAP_OK: u32 = 0;
pub const HEAP_EMPTY: u32 = 1;
pub const HEAP_BADNODE: u32 = 3;
pub const HEAP_END: u32 = 4;

/// A2A84 _heapwalk over the heaps from `heap`: `entry` (+0 the block,
/// +4 its selector, +6 its size, +0Ah 1 while free) moves to the next
/// block. An entry of 0 starts at `heap`'s first block; a block whose
/// length doesn't move forward is a bad node; the end of the last heap
/// clears the entry.
pub fn heap_walk(m: &mut Machine, entry: u32, heap: u32) -> u32 {
    if heap == 0 {
        return HEAP_EMPTY;
    }
    let p = m.r32(entry);
    let (mut h, mut cur);
    if p == 0 {
        h = heap;
        cur = heap.wrapping_add(0x2C);
    } else {
        // the heap holding p (or the last one)
        h = m.r32(HEAP_FIRST);
        loop {
            let next = m.r32(h.wrapping_add(8));
            if next == 0 || (h <= p && p < next) {
                break;
            }
            h = next;
        }
        let end = (m.r32(p) & !1).wrapping_add(p);
        if end <= p {
            return HEAP_BADNODE;
        }
        cur = end;
    }
    while m.r32(cur) == 0xFFFF_FFFF {
        let next = m.r32(h.wrapping_add(8));
        if next == 0 {
            m.w16(entry + 4, 0);
            m.w32(entry + 0xA, 0);
            m.w32(entry + 6, 0);
            m.w32(entry, 0);
            return HEAP_END;
        }
        h = next;
        cur = next.wrapping_add(0x2C);
    }
    m.w32(entry + 0xA, 1);
    m.w16(entry + 4, crate::xninit::SEL_DATA as u16);
    m.w32(entry, cur);
    m.w32(entry + 6, m.r32(cur) & !1);
    if m.r8(cur) & 1 != 0 {
        m.w32(entry + 0xA, 0);
    }
    HEAP_OK
}

/// A2A76 _nheapwalk: _heapwalk over the near heap [18D75C].
pub fn nheap_walk(m: &mut Machine, entry: u32) -> u32 {
    let heap = m.r32(HEAP_FIRST);
    heap_walk(m, entry, heap)
}

/// A2A2B _heapchk with the checker off: the operation noted (2) and
/// nothing checked, 0. None with the checker on (its check isn't ported).
pub fn heap_chk(m: &mut Machine) -> Option<u32> {
    if m.r8(MC_ENABLED) != 0 {
        return None;
    }
    mc_enter(m, 2);
    mc_leave(m);
    Some(0)
}

/// A29BA (the checker's check of one block) with the checker off: the
/// operation noted (3), 0. None with the checker on.
pub fn block_chk(m: &mut Machine) -> Option<u32> {
    if m.r8(MC_ENABLED) != 0 {
        return None;
    }
    mc_enter(m, 3);
    mc_leave(m);
    Some(0)
}
