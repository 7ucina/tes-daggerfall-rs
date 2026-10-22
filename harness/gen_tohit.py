"""damage.c 2E032, the to-hit roll (tests/tohit.rs). The skill tally
3D01C is stubbed and its calls recorded.

Most cases keep fields in game ranges (attributes 0..100, small bonuses)
so the chance lands inside its 3..97 clamp and every term shows; the
rest leave the filled bytes wild."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import Bufs, fnv  # noqa: E402

A, T, OTHER = 0x300000, 0x301000, 0x302000
SIZE = 0x400
PLAYER, SWING, DEFENCE = 0x195be0, 0x1a4b7a, 0x18dddc


def tame(b, r, k):
    """Game-range values for the fields to-hit reads from block k."""
    for off in (0x26, 0x2e):
        b.set(k, off, 2, r.randrange(101))
    mx = r.randrange(1, 400)
    b.set(k, 0x7e, 2, mx)
    b.set(k, 0x7c, 2, r.randrange(mx + 1))
    b.set(k, 0x234, 2, r.choice([0, 4, r.getrandbits(16)]))
    b.set(k, 0x1fb, 2, r.randrange(-10, 20))
    b.set(k, 0x115, 2, r.randrange(-20, 100))
    for p in range(16):
        b.set(k, 0x44 + p, 1, r.randrange(-10, 10))


def main():
    e = emu.Emu(sys.argv[1])
    calls = []
    e.record(0x3d01c, 'S', calls)
    r = random.Random(2)
    for n in range(12000):
        b = Bufs(n * 2, (SIZE, SIZE))
        realistic = r.random() < 0.8
        if realistic:
            tame(b, r, 0)
            tame(b, r, 1)
        b.set(0, 0x43, 1, r.choice([1, 3, 5, r.randrange(0x2b), r.randrange(256)]))
        b.set(1, 0x43, 1, r.choice([r.randrange(0x2b), r.randrange(0x2b, 256)]))
        b.set(0, 0x81, 1, r.randrange(1, 31) if realistic else r.randrange(256))
        b.set(0, 0x169, 2, r.choice([r.randrange(10, 101), r.randrange(101), r.randrange(65536)]))
        player = r.choice([OTHER, A, T])
        part = r.randrange(16) if r.random() < 0.9 else r.randrange(0x300)
        chance = r.randrange(101) if realistic else r.choice([r.randrange(101), r.getrandbits(32)])
        weapon = r.choice([0xffffffff, 0xf, 0x10, r.randrange(0x20), r.getrandbits(32)])
        bonus = r.choice([0, r.randrange(-10, 30) & 0xffffffff] + ([] if realistic else [r.getrandbits(32)]))
        swing = r.choice([0, r.randrange(-20, 20) & 0xffff] + ([] if realistic else [r.getrandbits(16)]))
        defence = r.choice([0, r.randrange(-20, 20) & 0xffffffff] + ([] if realistic else [r.getrandbits(32)]))
        seed = r.getrandbits(32)
        if r.random() < 0.15:  # crit chance equal to the crit roll (first rand after seed)
            first = ((seed * 0x41C64E6D + 0x3039) >> 16) & 0x7FFF
            b.set(0, 0x169, 2, 1 + first % 100)
        e.write(A, b.b[0])
        e.write(T, b.b[1])
        e.w32(PLAYER, player)
        e.w16(SWING, swing)
        e.w32(DEFENCE, defence)
        e.w32(emu.RAND_SEED, seed)
        calls.clear()
        hit = e.call(0x2e032, eax=A, edx=T, ebx=part, ecx=chance, stack=(weapon, bonus))
        print(n, '%x %x %x %x %x %x %x %x' % (seed, player, part, chance, weapon, bonus, swing, defence), b,
              '|', hit, '%08x %08x' % (fnv(e.read(A, SIZE)), fnv(e.read(T, SIZE))), e.u32(emu.RAND_SEED),
              '|', ' ; '.join(calls))


if __name__ == '__main__':
    main()
