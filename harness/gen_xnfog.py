"""XnGine's fog pass 150040 (src/xnfog.rs, tests/xnfog.rs): the fog set up
by 14D23C (fog.rs) from random distances, then the pass run on a span as
the span loop calls it (ESI the span, EDI where it was drawn, EBP its
count, EBX its surface).

Usage: gen_xnfog.py FALL.EXE [seed] [n]

Lines:
  START ESI EDI EBP EBX | pokes | result | pixels code
- START: 14D23C's argument (the fog's start); the four registers (hex).
- pokes: `addr:size:value` (hex) written before the calls, in order.
- result: ok, bound (the count past the unrolled loop's table), or fault.
- pixels: the FNV-1a of the drawing buffer PIX..PIX+1000h; code: of the
  unrolled loop 14D320..150040 (a `ret` left patched shows).

Every case first puts back the unrolled loop's own bytes, clears the top
20000h bytes of memory (colour pages based near the top), writes the same
bytes (harness/fill.py, seeds 1 and 2) over the buffer and the fog's
colour pages PAGE..PAGE+20000h, and the reciprocal table 148980 (10000h /
i, as XnGine's own) for 0..280h."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402
from unicorn import UC_HOOK_CODE  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
N = int(sys.argv[3]) if len(sys.argv) > 3 else 1500
TOP = emu.MEM_TOP
PIX, PAGE = 0x300000, 0x310000
PIX_BYTES = bytes(fill(1, 0x1000))
PAGE_BYTES = bytes(fill(2, 0x20000))
RECIP = b''.join((0x10000 // i if i else 0).to_bytes(4, 'little') for i in range(0x281))
FAR, FOG = 0xCEA24, 0x14CC0C
# the immediates 14D23C patches (each written random first) and the
# `sub edi` 150048
IMMS = (0x150056, 0x150071, 0x1500FA, 0x15009B, 0x1500BC, 0x150103, 0x1500D7, 0x15010A, 0x1500DF,
        0x15011C)
SPAN, SURF = 0x302000, 0x302100


def word():
    k = r.random()
    if k < 0.2:
        return r.choice([0, 1, 2, 0x7FFFFFFF, 0x80000000, 0xFFFFFFFF, 0x100, 0x10000])
    if k < 0.6:
        return r.randrange(0x100000)
    return r.getrandbits(32)


def depth():
    """A span's depth (8 fraction bits): about the fog's start and far end,
    or anything."""
    k = r.random()
    if k < 0.7:
        return r.randrange(0, 0x400000)
    if k < 0.85:
        return r.randrange(-0x1000, 0x1000) & 0xFFFFFFFF
    return r.getrandbits(32)


def step():
    """The surface's depth step per pixel (+60h, signed; 0: one level)."""
    k = r.random()
    if k < 0.2:
        return 0
    if k < 0.75:
        return r.randrange(-0x4000, 0x4000) & 0xFFFFFFFF
    return word()


def case(p):
    far = r.choice([r.randrange(0x100000, 0x800000), r.randrange(0x400) << 8, word()])
    p.append((FAR, 4, far))
    base = PAGE + r.randrange(0, 0x8000)
    if r.random() < 0.04:
        base = r.choice([TOP - r.randrange(0, 0x400), word()])
    p.append((FOG, 4, base))
    k = r.random()
    if k < 0.2:
        start = 0xFFFFFFFF
    elif k < 0.6:
        start = r.randrange(0, max(1, far >> 8)) if far >> 8 else 0
    elif k < 0.75:
        start = ((far >> 8) + r.randrange(-3, 3)) & 0xFFFFFFFF
    else:
        start = r.randrange(0, 0x4000)
    count = r.choice([r.randrange(0, 0x141), r.randrange(0, 0x281), r.randrange(0, 8), 0x140, 0x280, 0])
    span = SPAN + r.randrange(0, 0x40)
    surf = SURF + r.randrange(0, 0x40)
    if r.random() < 0.03:
        span = TOP - r.randrange(0, 0xC)
    if r.random() < 0.03:
        surf = TOP - r.randrange(0, 0x64)
    if span + 0xC <= TOP:
        p.append((span + 8, 4, depth()))
    if surf + 0x64 <= TOP:
        p.append((surf + 0x5C, 4, r.choice([word(), r.randrange(-0x400, 0x400) & 0xFFFFFFFF])))
        p.append((surf + 0x60, 4, step()))
    x = r.randrange(0, 0x200)
    dst = PIX + 0x200 + x
    if r.random() < 0.04:
        dst = TOP - r.randrange(0, 0x300)
    # the `sub edi` immediate: XnGine's own FFh, sometimes otherwise
    p.append((0x150048, 4, 0xFF if r.random() < 0.9 else r.randrange(0, 0x200)))
    if r.random() < 0.05:   # a near clamp at its edges
        p.append((0x14CC18, 4, r.choice([0, 1, 0x7FFFFFFF, 0x80000000])))
    return start, span, dst, count, surf


regs = {}


def entry(uc, addr, size, _):
    """emu.call zeroes ESI, EDI and EBP: the span loop's set at the entry."""
    for k, v in regs.items():
        e.set_reg(k, v)
    regs.clear()


e.uc.hook_add(UC_HOOK_CODE, entry, begin=0x150040, end=0x150040)

LOOP_BYTES = e.read(0x14D320, 0x150040 - 0x14D320)

for n in range(N):
    leakcheck.case(e)
    # a case that faults inside the loop leaves its `ret` patched over an
    # entry: the loop put back
    e.write(0x14D320, LOOP_BYTES)
    # the pages near the top of memory a case may read: cleared
    e.write(TOP - 0x20000, bytes(0x20000))
    e.write(PIX, PIX_BYTES)
    e.write(PAGE, PAGE_BYTES)
    e.write(0x148980, RECIP)
    # the immediates random first; the two colour-page bases mostly about
    # the pages, so a span with no fog set up (its immediates left as they
    # are, each its own) still draws
    pokes = [(a, 4, PAGE + r.randrange(0, 0x8000) if a in (0x1500DF, 0x15011C) and r.random() < 0.8
              else r.getrandbits(32)) for a in IMMS]
    start, esi, edi, ebp, ebx = case(pokes)
    if start == 0xFFFFFFFF and r.random() < 0.8:
        # no fog set up: immediates of their own, each different, in the
        # ranges a fog's take (the divides' high halves below the depths)
        own = {0x150056: r.randrange(0x400000), 0x150071: r.randrange(0x400000),
               0x1500FA: r.randrange(0x400000), 0x15009B: r.randrange(0x100), 0x1500BC: r.randrange(0x100),
               0x150103: r.randrange(0x100), 0x1500D7: r.randrange(0x4000), 0x15010A: r.randrange(0x4000),
               0x1500DF: PAGE + r.randrange(0x8000), 0x15011C: PAGE + r.randrange(0x8000)}
        pokes = [(a, s, own.get(a, v)) for a, s, v in pokes]
        pokes.append((0x14CC18, 4, r.randrange(0x400, 0x40000)))
    for a, size, v in pokes:
        e.write(a, (v & ((1 << 8 * size) - 1)).to_bytes(size, 'little')[:max(0, min(size, TOP - a))])
    try:
        e.call(0x14D23C, eax=start)
        # aimed depths, from what 14D23C left (the span's depth isn't its
        # input, so the poke stands before it as well): at the one-level
        # path's bound, at the start's, or between the least depth and it
        if esi + 0xC <= TOP and r.random() < 0.35:
            k = r.random()
            near, at = e.u32(0x14CC18), e.u32(0x150056)
            if k < 0.35:
                d = (e.u32(0x1500FA) + r.choice([0, 0, -1, 1])) & 0xFFFFFFFF
            elif k < 0.6:
                d = (at + r.choice([0, 0, -1, 1])) & 0xFFFFFFFF
            else:
                lo, hi = sorted((near, at))
                d = r.randrange(lo, hi + 1) if lo < hi else lo
            pokes.append((esi + 8, 4, d))
            e.w32(esi + 8, d)
            # the depth falling along the span (no run cut short)
            if ebx + 0x64 <= TOP and r.random() < 0.5:
                st = r.randrange(-0x4000, 0) & 0xFFFFFFFF
                pokes.append((ebx + 0x60, 4, st))
                e.w32(ebx + 0x60, st)
        regs.update(esi=esi, edi=edi, ebp=ebp)
        e.call(0x150040, ebx=ebx)
        res = 'ok'
    except emu.Bound:
        res = 'bound'
    except emu.Fault:
        res = 'fault'
    print('%x %x %x %x %x | %s | %s | %08x %08x' % (
        start, esi, edi, ebp, ebx, ','.join('%x:%x:%x' % (a, s, v & ((1 << 8 * s) - 1)) for a, s, v in pokes),
        res, fnv(e.read(PIX, 0x1000)), fnv(e.read(0x14D320, 0x150040 - 0x14D320))))
