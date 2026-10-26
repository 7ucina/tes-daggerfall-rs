"""XnGine's weapon-hand pictures (src/xnhand.rs, tests/xnhand.rs): CB473
the hand at rest, CB381 a swing's frame, CB39A a frame drawn - on a
filled screen, through a light table, with the screen's row offsets and
the clip's top set.

Usage: gen_xnhand.py FALL.EXE [seed] [n]

Lines:
  OP EAX EDX EBX | pokes | result | screen
- OP: 0 CB473 (EAX the record, EDX the rows down), 1 CB381 (EAX the
  record, EDX the frame), 2 CB39A (EAX the frame, EDX the direction, EBX
  the rows down).
- pokes: `addr:size:value` (hex) written in order after the reset; the
  pictures' bytes are a pool's (fill(2) at PIC), the light table fill(3).
- result: `ok EAX` (CB381's frame; 0 for the others) or fault.
- screen: FNV-1a of SCR..SCR+20000h.

Each case starts from leakcheck.fresh (common::fresh_case) with the top
4000h bytes of memory cleared; the screen fill(1), the pictures' pool
fill(2) at PIC, the light table fill(3) at LIGHT, the row offsets y x 320
(y < 400h) at 142950."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
N = int(sys.argv[3]) if len(sys.argv) > 3 else 1200
TOP = emu.MEM_TOP
SCR, PIC, LIGHT = 0x300000, 0x340000, 0x360000
POOL = 0x10000
SCR_BYTES, PIC_BYTES, LIGHT_BYTES = bytes(fill(1, 0x20000)), bytes(fill(2, POOL)), bytes(fill(3, 0x200))
ROWS = b''.join((y * 320).to_bytes(4, 'little') for y in range(0x400))


def words(p, at, vals):
    for i, v in enumerate(vals):
        p.append((at + 2 * i, 2, v & 0xFFFF))


def rle(p, at, width, rows):
    """A frame's rows, run-length coded, at `at`: runs that use up each
    row's width exactly (one past it would run the width round 32 bits)."""
    out = bytearray()
    for _ in range(rows):
        left = width
        while left > 0:
            n = r.randrange(1, min(left, 0x80) + 1)
            if r.random() < 0.5:
                out.append(n - 1)
                out += bytes(r.randrange(0, 0x100) for _ in range(n))
            else:
                out.append(0x80 | (n - 1))
                out.append(0 if r.random() < 0.3 else r.randrange(1, 0x100))
            left -= n
    for i in range(0, len(out), 4):
        p.append((at + i, min(4, len(out) - i), int.from_bytes(out[i:i + 4], 'little')))
    return len(out)


def place():
    k = r.random()
    if k < 0.03:
        return TOP - r.randrange(0x10, 0x3000)
    return PIC + r.randrange(0, 0x400)


def case(p, aim=False):
    scr = SCR + r.choice([0, 0, r.randrange(0, 0x100)])
    if r.random() < 0.03:
        scr = TOP - r.randrange(0x8000, 0x12000)
    p.append((0x143550, 4, scr))
    p.append((0x195B80, 4, LIGHT + r.choice([0, 0, 0, r.randrange(0, 0x100)])))
    op = 2 if aim else r.choice([0, 1, 2, 2])
    if op:
        p.append((0x142944, 4, r.choice([0, r.getrandbits(32)])))
    at = place()
    if op == 0:
        x, y = r.randrange(0, 0x140), r.choice([r.randrange(0, 0xC8), r.randrange(0, 0x10000)])
        w, h = r.randrange(1, 0x80), r.randrange(1, 0x60)
        words(p, at, (x, y, w, h))
        off = r.choice([0, r.randrange(0, 0x40), r.randrange(-0x40, 0) & 0xFFFFFFFF])
        # the clip's top: above the hand, or within it (its rows above
        # skipped; at or past its last row the count would run round 32
        # bits - kept out)
        row = (y + off) & 0xFFFFFFFF
        row = row - (1 << 32) if row & 0x80000000 else row
        if row <= -h:
            off, row = 0, y
        top = r.choice([min(0, row), r.randrange(row, row + h), r.randrange(row - 0x20, row + 1)])
        p.append((0x142944, 4, top & 0xFFFFFFFF))
        return op, at, off, 0
    if op == 1:
        n = r.choice([0, 1, 2, r.randrange(0, 8)])
        words(p, at + 0xA, (r.randrange(0, 0x200),))
        f = at + 0xC + r.randrange(0, 0x200)
        for _ in range(n + 1):
            words(p, f + 0x4A, (r.randrange(0, 0x200),))
            f += r.randrange(0, 0x200)
        return op, at, n, 0
    w, h = r.randrange(1, 0x80), r.randrange(1, 0x50)
    x, y = r.randrange(0, 0x140), r.choice([r.randrange(0, 0xC8), r.randrange(0, 0x10000)])
    if aim:   # the frame's first row at the screen's very address
        x = 0
    dirs = r.randrange(1, 6)
    d = r.randrange(0, dirs)
    words(p, at, (w, h, 0, x, y))
    data = at + 0xC + 2 * dirs
    for k in range(dirs):
        words(p, at + 0xC + 2 * k, (data - at,))
        if k == d:
            data += rle(p, data, w, h)
    off = r.choice([0, r.randrange(0, 0x40), r.randrange(-0x400, 0) & 0xFFFFFFFF])
    if aim:
        off = -y & 0xFFFFFFFF
    return op, at, d, off


def one(aim=False):
    leakcheck.fresh(e)
    e.write(TOP - 0x4000, bytes(0x4000))
    e.write(SCR, SCR_BYTES)
    e.write(PIC, PIC_BYTES)
    e.write(LIGHT, LIGHT_BYTES)
    e.write(0x142950, ROWS)
    p = []
    op, eax, edx, ebx = case(p, aim)
    for a, size, v in p:
        e.write(a, (v & ((1 << 8 * size) - 1)).to_bytes(size, 'little')[:max(0, min(size, TOP - a))])
    try:
        out = e.call((0xCB473, 0xCB381, 0xCB39A)[op], eax=eax, edx=edx, ebx=ebx)
        res = 'ok %x' % (out if op == 1 else 0)
    except emu.Fault:
        res = 'fault'
    print('%d %x %x %x | %s | %s | %08x' % (
        op, eax, edx, ebx, ','.join('%x:%x:%x' % (a, s, v & ((1 << 8 * s) - 1)) for a, s, v in p),
        res, fnv(e.read(SCR, 0x20000))), flush=True)


def helper(op, a, b):
    """82609(a) (a wall's texture climbable, walk.rs) or CE6D4(a, b)
    (a times the sine, xnvec.rs): `OP EAX EDX 0 | | ok EAX | -`."""
    leakcheck.fresh(e)
    out = e.call(0x82609 if op == 3 else 0xCE6D4, eax=a, edx=b)
    print('%d %x %x 0 |  | ok %x | -' % (op, a, b, out), flush=True)


for n in range(N):
    one()
# aimed, on their own stream (the lines above unchanged): frames whose
# first row starts at the screen's address (a run there drawn or not by
# its kind's compare); 82609 about its bounds; CE6D4 over the angles
r = random.Random(1000 + (int(sys.argv[2]) if len(sys.argv) > 2 else 1))
for n in range(150):
    one(aim=True)
for w in [0, 1, 0xF9, 0xFA, 0xFB, 0x108, 0x109, 0x10A, 0xFFFFFFFF, 0x800000FB]:
    helper(3, w, 0)
for n in range(140):
    helper(4, r.choice([r.randrange(0, 0x100), r.getrandbits(32)]), r.choice([r.randrange(0, 0x800), r.randrange(0, 0x1000)]))
