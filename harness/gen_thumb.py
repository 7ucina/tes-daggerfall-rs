"""The save's thumbnail 7EE38 (src/options.rs `thumbnail`,
tests/thumb.rs): every fourth pixel of every fourth screen row into
[147954] + 5DC0h.

Usage: gen_thumb.py FALL.EXE [seed] [n]

Line: screen dest seed | result | fnv of TOP-40000h..TOP (hex)
- screen: [143550]; dest: [147954]; seed: the pattern's (the region is
  filled with bytes (seed + i * 7) & FFh);
- result: ok, or fault (a read or write past memory)."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
N = int(sys.argv[3]) if len(sys.argv) > 3 else 600
TOP = emu.MEM_TOP
LOW = TOP - 0x40000


def fnv(b):
    h = 0x811C9DC5
    for x in b:
        h = ((h ^ x) * 0x01000193) & 0xFFFFFFFF
    return h


for n in range(N):
    leakcheck.case(e)
    seed = r.getrandbits(8)
    e.write(LOW, bytes((seed + i * 7) & 0xFF for i in range(TOP - LOW)))
    k = r.random()
    if k < 0.6:
        screen = LOW + r.randrange(0x10000)
        dest = LOW + 0x10000 + r.randrange(0x10000) - 0x5DC0
    elif k < 0.8:
        # the screen's last rows past the top
        screen = TOP - 0xFA00 + r.randrange(0x100, 0x2000)
        dest = LOW + r.randrange(0x8000)
    else:
        # the thumbnail's end past the top
        screen = LOW + r.randrange(0x10000)
        dest = TOP - 0x5DC0 - r.randrange(1, 4000)
    e.w32(0x143550, screen)
    e.w32(0x147954, dest & 0xFFFFFFFF)
    try:
        e.call(0x7EE38)
        res = 'ok'
    except emu.Fault:
        res = 'fault'
    print('%x %x %x | %s | %08x' % (screen, dest & 0xFFFFFFFF, seed, res, fnv(e.read(LOW, TOP - LOW))))
