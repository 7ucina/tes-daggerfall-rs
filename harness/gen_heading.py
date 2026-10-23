"""XnGine's heading C808D (with its square root 14BC00 and arccosine
1372F3; tests/heading.rs = text::heading, %di's): from (x0, z0) to
(x1, z1), the deltas mostly small, exact axes and diagonals, near the
octant boundaries, large (the squares wrap) and zero.

Line: x0 z0 x1 z1 | heading (hex)"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
count = int(sys.argv[3]) if len(sys.argv) > 3 else 4000


def delta():
    return r.choice([0, 0, 1, -1, 2, -2, 8, -8, 9, r.randrange(-16, 17), r.randrange(-0x800, 0x801),
                     r.randrange(-0x40000, 0x40001), r.randrange(-0x8000, 0x8000) * 0x100, r.getrandbits(32)])


for n in range(count):
    x0, z0 = r.getrandbits(32), r.getrandbits(32)
    k = r.random()
    dx, dz = delta(), delta()
    if k < 0.15:
        dz = dx * r.choice([1, -1])  # diagonals
    elif k < 0.3:
        # near an octant's boundary: tan of 22.5 degrees ~ 0.4142
        dz = r.choice([1, -1]) * r.randrange(1, 0x10000)
        dx = int(dz * r.choice([0.41421, -0.41421, 2.41421, -2.41421])) + r.randrange(-2, 3)
    x1, z1 = (x0 + dx) & 0xFFFFFFFF, (z0 + dz) & 0xFFFFFFFF
    h = e.call(0xC808D, eax=x0, edx=z0, ebx=x1, ecx=z1)
    print('%x %x %x %x | %x' % (x0, z0, x1, z1, h))
