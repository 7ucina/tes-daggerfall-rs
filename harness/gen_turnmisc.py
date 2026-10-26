"""The frame's and the walk's small per-turn routines on a booted machine
(src/turnmisc.rs, tests/turnmisc.rs): gen_turnmisc.py FALL.EXE GAME_DIR
[seed] [count].

Ops: night (26476), people (3FCBD), sheet (4259C), pick (44E89), halls
(4BAE2), bottom (5DA1D), heap (6A54B), mouse (7EED8), haggle (685EC).
Each case writes the state its routine reads (objects in a pool at
POOL) and queues the stubbed callees' answers (q:addr:v,v,...: taken in
order, the last kept). Every callee is stubbed and logged with its
register arguments (and its answer; A0040, 7EED8's memset of its own
local, without the local); A167C (the chop) and 7D6AE (a random range,
rand's seed written) run for real. Aimed cases at the end (their own
stream): the pointers read at the top of memory.

Line: turnmisc n op seed | writes | calls | result (ok:answer for
5DA1D) | digests: DGROUP, the pool, 12B500.., the heap.
"""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
SEED = int(sys.argv[3]) if len(sys.argv) > 3 else 1
r = random.Random(SEED)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 900

POOL = 0x1E70000
OPS = {'night': 0x26476, 'people': 0x3fcbd, 'sheet': 0x4259c, 'pick': 0x44e89, 'halls': 0x4bae2,
       'bottom': 0x5da1d, 'heap': 0x6a54b, 'mouse': 0x7eed8, 'haggle': 0x685ec}

calls = []
queues = {}


def answer(a):
    def f():
        q = queues.get(a)
        if not q:
            return 0
        return q.pop(0) if len(q) > 1 else q[0]
    return f


# (address, registers, answers)
CALLEES = [(0x26508, ('eax',), False),
           (0xc7fd9, ('eax', 'edx', 'ebx', 'ecx'), True), (0x8da91, ('eax',), False),
           (0x401f1, ('eax',), False), (0x3fdd2, ('eax', 'edx'), True), (0x42f0f, ('eax',), True),
           (0x3f09f, ('eax', 'edx'), False), (0x3c4de, (), False), (0x392ad, (), True),
           (0xcae1c, ('eax',), False), (0x29958, ('eax',), False), (0x5d2de, ('eax',), False),
           (0x8059b, (), False), (0xa0ed9, (), False), (0xa2a2b, (), False), (0xa2a76, (), True),
           (0x50069, ('eax',), False), (0x7ef86, ('eax', 'edx'), False), (0x686da, ('eax',), False),
           (0x687c5, (), False), (0x68845, ('eax',), True), (0x68731, (), False),
           (0xa0040, ('edx', 'ebx', 'ecx'), False)]
for a, regs, ans in CALLEES:
    if ans:
        e.record(a, '%x' % a, calls, regs=regs, ret=answer(a))
    else:
        e.record(a, '%x' % a, calls, regs=regs, set_eax=0)


def near_top():
    return 0x2000000 - r.choice([1, 2, 4, 7, 0xb, 0x10, 0x37, 0x3f, 0x47, 0x4f])


def case(n, aim=False):
    del calls[:]
    queues.clear()
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    op = r.choice(list(OPS))
    e.write(POOL, bytes(fill(seed ^ 5, 0x2000)))
    e.write(0x2000000 - 0x200, bytes(0x200))
    writes = []

    def w(a, size, v):
        v &= (1 << (8 * size)) - 1
        writes.append('%x:%d:%x' % (a, size, v))
        e.write(a, v.to_bytes(size, 'little'))

    def q(a, vals):
        vals = [v & 0xFFFFFFFF for v in vals]
        writes.append('q:%x:%s' % (a, ','.join('%x' % v for v in vals)))
        queues[a] = list(vals)

    def ptr(p):
        return near_top() if aim and r.random() < 0.3 else p

    now = r.choice([0, 1, 100, 0x7fffffff, 0x80000000, r.getrandbits(32)])
    w(0x195bf4, 4, now)
    arg = 0
    if op == 'night':
        w(0x1789fa, 1, r.choice([3, 0, 1, 2, 2, 0xff]))
        w(0x19599c, 4, r.choice([now, now - 1, now + 1, 0, r.getrandbits(32)]))
        w(0x1889f0, 4, r.getrandbits(32))
        blk = ptr(POOL + 0x100)
        w(0x195a04, 4, blk - 0x47 if blk < 0x2000000 - 0x100 else blk)
        if blk < 0x2000000 - 0x100:
            w(blk + 8, 4, r.choice([0, now, now - 1, now + 1, 1, r.getrandbits(32)]))
    elif op == 'people':
        k = r.choice([0, 1, 2, 3, 5, 8, 0x80000000])
        w(0x1996f4, 4, k)
        w(0x1996ec, 4, r.choice([0, 1, r.getrandbits(32)]))
        w(0x1996e8, 4, r.choice([0, 1, 2, 3, 5, 8, 0x80000000]))
        w(0x1996f0, 4, r.choice([0xc1c, 1, 0, 0x7fffffff, r.getrandbits(32)]))
        cam = POOL + 0x1800
        w(0x195aa4, 4, ptr(cam))
        for i in range(min(k, 8)):
            o = POOL + 0x100 * (i + 1)
            w(0x199670 + 4 * i, 4, ptr(o) if r.random() < 0.8 else 0)
            w(o + 0x1b, 2, r.choice([0x18f << 7, (0x18f << 7) | 0x7f, 0x18e << 7, r.getrandbits(16)]))
        q(0xc7fd9, [r.choice([0, 0xc1c, 0xc1d, 0x80000000, r.getrandbits(32)]) for _ in range(4)])
        q(0x3fdd2, [r.choice([0, 0, 1, 0x100]) for _ in range(4)])
    elif op == 'sheet':
        arg = r.choice([0, 0, 0, 1, 0x10000, 0xffff, r.getrandbits(32)])
        writes.append('arg:%x' % arg)
        w(0x196274, 1, r.choice([0, 0, 0, 4, 0x17]))
        q(0x42f0f, [r.choice([0, 1, 0x80000000])])
    elif op == 'pick':
        w(0x199728, 1, r.choice([1, 1, 0, 0xff]))
        w(0x1940d4, 1, r.getrandbits(8) | (4 if r.random() < 0.7 else 0))
        w(0x196274, 1, r.getrandbits(8))
        w(0x196272, 1, r.getrandbits(8))
        q(0x392ad, [r.choice([0xffffffff, 0, 1, 5, 0x7fffffff, 0x80000000, 0xfffffffe])])
    elif op == 'halls':
        w(0x1962a9, 1, r.choice([0, 0, 0, 1, 2, 0xff]))
        world = POOL + 0x1c00
        w(0x195a00, 4, ptr(world))
        w(0x19976c, 4, r.choice([0, 0, r.getrandbits(32)]))
        objs = [POOL + 0x100 * (i + 1) for i in range(r.randrange(0, 7))]
        w(world + 0x3f, 4, ptr(objs[0]) if objs else 0)
        for i, o in enumerate(objs):
            w(o, 1, r.choice([0xe, 0xe, 0, 3, 0x8e]))
            nxt = objs[i + 1] if i + 1 < len(objs) else 0
            w(o + 0x37, 4, ptr(nxt) if nxt else 0)
    elif op == 'bottom':
        w(0x12ac06, 2, r.choice([0x99, 0x9a, 0x9b, 0xc7, 0, 0x8000, 0xffff]))
        w(0x196272, 1, r.choice([0, 0, 0, 1]))
        iface = POOL + 0x20
        w(0x195bf8, 4, ptr(iface))
        w(iface, 2, r.choice([0, 0, 1, 2, 0xfffe]))
        w(0x12ac00, 1, r.choice([0, 1, 2, 3, 4]))
        w(0x196279, 1, r.choice([0, 1, 2, 3, 4]))
        w(0x195e7a, 1, r.choice([0, 0, 1, 1, 2]))
        w(0x195e7f, 1, r.choice([0, 1]))
        w(0x1a5b32, 2, r.choice([0xffff, 0xffff, 0, 5, 0x7fff, 0x8000, 0xfffe]))
    elif op == 'heap':
        arg = r.getrandbits(8)
        writes.append('arg:%x' % arg)
        w(0x187cad, 4, r.choice([0, 1, 0x100, 0x1000000]))
        q(0xa2a76, [0] * r.randrange(3) + [r.choice([1, 2, 3, 4, 5, 6, 0x10, 0xffffffff])])
    elif op == 'mouse':
        w(0x196281, 1, r.choice([0, 1, 0xff]))
    else:
        w(0x196274, 1, r.choice([0xd, 0xd, 0, 4]))
        w(0x19626f, 1, r.choice([0xd, 0x10, 0]))
        w(0x190d63, 1, r.choice([0, 0, 1, 2]))
        w(0x196271, 1, r.choice([0, 1, 1, 2, 3, 4]))
        f = r.choice([0.0, 1.5, -1.5, 99.99, 2147483647.9, 2147483648.0, -2147483649.0, 1e300, float('nan'),
                      r.uniform(-1e6, 1e6)])
        b = struct.pack('<d', f)
        w(0x1a3ab4, 4, struct.unpack('<I', b[:4])[0])
        w(0x1a3ab8, 4, struct.unpack('<I', b[4:])[0])
        w(0x195b8c, 4, r.getrandbits(32))
        q(0x68845, [r.choice([0xffffffff, 0, 0, 1, 250, 0x80000000])])
    try:
        v = e.call(OPS[op], eax=arg, budget=20_000_000)
        # (5DA1D's answer; the others return nothing)
        result = 'ok:%x' % (v & 0xFFFFFFFF) if op == 'bottom' else 'ok'
    except emu.Fault:
        result = 'fault'
    dig = [fnv(e.read(0x170000, 0x40000)), fnv(e.read(POOL, 0x2000)), fnv(e.read(0x12b500, 0x10)),
           fnv(e.read(0x1000000, d.arena - 0x1000000))]
    print('turnmisc %d %s %x | %s | %s | %s | %s' % (
        n, op, seed, ' '.join(writes) or '-', ' ; '.join(calls) or '-', result,
        ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n)
r = random.Random(SEED * 1000 + 1)
for n in range(count, count + 300):
    case(n, True)
