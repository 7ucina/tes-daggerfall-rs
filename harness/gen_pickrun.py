"""The pick list run 7D53F, its input 8CFE6, its drawing 8D497 and the
line CE4FA on a booted machine (src/picklist.rs, src/screen.rs,
tests/pickrun.rs): gen_pickrun.py FALL.EXE GAME_DIR [seed] [count].

Each case: the game's fonts (one made current), the screen random, and a
list record at LIST - the spellbook's geometry and colours most of the
time, now and then others - with its entries (and, drawn, its two
pictures) in blocks from the game's allocator (A00AF, so the run's free
8CF0E releases them): values with bits 0 and 7 now and then, texts up to
the entry's 28h bytes. Then the input pokes:
the buttons held and let go, the mouse (often on one of the list's
rectangles or their edges), the keys up, down, enter and escape, the BIOS
tick and the last step's, [1940D4], [1A9AF3]. The routine runs for real
with its callees; a line case calls CE4FA with ends around the screen.
160 aimed cases follow (their own stream): the bar at x 0 or y 0, or low
enough that the thumb's top passes 7FFFh; as many entries as rows with the
list scrolled and the mouse on the bar; an arrow key with the selection
at the edge of the rows shown.

Line: pickrun n op seed font drawn | list record hex | entries hex |
pokes (size:addr:value) | result eax | digests: the screen, DGROUP, the
colours, the heap, the list record, CE4FA's variables.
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
count = int(sys.argv[4]) if len(sys.argv) > 4 else 1200
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')

SCREEN, FONTBASE, LIST = 0x1E00000, 0x1E10000, 0x1E30000
FONTS = [open(os.path.join(ARENA2, 'FONT%04d.FNT' % i), 'rb').read() for i in range(5)]
PICKLIST_C = 0x176E38
# the spellbook's list (42112's 8CA9A): x y w h, up, down, bar; colours
BOOK = [0x1b, 0x1e, 0x6f, 0x83, 0x90, 0x1d, 8, 0xf, 0x90, 0x96, 8, 0xf, 0x90, 0x2d, 9, 0x68]
COLOURS = [0x92, 0x92, 0xf4, 0x72]


def screen_setup(font):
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


def geometry():
    g = list(BOOK)
    k = r.random()
    if k < 0.2:
        # moved and resized a little
        g = [max(0, v + r.randrange(-6, 7)) for v in g]
    elif k < 0.3:
        g = [r.randrange(0, 300), r.randrange(0, 180), r.randrange(1, 120), r.randrange(1, 150)]
        for _ in range(3):
            g += [r.randrange(0, 300), r.randrange(0, 180), r.randrange(0, 20), r.randrange(0, 60)]
        g[15] = r.randrange(2, 120)
    return g


def text():
    n = r.choice([0, 3, 8, 12, 20, 30, 39, 39, r.randrange(40)])
    # always ended inside the entry: 8D497 copies it to a 50h-byte stack
    # buffer, and one run into the next entry's could run past it over
    # 8D497's own locals (not modelled)
    s = bytes(r.randrange(0x20, 0x80) for _ in range(n))
    return s + b'\0' + bytes(fill(r.getrandbits(32), 39 - n))


def case(n, aim=False):
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    op = r.choice(['run'] * 10 + ['draw'] * 3 + ['input'] * 3 + ['line'] * 4)
    if aim:
        op = r.choice(['run', 'draw'])
    font = r.choice([4, 4, 4, r.randrange(5)])
    e.write(SCREEN, bytes(fill(seed ^ 1, 64000)))
    screen_setup(font)
    pokes = []

    def poke(sz, a, v):
        pokes.append((sz, a, v & {1: 0xff, 2: 0xffff, 4: 0xffffffff}[sz]))
    rec = bytearray(0x3b)
    entries = b''
    drawn = 0
    if op == 'line':
        def end():
            return [r.choice([r.randrange(320), r.randrange(320), 0, 319, r.randrange(-3, 330)]) & 0xffffffff,
                    r.choice([r.randrange(200), r.randrange(200), 0, 199, r.randrange(-2, 202)]) & 0xffffffff]
        a, b = end(), end()
        k = r.random()
        if k < 0.2:
            b[0] = a[0]
        elif k < 0.4:
            b[1] = a[1]
        elif k < 0.5:
            b = list(a)
        elif k < 0.6:
            # 45 degrees: the shallow loop, not the steep one
            t = r.randrange(-40, 41)
            b = [(a[0] + t) & 0xffffffff, (a[1] + r.choice([t, -t])) & 0xffffffff]
        poke(1, 0x12b508, r.getrandbits(8))
        ends = a + b
        # the record digested is cleared (an earlier case's otherwise)
        e.write(LIST, bytes(rec))
    else:
        g = geometry()
        full = False
        arrow = None
        if aim:
            # the bar at x 0 (no thumb filled) or y 0; or so low its thumb's
            # top passes 7FFFh (a word: it wraps to the top of the table);
            # or exactly as many entries as rows, scrolled, the mouse on
            # the bar (a drag does nothing then); or an arrow key with the
            # selection at the edge of the rows shown
            k = r.random()
            if k < 0.3:
                g[12] = 0
            elif k < 0.55:
                g[13] = 0
            elif k < 0.75:
                g[13] = r.choice([0x7ff0, 0x7ffe, 0x7fff, 0x7f80])
            elif k < 0.85:
                full = True
                g = list(BOOK)
            else:
                # an arrow key at the edge of the rows shown
                arrow = r.choice(['up', 'down'])
                g = list(BOOK)
        cols = COLOURS if r.random() < 0.7 else [r.getrandbits(8) for _ in range(4)]
        drawn = r.choice([0, 0, 0, 1])
        cnt = r.choice([0, 1, 2, 5, 8, 9, 10, 15, 30, r.randrange(60)])
        rec[0] = drawn
        rec[1:5] = bytes(cols)
        for i, v in enumerate(g):
            rec[5 + 2 * i:7 + 2 * i] = (v & 0xffff).to_bytes(2, 'little')
        fh = e.u16(0x12da44)
        rows = (g[3] // (fh + 1)) & 0xffff if fh != 0xffff else 0
        if r.random() < 0.1:
            rows = r.randrange(0, 20)
        thumb = (g[15] - 1) if cnt <= rows else ((g[15] - 2) * rows // cnt)
        if r.random() < 0.1:
            thumb = r.randrange(0, 0x70)
        if full:
            cnt = rows = g[3] // (fh + 1)
            thumb = g[15] - 1
        first = r.choice([0, 0, r.randrange(cnt + 1), max(cnt - rows, 0), r.randrange(cnt + 3)])
        if full:
            first = r.randrange(1, cnt + 1)
        if arrow:
            cnt = rows + r.randrange(1, 6)
            thumb = (g[15] - 2) * rows // cnt
            if arrow == 'down':
                first = r.randrange(0, cnt - rows)
                sel = first + rows - 1
            else:
                first = r.randrange(1, cnt - rows + 1)
                sel = first + r.choice([0, 1, 1])
        if not arrow:
            sel = r.choice([first, r.randrange(cnt + 1), r.randrange(cnt + 3), cnt - 1, 0]) & 0xffff
        for at, v in ((0x25, cnt), (0x27, first), (0x29, sel), (0x2b, rows), (0x2d, thumb)):
            rec[at:at + 2] = (v & 0xffff).to_bytes(2, 'little')
        items = e.call(0xa00af, eax=0x8980, edx=PICKLIST_C, ebx=0x28)
        rec[0x2f:0x33] = items.to_bytes(4, 'little')
        out = b''
        for _ in range(cnt):
            value = r.choice([0, 0, 1, 0x80, 0x81, r.getrandbits(16)])
            order = r.choice([r.randrange(cnt), r.getrandbits(16), 0xffff])
            out += value.to_bytes(2, 'little') + order.to_bytes(2, 'little') + text()
        entries = out
        e.write(items, entries)
        if drawn:
            p = e.call(0xa00af, eax=g[2] * g[3], edx=PICKLIST_C, ebx=0x2c)
            e.write(p, bytes(fill(seed ^ 2, g[2] * g[3])))
            rec[0x33:0x37] = p.to_bytes(4, 'little')
            p = e.call(0xa00af, eax=g[14] * g[15], edx=PICKLIST_C, ebx=0x2d)
            e.write(p, bytes(fill(seed ^ 3, g[14] * g[15])))
            rec[0x37:0x3b] = p.to_bytes(4, 'little')
        e.write(LIST, bytes(rec))
        # the input: the mouse on a rectangle (edges too) or anywhere
        rects = [(g[0], g[1], g[0] + g[2] - 1, g[1] + g[3] - 1), (g[4], g[5], g[4] + g[6], g[5] + g[7]),
                 (g[8], g[9], g[8] + g[10], g[9] + g[11]), (g[12], g[13], g[12] + g[14], g[13] + g[15] - 1)]
        x0, y0, x1, y1 = rects[3] if full else r.choice(rects)
        mx = r.choice([r.randrange(min(x0, x1), max(x0, x1) + 1), x0, x1, x1 + 1, r.randrange(320)])
        my = r.choice([r.randrange(min(y0, y1), max(y0, y1) + 1), y0, y1, y1 + 1, r.randrange(200)])
        if arrow:
            mx, my = 0, 0
        poke(2, 0x12ac04, mx)
        poke(2, 0x12ac06, my)
        poke(1, 0x12ac00, r.choice([0, 1, 1, 1, 2, 3]))
        poke(1, 0x12ac02, r.choice([0, 0, 1]))
        for a in (0x142350, 0x142358, 0x142324):
            poke(1, a, 0 if full or arrow else r.choice([0] * 6 + [1]))
        if arrow:
            poke(1, 0x142350 if arrow == 'up' else 0x142358, 1)
        poke(1, 0x142309, r.choice([0] * 6 + [1]))
        tick = r.getrandbits(32)
        poke(4, 0x46c, tick)
        poke(4, 0x1a9ab4, tick - (100 if arrow else r.choice([0, 1, 3, 4, 5, 100, -1])))
        poke(1, 0x1940d4, r.getrandbits(8) & (0xfe if arrow else 0xff))
        poke(1, 0x1a9af3, r.choice([0, 0, 0, 1]))
        poke(1, 0x12b508, r.getrandbits(8))
        ends = []
    for sz, a, v in pokes:
        {1: e.w8, 2: e.w16, 4: e.w32}[sz](a, v)
    try:
        if op == 'line':
            eax = e.call(0xce4fa, eax=ends[0], edx=ends[1], ebx=ends[2], ecx=ends[3])
        elif op == 'run':
            eax = e.call(0x7d53f, eax=LIST)
        elif op == 'draw':
            eax = e.call(0x8d497, eax=LIST)
        else:
            eax = e.call(0x8cfe6, eax=LIST)
        result = 'ok'
    except emu.Fault:
        result, eax = 'fault', 0
    except emu.Hang:
        result, eax = 'hang', 0
    if op in ('line', 'draw'):
        eax = 0
    dig = [fnv(e.read(SCREEN, 64000)), fnv(e.read(0x170000, 0x40000)), fnv(e.read(0x12b500, 0x10)),
           fnv(e.read(0x1000000, d.arena - 0x1000000)), fnv(e.read(LIST, 0x3b)), fnv(e.read(0xcde33, 0x1c))]
    print('pickrun %d %s %x %x %x | %s | %s | %s | %s %x | %s' % (
        n, op, seed, font, drawn, bytes(rec).hex() if op != 'line' else ' '.join('%x' % v for v in ends),
        entries.hex() or '-', ' '.join('%x:%x:%x' % p for p in pokes), result, eax & 0xffffffff,
        ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n)
# aimed, after the random cases (their own stream)
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for n in range(count, count + 160):
    case(n, True)
