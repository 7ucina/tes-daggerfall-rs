"""Collisions (colstuff.c 219B8..2455D, src/collide.rs) with the terrain
height 14B45B/14C021, the normaliser 14BDDD and moving an object
8DEB4/8DFA1, against the original (tests/collide.rs).

A pool-backed world (harness/poolworld.py) every case: the player, then
the case's objects in the order the line lists them (parent, size), their
bodies fill(seed) bytes, then the case's writes (kinds, positions, flags,
the creature list 190504 and its count, the cells at 1940E4, the area
kind, collision state, hit records and the terrain in the scratch).

Ops (args hex): `height x z` 14B45B; `unit` 14BDDD on the vector at VEC;
`place o x y z a b c` 8DEB4; `shift o dx dy dz a b c` 8DFA1; `near`
23D16; `spot o r` 23EC2(o, MV, r); `missile o ang` 219B8(o, MV, ang);
`walk o` 234EB(o, MV); `creature o` 2257C(o, MV); `under o` 234AE;
`sight a b` 23C72; `floor o` 2455D.

Stubbed and recorded ("addr args", hex), answered from the line's queues
(0 when empty): 14A300(model, a, b, mode) the segment test, 14AA92(model,
p, mode) the sphere, 14B1C7(at, a, b, size) a creature's box, 99922(d, c)
the door; 50069 the fatal box ('X msg'). Everything else runs.

Line: n op seed args | objects parent:size ... | writes a:s:v ... |
answers | out result | calls | digests (DGROUP, the arena, its top, the
scratch, XnGine's terrain data, its triangle and rows)

Aim block 5 (its own stream, after block 4): missiles 219B8 whose
segment tests all miss, in a dungeon with the 2Bh/38h things in the
cells' blocks and flag 4 set, so 21B04 walks every entry with the move
open (an entry past the count would show as an extra 14A300 call)."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402
from poolworld import PoolWorld  # noqa: E402

SCRATCH = (0x3A0000, 0x20000)
WB = 0x3A0000          # the world block stand-in ([195BDC])
MV = 0x3A0100          # the move record: x y z a1 a2 a3, +18h dest, +1Ch flags
DESTPT = 0x3A0140      # where the sphere tests' point is kept
VEC = 0x3A0180
ANG = 0x3A01A0
MODELS = 0x3A0400      # model data (only its address is handed on)
ENTRIES = 0x3A0800     # 2Bh lists' entries, 100h apart
HITS = 0x3A2000        # hit records, 100h apart
MAP = 0x3B0000         # the terrain map (64K)
XN = [(0xC2300, 0x900), (0x14A100, 0x40), (0x14BB00, 0x40)]
CELLS = 0x1940E4
CREATURES = 0x190504
COUNT = 0x195B14
AIMS = 400
AIMS2 = 300
AIMS3 = 30
AIMS4 = 120
AIMS5 = 40
# aim block 4: each 2Bh/38h object has a model in the entry past its count
PAST = [False]
# aim block 5: missiles (21B04) reaching those entries with the move open:
# a dungeon, the things in the cells' blocks, flag 4 set, no creature in
# the way and every segment test missing (so flag 2 stays clear)
MISS = [False]

OPS = ['height', 'unit', 'place', 'shift', 'near', 'spot', 'missile', 'walk', 'walk', 'walk',
       'creature', 'creature', 'under', 'sight', 'floor']


def main():
    pw = PoolWorld(sys.argv[1], sys.argv[2])
    e = pw.e
    r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 1500
    calls = []
    q = {}

    def answer(a, default=0):
        v = q.get(a)
        return v.pop(0) if v else default

    def seg(m):
        calls.append('14a300 %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx')))
        m.set_reg('eax', answer(0x14a300))

    def sph(m):
        calls.append('14aa92 %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx')))
        m.set_reg('eax', answer(0x14aa92))

    def body(m):
        calls.append('14b1c7 %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx')))
        m.set_reg('eax', answer(0x14b1c7))
        m.pop_args = 3

    def door(m):
        calls.append('99922 %x %x' % (m.reg('eax'), m.reg('edx')))
        m.set_reg('eax', answer(0x99922))

    e.stub(0x14a300, seg)
    e.stub(0x14aa92, sph)
    e.stub(0x14b1c7, body)
    e.stub(0x99922, door)
    e.fatal_box('X', calls, regs=('eax',))
    pw.restore()
    scratch0 = e.read(*SCRATCH)
    for n in range(count + AIMS + AIMS2 + AIMS3 + AIMS4 + AIMS5):
        aim = 0 if n < count else 1 if n < count + AIMS else 2 if n < count + AIMS + AIMS2 else \
            3 if n < count + AIMS + AIMS2 + AIMS3 else 4
        if n == count:
            r = random.Random(int(sys.argv[3]) * 1000 + 1 if len(sys.argv) > 3 else 1001)
        if n == count + AIMS:
            # aim block 2, its own stream after the earlier lines
            r = random.Random(int(sys.argv[3]) * 1000 + 2 if len(sys.argv) > 3 else 1002)
        if n == count + AIMS + AIMS2:
            # aim block 3, its own stream: 14C021's quotient at the edges
            r = random.Random(int(sys.argv[3]) * 1000 + 3 if len(sys.argv) > 3 else 1003)
        if n == count + AIMS + AIMS2 + AIMS3:
            # aim block 4, its own stream: entries past a list's count
            r = random.Random(int(sys.argv[3]) * 1000 + 4 if len(sys.argv) > 3 else 1004)
            PAST[0] = True
        if n == count + AIMS + AIMS2 + AIMS3 + AIMS4:
            # aim block 5, its own stream
            r = random.Random(int(sys.argv[3]) * 1000 + 5 if len(sys.argv) > 3 else 1005)
            MISS[0] = True
        pw.restore()
        e.write(SCRATCH[0], scratch0)
        seed = r.getrandbits(32)
        # the terrain map: the seed's bytes (the test makes the same)
        e.write(MAP, fill(seed * 64 + 63, 0x10000))
        op, args, objs, w, ans = case(r, aim)
        pw.player(size=0x300)
        made = []
        for parent, size in objs:
            p = pw.world() if parent == -1 else made[parent]
            made.append(pw.child(p, size))
        for k, o in enumerate(made):
            e.write(o + 0x47, fill(seed * 64 + k, objs[k][1]))
        ws = [(at(a, made, pw.world()), s, at(v, made, pw.world())) for a, s, v in w]
        for a, s, v in ws:
            e.write(a, (v & ((1 << (8 * s)) - 1)).to_bytes(s, 'little'))
        args = [at(a, made, pw.world()) & 0xffffffff for a in args]
        q.clear()
        q.update({a: list(v) for a, v in ans.items()})
        anss = ' '.join('%x=%s' % (a, ','.join('%x' % v for v in vs)) for a, vs in sorted(q.items())) or '-'
        e.w32(emu.RAND_SEED, seed)
        calls.clear()
        res = 0
        b = 20_000_000
        try:
            if op == 'height':
                res = e.call(0x14b45b, eax=args[0], edx=args[1], budget=b)
            elif op == 'unit':
                e.call(0x14bddd, eax=VEC, budget=b)
                res = 0
            elif op in ('place', 'shift'):
                e.call(0x8deb4 if op == 'place' else 0x8dfa1, eax=args[0], edx=args[1], ebx=args[2], ecx=args[3],
                       stack=args[4:7], budget=b)
            elif op == 'near':
                e.call(0x23d16, budget=b)
            elif op == 'spot':
                res = e.call(0x23ec2, eax=args[0], edx=MV, ebx=args[1], budget=b)
            elif op == 'missile':
                res = e.call(0x219b8, eax=args[0], edx=MV, ebx=args[1], budget=b)
            elif op == 'walk':
                res = e.call(0x234eb, eax=args[0], ebx=MV, budget=b)
            elif op == 'creature':
                res = e.call(0x2257c, eax=args[0], ebx=MV, budget=b)
            elif op == 'under':
                res = e.call(0x234ae, eax=args[0], budget=b)
            elif op == 'sight':
                res = e.call(0x23c72, eax=args[0], edx=args[1], budget=b)
            else:
                res = e.call(0x2455d, eax=args[0], budget=b)
            out = 'ok'
        except emu.GameExit:
            out = 'exit'
        except emu.Hang:
            out = 'hang'
        except emu.Fault:
            out = 'fault'
        if op == 'unit' and out == 'ok':
            res = e.u32(VEC)
        print('%d %s %x %s | %s | %s | %s | %s %x | %s | %s %08x %s' % (
            n, op, seed, ' '.join('%x' % a for a in args) or '-', ' '.join('%d:%x' % t for t in objs),
            ' '.join('%x:%d:%x' % (a, s, v & ((1 << (8 * s)) - 1)) for a, s, v in ws), anss, out, res & 0xffffffff,
            ' ; '.join(calls) or '-', pw.digests(), fnv(e.read(*SCRATCH)),
            ' '.join('%08x' % fnv(e.read(a, l)) for a, l in XN)))


def at(t, made, world):
    """A write's address or value naming an object by index (('o', k,
    offset)) or the world (('world', offset)) made concrete."""
    if not isinstance(t, tuple):
        return t
    if t[0] == 'o':
        return made[t[1]] + t[2]
    return world + t[1]


def s16(r):
    return r.choice([0, 0x10000, -0x10000, 0xb505, -0xb505, r.randrange(-0x10000, 0x10001)]) & 0xffffffff


def hits(r, w, aim):
    """Hit records at HITS (100h apart): count, then 1Eh-byte faces from
    +4 (+8 height, +10h offset, +14h/+18h/+1Ch the normal)."""
    recs = []
    for k in range(4):
        at = HITS + 0x100 * k
        cnt = r.choice([1, 1, 2, 3, 0] + ([4, 0x80000001] if aim else []))
        w.append((at, 4, cnt))
        for i in range(min(cnt, 4)):
            f = at + 4 + 0x1e * i
            w.append((f + 4, 4, r.choice([0, -40, -100, 20, 300, r.randrange(-400, 400)]) & 0xffffffff))
            w.append((f + 0xc, 4, r.getrandbits(32)))
            w.append((f + 0x10 - 4, 4, r.getrandbits(16)))
            w.append((f + 0x10, 4, s16(r)))
            w.append((f + 0x14, 4, s16(r)))
            w.append((f + 0x18, 4, s16(r)))
        recs.append(at)
    return recs


def queue(r, recs, n, zeros=0.3):
    out = []
    for _ in range(n):
        x = r.random()
        if x < zeros:
            out.append(0)
        elif x < zeros + 0.15:
            out.append(0xffffffff)
        else:
            out.append(r.choice(recs))
    return out


def case(r, aim):
    op = r.choice(OPS)
    if aim == 4:
        # the visits that walk 2Bh lists and 38h entries
        op = r.choice(['walk', 'creature', 'missile', 'missile', 'under', 'floor', 'sight'])
        if MISS[0]:
            op = 'missile'
        aim = 0
    if aim == 2:
        op = r.choice(['walk', 'walk', 'creature', 'creature', 'missile', 'under', 'floor', 'sight', 'height',
                       'height', 'unit'])
    objs, w, ans = [], [], {}

    def obj(parent=-1, size=0x80):
        objs.append((parent, size))
        return len(objs) - 1

    def wr(k, off, s, v):
        w.append((('o', k, off), s, v))

    if aim == 3:
        return edge_height(r, w)
    if op == 'height':
        terrain(r, w, aim)
        x = r.choice([r.getrandbits(32), r.randrange(0x10000), 0x80, 0x7f, 0xff00, 0x100])
        z = r.choice([r.getrandbits(32), r.randrange(0x10000), 0x80, 0x81, 0xff00])
        return op, [x, z], objs, w, ans
    if op == 'unit':
        big = aim and r.random() < 0.5
        for i in range(3):
            v = r.choice([0, 0, 1, -1, 0x100, 0x10000, -0x7fffffff, r.randrange(-0x1000, 0x1000),
                          r.getrandbits(32) - (1 << 31)])
            if big:
                v = r.choice([0x7fffffff, -0x80000000, 0x40000000, 0x7fff0000, 0, 1, 2])
            if aim == 2:
                # one axis 8000h..FFFFh (14BC34's first bit), or all 0 (BSR
                # of 0 leaving the caller's ECX)
                v = r.randrange(0x8000, 0x10000) * r.choice([1, -1]) if i == 0 and r.random() < 0.7 else 0
            w.append((VEC + 4 * i, 4, v & 0xffffffff))
        return op, [], objs, w, ans

    area = r.choice([1, 2, 3, 2, 3])
    if MISS[0]:
        area = 3
    w.append((0x1789fa, 1, area))
    if area == 1:
        terrain(r, w, aim)
    cam = obj(-1, 0x300)
    w.append((0x195aa4, 4, ('o', cam, 0)))
    w.append((0x195cd0, 4, 0x8e4a8))
    base = [r.randrange(0x400, 0x2000), r.randrange(-200, 200), r.randrange(0x400, 0x2000)]
    for i, k in enumerate((7, 0xb, 0xf)):
        wr(cam, k, 4, base[i] & 0xffffffff)
    for k in (1, 3, 5):
        wr(cam, k, 2, r.getrandbits(11))
    # the world's corner at 0, the cells about the camera
    w += [(('world', 7), 4, 0), (('world', 0xf), 4, 0), (('world', 0x1b), 2, r.choice([0, 0, 0xffff])),
          (0x195bdc, 4, WB), (WB + 0x20, 1, r.choice([1, 2, 4])), (WB + 0x21, 1, r.choice([1, 2, 4])),
          (0x195ce0, 4, 0), (0x195ce4, 4, 0)]
    holder = obj(-1, 0x80)
    w.append((('o', holder, 0), 1, r.choice([1, 1, 0x30, 4])))
    blocks = [obj(-1, 0x80) for _ in range(r.choice([1, 1, 2]))]
    for bl in blocks:
        cx, cz = base[0] // (0x400 if area == 3 else 0x1000), base[2] // (0x400 if area == 3 else 0x1000)
        i = (cz + r.choice([0, 0, 1])) * 32 + cx + r.choice([0, 0, 1])
        w.append((CELLS + 4 * i, 4, ('o', bl, 0)))
    recs = hits(r, w, aim)
    # the things about the camera: models, lists, inline entries, creatures, doors
    things = []
    for i in range(r.choice([1, 2, 3, 5])):
        parent = r.choice([-1, holder, holder] + blocks)
        if MISS[0]:
            parent = blocks[0]
        kind = r.choice([6, 6, 0x20, 0x20, 0x2b, 0x38, 0x12, 0x12, 2, 0x21, r.randrange(0x40)])
        if PAST[0]:
            kind = r.choice([0x2b, 0x38])
        size = 0x300 if kind in (0x38, 0x12) else 0x80
        k = obj(parent, size)
        things.append(k)
        wr(k, 0, 1, kind)
        wr(k, 0x15, 2, r.choice([0, 0, 0, 0x200, 0x100, 0x40, 1]) if not MISS[0] else 0)
        for j, off in enumerate((7, 0xb, 0xf)):
            wr(k, off, 4, (base[j] + r.randrange(-80, 80)) & 0xffffffff)
        if kind in (6, 0x20):
            wr(k, 0x47, 4, r.choice([MODELS, MODELS, 0]))
            wr(k, 0x17, 2, r.choice([0, 0, 5]))
            wr(k, 0x2b, 4, r.choice([0, 7, r.getrandbits(32)]))
        elif kind == 0x2b:
            ne = r.choice([0, 1, 3])
            wr(k, 0x47, 1, ne)
            ent = ENTRIES + 0x100 * i
            wr(k, 0x4c, 4, ent)
            for j in range(ne):
                w.append((ent + 0x42 * j + 4, 4, r.choice([MODELS, MODELS, 0])))
            if PAST[0]:
                # a model past the count, which the loops must not reach
                w.append((ent + 0x42 * ne + 4, 4, MODELS))
        elif kind == 0x38:
            ne = r.choice([0, 1, 3])
            wr(k, 0x1b, 2, ne)
            for j in range(ne):
                wr(k, 0x47 + 0x42 * j + 4, 4, r.choice([MODELS, MODELS, 0]))
            if PAST[0]:
                wr(k, 0x47 + 0x42 * ne + 4, 4, MODELS)
        elif kind == 0x12:
            wr(k, 0x1b, 2, r.choice([0x20, 0x40, 0]))
    # creatures listed at 190504 (some of the things, near the camera)
    crs = [('o', k, 0) for k in things if r.random() < 0.5]
    if MISS[0]:
        crs = []
    for i, c in enumerate(crs):
        w.append((CREATURES + 4 * i, 4, c))
    w.append((COUNT, 4, len(crs)))
    # collision state left by earlier moves
    w += [(0x196d64, 2, r.choice([0, 4, 4, 5, 0x14, r.getrandbits(16)])),
          (0x195ab8, 4, r.choice([0, 0, 0x1401, 0x1400, -1 & 0xffffffff, 0x2000])),
          (0x1940d7, 1, r.choice([0, 0, 0x20, 0x80, 0xa0])),
          (0x1940db, 1, r.choice([0, 0, 0, 8, 0x10, 0x20])),
          (0x195ae8, 1, r.choice([0, 0, 0, 0x20])),
          (0x195dac, 1, r.choice([0, 0, 1])),
          (0x19627d, 1, r.choice([0, 0, 0, 1])),
          (0x196296, 1, r.choice([0, 0, 1])),
          (0x1959ac, 4, r.choice([0, 7])),
          (0x12de00, 4, r.choice([10000, 10000, base[1] - 50, base[1] + 50]) & 0xffffffff),
          (0x196d54, 4, base[0]), (0x196d58, 4, base[1] & 0xffffffff), (0x196d5c, 4, base[2]),
          (0x1962aa, 1, r.choice([0, 0, 0, 1]))]
    w.append((0x195be0 + 0, 4, ('o', cam, 0x47)))
    wr(cam, 0x47 + 0x89, 1, r.choice([0, 0, 0, 8]))
    # the move record
    mx = [(base[0] + r.choice([0, 0, 10, -10, 40, r.randrange(-100, 100)])) & 0xffffffff,
          (base[1] + r.choice([0, 5, -5, 20, -120, r.randrange(-60, 60)])) & 0xffffffff,
          (base[2] + r.choice([0, 0, 10, -10, 40, r.randrange(-100, 100)])) & 0xffffffff]
    for i in range(3):
        w.append((MV + 4 * i, 4, mx[i]))
    for i in range(3):
        w.append((MV + 0xc + 4 * i, 4, r.getrandbits(11)))
    w.append((MV + 0x18, 4, DESTPT))
    w.append((MV + 0x1c, 2, r.choice([0, 1])))
    for i in range(3):
        w.append((ANG + 4 * i, 4, r.getrandbits(11)))
    mover = cam if r.random() < 0.6 else r.choice(things)
    if MISS[0]:
        mover = cam
        w.append((0x196d64, 2, r.choice([4, 5, 0x14])))
    if op in ('creature',):
        wr(mover, 0x93, 4, r.choice([0, 0, 0x1401, -1 & 0xffffffff]))
    ans[0x14a300] = queue(r, recs, 12)
    ans[0x14aa92] = queue(r, recs, 16, zeros=0.5)
    ans[0x14b1c7] = queue(r, recs, 4)
    ans[0x99922] = [r.choice([0, 1]) for _ in range(3)]
    if op == 'place' or op == 'shift':
        o = r.choice([cam] + things)
        kids = [obj(o, 0x80) for _ in range(r.choice([0, 1, 2]))]
        for kd in kids:
            for j, off in enumerate((7, 0xb, 0xf)):
                wr(kd, off, 4, (base[j] + r.randrange(-50, 50)) & 0xffffffff)
            wr(kd, 0, 1, r.choice([2, 0x34, 6]))
            for kk in (1, 3, 5):
                wr(kd, kk, 2, r.getrandbits(11))
        a = [r.randrange(-100, 100) & 0xffffffff, r.randrange(-100, 100) & 0xffffffff,
             r.randrange(-100, 100) & 0xffffffff, r.getrandbits(11), r.getrandbits(11), r.getrandbits(11)]
        return op, [('o', o, 0)] + a, objs, w, ans
    if op == 'near':
        return op, [], objs, w, ans
    if op == 'spot':
        return op, [('o', mover, 0), r.choice([0x32, 100, 0, 0x65])], objs, w, ans
    if op == 'missile':
        if MISS[0]:
            ans[0x14a300] = []
        return op, [('o', mover, 0), r.choice([ANG, 0])], objs, w, ans
    if op == 'sight':
        return op, [('o', mover, 0), ('o', r.choice(things + [cam]), 0)], objs, w, ans
    if aim == 2:
        aim2(r, op, mover, things, objs, w, ans, obj, wr, recs, [holder] + blocks, base)
    return op, [('o', mover, 0)], objs, w, ans


def aim2(r, op, mover, things, objs, w, ans, obj, wr, recs, parents, base):
    """Aim block 2: the broad list past 80h (a 38h object counting 88h..
    90h entries, the sphere answering 0) with and without [1962AA]; faults:
    a parent, a 2Bh list or a hit record past memory."""
    x = r.random()
    if x < 0.35 and op in ('walk', 'creature'):
        ne = r.choice([0x88, 0x90, 0x81, 0x80])
        k = obj(r.choice(parents), 0x2600)
        wr(k, 0, 1, 0x38)
        wr(k, 0x15, 2, 0)
        for j, off in enumerate((7, 0xb, 0xf)):
            wr(k, off, 4, base[j] & 0xffffffff)
        wr(k, 0x1b, 2, ne)
        for j in range(ne):
            wr(k, 0x47 + 0x42 * j + 4, 4, MODELS)
        ans[0x14aa92] = []
        w.append((0x1962aa, 1, r.choice([0, 1])))
    elif x < 0.5:
        k = r.choice(things)
        wr(k, 0, 1, 0x2b)
        wr(k, 0x15, 2, 0)
        wr(k, 0x47, 1, 2)
        wr(k, 0x4c, 4, r.choice([0x7ffff000, 0x1fffff00]))
    elif x < 0.65:
        bad = r.choice([0x7ffffff0, 0x1fffffe0])
        for a in (0x14a300, 0x14aa92, 0x14b1c7):
            v = ans.get(a, [])
            if v:
                v[r.randrange(len(v))] = bad
    elif x < 0.75:
        wr(mover, 0x43, 4, r.choice([0x7fffff00, 0x1ffffff0]))
    elif op in ('walk', 'creature'):
        # a 12h mover bumping a shut door (20h, its model listed): 99922
        # asked when the mover may open it (+241h bit 7, or its class's flag)
        wr(mover, 0, 1, 0x12)
        wr(mover, 0x47 + 0x1fa, 1, r.choice([0x80, 0, 0]))
        wr(mover, 0x47 + 0x43, 1, r.randrange(18))
        k = obj(r.choice(parents), 0x80)
        wr(k, 0, 1, 0x20)
        wr(k, 0x15, 2, r.choice([0, 0x40, 0x100, 0]))
        wr(k, 0x17, 2, r.choice([0, 0, 5]))
        for j, off in enumerate((7, 0xb, 0xf)):
            wr(k, off, 4, base[j] & 0xffffffff)
        wr(k, 0x47, 4, MODELS)
        w.append((0x196d64, 2, 4))
        ans[0x14aa92] = [0] * 4 + ans.get(0x14aa92, [])
    else:
        # a face exactly at the floor kept so far (100000 below): [190BE4]
        # set or not
        w.append((recs[0], 4, 1))
        w.append((recs[0] + 8, 4, 100000))
        w.append((0x190be4, 4, r.choice([0, 1])))
        ans[0x14a300] = [recs[0]] * 2 + ans.get(0x14a300, [])


def terrain(r, w, aim):
    """XnGine's terrain: the map at MAP ([C28BC]), the levels' heights at
    C29B8 (128 dwords), the z origin [C23D4]. Aim block 2: heights large
    enough to overflow 14C021's division (quotient past 32 bits)."""
    w.append((0xc28bc, 4, MAP))
    big = aim == 2 and r.random() < 0.5
    for i in range(128):
        if big:
            v = r.choice([0x7fffff, -0x800000, 0x400000, 0, 0x7fffffff, -0x7fffffff, i * 4])
        else:
            v = r.choice([i * 4, i * 4, r.randrange(0x400), -r.randrange(0x400)])
        w.append((0xc29b8 + 4 * i, 4, v & 0xffffffff))
    w.append((0xc23d4, 4, r.choice([0x10000, r.getrandbits(32), 0])))


def edge_height(r, w):
    """14B45B at a point whose 14C021 quotient is exactly a target at the
    edge of 32 bits (7FFFFFFFh, 80000000h less one either way, and the
    two just past). The point at x & FFh = FFh, the flipped z & FFh = 1
    takes the cell's lower triangle h00 (row, col), h11 (row+1, col+1),
    h01 (row, col+1); there the quotient is FFh*e1 + FEh*e2 for the
    levels' differences h11 - h00 = e1 << 8, h01 - h11 = e2 << 8."""
    terrain(r, w, 0)
    t = r.choice([0x7FFFFFFF, 0x7FFFFFFF, 0x7FFFFFFE, 0x80000000, -0x80000000, -0x7FFFFFFF, -0x80000001])
    # FFh*e1 + FEh*e2 = t: e2 = -t (mod FFh), e1 = (t - FEh*e2)/FFh
    e2 = t // (2 * 0xFF)
    e2 += (-t - e2) % 0xFF
    e1 = (t - 0xFE * e2) // 0xFF
    assert 0xFF * e1 + 0xFE * e2 == t
    row, col = r.randrange(0xFF), r.randrange(0xFF)
    for (dr, dc), lv, v in (((0, 0), 1, 0), ((1, 1), 2, e1), ((0, 1), 3, e1 + e2)):
        w.append((MAP + (((row + dr) & 0xFF) << 8 | ((col + dc) & 0xFF)), 1, lv | r.choice([0, 0x80])))
        w.append((0xc29b8 + 4 * lv, 4, v & 0xffffffff))
    w.append((0xc23d4, 4, 0x10000))
    x = (r.getrandbits(16) << 16) | col << 8 | 0xFF
    z = (0x10000 - (row << 8 | 1)) & 0xffffffff
    return 'height', [x, z], [], w, {}


if __name__ == '__main__':
    main()
