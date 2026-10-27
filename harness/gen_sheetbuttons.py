"""sheet.c's table-reached buttons (src/sheetbuttons.rs,
tests/sheetbuttons.rs): the name box 3BAD0, the inventory 3BB48, the
factions' list 3BC48 (its walk 3BB8D, 8E3F7 and 192EE run for real), the
spellbook 3BD06, the skill lists 3BD44/3BD65/3BD89, the class's help
3C400, the logbook 3C4A0, the empty button 3C522, an attribute's
button 3C53A, a trainer's offer 3C9C1 and TEXT.RSC closed 3D3F0.
gen_sheetbuttons.py FALL.EXE [seed] [count].

Stubbed and logged: 8C566, 3EC2A, 3B436, 926AD, 417C8, 3BDB0, 55748,
255B7, 6CB53, 6A683, 3F09F, 3C5A4, 7DDC9, 9DEA7, A0024; the
planned answers (55748, 6CB53) logged after. The mouse read 12B136
is logged and lets the button go ([12AC00] 0) at the case's planned
count. sprintf, strlen and the checked strcat run for real.

Line: op n seed | arg spins answers | writes | result | calls | digests:
DGROUP, the item area, the table area, the top page."""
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

ITEMS, TABLE, TOP = 0x302000, 0x310000, 0x1fff000
calls = []
queue = []
spins = [0]


def planned():
    return queue.pop(0) if queue else 0


for a, regs, ret in ((0x8c566, ('eax', 'edx'), False), (0x3ec2a, ('eax', 'edx'), False), (0x3b436, (), False),
                     (0x926ad, ('eax', 'edx', 'ebx'), False), (0x417c8, ('eax',), False),
                     (0x3bdb0, ('eax', 'edx'), False), (0x55748, (), True), (0x255b7, (), False),
                     (0x6cb53, ('eax', 'edx'), True), (0x6a683, ('eax',), False),
                     (0x3f09f, ('eax', 'edx'), False), (0x3c5a4, ('eax',), False), (0x7ddc9, ('eax',), False),
                     (0x9dea7, ('eax',), False), (0xa0024, ('eax', 'edx', 'ebx'), False)):
    e.record(a, '%x' % a, calls, regs=regs, ret=planned if ret else None)


def mouse(m):
    calls.append('12b136')
    spins[0] -= 1
    if spins[0] <= 0:
        m.w8(0x12ac00, 0)


e.stub(0x12b136, mouse)

DG = (0x170000, 0x40000)
BASE = e.read(*DG)
OPS = {'name': 0x3bad0, 'inv': 0x3bb48, 'factions': 0x3bc48, 'book': 0x3bd06, 'primary': 0x3bd44,
       'major': 0x3bd65, 'minor': 0x3bd89, 'help': 0x3c400, 'log': 0x3c4a0, 'empty': 0x3c522, 'attr': 0x3c53a,
       'trainer': 0x3c9c1, 'close': 0x3d3f0}


def text(rnd, n):
    return bytes(rnd.randrange(0x20, 0x7f) for _ in range(n)) + b'\0'


def case(n, aim):
    leakcheck.case(e)
    del calls[:]
    del queue[:]
    seed = r.getrandbits(32)
    e.write(DG[0], BASE)
    for a, k, s in ((ITEMS, 0x4000, 1), (TABLE, 0x4000, 2), (TOP, 0x1000, 3)):
        e.write(a, bytes(fill(seed ^ s, k)))
    writes = []

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    def s(a, b):
        writes.append('s%x:%s' % (a, b.hex()))
        e.write(a, b)

    op = r.choice(list(OPS))
    arg = 0
    spins[0] = r.choice([0, 1, 2, 5])
    w(0x12ac00, 1, 0 if spins[0] == 0 else r.choice([1, 2, 3, r.randrange(1, 256)]))
    buf = ITEMS + 0x1000 if not aim else TOP + r.randrange(0x1000)
    w(0x195c44, 4, (buf - 0xd6d8) & 0xffffffff)
    w(0x195be0, 4, TABLE + 0x2000 if not (aim and r.random() < 0.3) else TOP + r.randrange(0x1000))
    if op == 'name':
        s(ITEMS + 0x3000, text(r, r.choice([0, 5, 16, 0x1f])))
        w(0x17d1ea, 4, ITEMS + 0x3000)
    elif op == 'factions':
        w(0x195aa0, 4, TABLE)
        first = TABLE + 0x100
        w(TABLE + 0x3f, 4, first if r.random() < 0.9 else 0)
        k = r.choice([0, 1, 3, 6, 10])
        # a faction tree of three siblings (ids 1..3, a name each at +3)
        fs = [ITEMS + 0x3800 + 0x100 * i for i in range(3)]
        w(0x19672c, 4, fs[0] if r.random() < 0.9 else 0)
        for i, f in enumerate(fs):
            s(f + 3, text(r, r.choice([0, 4, 12])))
            w(f + 0x21, 2, i + 1)
            w(f + 0x50, 4, fs[i + 1] if i + 1 < 3 else 0)
            w(f + 0x54, 4, 0)
        for i in range(k):
            o = TABLE + 0x100 + 0x100 * i
            w(o, 1, r.choice([0xa, 0xa, 0xa, 2, r.getrandbits(8)]))
            w(o + 0x37, 4, o + 0x100 if i + 1 < k else 0)
            w(o + 0x3f, 4, 0)
            w(o + 0x47, 1, r.choice([r.randrange(10), r.getrandbits(8)]))
            w(o + 0x49, 1, r.choice([r.randrange(8), r.getrandbits(8)]))
            w(o + 0x4a, 2, r.choice([1, 2, 3, 3, r.getrandbits(16)]))
        if k == 0:
            w(TABLE + 0x3f, 4, 0)
    elif op == 'help':
        t = ITEMS + 0x2000
        s(t, text(r, r.choice([0, 0, 8, 40])))
        queue.append(t if not (aim and r.random() < 0.5) else TOP + r.randrange(0x1000))
        w(0x195be8, 4, r.choice([0, 0x97979797, ITEMS + 0x2800, r.getrandbits(32)]))
        queue.append(r.choice([0, ITEMS + 0x2c00, r.getrandbits(32)]))
    elif op == 'attr':
        arg = r.choice([r.randrange(0xd, 0x20), r.randrange(0x40), r.getrandbits(32)])
        w(0x1940d9, 1, r.getrandbits(8))
        w(0x196279, 1, r.getrandbits(8))
        w(0x12ac00, 1, r.getrandbits(8))
        spins[0] = 0
    elif op == 'trainer':
        arg = r.getrandbits(32)
        p = TABLE + 0x2000
        now = r.getrandbits(32)
        w(0x195bf4, 4, now)
        w(p + 0x209, 4, r.choice([now, now - 0x2cf, now - 0x2d0, now - 0x2d1, now - 0x2d0, now + 1, r.getrandbits(32)]) & 0xffffffff)
        w(p + 0x81, 1, r.getrandbits(8))
        w(0x1a4a14, 4, r.choice([0, 0, 1, r.getrandbits(32)]))
    elif op == 'close':
        w(0x195d6c, 4, r.getrandbits(32))
    for a in (0x1940d8,):
        w(a, 1, r.getrandbits(8))
    q = ' '.join('%x' % v for v in queue)
    planned_spins = spins[0]
    try:
        e.call(OPS[op], eax=arg)
        res = 'ok'
    except emu.Fault:
        res = 'fault'
    dig = [fnv(e.read(*DG)), fnv(e.read(ITEMS, 0x4000)), fnv(e.read(TABLE, 0x4000)), fnv(e.read(TOP, 0x1000))]
    head = '%s %d %x' % (op, n, seed)
    print('%s | %x %x %s | %s | %s | %s | %s' % (
        head, arg, planned_spins, q, ' '.join(writes) or '-', res, ' ; '.join(calls) or '-',
        ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n, r.random() < 1 / 6)
