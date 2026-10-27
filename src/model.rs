//! objlib.c's model cache: the 3D models (ARCH3D.BSA records) kept in a
//! jmem pool and found through a binary search tree, with two eviction
//! passes when the pool or the node table runs out; and the game's own
//! preparation of a loaded model (14518: its planes' textures remapped for
//! the region's climate and the area's kind).
//!
//! The tree's nodes are a table of 200h records of 14h bytes at 1A5C2C
//! (+0 left, +4 right, +8 last use - the frame counter [1959AC] - +0Ch the
//! model id, +10h the model's data in the pool); node 0 is the root, its id
//! 50000 set by `init`. A node is free when its id and both links are 0.
//! [1A942C] counts the pool's free bytes as the cache sees them; [1A949D]
//! counts the full evictions.
//!
//! XnGine's preparation of a loaded model (13FE15) is xnmodel.rs's; its
//! exits' shut-downs come back through `ModelHooks` (xnmodel::PrepHooks).
//!
//! Kept bugs:
//! - the age pass's walk (85714) is called on the root with no parent, so
//!   its "invalid tree" test compares the dwords at addresses 0 and 4;
//! - 85407's free-node search tests a 201st node (past the table) before
//!   it gives up;
//! - a model that fails to load leaves its node holding the id with no
//!   data (a later lookup of that id answers 0 for good);
//! - 85407 "restores" the random seed with what `rand()` returned (15
//!   bits), not with the seed: loading a model reseeds the game's stream;
//! - the dungeon remap's 4Ah case multiplies with the high half of an
//!   earlier quotient left in EAX (always 0 for the values a model holds).

use crate::archive::{self, ArchiveHooks};
use crate::cstring::memset_at;
use crate::heap;
use crate::machine::{Machine, MEM_TOP};
use crate::object::{self, pool_alloc, pool_init, pool_release_boxed, BAD_POINTER};
use crate::printf::sprintf_args;
use crate::random;
use crate::xnmodel::{self, PrepHooks};

/// The jmem pool's record (69E9E's).
pub const POOL: u32 = 0x1A_944C;
/// The pool's free bytes as the cache counts them.
pub const FREE: u32 = 0x1A_942C;
/// The root's address (always NODES).
pub const ROOT: u32 = 0x1A_9430;
/// The node table: 200h records of 14h bytes.
pub const NODES: u32 = 0x1A_5C2C;
/// The ARCH3D.BSA archive's handle.
pub const ARCHIVE: u32 = 0x1A_9444;
/// Full evictions so far (a byte).
pub const EVICTIONS: u32 = 0x1A_949D;
/// The frame counter: a node's last use.
pub const TICK: u32 = 0x19_59AC;
/// The release walk's target (8600F).
pub const TARGET: u32 = 0x19_0DE4;
/// The world's root object (the release walk starts there).
pub const WORLD: u32 = 0x19_5AC4;
/// 12FCE's name argument (unused for an id archive).
const DIR_NAME: u32 = 0x19_03A4;
/// objlib.c, for the checker's notes.
const OBJLIB_C: u32 = 0x17_6C20;
/// jmem.c.
const JMEM_C: u32 = 0x17_5AD4;
const FREED: u32 = 0x9797_9797;
const MSG_NO_MEMORY: u32 = 0x17_6C29;
const MSG_READ: u32 = 0x17_6C4F;
const MSG_BNODE: u32 = 0x17_6C6B;
const MSG_TREE: u32 = 0x17_6C80;
/// The work buffer the read error is printed into.
const MESSAGE: u32 = 0x19_5C44;
/// Nodes in the table.
pub const COUNT: u32 = 0x200;
const NODE: u32 = 0x14;

/// The recursion the port allows the tree walks (85714, 8579F) before it
/// counts as the original's stack running out: a fault, as object.rs's
/// walks. A real tree is at most COUNT deep.
pub const WALK_DEPTH: u32 = 4096;

/// What the cache reaches that isn't ported: the fatal box (through
/// ArchiveHooks::error, as the archive's own) and the shut-downs and DOS
/// message of XnGine's preparation's exits.
pub trait ModelHooks: ArchiveHooks + PrepHooks {}

impl<T: ArchiveHooks + PrepHooks> ModelHooks for T {}

fn node(i: u32) -> u32 {
    NODES.wrapping_add(i.wrapping_mul(NODE))
}

/// 50069 with `msg`; true when the game ends (or the run already stopped).
fn fatal(m: &mut Machine, hooks: &mut impl ArchiveHooks, msg: u32) -> bool {
    m.fatal_box(|m| hooks.error(m, msg))
}

fn too_deep(m: &mut Machine, depth: u32) -> bool {
    if depth > WALK_DEPTH {
        m.r8(MEM_TOP);
    }
    m.faulted()
}

/// 850EF: the pool of `size` bytes and an empty tree (the root's id 50000).
pub fn init(m: &mut Machine, size: u32) -> Option<()> {
    pool_init(m, POOL, size)?;
    m.w32(FREE, size);
    m.w32(ROOT, NODES);
    m.w32(NODES + 0xC, 50000);
    m.w32(NODES + 8, 0);
    Some(())
}

/// 85141 (69F39): the pool's block back to the heap, once.
pub fn done(m: &mut Machine) {
    let b = m.r32(POOL + 4);
    if b != 0 && b != FREED {
        heap::release(m, b, JMEM_C, 0x54);
        m.w32(POOL + 4, FREED);
    }
}

/// 85163: model `id`'s data, loading it on a miss (0 when it can't be
/// loaded); the node's last use is refreshed.
pub fn lookup(m: &mut Machine, hooks: &mut impl ModelHooks, id: u32) -> Option<u32> {
    let mut p = m.r32(ROOT);
    loop {
        if m.faulted() {
            return None;
        }
        if id == m.r32(p + 0xC) {
            m.w32(p + 8, m.r32(TICK));
            return Some(m.r32(p + 0x10));
        }
        let link = if id < m.r32(p + 0xC) { p } else { p.wrapping_add(4) };
        if m.r32(link) == 0 {
            let n = node_new(m, hooks, id)?;
            m.w32(link, n);
            let n = m.r32(link);
            if n == 0 {
                return Some(0);
            }
            m.w32(n + 8, m.r32(TICK));
            return Some(m.r32(n + 0x10));
        }
        p = m.r32(link);
        if m.count_bound(0x8_5163, COUNT * 0x80) {
            return None;
        }
    }
}

/// 8523E: the model of area kind `a`, number `b`, variant `c` (id
/// c << 17 + a * 100 + b); kind 4's 2Eh and 2Fh are both [196280]'s.
pub fn lookup_parts(m: &mut Machine, hooks: &mut impl ModelHooks, a: u32, b: u32, c: u32) -> Option<u32> {
    let mut b = b;
    if a == 4 && (b == 0x2E || b == 0x2F) {
        b = if m.r8(0x19_6280) != 0 { 0x2E } else { 0x2F };
    }
    lookup(m, hooks, (c << 17).wrapping_add(a.wrapping_mul(100).wrapping_add(b)))
}

/// The first free node (both links and the id 0) from 0, testing one past
/// the table before giving up: COUNT when none is free.
fn find_free(m: &Machine) -> u32 {
    let mut i = 0u32;
    loop {
        let n = node(i);
        let free = m.r32(n + 0xC) == 0 && m.r32(n) == 0 && m.r32(n + 4) == 0;
        if free || i > COUNT - 1 {
            return i;
        }
        i += 1;
    }
}

/// 85407: a new node for `id`, its model loaded and prepared; the node's
/// address, or 0 when the model couldn't be loaded. No free node: the age
/// pass, then the full eviction, then the fatal box ("Unable to add
/// BNODE").
pub fn node_new(m: &mut Machine, hooks: &mut impl ModelHooks, id: u32) -> Option<u32> {
    let mut i = find_free(m);
    if i == COUNT {
        pass_age(m, hooks, m.r32(ROOT))?;
        i = find_free(m);
        if i == COUNT {
            pass_all(m, hooks, m.r32(ROOT))?;
            i = find_free(m);
            if i == COUNT && fatal(m, hooks, MSG_BNODE) {
                return None;
            }
        }
    }
    let n = node(i);
    m.w32(n + 0xC, id);
    m.w32(n + 8, m.r32(TICK));
    m.w32(n + 4, 0);
    m.w32(n, m.r32(n + 4));
    if load(m, hooks, i, id)? == 0 {
        return Some(0);
    }
    let data = m.r32(n + 0x10);
    xnmodel::prepare(m, hooks, data)?;
    let saved = random::rand(m);
    random::srand(m, m.r32(data.wrapping_add(0xC)));
    textures(m, data)?;
    random::srand(m, saved);
    Some(n)
}

/// 852A6: read model `id` (its low 17 bits name the ARCH3D record) into
/// node `slot`'s data; the data, or 0 when there was no room even after
/// the full eviction (first time), or None when the game ended.
pub fn load(m: &mut Machine, hooks: &mut impl ModelHooks, slot: u32, id: u32) -> Option<u32> {
    let h = m.r32(ARCHIVE);
    let rec = archive::find(m, hooks, h, DIR_NAME, id & 0x1_FFFF)?;
    let size = archive::size(m, h, rec);
    let at = node(slot) + 0x10;
    let d = pool_alloc(m, POOL, size);
    m.w32(at, d);
    if m.r32(at) == 0 {
        let first = m.r8(EVICTIONS) == 0;
        pass_age(m, hooks, m.r32(ROOT))?;
        let d = pool_alloc(m, POOL, size);
        m.w32(at, d);
        if m.r32(at) == 0 {
            if first {
                pass_all(m, hooks, m.r32(ROOT))?;
                return Some(0);
            }
            if fatal(m, hooks, MSG_NO_MEMORY) {
                return None;
            }
        }
    }
    if archive::load(m, h, rec, m.r32(at)) == 0 {
        heap::mc_site(m, OBJLIB_C, 0x450);
        sprintf_args(m, m.r32(MESSAGE), MSG_READ, &[rec])?;
        if fatal(m, hooks, m.r32(MESSAGE)) {
            return None;
        }
    }
    m.w32(FREE, m.r32(FREE).wrapping_sub(size.wrapping_add(1) & !1));
    Some(m.r32(at))
}

/// 85612: the age pass while the pool is short (its free count under
/// 32000h): the nodes unused for 200 frames released, then 100, 50 ... 3.
pub fn pass_age(m: &mut Machine, hooks: &mut impl ModelHooks, root: u32) -> Option<()> {
    let mut age: i32 = 200;
    if m.r32(FREE) as i32 > 0x3_2000 {
        return Some(());
    }
    while age > 2 && (m.r32(FREE) as i32) < 0x3_2000 {
        walk(m, hooks, 0, age as u32, root, 0)?;
        age >>= 1;
    }
    Some(())
}

/// 85714: post-order over `node`'s subtree, releasing the nodes unused for
/// at least `age` frames; then a parent whose two links are equal and set
/// is the fatal "Invalid tree data" (the root's parent is 0: low memory).
fn walk(m: &mut Machine, hooks: &mut impl ModelHooks, parent: u32, age: u32, n: u32, depth: u32) -> Option<()> {
    if too_deep(m, depth) {
        return None;
    }
    if m.r32(n) != 0 {
        walk(m, hooks, n, age, m.r32(n), depth + 1)?;
    }
    if m.r32(n.wrapping_add(4)) != 0 {
        walk(m, hooks, n, age, m.r32(n.wrapping_add(4)), depth + 1)?;
    }
    if m.r32(TICK).wrapping_sub(m.r32(n.wrapping_add(8))) >= age {
        remove(m, hooks, parent, n, depth)?;
    }
    let left = m.r32(parent);
    if left == m.r32(parent.wrapping_add(4)) && left != 0 && fatal(m, hooks, MSG_TREE) {
        return None;
    }
    if m.faulted() {
        return None;
    }
    Some(())
}

/// The node's model given back: the world's references cleared (8600F),
/// the block released, the free count raised.
fn release(m: &mut Machine, hooks: &mut impl ArchiveHooks, n: u32) -> Option<()> {
    let data = m.r32(n.wrapping_add(0x10));
    release_refs(m, data)?;
    let size = give_back(m, hooks, data)?;
    m.w32(FREE, m.r32(FREE).wrapping_add(size));
    m.w32(n.wrapping_add(0x10), 0);
    m.w32(n.wrapping_add(0xC), 0);
    Some(())
}

/// 6A0D4 with its bad-pointer box through the hooks.
fn give_back(m: &mut Machine, hooks: &mut impl ArchiveHooks, data: u32) -> Option<u32> {
    pool_release_boxed(m, data, |m| hooks.error(m, BAD_POINTER))
}

/// 8579F: take `n` out of the tree under `parent` (none: nothing). A node
/// with two children takes its successor's model, last use and id, and
/// the successor is removed instead.
pub fn remove(m: &mut Machine, hooks: &mut impl ArchiveHooks, parent: u32, n: u32, depth: u32) -> Option<()> {
    if too_deep(m, depth) {
        return None;
    }
    if parent == 0 {
        return Some(());
    }
    let left = m.r32(n);
    let right = m.r32(n.wrapping_add(4));
    if left == 0 || right == 0 {
        let child = if left == 0 { right } else { left };
        if m.r32(parent.wrapping_add(4)) == n {
            m.w32(parent.wrapping_add(4), child);
        } else {
            m.w32(parent, child);
        }
        return release(m, hooks, n);
    }
    let mut up = n;
    let mut s = right;
    while m.r32(s) != 0 {
        up = s;
        s = m.r32(s);
        if m.count_bound(0x8_579F, COUNT * 0x80) {
            return None;
        }
    }
    let data = m.r32(n.wrapping_add(0x10));
    m.w32(n.wrapping_add(0x10), m.r32(s.wrapping_add(0x10)));
    m.w32(n.wrapping_add(8), m.r32(s.wrapping_add(8)));
    m.w32(n.wrapping_add(0xC), m.r32(s.wrapping_add(0xC)));
    m.w32(s.wrapping_add(0x10), data);
    remove(m, hooks, up, s, depth + 1)
}

/// 85666: every model given back (nodes 1..1FF with an id and data), the
/// root's links cleared and the rest of the table zeroed; counts a full
/// eviction.
pub fn pass_all(m: &mut Machine, hooks: &mut impl ModelHooks, root: u32) -> Option<()> {
    m.w8(EVICTIONS, m.r8(EVICTIONS).wrapping_add(1));
    for k in 1..COUNT {
        let n = node(k);
        if m.r32(n + 0xC) != 0 && m.r32(n + 0x10) != 0 {
            let data = m.r32(n + 0x10);
            release_refs(m, data)?;
            let size = give_back(m, hooks, data)?;
            m.w32(FREE, m.r32(FREE).wrapping_add(size));
        }
    }
    m.w32(root, 0);
    m.w32(root.wrapping_add(4), m.r32(root));
    memset_at(m, NODES + NODE, 0, 0x27EC, OBJLIB_C, 0x4A5, 4);
    if m.faulted() {
        return None;
    }
    Some(())
}

/// 8600F: every world object pointing at model `data` lets go of it (the
/// world walked post-order, 85EF8 on each).
pub fn release_refs(m: &mut Machine, data: u32) -> Option<()> {
    m.w32(TARGET, data);
    object::post_order(m, m.r32(WORLD), &mut |m, o| {
        let_go(m, o);
        0
    });
    if m.faulted() {
        return None;
    }
    Some(())
}

/// 85EF8: object `o` drops the model at [190DE4]: kinds 6 and 20h hold it
/// at +47h; a 2Bh's records (+4Ch, +47h of them, 42h bytes) and a 38h's
/// (inline at +47h, +1Bh of them) at their +4.
fn let_go(m: &mut Machine, o: u32) {
    let target = m.r32(TARGET);
    let kind = m.r8(o);
    match kind {
        6 | 0x20 => {
            if m.r32(o.wrapping_add(0x47)) == target {
                m.w32(o.wrapping_add(0x47), 0);
            }
        }
        0x2B => {
            let mut r = m.r32(o.wrapping_add(0x4C));
            let mut i = 0;
            while (m.r8(o.wrapping_add(0x47)) as i32) > i {
                if m.r32(r.wrapping_add(4)) == target {
                    m.w32(r.wrapping_add(4), 0);
                }
                r = r.wrapping_add(0x42);
                i += 1;
            }
        }
        0x38 => {
            let mut r = o.wrapping_add(0x47);
            let mut i = 0;
            while (m.r16(o.wrapping_add(0x1B)) as i32) > i {
                if m.r32(r.wrapping_add(4)) == target {
                    m.w32(r.wrapping_add(4), 0);
                }
                r = r.wrapping_add(0x42);
                i += 1;
            }
        }
        _ => {}
    }
}

/// 1FFF1: the climate's byte for the region ([179D74] by [19627B]).
pub fn climate(m: &Machine) -> u8 {
    m.r8(0x17_9D74 + m.r8(0x19_627B) as u32)
}

/// 14518: each plane's texture (its word at +2: file << 7 | picture) remapped
/// for the climate and the area (145CD); the planes are walked from the
/// data's +3Ch, each 8 + 8 * its point count bytes.
pub fn textures(m: &mut Machine, data: u32) -> Option<()> {
    let c = climate(m);
    m.w8(0x19_0CE5, c);
    m.w8(0x19_0CE4, m.r8(0x17_CA0A_u32.wrapping_add(m.r32(0x1A_94C8))));
    let mut p = data.wrapping_add(m.r32(data.wrapping_add(0x3C)));
    let mut i: i32 = 0;
    while i < m.r32(data.wrapping_add(8)) as i32 {
        let w = m.r16(p.wrapping_add(2)) as u32;
        let v = remap(m, (w >> 7) as i32, (w & 0x7F) as i32);
        m.w16(p.wrapping_add(2), ((w & 0x7F) | (v as u32).wrapping_shl(7)) as u16);
        p = p.wrapping_add((m.r8(p) as u32) * 8 + 8);
        i += 1;
        if m.faulted() {
            return None;
        }
    }
    Some(())
}

/// CE45E: the address of the first word equal to `w` among `n` at `table`
/// (0: none).
fn search(m: &Machine, table: u32, w: u16, n: u32) -> u32 {
    let mut a = table;
    let mut n = n;
    loop {
        if m.r16(a) == w {
            return a;
        }
        a = a.wrapping_add(2);
        n = n.wrapping_sub(1);
        if n == 0 {
            return 0;
        }
    }
}

/// 145CD: a texture file number `a` (picture `k`) for the area: in towns
/// (kind 1) and the wilderness (2) the files on their lists take the
/// climate's hundreds (towns: +1 under weather 5), file 4Ah (the doors)
/// keeping its own for pictures 3 on; in dungeons (3) some files are
/// swapped by a table and 4Ah, A8h take the climate's.
pub fn remap(m: &Machine, a: i32, k: i32) -> i32 {
    let rem = a.wrapping_rem(100);
    let quot = a.wrapping_div(100);
    let base = (m.r8(0x19_0CE4) as i8 as i32).wrapping_mul(100);
    let kind = m.r8(0x17_89FA);
    if kind < 2 {
        if kind != 1 {
            return a;
        }
        if search(m, 0x17_9970, rem as i16 as u16, 15) == 0 {
            return a;
        }
        if rem == 0x4A && k > 2 {
            return a;
        }
        let mut v = rem.wrapping_add(base);
        let weather = m.r8(0x19_5E2A_u32.wrapping_add(m.r8(0x19_0CE5) as i8 as i32 as u32));
        if weather == 5 && rem != 0x4A {
            v = v.wrapping_add(1);
        }
        return v;
    }
    if kind == 2 {
        if search(m, 0x17_998E, rem as i16 as u16, 15) == 0 {
            return a;
        }
        if rem == 0x4A && k > 2 {
            return a;
        }
        return a.wrapping_rem(100).wrapping_add(base);
    }
    if kind != 3 {
        return a;
    }
    if rem == 0x4A && k > 2 {
        return a;
    }
    if rem == 0x4A {
        // EAX keeps the quotient's high half under `movsx ax`
        let ax = ((quot as u32) & 0xFFFF_0000) | (m.r8(0x19_0CE4) as i8 as i16 as u16 as u32);
        return rem.wrapping_add(ax.wrapping_mul(100) as i32);
    }
    let f = search(m, 0x17_995C, a as i16 as u16, 5);
    if f != 0 {
        let i = (f.wrapping_sub(0x17_995C) as i32 >> 1) as u32;
        return m.r16(0x17_9966_u32.wrapping_add(i.wrapping_mul(2))) as i16 as i32;
    }
    if a == 0xA8 {
        return base.wrapping_add(0x44);
    }
    a
}
