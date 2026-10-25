"""Who sees the player (41347, src/guards.rs `seen`), what is under a
screen point (13F4B with 1497D, 14334, 1410F, 14438, 14096, src/pick.rs)
and knock-back (2F72F, src/damage.rs `knock_back`), against the original
(tests/seen.rs).

A pool-backed world (harness/poolworld.py) every case: the player, then
the case's objects in the order the line lists them (parent, size), their
bodies fill(seed) bytes, then the case's writes (kinds, positions, words,
the people list 199670 and its count, the cells at 1940E4, the camera, the
area kind, the screen and view records, a model's face records and the
pick record in the scratch at 3A0000).

Ops: `seen` calls 41347; `pick x y` calls 13F4B(x, y, 3A0E00h); `knock
target force angle size` calls 2F72F. 4A3EC, 40B83, 8E55F, 7EB0B and
7E815 run for real.

Stubbed and recorded ("addr args", hex): 23C72(a, b) the line of sight
(answered from the line's queue, 0 when empty) and 12A608(x, y) XnGine's
pick (answered with the pick record's address, 3A0F00h).

Line: n op seed args | objects parent:size ... | writes a:s:v ... |
answers | out result | calls | digests (DGROUP, the arena, its top, the
scratch)"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402
from poolworld import PoolWorld  # noqa: E402

SCRATCH = (0x3A0000, 0x2000)
WB = 0x3A0000          # the world block stand-in ([195BDC])
SCREEN = 0x3A0040      # the screen flags word ([195BF8] points here)
VIEW = 0x3A0050        # the view record (+2 its height; [195B68])
OUT = 0x3A0E00         # 13F4B's buffer
REC = 0x3A0F00         # the record XnGine's pick answers with
MODELS = 0x3A1000      # model data: +8 the face count, +3Ch the records' offset
ENTRIES = 0x3A1800     # a 2Bh object's list entries (42h bytes each)
CELLS = 0x1940E4
PEOPLE = 0x199670
PEOPLE_COUNT = 0x1996F4
AIMS = 400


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

    def sight(m):
        calls.append('23c72 %x %x' % (m.reg('eax'), m.reg('edx')))
        m.set_reg('eax', answer(0x23c72))

    def screen_pick(m):
        calls.append('12a608 %x %x' % (m.reg('eax'), m.reg('edx')))
        m.set_reg('eax', REC)

    e.stub(0x23c72, sight)
    e.stub(0x12a608, screen_pick)
    # the scratch lies outside the pool world's restore: put back the
    # session's own bytes before each case (else a case's digest holds an
    # earlier case's writes; the test does the same)
    pw.restore()
    scratch0 = e.read(*SCRATCH)
    for n in range(count + AIMS):
        aim = 0 if n < count else 1
        if n == count:
            # the aim block, its own stream after the random cases
            r = random.Random(int(sys.argv[3]) * 1000 + 1 if len(sys.argv) > 3 else 1001)
        pw.restore()
        e.write(SCRATCH[0], scratch0)
        seed = r.getrandbits(32)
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
        if op == 'knock' and aim:
            # forces against the target's weight (4A3EC probed first): the
            # one that cancels it (force + weight = 0), and those about it
            # (force = weight gives a speed of exactly `size`; below it the
            # product is negative and rounds toward zero)
            wt = e.call(0x4a3ec, eax=args[0])
            args[1] = r.choice([-wt, wt, wt, wt - 1, wt // 2, wt // 3, wt + 1, 2 * wt, 15 * wt, 0, -1]) & 0xffffffff
            if r.random() < 0.6:
                args[3] = r.choice([14, 15, 16, 15, 1, 3, 7, 0x101, -3]) & 0xffffffff
            elif r.random() < 0.7:
                # a large negative size with a force of several weights:
                # the speed wraps past 16 bits, so its rounding shows
                args[1] = r.choice([2, 3, 5, 15]) * wt & 0xffffffff
                args[3] = r.choice([-0x7fff0000, -0x12345, -0x10100, -70000, -0x40000100, -0x2468ac]) & 0xffffffff
        q.clear()
        q.update(ans)
        anss = ' '.join('%x=%s' % (a, ','.join('%x' % v for v in vs)) for a, vs in sorted(q.items())) or '-'
        e.w32(emu.RAND_SEED, seed)
        calls.clear()
        res = 0
        try:
            if op == 'seen':
                res = e.call(0x41347, budget=5_000_000)
            elif op == 'pick':
                res = e.call(0x13f4b, eax=args[0], edx=args[1], ebx=OUT, budget=20_000_000)
            else:
                e.call(0x2f72f, eax=args[0], edx=args[1], ebx=args[2], ecx=args[3], budget=5_000_000)
            out = 'ok'
        except emu.GameExit:
            out = 'exit'
        except emu.Hang:
            out = 'hang'
        except emu.Fault:
            out = 'fault'
        print('%d %s %x %s | %s | %s | %s | %s %x | %s | %s %08x' % (
            n, op, seed, ' '.join('%x' % a for a in args) or '-', ' '.join('%d:%x' % t for t in objs),
            ' '.join('%x:%d:%x' % (a, s, v & ((1 << (8 * s)) - 1)) for a, s, v in ws), anss, out, res & 0xffffffff,
            ' ; '.join(calls) or '-', pw.digests(), fnv(e.read(*SCRATCH))))


def at(t, made, world):
    """A write's address or value naming an object by index (('o', k,
    offset)) or the world (('world', offset)) made concrete."""
    if not isinstance(t, tuple):
        return t
    if t[0] == 'o':
        return made[t[1]] + t[2]
    return world + t[1]


def case(r, aim):
    op = r.choice(['seen', 'pick', 'pick', 'knock'])
    objs, w, ans = [], [], {}

    def obj(parent=-1, size=0x80):
        objs.append((parent, size))
        return len(objs) - 1

    def wr(k, off, s, v):
        w.append((('o', k, off), s, v))

    area = r.choice([0, 1, 2, 3, 1, 2])
    w.append((0x1789fa, 1, area))
    cam = obj(-1, 0x80)
    w.append((0x195aa4, 4, ('o', cam, 0)))
    if op == 'seen':
        return ('seen', []) + seen_case(r, aim, objs, w, ans, obj, wr)
    if op == 'knock':
        return ('knock',) + knock_case(r, aim, objs, w, ans, obj, wr)
    return ('pick',) + pick_case(r, aim, area, cam, objs, w, ans, obj, wr)


def seen_case(r, aim, objs, w, ans, obj, wr):
    n = r.choice([0, 1, 2, 4, 8, 12])
    people = []
    for _ in range(n):
        k = obj(-1, 0x80)
        pic = r.choice([399, 399, 398, 400, r.randrange(0x1ff)])
        wr(k, 0x1b, 2, (pic << 7) | r.randrange(0x80))
        people.append(('o', k, 0))
    slots = people + [0] * r.choice([0, 1, 3])
    if aim and r.random() < 0.3:
        # a person past memory: the original faults reading its picture
        slots.insert(r.randrange(len(slots) + 1), r.choice([0x7ffff000, 0xfffffff0]))
    r.shuffle(slots)
    for i, s in enumerate(slots):
        w.append((PEOPLE + 4 * i, 4, s))
    cnt = r.choice([len(slots), len(slots), max(0, len(slots) - 1), len(slots) + 1, 0])
    if aim and r.random() < 0.2:
        cnt = r.choice([0x80000000, 0xffffffff])
    w.append((PEOPLE_COUNT, 4, cnt))
    w.append((0x19627f, 1, r.getrandbits(8)))
    ans[0x23c72] = [r.choice([0, 0, 1, 1, 2, 3, 0x100]) for _ in range(len(slots) + 2)]
    return objs, w, ans


def knock_case(r, aim, objs, w, ans, obj, wr):
    t = obj(-1, 0x300)
    kind = r.choice([0x12, 0x12, 0x12, 2, 2, 0x22])
    if aim:
        # a creature that can be moved and isn't already: the formula runs
        kind = r.choice([0x12, 0x12, 0x12, 2])
    wr(t, 0, 1, kind)
    mon = r.choice([r.randrange(0x2b), r.randrange(0x2b), 0x2b, 0x2c, 0x80, r.getrandbits(8)])
    if aim:
        mon = r.choice([k for k in range(0x2b) if k not in (0x12, 0x17)] + [0x2b, 0x2c])
    wr(t, 0x47 + 0x43, 1, mon)
    wr(t, 0x47 + 0x1f8, 1, 0 if aim and r.random() < 0.8 else r.choice([0, 0, 0x10, 0x11, r.getrandbits(8)]))
    wr(t, 0x47 + 0x40, 1, r.getrandbits(8))
    if kind == 2:
        wr(t, 0x47 + 0x20, 2, r.choice([3, 0x17, 1, 2]))
        wr(t, 0x47 + 0x22, 2, r.choice([0x12, 0, 3]))
        wr(t, 0x47 + 0x39, 4, r.choice([0, 1, 4, 0x28, 0x100, r.getrandbits(16)]))
        wr(t, 0x47 + 0x31, 1, r.getrandbits(8))
    for _ in range(r.choice([0, 0, 1, 3]) if not aim or r.random() < 0.3 else 0):
        c = obj(t, 0x80)
        wr(c, 0, 1, r.choice([2, 2, 0x12]))
        wr(c, 0x47 + 0x20, 2, r.choice([1, 2, 3, 0x17]))
        wr(c, 0x47 + 0x39, 4, r.choice([0, 1, 10, 0x50, r.getrandbits(12)]))
    force = r.choice([0, 1, 10, 50, 100, 0x200, -10, -1, r.randrange(-0x400, 0x4000)])
    size = r.choice([0, 1, 2, 10, 50, -2, r.randrange(-0x100, 0x400)])
    if aim:
        size = r.choice([size, 0x7fffffff, -0x80000000, 0x10000])
    return [('o', t, 0), force & 0xffffffff, r.getrandbits(16), size & 0xffffffff], objs, w, ans


def model(w, at, nfaces, r):
    """A model's data at `at`: nfaces face records from +40h (each [0]
    * 8 + 8 bytes); its records' addresses."""
    w.append((at + 8, 4, nfaces))
    w.append((at + 0x3c, 4, 0x40))
    recs, p = [], at + 0x40
    for _ in range(nfaces):
        k = r.choice([0, 1, 2])
        w.append((p, 1, k))
        recs.append(p)
        p += k * 8 + 8
    return recs


def pick_case(r, aim, area, cam, objs, w, ans, obj, wr):
    # the screen: full (limit 199) or the view's height
    w += [(0x195bf8, 4, SCREEN), (SCREEN, 2, r.choice([0, 1, 1, 0x100])), (0x195b68, 4, VIEW),
          (VIEW + 2, 2, r.choice([0x90, 0xa0, 199, 100]))]
    x = r.randrange(320)
    y = r.choice([r.randrange(200), 199, 200, 0x90, 0x91, 0xa0, 0xa1, 100, 101, -1 & 0xffffffff])
    # the camera's parent: the world (kind 1 or not) or a holder
    where = r.choice(['world', 'world', 'holder'])
    w.append((('world', 0), 1, r.choice([1, 1, 0x30, 4])))
    holder = obj(-1, 0x80)
    if where == 'holder':
        w.append((('o', cam, 0x43), 4, ('o', holder, 0)))
    w.append((('o', holder, 0x15), 2, r.choice([0, 1])))
    w.append((('o', holder, 0), 1, r.choice([0x26, 0x2f, 0x2b, 4])))
    w += [(0x19629f, 1, r.choice([0, 0, 1])), (0x142340, 1, r.choice([0, 0, 1])),
          (0x1959ac, 4, r.choice([0, 1, 5, 0x10005, r.getrandbits(32)]))]
    # positions: the camera at the world's corner plus a little, so the
    # cell walks reach the first cells
    base = [r.randrange(0x400, 0x2000), 0, r.randrange(0x400, 0x2000)]
    for i, k in enumerate((7, 0xb, 0xf)):
        wr(cam, k, 4, base[i])
    w += [(('world', 7), 4, 0), (('world', 0xf), 4, 0), (('world', 0x1b), 2, r.choice([0, 0, 0xffff])),
          (0x195bdc, 4, WB), (WB + 0x20, 1, r.choice([1, 2, 4])), (WB + 0x21, 1, r.choice([1, 2, 4])),
          (0x195ce0, 4, 0), (0x195ce4, 4, 0)]
    blocks = [obj(-1, 0x80) for _ in range(r.choice([0, 1, 2]))]
    for b in blocks:
        cx, cz = base[0] // (0x400 if area == 3 else 0x1000), base[2] // (0x400 if area == 3 else 0x1000)
        i = (cz + r.choice([0, 0, 1])) * 32 + cx + r.choice([0, 0, 1])
        w.append((CELLS + 4 * i, 4, ('o', b, 0)))
    # the things: flats, models and lists, under the holder, blocks, the
    # world or each other
    things = []
    recs = model(w, MODELS, r.choice([1, 3, 6]), r)
    flats = []
    for i in range(r.choice([2, 4, 6, 9])):
        parent = r.choice([-1, -1, holder] + blocks + things[-2:])
        kind = r.choice([2, 8, 0x12, 0x21, 0x22, 0x22, 0x2c, 0x35, 6, 0x20, 0x2b, 0x38, 0x26, 0x2f, 3, 0x13,
                         r.randrange(0x40)])
        size = 0x300 if kind == 0x38 else 0x80
        k = obj(parent, size)
        things.append(k)
        wr(k, 0, 1, kind)
        wr(k, 0x15, 2, r.choice([0, 0, 1]))
        if kind in (2, 8, 0x12, 0x21, 0x22, 0x2c, 0x35, 3, 0x13):
            wr(k, 0x2f, 4, r.choice([REC, REC, REC + 8]))
            wr(k, 1, 2, r.choice([0, 1, 5, r.getrandbits(16)]))
            flats.append(k)
        elif kind in (6, 0x20):
            wr(k, 0x47, 4, MODELS)
        elif kind == 0x2b:
            ne = r.choice([0, 1, 3])
            wr(k, 0x47, 1, ne)
            ent = ENTRIES + 0x100 * i
            wr(k, 0x4c, 4, ent)
            for j in range(ne):
                w.append((ent + 0x42 * j + 4, 4, MODELS))
        elif kind == 0x38:
            ne = r.choice([0, 1, 3])
            # (aim: a count with a high byte, read as a word)
            # (101h: a byte read would stop after entry 0)
            wr(k, 0x1b, 2, 0x101 if aim and ne == 3 and r.random() < 0.5 else ne)
            for j in range(ne):
                wr(k, 0x47 + 0x42 * j + 4, 4, MODELS)
                wr(k, 0x47 + 0x42 * j, 2, r.getrandbits(16))
                wr(k, 0x47 + 0x42 * j + 2, 1, r.getrandbits(8))
    # the pick record: nothing (1), a flat (0) or a model
    sort = r.choice(['none', 'flat', 'flat', 'model', 'model', 'model'])
    face = r.choice(recs + [r.choice(recs) + 1, 0])
    if sort == 'none':
        w += [(REC, 4, face), (REC + 4, 4, 1)]
    elif sort == 'flat':
        w += [(REC, 4, face), (REC + 4, 4, 0)]
    else:
        target = [k for k in things if objs[k][1] == 0x300 or True]
        k = r.choice(target)
        kind_of = dict((a[1], v) for a, s, v in w if isinstance(a, tuple) and a[0] == 'o' and a[2] == 0 and s == 1)
        kk = kind_of.get(k)
        if kk == 0x2b:
            m = ENTRIES + 0x100 * things.index(k) + 4 + 0x42 * r.choice([0, 1, 2])
        elif kk == 0x38:
            m = ('o', k, 0x47 + 0x42 * r.choice([0, 1, 2]) + 4)
        else:
            m = ('o', k, 0x47)
        w += [(REC, 4, face), (REC + 4, 4, m)]
    if aim:
        aim_pick(r, w, sort, face)
        if r.random() < 0.3:
            # a top-level 38h object counting 101h entries, the one picked
            # its entry 1 or 2 (a byte read of the count stops after 0)
            k = obj(-1, 0x300)
            wr(k, 0, 1, 0x38)
            wr(k, 0x15, 2, 0)
            wr(k, 0x1b, 2, 0x101)
            for j in range(3):
                wr(k, 0x47 + 0x42 * j + 4, 4, MODELS + 0x400)
            w += [(REC, 4, face), (REC + 4, 4, ('o', k, 0x47 + 0x42 * r.choice([1, 2]) + 4))]
    return [x, y], objs, w, ans


def aim_pick(r, w, sort, face):
    """Aim block: old bytes in the buffer before its memset; a view
    taller than 7FFFh (its height read as a word); in a dungeon walked
    from the world, the world itself the thing picked (a 22h flat or a
    6 model), which a walk from its children would never meet."""
    w += [(OUT + i, 1, r.getrandbits(8) | 1) for i in range(0x14)]
    if r.random() < 0.3:
        w += [(SCREEN, 2, 0), (VIEW + 2, 2, r.choice([0x8000, 0xffff, 0x9000]))]
    if r.random() < 0.4:
        w += [(0x1789fa, 1, 3), (0x19629f, 1, 1)]
        if sort == 'flat' or r.random() < 0.5:
            fr = r.choice([0, 5])
            w += [(('world', 0), 1, 0x22), (('world', 0x2f), 4, REC), (('world', 1), 2, fr), (0x1959ac, 4, fr),
                  (0x142340, 1, 0), (REC, 4, face), (REC + 4, 4, 0)]
        else:
            w += [(('world', 0), 1, 6), (('world', 0x47), 4, MODELS), (REC, 4, face), (REC + 4, 4, ('world', 0x47))]


if __name__ == '__main__':
    main()
