"""links.c's moving side (tests/linkmove.rs): the links set up for an area
64228, a link started by using its object 64589 (with 654EA readying
its records, CE44C the moving-list search and 658CA the turning
models), 654EA alone, the direction set 65748 and an object's movement
657B2 (CE77F), on a pool-backed world (harness/poolworld.py).

Each case makes objects under the world root (8DCE3, ids at +1Fh), fills
the links table (40h records) from fill(case) and the moving list from
fill(case + 1000000), and writes the
case's records over them: indices of the objects (by their id less the
world's, + 1), states, kinds, axes, flags, times and distances near the
edges (a zero time, 8000h over -1), objects' models among 658CA's and
the moving list holding some records already. The fatal box (64228 with
400h links or more) is logged and ends the run unless an error is being
reported ([1962AA]).

Line: case op | the objects' sizes | writes addr:width:value | args | result
calls | digests: DGROUP, the arena, its top"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fill  # noqa: E402
from poolworld import PoolWorld  # noqa: E402

LINKS, COUNT, ACTIVE, ACOUNT, SIZE = 0x199d78, 0x1a3a78, 0x1a3978, 0x1a3a7c, 0x27
TURN_MODELS, TURN_STEPS = 0x186a34, 0x186a4c

pw = PoolWorld(sys.argv[1], sys.argv[2])
e = pw.e
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 2000
calls = []
e.fatal_box('50069', calls)
MODELS = [e.u32(TURN_MODELS + 4 * i) for i in range(6)]


def pick(*vals):
    return r.choice(vals)


for n in range(count):
    pw.restore()
    world = pw.world()
    sizes = [pick(0x40, 0x60) for _ in range(pick(1, 3, 5))]
    objs = [pw.child(world, z) for z in sizes]
    wid = e.u32(world + 0x1f)
    w = []

    def st(a, width, v):
        v &= (1 << (8 * width)) - 1
        e.write(a, v.to_bytes(width, 'little'))
        w.append('%x:%d:%x' % (a, width, v))

    op = pick('setup', 'start', 'start', 'start', 'ready', 'ready', 'dir', 'move', 'move')
    # the table and the moving list as the session might leave them
    e.write(LINKS, fill(n, 0x40 * SIZE))
    e.write(ACTIVE, fill(n + 1000000, 0x100))
    nl = pick(0, 1, 2, 4, 8, 12)
    if op == 'setup' and r.random() < 0.15:
        nl = pick(0x3ff, 0x400, 0x401)
    st(COUNT, 4, nl)
    # the objects' ids (the world's + index - 1 for some), models
    for k, o in enumerate(objs):
        for off in (1, 3, 5, 7, 0xb, 0xf):
            st(o + off, 2, pick(0, 0x8000, r.randrange(0x10000)))
        st(o + 0x1f, 4, pick(wid + k, wid + k + 7, wid + 0x8000 + k, r.getrandbits(32)))
        st(o + 0x1d, 2, pick(0, r.randrange(0x10000)))
        st(o + 0x1b, 2, pick(0, r.randrange(0x10000)))
        if r.random() < 0.4:
            mdl = r.choice(MODELS)
            st(o + 0x1d, 2, mdl // 100)
            st(o + 0x1b, 2, mdl % 100)
    for i in range(min(nl, 0x40)):
        rec = LINKS + SIZE * i
        o = r.choice(objs + [0])
        idx = (e.u32(o + 0x1f) - wid + 1) & 0xFFFF if o else r.randrange(0x10000)
        if op != 'setup':
            idx = e.u16(o + 0x1f) if o else r.randrange(0x10000)
        st(rec, 2, pick(idx, idx, idx, r.randrange(0x10000)))
        st(rec + 2, 1, pick(0, 1, 2, 3, 5, 6, 8, 9, 10, r.randrange(256)))
        st(rec + 3, 1, pick(0x6c, 0x64, 0, r.randrange(256)))
        st(rec + 4, 1, pick(0, 1, 2, 3, 4, 5, 6, 7, r.randrange(256)))
        st(rec + 5, 2, pick(0, 0, 0xffff, 1, 30, r.randrange(0x10000)))
        st(rec + 7, 2, pick(0x8000, 0x8000, 0, 0x100, r.randrange(0x10000)))
        st(rec + 9, 1, pick(1, 1, 8, 8, 0, 7, 9, 0x10, 0x12, 0x14, 0x15, r.randrange(256)))
        st(rec + 0xa, 1, pick(0, 0, 0, 1, 2) if i + 3 < nl else 0)
        st(rec + 0xc, 1, pick(0, 2, 0x20, 0x22, 0x25, r.randrange(256)))
        st(rec + 0x23, 4, o if op != 'setup' else r.getrandbits(32))
        for k in range(6):
            st(rec + 0x1d + k, 1, pick(0, 0, 0, r.randrange(256)))
    na = pick(0, 0, 1, 2, 3)
    if r.random() < 0.05:
        # (not for 64589: with a negative count CE44C scans on through
        # memory and meets 64589's own locals on the stack - unmodelled)
        na = pick(0xFFFFFFFF, 0x41) if op != 'start' else 0x41
    st(ACOUNT, 4, na)
    for i in range(min(na, 4)):
        st(ACTIVE + 4 * i, 4, LINKS + SIZE * r.randrange(max(min(nl, 0x40), 1)))
    st(0x1a3a80, 1, pick(0, 1))
    st(0x1a3a81, 1, pick(0, 1))
    st(0x1962aa, 1, pick(0, 0, 0, 1))
    st(0x46c, 4, r.getrandbits(32))
    args = []
    if op == 'start':
        o = r.choice(objs)
        args = [o, pick(1, 2, 3, 4, 5, 6, 7, 10, 8, 9, 0x102)]
        if nl >= 3 and r.random() < 0.4:
            # the object's records: one idle (state 0) or already moving
            # ahead of one that starts
            i0 = r.randrange(nl - 1)
            i1 = r.randrange(i0 + 1, min(nl, 0x40))
            for i in (i0, i1):
                st(LINKS + SIZE * i, 2, e.u16(o + 0x1f))
                st(LINKS + SIZE * i + 2, 1, args[1] & 0xFF if args[1] not in (8, 9) else 2)
            if r.random() < 0.5:
                st(LINKS + SIZE * i0 + 2, 1, 0)
            else:
                st(ACOUNT, 4, 1)
                st(ACTIVE, 4, LINKS + SIZE * i0)
        if r.random() < 0.05:
            # no links at all: the object is never looked at
            st(COUNT, 4, 0)
            args[0] = 0x97979797
    elif op == 'ready':
        args = [LINKS + SIZE * r.randrange(max(min(nl, 0x40), 1))]
    elif op == 'dir':
        args = [pick(e.u16(LINKS), r.randrange(0x10000), 0x8000 | e.u16(LINKS)), r.getrandbits(32)]
    elif op == 'move':
        args = [pick(*objs, 0)]
        if na and na < 5 and r.random() < 0.6:
            # one of the moving records (or one moving with it) holds the object
            rec = e.u32(ACTIVE + 4 * r.randrange(na)) + SIZE * pick(0, 0, 1)
            st(rec + 0x23, 4, args[0])
            for k in range(6):
                st(rec + 0x1d + k, 1, pick(0, 0, 1))
    addr = {'setup': 0x64228, 'start': 0x64589, 'ready': 0x654ea, 'dir': 0x65748, 'move': 0x657b2}[op]
    calls.clear()
    try:
        res = '%x' % e.call(addr, **dict(zip(('eax', 'edx'), args)), budget=20_000_000)
    except emu.GameExit:
        res = 'exit'
    except emu.Fault:
        res = 'fault'
    except emu.Hang:
        res = 'hang'
    print('%d %s | %s | %s | %s | %s %s | %s' % (
        n, op, ' '.join('%x' % z for z in sizes), ' '.join(w), ' '.join('%x' % a for a in args) or '-', res,
        ' ; '.join(calls) or '-', pw.digests()))
