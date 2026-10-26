"""XnGine's hurt sieve CD53C (src/damage.rs `hurt_overlay`,
tests/overlay.rs): colour F6h on alternate pixels of the clip's rows.

Usage: gen_overlay.py FALL.EXE [seed] [n]

Line: y0 y1 screen | result | fnv of TOP-30000h..TOP (hex)
- y0, y1: [142944], [14294C]; the rows' table 142950 holds 140h * i for
  i < 400h; screen: [143550], in the compared region.
- result: ok, or fault (no pairs, or the rows run past memory)."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
N = int(sys.argv[3]) if len(sys.argv) > 3 else 400
TOP = emu.MEM_TOP
LOW = TOP - 0x30000
ROWS = bytes(b for i in range(0x400) for b in (0x140 * i).to_bytes(4, 'little'))


def fnv(b):
    h = 0x811C9DC5
    for x in b:
        h = ((h ^ x) * 0x01000193) & 0xFFFFFFFF
    return h


for n in range(N):
    leakcheck.case(e)
    e.write(LOW, bytes(TOP - LOW))
    e.write(0x142950, ROWS)
    k = r.random()
    if k < 0.1:
        y0 = r.randrange(0x60)
        y1 = y0 + r.choice([0, 1])              # no pairs: runs on
    elif k < 0.3:
        y0 = r.randrange(0x60)
        y1 = y0 + r.choice([2, 3, 4, 5])
    else:
        y0 = r.randrange(0x80)
        y1 = y0 + r.randrange(2, 0xC8)
    screen = r.choice([LOW, LOW + r.randrange(0x8000), TOP - 0x140 * r.randrange(1, 0x60) - r.randrange(0x140)])
    e.w32(0x142944, y0)
    e.w32(0x14294C, y1)
    e.w32(0x143550, screen)
    try:
        e.call(0xCD53C)
        res = 'ok'
    except emu.Fault:
        res = 'fault'
    print('%x %x %x | %s | %08x' % (y0, y1, screen, res, fnv(e.read(LOW, TOP - LOW))))
