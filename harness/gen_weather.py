"""XnGine's snow C9A89 and rain C9CB9 (src/weather.rs, tests/weather.rs):
the window, the row table, the flakes (scattered by XnGine's own C9BF7,
xninit::stars on the port's side), the pace, speeds, drift, seed and the
streak's column set, then a frame of snow or of rain on a filled screen.

Usage: gen_weather.py FALL.EXE [seed] [n]

Lines:
  snow|rain | pokes | result | screen flakes code
- pokes: `addr:size:value` (hex) written in order after the reset, the
  window and the row table: those after a `/` follow C9BF7's scatter.
- result: ok, fault or hang (a flake going round for ever: the port's
  bound).
- screen: FNV-1a of SCR..SCR+10200h; flakes: of the 100 flakes, the pace,
  the seed (`x` for a hang: where the budget ran out isn't the port's
  bound); code: of C9A89..C9EB0 (a `ret` left patched in the streak's
  loop shows).

Each case starts from leakcheck.fresh (common::fresh_case): every page an
earlier case changed put back, the code's patches with it; the screen is
written with fill(1) and the row table with y * 140h (rows 0..1FFh)."""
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
SCR = 0x300000
SCR_BYTES = bytes(fill(1, 0x10200))
ROWS = 0x142950
ROW_BYTES = b''.join((y * 0x140).to_bytes(4, 'little') for y in range(0x200))
LEFT, WTOP, RIGHT, BOTTOM = 0x142940, 0x142944, 0x142948, 0x14294C
FLAKES, PACE, SEED, STREAK = 0xC7B8B, 0xC5400, 0x153800, 0xC7DF1
SPEEDS = (0xC7DE3, 0xC7DE7, 0xC7DEB)
DRIFT = 0xC7DEF


def window(p):
    """The view's window: mostly the game's (0..140h by 0..C8h), edges and
    oddities now and then."""
    k = r.random()
    if k < 0.6:
        left = r.choice([0, r.randrange(0, 0x40)])
        right = r.choice([0x140, r.randrange(left + 0x10, 0x141)])
        top = r.choice([0, r.randrange(0, 0x40)])
        bottom = r.choice([0xC7, 0xC8, 0x9E, r.randrange(top + 0x20, 0xC9)])
    elif k < 0.86:
        # aimed: short but wide (a flake started over until a draw passes),
        # the window's left past 7FFFh or negative, a bottom below 4 or of
        # the sign bit, a top past FFFFh (its word and dword differ: a
        # streak cut by more than its height)
        t, l = r.randrange(0, 0xA0), 0x7FF0 + r.randrange(0, 0x20)
        left, right, top, bottom = r.choice([
            (0, 0x140, t, t + r.choice([5, 6, 7, 8])),
            (0xFFFFFFF0 + r.randrange(0, 0x10), r.randrange(0x40, 0x140), 0, 0xC8),
            (0, 0x140, 0, r.randrange(0, 4)),
            (l, l + 0x40, 0, 0xC8),
            (0, 0x140, 0, 0x800000C8),
            (0, 0x140, 0x10000 + (t & 0x3F), 0x100C8)])
        if (right - left) & 0xFFFF == 0:
            right += 1
    elif k < 0.9:
        # narrow or flat: flakes started over and wrapped near the edges
        left = r.randrange(0, 0x120)
        right = left + r.choice([1, 2, 8, 9, 0x10, 0x11])
        top = r.randrange(0, 0xA0)
        bottom = top + r.choice([0, 3, 4, 5, 0xB, 0xC, 0x1E, 0x1F, 0x20, 0x40])
    else:
        left, right = sorted((r.randrange(0, 0x141), r.randrange(0, 0x141)))
        top, bottom = sorted((r.randrange(0, 0x100), r.randrange(0, 0x1C0)))
    # no window of no width, or of a height C9BF7 or the rain divides by 0:
    # the game's handler resumes those divides on the ICEBP their prefix
    # leaves (the port's urem0 doesn't model that)
    if (right - left) & 0xFFFF == 0 or (bottom - top - 0x14) & 0xFFFF == 0 or (bottom - top + 0x28) & 0xFFFF == 0:
        return window(p)
    for a, v in ((LEFT, left), (WTOP, top), (RIGHT, right), (BOTTOM, bottom)):
        p.append((a, 4, v))


def after(p, snow):
    """Pokes after the scatter: the pace, speeds, drift, seed, flakes moved,
    the streak's column, the screen moved."""
    p.append((PACE, 4, r.choice([0, 1, 2, r.randrange(0, 0x10), r.randrange(0, 0x10), r.randrange(0, 0x40)])
              if r.random() < 0.95 else r.choice([r.randrange(0, 0x400), r.getrandbits(32)])))
    big = r.choice([r.randrange(0, 0x400), r.randrange(0, 0x80), 0x40])
    for a, v in zip(SPEEDS, (big >> 2, big - (big >> 2), big)):
        p.append((a, 4, v if r.random() < 0.85 else r.getrandbits(32)))
    p.append((DRIFT, 2, r.choice([0, 1, r.randrange(0, 0x40), r.randrange(0, 0x10000)])))
    p.append((SEED, 4, r.choice([r.randrange(0, 0x1003), r.getrandbits(32), 0, 1])))
    if snow:
        for _ in range(r.choice([0, 0, 1, 3, 10])):
            i = r.randrange(100)
            p.append((FLAKES + 6 * i + r.choice([0, 2, 4]), 2, r.getrandbits(16)))
        if r.random() < 0.1:   # a flake of no direction
            p.append((FLAKES + 6 * r.randrange(100) + 4, 2, 0))
    else:
        for i in range(0, 0x20, 4):
            p.append((STREAK + i, 4, r.getrandbits(32)))
    if r.random() < 0.05:
        p.append((0x143550, 4, TOP - r.randrange(0, 0x10200)))
    else:
        p.append((0x143550, 4, SCR + r.choice([0, 0, r.randrange(0, 0x200)])))
    if r.random() < 0.04:   # a row moved off the screen
        p.append((ROWS + 4 * r.randrange(0, 0xC8), 4, r.getrandbits(32)))


def poke(p):
    for a, size, v in p:
        e.write(a, (v & ((1 << 8 * size) - 1)).to_bytes(size, 'little')[:max(0, min(size, TOP - a))])


for n in range(N):
    leakcheck.fresh(e)
    e.write(SCR, SCR_BYTES)
    e.write(ROWS, ROW_BYTES)
    snow = n % 2 == 0
    p = []
    window(p)
    p.append((SEED, 4, r.randrange(0, 0x1003)))
    poke(p)
    q = []
    try:
        e.call(0xC9BF7)
        after(q, snow)
        poke(q)
        e.call(0xC9A89 if snow else 0xC9CB9, budget=20_000_000)
        res = 'ok'
    except emu.Hang:
        res = 'hang'
    except emu.Fault:
        res = 'fault'
    print('%s | %s | %s | %08x %s %08x' % (
        'snow' if snow else 'rain',
        ','.join('%x:%x:%x' % (a, s, v & ((1 << 8 * s) - 1)) for a, s, v in p)
        + '/' + ','.join('%x:%x:%x' % (a, s, v & ((1 << 8 * s) - 1)) for a, s, v in q),
        res, fnv(e.read(SCR, 0x10200)),
        # a hang's flakes and seed are wherever the budget ran out: not compared
        'x' if res == 'hang' else '%08x' % fnv(e.read(FLAKES, 600) + e.read(PACE, 4) + e.read(SEED, 4)),
        fnv(e.read(0xC9A89, 0xC9EB0 - 0xC9A89))), flush=True)
