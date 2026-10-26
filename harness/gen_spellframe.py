"""The spellbook's whole screen: its frame 4193C drawn for real on a
booted machine (tests/spellframe.rs): gen_spellframe.py FALL.EXE GAME_DIR
[seed] [count].

Each case: the game's fonts (one made current), the saved view random,
the book's picture (SPBK00I0.IMG or SPBK01I0.IMG, [195BE8]), the element
and target pictures (MASK04I0.IMG at the head of [195B58]) and the icons
(ICON00I0.IMG at the head of [195B88]), the player's points, one to
twelve spell objects listed at 190DE4 (records like gen_spellpage's) and
the book's list 1A9AB8 as 42112 sets it up (undrawn, its "cost name"
entries in a block from A00AF) with the first shown and the selection
anywhere. The input browses: the mouse (often on the list, its arrows or
its bar, edges too), the buttons held, the keys up and down, the tick
and the last step's, the editing flag; never enter, a button let go,
escape, bit 0 of [1940D4] (which would choose or leave: the cast and the
close are tests/spellbook.rs's), and [196279] set so the buttons are not
pressed. 417C8 (open) is stubbed to 1; the picture 144FB4, the texts
7CA1F, the font 12DB50, the list 7D53F (8CFE6, 8D497, CE4FA, 8D45A) and
the page 41E7D run for real.

Line: spellframe n seed font book | points max current mode | list
record hex | entries hex | records (hex ; ...) | pokes (size:addr:value) | result |
digests: the screen, DGROUP, the colours, the heap.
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
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 600
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')


def art(name):
    return open(os.path.join(ARENA2, name), 'rb').read()


SCREEN, FONTBASE, SAVED, BOOK, KINDS, SHEET, BLOCK, OBJS = (0x1E00000, 0x1E10000, 0x1E30000, 0x1E40000, 0x1E50000,
                                                            0x1E80000, 0x1E98000, 0x1EA0000)
KINDSN, SHEETN = 0x28000, 0x14000
FONTS = [art('FONT%04d.FNT' % i) for i in range(5)]
BOOKS = [art('SPBK00I0.IMG'), art('SPBK01I0.IMG')]
MASK, ICONS = art('MASK04I0.IMG'), art('ICON00I0.IMG')
NAMES = 0x182686
TYPES = [t for t in range(0x33) if e.u32(NAMES + 4 * t)]
LIST = 0x1A9AB8
PICKLIST_C = 0x176E38
# 42112's set-up of the book's list: x y w h, up, down, bar; colours
GEOMETRY = [0x1b, 0x1e, 0x6f, 0x83, 0x90, 0x1d, 8, 0xf, 0x90, 0x96, 8, 0xf, 0x90, 0x2d, 9, 0x68]
COLOURS = [0x92, 0x92, 0xf4, 0x72]

calls = []
e.record(0x417c8, 'O', calls, regs=('eax',), ret=lambda: 1)
e.fatal_box('E', calls)


def record():
    out = bytearray(fill(r.getrandbits(32), 0x59))
    for i in range(3):
        k = r.random()
        t = 0xff if k < 0.25 else (r.choice(TYPES) if k < 0.95 else r.getrandbits(8))
        s = r.choice([0xff, 0xff, 0, r.randrange(12), r.randrange(12), r.getrandbits(8)])
        out[2 * i], out[2 * i + 1] = t, s
    out[6] = r.choice([r.randrange(5), r.randrange(5), r.getrandbits(8)])
    out[7] = r.choice([r.randrange(5), r.randrange(5), r.getrandbits(8)])
    name = bytes(r.randrange(0x20, 0x7f) for _ in range(r.choice([3, 8, 12, 16, 20, r.randrange(24)])))
    out[0x2f:0x2f + len(name) + 1] = name + b'\0'
    out[0x48] = r.choice([r.randrange(0x40), r.randrange(0x40), r.getrandbits(8)])
    return bytes(out)


def case(n):
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    font = r.choice([4, 4, 4, r.randrange(5)])
    book = r.choice([0, 0, 1])
    e.write(SCREEN, bytes(fill(seed ^ 1, 64000)))
    e.write(SAVED, bytes(fill(seed ^ 2, 64000)))
    e.write(BOOK, BOOKS[book])
    e.write(KINDS, MASK + bytes(fill(seed ^ 3, KINDSN - len(MASK))))
    e.write(SHEET, ICONS + bytes(fill(seed ^ 4, SHEETN - len(ICONS))))
    e.write(BLOCK, bytes(fill(seed ^ 5, 0x200)))
    for i in range(200):
        e.w32(0x142950 + 4 * i, 320 * i)
    e.w32(0x142930, 320)
    for i, v in enumerate((0, 0, 319, 199)):
        e.w32(0x142940 + 4 * i, v)
    e.call(0x12DB00)
    for i in range(5):
        e.write(FONTBASE + i * 0x4000, FONTS[i])
        e.w32(0x12DA54 + 4 * i, FONTBASE + i * 0x4000)
    e.call(0x12DB50, eax=font)
    e.w32(0x143550, SCREEN)
    e.w32(0x1996f8, SAVED)
    e.w32(0x195be8, BOOK)
    e.w32(0x195b58, KINDS)
    e.w32(0x195b88, SHEET)
    e.w32(0x195be0, BLOCK)
    points = r.choice([0, 5, 30, 200, r.randrange(0x10000)])
    mx = r.choice([points, 100, 250, r.randrange(0x10000)])
    e.w16(BLOCK + 0x8d, points)
    e.w16(BLOCK + 0x8f, mx)
    nsp = r.choice([1, 2, 5, 9, 10, 12, r.randrange(1, 13)])
    recs = [record() for _ in range(nsp)]
    for i, rec in enumerate(recs):
        e.write(OBJS + 0x100 * i, bytes([9]) + bytes(0x46) + rec)
        e.w32(0x190de4 + 4 * i, OBJS + 0x100 * i)
    current = r.randrange(nsp)
    mode = r.choice([0, 0, 2])
    e.w16(0x1a9ae1, current)
    e.w8(0x196270, mode)
    # the list as 42112 (8CA9A, then 8CCC8 per spell, 8CC33) leaves it
    lst = bytearray(0x3b)
    lst[1:5] = bytes(COLOURS)
    for i, v in enumerate(GEOMETRY):
        lst[5 + 2 * i:7 + 2 * i] = v.to_bytes(2, 'little')
    fh = e.u16(0x12da44)
    rows = GEOMETRY[3] // (fh + 1)
    thumb = GEOMETRY[15] - 1 if nsp <= rows else (GEOMETRY[15] - 2) * rows // nsp
    first = r.choice([0, 0, 0, r.randrange(nsp), max(nsp - rows, 0)])
    sel = r.choice([current, first, r.randrange(nsp), nsp - 1])
    for at, v in ((0x25, nsp), (0x27, first), (0x29, sel), (0x2b, rows), (0x2d, thumb)):
        lst[at:at + 2] = v.to_bytes(2, 'little')
    items = e.call(0xa00af, eax=0x8980, edx=PICKLIST_C, ebx=0x28)
    lst[0x2f:0x33] = items.to_bytes(4, 'little')
    ents = b''
    for i, rec in enumerate(recs):
        name = rec[0x2f:rec.index(0, 0x2f)]
        text = b'%d %s' % (r.randrange(1000), name)
        ents += i.to_bytes(2, 'little') + i.to_bytes(2, 'little') + text.ljust(0x28, b'\0')
    e.write(items, ents)
    e.write(LIST, bytes(lst))
    e.w32(0x1a9ae7, items)
    pokes = []

    def poke(sz, a, v):
        pokes.append((sz, a, v & {1: 0xff, 2: 0xffff, 4: 0xffffffff}[sz]))
    g = GEOMETRY
    rects = [(g[0], g[1], g[0] + g[2] - 1, g[1] + g[3] - 1)] * 3 + [
        (g[4], g[5], g[4] + g[6], g[5] + g[7]), (g[8], g[9], g[8] + g[10], g[9] + g[11]),
        (g[12], g[13], g[12] + g[14], g[13] + g[15] - 1)]
    x0, y0, x1, y1 = r.choice(rects)
    poke(2, 0x12ac04, r.choice([r.randrange(x0, x1 + 1), x0, x1, x1 + 1, r.randrange(320)]))
    poke(2, 0x12ac06, r.choice([r.randrange(y0, y1 + 1), y0, y1, y1 + 1, r.randrange(200)]))
    poke(1, 0x12ac00, r.choice([0, 1, 1, 1]))
    poke(1, 0x12ac02, 0)
    poke(1, 0x142350, r.choice([0] * 5 + [1]))
    poke(1, 0x142358, r.choice([0] * 5 + [1]))
    poke(1, 0x142324, 0)
    poke(1, 0x142309, 0)
    poke(1, 0x196279, 1)
    tick = r.getrandbits(32)
    poke(4, 0x46c, tick)
    poke(4, 0x1a9ab4, tick - r.choice([0, 3, 4, 100]))
    poke(1, 0x1940d4, r.getrandbits(8) & 0xfe)
    poke(1, 0x1a9af3, r.choice([0, 0, 0, 1]))
    for sz, a, v in pokes:
        {1: e.w8, 2: e.w16, 4: e.w32}[sz](a, v)
    calls.clear()
    try:
        e.call(0x4193c, budget=40_000_000)
        result = 'ok'
    except emu.Fault:
        result = 'fault'
    except emu.Hang:
        result = 'hang'
    assert calls == ['O 0 1'], calls
    dig = [fnv(e.read(SCREEN, 64000)), fnv(e.read(0x170000, 0x40000)), fnv(e.read(0x12b500, 0x10)),
           fnv(e.read(0x1000000, d.arena - 0x1000000))]
    print('spellframe %d %x %x %x | %x %x %x %x | %s | %s | %s | %s | %s | %s' % (
        n, seed, font, book, points, mx, current, mode, bytes(lst).hex(), ents.hex(), ' ; '.join(x.hex() for x in recs),
        ' '.join('%x:%x:%x' % p for p in pokes), result, ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n)
