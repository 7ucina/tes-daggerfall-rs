"""qmisc.c's small routines (tests/questmisc.rs): the section and record
accessors 309E8/30A23 (signed offsets, signed record sizes and indices)
and the quest-item list's slot routines 30D8E/30DE1/30E34 on a filled
list. Plain memory.

Line: op n args | result | the item list before (hex; synthetic) |
digest of the list after"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

Q, LIST, SIZES = 0x300000, 0x195a14, 0x199788
e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
for n in range(4000):
    leakcheck.case(e)
    e.write(Q, fill(n * 2, 0x40))
    e.write(SIZES, fill(n * 2 + 1, 0x20))
    e.write(LIST, fill(n * 3, 100))
    # make some slots share objects and quest numbers, so the searches hit
    objs = [0, 0x1000, 0x2000, r.getrandbits(32)]
    for i in range(10):
        if r.random() < 0.6:
            e.w32(LIST + 10 * i + 2, r.choice(objs))
        if r.random() < 0.5:
            e.w8(LIST + 10 * i + 1, r.choice([1, 2, 0xFF]))
    before = e.read(LIST, 100)
    op = r.choice(['section', 'record', 'free', 'replace', 'end'])
    if op == 'section':
        kind = r.choice([0, 3, 4, 7, r.randrange(16), 0xFFFF, 0x8000])
        res = e.call(0x309e8, eax=Q, edx=kind)
        args = '%x' % kind
    elif op == 'record':
        kind = r.choice([0, 3, 4, 7, r.randrange(16)])
        idx = r.choice([0, 1, 5, 0xFFFF, 0x7FFF, r.randrange(100)])
        res = e.call(0x30a23, eax=Q, edx=kind, ebx=idx)
        args = '%x %x' % (kind, idx)
    elif op == 'free':
        o = r.choice(objs)
        res = e.call(0x30d8e, eax=o)
        args = '%x' % o
    elif op == 'replace':
        o, new = r.choice(objs), r.getrandbits(32)
        res = e.call(0x30de1, eax=o, edx=new)
        args = '%x %x' % (o, new)
    else:
        qn = r.choice([1, 2, 0xFF, 0x101, r.getrandbits(32)])
        res = e.call(0x30e34, eax=qn)
        args = '%x' % qn
    print('%s %d %s | %x | %s | %08x' % (op, n, args, res, before.hex(), fnv(e.read(LIST, 100))))
