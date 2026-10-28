"""career.c's biography viewer (src/biography.rs, tests/biography.rs): the
screen 255B7 with its pages drawn 2576B, the page down 254E2 and up 25539
its buttons reach, the lines counted 2581C, each alone too; and 24BD9's
pick. Then a block of 200 of 24AB1, the click on a background answer
(12B2D3 stubbed and logged too; the mouse's script presses and lets go
on, off and at the edges of the answers' boxes, then clicks in answer
0's, which always holds (50h, 50h)). gen_biography.py FALL.EXE [seed]
[count].

Stubbed and logged: 6CB53 (planned answers, logged after), 69938, 7CA1F
(its fifth argument on the stack), 8059B, CDD81, A0024. The mouse read
12B136 plays the case's script of (buttons, x, y) into [12AC00],
[12AC04], [12AC06]; past it the button goes up when held ([196279] bit 1)
and else clicks inside the third button, so every screen ends. strlen and
the checked memcpy run for real.

Line: op n seed | answers / script (b,x,y ...) | writes | result | calls |
digests: DGROUP, the item area, the top page, the screen."""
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

ITEMS, TOP, SCREEN, PIC = 0x302000, 0x1fff000, 0x1e00000, 0x1e10000
calls = []
queue = []
script = []
clicking = False


def planned():
    return queue.pop(0) if queue else 0


e.record(0x6cb53, '6cb53', calls, regs=('eax', 'edx'), ret=planned)
for a, regs in ((0x69938, ('eax', 'edx', 'ebx')), (0x8059b, ()), (0xcdd81, ('eax',)),
                (0xa0024, ('eax', 'edx', 'ebx')), (0x12b2d3, ('eax', 'edx'))):
    e.record(a, '%x' % a, calls, regs=regs)


def text_stub(m):
    calls.append('7ca1f %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx'), m.stack_arg(0)))
    m.pop_args = 4


def mouse(m):
    calls.append('12b136')
    if script:
        b, x, y = script.pop(0)
    elif clicking:
        # the click cases: press and let go inside answer 0's box
        b, x, y = (0 if m.u8(0x12ac00) else 1), 0x50, 0x50
    elif m.u8(0x196279) & 1:
        b, x, y = 0, 0x120, 0xc0
    else:
        b, x, y = 1, 0x120, 0xc0
    m.w8(0x12ac00, b)
    m.w16(0x12ac04, x)
    m.w16(0x12ac06, y)


e.stub(0x7ca1f, text_stub)
e.stub(0x12b136, mouse)

DG = (0x170000, 0x40000)
BASE = e.read(*DG)
OPS = {'show': 0x255b7, 'down': 0x254e2, 'up': 0x25539, 'count': 0x2581c, 'draw': 0x2576b, 'pick': 0x24bd9}
WEIGHTS = {'show': 5, 'down': 2, 'up': 2, 'count': 1, 'draw': 1, 'pick': 1}
SPOTS = ((0xb6, 0xbd), (0xc0, 0xc2), (0xb5, 0xbd), (0xd2, 0xbd), (0xdd, 0xc2), (0xd1, 0xc0), (0x117, 0xbc),
         (0x132, 0xc2), (0x116, 0xbe), (0x50, 0x50), (0xc1, 0xbd), (0xde, 0xbe), (0x133, 0xbe), (0xb8, 0xbc),
         (0xd5, 0xbc), (0x120, 0xbb), (0xb8, 0xc3), (0xd5, 0xc3), (0x120, 0xc3))


def bio(rnd, k):
    out = b''
    for _ in range(k):
        out += bytes(rnd.randrange(0x20, 0x7f) for _ in range(rnd.choice([0, 1, 5, 20, 40]))) + b'\0'
    return out


def case(n, aim):
    leakcheck.case(e)
    del calls[:]
    del queue[:]
    del script[:]
    seed = r.getrandbits(32)
    e.write(DG[0], BASE)
    for a, k, s in ((ITEMS, 0x4000, 1), (TOP, 0x1000, 3), (SCREEN, 0xfa00, 4), (PIC, 0xfa00, 5)):
        e.write(a, bytes(fill(seed ^ s, k)))
    writes = []

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    def s(a, b):
        writes.append('s%x:%s' % (a, b.hex()))
        e.write(a, b)

    op = r.choices(list(OPS), [WEIGHTS[o] for o in OPS])[0]
    t = ITEMS + 0x400
    body = bio(r, r.choice([0, 1, 5, 21, 22, 30, 50, 90]))
    s(t - 1, b'\0' + body)
    length = len(body) if r.random() < 0.8 else max(0, len(body) + r.choice([-3, -1, 1, 7]))
    if aim:
        t2 = TOP + r.randrange(0x1000)
        body = body[:max(0, TOP + 0x1000 - t2)]
        s(t2, body)
        t = t2
        length = len(body) + r.choice([0, 0x40, 0x2000])
    w(0xc0ba8, 4, length)
    w(0x143550, 4, SCREEN)
    w(0x195aa4, 4, r.getrandbits(32))
    for a in (0x12ac00, 0x196279):
        w(a, 1, r.getrandbits(8))
    w(0x1889f0, 4, r.getrandbits(32))
    if op == 'show':
        queue.append(r.choice([PIC, PIC, 0, 0x97979797, ITEMS + 0x2000]))
        queue.append(t)
        for _ in range(r.choice([0, 1, 3, 6, 12])):
            x, y = r.choice(SPOTS)
            script.append((r.choice([0, 1, 1, 1, 3, 2]), x, y))
    else:
        # mid-text: a top line somewhere in it, its number, the counts
        lines = body.count(b'\0')
        starts = [t] + [t + i + 1 for i, c in enumerate(body) if c == 0][:-1] if lines else [t]
        k = r.randrange(len(starts))
        w(0x196d6c, 4, t)
        w(0x196d70, 4, t + length)
        w(0x196d74, 4, r.choice([lines, lines + 1, max(0, lines - 1), r.getrandbits(32)]))
        w(0x196d78, 4, r.choice([starts[k], starts[k], t, t + length, t - r.randrange(1, 8)]))
        w(0x196d68, 4, r.choice([k, k, 0, r.getrandbits(32)]))
        w(0x195be8, 4, PIC)
        w(0x190d64, 2, r.choice([0, 1, 2, 7, r.getrandbits(16)]))
        if op == 'draw':
            for _ in range(r.choice([0, 1])):
                script.append((r.getrandbits(8), r.getrandbits(16), r.getrandbits(16)))
    q = ' '.join('%x' % v for v in queue)
    sc = ' '.join('%x,%x,%x' % v for v in script)
    try:
        v = e.call(OPS[op])
        res = '%x' % v if op == 'count' else 'ok'
    except emu.Fault:
        res = 'fault'
    except emu.Hang:
        res = 'hang'
    dig = [fnv(e.read(*DG)), fnv(e.read(ITEMS, 0x4000)), fnv(e.read(TOP, 0x1000)), fnv(e.read(SCREEN, 0xfa00))]
    print('%s %d %x | %s / %s | %s | %s | %s | %s' % (
        op, n, seed, q, sc, ' '.join(writes) or '-', res, ' ; '.join(calls) or '-',
        ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n, r.random() < 1 / 6)

# 24AB1, the click on an answer: its own block after the rest (its own
# generator, so the cases above are unchanged). Answer 0's box always
# holds (50h, 50h), where the mouse goes once the script runs out; the
# others' boxes are random or around the script's points; the script
# presses, drags and lets go on and off the boxes and their edges.
rc = random.Random((int(sys.argv[2]) if len(sys.argv) > 2 else 1) ^ 0x24ab1)
clicking = True


def click_case(n):
    leakcheck.case(e)
    del calls[:]
    del script[:]
    seed = rc.getrandbits(32)
    e.write(DG[0], BASE)
    for a, k, s in ((ITEMS, 0x4000, 1), (TOP, 0x1000, 3), (SCREEN, 0xfa00, 4), (PIC, 0xfa00, 5)):
        e.write(a, bytes(fill(seed ^ s, k)))
    writes = []

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    k = rc.choice([1, 1, 2, 3, 3, 4, 5, 8, 12, 0x20])
    w(0x190d64, 2, k)
    w(0x190d66, 2, rc.getrandbits(16))
    w(0x195aa4, 4, rc.getrandbits(32))
    w(0x12ac00, 1, rc.choice([0, 0, 1, 2, 3, rc.getrandbits(8)]))
    w(0x12ac04, 2, rc.getrandbits(16))
    w(0x12ac06, 2, rc.getrandbits(16))
    boxes = [(0x40, 0x40, 0x60, 0x60)]
    for i in range(1, min(k, 12)):
        if rc.random() < 0.15:
            continue
        x0, y0 = rc.randrange(-8, 0x140), rc.randrange(-8, 0xc8)
        bw, bh = rc.choice([0, 1, 2, 3, 0x20, 0x60]), rc.choice([0, 1, 2, 3, 0x10, 0x30])
        if rc.random() < 0.15:
            x0, y0 = 0x40 + rc.randrange(-4, 8), 0x40 + rc.randrange(-4, 8)
        boxes.append((x0, y0, x0 + bw, y0 + bh))
    for i, bx in enumerate(boxes):
        for j, v in enumerate(bx):
            w(0x179f74 + (i + 1) * 0xc + 2 * j, 2, v)
    for _ in range(rc.choice([0, 1, 2, 4, 8, 16])):
        bx = rc.choice(boxes)
        kind = rc.random()
        if kind < 0.4:
            x, y = rc.randrange(bx[0], bx[2] + 1), rc.randrange(bx[1], bx[3] + 1)
        elif kind < 0.6:
            x, y = rc.choice([bx[0], bx[2], bx[0] + 1, bx[2] - 1]), rc.choice([bx[1], bx[3], bx[1] + 1, bx[3] - 1])
        elif kind < 0.7:
            x, y = rc.getrandbits(16) - 0x8000, rc.getrandbits(16) - 0x8000
        else:
            x, y = rc.randrange(0x140), rc.randrange(0xc8)
        script.append((rc.choice([0, 0, 1, 1, 2, 3, rc.getrandbits(8)]), x & 0xffff, y & 0xffff))
    sc = ' '.join('%x,%x,%x' % v for v in script)
    try:
        e.call(0x24ab1)
        res = 'ok'
    except emu.Fault:
        res = 'fault'
    except emu.Hang:
        res = 'hang'
    dig = [fnv(e.read(*DG)), fnv(e.read(ITEMS, 0x4000)), fnv(e.read(TOP, 0x1000)), fnv(e.read(SCREEN, 0xfa00))]
    print('click %d %x |  / %s | %s | %s | %s | %s' % (
        n, seed, sc, ' '.join(writes) or '-', res, ' ; '.join(calls) or '-',
        ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(200):
    click_case(count + n)
