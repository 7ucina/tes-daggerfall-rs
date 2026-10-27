"""The book reader's whole screen: its frame 59C84 drawn for real on a
booted machine (tests/bookread.rs): gen_bookread.py FALL.EXE GAME_DIR
[seed] [count].

Six books (ARENA2\\BOOKS\\BOK0000n.TXT) are opened once (9DC59, binary)
before the cases. Each case: the game's fonts (one made current), the
background BOOK00I0.IMG ([195BE8]), the work buffer [195C44] random (the
page is read over it: what a page leaves unread or a runaway parse
reaches is that), one of the books' handles in [199D5A] (sometimes 0 or
negative: nothing), its page offsets [199C6C] (the real ones, then
others past its end or random), the page shown [199D5C] and the pages
[199D60], a pending jump ([190D68], [196274], [195B8C]), the keys Page
Up / Page Down (their scan bytes at 142308 and the edges' latches at
190484), the input (the mouse on the four buttons at 185BE4 or anywhere,
a button held, [196279], a key). The picture loader 5A1C8 and the jump
button 5A3BC run for real (their load 6CB53, box 3EC2A and number field
8C4E4 recorded); the close 59E2B, the sound 69938 and the other
buttons' handlers are recorded; the copy
A1023, lseek A006E / read A00CB (the DOS model), the text 59F24 / 5A13D,
the fonts 12DB50 and the drawers 7CA1F / 7CA85 run for real.

Aimed cases (their own stream, after the random ones): the work buffer
or the background at the top of memory, a page with no F6h before the
top.

Then (a stream of its own) the centring [190D66] with its high byte
set and pages below 0.

Line: bookread n seed font book work back aim | offsets (hex dwords) |
pokes (size:addr:value) | calls | result | digests: the screen, DGROUP,
the colours, the heap.
"""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
seed0 = int(sys.argv[3]) if len(sys.argv) > 3 else 1
count = int(sys.argv[4]) if len(sys.argv) > 4 else 600
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')


def art(name):
    return open(os.path.join(ARENA2, name), 'rb').read()


SCREEN, FONTBASE, BACK, WORK, OFFS, NAME = 0x1E00000, 0x1E10000, 0x1E30000, 0x1E40000, 0x1E50000, 0x1E51000
WORKN = 0x8000
TOP = emu.MEM_TOP
FONTS = [art('FONT%04d.FNT' % i) for i in range(5)]
BOOK = art('BOOK00I0.IMG')
BUTTONS = 0x185be4
HANDLERS = [e.u32(BUTTONS + 12 * i + 8) for i in range(4)]
BOOKS = []
for i in range(6):
    name = 'BOK%05d.TXT' % i
    data = art(os.path.join('BOOKS', name))
    n = struct.unpack_from('<H', data, 0xea)[0]
    e.write(NAME, b'ARENA2\\BOOKS\\' + name.encode() + b'\0')
    h = e.call(0x9dc59, stack=[NAME, 0x200, 0])
    BOOKS.append((h, len(data), list(struct.unpack_from('<%dI' % n, data, 0xec))))
# the handles, for the test to check its own opens against
print('handles %s' % ' '.join('%x' % b[0] for b in BOOKS), flush=True)

calls = []
# a page's picture 5A1C8 and the jump button 5A3BC run for real: the
# load 6CB53 (answering PICTURE), the box 3EC2A and the number field
# 8C4E4 recorded
PICTURE = 0x1E52000
e.record(0x6cb53, '6cb53', calls, regs=('eax', 'edx'), ret=lambda: PICTURE)
e.record(0x3ec2a, '3ec2a', calls, regs=('eax', 'edx'))
e.record(0x8c4e4, '8c4e4', calls, regs=('eax',))
e.record(0x59e2b, '59e2b', calls, regs=())
e.record(0x69938, '69938', calls, regs=('eax', 'edx', 'ebx'))
# Page Up / Page Down call two of the handlers (5A337, 5A375) themselves:
# those calls run for real; a button's (returning to 59E1C) is recorded
for a in sorted(set(HANDLERS) - {0x59e2b, 0x5a3bc}):
    e.record(a, 'h%x' % a, calls, regs=(), unless=lambda ret: ret != 0x59e1c)
e.fatal_box('E', calls)


def case(n, r, aim=None):
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    font = r.choice([4, 4, r.randrange(5)])
    bi = r.randrange(len(BOOKS))
    h, size, real = BOOKS[bi]
    e.write(SCREEN, bytes(fill(seed ^ 1, 64000)))
    e.write(BACK, BOOK)
    e.write(WORK, bytes(fill(seed ^ 2, WORKN)))
    # the top of memory without F6h (a page parsed into it runs to the top)
    # or F9h (a font not loaded ends the game: not modelled)
    e.write(TOP - 0x10000, bytes(b if b not in (0xf6, 0xf9) else 0x41 for b in fill(seed ^ 3, 0x10000)))
    work, back = WORK, BACK
    offs = list(real) + [r.choice([size, size - 1, size + 100, r.randrange(size), r.getrandbits(32)])
                         for _ in range(r.randrange(3))]
    if aim == 'work':
        work = TOP - r.choice([1, 100, 15999, 16000, 16001, 20000])
    elif aim == 'back':
        back = TOP - r.choice([1, 100, 32000, 63999])
    elif aim == 'nof6':
        # nothing read (past the end) near the top: the parse runs into it
        work = TOP - r.choice([1, 200, 2000, r.randrange(1, 3000)])
        offs = [size + r.randrange(3)] * len(offs)
    e.write(OFFS, b''.join(struct.pack('<I', o & 0xffffffff) for o in offs))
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
    e.w32(0x199c6c, OFFS)
    pokes = []

    def poke(sz, a, v):
        pokes.append((sz, a, v & {1: 0xff, 2: 0xffff, 4: 0xffffffff}[sz]))
    poke(2, 0x199d5a, r.choice([h] * 12 + [0, 0xffff]))
    npage = len(real)
    poke(2, 0x199d5c, r.choice([0, 0, r.randrange(npage), npage - 1, r.randrange(len(offs))]))
    poke(2, 0x199d60, r.choice([npage] * 4 + [r.randrange(1, npage + 2)]))
    poke(2, 0x190d68, r.choice([0, 0, 0, 1]))
    poke(1, 0x196274, r.choice([0, 0, 8, r.getrandbits(8)]))
    poke(4, 0x195b8c, r.choice([0, 1, npage, npage + 1, r.randrange(npage + 3)]))
    poke(1, 0x1940d8, r.getrandbits(8))
    for code in (0x49, 0x51):
        poke(1, 0x142308 + code, r.choice([0, 0, 1]))
        poke(1, 0x190484 + code, r.choice([0, 0, 1]))
    rects = [tuple(e.u16(BUTTONS + 12 * i + 2 * k) for k in range(4)) for i in range(4)]
    x0, y0, x1, y1 = r.choice(rects)
    x0, y0, x1, y1 = [v - 0x10000 if v & 0x8000 else v for v in (x0, y0, x1, y1)]
    poke(2, 0x12ac04, r.choice([r.randrange(min(x0, x1), max(x0, x1) + 1), x0, x1, x0 + 1, x1 - 1, r.randrange(320)]))
    poke(2, 0x12ac06, r.choice([r.randrange(min(y0, y1), max(y0, y1) + 1), y0, y1, y0 + 1, y1 - 1, r.randrange(200)]))
    poke(1, 0x12ac00, r.choice([0, 1, 1, 1]))
    poke(1, 0x196279, r.choice([0, 0, 0, 1]))
    poke(1, 0x142309, r.choice([0] * 5 + [1]))
    poke(2, 0x190d64, r.choice([0] * 8 + [r.randrange(10)]))
    poke(1, 0x1903a4, r.choice([0, 0, r.getrandbits(8)]))
    poke(2, 0x190d66, r.choice([0, 0, 1]))
    poke(1, 0x12b504, r.getrandbits(8))
    poke(4, 0x195aa4, r.getrandbits(32))
    if aim == 'words':
        # the centring and the page are words: a high byte set, a page
        # below 0 (its offset read before the table)
        poke(2, 0x190d66, r.choice([0x100, 0x8000]))
        poke(2, 0x199d5c, r.choice([0xffff, 0xfffe]))
        # the offsets just before the table: pages of the book
        poke(4, OFFS - 4, r.choice(real))
        poke(4, OFFS - 8, r.choice(real))
    for sz, a, v in pokes:
        {1: e.w8, 2: e.w16, 4: e.w32}[sz](a, v)
    calls.clear()
    try:
        e.call(0x59c84, budget=60_000_000)
        result = 'ok'
    except emu.Fault:
        result = 'fault'
    except emu.Hang:
        result = 'hang'
    dig = [fnv(e.read(SCREEN, 64000)), fnv(e.read(0x170000, 0x40000)), fnv(e.read(0x12b500, 0x10)),
           fnv(e.read(0x1000000, d.arena - 0x1000000)), fnv(e.read(WORK, WORKN))]
    print('bookread %d %x %x %x %x %x %s | %s | %s | %s | %s | %s' % (
        n, seed, font, bi, work, back, aim or '-', ' '.join('%x' % (o & 0xffffffff) for o in offs),
        ' '.join('%x:%x:%x' % p for p in pokes), ' ; '.join(calls) or '-', result,
        ' '.join('%08x' % v for v in dig)), flush=True)


r = random.Random(seed0)
for n in range(count):
    case(n, r)
# aimed cases, their own stream
ra = random.Random(seed0 * 7919 + 1)
for n in range(count, count + count // 8):
    case(n, ra, ra.choice(['work', 'back', 'nof6']))
# the words' high bytes, a stream of its own
rw = random.Random(seed0 * 7919 + 2)
for n in range(count + count // 8, count + count // 8 + count // 16):
    case(n, rw, 'words')
