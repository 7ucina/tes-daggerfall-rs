"""The town guards (tests/guards.rs): sending them 40C87, a guard made
40E9D (creature 92h through 78566, run for real as in gen_creature.py),
a person stepping aside 401F1, the countdown 40F7F and the guard test
40B83, on one booted object session: the disk tables list MONSTER.BSA
and CLASS00..18.CFG, MONSTER.BSA is open, a camera object and a pool of
12 people under the world; a snapshot is restored before each case.

Stubbed and recorded besides gen_creature's (textures, pictures, the
animation state, treasure extras, magic items, books, placement 77960,
the error box): XnGine's heading C808D (answers a mix of its
arguments), 410D7, CE6E2 (writes
a point made from its arguments), the ground height 14B45B (a mix) and
4083A (a scripted free/taken answer). 62EF7 (the turn) runs for real;
half the cases face the camera so the first person is out of view by
just under, at or just over 600 (`cam:` the camera's heading word,
written after the setup).

Line: case | setup | op | result calls | digests seed"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import factree  # noqa: E402
from fill import fill, fnv  # noqa: E402

NAME, FILES_AREA, DIRS_AREA = 0x3F0000, 0x360000, 0x368000
BOOK, TEX, MSG, REGREC = 0x330000, 0x370000, 0x372000, 0x373000
IMAGE = (0x10000, 0x1B4000 - 0x10000)

r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 1500

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
e.call(0x8d8cc)
e.write(0x1917E4, b'c:\\dagger\\arena2\\\0')
e.write(0x191834, b'd:\\dagger\\arena2\\\0')
for a, v in ((0x1A49FC, DIRS_AREA), (0x1A49F8, DIRS_AREA), (0x1A49F4, FILES_AREA), (0x1A4A00, FILES_AREA),
             (0x1A4A08, 0)):
    e.w32(a, v)
FILES = ['MONSTER.BSA'] + ['CLASS%02d.CFG' % i for i in range(19)]
for f in FILES:
    e.write(NAME, f.encode() + b'\0')
    e.call(0x6D491, eax=NAME)
e.write(NAME, b'dummy\0')
e.call(0x6D430, eax=NAME)
e.write(NAME, b'MONSTER.BSA\0')
bsa = e.call(0x12e04, eax=NAME, edx=0, ebx=0)
e.w32(0x195AC8, bsa)
e.w32(0x195C44, MSG)
world = e.u32(0x195ac4)
# the session's objects (tests/guards.rs makes the same, in this order)
PLAYER = e.call(0x8dce3, eax=world, edx=0, ebx=0x200)
CAM = e.call(0x8dce3, eax=world, edx=0, ebx=0x80)
POOL = [e.call(0x8dce3, eax=world, edx=0, ebx=0x100) for _ in range(12)]
snap = dos.Snapshot(e, d)

calls = []
script = {'free': [], 'place': 1}


def texture():
    return TEX


def popped(key, default):
    return script[key].pop(0) if script[key] else default


e.record(0x135d00, 'T', calls, regs=('eax', 'edx', 'ebx'), ret=texture)
e.record(0x135e39, 'W', calls, regs=())
e.record(0xcdc99, 'X', calls, regs=('eax',))
e.record(0x62700, 'A', calls, regs=('eax', 'edx', 'ebx'))
e.record(0x614fb, 'E', calls, regs=('eax',))
e.record(0x4d195, 'O', calls, regs=('eax',))
e.record(0x60430, 'M', calls, regs=('eax', 'edx'))
e.record(0x6077f, 'R', calls, regs=('eax', 'edx'))
e.record(0x5f75b, 'B', calls, regs=('eax', 'edx'))
e.fatal_box('Err', calls)
e.record(0x77960, 'P', calls, regs=('eax', 'edx', 'ebx'), ret=lambda: script['place'])
# the aimed blocks run 410D7 and 4083A for real (`real:1`)
real = [False]
e.record(0x410d7, 'D', calls, regs=('eax',), unless=lambda _: real[0])
e.record(0x4083a, 'S', calls, regs=('eax', 'edx', 'ebx'), ret=lambda: popped('free', 0), unless=lambda _: real[0])


def heading(m):
    a, b, c, dd = (m.reg(x) for x in ('eax', 'edx', 'ebx', 'ecx'))
    v = (a ^ b ^ c ^ dd) & 0x7FF
    calls.append('H %x %x %x %x %x' % (a, b, c, dd, v))
    m.set_reg('eax', v)


def polar(m):
    a, rad, x, z = (m.reg(k) for k in ('eax', 'edx', 'ebx', 'ecx'))
    calls.append('C %x %x %x %x' % (a, rad, x, z))
    m.w32(x, (a - 0x400) & 0xFFFFFFFF)
    m.w32(z, (rad - a) & 0xFFFFFFFF)


def ground(m):
    x, z = m.reg('eax'), m.reg('edx')
    v = (x + z) & 0xFFFF
    calls.append('G %x %x %x' % (x, z, v))
    m.set_reg('eax', v)


e.stub(0xc808d, heading)
e.stub(0xce6e2, polar)
e.stub(0x14b45b, ground)

GUARD = 399 << 7
for n in range(count):
    snap.restore()
    for a, s in ((TEX, 0x100), (MSG, 0x100), (REGREC, 0x40)):
        e.write(a, bytes(s))
    e.write(BOOK, fill(n + 900000, 256 * 0x59))
    seed = r.getrandbits(32)
    pb = PLAYER + 0x47
    npeople = r.choice([0, 1, 3, 6, 12])
    people = [r.choice(POOL + [0]) for _ in range(npeople)]
    setup = [(pb + 0x81, 1, r.choice([1, 2, 5, 9, 15, 30])), (pb + 0x40, 2, r.choice([0, 1])),
             (0x195be0, 4, pb), (0x195aa4, 4, CAM), (0x195b04, 4, BOOK), (0x196293, 1, r.choice([0, 0, 1, 2])),
             (TEX + 0xC, 4, TEX + 0x20), (TEX + 0x36, 2, r.randrange(0x10000)),
             (CAM + 3, 2, r.randrange(0x10000)), (CAM + 7, 4, r.getrandbits(32)), (CAM + 0xF, 4, r.getrandbits(32)),
             (world + 7, 4, r.getrandbits(32)), (world + 0xF, 4, r.getrandbits(32)),
             (0x195b14, 4, r.choice([0, 0, 3, 10, 11])), (0x1789fa, 1, r.choice([0, 0, 1, 3])),
             (0x19627f, 1, r.choice([0, 1, 2, 3])), (0x12aa04, 4, r.choice([1, 18, r.getrandbits(32)])),
             (0x195bdc, 4, REGREC), (REGREC + 0x29, 2, r.choice([0, 1, 5, 30, 0xFFFF])),
             (0x196268, 1, r.randrange(62)), (0xcea24, 4, r.choice([0x60000, 0x60100, 0x40000, r.getrandbits(32)])),
             (0x17b6cd, 1, r.randrange(256)), (0x178a14, 4, r.choice([0xFFFFFFFF, 0, 0, 1, 5])),
             (0x1996f4, 4, npeople), (emu.RAND_SEED, 4, seed)]
    for i, p in enumerate(people):
        setup.append((0x199670 + 4 * i, 4, p))
    for p in POOL:
        setup += [(p + 0x1B, 2, r.choice([GUARD, GUARD | 0x45, GUARD - 0x80, GUARD + 0x80, 0x1234])),
                  (p + 0x19, 2, r.randrange(0x10000)), (p + 0x1D, 2, r.randrange(0x10000)),
                  (p + 7, 4, r.getrandbits(32)), (p + 0xB, 4, r.getrandbits(32)), (p + 0xF, 4, r.getrandbits(32))]
    for a, w, v in setup:
        e.write(a, v.to_bytes(w, 'little'))
    # the region's factions (the person takes its type-0Fh one's id)
    region = e.u8(0x196268)
    spec = factree.random_spec(r, focus=region, want=0xF) if r.random() < 0.7 else ''
    factree.build(e, spec)
    # aim the camera at the first person: out of view by just under, at
    # or just over 600 (62EF7 runs for real)
    first = next((p for p in people if p), 0)
    if first and r.random() < 0.5:
        v = (e.u32(CAM + 7) ^ e.u32(CAM + 0xF) ^ e.u32(first + 7) ^ e.u32(first + 0xF)) & 0x7FF
        t = r.choice([599, 600, 601, 0x400, 0x3FF, 0])
        e.write(CAM + 3, (((v - t) & 0x7FF) if r.random() < 0.5 else ((v + t) & 0x7FF)).to_bytes(2, 'little'))
    script['free'] = [r.choice([0, 0, 0, 1]) for _ in range(r.choice([0, 3, 12, 40]))]
    script['place'] = r.choice([1, 1, 0])
    scr = 'tree:%s cam:%x free:%s place:%x' % (spec or '-', e.u16(CAM + 3),
                                      ','.join('%x' % v for v in script['free']) or '-', script['place'])
    calls.clear()
    k = r.random()
    try:
        if k < 0.45:
            op = 'send %x' % r.choice([0, 1, 1])
            res = e.call(0x40c87, eax=int(op[5:], 16), budget=400_000_000)
        elif k < 0.6:
            op = 'count'
            res = e.call(0x40f7f, budget=400_000_000)
        elif k < 0.75:
            at = r.choice(POOL + [0])
            op = 'make %x' % at
            res = e.call(0x40e9d, eax=at, budget=100_000_000)
        elif k < 0.9:
            at = r.choice(POOL)
            op = 'aside %x' % at
            res = e.call(0x401f1, eax=at, budget=100_000_000)
        else:
            at = r.choice(POOL)
            op = 'is %x' % at
            res = e.call(0x40b83, eax=at, budget=100_000)
        res = '%x' % res
    except emu.GameExit:
        res = 'exit'
    except emu.Fault:
        res = 'fault'
    except emu.Hang:
        # a spent budget is a hang, not a fault (HARNESS.md "Hang lines")
        res = 'hang'
    top = d.arena
    ds = ' '.join('%08x' % fnv(e.read(a, s)) for a, s in (
        IMAGE, (PLAYER, 0x200), (CAM, 0x80), (MSG, 0x80), (REGREC, 0x40), (0x1000000, top - 0x1000000)))
    print('%d | %s %s | %s | %s %s | %s %x' % (
        n, ' '.join('%x:%d:%x' % (a, w, v) for a, w, v in setup), scr, op, res, ' ; '.join(calls) or '-', ds,
        e.u32(emu.RAND_SEED)))

# Aim block 1 (its own stream, after the random cases): 410D7 and 4083A
# run for real - a person's look, and the free spot with its ground kind
# 2021B (XnGine C2D81's location id), the empty cells 404D9 on a town cell
# map, the people 406DC and creatures 23DE0 in the way, and the camera's
# sight 40983 - called directly and through 401F1 and 40C87(1). The cell
# map ([196DA4] -> CELLS, a byte a cell, the map's width x height blocks
# of 40h x 40h cells inside a zeroed margin) is fill(cseed) with bytes from
# lo up to hi cleared (`cells:SEED:LO:HI`); XnGine's terrain map at KMAP
# (the quarters at 0, 80h, 8000h, 8080h) is fill(kseed) & mask
# (`kinds:SEED:MASK`).
CELLS, CMARGIN, KMAP = 0x3A0400, 0x400, 0x3C0000
AIM = int(sys.argv[5]) if len(sys.argv) > 5 else 400


def cellmap(seed, n, lo, hi):
    t = bytes(v if (v < lo or v >= hi) else 0 for v in range(256))
    return bytes(fill(seed, n)).translate(t)


def kindmap(seed, mask):
    return bytes(fill(seed, 0x10000)).translate(bytes(v & mask for v in range(256)))


def location(c23d4, c27ed, x, z):
    return ((((c23d4 - z) & 0xFFFFFFFF) >> 15) * c27ed + (x >> 15)) & 0xFFFFFFFF


rr = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
real[0] = True
for n in range(count, count + AIM):
    snap.restore()
    for a, s in ((TEX, 0x100), (MSG, 0x100), (REGREC, 0x40)):
        e.write(a, bytes(s))
    e.write(BOOK, fill(n + 900000, 256 * 0x59))
    seed = rr.getrandbits(32)
    pb = PLAYER + 0x47
    w, h = rr.choice([1, 2, 3, 4]), rr.choice([1, 1, 2, 3, 4])
    wx, wz = rr.getrandbits(32), rr.getrandbits(32)
    span_x, span_z = w << 12, h << 12

    def inside(span):
        return rr.choice([rr.randrange(span), rr.randrange(span), 0, span - 1, rr.randrange(0x40, span)])
    cx, cz = inside(span_x), inside(span_z)
    cam_x, cam_z = (wx + cx) & 0xFFFFFFFF, (wz + cz) & 0xFFFFFFFF
    npeople = rr.choice([0, 1, 3, 6, 12])
    people = [rr.choice(POOL + [0]) for _ in range(npeople)]
    c23d4, c27ed = rr.getrandbits(32), rr.choice([1, 3, 0x1F4, rr.randrange(0x10000)])
    ids = sorted({location(c23d4, c27ed, (wx + x) & 0xFFFFFFFF, (wz + z) & 0xFFFFFFFF)
                  for x in (0, span_x - 1) for z in (0, span_z - 1)})
    quarters = [rr.getrandbits(32) for _ in range(4)]
    if rr.random() < 0.85:
        for i, v in zip(rr.sample(range(4), len(ids)), ids):
            quarters[i] = v
    setup = [(pb + 0x81, 1, rr.choice([1, 2, 5, 9, 15, 30])), (pb + 0x40, 2, rr.choice([0, 1])),
             (0x195be0, 4, pb), (0x195aa4, 4, CAM), (0x195b04, 4, BOOK), (0x196293, 1, rr.choice([0, 0, 1, 2])),
             (TEX + 0xC, 4, TEX + 0x20), (TEX + 0x36, 2, rr.randrange(0x10000)),
             (CAM + 3, 2, rr.randrange(0x10000)), (CAM + 7, 4, cam_x), (CAM + 0xB, 4, rr.randrange(0x400)),
             (CAM + 0xF, 4, cam_z), (world + 7, 4, wx), (world + 0xF, 4, wz),
             (0x1789fa, 1, rr.choice([0, 0, 1])), (0x19627f, 1, rr.choice([0, 1, 2, 3])),
             (0x12aa04, 4, rr.choice([1, 18])), (0x195bdc, 4, REGREC), (REGREC + 0x20, 1, w), (REGREC + 0x21, 1, h),
             (REGREC + 0x29, 2, rr.choice([1, 5, 30])), (0x196268, 1, rr.randrange(62)),
             (0xcea24, 4, rr.choice([0x60000, 0x60100, 0x40000])), (0x17b6cd, 1, rr.randrange(256)),
             (0x178a14, 4, rr.choice([0xFFFFFFFF, 0, 1])), (0x196da4, 4, CELLS),
             (0x19627b, 1, rr.choice(list(range(0xDF, 0xEA)) + [0, rr.randrange(256)])),
             (0xc23d4, 4, c23d4), (0xc27ed, 4, c27ed), (0xc28c4, 4, KMAP),
             (0x1996f4, 4, npeople), (emu.RAND_SEED, 4, seed)]
    setup += [(0xc2893 + 4 * i, 4, v) for i, v in enumerate(quarters)]
    setup += [(0x187f30 + 4 * i, 4, v) for i, v in enumerate((0, 0x80, 0x8000, 0x8080))]
    for i, p in enumerate(people):
        setup.append((0x199670 + 4 * i, 4, p))
    for p in POOL:
        # near the camera (a cell or two off) or anywhere on the map
        near = rr.random() < 0.5
        px = (cam_x + rr.randrange(-0x80, 0x80)) if near else (wx + inside(span_x))
        pz = (cam_z + rr.randrange(-0x80, 0x80)) if near else (wz + inside(span_z))
        setup += [(p + 0x1B, 2, rr.choice([GUARD, GUARD | 0x45, 0x1234])),
                  (p + 0x15, 2, rr.randrange(0x10000)), (p + 0x49, 1, rr.randrange(256)),
                  (p + 0x19, 2, rr.randrange(0x10000)), (p + 0x1D, 2, rr.randrange(0x10000)),
                  (p + 7, 4, px & 0xFFFFFFFF), (p + 0xB, 4, rr.randrange(0x400)), (p + 0xF, 4, pz & 0xFFFFFFFF)]
    # creatures about: people of the pool, some standing on a person
    ncre = rr.choice([0, 0, 1, 3])
    cre = rr.sample(POOL, ncre)
    setup.append((0x195b14, 4, ncre))
    setup += [(0x190504 + 4 * i, 4, c) for i, c in enumerate(cre)]
    for a, wd, v in setup:
        e.write(a, (v & ((1 << (8 * wd)) - 1)).to_bytes(wd, 'little'))
    if cre and rr.random() < 0.6:
        c, on = rr.choice(cre), rr.choice(POOL)
        for k, dd in ((7, rr.choice([0, 0x31, 0x32, -0x31])), (0xB, rr.choice([0, 0x64, 0x65, -1])),
                     (0xF, rr.choice([0, 0x10, -0x31]))):
            v = (e.u32(on + k) + dd) & 0xFFFFFFFF
            setup.append((c + k, 4, v))
            e.w32(c + k, v)
    cseed, kseed = rr.getrandbits(32), rr.getrandbits(32)
    lo, hi = rr.choice([(0, 256), (4, 256), (8, 0xF0), (40, 256), (0, 0x64), (256, 256)])
    mask = rr.choice([0x3F, 0x3F, 0x01, 0xC0, 0xFF])
    e.write(CELLS - CMARGIN, bytes(0x10000 + 2 * CMARGIN))
    e.write(CELLS, cellmap(cseed, span_x * span_z >> 12, lo, hi))
    e.write(KMAP, kindmap(kseed, mask))
    region = e.u8(0x196268)
    spec = factree.random_spec(rr, focus=region, want=0xF) if rr.random() < 0.7 else ''
    factree.build(e, spec)
    script['place'] = rr.choice([1, 1, 0])
    scr = 'tree:%s cells:%x:%x:%x kinds:%x:%x real:1 place:%x' % (spec or '-', cseed, lo, hi, kseed, mask,
                                                                 script['place'])
    calls.clear()
    k = rr.random()
    try:
        if k < 0.45:
            at = rr.choice(POOL)
            x = rr.choice([e.u32(at + 7) - wx, inside(span_x), -1, span_x, span_x - 1, 0, rr.getrandbits(32)])
            z = rr.choice([e.u32(at + 0xF) - wz, inside(span_z), -1, span_z, span_z - 1, 0])
            x, z = x & 0xFFFFFFFF, z & 0xFFFFFFFF
            op = 'free %x %x %x' % (at, x, z)
            res = e.call(0x4083a, eax=at, edx=x, ebx=z, budget=50_000_000)
        elif k < 0.6:
            at = rr.choice(POOL)
            op = 'dress %x' % at
            res = e.call(0x410d7, eax=at, budget=100_000)
        elif k < 0.85:
            at = rr.choice(POOL)
            op = 'aside %x' % at
            res = e.call(0x401f1, eax=at, budget=200_000_000)
        else:
            op = 'send 1'
            res = e.call(0x40c87, eax=1, budget=400_000_000)
        res = '%x' % res
    except emu.GameExit:
        res = 'exit'
    except emu.Fault:
        res = 'fault'
    except emu.Hang:
        # a spent budget is a hang, not a fault (HARNESS.md "Hang lines")
        res = 'hang'
    top = d.arena
    ds = ' '.join('%08x' % fnv(e.read(a, s)) for a, s in (
        IMAGE, (PLAYER, 0x200), (CAM, 0x80), (MSG, 0x80), (REGREC, 0x40), (0x1000000, top - 0x1000000)))
    print('%d | %s %s | %s | %s %s | %s %x' % (
        n, ' '.join('%x:%d:%x' % (a, wd, v & ((1 << (8 * wd)) - 1)) for a, wd, v in setup), scr, op, res,
        ' ; '.join(calls) or '-', ds, e.u32(emu.RAND_SEED)))

# Aim block 2 (its own stream): 4083A's edges, called directly on an
# empty cell map with the quarters right, so each stage is reached: the
# camera a cell or two off the map's near edges (negative cells, chopped
# toward 0), another person at C7FD9 distance 3Fh/40h/41h, a creature (or
# the camera, which 23DE0 adds to the list) at height 0/64h/-1/65h above
# and distance 31h/32h, the camera turned 18Fh/190h/191h, and a planted
# cell of 63h/64h/65h/0 on 40983's line (`set:ADDR:V`, written after the
# maps).
import struct  # noqa: E402


def f32(v):
    return struct.unpack('<f', struct.pack('<f', v))[0]


def chop(v):
    if v != v or not -2147483648.0 <= v < 2147483648.0:
        return -0x80000000
    return int(v)


def sight_line(cx, cz, tx, tz):
    dx, dz = tx - cx, tz - cz
    ln = max(abs(dx), abs(dz))
    if ln == 0:
        return [(cx, cz)]
    sx, sz = f32(dx / ln), f32(dz / ln)
    out = []
    for _ in range(ln + 1):
        out.append((cx, cz))
        cx, cz = chop(f32(f32(cx) + sx)), chop(f32(f32(cz) + sz))
    return out


rr = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 2)
AIM2 = int(sys.argv[6]) if len(sys.argv) > 6 else 300
for n in range(count + AIM, count + AIM + AIM2):
    snap.restore()
    for a, s in ((TEX, 0x100), (MSG, 0x100), (REGREC, 0x40)):
        e.write(a, bytes(s))
    e.write(BOOK, fill(n + 900000, 256 * 0x59))
    seed = rr.getrandbits(32)
    pb = PLAYER + 0x47
    w, h = rr.choice([1, 2, 3]), rr.choice([1, 2, 3])
    wx, wz = rr.getrandbits(31), rr.getrandbits(31)
    span_x, span_z = w << 12, h << 12
    # the camera: inside, or a cell or two off the near edges
    cx = rr.choice([rr.randrange(span_x), -0x40, -0x41, -0x80, -1, 0x20])
    cz = rr.choice([rr.randrange(span_z), -0x40, -0x41, -1, span_z, span_z + 0x40])
    cam_x, cam_z = (wx + cx) & 0xFFFFFFFF, (wz + cz) & 0xFFFFFFFF
    cam_y = rr.randrange(0x400)
    c23d4, c27ed = rr.getrandbits(32), rr.choice([1, 3, 0x1F4])
    ids = sorted({location(c23d4, c27ed, (wx + x) & 0xFFFFFFFF, (wz + z) & 0xFFFFFFFF)
                  for x in (0, span_x - 1) for z in (0, span_z - 1)})
    quarters = [rr.getrandbits(32) for _ in range(4)]
    for i, v in zip(rr.sample(range(4), len(ids)), ids):
        quarters[i] = v
    # the person moved, at a spot inside the map well away from the others
    at = rr.choice(POOL)
    others = [p for p in POOL if p != at]
    tx, tz = rr.randrange(0x40, span_x - 0x40), rr.randrange(0x40, span_z - 0x40)
    px, pz, py = wx + tx, wz + tz, rr.randrange(0x400)
    npeople = rr.choice([1, 3, 12])
    people = [at] + rr.sample(others, npeople - 1)
    setup = [(pb + 0x81, 1, 5), (0x195be0, 4, pb), (0x195aa4, 4, CAM), (0x195b04, 4, BOOK),
             (TEX + 0xC, 4, TEX + 0x20), (CAM + 3, 2, rr.randrange(0x10000)), (CAM + 7, 4, cam_x),
             (CAM + 0xB, 4, cam_y), (CAM + 0xF, 4, cam_z), (world + 7, 4, wx), (world + 0xF, 4, wz),
             (0x195bdc, 4, REGREC), (REGREC + 0x20, 1, w), (REGREC + 0x21, 1, h), (0x196da4, 4, CELLS),
             (0xc23d4, 4, c23d4), (0xc27ed, 4, c27ed), (0xc28c4, 4, KMAP),
             (0x1996f4, 4, npeople), (emu.RAND_SEED, 4, seed)]
    setup += [(0xc2893 + 4 * i, 4, v) for i, v in enumerate(quarters)]
    setup += [(0x187f30 + 4 * i, 4, v) for i, v in enumerate((0, 0x80, 0x8000, 0x8080))]
    setup += [(0x199670 + 4 * i, 4, p) for i, p in enumerate(people)]
    # everyone else far off (another corner of the map, or off it)
    for i, p in enumerate(others):
        setup += [(p + 7, 4, (wx - 0x1000 - 0x100 * i) & 0xFFFFFFFF), (p + 0xB, 4, 0),
                  (p + 0xF, 4, (wz - 0x1000) & 0xFFFFFFFF)]
    setup += [(at + 7, 4, px), (at + 0xB, 4, py), (at + 0xF, 4, pz)]
    stage = rr.choice(['people', 'creature', 'camera', 'turn', 'wall', 'wall', 'none'])
    if stage == 'people' and npeople > 1:
        q = people[1]
        dist = rr.choice([0x3F, 0x40, 0x41])
        setup += [(q + 7, 4, px + dist), (q + 0xF, 4, pz)]
    ncre = 0
    if stage in ('creature', 'camera'):
        ncre = rr.choice([0, 1, 2])
        cre = rr.sample(others, ncre)
        setup.append((0x195b14, 4, ncre))
        setup += [(0x190504 + 4 * i, 4, c) for i, c in enumerate(cre)]
        who = CAM if stage == 'camera' or not cre else cre[-1]
        dy, dist = rr.choice([0, 0x64, -1, 0x65]), rr.choice([0x31, 0x32])
        if who == CAM:
            setup = [s for s in setup if s[0] not in (CAM + 7, CAM + 0xB, CAM + 0xF)]
            cam_x, cam_z = px + dist, pz
        setup += [(who + 7, 4, px + dist), (who + 0xB, 4, py + dy), (who + 0xF, 4, pz)]
    else:
        setup.append((0x195b14, 4, 0))
    for a, wd, v in setup:
        e.write(a, (v & ((1 << (8 * wd)) - 1)).to_bytes(wd, 'little'))
    # the camera's heading: turned exactly 18Fh/190h/191h from the stub's
    # heading to the person, or well inside (so 40983 decides)
    v = (cam_x ^ cam_z ^ px ^ pz) & 0x7FF
    t = rr.choice([0x18F, 0x190, 0x191]) if stage == 'turn' else rr.choice([0, 0x10, 0x100, 0x18F])
    face = ((v - t) if rr.random() < 0.5 else (v + t)) & 0x7FF
    face |= rr.choice([0, 0x800, 0xF800])
    e.write(CAM + 3, face.to_bytes(2, 'little'))
    setup.append((CAM + 3, 2, face))
    cseed, kseed = rr.getrandbits(32), rr.getrandbits(32)
    mask = rr.choice([0x3F, 0x3F, 0x3F, 0x01, 0xC0])
    e.write(CELLS - CMARGIN, bytes(0x10000 + 2 * CMARGIN))
    e.write(KMAP, kindmap(kseed, mask))
    sets = []
    if stage == 'wall':
        hw, hh = w << 6, h << 6
        cam_cell = ((cam_x - wx) & 0xFFFFFFFF, (cam_z - wz) & 0xFFFFFFFF)
        ccx = (cam_cell[0] if cam_cell[0] < 0x80000000 else cam_cell[0] - (1 << 32)) >> 6
        ccz_raw = (cam_cell[1] if cam_cell[1] < 0x80000000 else cam_cell[1] - (1 << 32)) >> 6
        line = sight_line(ccx, hh - ccz_raw - 1, tx >> 6, hh - (tz >> 6) - 1)
        inner = [c for c in line[1:-1] if 0 <= c[0] < hw and 0 <= c[1] < hh] or line
        cx_, cz_ = rr.choice(inner)
        addr = CELLS + hw * cz_ + cx_
        if CELLS - CMARGIN <= addr < CELLS + 0x10000 + CMARGIN:
            sets.append((addr, rr.choice([0x63, 0x64, 0x65, 0, 1])))
    for a, v in sets:
        e.w8(a, v)
    calls.clear()
    try:
        x, z = (px - wx) & 0xFFFFFFFF, (pz - wz) & 0xFFFFFFFF
        op = 'free %x %x %x' % (at, x, z)
        res = e.call(0x4083a, eax=at, edx=x, ebx=z, budget=50_000_000)
        res = '%x' % res
    except emu.GameExit:
        res = 'exit'
    except emu.Fault:
        res = 'fault'
    except emu.Hang:
        # a spent budget is a hang, not a fault (HARNESS.md "Hang lines")
        res = 'hang'
    scr = 'cells:%x:0:100 kinds:%x:%x real:1 place:1 %s' % (cseed, kseed, mask,
                                                            ' '.join('set:%x:%x' % s for s in sets))
    top = d.arena
    ds = ' '.join('%08x' % fnv(e.read(a, s)) for a, s in (
        IMAGE, (PLAYER, 0x200), (CAM, 0x80), (MSG, 0x80), (REGREC, 0x40), (0x1000000, top - 0x1000000)))
    print('%d | %s %s | %s | %s %s | %s %x' % (
        n, ' '.join('%x:%d:%x' % (a, wd, v & ((1 << (8 * wd)) - 1)) for a, wd, v in setup), scr.rstrip(), op, res,
        ' ; '.join(calls) or '-', ds, e.u32(emu.RAND_SEED)))

# Aim block 3 (its own stream): 3FDD2, a person of the area walking about
# (`walk P D STEP`), with 40794 (2021B, the map, 404D9) and 406DC run for
# real on the aimed maps, CE6E2/C808D/14B45B stubbed as above. Its step's
# point goes to its locals at EBP-44h/-40h: with no stack arguments EBP is
# STACK_TOP - 8, so STEP = 3EFFB4 (the test passes the same). People sit
# near a cell's middle (the roll and 40794's look ahead) or anywhere; the
# stand-still test's terms at their edges.
STEP = emu.STACK_TOP - 8 - 0x44
rr = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 3)
AIM3 = int(sys.argv[7]) if len(sys.argv) > 7 else 1600
for n in range(count + AIM + AIM2, count + AIM + AIM2 + AIM3):
    snap.restore()
    for a, s in ((TEX, 0x100), (MSG, 0x100), (REGREC, 0x40)):
        e.write(a, bytes(s))
    e.write(BOOK, fill(n + 900000, 256 * 0x59))
    seed = rr.getrandbits(32)
    if rr.random() < 0.2:
        # the walker's first roll (rand(): the seed x 41C64E6Dh + 3039h,
        # bits 16..30) with its low byte 80h: 0 to a byte mask, not 7Fh
        while (((seed * 0x41C64E6D + 0x3039) & 0xFFFFFFFF) >> 16) & 0xFF != 0x80:
            seed = (seed + 1) & 0xFFFFFFFF
    pb = PLAYER + 0x47
    w, h = rr.choice([1, 2, 3, 4]), rr.choice([1, 1, 2, 3, 4])
    wx, wz = rr.getrandbits(32), rr.getrandbits(32)
    span_x, span_z = w << 12, h << 12

    def inside(span):
        return rr.choice([rr.randrange(span), rr.randrange(span), 0, span - 1, rr.randrange(0x40, span)])
    cx, cz = inside(span_x), inside(span_z)
    cam_x, cam_z = (wx + cx) & 0xFFFFFFFF, (wz + cz) & 0xFFFFFFFF
    npeople = rr.choice([0, 1, 3, 6, 12])
    people = [rr.choice(POOL + [0]) for _ in range(npeople)]
    c23d4, c27ed = rr.getrandbits(32), rr.choice([1, 3, 0x1F4, rr.randrange(0x10000)])
    ids = sorted({location(c23d4, c27ed, (wx + x) & 0xFFFFFFFF, (wz + z) & 0xFFFFFFFF)
                  for x in (0, span_x - 1) for z in (0, span_z - 1)})
    quarters = [rr.getrandbits(32) for _ in range(4)]
    if rr.random() < 0.85:
        for i, v in zip(rr.sample(range(4), len(ids)), ids):
            quarters[i] = v
    ncre = rr.choice([0, 0, 0, 1, 3])
    setup = [(pb + 0x43, 1, rr.choice([0, 8, 9, 10, rr.randrange(256)])),
             (0x195be0, 4, pb), (0x195aa4, 4, CAM), (0x195b04, 4, BOOK),
             (CAM + 3, 2, rr.randrange(0x10000)), (CAM + 7, 4, cam_x), (CAM + 0xB, 4, rr.randrange(0x400)),
             (CAM + 0xF, 4, cam_z), (world + 7, 4, wx), (world + 0xF, 4, wz),
             (0x195bdc, 4, REGREC), (REGREC + 0x20, 1, w), (REGREC + 0x21, 1, h), (0x196da4, 4, CELLS),
             (0x19627b, 1, rr.choice(list(range(0xDF, 0xEA)) + [0, rr.randrange(256)])),
             (0xc23d4, 4, c23d4), (0xc27ed, 4, c27ed), (0xc28c4, 4, KMAP),
             (0x195ab0, 4, rr.choice([0, 1, 4, 8, 0x10, 0x40, rr.getrandbits(32)])),
             (0x1940d6, 1, rr.choice([0, 0, 0x40, rr.randrange(256)])), (0x19628e, 1, rr.choice([0, 0, 1, 2, 0x80])),
             (0x1996ec, 4, rr.choice([0, 1, 2, 3, 4, 0xFFFFFFFF])), (0x195b14, 4, ncre),
             (0x1996f4, 4, npeople), (emu.RAND_SEED, 4, seed)]
    setup += [(0xc2893 + 4 * i, 4, v) for i, v in enumerate(quarters)]
    setup += [(0x187f30 + 4 * i, 4, v) for i, v in enumerate((0, 0x80, 0x8000, 0x8080))]
    for i, p in enumerate(people):
        setup.append((0x199670 + 4 * i, 4, p))
    for p in POOL:
        if rr.random() < 0.6:
            # a cell's middle (within 8 of 20h, or just past it)
            px = (wx + (inside(span_x) & ~0x3F) + 0x20 + rr.choice([0, 3, -7, 7, 8, -8])) & 0xFFFFFFFF
            pz = (wz + (inside(span_z) & ~0x3F) + 0x20 + rr.choice([0, -3, 7, -7, 8])) & 0xFFFFFFFF
        else:
            px = (cam_x + rr.randrange(-0x80, 0x80)) if rr.random() < 0.5 else (wx + inside(span_x))
            pz = (cam_z + rr.randrange(-0x80, 0x80)) if rr.random() < 0.5 else (wz + inside(span_z))
        setup += [(p + 3, 2, rr.choice([0, 0x200, 0x400, 0x600, rr.randrange(0x800), rr.randrange(0x10000)])),
                  (p + 0x1B, 2, rr.choice([GUARD, GUARD | 0x45, 0x1234, rr.randrange(0x10000)])),
                  (p + 0x16, 1, rr.randrange(256)), (p + 0x19, 2, rr.choice([0, 0x8000, rr.randrange(0x10000)])),
                  (p + 0x2B, 4, rr.choice([0, rr.randrange(0x10000), rr.getrandbits(32)])),
                  (p + 7, 4, px & 0xFFFFFFFF), (p + 0xB, 4, rr.randrange(0x400)), (p + 0xF, 4, pz & 0xFFFFFFFF)]
    setup += [(0x190504 + 4 * i, 4, c) for i, c in enumerate(rr.sample(POOL, ncre))]
    at = rr.choice(POOL)
    for a, wd, v in setup:
        e.write(a, (v & ((1 << (8 * wd)) - 1)).to_bytes(wd, 'little'))
    others = [x for x in people if x and x != at]
    if others and rr.random() < 0.4:
        # another of the area's people close by the walker (the retry
        # turn, and 406DC's 40h at its edge)
        q = rr.choice(others)
        near = rr.choice([0x10, 0x30, 0x3F, 0x40, 0x41, 0x60, 0xAC])
        for k, v in ((7, (e.u32(at + 7) + near) & 0xFFFFFFFF), (0xF, e.u32(at + 0xF))):
            setup.append((q + k, 4, v))
            e.w32(q + k, v)
    cseed, kseed = rr.getrandbits(32), rr.getrandbits(32)
    lo, hi = rr.choice([(0, 256), (4, 256), (0, 1), (40, 256), (0, 0x64), (256, 256)])
    mask = rr.choice([0x3F, 0x3F, 0x01, 0xC0, 0xFF])
    e.write(CELLS - CMARGIN, bytes(0x10000 + 2 * CMARGIN))
    e.write(CELLS, cellmap(cseed, span_x * span_z >> 12, lo, hi))
    e.write(KMAP, kindmap(kseed, mask))
    scr = 'cells:%x:%x:%x kinds:%x:%x real:1 place:1' % (cseed, lo, hi, kseed, mask)
    calls.clear()
    dist = rr.choice([0, 0x10, 0xBF, 0xC0, 0xC1, 0x400, 0xFFFFFFFF, rr.getrandbits(32)])
    op = 'walk %x %x %x' % (at, dist, STEP)
    try:
        res = '%x' % e.call(0x3fdd2, eax=at, edx=dist, budget=50_000_000)
    except emu.GameExit:
        res = 'exit'
    except emu.Fault:
        res = 'fault'
    except emu.Hang:
        # a spent budget is a hang, not a fault (HARNESS.md "Hang lines")
        res = 'hang'
    top = d.arena
    ds = ' '.join('%08x' % fnv(e.read(a, s)) for a, s in (
        IMAGE, (PLAYER, 0x200), (CAM, 0x80), (MSG, 0x80), (REGREC, 0x40), (0x1000000, top - 0x1000000)))
    print('%d | %s %s | %s | %s %s | %s %x' % (
        n, ' '.join('%x:%d:%x' % (a, wd, v & ((1 << (8 * wd)) - 1)) for a, wd, v in setup), scr, op, res,
        ' ; '.join(calls) or '-', ds, e.u32(emu.RAND_SEED)))
