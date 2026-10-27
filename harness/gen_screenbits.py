"""The screens' small table-reached routines (src/screenbits.rs,
tests/screenbits.rs): icons.c's buttons 5D3DB .. 5D583, logbook.c's
6AB2B / 6AB67 / 6B072, pickbook.c's 420AF / 420CE / 420F0, click.c's
75AE9 .. 7606C and book.c's 5A54A. gen_screenbits.py FALL.EXE [seed]
[count].

Every callee stubbed and logged with its register arguments (4C274's
fifth from the stack).

Line: op n seed | eax edx ebx | writes | result | calls | digests:
DGROUP, the item area, the top page."""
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

A, AD, ADB = ('eax',), ('eax', 'edx'), ('eax', 'edx', 'ebx')
for a, regs in ((0x3b1f3, A), (0x417c8, A), (0x42e24, A), (0x926ad, ADB), (0x4259c, A), (0x98651, ()),
                (0x9a993, A), (0x26904, ()), (0x717ec, ()), (0x4330a, A), (0x69938, ADB), (0x4204e, A),
                (0x75a75, ()), (0x7567b, AD), (0x756c6, A), (0x8da1c, A), (0x922f6, ADB), (0x75cff, ()),
                (0x202c5, A), (0x7653c, AD), (0x12dbcc, ADB)):
    e.record(a, '%x' % a, calls, regs=regs)


def stacked(m):
    calls.append('4c274 %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx'), m.stack_arg(0)))
    m.pop_args = 4


e.stub(0x4c274, stacked)

DG = (0x170000, 0x40000)
BASE = e.read(*DG)
OPS = {'sheet': 0x5d3db, 'spellbook': 0x5d3fd, 'use': 0x5d41f, 'inventory': 0x5d45d, 'i4259c': 0x5d4f2,
       'i98651': 0x5d514, 'map': 0x5d531, 'i717ec': 0x5d566, 'i4330a': 0x5d583, 'logback': 0x6ab2b,
       'logon': 0x6ab67, 'logclear': 0x6b072, 'pick0': 0x420af, 'pick1': 0x420ce, 'pick2': 0x420f0,
       'c75ae9': 0x75ae9, 'c75b18': 0x75b18, 'c75b3f': 0x75b3f, 'c75d73': 0x75d73, 'c75d9a': 0x75d9a,
       'c75dc1': 0x75dc1, 'c75e7b': 0x75e7b, 'c7606c': 0x7606c, 'b5a54a': 0x5a54a}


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

    op = r.choice(list(OPS))
    regs = [r.getrandbits(32), r.getrandbits(32), r.getrandbits(32)]
    if r.random() < 0.5:
        regs = [r.randrange(8), r.randrange(8), r.randrange(8)]
    w(0x196279, 1, r.getrandbits(8))
    w(0x195aa4, 4, r.getrandbits(32))
    page = r.choice([0, 1, 2, 5, r.getrandbits(32)])
    w(0x1a3fa0, 4, page)
    w(0x1a3fa8, 4, r.choice([0, 1, page, page + 1, page + 2, r.getrandbits(32)]))
    for a in (0x1a4c90, 0x1a4c88):
        w(a, 4, r.getrandbits(32))
    w(0x1a4c9d, 1, r.getrandbits(8))
    w(0x1a4c9e, 3, r.getrandbits(24))
    w(0x195be0, 4, ITEMS + 0x100 if not (aim and r.random() < 0.5) else TOP + r.randrange(0x1000))
    log = ITEMS + 0x1000 if not aim else TOP + r.randrange(0x1000) - 0x47
    w(0x1959b0, 4, log)
    if op == 'logclear':
        base = (log + 0x47) & 0xffffffff
        regs[0] = r.getrandbits(32)
        regs[1] = r.choice([r.randrange(4), r.randrange(0x40), r.getrandbits(32)])
        if base + 0x40 <= ITEMS + 0x3000:
            for i in range(0x20):
                w(base + 2 * i, 2, r.choice([r.getrandbits(16), r.getrandbits(8)]))
            if r.random() < 0.7:
                w(base + 2 * r.randrange(0x20), 2, regs[0] & 0xff)
    try:
        e.call(OPS[op], eax=regs[0], edx=regs[1], ebx=regs[2])
        res = 'ok'
    except emu.Fault:
        res = 'fault'
    dig = [fnv(e.read(*DG)), fnv(e.read(ITEMS, 0x4000)), fnv(e.read(TOP, 0x1000))]
    print('%s %d %x | %x %x %x | %s | %s | %s | %s' % (
        op, n, seed, regs[0], regs[1], regs[2], ' '.join(writes) or '-', res, ' ; '.join(calls) or '-',
        ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n, r.random() < 1 / 6)
