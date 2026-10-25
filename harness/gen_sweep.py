"""support.c's sweep of the objects about the player (src/sweep.rs,
tests/sweep.rs): 7DC28 with 7D819, 7DB77/7DBDC, 7EB0B/7E815, 2586B,
26081, 2599F, 79913, 8B29A, 85992, 8591A, 86041/86093, run for real; the
hit queue 7D7BA and the deletions 7D723 too.

A pool-backed world (harness/poolworld.py) every case: the player
(300h) and its containers, then the case's objects in the order the line
lists them (parent, size): a holder, the camera, cell blocks and the
things the sweep meets, their bodies fill(seed) bytes, then the case's
writes (kinds, positions, words, the block fields 2586B/2599F/79913
read, the globals: the area kind, the flags, the frames, the water, the
compass mode, the map cells at 1940E4 and the world block at 3A0000).

Stubbed and recorded ("addr args", hex): 2455D(obj) the floor (answered
from the line's queue, 100000 when empty), 78566(obj, kind), 5C448(spell,
0) (answered), 5ABE6, and 2257C (obj, 0, the 7 dwords at EBX, ECX; its
report bit 0 in [196D64] from the queue).

Line: n seed | objects parent:size ... | writes a:s:v ... | answers |
out | calls | digests (DGROUP, the arena, its top, the scratch) seed"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402
from poolworld import PoolWorld  # noqa: E402

SCRATCH = (0x3A0000, 0x2000)
WB = 0x3A0000          # the world block stand-in ([195BDC])
RECORDS = 0x3A0100     # its building records (+2Bh), 1Ah bytes each
KINDS = 0x18487E
AIMS = 400
AIMS2 = 300
AIMS3 = 60
CELLS = 0x1940E4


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

    def plain(addr, n, default=0):
        def fn(m):
            args = [m.reg(x) for x in ('eax', 'edx', 'ebx', 'ecx')[:n]]
            calls.append(' '.join('%x' % v for v in [addr] + args))
            m.set_reg('eax', answer(addr, default))
        return fn

    def collide(m):
        to = m.reg('ebx')
        v = [m.reg('eax'), m.reg('edx')] + [m.u32(to + 4 * i) for i in range(7)] + [m.reg('ecx')]
        calls.append(' '.join('%x' % x for x in [0x2257c] + v))
        m.w16(0x196d64, (m.u16(0x196d64) & 0xfffe) | answer(0x2257c))
        v = answer(0x2257d, None)
        if v is not None:
            # what the move reports besides: the surface and the floor
            m.w8(0x196277, v & 0xff)
            m.w32(0x195c74, v)

    e.stub(0x2455d, plain(0x2455d, 1, 100000))
    e.stub(0x78566, plain(0x78566, 2))
    def flight(m):
        o = m.reg('eax')
        calls.append('5c448 %x %x' % (o, m.reg('edx')))
        m.set_reg('eax', answer(0x5c448))
        if answer(0x5c449):
            # the flight met something: the hit queued (as 5C448 does)
            k = m.u32(0x195d5c)
            m.w32(0x1a4fe8 + 8 * k, o)
            m.w32(0x1a4fec + 8 * k, o)
            m.w32(0x195d5c, k + 1)

    e.stub(0x5c448, flight)
    e.stub(0x5abe6, plain(0x5abe6, 3))
    e.stub(0x2257c, collide)
    if os.environ.get("SWEEP_DEBUG"):
        def trace(tag):
            def fn(m):
                calls.append('#%s %x %x' % (tag, m.reg('eax'), m.reg('edx')))
                return emu.PASS
            return fn
        for a, t in [(0x2599f, 'place'), (0x259f0, 'reached'), (0x25a15, 'frames-ok'), (0x25ae1, 'make')]:
            e.stub(a, trace(t))
    fish = [k for k in range(0x2b) if e.u16(KINDS + 0x1d * k) & 0x40] or [0x10]
    for n in range(count + AIMS + AIMS2 + AIMS3):
        aim = 0 if n < count else 1 if n < count + AIMS else 2 if n < count + AIMS + AIMS2 else 3
        if n in (count, count + AIMS, count + AIMS + AIMS2):
            # the aim blocks, each its own stream after the random cases
            r = random.Random(int(sys.argv[3]) * 1000 + aim if len(sys.argv) > 3 else 1000 + aim)
        pw.restore()
        seed = r.getrandbits(32)
        objs, w, extra = case(r, e, fish, aim)
        player = pw.player(size=0x300)
        made = []
        for parent, size in objs:
            p = {-1: pw.world(), -2: player}.get(parent, made[parent] if parent >= 0 else 0)
            made.append(pw.child(p, size))
        for k, o in enumerate(made):
            size = objs[k][1]
            e.write(o + 0x47, fill(seed * 64 + k, size))
        ws = resolve(w, made, pw.world(), player + 0x47)
        for a, s, v in ws:
            e.write(a, (v & ((1 << (8 * s)) - 1)).to_bytes(s, 'little'))
        q.clear()
        q.update({0x2455d: [r.choice([100000, 100000, r.randrange(-500, 500) & 0xffffffff]) for _ in range(8)],
                  0x5c448: [r.choice([0, 0, 1]) for _ in range(8)],
                  0x2257c: [r.choice([0, 1]) for _ in range(8)]})
        q.update(extra)
        ans = ' '.join('%x=%s' % (a, ','.join('%x' % v for v in vs)) for a, vs in sorted(q.items()))
        e.w32(emu.RAND_SEED, seed)
        calls.clear()
        try:
            e.call(0x7dc28, budget=20_000_000)
            out = 'ok'
        except emu.GameExit:
            out = 'exit'
        except emu.Hang:
            out = 'hang'
        except emu.Fault:
            out = 'fault'
        print('%d %x | %s | %s | %s | %s | %s | %s %08x %x' % (
            n, seed, ' '.join('%d:%x' % t for t in objs),
            ' '.join('%x:%d:%x' % (a, s, v & ((1 << (8 * s)) - 1)) for a, s, v in ws), ans, out,
            ' ; '.join(calls) or '-', pw.digests(), fnv(e.read(*SCRATCH)), e.u32(emu.RAND_SEED)))


def resolve(w, made, world, block):
    """Writes whose address or value names an object by index (('o', k,
    offset)), the world (('world', offset)) or the player's block
    (('player', offset)) made concrete."""
    def at(t):
        if not isinstance(t, tuple):
            return t
        if t[0] == 'o':
            return made[t[1]] + t[2]
        return (world if t[0] == 'world' else block) + t[1]
    return [(at(a), s, at(v)) for a, s, v in w]


def lcg_roll(seed):
    """1 + rand() % 200 right after srand(seed) (79913's roll in 2599F)."""
    s = (seed * 0x41C64E6D + 0x3039) & 0xffffffff
    return 1 + ((s >> 16) & 0x7fff) % 200


def case(r, e, fish, aim=False):
    """The case's objects (parent index, -1 the world, -2 the player;
    size), writes and the aim block's answers."""
    area = r.choice([1, 2, 3, 1, 2, 3, 0])
    objs, w = [], []

    def obj(parent, size=0x300):
        objs.append((parent, size))
        return len(objs) - 1

    def wr(k, off, s, v):
        w.append((('o', k, off), s, v))

    # the holder the camera stands in: the world itself (kind 1: the town
    # cells), a building (2Bh, +15h bit 0) or something else
    holder = obj(-1)
    where = r.choice(['world', 'world', 'building', 'other'])
    cam = obj(-1 if where == 'world' else holder, 0x80)
    wr(holder, 0, 1, 0x2b if where == 'building' else r.choice([0x2b, 0x30, 4]))
    wr(holder, 0x15, 2, r.choice([1, 1, 0, 0x101]))
    wr(holder, 0x1b, 2, r.choice([0, 1, 2, 0xffff, r.randrange(4)]))
    base = [r.randrange(-0x8000, 0x8000), r.randrange(-500, 500), r.randrange(-0x8000, 0x8000)]
    if aim == 1 and r.random() < 0.15:
        # high up: a fish's marker under water 10000 needs its top 14h over
        base[1] = r.choice([9980, 9990, 10000, 9979])
    for i, k in enumerate((7, 0xb, 0xf)):
        wr(cam, k, 4, base[i])
    wr(cam, 1, 2, r.getrandbits(16))
    # cell blocks (each a list of things under it)
    blocks = [obj(-1, 0x80) for _ in range(r.choice([0, 1, 2, 3]))]
    reach = [0x7f, 0x80, 0x81, 0x17f, 0x180, 0x181, 0x27f, 0x280, 0x281, 0x2ff, 0x300, 0x301, 0x3ff, 0x400,
             0x401, 0x7ff, 0x800, 0xfff, 0x1000, 0x1001, 0x2000]
    things = []
    nthings = r.choice([3, 5, 8, 12])
    for i in range(nthings):
        parent = r.choice([-1, -1, holder, holder] + blocks + things[-3:])
        k = obj(parent)
        things.append(k)
        kind = r.choice([0x12, 0x12, 0x22, 0x22, 0x22, 0x21, 0x21, 2, 2, 9, 0x35, 0x26, 0x2f, 0x2b, r.randrange(0x40)])
        wr(k, 0, 1, kind)
        # where it stands: the reach limits from the camera across and up
        d = r.choice(reach + [r.randrange(0x3000)])
        ang = r.choice(['x', 'z', 'xz'])
        dx = d if ang in 'x' else (d * 2 // 3 if ang == 'xz' else 0)
        dz = d if ang == 'z' else (d * 2 // 3 if ang == 'xz' else 0)
        sx, sz = r.choice([1, -1]), r.choice([1, -1])
        dy = r.choice([0, 0, r.choice(reach), -r.choice(reach), r.randrange(-0x400, 0x400), -0x300, -0x301, 0x80, 0x81,
                       -0x80, -0x81])
        wr(k, 7, 4, base[0] + sx * dx)
        wr(k, 0xb, 4, base[1] + dy)
        wr(k, 0xf, 4, base[2] + sz * dz)
        wr(k, 0x17, 2, r.choice([0, 1, 2, 3, 4, 5, 6, 7, r.randrange(0x900), 0x7ff, 0x800]))
        wr(k, 0x15, 2, r.choice([0, 0, 0x2000, 0x200, 0x10, 1, r.getrandbits(16)]))
        wr(k, 0x26, 1, r.choice([0, 0, 0, 1]))
        if kind == 0x22:
            sub = r.choice([0xf, 0x10, 0xf, 0x10, 0x13, 0x14, 0x13, 0x14, r.randrange(0x20)])
            wr(k, 0x1b, 2, (r.getrandbits(11) << 5) | sub)
            wr(k, 0x19, 2, r.choice([0, 0, r.getrandbits(16)]))
            wr(k, 0x13, 2, r.choice([r.randrange(0x2b), r.choice(fish), 0x80 | r.randrange(0x12), r.getrandbits(16)]))
            wr(k, 0x1f, 4, r.getrandbits(32))
            wr(k, 0x23, 1, r.getrandbits(8))
        elif kind == 0x21:
            wr(k, 0x1b, 2, r.choice([(0xd2 << 7) | r.randrange(0x80), (0xd2 << 7) | r.randrange(0x10), 0xd8 << 7,
                                     (0xd8 << 7) | r.randrange(0x80), 0x6600, r.getrandbits(16)]))
        elif kind == 2:
            wr(k, 0x8a, 2, r.choice([0xffff, 0, r.getrandbits(16)]))
        elif kind == 0x12:
            wr(k, 0x47 + 0x1fa, 1, r.choice([0x92, r.randrange(0x2b), r.getrandbits(8)]))
            wr(k, 0x47 + 0x40, 2, r.choice([0, 0x40, r.getrandbits(16)]))
            wr(k, 0x47 + 0x225, 2, r.getrandbits(16))
        if kind == 0x22:
            # what a creature made from it notices by (79913: +8Ah)
            wr(k, 0x8a, 1, r.choice([r.randrange(0x2b), 0x2b, 0x2c, r.getrandbits(8)]))
        # what a creature turned back into its marker leaves behind
        if kind == 0x12 and r.random() < 0.5:
            c = obj(k, 0x80)
            wr(c, 0, 1, r.choice([2, 2, 9, 0x21]))
            wr(c, 0x26, 1, r.choice([0, 0, 1]))
            wr(c, 0x69, 2, r.choice([0x12, 0x12, 0]))
            wr(c, 0x67, 2, r.choice([3, 3, 2]))
    # the globals
    neg = [-0x9000, -0x401, -0x8000] if aim == 1 else []
    ox, oz = r.choice([0, 0x200, 0x4000, r.randrange(0x8000)] + neg), r.choice([0, 0x200, 0x4000, r.randrange(0x8000)] + neg)
    g = [(0x1789fa, 1, area), (0x1940d6, 1, r.choice([0, 0x10, 0x40, 0x50, r.getrandbits(8)])),
         (0x1959ac, 4, r.choice([0, 4, 5, 6, 100])), (0x12de00, 4, r.choice([10000, 10000, base[1] + r.randrange(-60, 60)])),
         (0x196d64, 2, r.getrandbits(16)), (0x196277, 1, r.getrandbits(8)), (0x195c74, 4, r.getrandbits(32)),
         (0x1940d7, 1, r.getrandbits(8)), (0x1940db, 1, r.getrandbits(8)), (0x196293, 1, r.getrandbits(8)),
         (0x195ce0, 4, ox), (0x195ce4, 4, oz),
         (0x195bdc, 4, WB), (WB + 0x20, 1, r.choice([0, 1, 2, 4, 8])), (WB + 0x21, 1, r.choice([0, 1, 2, 4, 8])),
         (WB + 0x2b, 4, RECORDS), (0x195a9c, 4, r.choice([0, RECORDS + 0x1a * r.randrange(3)]))]
    for i in range(4):
        g.append((RECORDS + 0x1a * i + 0x18, 1, r.choice([0x11, 0x12, 0x13, 0x14, 0x10, 0x15, r.getrandbits(8)])))
    g.append((0x195aa4, 4, ('o', cam, 0)))
    for a, s, v in g:
        w.append((a, s, v))
    # the world's corner and map (FFFFh: none)
    # (the aim block's corner may lie past the camera: negative cells)
    far = [0, 0x1000, 0x2800, 0x7fff] + ([-0x800, -0x1001, -0x1800, -0x401, -0x3ff] if aim == 1 else [])
    wx, wz = base[0] - r.choice(far), base[2] - r.choice(far)
    w += [(('world', 7), 4, wx), (('world', 0xf), 4, wz), (('world', 0x1b), 2, r.choice([0, 0, 0xffff]))]
    # the player: the compass's mode (+221h), +2Ah, +A3h
    w += [(('player', 0x221), 1, r.choice([0, 1, 2, 3])), (('player', 0x2a), 2, r.randrange(-50, 200)),
          (('player', 0xa3), 2, r.randrange(-50, 200))]
    # the map cells (empty as booted) get the blocks, about the camera
    for b in blocks:
        if area == 3:
            cx = int((base[0] - wx + ox) / 0x400)
            cz = int((base[2] - wz + oz) / 0x400)
            i = (cz + r.choice([0, 1, -1, 0])) * 32 + cx + r.choice([0, 1, -1, 0])
        else:
            cx, cz = int((base[0] - wx) / 0x1000), int((base[2] - wz) / 0x1000)
            i = (cz + r.choice([0, 1, -1])) * 32 + cx + r.choice([0, 1, -1])
        if 0 <= i < 0x400:
            w.append((CELLS + 4 * i, 4, ('o', b, 0)))
    extra = {}
    if aim == 1:
        aims(r, e, area, w, extra, things, blocks, cam, base, fish, obj, wr)
    elif aim == 2:
        aims2(r, w, base, obj, wr)
    elif aim == 3:
        aims3(r, w, base, obj, wr)
    return objs, w, extra


def aims3(r, w, base, obj, wr):
    """Aim block 3: a dungeon camera just before the corner (an offset
    of -1..-3FFh: cell 0 truncated, not -1), with blocks in rows and
    columns 0 and 1 (and at -1, 3FFh's side)."""
    ax, az = r.choice([(True, False), (False, True), (True, True)])
    dx = -r.randrange(1, 0x400) if ax else r.randrange(0x400)
    dz = -r.randrange(1, 0x400) if az else r.randrange(0x400)
    w += [(0x1789fa, 1, 3), (0x195ce0, 4, 0), (0x195ce4, 4, 0),
          (('world', 7), 4, base[0] - dx), (('world', 0xf), 4, base[2] - dz)]
    for i in (0, 1, 0x20, 0x21, 2, 0x40, 0x41):
        if r.random() < 0.6:
            b = obj(-1, 0x80)
            d = obj(b)
            wr(d, 0, 1, 0x35)
            w.append((CELLS + 4 * i, 4, ('o', b, 0)))


def aims2(r, w, base, obj, wr):
    """Aim block 2: a creature's marker at the edges of the exact reach,
    or a dungeon camera in the cells at the map's edges with blocks
    beside it."""
    w += [(0x1959ac, 4, 5), (0x1940d6, 1, 0)]
    if r.random() < 0.5:
        w.append((0x1789fa, 1, r.choice([0, 2, 3])))
        lim = {0: (0x80, 0x400), 1: (0x80, 0x180), 2: (0x80, 0x280), 3: (0x180, 0x300), 6: (0x100, 0x300),
               4: (0x80, 0x300), 5: (0x300, 0x300)}
        for _ in range(r.choice([2, 3, 4])):
            ws = r.choice(list(lim))
            dy, d = lim[ws]
            d += r.choice([0, 0, 1, -1])
            dy = r.choice([0, dy, dy + 1, -dy, -dy - 1, dy - 1])
            k = obj(-1)
            wr(k, 0, 1, 0x22)
            wr(k, 0x1b, 2, (r.getrandbits(11) << 5) | r.choice([0xf, 0x10]))
            wr(k, 0x19, 2, r.randrange(1, 0x10000))
            wr(k, 0x13, 2, r.randrange(0x2b))
            wr(k, 0x15, 2, 0)
            wr(k, 0x17, 2, ws)
            wr(k, 7, 4, base[0] + d)
            wr(k, 0xb, 4, base[1] + dy)
            wr(k, 0xf, 4, base[2])
        return
    # the camera's cell: x 31 (z even or odd), x 0 with z odd, idx 1Fh,
    # idx 3E0h, or an odd x below 31 with z odd
    x, z = r.choice([(31, r.randrange(0, 31, 2)), (31, r.randrange(1, 32, 2)), (0, r.randrange(1, 32, 2)),
                     (31, 0), (0, 31), (r.randrange(1, 31, 2), r.randrange(1, 32, 2))])
    w += [(0x1789fa, 1, 3), (0x195ce0, 4, 0), (0x195ce4, 4, 0),
          (('world', 7), 4, base[0] - (x * 0x400 + r.randrange(0x400))),
          (('world', 0xf), 4, base[2] - (z * 0x400 + r.randrange(0x400)))]
    idx = x + z * 32
    for i in (idx - 1, idx + 1, idx - 0x20, idx + 0x20, idx + 0x21, idx - 0x21):
        if r.random() < 0.7:
            b = obj(-1, 0x80)
            d = obj(b)
            wr(d, 0, 1, 0x35)
            w.append((CELLS + 4 * i, 4, ('o', b, 0)))


def aims(r, e, area, w, extra, things, blocks, cam, base, fish, obj, wr):
    """The aim block's additions (each case a few of them)."""
    # stale lists from before the sweep (it clears them): the nearest
    # flat, a deletion and a hit queued
    if r.random() < 0.3 and things:
        t = r.choice(things)
        w += [(0x1a3f1c, 4, ('o', t, 0)), (0x195d68, 4, 1), (0x1a51e8, 4, ('o', t, 0)),
              (0x195d5c, 4, 1), (0x1a4fe8, 4, ('o', t, 0)), (0x1a4fec, 4, ('o', t, 0))]
    # missiles in flight that meet something (the hit queued and cast)
    extra[0x5c449] = [r.choice([0, 1, 1]) for _ in range(8)]
    # the move reports a surface and a floor (restored after)
    extra[0x2257d] = [r.getrandbits(32) for _ in range(8)]
    # low memory a flat's marker (18h) or an empty cell (3Fh) reads
    if r.random() < 0.3:
        w.append((0x18, 1, r.choice([0x11, 0x12, 0x14, 1, 7])))
    if r.random() < 0.3 and things:
        w.append((0x3f, 4, ('o', r.choice(things), 0)))
    # the camera itself a building (2Bh, +15h bit 0)
    if r.random() < 0.2:
        wr(cam, 0, 1, 0x2b)
        wr(cam, 0x15, 2, 1)
        wr(cam, 0x1b, 2, r.randrange(4))
    # nested things whose parent doesn't open (+15h bit 0) in the cells
    for b in blocks:
        if r.random() < 0.6:
            p = obj(b)
            wr(p, 0, 1, r.choice([0x35, 0x2b, 0x22]))
            wr(p, 0x15, 2, r.choice([1, 0x201, 0]))
            c = obj(p)
            wr(c, 0, 1, r.choice([0x35, 0x35, 0x12]))
            wr(c, 7, 4, base[0])
            wr(c, 0xb, 4, base[1])
            wr(c, 0xf, 4, base[2])
    # items under the player (direct and in something it carries), for
    # the compass's mode 0
    if r.random() < 0.4:
        w += [(0x1940d6, 1, 0x10 | r.choice([0, 0x40])), (('player', 0x221), 1, 0)]
        holder = obj(-2)
        for parent in (-2, holder, -1):
            i = obj(parent)
            wr(i, 0, 1, 2)
            wr(i, 0x8a, 2, r.choice([0, 1]))
            wr(i, 7, 4, base[0] + r.choice([0x10, 0x7ff, 0x800]))
            wr(i, 0xb, 4, base[1])
            wr(i, 0xf, 4, base[2])
    # flats of file 0D2h with frames in the table at 187B3C (and beside
    # it), one at distance 800h exactly and two at the same distance
    if r.random() < 0.4:
        frames = [0, 1, 6, 0x10, 0x11, 0x12, 0x13, 0x14, 2, 7, 0xf, 0x15, 0x7f]
        d = r.choice([0x800, 0x7ff, 0x100])
        for _ in range(r.choice([1, 2, 2])):
            f = obj(-1)
            wr(f, 0, 1, 0x21)
            wr(f, 0x1b, 2, (0xd2 << 7) | r.choice(frames))
            wr(f, 7, 4, base[0] + d)
            wr(f, 0xb, 4, base[1])
            wr(f, 0xf, 4, base[2])
            wr(f, 0x15, 2, 0)
    # a marker placing a creature whose notice roll lands on the chance
    if r.random() < 0.7:
        k = obj(-1)
        sub = r.choice([0xf, 0x10])
        seed = r.randrange(1, 0x10000)
        roll = lcg_roll(seed)
        kind = r.choice([0x2b, 0x2b, 0x2a, r.randrange(0x2b), 0x30, 0xff])
        flags = r.choice([0x10, 0x50])
        wr(k, 0, 1, 0x22)
        wr(k, 0x1b, 2, (r.getrandbits(11) << 5) | sub)
        wr(k, 0x19, 2, seed)
        wr(k, 0x13, 2, r.randrange(0x2b) if r.random() < 0.5 else r.choice(fish))
        wr(k, 0x15, 2, 0)
        wr(k, 0x17, 2, 0)
        wr(k, 0x8a, 1, kind)
        wr(k, 7, 4, base[0])
        wr(k, 0xb, 4, base[1])
        wr(k, 0xf, 4, base[2])
        w += [(0x1959ac, 4, 5), (0x1940d6, 1, flags), (0x1789fa, 1, area if area != 1 else 2)]
        # water for a fish: at the edge of its top 14h over the marker
        w.append((0x12de00, 4, r.choice([10000, base[1] + 0x14 + r.choice([-1, 0, 1]), base[1] + 0x14])))
        target = roll + r.choice([-1, 0, 0, 1])
        start = -0x19 if flags & 0x40 else 10
        a2 = r.choice([0, 5, -5, 7, 14])
        eff = 0
        if kind < 0x2b:
            # the player's effect (2Ch, FFh) among its spells, with decoys
            if r.random() < 0.6:
                eff = r.randrange(1, 40)
                s = obj(-2)
                slot = r.randrange(3)
                wr(s, 0, 1, 9)
                wr(s, 0x47 + 2 * slot, 1, 0x2c)
                wr(s, 0x48 + 2 * slot, 1, 0xff)
                wr(s, 0x9d + slot, 1, eff)
                for o in range(3):
                    if o != slot:
                        wr(s, 0x47 + 2 * o, 1, r.choice([0x2c, 0x2d]))
                        wr(s, 0x48 + 2 * o, 1, 0xfe)
                        wr(s, 0x9d + o, 1, r.randrange(1, 40))
                decoy = obj(-2)
                wr(decoy, 0, 1, r.choice([2, 9]))
                wr(decoy, 0x47, 1, 0x2c)
                wr(decoy, 0x48, 1, r.choice([0xff, 0xfe]))
                wr(decoy, 0x9d, 1, r.randrange(1, 40))
            skill = e.u8(0x187a62 + kind)
            rest = target - start - eff - int(a2 / 5)
            if skill:
                w.append((('player', skill * 6 + 0x9d), 2, rest))
                w.append((('player', 0x2a), 2, a2))
            else:
                w.append((('player', 0x2a), 2, a2 + 5 * rest))
        else:
            a3 = 10 * (target - start - int(a2 / 5)) + r.choice([0, 0, 3, -3, 9])
            w += [(('player', 0x2a), 2, a2), (('player', 0xa3), 2, a3)]
    # picture markers in a building of kinds 11h..14h (186E58's last
    # range among them)
    if r.random() < 0.4:
        w += [(0x1789fa, 1, 2), (0x195a9c, 4, RECORDS), (RECORDS + 0x18, 1, r.choice([0x11, 0x12, 0x13, 0x14, 0x10, 0x15]))]
        for _ in range(r.choice([2, 4])):
            k = obj(-1)
            wr(k, 0, 1, 0x22)
            wr(k, 0x1b, 2, (r.getrandbits(11) << 5) | 0x14)
            wr(k, 0x1f, 4, r.getrandbits(32))


main()
