"""disease.c's werebeast and vampire schedule on a booted session
(tests/moon.rs): the shape change 67027, the werebeast's night 67550,
the curse-cure quests 6770E (picking quest files with 4C274 over the
real ARENA2 listing: only digested) and 67A1D (adding a condition
67A47 into [1A3AA4]; XnGine's distance C7FD9 stubbed).

The player's objects are plain memory: up to three children of the
player object chained by +37h (kinds 0Bh lycanthropy/disease, 2, 9),
sometimes ending in a pointer past memory (the walk faults). Up to
three equipment slots hold items, some with enchantment 1Ah(3).
Stubbed and recorded: the message line 7CBA1, the message box 3EC2A,
the paper doll 58E15, the hands 728D2, the distance C7FD9.

Line: case | ops | op | result | calls | digests (image, buffers, arena)"""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

POBJ, PREC, KIDS, ITEMS, MARK = 0x300000, 0x301000, 0x302000, 0x303000, 0x304000
BUFS = [(POBJ, 0x100), (PREC, 0x400), (KIDS, 0x300), (ITEMS, 0x300), (MARK, 0x10)]
IMAGE = (0x10000, 0x1B4000 - 0x10000)
STUBS = {0x7CBA1: 1, 0x3EC2A: 2, 0x58E15: 2, 0x728D2: 0, 0xC7FD9: 4}
REGS = ('eax', 'edx', 'ebx', 'ecx')

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 2000
log = []
snap = dos.Snapshot(e, d)
MARK0 = e.read(MARK, 0x10)  # digested, not filled each case: the session's bytes


def stub(addr, n):
    def fn(m):
        args = [m.reg(x) for x in REGS[:n]]
        ret = (args[0] ^ args[3]) & 0x7FF if addr == 0xC7FD9 else 0
        m.set_reg('eax', ret)
        log.append('%x %s=%x' % (addr, ','.join('%x' % v for v in args), ret))
    e.stub(addr, fn)


for a, n in STUBS.items():
    stub(a, n)


def w(ops, addr, fmt, *v):
    ops.append('w %x %s' % (addr, struct.pack(fmt, *v).hex()))


def apply(ops):
    for op in ops:
        p = op.split(' ')
        if p[0] == 'f':
            e.write(int(p[1], 16), fill(int(p[3]), int(p[2], 16)))
        else:
            e.write(int(p[1], 16), bytes.fromhex(p[2]))


DAY = 1440
for n in range(count):
    ops = ['f %x %x %d' % (a, s, n * 8 + i) for i, (a, s) in enumerate(BUFS[:4])]
    w(ops, 0x195AA0, '<I', POBJ)
    w(ops, 0x195BE0, '<I', PREC)
    # the player's children
    nk = r.choice([0, 1, 1, 2, 3])
    kids = [KIDS + 0x100 * i for i in range(nk)]
    w(ops, POBJ + 0x3F, '<I', kids[0] if kids else 0)
    for i, k in enumerate(kids):
        nxt = kids[i + 1] if i + 1 < nk else r.choice([0, 0, 0, 0, 0, 0x7FFFFF00])
        w(ops, k + 0x37, '<I', nxt)
        w(ops, k, '<B', r.choice([0xB, 0xB, 0xB, 2, 9]))
        w(ops, k + 0x47, '<B', r.choice([0x65, 0x66, 0x65, 0x66, 0x10, 0x64]))
    # equipment
    for s in range(0x1B):
        w(ops, PREC + 0x16F + 4 * s, '<I', 0)
    for i in range(r.choice([0, 0, 1, 2])):
        it = ITEMS + 0x100 * i
        w(ops, PREC + 0x16F + 4 * r.randrange(0x1B), '<I', it)
        w(ops, it + 0x47 + 0x43, '<hh', r.choice([0x1A, 0x1A, -1, 5]), r.choice([3, 3, 2]))
    if r.random() < 0.1:   # a slot past memory: only an enchantment test faults on it
        w(ops, PREC + 0x16F + 4 * r.randrange(0x1B), '<I', 0x7FFFFF00)
    # the player's record
    clock = r.choice([r.getrandbits(32), r.randrange(0, 600000) * DAY + r.randrange(DAY),
                      r.randrange(0, 20000) * 32 * DAY + r.choice([0, 1, 28, 31]) * DAY + r.randrange(DAY)])
    w(ops, 0x195BF4, '<I', clock)
    w(ops, PREC + 0x43, '<B', r.choice([0, 1, 7, 8, 8, 9, 10, 9, 10, r.randrange(256)]))
    w(ops, PREC + 0x201, '<I', (clock - r.choice([0, 1, 0x4AF, 0x4B0, 0x4B1, r.getrandbits(32)])) & 0xFFFFFFFF)
    w(ops, PREC + 0x60, '<I', (clock - r.choice([0, 0x4EC0, 0x4EC1, 0x6000, 0x9D80, 0x9D81, 0x20000,
                                                 r.randrange(0x9E00), r.getrandbits(32)])) & 0xFFFFFFFF)
    w(ops, PREC + 0x7E, '<h', r.choice([4, 5, 20, 100, 0x7FFF, -5, r.randrange(-0x8000, 0x8000)]))
    w(ops, PREC + 0x7C, '<h', r.choice([0, 4, 50, 0x7FFF, r.randrange(-0x8000, 0x8000)]))
    w(ops, PREC + 0x1F8, '<B', r.choice([0, 0, 1]))
    w(ops, PREC + 0x81, '<B', r.choice([0, 1, 2, 5, 9, 0xFF]))
    w(ops, 0x1961F5, '<B', r.choice([0, 0x41]))
    w(ops, emu.RAND_SEED, '<I', r.getrandbits(32))
    k = r.random()
    if k < 0.3:
        op = 'shape %x' % r.choice([0, 0, 1])
    elif k < 0.6:
        op = 'moon'
    elif k < 0.95:
        op = 'cure %x' % r.choice([0, 1])
        if r.random() < 0.4:   # a vampire's monthly roll (its 30 boundary)
            w(ops, PREC + 0x43, '<B', 8)
            op = 'cure 1'
        for a, root in ((0x1917E4, b'c:\\dagger\\arena2\\'), (0x191834, b'd:\\dagger\\arena2\\')):
            root = root if r.random() < 0.9 else b'x:\\none\\'
            w(ops, a, '<%ds' % (len(root) + 1), root)
        w(ops, 0x195BF8, '<I', MARK)
        w(ops, MARK, '<H', r.choice([0, 4]))
    else:
        nc = r.choice([0, 1, 2])
        w(ops, 0x195B14, '<I', nc)
        for i in range(nc):
            w(ops, 0x190504 + 4 * i, '<I', KIDS + 0x100 * i)
        w(ops, 0x1A3AA4, '<I', r.getrandbits(32))
        op = 'cond %x' % r.randrange(0, 12)
    snap.restore()
    e.write(MARK, MARK0)  # or an earlier case's mark stays (LEAKCHECK)
    apply(ops)
    log.clear()
    p = op.split(' ')
    try:
        if p[0] == 'shape':
            e.call(0x67027, eax=int(p[1], 16), budget=2_000_000)
        elif p[0] == 'moon':
            e.call(0x67550, budget=2_000_000)
        elif p[0] == 'cure':
            e.call(0x6770E, eax=int(p[1], 16), budget=50_000_000)
        else:
            e.call(0x67A1D, edx=int(p[1], 16), budget=2_000_000)
        res = 'ok'
    except (emu.Fault, emu.Hang):
        res = 'fault'
    top = d.arena
    ds = ['%08x' % fnv(e.read(*IMAGE))] + ['%08x' % fnv(e.read(a, s)) for a, s in BUFS]
    ds.append('%08x' % fnv(e.read(0x1000000, top - 0x1000000)))
    print('%d | %s | %s | %s | %s | %s' % (n, ' ; '.join(ops), op, res, ' ; '.join(log) or '-', ' '.join(ds)))
