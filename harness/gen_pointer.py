"""The mouse pointer shown, 12B3ED (src/xninit.rs `show_pointer`,
tests/pointer.rs): clipped to the screen (12B326), the screen under it
kept (144E9C) and drawn (144FC8).

Usage: gen_pointer.py FALL.EXE [seed] [n]

Line: state | result | fnv of the screen | fnv of 12AC00..12AF30 | [147964]
- state: shown flag, mouse x, y, hot spot x, y, screen width and height
  ([142930/34]), the clip x0 y0 x1 y1, the screen, the picture's seed (the
  pointer 12AE10 is filled with (seed * i) & FFh, every fifth byte 0);
- result: ok, or fault.
Left out: a clipped width or height below 0 or past 10h (the mouse past
the screen's right or bottom, or more than a pointer above or left of it,
the word arithmetic wrapping): 12B326's copy or 144E9C (which takes them
zero-extended) then runs past the 100h-byte buffers at 12AC10/12AD10 over
XnGine's own code from 12B3DE on, which then runs as garbage."""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
N = int(sys.argv[3]) if len(sys.argv) > 3 else 1200
TOP = emu.MEM_TOP
LOW = TOP - 0x20000


def fnv(b):
    h = 0x811C9DC5
    for x in b:
        h = ((h ^ x) * 0x01000193) & 0xFFFFFFFF
    return h


for n in range(N):
    leakcheck.case(e)
    e.write(LOW, bytes((i * 3) & 0xFF for i in range(TOP - LOW)))
    e.write(0x12AC00, bytes(0x330))
    shown = r.choice([0, 0, 0, 1, r.getrandbits(16)])
    k = r.random()
    if k < 0.6:
        mx, my = r.randrange(-0x20, 0x160), r.randrange(-0x20, 0xE8)
    elif k < 0.8:
        # the edges: within a pointer of each side
        mx = r.choice([r.randrange(-0x12, 0x12), r.randrange(0x12A, 0x152)])
        my = r.choice([r.randrange(-0x12, 0x12), r.randrange(0xB2, 0xDA)])
    else:
        mx, my = r.getrandbits(16), r.getrandbits(16)
    hx, hy = r.choice([(0, 0), (r.randrange(16), r.randrange(16)), (r.getrandbits(16), r.getrandbits(16))])
    sw, sh = r.choice([(0x140, 0xC8), (0x140, 0xC8), (r.randrange(0x20, 0x141), r.randrange(0x20, 0xC9)), (r.randrange(0x10), r.randrange(0x10))])
    if r.random() < 0.7:
        clip = (0, 0, 0x140, 0xC8)
    else:
        clip = (r.randrange(0x40), r.randrange(0x40), r.randrange(0x40, 0x141), r.randrange(0x40, 0xC9))
    def size(v, hot, extent):
        d = ((v & 0xFFFF) ^ 0x8000) - 0x8000 - (((hot & 0xFFFF) ^ 0x8000) - 0x8000)
        n = 0x10
        if d < 0:
            n -= -d
            d = 0
        if (d & 0xFFFFFFFF) >= ((extent - 0x10) & 0xFFFFFFFF):
            n = extent - d
        return ((n & 0xFFFF) ^ 0x8000) - 0x8000
    if not 0 <= size(mx, hx, sw) <= 0x10 or not 0 <= size(my, hx, sh) <= 0x10:
        continue
    screen = r.choice([LOW, LOW + r.randrange(0x4000), LOW + r.randrange(0x4000), TOP - 0xFA00 + r.randrange(0x100)])
    seed = r.getrandbits(8)
    pic = bytes(0 if i % 5 == 0 else (seed * i) & 0xFF for i in range(0x100))
    e.write(0x12AE10, pic)
    e.w16(0x147964, shown)
    e.w16(0x12AC04, mx & 0xFFFF)
    e.w16(0x12AC06, my & 0xFFFF)
    e.w16(0x12AF18, hx & 0xFFFF)
    e.w16(0x12AF1A, hy & 0xFFFF)
    e.w32(0x142930, sw)
    e.w32(0x142934, sh)
    e.write(0x142940, struct.pack('<4I', *clip))
    e.write(0x142950, b''.join(struct.pack('<I', 0x140 * i) for i in range(0x400)))
    e.w32(0x143550, screen)
    try:
        e.call(0x12B3ED)
        res = 'ok'
    except emu.Fault:
        res = 'fault'
        if os.environ.get('PTR_DEBUG'):
            sys.stderr.write('%s %s\n' % (e.fault, hex(e.reg('eip'))))
    state = (shown, mx & 0xFFFF, my & 0xFFFF, hx & 0xFFFF, hy & 0xFFFF, sw, sh) + clip + (screen, seed)
    print('%s | %s | %08x | %08x | %x' % (' '.join('%x' % v for v in state), res, fnv(e.read(LOW, TOP - LOW)),
                                         fnv(e.read(0x12AC00, 0x330)), e.u16(0x147964)))


# 12B2EB (`hide_pointer`) and 12B2D3 (`move_pointer`): the pointer hidden
# - the screen kept at 12AC10 put back where it was drawn, [12AF1C/20],
# the clipped size [12AF14/16] - and moved to (x, y): hidden and shown
# there. Line: hide|move state | result | the same digests, the state
# the shown flag, the kept place x, y and size w, h, the kept bytes'
# seed, the screen, then for move the mouse x, y and the hot spot x, y
# (the screen 320x200, the clip whole, the pointer's picture of the seed)
for n in range(N // 3):
    leakcheck.case(e)
    e.write(LOW, bytes((i * 3) & 0xFF for i in range(TOP - LOW)))
    e.write(0x12AC00, bytes(0x330))
    kind = r.choice(['hide', 'move'])
    shown = r.choice([0, 1, 1, r.getrandbits(16)])
    w, h = r.randrange(0x11), r.randrange(0x11)
    x, y = r.randrange(0x140 - w + 1), r.randrange(0xC8 - h + 1)
    kept = r.getrandbits(8)
    screen = r.choice([LOW, LOW + r.randrange(0x4000), TOP - 0xFA00 + r.randrange(0x100)])
    e.write(0x12AC10, bytes((kept * (i + 1)) & 0xFF for i in range(0x100)))
    e.write(0x12AE10, bytes(0 if i % 5 == 0 else (kept * i) & 0xFF for i in range(0x100)))
    e.w16(0x147964, shown)
    e.w32(0x12AF1C, x)
    e.w32(0x12AF20, y)
    e.w16(0x12AF14, w)
    e.w16(0x12AF16, h)
    e.w32(0x142930, 0x140)
    e.w32(0x142934, 0xC8)
    e.write(0x142940, struct.pack('<4I', 0, 0, 0x140, 0xC8))
    e.write(0x142950, b''.join(struct.pack('<I', 0x140 * i) for i in range(0x400)))
    e.w32(0x143550, screen)
    state = [shown, x, y, w, h, kept, screen]
    if kind == 'move':
        mx, my = r.randrange(0x130), r.randrange(0xB8)
        hx, hy = r.randrange(8), r.randrange(8)
        e.w16(0x12AF18, hx)
        e.w16(0x12AF1A, hy)
        state += [mx, my, hx, hy]
    try:
        if kind == 'hide':
            e.call(0x12B2EB)
        else:
            e.call(0x12B2D3, mx, my)
        res = 'ok'
    except emu.Fault:
        res = 'fault'
    print('%s %s | %s | %08x | %08x | %x' % (kind, ' '.join('%x' % v for v in state), res,
                                            fnv(e.read(LOW, TOP - LOW)), fnv(e.read(0x12AC00, 0x330)),
                                            e.u16(0x147964)))
