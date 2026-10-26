"""The spellbook's page 41E7D drawn whole on a booted machine
(tests/spellpage.rs): gen_spellpage.py FALL.EXE GAME_DIR [seed] [count].

Each case: the game's fonts (one made current), the element / target
pictures [195B58] and the icon sheet [195B88] from fill, the screen
random, and a spell record: three effects (type FFh for none, or one of
the named types, now and then any byte; subtype FFh, 0..11 or any
byte), the element and target bytes, a name, an icon. 41E7D runs for real
with its callees (the icon CD20E, the block copies CE31C, the texts
7CA1F / 7CA85 and the fonts). A few cases put the pictures or the sheet
at the top of memory (faults).

Line: spellpage n seed font kinds sheet | record hex | result | digests:
the screen, DGROUP, the colours, the heap.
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
count = int(sys.argv[4]) if len(sys.argv) > 4 else 800
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')

SCREEN, FONTBASE, KINDS, SHEET, REC = 0x1E00000, 0x1E10000, 0x1E30000, 0x1E60000, 0x1E80000
KINDSN, SHEETN = 0x28000, 0x14000
FONTS = [open(os.path.join(ARENA2, 'FONT%04d.FNT' % i), 'rb').read() for i in range(5)]
NAMES, SUBS = 0x182686, 0x182752
TYPES = [t for t in range(0x33) if e.u32(NAMES + 4 * t)]


def record():
    out = bytearray(fill(r.getrandbits(32), 0x59))
    for i in range(3):
        k = r.random()
        t = 0xff if k < 0.25 else (r.choice(TYPES) if k < 0.9 else r.getrandbits(8))
        s = r.choice([0xff, 0xff, 0xfe, 0, r.randrange(12), r.randrange(12), r.randrange(12), r.getrandbits(8)])
        out[2 * i], out[2 * i + 1] = t, s
    out[6] = r.choice([r.randrange(6), r.randrange(6), r.getrandbits(8)])
    out[7] = r.choice([r.randrange(5), r.randrange(5), r.getrandbits(8)])
    name = bytes(r.randrange(0x20, 0x7f) for _ in range(r.choice([0, 3, 8, 16, 24, r.randrange(25)])))
    out[0x2f:0x2f + len(name) + 1] = name + b'\0'
    out[0x48] = r.choice([r.randrange(0x40), r.randrange(0xf0), r.getrandbits(8)])
    return bytes(out)


def case(n):
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    e.write(SCREEN, bytes(fill(seed ^ 1, 64000)))
    e.write(KINDS, bytes(fill(seed ^ 2, KINDSN)))
    e.write(SHEET, bytes(fill(seed ^ 3, SHEETN)))
    for i in range(200):
        e.w32(0x142950 + 4 * i, 320 * i)
    e.w32(0x142930, 320)
    for i, v in enumerate((0, 0, 319, 199)):
        e.w32(0x142940 + 4 * i, v)
    e.call(0x12DB00)
    for i in range(5):
        e.write(FONTBASE + i * 0x4000, FONTS[i])
        e.w32(0x12DA54 + 4 * i, FONTBASE + i * 0x4000)
    font = r.choice([4, 4, r.randrange(5)])
    e.call(0x12DB50, eax=font)
    e.w32(0x143550, SCREEN)
    kinds, sheet = KINDS, SHEET
    k = r.random()
    if k < 0.03:
        kinds = 0x1ffc000 + r.randrange(0, 0x4000)
    elif k < 0.06:
        sheet = 0x1fff000 + r.randrange(0, 0x1000)
    e.w32(0x195b58, kinds)
    e.w32(0x195b88, sheet)
    rec = record()
    e.write(REC, rec)
    try:
        e.call(0x41e7d, eax=REC)
        result = 'ok'
    except emu.Fault:
        result = 'fault'
    except emu.Hang:
        result = 'hang'
    dig = [fnv(e.read(SCREEN, 64000)), fnv(e.read(0x170000, 0x40000)), fnv(e.read(0x12b500, 0x10)),
           fnv(e.read(0x1000000, d.arena - 0x1000000))]
    print('spellpage %d %x %x %x %x | %s | %s | %s' % (
        n, seed, font, kinds, sheet, rec.hex(), result, ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n)
