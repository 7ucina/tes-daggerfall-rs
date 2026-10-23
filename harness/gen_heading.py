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


# aimed first: deltas whose arccos input lies where the walk's two cosines
# are equally far from it (the `>` edge picks lo), found by an exhaustive
# search of 1372F3's domain; then squares from 40000000h to 7FFFFFFFh, where
# the square root needs its top bit (the shift clamp at 15)
EDGE = [(119, -6966), (600, -29993), (87, -3760), (77, -2930), (1076, -30454), (917, -22106), (673, -14123),
        (593, -11684), (1117, -20773), (810, -14250), (1049, -16648), (915, -12664), (1676, -22240),
        (1156, -14177), (2511, -29685), (1246, -11725), (2449, -21184), (2317, -19522), (4764, -39111),
        (4019, -32173), (2416, -18869), (4070, -30313), (2823, -20546), (2618, -18628), (1396, -9307),
        (1150, -7214), (3928, -24172), (1131, -6826), (4798, -28421), (4685, -26750), (4286, -24040),
        (1017, -5504), (3643, -19396), (6073, -31279), (4474, -21960), (2945, -14015), (2645, -12213),
        (7074, -31728), (4805, -20943), (6521, -26548)]
AIMED = [(sx * dx, dz) for dx, dz in EDGE for sx in (1, -1)]
for _ in range(60):
    k = r.randrange(23171, 32768)
    AIMED.append((k * r.choice([1, -1]), r.choice([k, -k, k - r.randrange(64), r.randrange(-k, k)])))
    AIMED.append((r.randrange(-0x8000, 0x8000), r.choice([1, -1]) * r.randrange(32768, 46341)))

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
    if n < len(AIMED):
        dx, dz = AIMED[n]
    x1, z1 = (x0 + dx) & 0xFFFFFFFF, (z0 + dz) & 0xFFFFFFFF
    h = e.call(0xC808D, eax=x0, edx=z0, ebx=x1, ecx=z1)
    print('%x %x %x %x | %x' % (x0, z0, x1, z1, h))
