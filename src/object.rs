//! The game's objects (object.c) and the memory pool they live in (jmem.c).
//!
//! Pool (the one at 195E18): +4 first block, +0C total size. Each block
//! has an 12h-byte header before its data:
//!   +00 dword 69696969h once handed out   +04 next block   +08 previous
//!   +0C data size   +10 word flags (bit 0 = in use)
//! Blocks are taken first-fit and split; a freed block is filled with 96h
//! and merged with free neighbours.
//!
//! Object (a pool block; its size word at -6 is the data size):
//!   +00 byte  kind (1 the world root, 2 item, 0Bh disease, 1Fh potion
//!             recipe, 27h the quest-map root, ...)
//!   +01..+06  three angle words; +07/+0B/+0F x, y, z
//!   +13 word, +15 word flags (bit 0: don't descend), +1B word
//!   +1F dword id (kind << 16 | serial)
//!   +33 dword partner object (unpaired on deletion)
//!   +37 next sibling   +3B previous sibling   +3F first child
//!   +43 parent
//!   +47 the kind's block (the size asked for)

use crate::cstring::{memcpy_at, memset_at};
use crate::heap::{alloc, mc_enter, mc_leave, mc_site};
use crate::machine::Machine;

pub const POOL: u32 = 0x19_5E18;
/// The world's root object, and the root of the quest-map objects.
pub const WORLD: u32 = 0x19_5AC4;
pub const QUEST_MAPS: u32 = 0x19_59A8;
/// The world root's block.
pub const WORLD_BLOCK: u32 = 0x19_5BDC;
/// Pool size (0 until the system starts), and the bytes left (an estimate:
/// each object counts its block plus 59h).
pub const POOL_SIZE: u32 = 0x1A_9B34;
pub const POOL_LEFT: u32 = 0x1A_9B38;
/// Next object serial (10000..62999).
pub const SERIAL: u32 = 0x18_7FDC;
const JMEM_C: u32 = 0x17_5AD4;
const OBJECT_C: u32 = 0x17_6E44;
const MAGIC: u32 = 0x6969_6969;
/// 6A0D4's message for a bad pointer.
pub const BAD_POINTER: u32 = 0x17_5B02;
/// 8DB21's message for an exhausted pool.
pub const POOL_EXHAUSTED: u32 = 0x17_6E70;

/// A traversal's callback: gets the object, answers (searches stop on
/// nonzero).
pub type Visit<'a> = &'a mut dyn FnMut(&mut Machine, u32) -> u32;

/// 69E9E: a pool of `size` bytes from the heap (one free block).
pub fn pool_init(m: &mut Machine, pool: u32, size: u32) -> Option<()> {
    memset_at(m, pool, 0, 4, JMEM_C, 0x3C, 4);
    let block = alloc(m, size, JMEM_C, 0x3E);
    m.w32(pool + 4, block);
    if block == 0 {
        // "Insufficent memory" (175ADBh) in the fatal error box: the game
        // ends; with [1962AA] set it would go on writing through block 0,
        // left unported
        m.fatal_box(|_| {});
        return None;
    }
    m.w32(pool + 0xC, size);
    m.w32(block + 0xC, size.wrapping_sub(0x12));
    m.w32(block + 8, 0);
    m.w32(block + 4, 0);
    m.w16(block + 0x10, 0);
    Some(())
}

/// 69F8A: `n` bytes (rounded up to even) from the first free block big
/// enough; 0 if none.
pub fn pool_alloc(m: &mut Machine, pool: u32, n: u32) -> u32 {
    let even = n.wrapping_add(1) & !1;
    let mut need = even.wrapping_add(0x12);
    let mut b = m.r32(pool + 4);
    while b != 0 && ((m.r32(b + 0xC) as i32) < need as i32 || m.r16(b + 0x10) & 1 != 0) {
        b = m.r32(b + 4);
    }
    if b == 0 {
        return 0;
    }
    let next;
    if m.r32(b + 0xC) == need {
        next = m.r32(b + 4);
        need = even.wrapping_add(0x24);
    } else {
        next = b.wrapping_add(need);
        m.w32(next + 4, m.r32(b + 4));
        m.w32(next + 8, b);
        m.w32(next + 0xC, m.r32(b + 0xC).wrapping_sub(need));
        m.w16(next + 0x10, 0);
        m.w32(next, MAGIC);
        let after = m.r32(next + 4);
        if after != 0 {
            m.w32(after + 8, next);
        }
    }
    m.w32(b + 4, next);
    m.w32(b + 0xC, need.wrapping_sub(0x12));
    m.w8(b + 0x10, m.r8(b + 0x10) | 1);
    m.w32(b, MAGIC);
    b + 0x12
}

/// 6A0A4: a pool block's data size.
pub fn pool_size(m: &Machine, p: u32) -> u32 {
    m.r32(p.wrapping_sub(6))
}

/// 6A0D4: give a block back; returns its size. A bad pointer (header not
/// 69696969h, or stray flag bits) goes to the fatal error box 50069
/// ("bad pointer", 175B02h): the game ends (None, exit code 10). With an
/// error already being reported ([1962AA] set) the box returns and the
/// block is freed anyway, as in the original. A header outside memory
/// faults in the original before any box (the guard's latch: None, no
/// exit).
pub fn pool_release(m: &mut Machine, p: u32) -> Option<u32> {
    pool_release_boxed(m, p, |m| m.unhooked_fatal = Some(BAD_POINTER))
}

/// pool_release with the bad pointer's box shown by `show` (a caller with
/// hooks: their error hook gets BAD_POINTER).
pub fn pool_release_boxed(m: &mut Machine, p: u32, show: impl FnOnce(&mut Machine)) -> Option<u32> {
    // the flag word is read only when the header matches
    let bad = m.r32(p.wrapping_sub(0x12)) != MAGIC || m.r16(p.wrapping_sub(2)) & 0xFFFE != 0;
    if m.faulted() {
        return None;
    }
    if bad && m.fatal_box(show) {
        return None;
    }
    m.w8(p - 2, m.r8(p - 2) & 0xFE);
    let size = m.r32(p - 6);
    memset_at(m, p, 0x96, size, JMEM_C, 0xB6, 4);
    let next = m.r32(p - 0xE);
    if next != 0 && m.r16(next + 0x10) & 1 == 0 {
        let grown = m.r32(p - 6).wrapping_add(m.r32(next + 0xC)).wrapping_add(0x12);
        m.w32(p - 6, grown);
        let after = m.r32(next + 4);
        m.w32(p - 0xE, after);
        if after != 0 {
            m.w32(after + 8, p - 0x12);
        }
    }
    let prev = m.r32(p - 0xA);
    if prev != 0 && m.r16(prev + 0x10) & 1 == 0 {
        let grown = m.r32(prev + 0xC).wrapping_add(m.r32(p - 6)).wrapping_add(0x12);
        m.w32(prev + 0xC, grown);
        let after = m.r32(p - 0xE);
        m.w32(prev + 4, after);
        if after != 0 {
            m.w32(after + 8, prev);
        }
    }
    Some(size)
}

/// A148C with the memory checker off (its debug print is off too).
pub(crate) fn debug_print(m: &mut Machine) -> Option<()> {
    mc_enter(m, 0xA);
    if m.r8(0x18_8ACB) != 0 || m.r8(0x18_8AC2) != 0 {
        return None;
    }
    mc_leave(m);
    Some(())
}

/// 8D8CC: start the object system: the pool (13000 or more of [1A3F94]
/// makes it 1F4000h bytes, else 138800h), the world root (kind 1, block
/// 30h, id FFFF0001h) and the quest-map root (kind 27h, id 700).
pub fn init(m: &mut Machine) -> Option<()> {
    if m.r32(POOL_SIZE) == 0 {
        let size = if (m.r32(0x1A_3F94) as i32) < 13000 { 0x13_8800 } else { 0x1F_4000 };
        m.w32(POOL_SIZE, size);
    }
    m.w32(POOL_LEFT, m.r32(POOL_SIZE));
    mc_site(m, OBJECT_C, 0x37);
    debug_print(m)?;
    pool_init(m, POOL, m.r32(POOL_SIZE))?;
    let world = new_object(m, 0, 0, 0x30)?;
    m.w32(WORLD, world);
    m.w8(world, 1);
    m.w16(world + 0x1B, 0xFFFF);
    m.w32(world + 0x1F, 0xFFFF_0001);
    m.w32(WORLD_BLOCK, world + 0x47);
    m.w32(world + 0x72, 0);
    let maps = new_object(m, 0, 0, 0)?;
    m.w32(QUEST_MAPS, maps);
    m.w8(maps, 0x27);
    m.w32(maps + 0x1F, 700);
    Some(())
}

/// 8DB21: a new object with a `size`-byte block, blank with a fresh id,
/// or a copy of `template` (header to +37h and block; links cleared),
/// linked in after `after` if given. An exhausted pool goes to the fatal
/// error box 50069 (176E70h): the game ends (None, exit code 10); with an
/// error already being reported ([1962AA] set) the box returns and the
/// original carries on with object 0.
pub fn new_object(m: &mut Machine, after: u32, template: u32, size: u32) -> Option<u32> {
    let left = m.r32(POOL_LEFT).wrapping_sub(size.wrapping_add(0x59));
    m.w32(POOL_LEFT, left);
    let p = pool_alloc(m, POOL, size.wrapping_add(0x47));
    if p == 0 && m.fatal_box_unhooked(POOL_EXHAUSTED) {
        return None;
    }
    if template == 0 {
        memset_at(m, p, 0, size.wrapping_add(0x47), OBJECT_C, 0xA9, 4);
        let id = new_id(m, 1);
        m.w32(p + 0x1F, id);
    } else {
        memcpy_at(m, p, template, 0x37, OBJECT_C, 0xA3, 4);
        memcpy_at(m, p + 0x47, template.wrapping_add(0x47), size, OBJECT_C, 0xA4, 4);
        memset_at(m, p + 0x37, 0, 0x10, OBJECT_C, 0xA5, 4);
    }
    if after != 0 {
        insert_after(m, after, p);
    }
    Some(p)
}

/// 8DC1D: return an object's storage.
pub fn free_storage(m: &mut Machine, p: u32) -> Option<()> {
    let left = m.r32(POOL_LEFT).wrapping_add(m.r32(p.wrapping_sub(6))).wrapping_add(0x12);
    m.w32(POOL_LEFT, left);
    pool_release(m, p).map(|_| ())
}

/// 8DCE3's walk to the head of its list gives up past this many links.
pub const CHAIN_STEPS: u32 = 0x10_0000;

/// 8DCE3: a new child of `parent` (put after its first child, then the
/// first child taken as the head of that list again).
pub fn create_child(m: &mut Machine, parent: u32, template: u32, size: u32) -> Option<u32> {
    let p = new_object(m, m.r32(parent + 0x3F), template, size)?;
    m.w32(p + 0x43, parent);
    let mut q = p;
    let mut steps = 0u32;
    while q != 0 {
        m.w32(parent + 0x3F, q);
        q = m.r32(q + 0x3B);
        // a list whose +3Bh links go round: the original runs on forever
        // (a hang line); the port stops here
        steps += 1;
        if steps > CHAIN_STEPS {
            m.bound_stop();
            return None;
        }
    }
    Some(p)
}

/// 8DC58: a copy of `p` (header to +37h and block) as a new child of its
/// parent.
pub fn clone(m: &mut Machine, p: u32) -> Option<u32> {
    let size = m.r32(p.wrapping_sub(6));
    let c = create_child(m, m.r32(p + 0x43), 0, size.wrapping_sub(0x47))?;
    memcpy_at(m, c, p, 0x37, OBJECT_C, 0xCB, 4);
    memcpy_at(m, c + 0x47, p + 0x47, size.wrapping_sub(0x47), OBJECT_C, 0xCC, 4);
    Some(c)
}

/// 8E005: take `p` out of its parent's children.
pub fn unlink(m: &mut Machine, p: u32) {
    let parent = m.r32(p + 0x43);
    if parent != 0 && m.r32(parent + 0x3F) == p {
        m.w32(parent + 0x3F, m.r32(p + 0x37));
    }
    let prev = m.r32(p + 0x3B);
    if prev != 0 {
        m.w32(prev + 0x37, m.r32(p + 0x37));
    }
    let next = m.r32(p + 0x37);
    if next != 0 {
        m.w32(next + 0x3B, m.r32(p + 0x3B));
    }
    m.w32(p + 0x37, 0);
    m.w32(p + 0x3B, 0);
    m.w32(p + 0x43, 0);
}

/// 8E09A: put `b` after `a` among a's siblings.
pub fn insert_after(m: &mut Machine, a: u32, b: u32) {
    let next = m.r32(a + 0x37);
    m.w32(b + 0x37, next);
    if next != 0 {
        m.w32(next + 0x3B, b);
    }
    m.w32(a + 0x37, b);
    m.w32(b + 0x3B, a);
    m.w32(b + 0x43, m.r32(a + 0x43));
}

/// 8E152: swap `a` and `b` among their siblings (next +37h, previous
/// +3Bh): neighbours relinked around each other, or, apart, their places
/// exchanged; the parent's first child follows whichever is now first.
pub fn swap(m: &mut Machine, a: u32, b: u32) {
    let (first, second);
    if m.r32(a + 0x37) == b || m.r32(b + 0x37) == a {
        (first, second) = if m.r32(b + 0x37) == a { (b, a) } else { (a, b) };
        let prev = m.r32(first + 0x3B);
        if prev != 0 {
            m.w32(prev + 0x37, second);
        }
        let next = m.r32(second + 0x37);
        if next != 0 {
            m.w32(next + 0x3B, first);
        }
        m.w32(second + 0x3B, m.r32(first + 0x3B));
        m.w32(first + 0x37, m.r32(second + 0x37));
        m.w32(first + 0x3B, second);
        m.w32(second + 0x37, first);
    } else {
        (first, second) = (a, b);
        let (next, prev) = (m.r32(b + 0x37), m.r32(b + 0x3B));
        let ap = m.r32(a + 0x3B);
        if ap != 0 {
            m.w32(ap + 0x37, b);
        }
        m.w32(b + 0x37, m.r32(a + 0x37));
        m.w32(b + 0x3B, m.r32(a + 0x3B));
        let bn = m.r32(b + 0x37);
        if bn != 0 {
            m.w32(bn + 0x3B, b);
        }
        let bp = m.r32(b + 0x3B);
        if bp != 0 {
            m.w32(bp + 0x37, a);
        }
        m.w32(a + 0x37, next);
        m.w32(a + 0x3B, prev);
        if next != 0 {
            m.w32(next + 0x3B, a);
        }
    }
    for p in [first, second] {
        let parent = m.r32(p + 0x43);
        if m.r32(p + 0x3B) == 0 && parent != 0 {
            m.w32(parent + 0x3F, p);
        }
    }
}

/// 8E0F5: make `child` a child of `parent` (first, or after the first).
pub fn add_child(m: &mut Machine, parent: u32, child: u32) {
    if m.r32(parent + 0x3F) == 0 {
        m.w32(parent + 0x3F, child);
        m.w32(child + 0x43, parent);
        m.w32(child + 0x3B, 0);
        m.w32(child + 0x37, 0);
    } else {
        insert_after(m, m.r32(parent + 0x3F), child);
    }
}

/// 8DD46: move `p` under `parent`; returns p.
pub fn move_to(m: &mut Machine, parent: u32, p: u32) -> u32 {
    unlink(m, p);
    add_child(m, parent, p);
    p
}

/// 8D9DB: delete `p` alone (its partner forgets it; its children are not
/// touched - they keep pointing at it, as in the original).
pub fn delete(m: &mut Machine, p: u32) -> Option<()> {
    if m.fix(&crate::fixes::HELD_SPELL_LEFT) && p != 0 {
        use crate::spellbook::{HELD_AIMED, HELD_TOUCH};
        for held in [HELD_AIMED, HELD_TOUCH] {
            if m.r32(held) == p {
                m.w32(held, 0);
            }
        }
    }
    let partner = m.r32(p + 0x33);
    if partner != 0 {
        m.w32(partner + 0x33, 0);
    }
    unlink(m, p);
    free_storage(m, p)
}

/// 8DA1C: delete everything below `p`.
pub fn delete_children(m: &mut Machine, p: u32) -> Option<()> {
    if p != 0 {
        let mut failed = false;
        let first = m.r32(p + 0x3F);
        post_order(m, first, &mut |m, o| {
            if delete(m, o).is_none() {
                failed = true;
            }
            0
        });
        if failed {
            return None;
        }
    }
    Some(())
}

/// 8DA4D: delete `p` alone; returns its next sibling (0 for no object).
pub fn delete_one(m: &mut Machine, p: u32) -> Option<u32> {
    if p == 0 {
        return Some(0);
    }
    let next = m.r32(p + 0x37);
    delete(m, p)?;
    Some(next)
}

/// 8DA91: delete `p` and everything below it; returns its next sibling.
pub fn delete_tree(m: &mut Machine, p: u32) -> Option<u32> {
    let next = m.r32(p.wrapping_add(0x37)); // read before the null check
    if p == 0 {
        return Some(0);
    }
    delete_children(m, p)?;
    delete_one(m, p)?;
    Some(next)
}

/// 8DADD: take `p` out of the tree; returns its old parent.
pub fn detach(m: &mut Machine, p: u32) -> u32 {
    let parent = m.r32(p.wrapping_add(0x43));
    if p == 0 {
        return 0;
    }
    unlink(m, p);
    parent
}

/// How deep the tree walks below recurse before they count as the
/// original's stack running out. A tree whose child links form a cycle
/// makes 8E3F7 and its kin recurse until the stack overwrites code (the
/// original faults); real trees are a few levels deep. Past this depth
/// the walk stops as a fault (an access past MEM_TOP: None inside a
/// guard) and visits nothing more.
pub const WALK_DEPTH: u32 = 4096;

/// The fault a walk past WALK_DEPTH stands for.
fn too_deep(m: &mut Machine, depth: u32) -> bool {
    if depth > WALK_DEPTH {
        m.r8(crate::machine::MEM_TOP);
    }
    m.faulted()
}

/// 8E3F7 (and its twin 8E3A7): `p` and its siblings, each after its
/// children; the next sibling is taken before the visit.
pub fn post_order(m: &mut Machine, p: u32, f: Visit) {
    post_order_at(m, p, f, 0)
}

fn post_order_at(m: &mut Machine, p: u32, f: Visit, depth: u32) {
    if too_deep(m, depth) {
        return;
    }
    let mut o = p;
    while o != 0 && !m.faulted() {
        let next = m.r32(o + 0x37);
        let child = m.r32(o + 0x3F);
        if child != 0 {
            post_order_at(m, child, f, depth + 1);
        }
        f(m, o);
        o = next;
    }
}

/// 8E357: each before its children; next sibling taken before the visit.
pub fn pre_order(m: &mut Machine, p: u32, f: Visit) {
    pre_order_at(m, p, f, 0)
}

fn pre_order_at(m: &mut Machine, p: u32, f: Visit, depth: u32) {
    if too_deep(m, depth) {
        return;
    }
    let mut o = p;
    while o != 0 && !m.faulted() {
        let next = m.r32(o + 0x37);
        f(m, o);
        let child = m.r32(o + 0x3F);
        if child != 0 {
            pre_order_at(m, child, f, depth + 1);
        }
        o = next;
    }
}

/// 8E447: post-order, not descending into kind-4 objects.
pub fn post_order_skip4(m: &mut Machine, p: u32, f: Visit) {
    post_order_skip4_at(m, p, f, 0)
}

fn post_order_skip4_at(m: &mut Machine, p: u32, f: Visit, depth: u32) {
    if too_deep(m, depth) {
        return;
    }
    let mut o = p;
    while o != 0 && !m.faulted() {
        let next = m.r32(o + 0x37);
        let child = m.r32(o + 0x3F);
        if child != 0 && m.r8(o) != 4 {
            post_order_skip4_at(m, child, f, depth + 1);
        }
        f(m, o);
        o = next;
    }
}

/// 8E4A8: pre-order, not descending where flags +15h bit 0 is set; the
/// next sibling is read after the visit.
pub fn pre_order_open(m: &mut Machine, p: u32, f: Visit) {
    pre_order_open_at(m, p, f, 0)
}

fn pre_order_open_at(m: &mut Machine, p: u32, f: Visit, depth: u32) {
    if too_deep(m, depth) {
        return;
    }
    let mut o = p;
    while o != 0 && !m.faulted() {
        f(m, o);
        let child = m.r32(o + 0x3F);
        if child != 0 && m.r16(o + 0x15) & 1 == 0 {
            pre_order_open_at(m, child, f, depth + 1);
        }
        o = m.r32(o + 0x37);
    }
}

/// 8E509: pre-order, descending only where the visit answered 0.
pub fn pre_order_until(m: &mut Machine, p: u32, f: Visit) {
    let mut o = p;
    while o != 0 {
        let next = m.r32(o + 0x37);
        if f(m, o) == 0 {
            let child = m.r32(o + 0x3F);
            if child != 0 {
                pre_order_until(m, child, f);
            }
        }
        o = next;
    }
}

/// 8E55F: pre-order search: 1 as soon as a visit answers nonzero.
pub fn search(m: &mut Machine, p: u32, f: Visit) -> u32 {
    search_at(m, p, f, 0)
}

/// `search` at nesting `depth`: a tree whose child links go round nests
/// without end (the original spins until its budget or stack runs out);
/// past WALK_DEPTH the port stops as the other walks do.
fn search_at(m: &mut Machine, p: u32, f: Visit, depth: u32) -> u32 {
    if too_deep(m, depth) {
        return 0;
    }
    let mut o = p;
    while o != 0 {
        if f(m, o) != 0 {
            return 1;
        }
        if search_at(m, m.r32(o + 0x3F), f, depth + 1) != 0 {
            return 1;
        }
        if m.faulted() {
            return 0;
        }
        o = m.r32(o + 0x37);
    }
    0
}

/// 8E5C4: the search, not descending where flags +15h bit 0 is set at the
/// top level (below that it is the plain search 8E55F).
pub fn search_open(m: &mut Machine, p: u32, f: Visit) -> u32 {
    let mut o = p;
    while o != 0 {
        if f(m, o) != 0 {
            return 1;
        }
        let child = m.r32(o + 0x3F);
        if child != 0 && m.r16(o + 0x15) & 1 == 0 && search(m, child, f) != 0 {
            return 1;
        }
        o = m.r32(o + 0x37);
    }
    0
}

const FOUND: u32 = 0x1A_9B14;
const WANTED: u32 = 0x1A_9B18;

/// 8E925: the object with id `id` searched from `root` (pre-order, first
/// found); with root 0, in the whole world tree then the quest maps
/// (post-order: the last one found).
pub fn find_by_id(m: &mut Machine, root: u32, id: u32) -> u32 {
    m.w32(FOUND, 0);
    m.w32(WANTED, id);
    // 8E8E9: note the object if its id matches; answer what is noted
    let mut visit = |m: &mut Machine, o: u32| {
        if m.r32(o + 0x1F) == m.r32(WANTED) {
            m.w32(FOUND, o);
        }
        m.r32(FOUND)
    };
    let found = if root == 0 {
        post_order(m, m.r32(WORLD), &mut visit);
        m.w32(0x19_9770, m.r32(FOUND));
        if m.r32(FOUND) == 0 {
            post_order(m, m.r32(QUEST_MAPS), &mut visit);
            m.w32(0x19_9770, m.r32(FOUND));
        }
        m.r32(FOUND)
    } else {
        search(m, root, &mut visit);
        m.r32(FOUND)
    };
    m.w32(FOUND, found);
    found
}

/// 8EB88: a fresh id `kind << 16 | serial`, the serial counting from
/// 10000 (wrapping past 62999 only when asked), not in use in the world
/// or the quest maps.
pub fn new_id(m: &mut Machine, kind: u32) -> u32 {
    if m.r32(SERIAL) as i32 > 62999 {
        m.w32(SERIAL, 10000);
    }
    loop {
        let id = loop {
            let s = m.r32(SERIAL);
            m.w32(SERIAL, s.wrapping_add(1));
            let id = (kind << 16).wrapping_add(s);
            let world = m.r32(WORLD);
            if find_by_id(m, world, id) == 0 {
                break id;
            }
        };
        let maps = m.r32(QUEST_MAPS);
        if find_by_id(m, maps, id) == 0 {
            return id;
        }
    }
}

/// 8E828: a new object of `kind` (child of `parent`, or loose), words +1Bh
/// and +13h set, numbered from the world root's id and the counter at
/// world block +25h. The id C36B0042h is copied to 1A9B44 for watching.
pub fn make_object(m: &mut Machine, parent: u32, kind: u8, size: u32, w1b: u16, w13: u16) -> Option<u32> {
    let o = if parent == 0 { new_object(m, 0, 0, size)? } else { create_child(m, parent, 0, size)? };
    m.w8(o, kind);
    m.w16(o + 0x1B, w1b);
    m.w16(o + 0x13, w13);
    let block = m.r32(WORLD_BLOCK);
    let n = m.r16(block + 0x25);
    m.w16(block + 0x25, n.wrapping_add(1));
    let id = m.r32(m.r32(WORLD) + 0x1F).wrapping_add(n as u32);
    m.w32(o + 0x1F, id);
    if id == 0xC36B_0042 {
        memcpy_at(m, 0x1A_9B44, o, 0x47, OBJECT_C, 0x27A, 4);
        m.w32(0x1A_9B0C, o);
    }
    Some(o)
}

/// 8E767: the first object of `kind` (pre-order) from `p`; 0 if none.
pub fn find_kind(m: &mut Machine, p: u32, kind: u16) -> u32 {
    m.w32(0x19_5AF4, 0);
    m.w16(0x1A_9B42, kind);
    // 8E721
    search(m, p, &mut |m, o| {
        let hit = m.r8(o) as u16 == m.r16(0x1A_9B42);
        if hit {
            m.w32(0x19_5AF4, o);
        }
        hit as u32
    });
    m.r32(0x19_5AF4)
}

/// 8E7E0: how many objects of `kind` from `p` (all levels; a 16-bit count).
pub fn count_kind(m: &mut Machine, p: u32, kind: u16) -> u32 {
    m.w16(0x1A_9B3C, 0);
    m.w16(0x1A_9B42, kind);
    // 8E7AE
    post_order(m, p, &mut |m, o| {
        if m.r8(o) as u16 == m.r16(0x1A_9B42) {
            m.w16(0x1A_9B3C, m.r16(0x1A_9B3C).wrapping_add(1));
        }
        0
    });
    m.r16(0x1A_9B3C) as i16 as i32 as u32
}

/// 8E6C5: the item (kind 2) whose words +67h/+69h are `a`/`b`, from `p`
/// (the last one met, post-order; b = FFFFh never matches); 0 if none.
pub fn find_item(m: &mut Machine, p: u32, a: u16, b: u16) -> u32 {
    m.w16(0x1A_9B40, a);
    m.w16(0x1A_9B42, b);
    // 8E649
    post_order(m, p, &mut |m, o| {
        let want_b = m.r16(0x1A_9B42);
        if want_b != 0xFFFF
            && m.r8(o) == 2
            && m.r16(o + 0x67) as i32 == m.r16(0x1A_9B40) as i16 as i32
            && m.r16(o + 0x69) as i32 == want_b as i16 as i32
        {
            m.w16(0x1A_9B42, 0xFFFF);
            m.w32(0x19_5AF4, o);
        }
        0
    });
    if m.r16(0x1A_9B42) == 0xFFFF { m.r32(0x19_5AF4) } else { 0 }
}

/// 8EE02: the first object from `p` (pre-order search 8E55F) whose byte
/// +26h is `quest`, or 0. The byte is compared sign-extended against the
/// object's zero-extended one (8EDB8), so a quest from 80h never matches.
pub fn find_quest_object(m: &mut Machine, p: u32, quest: u8) -> u32 {
    m.w8(0x19_0CE4, quest);
    m.w32(0x19_5AF4, 0);
    search(m, p, &mut |m, o| {
        if m.r8(o + 0x26) as i32 == m.r8(0x19_0CE4) as i8 as i32 {
            m.w32(0x19_5AF4, o);
            o
        } else {
            0
        }
    });
    m.r32(0x19_5AF4)
}

/// 8ED15: the storage of `p` and everything below it and after it
/// (post-order over the pool blocks' sizes at -6), kept at [190BE4].
pub fn total_size(m: &mut Machine, p: u32) -> u32 {
    m.w32(0x19_0BE4, 0);
    post_order(m, p, &mut |m, o| {
        let n = m.r32(0x19_0BE4).wrapping_add(m.r32(o.wrapping_sub(6)));
        m.w32(0x19_0BE4, n);
        0
    });
    m.r32(0x19_0BE4)
}
