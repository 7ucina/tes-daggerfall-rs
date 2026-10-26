"""More small interface routines (src/uisupport.rs, src/money.rs,
tests/uisupport2.rs): the list popup 7D3CA / 7D5D9, a building's byte
7E350, the nearest marker 7E441, the hot boxes' texts 7EC8F, the icons'
clicks 5D2DE, the view's scale 80727, a table's entry 45E45, the nearest
kind 20h object 46114, the place dispatch 77960, a container opened
7567B, the item count 757C9, the click passed on 76503, and the letters
of credit 7F394 / 7F41F / 7F4DB / 7F558. gen_uisupport2.py FALL.EXE
[seed] [count].

Stubbed and logged ("addr args..." hex, stack arguments after the
registers): 6CB53, 8CA9A (18 on the stack), 8CCC8, 144F68 (1), 7D53F,
7CA1F (1), 69938, the icons' 11 routines, 76FF2, 7716B, 77412, 777B8,
922F6, 7653C. Those that answer take the case's answers in turn (listed
in the line). 8E55F, 7D6EA, 7DF35, C7FD9 and C7FF4 run for real. 77960's
unset answer (its slot ebp-14h) is planted and listed as `stale`.

Line: op n seed | args | writes | answers | stale | result | calls |
digests: DGROUP, the objects, the records, the lists, the keys."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import le  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
count = int(sys.argv[3]) if len(sys.argv) > 3 else 1800

OBJ, REC, LISTS = 0x320000, 0x328000, 0x32C000
TOP = 0x1FFF000
STALE = emu.STACK_TOP - 0x1C
calls, answers = [], []


def answer():
    return answers.pop(0) if answers else 0


def stub(addr, nregs=2, stack=0, ret=False):
    regs = ('eax', 'edx', 'ebx', 'ecx')[:nregs]

    def fn(m):
        parts = ['%x' % addr] + ['%x' % m.reg(x) for x in regs]
        esp = m.reg('esp')
        parts += ['%x' % m.u32(esp + 4 + 4 * k) for k in range(stack)]
        if ret:
            v = answer()
            m.set_reg('eax', v)
        m.pop_args = 4 * stack
        calls.append(' '.join(parts))
    e.stub(addr, fn)


L = le.LE(sys.argv[1])


def image(a, n):
    o = next(o for o in L.objs if o.base <= a < o.base + len(o.data))
    return bytes(o.data[a - o.base:a - o.base + n])


ICON_FNS = sorted({int.from_bytes(image(0x185c58 + 12 * i + 8, 4), 'little') for i in range(11)})
stub(0x6cb53, 2, ret=True)
stub(0x8ca9a, 4, 18)
stub(0x8ccc8, 3)
stub(0x144f68, 4, 1)
stub(0x7d53f, 1, ret=True)
stub(0x7ca1f, 4, 1)
stub(0x69938, 3)
for f in ICON_FNS:
    stub(f, 1)
stub(0x76ff2, 1, ret=True)
stub(0x7716b, 3, ret=True)
stub(0x77412, 1, ret=True)
stub(0x777b8, 3, ret=True)
stub(0x922f6, 3)
stub(0x7653c, 2)

KEEP = [(0x170000, 0x40000), (0x12ac00, 0x10), (0xc5400, 4)]
BASE = [(a, e.read(a, k)) for a, k in KEEP]
OPS = {'popup': 0x7d3ca, 'run': 0x7d5d9, 'bbyte': 0x7e350, 'marker': 0x7e441, 'hot': 0x7ec8f,
       'icons': 0x5d2de, 'scale': 0x80727, 'find': 0x45e45, 'near20': 0x46114, 'place': 0x77960,
       'open': 0x7567b, 'count': 0x757c9, 'pass': 0x76503, 'covers': 0x7f394, 'pay': 0x7f41f,
       'letter': 0x7f4db, 'wealth': 0x7f558}
RETURNS = {'run', 'bbyte', 'marker', 'find', 'place', 'covers', 'pay', 'letter', 'wealth'}


def case(n, aim):
    leakcheck.case(e)
    del calls[:]
    del answers[:]
    seed = r.getrandbits(32)
    for a, b in BASE:
        e.write(a, b)
    for a, k, s in ((OBJ, 0x2000, 1), (REC, 0x1000, 2), (LISTS, 0x1000, 3), (TOP, 0x1000, 4)):
        e.write(a, bytes(fill(seed ^ s, k)))
    writes = []

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    def top():
        return TOP + 0x1000 - r.randrange(1, 0x40)

    def obj(i):
        return OBJ + 0x100 * i

    op = r.choice(list(OPS))
    regs = []
    stack = []
    stale = r.getrandbits(32)
    e.w32(STALE, stale)
    mx, my = r.randrange(-5, 330), r.randrange(-5, 210)
    w(0x12ac04, 2, mx)
    w(0x12ac06, 2, my)
    if op == 'popup':
        w(0x195afc, 4, r.choice([0, 0, REC]) if not aim else top())
        for k in (4, 6):
            w(REC + k, 2, r.choice([0, 1, 0x50, 0x140, 0x8000, 0xffff, r.getrandbits(16)]))
        lst = LISTS if not aim or r.random() < 0.5 else top()
        k = r.choice([0, 1, 3, 8])
        for i in range(k):
            w(LISTS + 4 * i, 4, LISTS + 0x400 + 0x20 * i)
        w(LISTS + 4 * k, 4, 0)
        answers.append(r.choice([REC, REC, 0, top()]))
        regs = [lst]
    elif op == 'run':
        w(0x195afc, 4, r.choice([REC, 0, r.getrandbits(32)]))
        for a in (0x195f40, 0x195f3e, 0x195f42, 0x195f3c):
            w(a, 2, r.choice([0, 0x50, 0x7fff, 0x8000, r.getrandbits(16)]))
        answers.append(r.choice([0, 1, 5, 0xffffffff, r.getrandbits(32)]))
    elif op == 'bbyte':
        rec = r.choice([0, REC, REC]) if not aim else top()
        w(REC + 0xf, 1, r.getrandbits(8) | r.choice([0, 1, 1, 1]))
        v = r.getrandbits(32)
        w(REC + 2, 4, v)
        w(0x195bf4, 4, r.choice([v, v - 1, v - 1, v + 1, r.getrandbits(32)]))
        if rec == 0:
            # the camera in a building (7DF35): up to a kind 2Bh flagged
            cam, b = obj(0), obj(1)
            w(0x195aa4, 4, r.choice([cam, cam, cam, 0, 0x96969696]))
            w(cam, 1, r.choice([2, 0x20]))
            w(cam + 0x43, 4, b)
            w(b, 1, r.choice([0x2b, 0x2b, 0x2b, 0x2b, 1]))
            w(b + 0x15, 2, r.choice([1, 1, 1, 1, 0]))
            w(b + 0x43, 4, 0)
            idx = r.choice([0, 3, 3, 3, 0xffff])
            w(b + 0x1b, 2, idx)
            w(0x195bdc, 4, REC + 0x400)
            # mostly the record found is REC itself
            w(REC + 0x400 + 0x2b, 4, REC - (idx & 0xff) * 0x1a - r.choice([0, 0, 0, 0, 0, 0x1a]))
        regs = [rec]
    elif op == 'marker':
        cam, a, p, c, c2 = obj(0), obj(1), obj(2), obj(3), obj(4)
        w(0x195aa4, 4, cam if not aim else top())
        w(cam + 0x43, 4, a)
        w(a, 1, r.choice([2, 0x20]))
        w(a + 0x15, 2, 0)
        w(a + 0x43, 4, p)
        w(p, 1, r.choice([0x2b, 0x2b, 0x2b, 1, 2]))
        w(p + 0x15, 2, 1)
        w(p + 0x3f, 4, c)
        w(c, 1, r.choice([0x2b, 2]))
        w(c + 0x37, 4, c2)
        w(c2, 1, 0x2b)
        pos = {}
        for o in (cam, p):
            for k in (7, 0xb, 0xf):
                pos[o, k] = r.randrange(-0x800, 0x800)
                w(o + k, 4, pos[o, k])
        dx, dy, dz = (pos[cam, k] - pos[p, k] for k in (7, 0xb, 0xf))
        for o in (c, c2):
            b = o + 0x47
            cnt = r.choice([0, 1, 2, 5, 9])
            w(b + 2, 1, cnt)
            w(b + 0xd, 4, REC if not aim or r.random() < 0.5 else top())
        for i in range(10):
            for k in range(3):
                w(REC + 0x10 * i + 4 * k, 4, r.choice([r.randrange(-0x800, 0x800)] * 3 + [r.getrandbits(32)]))
            w(REC + 0x10 * i + 0xc, 4, r.getrandbits(32))
        t = r.random()
        if t < 0.25:
            # the second marker where the first is: a tie
            for k in range(3):
                w(REC + 0x10 + 4 * k, 4, int.from_bytes(e.read(REC + 4 * k, 4), 'little'))
        elif t < 0.45:
            # the first exactly 100000 off (the starting best)
            w(REC, 4, dx - 100000)
            w(REC + 4, 4, dy)
            w(REC + 8, 4, dz)
        regs = [r.choice([0, 1, 2, 2, 3])]
    elif op == 'hot':
        k = r.choice([0, 1, 3, 6, 0xffffffff])
        boxes, texts = REC, LISTS
        for i in range(6):
            x0 = r.choice([mx - 1, mx, mx + 1, r.randrange(-10, 320)])
            y0 = r.choice([my - 1, my, my + 1, r.randrange(-10, 200)])
            w(boxes + 12 * i, 2, x0)
            w(boxes + 12 * i + 2, 2, y0)
            w(boxes + 12 * i + 4, 2, r.choice([mx + 1, mx, x0 + 50, r.randrange(-10, 330)]))
            w(boxes + 12 * i + 6, 2, r.choice([my + 1, my, y0 + 30, r.randrange(-10, 210)]))
        if aim:
            texts = top()
        regs = [r.choice([0, 0x50, 0x8000, r.getrandbits(32)]), r.choice([0, 0x30, 0xffff, r.getrandbits(32)]),
                k, boxes]
        stack = [texts]
    elif op == 'icons':
        i = r.randrange(11)
        w(0x195e7a, 1, r.choice([0, 1, 1, 2]))
        w(0x195e7f, 1, r.choice([0, 0, 1]))
        w(0x199d70, 1, r.choice([i, i, 0, 3, 5, 10, 0xff, r.randrange(11)]))
        w(0x196279, 1, r.getrandbits(8))
        w(0x195aa4, 4, r.getrandbits(32))
        regs = [r.choice([0, 1, 0x100])]
        # a box's edge or inside
        b = image(0x185c58 + 12 * i, 8)
        x0, y0, x1, y1 = (int.from_bytes(b[k:k + 2], 'little', signed=True) for k in (0, 2, 4, 6))
        w(0x12ac04, 2, r.choice([x0, x0 + 1, x1 - 1, x1, (x0 + x1) // 2, mx]))
        w(0x12ac06, 2, r.choice([y0, y0 + 1, y1 - 1, y1, (y0 + y1) // 2, my]))
    elif op == 'scale':
        for a, s in ((0x1a5b2c, 2), (0x1a5afc, 4), (0x195ab0, 4), (0x178a01, 2), (0x1a5b2e, 2)):
            w(a, s, r.choice([0, 1, -1, 0x100, 0x7fff, 0x8000, r.getrandbits(8 * s), r.randrange(-300, 300)]))
    elif op == 'find':
        w(0x196a90, 4, REC if not aim else top())
        w(0x196a8c, 4, r.choice([0, 1, 5, 20, 0x80000000, r.randrange(30)]))
        ids = [r.getrandbits(16) for _ in range(20)]
        for i, v in enumerate(ids):
            w(REC + 6 * i + 4, 2, v)
        regs = [r.choice(ids + [r.getrandbits(32), ids[0] | 0x10000])]
    elif op == 'near20':
        o, p = obj(0), obj(1)
        w(0x195ac4, 4, p if not aim else top())
        w(o, 1, r.choice([0x20, 0x20, 2]))
        w(o + 0xb, 4, r.choice([-1300, -1301, -1200, -1199, -1250, r.getrandbits(32)]))
        for k in (7, 0xf):
            w(o + k, 4, r.randrange(-0x2000, 0x2000))
            w(p + k, 4, r.randrange(-0x2000, 0x2000))
        w(0x199718, 4, r.choice([0x7fffffff, 0, 0x800, 0x80000000, 0xffffffff, r.randrange(0x3000), r.getrandbits(32)]))
        if r.random() < 0.3:
            # the nearest so far exactly as near (C7FD9)
            pv = lambda a: int.from_bytes(e.read(a, 4), 'little', signed=True)
            ax, az = abs(pv(o + 7) - pv(p + 7) - 0x298), abs(pv(o + 0xf) - pv(p + 0xf) - 0x7f3)
            w(0x199718, 4, ax + az - (min(ax, az) >> 1))
        regs = [o]
    elif op == 'place':
        o, p = obj(0), obj(1)
        w(0x1789fa, 1, r.choice([0, 1, 1, 2, 3, 4, 0xff]))
        w(0x195ac4, 4, p)
        w(p + 0x1b, 2, r.choice([0xffff, 0, 5]))
        answers.append(r.choice([0, 0, 1, r.getrandbits(32)]))
        regs = [o if not aim else top(), r.getrandbits(32), r.getrandbits(32)]
    elif op == 'open':
        o, c = obj(0), obj(1)
        w(0x1940d4, 1, r.getrandbits(8))
        w(o + 0x3f, 4, r.choice([0, c, c]) if not aim else top())
        regs = [r.getrandbits(32), o]
    elif op == 'count':
        o = obj(0) if not aim else top()
        w(obj(0), 1, r.choice([2, 2, 1, r.getrandbits(8)]))
        w(0x190be4, 4, r.choice([0, 0xffffffff, r.getrandbits(32)]))
        regs = [o]
    elif op == 'pass':
        w(0x196276, 1, r.choice([0, 3, 4, 0xff, r.getrandbits(8)]))
        regs = [r.getrandbits(32), r.getrandbits(32)]
    else:
        # the letters: a small inventory under the player object
        player = obj(0)
        w(0x195aa0, 4, player)
        w(0x195be0, 4, REC)
        w(REC + 0x85, 4, r.choice([0, 100, r.getrandbits(32)]))
        items = [obj(i) for i in range(1, 9)]
        w(player + 0x3f, 4, items[0])
        for i, o in enumerate(items):
            w(o, 1, r.choice([2, 2, 2, 1, 0x2b]))
            w(o + 0x67, 2, r.choice([0x1b, 0x1b, 0x1c, r.getrandbits(16)]))
            w(o + 0x69, 2, r.choice([2, 2, 1, r.getrandbits(16)]))
            w(o + 0x6b, 4, r.choice([0, 50, 100, 101, 99, 0xffffffff, r.getrandbits(32)]))
            nxt = items[i + 1] if i + 1 < len(items) and r.random() < 0.7 else 0
            w(o + 0x37, 4, nxt)
            w(o + 0x3f, 4, 0)
        # one nested
        w(items[1] + 0x3f, 4, items[7] if r.random() < 0.5 else 0)
        w(items[7] + 0x37, 4, 0)
        amount = r.choice([0, 50, 99, 100, 101, r.getrandbits(32)])
        w(0x195b84, 4, amount)
        w(0x195af4, 4, r.getrandbits(32))
        w(0x195d68, 4, r.choice([0, 1, 3]))
        if aim:
            w(items[0] + 0x37, 4, top())
        if op in ('covers', 'pay'):
            regs = [r.choice(items) if not aim else top()]
        elif op == 'letter':
            regs = [amount]
    ans = ' '.join('%x' % a for a in answers) or '-'
    try:
        v = e.call(OPS[op], **dict(zip(('eax', 'edx', 'ebx', 'ecx'), regs)), stack=stack)
        res = 'ok %x' % v if op in RETURNS else 'ok'
    except emu.Fault:
        res = 'fault'
    dig = [fnv(e.read(0x170000, 0x40000)), fnv(e.read(OBJ, 0x2000)), fnv(e.read(REC, 0x1000)),
           fnv(e.read(LISTS, 0x1000)), fnv(e.read(0x12ac00, 0x10)), fnv(e.read(0xc5400, 4))]
    print('%s %d %x | %s | %s | %s | %x | %s | %s | %s' % (
        op, n, seed, ' '.join('%x' % a for a in regs + stack) or '-', ' '.join(writes), ans, stale, res,
        ' ; '.join(calls) or '-', ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n, r.random() < 1 / 6)
