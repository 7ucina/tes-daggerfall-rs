"""Repair scheduling 9830F (tests/repair.rs): the items left with the
repairer (children of [195B20]) get their ready times. The routine's
longest time and its index start as stack words it never sets; the
generator plants them at their frame slots ([ebp-34h], [ebp-2Ch]).

Line: case | stale-longest stale-index clock | items: cond max ... |
digest of the container and items, then each item's ready time"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

SHOP, ITEMS, SIZE = 0x300000, 0x301000, 0x100
EBP = emu.STACK_TOP - 8  # push ebp after the return address
e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)


def word():
    return r.choice([0, 1, 999, 1000, 1001, 0x7FFF, 0x8000, 0xFFFF, r.randrange(0x10000), r.randrange(3000)])


for n in range(int(sys.argv[3]) if len(sys.argv) > 3 else 3000):
    leakcheck.case(e)
    e.write(SHOP, fill(n * 20, SIZE))
    count = r.choice([0, 1, 1, 2, 3, 5, 8])
    items = [ITEMS + SIZE * k for k in range(count)]
    pairs = []
    for k, a in enumerate(items):
        e.write(a, fill(n * 20 + 1 + k, SIZE))
        cond, mx = word(), word()
        if r.random() < 0.5:  # usually worn, not over-mended
            cond, mx = min(cond, mx), max(cond, mx)
        e.w16(a + 0x47 + 0x2C, cond)
        e.w16(a + 0x47 + 0x2E, mx)
        e.w32(a + 0x37, items[k + 1] if k + 1 < count else 0)
        pairs.append((cond, mx))
    e.w32(SHOP + 0x3F, items[0] if items else 0)
    e.w32(0x195B20, SHOP)
    stale = r.choice([0, -1, 0x7FFFFFFF, -0x80000000, r.randrange(0, 5000), r.getrandbits(32) - (1 << 31)])
    index = r.choice([0, 1, 2, 7, 100, -1, r.getrandbits(32) - (1 << 31)])
    clock = r.getrandbits(32)
    e.w32(EBP - 0x34, stale & 0xFFFFFFFF)
    e.w32(EBP - 0x2C, index & 0xFFFFFFFF)
    e.w32(0x195BF4, clock)
    e.call(0x9830F)
    dig = fnv(e.read(SHOP, SIZE) + b''.join(e.read(a, SIZE) for a in items))
    print(n, '| %x %x %x |' % (stale & 0xFFFFFFFF, index & 0xFFFFFFFF, clock),
          ' '.join('%x %x' % p for p in pairs) or '-', '| %08x' % dig,
          ' '.join('%x' % e.u32(a + 0x2B) for a in items))
