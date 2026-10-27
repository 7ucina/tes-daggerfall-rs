"""Book.c's and spells.c's prompt routines and the persona's name
(src/book.rs, src/spellmaker.rs, src/text.rs; tests/bookbits.rs): a
page's picture loaded 5A1C8, the book's jump to a page 5A3BC, the
spellmaker's name entry 37856 and the text code 1hn 49DD4.
gen_bookbits.py FALL.EXE [seed] [count].

Stubbed and logged: 6CB53 (eax edx; its answer planned per case), 3EC2A
(eax edx), 8C4E4 (eax), 8C566 (eax edx), 8B43B (eax edx ebx; planned).
The sprintfs (A0ED9, A0F5C) and the copy CE3E3 run for real. Each case
puts DGROUP and the work areas back, then writes its state (logged as
writes); a sixth of them aim a pointer near the top of memory.

Line: op n seed | arg planned | writes | result | calls | digests: DGROUP,
the item area, the top page, 12B500.."""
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
calls = []
planned = [0]
e.record(0x6cb53, '6cb53', calls, regs=('eax', 'edx'), ret=lambda: planned[0])
e.record(0x3ec2a, '3ec2a', calls, regs=('eax', 'edx'))
e.record(0x8c4e4, '8c4e4', calls, regs=('eax',))
e.record(0x8c566, '8c566', calls, regs=('eax', 'edx'))
e.record(0x8b43b, '8b43b', calls, regs=('eax', 'edx', 'ebx'), ret=lambda: planned[0])
DG = (0x170000, 0x40000)
KEEP = [DG, (0x12b500, 0x10)]
BASE = [(a, e.read(a, k)) for a, k in KEEP]
OPS = {'pic': 0x5a1c8, 'jump': 0x5a3bc, 'spname': 0x37856, 'persona': 0x49dd4}


def text(n):
    return bytes(r.choice([r.randrange(0x21, 0x7f), r.randrange(0x21, 0x7f), 0x20, r.randrange(1, 0x21),
                           r.randrange(0x80, 0x100)]) for _ in range(n))


def case(n, aim):
    leakcheck.case(e)
    del calls[:]
    seed = r.getrandbits(32)
    for a, b in BASE:
        e.write(a, b)
    for a, k, s in ((ITEMS, 0x4000, 1), (TOP, 0x1000, 3)):
        e.write(a, bytes(fill(seed ^ s, k)))
    writes = []

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    def s(a, b):
        # a string planted (its bytes and a 0)
        writes.append('s%x:%s' % (a, b.hex() or '-'))
        e.write(a, b + b'\0')

    op = r.choice(list(OPS))
    arg = 0
    planned[0] = r.choice([0, ITEMS + 0x800, r.getrandbits(32)])
    if op == 'pic':
        arg = ITEMS + 0x100
        s(arg, text(r.choice([0, 1, 8, 12, 30, r.randrange(0x40)])))
        if aim:
            arg = TOP + 0x1000 - r.randrange(1, 0x40)
        w(0x199d5e, 2, r.choice([0, 1, 2, 5, 0x10, 0x3f, r.getrandbits(16)]))
    elif op in ('jump', 'spname'):
        buf = ITEMS + 0x200 if not aim else TOP + 0xfe0 + r.randrange(0x20)
        w(0x195c44, 4, (buf - 0xd6d8) & 0xffffffff)
        prompt = 0x17d1e6 if op == 'jump' else 0x17d1f6
        if r.random() < 0.4:
            p = ITEMS + 0x1000
            s(p, text(r.choice([0, 5, 20, 60])))
            w(prompt, 4, p)
        if op == 'jump':
            w(0x199d5c, 2, r.choice([0, 1, 7, 0x7fff, 0xffff, 0x8000, r.getrandbits(16)]))
        else:
            w(0x178a0a, 4, r.choice([0x196036, ITEMS, r.getrandbits(32)]))
        w(0x12b508, 1, r.getrandbits(8))
    else:
        w(0x190cd4, 4, r.choice([0, 0, r.getrandbits(32), 1]))
        w(0x190d1f, 1, r.choice([0, 1, r.getrandbits(8)]))
        w(0x190d20, 1, r.choice([0, 1, r.getrandbits(8)]))
        src = ITEMS + 0x2000
        if aim:
            # the top page's fill runs to the top or stops at a byte
            # of 20h or below
            src = TOP + 0x1000 - r.randrange(1, 0x20)
        else:
            s(src, text(r.choice([0, 3, 10, 40])))
        w(0x195be0, 4, src)
    try:
        v = e.call(OPS[op], eax=arg)
        res = '%x' % (v & 0xffffffff) if op == 'persona' else 'ok'
    except emu.Fault:
        res = 'fault'
    dig = [fnv(e.read(*DG)), fnv(e.read(ITEMS, 0x4000)), fnv(e.read(TOP, 0x1000)), fnv(e.read(0x12b500, 0x10))]
    print('%s %d %x | %x %x | %s | %s | %s | %s' % (
        op, n, seed, arg, planned[0] & 0xffffffff, ' '.join(writes) or '-', res, ' ; '.join(calls) or '-',
        ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n, r.random() < 1 / 6)
