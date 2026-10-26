"""moninit.c's picture reload after a load (src/moninit.rs, tests/moninit.rs):
78C79 (all freed, the trees walked) and 78B8A (one creature reloaded).

Usage: gen_moninit.py FALL.EXE [seed] [n]

Line: kind seed obj answers world dungeon archive objkind | calls | result | fnv 190704..+200h | fnv of
the object (300h bytes) | the buffer 1903A4 (10h, hex) | [MC_FILE] [MC_LINE]
- kind: all (78C79) or one (78B8A of obj); seed: the pictures table and
  the object are filled from it; answers: 12FCE's and 13260's;
- calls by address, logged with their registers."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
N = int(sys.argv[3]) if len(sys.argv) > 3 else 600
TOP = emu.MEM_TOP
log = []
answers = []


def ans():
    return answers.pop(0) if answers else 0


e.record(0xA0024, 'a0024', log, regs=('eax', 'edx', 'ebx'))
e.record(0x8E3F7, '8e3f7', log, regs=('eax', 'edx'))
e.record(0x12FCE, '12fce', log, regs=('eax', 'edx', 'ebx'), ret=ans)
e.record(0x13260, '13260', log, regs=('eax', 'edx', 'ebx'), ret=ans)


def fnv(b):
    h = 0x811C9DC5
    for x in b:
        h = ((h ^ x) * 0x01000193) & 0xFFFFFFFF
    return h


def xs(x):
    """xorshift32: the fills' stream (tests/moninit.rs has the same)."""
    x ^= (x << 13) & 0xFFFFFFFF
    x ^= x >> 17
    x ^= (x << 5) & 0xFFFFFFFF
    return x


def table(seed):
    out, x = bytearray(), seed | 1
    for i in range(0x80):
        x = xs(x)
        v = (0, 0, 0x97979797, xs(x ^ 0x1234))[x & 3]
        out += v.to_bytes(4, 'little')
    return bytes(out)


def obj_bytes(seed, kind):
    b, x = bytearray(), (seed ^ 0x5A5A) | 1
    for i in range(0x300):
        x = xs(x)
        b.append(x & 0xFF)
    b[0] = kind
    if seed & 0x30 == 0:
        b[0x47 + 0x27A + 8:0x47 + 0x27A + 12] = bytes(4)
    return bytes(b)


for n in range(N):
    leakcheck.case(e)
    log.clear()
    seed = r.getrandbits(32)
    kind = r.choice(['all', 'one', 'one', 'one'])
    obj = r.choice([0x300000 + r.randrange(0x10000), TOP - 0x300 + r.randrange(0x40, 0x300)])
    a = [r.choice([0, r.randrange(0x400), r.getrandbits(32)]), r.choice([0, 0x310000 + r.randrange(0x10000), r.getrandbits(32)])]
    answers[:] = a
    e.write(0x190704, table(seed))
    e.write(0x1903A4, bytes(0x10))
    e.write(0x188A9B, bytes(8))
    world, dungeon, archive = r.getrandbits(32), r.getrandbits(32), r.randrange(8)
    e.w32(0x195AC4, world)
    e.w32(0x1959A8, dungeon)
    e.w32(0x195AC8, archive)
    okind = r.choice([0x12, 0x12, 0x12, r.getrandbits(8)])
    ob = obj_bytes(seed, okind)
    e.write(obj, ob[:max(0, min(0x300, TOP - obj))])
    try:
        if kind == 'all':
            e.call(0x78C79)
        else:
            e.call(0x78B8A, eax=obj)
        res = 'ok'
    except emu.Fault:
        res = 'fault'
    print('%s %x %x %s %x %x %x %x | %s | %s | %08x | %08x | %s | %x %x' % (
        kind, seed, obj, ' '.join('%x' % v for v in a), world, dungeon, archive, okind, ','.join(log), res,
        fnv(e.read(0x190704, 0x200)), fnv(e.read(obj, max(0, min(0x300, TOP - obj)))),
        e.read(0x1903A4, 0x10).hex(), e.u32(0x188A9B), e.u32(0x188A9F)))
