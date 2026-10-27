"""The frame's text panel 7CD98 on a booted machine (src/panel.rs,
tests/panel.rs): gen_panel.py FALL.EXE GAME_DIR [seed] [count].

Every case: the game's fonts (a random one current), the screen random
(and the 64K before it, where a panel wider than the screen reaches),
the clip rectangle the whole screen, the row table 140h apart, a random
shade table at [136915] (its address not always 100h-aligned: CD0F1
keeps the table's high bytes and puts the pixel in the low one), the
colour [12B508] random; then the panel's text [1A59E8] (0 now and then):
lines of words, carriage-return separated (some empty, some wider than
the screen, some with bytes past 7Fh or line feeds), up to 22 lines (past
19 the box starts above the row table's first entry); the shown state
[196272] and the one before [196275], the mouse [12AC00] and [196279];
every fifth case then shows the text through 7CD64 (`show:TEXT`).
Aimed cases at the end (their own stream): the text or the shade table
at the top of memory.

Line: panel n seed | writes (a:size:v; bytes:at:hex) | result | digests:
the screen and the 64K before it, DGROUP, the colours, the font's state,
the heap.
"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
SEED = int(sys.argv[3]) if len(sys.argv) > 3 else 1
r = random.Random(SEED)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 600
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')

BEFORE, SCREEN, SHADES, FONTBASE, TEXTS = 0x1DF0000, 0x1E00000, 0x1E20000, 0x1E50000, 0x1E60000
FONTS = [open(os.path.join(ARENA2, 'FONT%04d.FNT' % i), 'rb').read() for i in range(5)]
LETTERS = b'abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789.,!?\'-'


def near_top():
    return 0x2000000 - r.choice([1, 2, 4, 6, 0x10, 0x40, 0x9f, 0x100])


def words(n):
    out = b''
    for _ in range(n):
        k = r.choice([1, 2, 3, 5, 8, 12])
        out += bytes(r.choice(LETTERS) for _ in range(k))
        out += r.choice([b' ', b' ', b' ', b'  ', b'\x0a', bytes([r.randrange(0x80, 0x100)])])
    return out.rstrip(b' ')


def text():
    n = r.choice([1, 1, 2, 3, 4, 5, 6, 8, 12, 19, 20, 22])
    lines = []
    for _ in range(n):
        lines.append(b'' if r.random() < 0.1 else words(r.choice([1, 2, 3, 5, 8, 20, 40])))
    return b'\x0d'.join(lines) + b'\0'


def case(n, aim=False):
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    e.write(BEFORE, bytes(fill(seed ^ 1, 0x10000)))
    e.write(SCREEN, bytes(fill(seed ^ 2, 0x10000)))
    e.write(SHADES, bytes(fill(seed ^ 3, 0x1800)))
    e.write(TEXTS, bytes(0x4000))
    e.write(0x1FFE000, bytes(0x2000))
    for i in range(200):
        e.w32(0x142950 + 4 * i, 320 * i)
    e.w32(0x142930, 320)
    for i, v in enumerate((0, 0, 319, 199)):
        e.w32(0x142940 + 4 * i, v)
    e.call(0x12DB00)
    for i in range(5):
        e.write(FONTBASE + i * 0x4000, FONTS[i])
        e.w32(0x12DA54 + 4 * i, FONTBASE + i * 0x4000)
    font = r.randrange(5)
    e.call(0x12DB50, eax=font)
    e.w32(0x143550, SCREEN)
    writes = ['font:%d' % font]

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    def raw(a, b):
        writes.append('bytes:%x:%s' % (a, b.hex()))
        e.write(a, b)

    w(0x12b508, 1, r.getrandbits(8))
    w(0x136915, 4, SHADES + r.choice([0, 0, 0x40, 0xff, 0x101]) if not (aim and r.random() < 0.4)
      else near_top() - 0x1400)
    t = text()
    if aim and r.random() < 0.6:
        at = 0x2000000 - r.choice([1, 2, 5, 9, 0x20, 0x40])
        raw(at, t[:0x2000000 - at].replace(b'\0', b'a'))
    else:
        at = TEXTS + r.choice([0, 1, 0x100])
        raw(at, t)
    w(0x1a59e8, 4, at if r.random() < 0.9 or aim else 0)
    w(0x196272, 1, r.choice([0, 1, 1, 2]))
    w(0x196275, 1, r.getrandbits(8))
    w(0x12ac00, 1, r.choice([0, 0, 1, 2, 3]))
    w(0x196279, 1, r.choice([0, 1, 1, 2, 3]))
    if n % 5 == 4:
        # every fifth case shows its text through 7CD64 (nothing in the
        # game calls it): the shown state kept, then 2, the text set
        writes.append('show:%x' % at)
        e.call(0x7cd64, budget=10_000, eax=at)
    try:
        e.call(0x7cd98, budget=50_000_000)
        result = 'ok'
    except emu.Fault:
        result = 'fault'
    dig = [fnv(e.read(BEFORE, 0x20000)), fnv(e.read(0x170000, 0x40000)), fnv(e.read(0x12b500, 0x10)),
           fnv(e.read(0x12da00, 0x100)), fnv(e.read(0x1000000, d.arena - 0x1000000))]
    print('panel %d %x | %s | %s | %s' % (
        n, seed, ' '.join(writes), result, ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n)
r = random.Random(SEED * 1000 + 1)
for n in range(count, count + 120):
    case(n, True)
