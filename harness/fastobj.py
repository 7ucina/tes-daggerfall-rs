"""Native stand-ins for two object-system leaves whose cost grows with the
world: jmem's first-fit pool allocator 69F8A (walks every block, used or
free) and object.c's find-by-id 8E925 (walks the whole tree; 8EB88 calls
it for every new object's id). Building a big town or a dungeon makes
thousands of objects, so emulating them is quadratic: a large town's
86B0B took ~250M emulated instructions, most of them in these two.

    import fastobj
    fastobj.install(e)       # after the session is booted

Each is the exact algorithm of src/object.rs's pool_alloc / find_by_id
(the ported routines the object tests check against the original), done
in C on the guest memory (emu.py maps it from a host buffer), with the
same writes in the same order. When anything is unusual - a pointer
outside the DPMI arena, a tree deeper than WALK_DEPTH, a walk longer than
VISITS (a cycle) - the stand-in writes nothing and lets the emulated
routine run (PASS), so faults and endless walks happen exactly as before.

What differs: these routines no longer count against call()'s instruction
budget (a case that used to stop as a hang can finish), and they leave the
emulated stack below ESP untouched where the originals leave their locals
and return addresses. Results and every digested byte are the same; a
generator that captures stale stack (gen_frame's `staler` stubs read what
earlier calls left at ESP-30h) gets different values. So install only
where the vectors were made with them (gen_arrive, gen_arriveblocks,
gen_townblock, gen_dungeonblock). Measured (load ~6): gen_townblock
54 s -> 22 s, gen_dungeonblock 42 s -> 23 s, all byte-identical; a large
town's 86B0B with the real builders 11.5 s -> 0.9 s.

Fall-back to emulation (PASS) means a stand-in never models a fault or
an endless walk itself."""
import ctypes
import hashlib
import os
import subprocess

import emu

ARENA = 0x1000000            # the DPMI arena: pool blocks and objects live here
WALK_DEPTH = 4096            # src/object.rs's WALK_DEPTH
VISITS = 1 << 24
FOUND, WANTED, LAST = 0x1A9B14, 0x1A9B18, 0x199770
WORLD, QUEST_MAPS = 0x195AC4, 0x1959A8
MAGIC = 0x69696969

SRC = r'''
#include <stdint.h>
#include <string.h>

static uint8_t *M;
static uint32_t LO, HI;      /* object/block pointers must lie in [LO, HI) */
static long visits;
static int bad;

static inline uint32_t r32(uint32_t a) { uint32_t v; memcpy(&v, M + a, 4); return v; }
static inline uint16_t r16(uint32_t a) { uint16_t v; memcpy(&v, M + a, 2); return v; }
static inline void w32(uint32_t a, uint32_t v) { memcpy(M + a, &v, 4); }
static inline void w16(uint32_t a, uint16_t v) { memcpy(M + a, &v, 2); }
static inline int ok(uint32_t p, uint32_t n) { return p >= LO && p < HI && n <= HI - p; }

/* 69F8A: returns 1 and *res when done natively, 0 to let the emulator run */
int pool_alloc(uint8_t *mem, uint32_t lo, uint32_t hi, uint32_t pool, uint32_t n, uint32_t magic,
               uint32_t *res) {
    M = mem; LO = lo; HI = hi;
    uint32_t even = (n + 1) & ~1u, need = even + 0x12;
    /* the pool's header is a global (object.c's at 195E18h, in DGROUP) */
    if (pool < 0x10000 || pool + 8 > HI) return 0;
    uint32_t b = r32(pool + 4);
    long k = 0;
    while (b != 0) {
        if (!ok(b, 0x12) || ++k > (1L << 24)) return 0;
        if (!((int32_t)r32(b + 0xC) < (int32_t)need || (r16(b + 0x10) & 1))) break;
        b = r32(b + 4);
    }
    if (b == 0) { *res = 0; return 1; }
    uint32_t next, after = 0;
    int split = r32(b + 0xC) != need;
    if (split) {
        next = b + need;
        if (!ok(next, 0x12)) return 0;
        after = r32(b + 4);
        if (after != 0 && !ok(after + 8, 4)) return 0;
    }
    /* the writes, in src/object.rs's order */
    if (!split) {
        next = r32(b + 4);
        need = even + 0x24;
    } else {
        w32(next + 4, r32(b + 4));
        w32(next + 8, b);
        w32(next + 0xC, r32(b + 0xC) - need);
        w16(next + 0x10, 0);
        w32(next, magic);
        uint32_t a2 = r32(next + 4);
        if (a2 != 0) w32(a2 + 8, next);
    }
    w32(b + 4, next);
    w32(b + 0xC, need - 0x12);
    M[b + 0x10] |= 1;
    w32(b, magic);
    *res = b + 0x12;
    return 1;
}

static uint32_t wanted, found;

/* 8E8E9 as the visit: note a match, answer what is noted */
static inline uint32_t visit(uint32_t o) {
    if (r32(o + 0x1F) == wanted) found = o;
    return found;
}

/* 8E55F: pre-order, stops at the first nonzero visit */
static int search(uint32_t p, int depth) {
    if (depth > WALK_DEPTH) { bad = 1; return 1; }
    for (uint32_t o = p; o != 0; ) {
        if (!ok(o, 0x47) || ++visits > VISITS) { bad = 1; return 1; }
        if (visit(o) != 0) return 1;
        if (search(r32(o + 0x3F), depth + 1)) return 1;
        o = r32(o + 0x37);
    }
    return 0;
}

/* 8E3F7: post-order, next and child read before the visit */
static void post_order(uint32_t p, int depth) {
    if (depth > WALK_DEPTH) { bad = 1; return; }
    for (uint32_t o = p; o != 0 && !bad; ) {
        if (!ok(o, 0x47) || ++visits > VISITS) { bad = 1; return; }
        uint32_t next = r32(o + 0x37), child = r32(o + 0x3F);
        if (child != 0) post_order(child, depth + 1);
        if (bad) return;
        visit(o);
        o = next;
    }
}

/* 8E925: returns 1 and *res when done natively (no write before that) */
int find_by_id(uint8_t *mem, uint32_t lo, uint32_t hi, uint32_t root, uint32_t id, uint32_t world,
               uint32_t maps, uint32_t *res, uint32_t *last) {
    M = mem; LO = lo; HI = hi;
    visits = 0; bad = 0; wanted = id; found = 0;
    *last = 0xFFFFFFFF;
    if (root == 0) {
        post_order(world, 0);
        if (bad) return 0;
        *last = found;
        if (found == 0) {
            post_order(maps, 0);
            if (bad) return 0;
            *last = found;
        }
    } else {
        search(root, 0);
        if (bad) return 0;
    }
    *res = found;
    return 1;
}
'''.replace('WALK_DEPTH', str(WALK_DEPTH)).replace('VISITS', str(VISITS))

_lib = None


def _load():
    global _lib
    if _lib is None:
        here = os.path.join(os.path.dirname(os.path.abspath(__file__)), '__pycache__')
        tag = hashlib.sha1(SRC.encode()).hexdigest()[:12]
        so = os.path.join(here, 'fastobj-%s.so' % tag)
        if not os.path.exists(so):
            os.makedirs(here, exist_ok=True)
            # per-process source and output (generators build in parallel)
            src = os.path.join(here, 'fastobj-%s.%d.c' % (tag, os.getpid()))
            with open(src, 'w') as f:
                f.write(SRC)
            tmp = so + '.%d' % os.getpid()
            subprocess.run(['cc', '-O2', '-shared', '-fPIC', '-o', tmp, src], check=True)
            os.remove(src)
            os.replace(tmp, so)
        lib = ctypes.CDLL(so)
        u32, p = ctypes.c_uint32, ctypes.c_void_p
        lib.pool_alloc.argtypes = [p, u32, u32, u32, u32, u32, ctypes.POINTER(u32)]
        lib.find_by_id.argtypes = [p, u32, u32, u32, u32, u32, u32, ctypes.POINTER(u32), ctypes.POINTER(u32)]
        _lib = lib
    return _lib


def install(e, which=('alloc', 'find')):
    """Stub 69F8A and 8E925 on Emu e with the native stand-ins."""
    lib = _load()
    base = ctypes.c_void_p(e.ram_base)
    res, last = ctypes.c_uint32(), ctypes.c_uint32()
    hi = emu.MEM_TOP

    def alloc(m):
        if not lib.pool_alloc(base, ARENA, hi, m.reg('eax'), m.reg('edx'), MAGIC, ctypes.byref(res)):
            return emu.PASS
        m.set_reg('eax', res.value)

    def find(m):
        root, ident = m.reg('eax'), m.reg('edx')
        if not lib.find_by_id(base, ARENA, hi, root, ident, m.u32(WORLD), m.u32(QUEST_MAPS),
                              ctypes.byref(res), ctypes.byref(last)):
            return emu.PASS
        m.w32(FOUND, res.value)
        m.w32(WANTED, ident)
        if root == 0:
            m.w32(LAST, last.value)
        m.set_reg('eax', res.value)

    if 'alloc' in which:
        e.stub(0x69F8A, alloc)
    if 'find' in which:
        e.stub(0x8E925, find)
