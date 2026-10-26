"""XnGine's joystick axes 152D00 (src/joystick.rs, tests/joystick.rs).

Usage: gen_joystick.py FALL.EXE [seed] [n]

Line: state | after
- state: the 60h bytes at 152A00 before (hex);
- after: the same 60h bytes after the call (hex).
Cases aim at the dead zone's edge, a reading on the centre, an empty
range (a zero divisor: the game's handler gives 0), quotients past 32 bits
and the clamp at +-FFFh."""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
N = int(sys.argv[3]) if len(sys.argv) > 3 else 1200
J = 0x152A00


def word(k):
    """A dword: small, near a signed edge, or anything."""
    c = r.random()
    if c < 0.5:
        return r.randrange(-0x400, 0x400) & 0xFFFFFFFF
    if c < 0.65:
        return r.choice([0, 1, 0xFFFFFFFF, 0x7FFFFFFF, 0x80000000, 0x7FFFF, 0x80000, 0xFFF80000])
    return r.getrandbits(32)


for n in range(N):
    leakcheck.case(e)
    s = bytearray(r.getrandbits(8) for _ in range(0x60))
    s[1] = r.choice([0, 1, 1, 1, r.getrandbits(8)])
    s[2] = r.choice([2, 0, 1, 1, r.getrandbits(8)])
    d = [word(i) for i in range(0x18)]
    for i in range(1, 0x18):
        struct.pack_into('<I', s, 4 * i, d[i])
    kind = r.random()
    cx, cy = d[1], d[2]
    if kind < 0.3:
        # sensible ranges round the centre
        for (c, lo, hi, raw) in ((cx, 0x10, 0x14, 0x28), (cy, 0x18, 0x1C, 0x2C)):
            a, b = r.randrange(0x400), r.randrange(0x400)
            struct.pack_into('<I', s, lo, (c - a) & 0xFFFFFFFF)
            struct.pack_into('<I', s, hi, (c + b) & 0xFFFFFFFF)
            struct.pack_into('<I', s, raw, (c + r.randrange(-a - 0x20, b + 0x20)) & 0xFFFFFFFF)
        struct.pack_into('<I', s, 0x0C, r.randrange(0x40))
    elif kind < 0.45:
        # the dead zone's edge: |reading - centre| = zone, zone +- 1
        for (c, raw) in ((cx, 0x28), (cy, 0x2C)):
            z = r.randrange(0x100)
            struct.pack_into('<I', s, 0x0C, z)
            struct.pack_into('<I', s, raw, (c + r.choice([1, -1]) * (z + r.choice([-1, 0, 1]))) & 0xFFFFFFFF)
    elif kind < 0.55:
        # an empty range on the reading's side: ranges set to the centre
        for (c, lo, hi, raw) in ((cx, 0x10, 0x14, 0x28), (cy, 0x18, 0x1C, 0x2C)):
            struct.pack_into('<I', s, lo, c)
            struct.pack_into('<I', s, hi, c)
            struct.pack_into('<I', s, raw, (c + r.randrange(-0x100, 0x100)) & 0xFFFFFFFF)
        struct.pack_into('<I', s, 0x0C, r.randrange(4))
    e.write(J, bytes(s))
    e.call(0x152D00)
    print('%s | %s' % (bytes(s).hex(), e.read(J, 0x60).hex()))
