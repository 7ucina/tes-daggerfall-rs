"""The player's motion (tests/motion.rs): the frame's time step 7E097, the
step bob 77A23 and putting the player at a marker 9A6D0, on a
pool-backed world (harness/poolworld.py).

Each case makes the player (a world child, [195AA0]/[195BE0]) and a
camera object ([195AA4]) and, for 9A6D0, flat objects under the world:
markers (archive C7h: the record word +1Bh = C7h << 7 | 2 + kind) of the
sought kind, of other kinds, and plain flats (which 9A1F7 counts too),
at positions near the camera and at the 500000 bound. The case's writes
set the ticks, the clock, the bob's phase and last value, the walking
flag, the bob's conditions ([195BF8]'s word, [1940DB], [19627D], the
player's +89h) and [1940D5].

Line: case op | the objects (kind:size, `c` the camera) | writes
addr:width:value | args | result calls | digests: DGROUP, the arena, its
top | XnGine's clock [1343C0] (below DGROUP)"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from poolworld import PoolWorld  # noqa: E402

CAMERA = 0x195aa4
FLAGS_PTR = 0x195bf8
SCRATCH = 0x3e0000

pw = PoolWorld(sys.argv[1], sys.argv[2])
e = pw.e
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 3000
calls = []


def pick(*vals):
    return r.choice(vals)


def case(n, r):
    pw.restore()
    w = []

    def st(a, width, v):
        v &= (1 << (8 * width)) - 1
        e.write(a, v.to_bytes(width, 'little'))
        w.append('%x:%d:%x' % (a, width, v))

    op = r.choice(['tick', 'tick', 'bob', 'bob', 'bob', 'place', 'place', 'place'])
    world = pw.world()
    player = pw.player()
    objs = ['p']
    cam = pw.child(world, 0x47)
    objs.append('c')
    e.w32(CAMERA, cam)
    for off in (7, 0xb, 0xf):
        st(cam + off, 4, r.choice([0, 0x1000, 0x8000, r.randrange(1 << 20), r.getrandbits(32)]))
    args = []
    if op == 'tick':
        st(0x1a3f40, 4, r.choice([0, 1, 2, 3, 0x23, 0x24, 0x38, 0x39, 0x3a, 100, 0xffffffff,
                                  0x80000000, 0x7fffffff, r.getrandbits(32), r.randrange(0x40)]))
        st(0x1343c0, 4, r.choice([0, 0x7ffff, 0x7ff9c, 0x7ffc0, 0x80000, r.getrandbits(32)]))
        addr = 0x7e097
    elif op == 'bob':
        st(SCRATCH, 2, r.choice([0, 2, 3, 0xfffd, 0xffff, r.randrange(0x10000)]))
        st(FLAGS_PTR, 4, SCRATCH)
        st(0x1940db, 1, r.choice([0, 0, 0x20, 0xdf, 4, r.randrange(256)]))
        st(0x19627d, 1, r.choice([0, 0, 0, 1]))
        st(player + 0x47 + 0x89, 1, r.choice([0, 0, 8, 0xf7, r.randrange(256)]))
        st(0x19628e, 1, r.choice([0, 1, 1, 2]))
        st(0x195d70, 4, r.choice([0, 3, 0xfffffffd, r.getrandbits(32)]))
        st(0x195ab0, 4, r.choice([0, 1, 50, 99, 100, 0xffffffff, 0xffffff9c, 999, 1000,
                                  r.randrange(101), r.getrandbits(32)]))
        st(0x1a4fd0, 4, r.choice([0, 1, 99, 100, 899, 900, 999, 1000, 1999, 0xffffffff,
                                  0xfffffc18, r.randrange(1000), r.getrandbits(32)]))
        st(0x1a4fd8, 4, r.choice([0, 1, 99, 100, 899, 999, 0xffffffff, r.randrange(1000),
                                  r.getrandbits(32)]))
        addr = 0x77a23
    else:
        kind = r.choice([0, 1, 4, 6, 8, 9, 0x10])
        for _ in range(r.choice([0, 1, 2, 3, 5])):
            o = pw.child(world, 0x47)
            objs.append('22:47')
            st(o, 1, 0x22)
            k = r.choice([kind, kind, kind, (kind + 1) & 0x1f, 0x1d])
            word = r.choice([0xc7 << 7 | ((k + 2) & 0x1f), 0xc7 << 7 | ((k + 2) & 0x1f),
                             0x10 << 7 | 3, r.randrange(0x10000)])
            st(o + 0x1b, 2, word)
            for off in (7, 0xb, 0xf):
                base = e.u32(cam + off)
                st(o + off, 4, r.choice([base, base + r.randrange(-200, 200),
                                         base + r.choice([500000, 499999, 250000, 1 << 16]),
                                         r.getrandbits(32)]))
        st(0x1940d5, 1, r.choice([0, 2, 0xfd, r.randrange(256)]))
        args = [r.choice([world, world, world, cam, 0]), kind]
        addr = 0x9a6d0
    calls.clear()
    try:
        res = '%x' % e.call(addr, **dict(zip(('eax', 'edx'), args)), budget=20_000_000)
    except emu.GameExit:
        res = 'exit'
    except emu.Fault:
        res = 'fault'
    except emu.Hang:
        res = 'hang'
    # XnGine's clock lies below DGROUP: its value goes in the line
    print('%d %s | %s | %s | %s | %s %s | %s | %x' % (
        n, op, ' '.join(objs), ' '.join(w), ' '.join('%x' % a for a in args) or '-', res,
        ' ; '.join(calls) or '-', pw.digests(), e.u32(0x1343c0)))


for n in range(count):
    case(n, r)
