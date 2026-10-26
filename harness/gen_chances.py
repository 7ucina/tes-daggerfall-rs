"""The area's chance sounds 78235 (src/ambient.rs `chances`,
tests/chances.rs): each frame's rand() draws for a town's bells, the
birds by day, a ghost's moan, a dungeon's water and the rest.

Usage: gen_chances.py FALL.EXE [seed] [n]

Lines:
  pokes | calls | result | seed
- pokes: `addr:size:value` (hex) written before the call, in order.
- calls: the sounds asked by address (69938 sample obj volume; 699D8
  sample x level z volume), `;` separated, or `-`.
- result: ok, or fault.
- seed: the rand seed [1889F0] after."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
N = int(sys.argv[3]) if len(sys.argv) > 3 else 1500
BUF = 0x300000
TOP = emu.MEM_TOP

AREA, CAMERA, WORLD, LOCATION, PLAYER = 0x1789FA, 0x195AA4, 0x195AC4, 0x195BDC, 0x195BE0
CLIMATE, CLASSES, CLIMATES = 0x19627B, 0x179D74, 0x195E2A
DAY, FLOOR, BUILDING, SEED = 0x199808, 0x12DE00, 0x195A9C, 0x1889F0

calls = []


def sound(m):
    calls.append('69938 %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx')))


def water(m):
    calls.append('699d8 %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx'),
                                         m.stack_arg(0)))
    m.pop_args = 4


e.stub(0x69938, sound)
e.stub(0x699D8, water)


def word():
    k = r.random()
    if k < 0.3:
        return r.choice([0, 1, 0xFFFFFFFF, 0x80000000, 0x7FFFFFFF, 10000, 0x1000])
    return r.getrandbits(32)


def ptr(n):
    if r.random() < 0.03:
        return TOP - r.randrange(0, n + 2)
    return BUF + r.randrange(0, 0x400)


INV = pow(0x41C64E6D, -1, 1 << 32)


def aimed_seed():
    """A seed whose (j+1)-th rand() is below 30 (the sounds' least bound),
    or on a bound's either side: a draw's state walked back j+1 steps."""
    v = r.randrange(0x1E) if r.random() < 0.5 else \
        r.choice([0x1D, 0x1E, 0x1F, 0x31, 0x32, 0x33, 0x4F, 0x50, 0x51, 0x63, 0x64, 0x65])
    s = (v << 16 | r.getrandbits(16)) | (r.getrandbits(1) << 31)
    for _ in range(r.choice([1, 1, 2, 2, 3, 4])):
        s = ((s - 0x3039) * INV) & 0xFFFFFFFF
    return s


def case(p):
    k = r.random()
    p.append((SEED, 4, aimed_seed() if k < 0.6 else r.getrandbits(32) if k < 0.9 else r.randrange(0x10000)))
    area = r.choice([1, 1, 1, 2, 3, 3, 0, 4, r.getrandbits(8)])
    p.append((AREA, 1, area))
    if area == 2 and r.random() < 0.4:   # a building's first draw at its bound
        s = (r.choice([0x63, 0x64]) << 16 | r.getrandbits(16)) | (r.getrandbits(1) << 31)
        p[0] = (SEED, 4, ((s - 0x3039) * INV) & 0xFFFFFFFF)
    cam = ptr(0x13)
    p.append((CAMERA, 4, cam))
    world = ptr(0x1D)
    p.append((WORLD, 4, world))
    loc = ptr(0x23)
    p.append((LOCATION, 4, loc))
    wx, wz = r.randrange(0x100000), r.randrange(0x100000)
    if world + 0x1D <= TOP:
        p.append((world + 7, 4, wx))
        p.append((world + 0xF, 4, wz))
        p.append((world + 0x1B, 2, 0xFFFF if r.random() < 0.1 else r.getrandbits(16)))
    w, d = r.randrange(0x10), r.randrange(0x10)
    if loc + 0x23 <= TOP:
        p.append((loc + 0x20, 1, w))
        p.append((loc + 0x21, 1, d))
        p.append((loc + 0x22, 1, 0xC if r.random() < 0.6 else r.getrandbits(8)))
    if cam + 0x13 <= TOP:
        # inside the area's rectangle, on its edges, or anywhere
        def coord(c, n):
            k = r.random()
            if k < 0.5:
                return (c + r.randrange(1, max(2, n << 12))) & 0xFFFFFFFF
            if k < 0.7:
                return (c + r.choice([0, 1, (n << 12) - 1, n << 12, -1])) & 0xFFFFFFFF
            return word()
        p.append((cam + 7, 4, coord(wx, w)))
        p.append((cam + 0xF, 4, coord(wz, d)))
    cl = r.randrange(0x100)
    p.append((CLIMATE, 1, cl))
    p.append((CLASSES + cl, 1, r.randrange(0x10)))
    for i in range(0x10):
        p.append((CLIMATES + i, 1, r.choice([3, 4, 5, 0x83, 0x80, 0, 1, 2, r.getrandbits(8)])))
    p.append((DAY, 4, r.choice([0, 1, 1, word()])))
    pl = ptr(0x44)
    p.append((PLAYER, 4, pl))
    if pl + 0x44 <= TOP:
        p.append((pl + 0x40, 2, r.choice([0, 0x200, 0x400, 0x600, 0x100, 0x800, r.getrandbits(16)])))
        p.append((pl + 0x43, 1, r.choice([0, 8, 9, 0x20, r.getrandbits(8)])))
    p.append((FLOOR, 4, r.choice([10000, 10000, word(), r.randrange(-0x400, 0x400) & 0xFFFFFFFF])))
    b = ptr(0x19)
    p.append((BUILDING, 4, b))
    if b + 0x19 <= TOP:
        p.append((b + 0x18, 1, r.choice([5, 5, 4, 6, 0, r.getrandbits(8)])))


for n in range(N):
    leakcheck.case(e)
    e.write(BUF, bytes(0x500))
    pokes = []
    case(pokes)
    for a, size, v in pokes:
        e.write(a, (v & ((1 << 8 * size) - 1)).to_bytes(size, 'little')[:max(0, min(size, TOP - a))])
    calls.clear()
    try:
        e.call(0x78235)
        res = 'ok'
    except emu.Fault:
        res = 'fault'
    print('%s | %s | %s | %08x' % (','.join('%x:%x:%x' % (a, s, v & ((1 << 8 * s) - 1)) for a, s, v in pokes),
                                  ';'.join(calls) or '-', res, e.u32(SEED)))
