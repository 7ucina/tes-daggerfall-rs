"""The options screen's frame 433DA on a booted machine (src/options.rs,
tests/options.rs): gen_options.py FALL.EXE GAME_DIR [seed] [count].

Each case: the screen random, the settings at [195BF8] (check boxes and
sliders, mostly in range), the mouse ([12AC00], x, y), the buttons held
before ([196279]), escape's state and latch, and one of:
- closed (mode 0 or another), escape perhaps down: 433DA may open it
  (4330A for real, the picture OPTN00I0.IMG from 6CB53);
- open: 4330A (forced) run first to set it up (its calls not logged),
  then the frame: drawn for real (4359C: the saved screen, the picture,
  the marks in F6h by 144D00), a click on a button, or escape closing it
  (434F2, frees for real).
Stubbed and logged: 7EE38, 6B2E2, 69938, 6CB53 and the handlers at
17B798 + 0Ch k (434F2 among them, which runs for real from 433DA). The
spins on escape (4333B, 43500) are code hooks that let escape go (the
keyboard interrupt's work) and log "spin addr".
Aimed cases at the end (their own streams): 60 with the picture or the
settings at the top of memory, sliders negative or wide, the picture's
x, y and height past 7FFFh; then 40 with a slider past 7FFFh on an open
screen.

Line: options n seed picture | writes (open:forced where 4330A ran) |
calls | result | digests: the screen, DGROUP, the colours, the scan
codes, the heap, the font's state (12DA00..12DB00).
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
count = int(sys.argv[4]) if len(sys.argv) > 4 else 500
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')

SCREEN, OPTN, SET, FONTBASE = 0x1E00000, 0x1E10000, 0x1E20000, 0x1E30000
PICTURE = open(os.path.join(ARENA2, 'OPTN00I0.IMG'), 'rb').read()
FONTS = [open(os.path.join(ARENA2, 'FONT%04d.FNT' % i), 'rb').read() for i in range(5)]
KEYS = 0x142308
BUTTONS = [e.read(0x17b790 + 0xc * i, 0xc) for i in range(10)]
HANDLERS = sorted({int.from_bytes(b[8:12], 'little') for b in BUTTONS})

calls = []
picture_at = [OPTN]
for a, regs in [(0x7ee38, ()), (0x6b2e2, ()), (0x69938, ('eax', 'edx', 'ebx'))] + [(h, ()) for h in HANDLERS]:
    # 434F2 (a button's handler too) runs for real when escape closes
    e.record(a, '%x' % a, calls, regs=regs, unless=(lambda ra: ra == 0x43414) if a == 0x434f2 else None)
e.record(0x6cb53, '6cb53', calls, regs=('eax', 'edx'), ret=lambda: picture_at[0])


def spin(uc, a, size, _):
    if e.u8(KEYS + 1) != 0:
        calls.append('spin %x' % a)
        e.w8(KEYS + 1, 0)


for a in (0x4333b, 0x43500):
    e.uc.hook_add(emu.UC_HOOK_CODE, spin, begin=a, end=a)


def inside(r, b):
    """A point in button b's rectangle (inclusive), or on its edge."""
    x0, y0, x1, y1 = (int.from_bytes(b[i:i + 2], 'little', signed=True) for i in (0, 2, 4, 6))
    x = r.choice([x0, x1, r.randrange(min(x0, x1), max(x0, x1) + 1)])
    y = r.choice([y0, y1, r.randrange(min(y0, y1), max(y0, y1) + 1)])
    return x & 0xffff, y & 0xffff


def case(n, aim=False):
    del calls[:]
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    e.write(SCREEN, bytes(fill(seed ^ 1, 64000)))
    e.write(0x1ff0000, bytes(fill(seed ^ 0x7f7f, 0x10000)))
    e.write(KEYS, bytes(0x100))
    e.write(0x190484, bytes(0x100))
    # (a header made larger reads past the picture: the rest of its 64K
    # cleared)
    e.write(OPTN, PICTURE + bytes(0x10000 - len(PICTURE)))
    e.write(SET, bytes(fill(seed ^ 2, 0x10)))
    writes = []

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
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
    w(0x143550, 4, SCREEN)
    picture_at[0] = OPTN
    if aim is True and r.random() < 0.4:
        picture_at[0] = 0x2000000 - r.choice([4, 8, 0xc, 0x100, 0x3000])
    opened = r.random() < 0.7 or aim == 'sliders'
    w(0x196274, 1, 0 if not opened and r.random() < 0.7 else r.choice([1, 7, 10, 0x15]))
    w(0x196272, 1, r.getrandbits(8))
    w(0x187ca8, 1, r.getrandbits(8))
    w(0x199710, 4, r.choice([0, 0x97979797]))
    w(0x19970c, 4, r.choice([0, 0x97979797]))
    if opened:
        # (forced as a word: 10000h opens nothing)
        forced = r.choice([1, 1, 1, 0x10000]) if aim != 'sliders' else 1
        try:
            e.call(0x4330a, eax=forced)
        except emu.Fault:
            pass
        del calls[:]
        writes.append('open:%x' % forced)
    w(0x195bf8, 4, SET if not (aim is True and r.random() < 0.3) else 0x1fffffe + r.randrange(0, 2))
    lim = 0x200 if not aim else 0x10000
    w(SET, 2, r.getrandbits(2) | (r.choice([0, 0, r.randrange(0, 0x100)]) << 8) | (r.getrandbits(16) & 0xfc if aim else 0))
    w(SET + 2, 2, r.choice([0, 0, r.randrange(0, 0x80), r.randrange(0, lim)]))
    w(SET + 4, 2, r.choice([0, 0, r.randrange(0, 0x80), r.randrange(0, lim)]))
    w(0x196279, 1, r.choice([0, 0, 0, 1]))
    buttons = r.choice([0, 1, 1, 1, 2, r.getrandbits(8)])
    w(0x12ac00, 1, buttons)
    if r.random() < 0.7:
        x, y = inside(r, BUTTONS[r.randrange(10)])
    else:
        x, y = r.randrange(0, 320), r.randrange(0, 200)
    w(0x12ac04, 2, x)
    w(0x12ac06, 2, y)
    w(KEYS + 1, 1, 1 if r.random() < 0.25 else 0)
    w(0x190485, 1, 1 if r.random() < 0.2 else 0)
    if aim == 'sliders':
        # a slider past 7FFFh on an open screen (negative: its bar's
        # width runs to the top of memory)
        w(SET + r.choice([2, 4]), 2, r.randrange(0x8000, 0x10000))
    elif aim and r.random() < 0.3:
        # the picture's header: x, y and height words past 7FFFh (not the
        # width: its rows would read megabytes past the picture)
        for k in (0, 1, 3):
            w(OPTN + 2 * k, 2, r.choice([e.u16(OPTN + 2 * k), r.getrandbits(16) | 0x8000]))
    try:
        e.call(0x433da, budget=200_000_000)
        result = 'ok'
    except emu.Fault:
        result = 'fault'
    except emu.Hang:
        result = 'hang'
    dig = [fnv(e.read(SCREEN, 64000)), fnv(e.read(0x170000, 0x40000)), fnv(e.read(0x12b500, 0x10)),
           fnv(e.read(KEYS, 0x100)), fnv(e.read(0x1000000, d.arena - 0x1000000)), fnv(e.read(0x12da00, 0x100))]
    print('options %d %x %x | %s | %s | %s | %s' % (
        n, seed, picture_at[0], ' '.join(writes), ' ; '.join(calls) or '-', result,
        ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n)
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for n in range(count, count + 60):
    case(n, True)
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 2)
for n in range(count + 60, count + 100):
    case(n, 'sliders')
