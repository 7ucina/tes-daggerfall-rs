"""The message lines on a booted machine (src/msgline.rs,
tests/msgline.rs): 7CBA1 (a line into the first free slot) and 7CC66 (the
slots drawn, the ones whose time is up emptied):
gen_msgline.py FALL.EXE GAME_DIR [seed] [count].

Every case: the game's fonts (a random one current; with font 4 not
loaded the original hangs in 12DB50, so it always is), the screen random, the clip rectangle the whole screen, the row
table 140h apart; then the sixteen slots - each time 0 (free), about the
BIOS clock [46C] (before, at, after it) or random, each pointer into the
slots' text or the case's own texts, the slots' text random words (some
past 50h bytes, running into the next slot; plain letters, the glyphs
being gen_glyphs.py's) -, the extra line [195C3C]
and its time [195BD8], [1940DA] (bit 0: the times aren't checked) and
the clock. Then 7CBA1 with a text (some longer than a slot, some empty)
or 7CC66. Aimed cases at the end (their own stream): every slot taken,
times exactly at the clock, a text at the top of memory.

Line: msgline n seed | op | writes (a:size:v; bytes:at:hex) | result
(ok, fault or bound) eax | digests: the screen, DGROUP, the colours, the font's state, the
heap.
"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import bound  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
# the glyph loop's 20001st row of a call stops both sides (screen::ROW_LIMIT)
bound.count(e, 0x12DCF8, 20_000, reset_at=0x12DC44)
SEED = int(sys.argv[3]) if len(sys.argv) > 3 else 1
r = random.Random(SEED)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 600
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')

SCREEN, FONTBASE, TEXTS = 0x1E00000, 0x1E50000, 0x1E60000
SLOT_TEXT, TIMES, LINES = 0x1A5428, 0x195B98, 0x195BFC
FONTS = [open(os.path.join(ARENA2, 'FONT%04d.FNT' % i), 'rb').read() for i in range(5)]
LETTERS = b'abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789.,!?\'-'


def words(n):
    out = b''
    for _ in range(n):
        out += bytes(r.choice(LETTERS) for _ in range(r.choice([1, 2, 3, 5, 8, 12])))
        out += b' '
    return out.rstrip(b' ')


def text():
    return (b'' if r.random() < 0.05 else words(r.choice([1, 2, 3, 5, 8, 14]))) + b'\0'


def case(n, aim=False):
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    e.write(SCREEN, bytes(fill(seed ^ 2, 0x10000)))
    e.write(TEXTS, bytes(0x4000))
    e.write(0x1FFE000, bytes(0x2000))
    for i in range(200):
        e.w32(0x142950 + 4 * i, 320 * i)
    e.w32(0x142930, 320)
    for i, v in enumerate((0, 0, 319, 199)):
        e.w32(0x142940 + 4 * i, v)
    e.call(0x12DB00)
    loaded = list(range(5))
    for i in loaded:
        e.write(FONTBASE + i * 0x4000, FONTS[i])
        e.w32(0x12DA54 + 4 * i, FONTBASE + i * 0x4000)
    font = r.choice(loaded)
    e.call(0x12DB50, eax=font)
    e.w32(0x143550, SCREEN)
    writes = ['font:%d' % font] + ['nofont:%d' % i for i in range(5) if i not in loaded]

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    def raw(a, b):
        writes.append('bytes:%x:%s' % (a, b.hex()))
        e.write(a, b)

    clock = r.choice([0, 1, 0x24, 0x1000, r.getrandbits(32), 0xFFFFFFF0])
    w(0x46c, 4, clock)
    w(0x1940da, 1, r.choice([0, 0, 0, 1, r.getrandbits(8)]))
    full = aim and r.random() < 0.4
    texts = TEXTS
    for i in range(16):
        k = r.random()
        if full or k < 0.5:
            t = r.choice([clock - 1, clock, clock + 1, clock + 0x24, r.getrandbits(32), 1, 0xFFFFFFFF])
            if aim and r.random() < 0.5:
                t = clock
            t &= 0xFFFFFFFF
            if t == 0:
                t = 1
        else:
            t = 0
        w(TIMES + 4 * i, 4, t)
        if r.random() < 0.7:
            body = text()
            raw(SLOT_TEXT + 0x50 * i, body)
            p = SLOT_TEXT + 0x50 * i
        else:
            body = text()
            raw(texts, body)
            p = texts
            texts += len(body) + r.choice([0, 1, 3])
        w(LINES + 4 * i, 4, p)
    extra = text()
    raw(texts, extra)
    w(0x195c3c, 4, texts)
    texts += len(extra) + 1
    w(0x195bd8, 4, r.choice([0, 0, clock, clock + 1, (clock - 1) & 0xFFFFFFFF, r.getrandbits(32)]))
    op = r.choice(['line', 'line', 'draw', 'draw', 'draw'])
    if op == 'line':
        t = text() if r.random() < 0.8 else words(30) + b'\0'
        if aim and r.random() < 0.3:
            at = 0x2000000 - len(t)
        else:
            at = texts
        raw(at, t)
        args = dict(eax=at)
        addr = 0x7cba1
    else:
        args = {}
        addr = 0x7cc66
    try:
        eax = e.call(addr, budget=100_000_000, **args)
        result = 'ok %x' % (eax if op == 'line' else 0)
    except emu.Fault:
        result = 'fault 0'
    except emu.Bound:
        result = 'bound 0'
    dig = [fnv(e.read(SCREEN, 0x10000)), fnv(e.read(0x170000, 0x40000)), fnv(e.read(0x12b500, 0x10)),
           fnv(e.read(0x12da00, 0x100)), fnv(e.read(0x1000000, d.arena - 0x1000000))]
    print('msgline %d %x | %s | %s | %s | %s' % (
        n, seed, op, ' '.join(writes), result, ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n)
r = random.Random(SEED * 1000 + 1)
for n in range(count, count + 120):
    case(n, True)
