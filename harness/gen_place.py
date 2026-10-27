"""The place dispatch's placers and the message box (src/uisupport.rs,
tests/place.rs): 76FF2 (ahead of the camera), 7716B (near it, or at a
point of the ring), 77412 (at a kind-6 marker of the camera's block),
76E98 (in front of the camera), 7DE82 (a message printed into a box);
then 100 cases of the inventory's tab buttons 97D5A / 97D7C / 97D9E /
97DC0 and the empty button 93ECD.
gen_place.py FALL.EXE [seed] [count].

Stubbed and logged ("addr args..." hex): 14B45B (the ground), 4083A (a
spot free), 23C72 (in sight), 8C4E4 and 3EC2A; the first three answer
the case's answers in turn (listed in the line). rand, 7D6AE, CE6E2,
C7FD9, C808D, 62EF7, 9DEAC, 9A663 / 9A0A0 and the sprintf run for real.

Line: op n seed | args | writes | answers | result | calls | digests:
DGROUP (the ring, the scratch flat and the random seed in it), the
objects, the top of memory, 12B500..12B510."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
count = int(sys.argv[3]) if len(sys.argv) > 3 else 1500

OBJ = 0x320000
TOP = 0x1FFF000
RING = 0x1A4CA0
calls, answers = [], []


def stub(addr, nregs, ret=False):
    regs = ('eax', 'edx', 'ebx', 'ecx')[:nregs]

    def fn(m):
        calls.append(' '.join(['%x' % addr] + ['%x' % m.reg(x) for x in regs]))
        if ret:
            m.set_reg('eax', answers.pop(0) if answers else 0)
    e.stub(addr, fn)


stub(0x14b45b, 2, ret=True)
stub(0x4083a, 3, ret=True)
stub(0x23c72, 2, ret=True)
stub(0x8c4e4, 1)
stub(0x3ec2a, 2)

KEEP = [(0x170000, 0x40000), (0x1a4ca0, 0x320), (0x12b500, 0x10)]
BASE = [(a, e.read(a, k)) for a, k in KEEP]
OPS = {'ahead': 0x76ff2, 'near': 0x7716b, 'marker': 0x77412, 'front': 0x76e98, 'box': 0x7de82}
# (appended so the earlier ops' streams stay as they were: drawn apart)
TABS = {'tab1': 0x97d5a, 'tab2': 0x97d7c, 'tab3': 0x97d9e, 'tab4': 0x97dc0, 'noop': 0x93ecd}
MARKER = (0xc7 << 7) | 8   # kind 6


def case(n, aim):
    leakcheck.case(e)
    del calls[:]
    del answers[:]
    seed = r.getrandbits(32)
    for a, b in BASE:
        e.write(a, b)
    for a, k, s in ((OBJ, 0x4000, 1), (TOP, 0x1000, 4)):
        e.write(a, bytes(fill(seed ^ s, k)))
    writes = []

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    def obj(i):
        return OBJ + 0x100 * i

    def coord():
        # (now and then any word: the grid's index past its table faults)
        return r.choice([r.randrange(-0x3000, 0x3000), r.randrange(-0x400, 0x400), r.randrange(-0x400, 0x400),
                         r.randrange(0x8000), r.getrandbits(32) if r.random() < 0.2 else 0x100])

    cam, world, o, block = obj(0), obj(1), obj(2), obj(3)
    w(emu.RAND_SEED, 4, r.getrandbits(32))
    w(0x195aa4, 4, cam)
    w(0x195ac4, 4, world)
    for k in (7, 0xb, 0xf):
        w(cam + k, 4, coord())
        w(world + k, 4, coord())
    w(cam + 3, 2, r.getrandbits(16))
    w(cam + 0x43, 4, block)
    w(0xcea24, 4, r.choice([0x100, 0x400, 0, r.getrandbits(32)]))
    w(0x19629d, 1, r.choice([0, 0, 0, 1]))
    w(0x195ce0, 4, r.randrange(0x8000))
    w(0x195ce4, 4, r.randrange(0x8000))
    nring = r.choice([0, 19, 20, 32, 0x7fffffff, 0x80000000, 0xffffffff, r.randrange(40)])
    w(0x1a4fb8, 4, nring)
    for i in range(0x20):
        for k in range(3):
            w(RING + 0xc * i + 4 * k, 4, coord())
    # the block's objects: a list from +3Fh, markers (kind 22h, +1Bh the
    # marker word) and others, some nested
    nobj = r.choice([0, 1, 3, 6, 10, r.randrange(12)])
    objs = [obj(4 + i) for i in range(nobj)]
    w(block + 0x3f, 4, objs[0] if objs else 0)
    for i, p in enumerate(objs):
        mk = r.random() < 0.7
        w(p, 1, 0x22 if mk else r.choice([2, 0x22, 0x12]))
        w(p + 0x1b, 2, MARKER if mk else r.choice([MARKER + 1, 0x6380, r.getrandbits(16)]))
        w(p + 0x37, 4, objs[i + 1] if i + 1 < nobj else 0)
        w(p + 0x3f, 4, 0)
        for k in (7, 0xf):
            w(p + k, 4, coord())
        # heights near the camera's, within 40h or not
        cy = int.from_bytes(e.read(cam + 0xb, 4), 'little')
        w(p + 0xb, 4, (cy + r.choice([0, 0x3f, 0x40, 0x41, -0x40, 0x100, r.randrange(-0x80, 0x80)])) & 0xffffffff)
    for i in range(6):
        answers.append(r.choice([0, 0, 1, r.getrandbits(32), r.randrange(-0x100, 0x100) & 0xffffffff]))
    op = r.choice(list(OPS))
    if n >= TAB_FROM:
        op = r.choice(list(TABS))
    if op == 'ahead':
        regs = [o if not aim else TOP + 0xff8]
    elif op == 'near':
        lo = r.choice([0, 0, 0x80, 0x100, r.randrange(0x1000)])
        hi = lo + r.choice([0, 1, 0x200, 0xb98, r.randrange(0x1000)])
        regs = [o if not aim else TOP + 0xff8, lo, hi]
        if r.random() < 0.3:
            # every ring point exactly lo or hi (or one past) across from
            # the camera: the bounds' ties
            lo_, hi_ = (0x80, 0xc18) if lo == 0 else (lo, hi)
            d = r.choice([lo_, hi_, lo_ + 1, hi_ - 1])
            cx = int.from_bytes(e.read(cam + 7, 4), 'little')
            cz = int.from_bytes(e.read(cam + 0xf, 4), 'little')
            w(0x1a4fb8, 4, 32)
            # (no spot found in the 50 tries: every answer 0)
            answers[:] = [0] * 6
            for i in range(0x20):
                w(RING + 0xc * i, 4, (cx + d) & 0xffffffff)
                w(RING + 0xc * i + 8, 4, cz)
    elif op == 'marker':
        regs = [o if not aim else TOP + 0xff8]
        if objs and r.random() < 0.3:
            # the markers level with the camera, 50h (or 51h) across
            cx, cy, cz = (int.from_bytes(e.read(cam + k, 4), 'little') for k in (7, 0xb, 0xf))
            d = r.choice([0x50, 0x50, 0x51])
            for p in objs:
                w(p + 7, 4, (cx + d) & 0xffffffff)
                w(p + 0xb, 4, cy)
                w(p + 0xf, 4, cz)
    elif op == 'front':
        for k in (3,):
            w(o + k, 2, r.getrandbits(16))
        for k in (7, 0xf):
            w(o + k, 4, coord())
        if r.random() < 0.4:
            # its heading exactly 190h (or one less) from the camera's
            # bearing to it (C808D run here for the bearing)
            cx, cz = (int.from_bytes(e.read(cam + k, 4), 'little') for k in (7, 0xf))
            ox, oz = (int.from_bytes(e.read(o + k, 4), 'little') for k in (7, 0xf))
            try:
                b = e.call(0xc808d, eax=cx, edx=cz, ebx=ox, ecx=oz)
            except emu.Fault:
                b = 0
            w(o + 3, 2, (b + r.choice([0x190, -0x190, 0x18f, -0x18f])) & 0x7ff)
        regs = [o if not aim else TOP + 0xff8]
    elif op in TABS:
        w(0x195d44, 4, r.getrandbits(32))
        regs = []
    else:
        text = bytes(r.randrange(0x20, 0x7f) for _ in range(r.choice([0, 3, 20, 60])))
        tp = obj(30)
        for i, c in enumerate(text + b'\0'):
            w(tp + i, 1, c)
        w(0x195c44, 4, r.choice([OBJ + 0x2000 - 0xd6d8, OBJ + 0x2000 - 0xd6d8, TOP + 0xf80 - 0xd6d8]) if not aim
          else TOP + 0xff0 - 0xd6d8)
        regs = [r.getrandbits(32), tp]
    ans = ' '.join('%x' % a for a in answers) or '-'
    try:
        v = e.call({**OPS, **TABS}[op], **dict(zip(('eax', 'edx', 'ebx', 'ecx'), regs)))
        res = 'ok %x' % v if op not in ('box',) and op not in TABS else 'ok'
    except emu.Fault:
        res = 'fault'
    dig = [fnv(e.read(0x170000, 0x40000)), fnv(e.read(OBJ, 0x4000)), fnv(e.read(TOP, 0x1000)),
           fnv(e.read(0x12b500, 0x10))]
    print('%s %d %x | %s | %s | %s | %s | %s | %s' % (
        op, n, seed, ' '.join('%x' % a for a in regs), ' '.join(writes), ans, res,
        ' ; '.join(calls) or '-', ' '.join('%08x' % v for v in dig)), flush=True)


TAB_FROM = count
for n in range(count + 100):
    case(n, r.random() < 1 / 8)
