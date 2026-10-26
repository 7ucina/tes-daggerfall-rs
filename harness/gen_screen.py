"""XnGine's 2D drawing (src/screen.rs; tests/screen.rs): the fill 144D00,
the opaque copies 144F68 / 144ED8 (source stride) / 144F28 (a picture
record), the read-back 144E84, and the transparent copies 144FB4 / 144F48
(record) with their unrolled, self-patching loop 14501C - each called
directly on a screen buffer of its own, with random rectangles around the
clip rectangle's edges, clip rectangles of their own (negative corners,
narrow, empty), pitches other than 320, and pictures a quarter of whose
bytes are 0 (transparent). Some screens sit just under the top of the
address space, so the copies run past it and fault; a fill of height 0
runs its rows down from 0 (2^32 of them): with a width it runs to the top
and faults, without one it spins (hang).

A transparent copy that faults mid-row leaves its patched `ret` in the
code (it never gets to put it back): the generator restores the unrolled
block before each case (on the machine the game ran on, the fault ends it).

The clip rectangle is kept at most 640 wide (the unrolled loop's length:
a wider transparent row patches its `ret` past the block - not modelled).

After the random cases, aim block 1 (its own stream, 40 cases): transparent
rows 639..641 wide on a 640-wide clip rectangle.

Line: op seed x y w h a b | x0 y0 x1 y1 pitch screen colour | result | digests
(op: fill blit stride rec read pic picrec; a b: the source / destination
address and its stride; result: ok, fault or hang; digests: the screen
region, the source region, the destination region)."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
count = int(sys.argv[3]) if len(sys.argv) > 3 else 3000

ROWS, PITCH, CLIP, SCREENP, COLOUR = 0x142950, 0x142930, 0x142940, 0x143550, 0x12B508
SRC, DST = 0x1C00000, 0x1D00000
MARGIN = 0x800
SRCN = 0x50000
OPS = ['fill', 'blit', 'stride', 'rec', 'read', 'pic', 'picrec']


def picture(seed, n):
    """n bytes, about a quarter of them 0 (tests/screen.rs `picture`)."""
    return bytes(b if b >= 0x40 else 0 for b in fill(seed, n))


def coord(lo, hi):
    return r.choice([lo, lo - 1, lo + 1, hi, hi - 1, hi + 1, r.randrange(lo - 80, hi + 80),
                     r.randrange(lo, max(lo + 1, hi)), r.randrange(-0x400, 0x400)])


def size():
    return r.choice([0, 1, 2, 3, 4, 5, 7, 8, r.randrange(1, 64), r.randrange(1, 330), r.randrange(-8, 1),
                     320, 321, 200, 640])


# the unrolled loop's code: a transparent copy that faults mid-row leaves
# its `ret` patched in (the original never gets to put the bytes back), so
# every case starts from the image's code
UNROLLED = (0x14501C, 0x14781D - 0x14501C)
CODE = e.read(*UNROLLED)

def case(n, r, aim):
    leakcheck.case(e)
    if e.read(*UNROLLED) != CODE:
        # put the code back and drop unicorn's translations of the patched
        # block (a host-side write doesn't invalidate them)
        e.write(UNROLLED[0], CODE)
        e.uc.ctl_flush_tb()
    op = OPS[n % len(OPS)] if n < 70 else r.choice(OPS)
    seed = r.getrandbits(32)
    pitch = r.choice([320, 320, 320, 336, 256, 512])
    clip = r.random()
    if clip < 0.5:
        x0, y0, x1, y1 = 0, 0, 320, 200
    elif clip < 0.8:
        x0, y0 = r.randrange(0, 200), r.randrange(0, 120)
        x1, y1 = x0 + r.randrange(0, 200), y0 + r.randrange(0, 90)
    else:
        x0, y0 = r.randrange(-60, 40), r.randrange(-30, 30)
        x1, y1 = x0 + r.choice([640, r.randrange(0, 641)]), r.choice([200, r.randrange(y0, 201)])
    near_top = r.random() < 0.05
    rows = 200
    scr = (0x1FFFF00 - pitch * rows + r.randrange(0, 0x400) if near_top
           else 0x1E00000 + r.randrange(0, 0x400))
    colour = r.getrandbits(8)
    x, y, w, h = coord(x0, x1), coord(y0, y1), size(), size()
    a, b = SRC + 0x10000 + r.randrange(0, 0x100), r.choice([0, 0, r.randrange(-16, 64)])
    if op == 'read':
        a = DST + 0x10000 + r.randrange(0, 0x100)
    if op == 'fill':
        x, y = r.randrange(0, 320), r.randrange(0, 200)
        w = r.choice([0, 1, 3, 4, 5, r.randrange(0, 320 - x + 1)])
        h = r.choice([1, 2, r.randrange(1, 200 - y + 1), r.randrange(1, 200 - y + 1)])
        if r.random() < 0.03:
            h = 0  # 2^32 rows
            w = r.choice([0, w])
    if op in ('rec', 'picrec'):
        w, h = r.choice([0, 1, 2, 5, r.randrange(1, 64), r.randrange(1, 330)]), r.choice([0, 1, 3, r.randrange(1, 210)])
    if aim == 1:
        # the unrolled loop's length: transparent rows 639..641 wide on a
        # 640-wide clip rectangle (641 is clipped to 640)
        op = r.choice(['pic', 'picrec'])
        pitch, near_top = 640, False
        scr = 0x1E00000 + r.randrange(0, 0x400)
        x0, y0, x1, y1 = 0, 0, 640, 200
        x, y = r.choice([0, 0, 1, -1]), r.randrange(0, 200)
        w, h = r.choice([639, 640, 640, 641]), r.randrange(1, 6)
    # memory: the screen's region, the rows, the globals, the source and
    # destination (all rewritten each case)
    region = min(pitch * rows + 2 * MARGIN, 0x2000000 - (scr - MARGIN))
    e.write(scr - MARGIN, bytes(fill(seed, region)))
    for i in range(rows):
        e.w32(ROWS + 4 * i, pitch * i)
    for i, v in enumerate((x0, y0, x1, y1)):
        e.w32(CLIP + 4 * i, v & 0xFFFFFFFF)
    e.w32(PITCH, pitch)
    e.w32(SCREENP, scr)
    e.w8(COLOUR, colour)
    e.write(SRC, picture(seed ^ 0x5A5A, SRCN))
    e.write(DST, bytes(fill(seed ^ 0xA5A5, SRCN)))
    if op in ('rec', 'picrec'):
        e.w16(a + 4, w & 0xFFFF)
        e.w16(a + 6, h & 0xFFFF)
    m32 = 0xFFFFFFFF
    regs = dict(eax=x & m32, edx=y & m32, ebx=w & m32, ecx=h & m32)
    call = {'fill': (0x144D00, ()), 'blit': (0x144F68, (a,)), 'stride': (0x144ED8, (a, b & m32)),
            'read': (0x144E84, (a, b & m32)), 'pic': (0x144FB4, (a,))}
    try:
        if op in ('rec', 'picrec'):
            e.call(0x144F28 if op == 'rec' else 0x144F48, eax=x & m32, edx=y & m32, ebx=a)
        else:
            addr, st = call[op]
            e.call(addr, stack=st, **regs)
        res = 'ok'
    except emu.Fault:
        res = 'fault'
    except emu.Hang:
        res = 'hang'
    if res == 'hang':
        dig = '-'
    else:
        dig = '%08x %08x %08x' % (fnv(e.read(scr - MARGIN, region)), fnv(e.read(SRC, SRCN)), fnv(e.read(DST, SRCN)))
    print('%s %x %x %x %x %x %x %x | %x %x %x %x %x %x %x | %s | %s' % (
        op, seed, x & m32, y & m32, w & m32, h & m32, a, b & m32,
        x0 & m32, y0 & m32, x1 & m32, y1 & m32, pitch, scr, colour, res, dig))


for n in range(count):
    case(n, r, 0)
# aim block 1 (own stream): the unrolled loop's length
ra = random.Random((int(sys.argv[2]) if len(sys.argv) > 2 else 1) * 1000 + 1)
for n in range(40):
    case(count + n, ra, 1)
