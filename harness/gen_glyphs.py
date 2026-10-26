"""XnGine's text (src/screen.rs; tests/glyphs.rs): the string 12DBCC with
its glyph 12DC44 (self-patching: the shift count and the row step are
written into its own code), the character 12DBA0, the font select 12DB50,
and the game's wrappers 5A54A (text), 5A577 (shadowed), 5A5D2 (centred)
and 7CA1F (shadowed in two colours, put back after) - on the five real
fonts (FONT0000..0004.FNT, loaded on both sides where XnGine's loader
would put them) and a synthetic font 5 (random widths, among them over 16,
256 and 0, and offsets anywhere in the file), on a screen of its own with
clip rectangles cutting through glyphs on every side.

Strings: printable characters, spaces, carriage returns and line feeds,
bytes 80h up and other controls (all left out, a signed compare), long.

After the random cases, aim block 1 (its own stream, 60 cases): a glyph
exactly at the clip's right edge, and an empty-width clip rectangle a
glyph starts left of. Each case starts from the glyph routine's own code
bytes (its shift byte and row step).

A height-0 glyph's rows run on until a write or read faults: both sides stop
at the 20001st row of a call (a bound line, compared like a fault line).

Line: op seed x y c fg bg font string(hex, with its 0) | x0 y0 x1 y1 pitch screen spacing gap | result |
digests (the screen region, the font and text globals 12DA38..12DA78,
the glyph's code bytes 12DD00..12DD14, the colours 12B504..12B509).
op: text char shadow centre colours."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bound  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

e = emu.Emu(sys.argv[1])
game = sys.argv[2]
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 3000

ROWS, PITCH, CLIP, SCREENP = 0x142950, 0x142930, 0x142940, 0x143550
FONTS, FONTBASE, FONTSTEP = 0x12DA54, 0x1C00000, 0x4000
STR = 0x1D00000
SCR = 0x1E00000
MARGIN = 0x800
OPS = ['text', 'char', 'shadow', 'centre', 'colours']
# a font of height 0 draws 2^32 rows: both sides stop at the 20001st row
# of a call (src/screen.rs ROW_LIMIT)
bound.count(e, 0x12DCF8, 20_000, reset_at=0x12DC44)
FONT_FILES = [open(os.path.join(game, 'ARENA2', 'FONT%04d.FNT' % i), 'rb').read() for i in range(5)]


W = [0, 1, 5, 8, 15, 16, 17, 31, 32, 33, 255, 256, 300, 3, 9, 12]


def synthetic(seed):
    """Font 5 (tests/glyphs.rs `synthetic`): the case's bytes with the
    space and height words and every entry's offset and width redrawn from
    fill(seed ^ 777h)."""
    b = bytearray(fill(seed, FONTSTEP))
    f = fill(seed ^ 0x777, 4 + 4 * 0x5f)
    b[0:2] = [0, 3, 5, 0xffff][f[0] % 4].to_bytes(2, 'little')
    b[2:4] = [0, 1, 7, 14, 17, 40][f[1] % 6].to_bytes(2, 'little')
    for c in range(0x5f):
        q = f[4 + 4 * c:8 + 4 * c]
        off = [0x200, 0x400, (q[1] | q[2] << 8) % (FONTSTEP - 0x100)][q[0] % 3]
        w = W[q[3] % len(W)]
        b[4 + 4 * c:8 + 4 * c] = off.to_bytes(2, 'little') + w.to_bytes(2, 'little')
    return bytes(b)


def string(g):
    n = g.choice([0, 1, 3, g.randrange(1, 20), g.randrange(1, 80)])
    out = []
    for _ in range(n):
        k = g.random()
        if k < 0.7:
            out.append(g.randrange(0x21, 0x80))
        elif k < 0.82:
            out.append(0x20)
        elif k < 0.88:
            out.append(g.choice([0xd, 0xa]))
        else:
            out.append(g.choice([0x80, 0x81, 0xa0, 0xa1, 0xff, 0x1, 0x9, 0x1f]))
    return bytes(out) + b'\0'


# 12DC44's shift byte and row step live in its code: each case starts
# from the image's (tests/glyphs.rs does the same)
GLYPH_CODE = e.read(0x12DD00, 0x14)


def case(n, r, aim):
    leakcheck.case(e)
    e.write(0x12DD00, GLYPH_CODE)
    e.uc.ctl_flush_tb()
    op = OPS[n % len(OPS)] if n < 50 else r.choice(OPS)
    seed = r.getrandbits(32)
    g = random.Random(seed)
    font = r.choice([0, 1, 2, 3, 4, 4, 2, 5])
    pitch = r.choice([320, 320, 320, 336])
    k = r.random()
    if k < 0.5:
        x0, y0, x1, y1 = 0, 0, 320, 200
    else:
        x0, y0 = r.randrange(-20, 200), r.randrange(-20, 150)
        x1, y1 = x0 + r.randrange(0, 200), y0 + r.randrange(0, 60)
        x1, y1 = min(x1, 320), min(y1, 200)
    x = r.choice([x0, x0 - 1, x0 - 3, x0 - 8, x1 - 2, x1 - 9, r.randrange(-40, 340), r.randrange(-0x8000, 0x8000)])
    y = r.choice([y0, y0 - 1, y0 - 5, y1 - 3, y1 - 12, r.randrange(-30, 210)])
    spacing = r.choice([1, 1, 1, 0, 2, 0xffffffff])
    gap = r.choice([1, 1, 2, 0])
    fg, bg = r.getrandbits(8), r.getrandbits(8)
    c = r.choice([0x20, 0x21, 0x41, 0x7f, 0x80, 0x10, r.randrange(0x21, 0x80), r.getrandbits(32)])
    s = string(g)
    if aim == 1:
        # a glyph exactly at the clip's right edge, the first drawn (it
        # returns before writing the shift byte); and an empty-width clip
        # rectangle a glyph starts left of (the right clip leaves 0)
        op = r.choice(['char', 'text'])
        font = r.choice([0, 2, 4])
        x0, y0, x1, y1 = r.randrange(0, 200), 0, 0, 200
        x1 = x0 + r.choice([0, 0, r.randrange(1, 40)])
        x = r.choice([x1, x1, x0 - r.randrange(1, 6)])
        y = r.randrange(0, 180)
        c = r.randrange(0x21, 0x7f)
        s = bytes([c]) + b'\0'
    region = pitch * 200 + 2 * MARGIN
    # memory: screen, rows, clip, fonts, string, colours
    e.write(SCR - MARGIN, bytes(fill(seed ^ 0x1234, region)))
    for i in range(200):
        e.w32(ROWS + 4 * i, pitch * i)
    for i, v in enumerate((x0, y0, x1, y1)):
        e.w32(CLIP + 4 * i, v & 0xFFFFFFFF)
    e.w32(PITCH, pitch)
    e.w32(SCREENP, SCR)
    for i in range(5):
        e.write(FONTBASE + i * FONTSTEP, FONT_FILES[i])
        e.w32(FONTS + 4 * i, FONTBASE + i * FONTSTEP)
    e.write(FONTBASE + 5 * FONTSTEP, synthetic(seed))
    e.w32(FONTS + 20, FONTBASE + 5 * FONTSTEP)
    e.w32(FONTS + 24, 0)
    e.w32(FONTS + 28, 0)
    e.w32(0x12DA48, spacing)
    e.w32(0x12DA4C, gap)
    e.write(0x12DA38, bytes(8))
    e.w8(0x12B508, fg)
    e.w8(0x12B504, bg)
    e.write(STR, s)
    m32 = 0xFFFFFFFF
    try:
        e.call(0x12DB50, eax=font)
        if op == 'text':
            e.call(0x12DBCC, eax=x & m32, edx=y & m32, ebx=STR)
        elif op == 'char':
            e.call(0x12DBA0, eax=x & m32, edx=y & m32, ebx=c)
        elif op == 'shadow':
            e.call(0x5A577, eax=STR, edx=x & 0xFFFF, ebx=y & 0xFFFF)
        elif op == 'centre':
            e.call(0x5A5D2, eax=STR, edx=x & 0xFFFF, ebx=y & 0xFFFF)
        else:
            e.call(0x7CA1F, eax=STR, edx=x & 0xFFFF, ebx=y & 0xFFFF, ecx=fg ^ 0x55, stack=(bg ^ 0xAA,))
        res = 'ok'
    except emu.Fault:
        res = 'fault'
    except emu.Bound:
        res = 'bound'
    except emu.Hang:
        res = 'hang'
    dig = '%08x %08x %08x %08x' % (fnv(e.read(SCR - MARGIN, region)), fnv(e.read(0x12DA38, 0x40)),
                                   fnv(e.read(0x12DD00, 0x14)), fnv(e.read(0x12B504, 6)))
    print('%s %x %x %x %x %x %x %x %s | %x %x %x %x %x %x %x %x | %s | %s' % (
        op, seed, x & m32, y & m32, c, fg, bg, font, s.hex(),
        x0 & m32, y0 & m32, x1 & m32, y1 & m32, pitch, SCR, spacing, gap, res, dig))


for n in range(count):
    case(n, r, 0)
# aim block 1 (own stream): the clip's right edge and an empty clip width
ra = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for n in range(60):
    case(count + n, ra, 1)
