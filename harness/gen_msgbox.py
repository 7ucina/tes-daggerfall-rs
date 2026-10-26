"""The message box 3DCF4 drawn whole on a booted machine (tests/msgbox.rs):
gen_msgbox.py FALL.EXE GAME_DIR [seed] [count].

Each case: the game's fonts (FONT0000..0004.FNT) and box pictures
(SPOP.RCI, MPOP.RCI at [199648] / [19964C]), a style made current by the
real 3F630 (a fifth of the cases with odd tile sizes written into its
table first, zero among them), the screen random, the colour [12B508],
[199664] bit 4 (the buttons), [1940D5] bit 80h (the transparent copy),
[1940D6] bit 20h, and a record: lines of printable characters with the
codes F8h..FDh among them (font numbers 0..4, colours, tab stops), each
ended by a NUL, the record by two - some long enough to overflow the
box's A0h. 3F71B and 5F50B are logged; everything else runs for real (the
heap, the checked copies, the fonts, 5A442 / 5A4A9 / 5A577 / 5A60C, the
copies 144F68 / 144FB4 and the read-back 144E84). A few cases put the
screen, the record or the tiles at the top of memory (faults).

Line: msgbox n seed rec out style | writes | record hex | calls | result | digests.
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

SCREEN, FONTBASE, SPOP, MPOP = 0x1E00000, 0x1E10000, 0x1E30000, 0x1E40000
REC, OUT = 0x1E50000, 0x1E5F000
FONTS = [open(os.path.join(ARENA2, 'FONT%04d.FNT' % i), 'rb').read() for i in range(5)]
RCI = [open(os.path.join(ARENA2, f), 'rb').read() for f in ('SPOP.RCI', 'MPOP.RCI')]
REGIONS = [(SCREEN, 64000), (OUT, 4)]

calls = []
e.record(0x3f71b, '3f71b', calls, regs=('eax',))
e.record(0x5f50b, '5f50b', calls, regs=())


def text_bytes(r):
    """A record: lines of characters and codes, NUL-ended, two NULs last."""
    out = bytearray()
    nlines = r.choice([1, 1, 2, 3, 4, 6, r.randrange(1, 12), r.randrange(10, 30)])
    for _ in range(nlines):
        for _ in range(r.choice([0, 1, 5, 12, r.randrange(0, 40)])):
            k = r.random()
            if k < 0.80:
                out.append(r.choice([r.randrange(0x21, 0x7f), 0x20, r.randrange(0x21, 0x7f)]))
            elif k < 0.84:
                out += bytes([0xf9, r.choice([0, 1, 2, 3, 4, 4, r.randrange(0, 5)])])
            elif k < 0.88:
                out += bytes([0xfa, r.getrandbits(8)])
            elif k < 0.91:
                out += bytes([0xfb, r.randrange(0, 0x100)])
            elif k < 0.94:
                out += bytes([r.choice([0xfc, 0xfd]), r.getrandbits(8)])
            elif k < 0.97:
                out += bytes([0xf8, r.getrandbits(8)])
            else:
                out.append(r.choice([0xfe, 0xff, r.randrange(1, 0x20), r.randrange(0x80, 0xf8)]))
        out.append(0)
    out.append(0)
    return bytes(out)


HEIGHTS = [int.from_bytes(f[2:4], 'little') for f in FONTS]


def aimed(r, aim):
    """Aim 1: a short record. Aims 2 and 3: lines (each perhaps opened by
    a font change, F9h n) measured as 3DCF4 measures them (font 4 first,
    a line's height the tallest font in it, the next line's start the
    current font's) until the height is A0h exactly with 1..3 lines more
    (aim 2), or passes it on the last line (aim 3)."""
    if aim == 1:
        return bytes(r.randrange(0x21, 0x7f) for _ in range(r.randrange(1, 12))) + bytes(2)
    for _ in range(1000):
        out, total, cur = bytearray(), 0, HEIGHTS[4]
        while total < 0xa0 if aim == 2 else total <= 0xa0:
            lineh = cur
            if r.random() < 0.4:
                f = r.randrange(5)
                out += bytes([0xf9, f])
                cur = HEIGHTS[f]
                lineh = max(lineh, cur)
            out += bytes(r.randrange(0x21, 0x7f) for _ in range(r.randrange(0, 10)))
            out.append(0)
            total += lineh
        if aim == 3 or total == 0xa0:
            break
    if aim == 2:
        for _ in range(r.randrange(1, 4)):
            out += bytes(r.randrange(0x21, 0x7f) for _ in range(r.randrange(1, 10))) + bytes(1)
    return bytes(out) + bytes(1)


def case(n, r, aim=0):
    del calls[:]
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    for i, (a, size) in enumerate(REGIONS):
        e.write(a, bytes(fill(seed ^ (i + 1), size)))
    # the faults' top of memory, which the per-case restore leaves
    e.write(0x1ff0000, bytes(fill(seed ^ 0x7f7f, 0x10000)))
    writes = []

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    for i in range(200):
        e.w32(0x142950 + 4 * i, 320 * i)
    e.w32(0x142930, 320)
    for i, v in enumerate((0, 0, 319, 199)):
        e.w32(0x142940 + 4 * i, v)
    e.call(0x12DB00)
    for i in range(5):
        e.write(FONTBASE + i * 0x4000, FONTS[i])
        e.w32(0x12DA54 + 4 * i, FONTBASE + i * 0x4000)
    e.write(SPOP, RCI[0])
    e.write(MPOP, RCI[1])
    w(0x199648, 4, SPOP)
    w(0x19964c, 4, MPOP)
    style = r.choice([0, 0, 1, 1, 1]) if aim != 1 else r.choice([2, 3, 0xffff])
    if r.random() < 0.2:
        w(0x17b630 + 2 * style, 1, r.choice([0, 1, 2, 5, 16, 40, r.getrandbits(8)]))
        w(0x17b631 + 2 * style, 1, r.choice([0, 1, 2, 5, 16, 40, r.getrandbits(8)]))
    e.call(0x3f630, eax=style)
    w(0x143550, 4, SCREEN)
    w(0x12b508, 1, r.getrandbits(8))
    w(0x12b504, 1, r.getrandbits(8))
    w(0x199664, 2, r.choice([0, 0, 4, r.getrandbits(16)]))
    w(0x1940d5, 1, r.getrandbits(8))
    w(0x1940d6, 1, r.getrandbits(8))
    rec = aimed(r, aim) if aim else text_bytes(r)
    at = REC + 1
    e.write(REC, bytes(0x1000))
    e.write(at, rec)
    out = OUT
    k = r.random()
    if k < 0.03:
        w(0x143550, 4, 0x1ff0000 + r.randrange(0, 0x10000))
    elif k < 0.06:
        w(0x199658, 4, 0x1fff000 + r.randrange(0, 0x1000))
    elif k < 0.08:
        out = 0x1fffffe
    try:
        e.call(0x3dcf4, eax=at, edx=out)
        result = 'ok'
    except emu.Fault:
        result = 'fault'
    except emu.Hang:
        result = 'hang'
    dig = [fnv(e.read(a, size)) for a, size in REGIONS]
    dig.append(fnv(e.read(0x170000, 0x40000)))
    dig.append(fnv(e.read(0x12b500, 0x10)))
    blk = e.u32(OUT) if out == OUT else 0
    bw = int.from_bytes(e.read(0x199668, 2), 'little', signed=True)
    bh = int.from_bytes(e.read(0x19966a, 2), 'little', signed=True)
    size = bw * bh
    if result == 'ok' and 0x100000 <= blk and 0 < size <= 64000 and blk + size <= 0x2000000:
        dig.append(fnv(e.read(blk, size)))
    else:
        dig.append(0)
    dig.append(fnv(e.read(0x1000000, d.arena - 0x1000000)))
    print('msgbox %d %x %x %x %x | %s | %s | %s | %s | %s' % (
        n, seed, at, out, style, ' '.join(writes), rec.hex(), ' ; '.join(calls) or '-', result,
        ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n, r)

# aimed, on their own stream (the lines above are unchanged): styles past
# the table's two (2, 3, -1); records whose height lands on A0h exactly
# with lines after, or passes it on the last line
ar = random.Random(0x3DCF4)
for n in range(90):
    case(count + n, ar, 1 + n % 3)
