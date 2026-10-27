"""World leftovers (src/worldbits.rs, tests/worldbits.rs): the night's
spawns 26508, the sky's buffers freed 3503D, the object pool freed
8D9B9, any pool freed 69F39 and haggling's offer settled 686DA.
gen_worldbits.py FALL.EXE [seed] [count].

Stubbed and logged: 266C7 (eax), A0024 (eax edx ebx), 3F09F (eax edx).
Each case puts DGROUP and the work areas back, then writes its state
(logged as writes); a sixth of them aim a pointer near the top of
memory.

Line: op n seed | arg | writes | result | calls | digests: DGROUP, the
item area, the top page."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
count = int(sys.argv[3]) if len(sys.argv) > 3 else 1200

ITEMS, TOP = 0x302000, 0x1fff000
FREED = 0x97979797
calls = []
e.record(0x266c7, '266c7', calls, regs=('eax',))
e.record(0xa0024, 'a0024', calls, regs=('eax', 'edx', 'ebx'))
e.record(0x3f09f, '3f09f', calls, regs=('eax', 'edx'))
DG = (0x170000, 0x40000)
BASE = e.read(*DG)
OPS = {'night': 0x26508, 'sky': 0x3503d, 'objects': 0x8d9b9, 'pool': 0x69f39, 'offer': 0x686da}
EDGE = [0, 1, 2, 0x7fffffff, 0x80000000, 0x80000001, 0xffffffff, 0xfffffffe, 100, 1000, 0x10000]


def ptr():
    return r.choice([0, FREED, ITEMS + r.randrange(0x1000), r.getrandbits(32), FREED ^ 1, 0x97979796])


def case(n, aim):
    leakcheck.case(e)
    del calls[:]
    seed = r.getrandbits(32)
    e.write(DG[0], BASE)
    for a, k, s in ((ITEMS, 0x4000, 1), (TOP, 0x1000, 3)):
        e.write(a, bytes(fill(seed ^ s, k)))
    writes = []

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    w(0x1889f0, 4, r.getrandbits(32))
    op = r.choice(list(OPS))
    arg = 0
    if op == 'night':
        arg = r.getrandbits(32)
        if r.random() < 0.5:
            for i in range(4):
                w(0x17a028 + i, 1, r.choice([0, 0xff, r.getrandbits(8)]))
    elif op == 'sky':
        for a in (0x198500, 0x198504, 0x1970e0, 0x1970e4):
            w(a, 4, ptr())
    elif op == 'objects':
        w(0x195e1c, 4, ptr())
    elif op == 'pool':
        arg = r.choice([0x195e18, ITEMS + r.randrange(0x1000)])
        if aim:
            arg = r.choice([TOP + 0xff8 + r.randrange(8), 0xfffffffc, 0xfffffffb])
        else:
            w(arg + 4, 4, ptr())
    else:
        arg = r.choice(EDGE + [r.getrandbits(32), r.randrange(5000)])
        rec = ITEMS + 0x100 if not aim else TOP + 0xf70 + r.randrange(0x90)
        w(0x195be0, 4, rec)
        if rec + 0x89 <= TOP + 0x1000 and not aim:
            gold = r.choice(EDGE + [r.getrandbits(32), r.randrange(5000), arg, arg - 1, arg + 1])
            w(rec + 0x85, 4, gold)
        w(0x1a5a52, 2, r.choice([0, 1, 2, 3, 8, 0x10, r.getrandbits(16), 0x8000]))
        for i in range(0x20):
            w(0x1a53e8 + 2 * (i - 4), 2, r.getrandbits(16))
    try:
        e.call(OPS[op], eax=arg)
        res = 'ok'
    except emu.Fault:
        res = 'fault'
    dig = [fnv(e.read(*DG)), fnv(e.read(ITEMS, 0x4000)), fnv(e.read(TOP, 0x1000))]
    print('%s %d %x | %x | %s | %s | %s | %s' % (
        op, n, seed, arg, ' '.join(writes) or '-', res, ' ; '.join(calls) or '-',
        ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n, r.random() < 1 / 6)
