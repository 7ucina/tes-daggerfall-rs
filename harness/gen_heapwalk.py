"""The C runtime's heap walk and checks (tests/heapwalk.rs): _nheapwalk
A2A76 (over _heapwalk A2A84), _heapchk A2A2B and the checker's block check
A29BA, with the memory checker off as the shipped game has it.

Each case builds a heap as gen_heap does (an empty heap, its globals set,
then mallocs B8191 and frees B828B), sometimes breaks one block's length
(a bad node), then walks it from an entry of 0 (or, sometimes, from a
block) until the walk answers non-zero or 400 steps, and runs the two
checks.

Line: case | globals | ops (m SIZE=PTR, f PTR, x PTR=LEN for a length
written) | start | the walk's answers | digest of the entry after each step,
each check's answer and the runtime variables after it | digest of the arena."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

ARENA, ARENA_ZERO = 0x1000000, 0x400000
VARS = [(0x188a40, 0x90), (0x18d750, 0x20), (0x1ad41d, 1)]
ENTRY = 0x300000

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 600
zero = bytes(ARENA_ZERO)
for n in range(count):
    leakcheck.case(e)
    e.write(ARENA, zero)
    for a, k in VARS:
        e.write(a, bytes(k))
    d.arena = ARENA
    amblk = r.choice([0x1000, 0x2000, 0x8000])
    flags = r.choice([0x04, 0x24, 0x44, 0x64])
    g = dict(amblk=amblk, flags=flags)
    e.w32(0x18d75c, 0); e.w32(0x18d760, 0); e.w32(0x18d764, 0)
    e.w32(0x18d9dc, amblk); e.w32(0x18d9e4, 1); e.w32(0x1893a8, 0x1b5520)
    e.w8(0x1893d6, 1); e.w8(0x1893d7, 0); e.w8(0x188ac3, flags); e.w8(0x1ad41d, 0)
    live, ops = [], []
    if r.random() < 0.9:
        for _ in range(r.randrange(1, 60)):
            if r.random() < 0.65 or not live:
                size = r.choice([r.randrange(0, 16), r.randrange(1, 300), r.randrange(1, 0x3000)])
                p = e.call(0xb8191, eax=size)
                ops.append('m %x=%x' % (size, p))
                if p:
                    live.append(p)
            else:
                p = live.pop(r.randrange(len(live)))
                e.call(0xb828b, eax=p)
                ops.append('f %x' % p)
    if live and r.random() < 0.2:
        # a block whose length doesn't move the walk on
        p = r.choice(live) - 4
        v = r.choice([0, 1, (-r.randrange(1, 64)) & 0xFFFFFFFF | 1])
        e.w32(p, v)
        ops.append('x %x=%x' % (p, v))
    start = 0
    heaps, hp = [], e.u32(0x18d75c)
    while hp:
        heaps.append(hp)
        hp = e.u32(hp + 8)
    k = r.random()
    if live and k < 0.25:
        start = r.choice(live) - 4
    elif heaps and k < 0.35:
        # a heap's own header: the walk takes it as a block of its heap
        start = r.choice(heaps)
    e.write(ENTRY, bytes(fill(n, 16)))
    e.w32(ENTRY, start)
    answers, seen = [], bytearray()
    for _ in range(400):
        a = e.call(0xa2a76, eax=ENTRY)
        answers.append(a)
        seen += e.read(ENTRY, 14)
        if a:
            break
    h = fnv(bytes(seen))
    chk = e.call(0xa2a2b)
    mid = fnv(b''.join(e.read(a, k) for a, k in VARS))
    blk = e.call(0xa29ba, stack=[r.getrandbits(32)])
    vars_ = fnv(b''.join(e.read(a, k) for a, k in VARS))
    top = d.arena
    walk = ','.join('%x' % a for a in answers)
    print(n, '|', ' '.join('%s=%x' % kv for kv in g.items()), '|', ' ; '.join(ops) or '-', '|', '%x' % start,
          '|', walk, '| %08x %x %08x %x %08x | %x %08x' % (h, chk, mid, blk, vars_, top, fnv(e.read(ARENA, top - ARENA))))
