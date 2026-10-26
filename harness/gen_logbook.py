"""The logbook's whole screen: its frame 6A75C drawn for real on a booted
machine (tests/logbook.rs): gen_logbook.py FALL.EXE GAME_DIR [seed]
[count].

Each case: the game's fonts (one made current), the background
LGBK00I0.IMG ([195BE8]), the entries 20000 bytes into the work buffer
[195C44] (strings with the text codes 01h, F7h name, F9h font (a loaded one: an unloaded font ends the game), FAh colour,
FBh x, FCh, FDh, and an empty string after a paragraph; zeros after
them), how many there
are [1A3FA8] and the first shown [1A3FA0] (0 up to two past the count:
a negative first counts down through 4 billion entries), the line's
length [190D64] (mostly 0, sometimes near the 9C0h bytes where the line
runs into it), the input (the mouse on the four buttons at 186DF0 or
anywhere, a button held, [196279], a key). 6A683 (open) is stubbed to 1
(or 0), the key 6A852, the picture loader 5A1C8 and the buttons' handlers
are recorded; the copy A1023, the text 6ADDB / 6A907 / 5A13D, the fonts
12DB50 and the drawers 7CA1F / 7CA85 run for real (harness/smc.py on).

Aimed cases (their own stream, after the random ones): the background or
the entries at the top of memory, the line's length just under 9C0h and
past 7FFFh.

Line: logbook n seed font open work back aim | first count len | entries hex | pokes
(size:addr:value) | calls | result | digests: the screen, DGROUP, the
colours, the heap.
"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
import smc  # noqa: E402
from fill import fill, fnv  # noqa: E402

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
smc.install(e)
seed0 = int(sys.argv[3]) if len(sys.argv) > 3 else 1
count = int(sys.argv[4]) if len(sys.argv) > 4 else 600
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')


def art(name):
    return open(os.path.join(ARENA2, name), 'rb').read()


SCREEN, FONTBASE, BACK, WORK = 0x1E00000, 0x1E10000, 0x1E30000, 0x1E40000
WORKN = 0x8000
TOP = emu.MEM_TOP
FONTS = [art('FONT%04d.FNT' % i) for i in range(5)]
LGBK = art('LGBK00I0.IMG')
BUTTONS = 0x186df0
HANDLERS = [e.u32(BUTTONS + 12 * i + 8) for i in range(4)]

calls = []
opened = [1]
e.record(0x6a683, '6a683', calls, regs=('eax',), ret=lambda: opened[0])
e.record(0x5a1c8, '5a1c8', calls, regs=('eax',))
# the key's 6A852 is also the fourth button's handler: one stub, one tag
for a in sorted(set(HANDLERS) | {0x6a852}):
    e.record(a, 'h%x' % a, calls, regs=())
e.fatal_box('E', calls)


def text(r):
    out = bytearray()
    for _ in range(r.choice([0, 1, 3, 8, 20, r.randrange(40)])):
        k = r.random()
        if k < 0.6:
            out += bytes(r.randrange(0x20, 0x7f) for _ in range(r.choice([1, 3, 6, 12])))
        elif k < 0.67:
            out += b'\x01'
        elif k < 0.69:
            out += b'\xf7' + bytes(r.randrange(0x41, 0x5b) for _ in range(r.randrange(1, 9))) + b'\0'
        elif k < 0.74:
            out += bytes([0xf9, r.choice([4, 4, r.randrange(5)])])
        elif k < 0.8:
            out += bytes([0xfa, r.getrandbits(8)])
        elif k < 0.85:
            out += b'\xfb' + r.choice([r.randrange(320), r.getrandbits(16)]).to_bytes(2, 'little')
        elif k < 0.92:
            out += b'\xfc'
        elif k < 0.96:
            out += b'\xfd'
        else:
            out += bytes([r.choice([2, 0xf6, 0xf8, 0xfe, 0xff, r.randrange(1, 0x100)])])
    # the strings end at their 0: no 0 inside (F7's name ends at its own)
    return bytes(out)


def entries(r):
    n = r.choice([0, 1, 2, 5, 10, 20, r.randrange(30)])
    out = bytearray()
    for _ in range(n):
        out += text(r) + b'\0'
        if r.random() < 0.4:
            out += b'\0'
    out += b'\0\0'
    return n, bytes(out)


def case(n, r, aim=None):
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    font = r.choice([4, 4, r.randrange(5)])
    opened[0] = r.choice([1] * 9 + [0])
    e.write(SCREEN, bytes(fill(seed ^ 1, 64000)))
    e.write(BACK, LGBK)
    e.write(TOP - 0x10000, bytes(fill(seed ^ 3, 0x10000)))
    nent, ents = entries(r)
    while len(ents) > WORKN - 20000:
        nent, ents = entries(r)
    work = WORK
    back = BACK
    if aim == 'entries':
        # the entries' last string runs into the top of memory
        cut = ents.rstrip(b'\0')
        work = TOP - 20000 - len(cut)
        ents = cut
    elif aim == 'back':
        back = TOP - r.choice([1, 100, 32000, 63999])
    e.write(WORK, bytes(WORKN))
    e.write(work + 20000, ents)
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
    e.w32(0x195be8, back)
    e.w32(0x195c44, work)
    first = r.choice([0, 0, 0, 1, r.randrange(nent + 3)])
    cnt = r.choice([nent] * 6 + [r.randrange(nent + 3), 0x7fffffff, r.getrandbits(32)])
    if aim == 'entries':
        first, cnt = r.choice([0, 0, max(nent - 1, 0)]), r.choice([nent, 0x7fffffff])
    if aim == 'len':
        ln = r.choice([0x9bf, 0x9c0 - r.randrange(1, 40), 0x7fff, 0x8000 + r.randrange(100), 0xffff])
    else:
        ln = r.choice([0] * 8 + [r.randrange(10)])
    pokes = []

    def poke(sz, a, v):
        pokes.append((sz, a, v & {1: 0xff, 2: 0xffff, 4: 0xffffffff}[sz]))
    poke(4, 0x1a3fa0, first)
    poke(4, 0x1a3fa8, cnt)
    poke(2, 0x190d64, ln)
    poke(1, 0x1903a4, r.choice([0, 0, r.getrandbits(8)]))
    poke(2, 0x190d66, r.choice([0, 0, 1]))
    rects = [tuple(e.u16(BUTTONS + 12 * i + 2 * k) for k in range(4)) for i in range(4)]
    x0, y0, x1, y1 = r.choice(rects)
    x0, y0, x1, y1 = [v - 0x10000 if v & 0x8000 else v for v in (x0, y0, x1, y1)]
    poke(2, 0x12ac04, r.choice([r.randrange(min(x0, x1), max(x0, x1) + 1), x0, x1, x0 + 1, x1 - 1, r.randrange(320)]))
    poke(2, 0x12ac06, r.choice([r.randrange(min(y0, y1), max(y0, y1) + 1), y0, y1, y0 + 1, y1 - 1, r.randrange(200)]))
    poke(1, 0x12ac00, r.choice([0, 1, 1, 1]))
    poke(1, 0x196279, r.choice([0, 0, 0, 1]))
    poke(1, 0x142309, r.choice([0] * 5 + [1]))
    poke(1, 0x12b508, r.getrandbits(8))
    poke(1, 0x12b504, r.getrandbits(8))
    for sz, a, v in pokes:
        {1: e.w8, 2: e.w16, 4: e.w32}[sz](a, v)
    calls.clear()
    try:
        e.call(0x6a75c, budget=40_000_000)
        result = 'ok'
    except emu.Fault:
        result = 'fault'
    except emu.Hang:
        result = 'hang'
    dig = [fnv(e.read(SCREEN, 64000)), fnv(e.read(0x170000, 0x40000)), fnv(e.read(0x12b500, 0x10)),
           fnv(e.read(0x1000000, d.arena - 0x1000000))]
    print('logbook %d %x %x %x %x %x %s | %x %x %x | %s | %s | %s | %s | %s' % (
        n, seed, font, opened[0], work, back, aim or '-', first, cnt, ln, ents.hex() or '-',
        ' '.join('%x:%x:%x' % p for p in pokes), ' ; '.join(calls) or '-', result,
        ' '.join('%08x' % v for v in dig)), flush=True)


r = random.Random(seed0)
for n in range(count):
    case(n, r)
# aimed cases, their own stream
ra = random.Random(seed0 * 7919 + 1)
for n in range(count, count + count // 8):
    case(n, ra, ra.choice(['entries', 'back', 'len']))
