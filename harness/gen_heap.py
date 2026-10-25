"""Watcom near heap under the (disabled) memory checker: random sequences
of malloc/free through the game's wrappers (A00AF/A0024, tagged with a
file and line) and the runtime's (B8191/B828B), from an empty heap whose
globals are set explicitly (tests/heap.rs).

Each line: case | globals | ops (m SIZE=PTR, a SIZE=PTR, f PTR, r PTR) |
digests of the runtime variables and of the used DPMI arena."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import leakcheck  # noqa: E402
from fill import fnv  # noqa: E402

ARENA, ARENA_ZERO = 0x1000000, 0x400000
VARS = [(0x188a40, 0x90), (0x18d750, 0x20), (0x1ad41d, 1)]

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 400
zero = bytes(ARENA_ZERO)
for n in range(count):
    leakcheck.case(e)
    e.write(ARENA, zero)
    for a, k in VARS:
        e.write(a, bytes(k))
    d.arena = ARENA
    amblk = r.choice([0x1000, 0x2000, 0x8000, 0x10000])
    flags = r.choice([0x04, 0x24, 0x44, 0x64])
    busy = r.randrange(256)
    g = dict(first=0, rover=0, largest=0, amblk=amblk, grow=1, end=0x1b5520, ext=1, sub=0,
             flags=flags, busy=busy)
    e.w32(0x18d75c, 0); e.w32(0x18d760, 0); e.w32(0x18d764, 0)
    e.w32(0x18d9dc, amblk); e.w32(0x18d9e4, 1); e.w32(0x1893a8, 0x1b5520)
    e.w8(0x1893d6, 1); e.w8(0x1893d7, 0); e.w8(0x188ac3, flags); e.w8(0x1ad41d, busy)
    live, ops = [], []
    big = r.random() < 0.2
    if r.random() < 0.4:  # fragment: many small blocks, every other one freed
        for _ in range(r.randrange(4, 120)):
            size = r.randrange(1, 40)
            p = e.call(0xb8191, eax=size)
            ops.append('m %x=%x' % (size, p))
            live.append(p)
        step = r.choice([2, 3])
        for p in live[::step]:
            e.call(0xb828b, eax=p)
            ops.append('f %x' % p)
        live = [p for i, p in enumerate(live) if i % step]
    for _ in range(r.randrange(1, 80)):
        k = r.random()
        if k < 0.55 or not live:
            size = r.choice([r.randrange(0, 16), r.randrange(1, 300), r.randrange(1, 5000),
                             r.randrange(1, 0x30000) if big else r.randrange(1, 64), 0xFFFFFFD5, 0xFFFFFFFF])
            if r.random() < 0.5:
                p = e.call(0xb8191, eax=size)
                ops.append('m %x=%x' % (size, p))
            else:
                file, line = r.getrandbits(32), r.randrange(1000)
                p = e.call(0xa00af, eax=size, edx=file, ebx=line)
                ops.append('a %x %x %x=%x' % (size, file, line, p))
            if p:
                live.append(p)
        elif k < 0.95:
            p = live.pop(r.randrange(len(live)))
            if r.random() < 0.5:
                e.call(0xb828b, eax=p)
                ops.append('f %x' % p)
            else:
                file, line = r.getrandbits(32), r.randrange(1000)
                e.call(0xa0024, eax=p, edx=file, ebx=line)
                ops.append('r %x %x %x' % (p, file, line))
        else:
            e.call(0xb828b, eax=0)
            ops.append('f 0')
    top = d.arena
    vars_ = fnv(b''.join(e.read(a, k) for a, k in VARS))
    print(n, '|', ' '.join('%s=%x' % kv for kv in g.items()), '|', ' ; '.join(ops),
          '| %08x %x %08x' % (vars_, top, fnv(e.read(ARENA, top - ARENA))))
