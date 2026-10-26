"""XnGine's polygon-to-spans step (src/spans.rs, tests/spans.rs): the edge
walker 15B9A0 and the S-buffer insert 158D04 it calls per row.

The session is a booted one with XnGine's init run (harness/xninit.py),
so the reciprocal tables 147980/148980 are the original's; the first line
gives their digests, which the test checks its own tables against.

Each case restores that session, sets the view's row count and width,
runs the real reset 12A4F0 (the row heads at the sentinel, the span pool
after the heads), fills the regions it digests from the seed, then walks
1..6 polygons in turn: for each, a surface from [CEA64] gets the depth
gradient at +5Ch (and [15B980]), the vertices (+0 x in 1/32 pixel, +4 row,
+8 depth) and a list of their pointers (top vertex's entry in the middle,
the list repeated either side) are written to the scratch, [15B984] gets
the edge count, and 15B9A0 is called with EAX the top row and EBP the
list entry; then [CEA64] moves on 64h, as 1403AF does. Spans then meet
older spans of nearer or farther surfaces: the trims, cuts and splits.

Aim block 1 (its own stream) repeats polygons exactly, places the span
pool or a vertex against the top of memory (a straddling store or read:
the original faults there; the pool's stores are where Machine::w32's
partial write is checked), and uses zero-height edges. Aim block 2 (its
own stream): ties - coplanar polygons at one constant depth round a
common centre, wound down the left side, so depths meet exactly at each
compare; edges over 100h rows tall (row heads past 100h); edge counts of
40h and up (the list walked round again).

Line: case seed [a] | heads width | pool | polygons (top,edges,grad,top index;[!]x/y/z.. -
! a vertex placed against the top of memory) |
out per polygon | digests: heads+pool F39E0..1039E0, surfaces DB320..+2000,
the walker's code 15B9C0..15BAA0 and globals, top of memory, scratch"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import xninit  # noqa: E402
from fill import fill, fnv  # noqa: E402

HEADS = (0xF39E0, 0x10000)
SURF = (0xDB320, 0x2000)
CODE = (0x15B9C0, 0xE0)
GLOB = [0x15B980, 0x15B984, 0xCEA60, 0xCEA64]
TOP = (0x1FF0000, 0x10000)
SCRATCH = (0x3A0000, 0x10000)
LIST = 0x3A0000
VERTS = 0x3A1000
THUNK = 0x3B0000


def main():
    seed0 = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 1500
    r = random.Random(seed0)
    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    xninit.init(e)
    snap = dos.Snapshot(e, d)
    print('tables %08x %08x' % (fnv(e.read(0x147980, 0x1000)), fnv(e.read(0x148980, 0x1000))))
    for n in range(count + 300 + 200 + 200):
        aim = n >= count
        if n == count:
            r = random.Random(seed0 * 1000 + 1)
        if n == count + 300:
            r = random.Random(seed0 * 1000 + 2)
        if n == count + 500:
            r = random.Random(seed0 * 1000 + 3)
        snap.restore()
        e.uc.ctl_flush_tb()
        seed = r.getrandbits(32)
        if n >= count + 500:
            block3(e, snap, r, n, seed)
            continue
        if n >= count + 300:
            heads, width, pool, polys = case2(r)
        else:
            heads, width, pool, polys = case(r, aim)
        prepare(e, seed, heads, width, pool)
        outs = []
        for top, edges, grad, verts, order in polys:
            outs.append(walk(e, top, edges, grad, verts, order))
            if outs[-1] != 'ok':
                break
        digs = '%08x %08x %08x %08x %08x %08x' % (
            fnv(e.read(*HEADS)), fnv(e.read(*SURF)), fnv(e.read(*CODE)),
            fnv(b''.join(e.read(a, 4) for a in GLOB)), fnv(e.read(*TOP)), fnv(e.read(*SCRATCH)))
        print('%d %x%s | %x %x | %x | %s | %s | %s' % (
            n, seed, ' a' if aim else '', heads, width, pool, polys_text(polys), ' '.join(outs), digs))


def polygon(r, heads, width, aim):
    """A polygon on screen: vertices in order round it (either way)."""
    k = r.choice([3, 3, 4, 4, 5, 6, r.randrange(3, 9)])
    cx, cy = r.randrange(width * 32 + 32), r.randrange(heads)
    rad = r.choice([r.randrange(1, 8), r.randrange(1, 40), r.randrange(1, 200)])
    import math
    a0 = r.random() * 6.283
    vs = []
    for i in range(k):
        a = a0 + 6.283 * i / k + r.uniform(-0.3, 0.3)
        x = int(cx + rad * 32 * math.cos(a))
        y = int(cy + rad * math.sin(a))
        x = max(0, min(width * 32 + 31, x))
        y = max(0, min(heads - 1, y))
        if aim and r.random() < 0.2 and vs:
            y = vs[-1][1]           # a zero-height edge
        vs.append([x, y, 0, False])
    z = r.choice([r.randrange(1, 0x10000), r.randrange(0x7fffffff), r.getrandbits(32)])
    dz = r.choice([0, r.randrange(-0x100, 0x100), r.randrange(-0x10000, 0x10000)])
    for v in vs:
        v[2] = (z + dz * (v[0] // 32) + r.choice([0, 0, r.randrange(-0x1000, 0x1000)])) & 0xffffffff
    if r.random() < 0.5:
        vs.reverse()
    grad = r.choice([dz & 0xffffffff, dz & 0xffffffff, r.randrange(-0x400, 0x400) & 0xffffffff, r.getrandbits(32)])
    top = min(range(k), key=lambda i: vs[i][1])
    return vs, top, grad


def case(r, aim):
    heads = r.choice([200, 200, r.randrange(1, 201), r.randrange(1, 30)])
    width = r.choice([0x140, 0x140, r.randrange(1, 0x141), r.randrange(8, 64)])
    pool = 0
    polys = []
    for _ in range(r.choice([1, 2, 3, 3, 4, 6])):
        vs, t, grad = polygon(r, heads, width, aim)
        if aim and polys and r.random() < 0.3:
            # the same polygon again: equal depths and gradients
            vs, t, grad = [list(v[:3]) + [False] for v in polys[-1][3]], polys[-1][4], polys[-1][2]
        k = len(vs)
        top_y = vs[t][1]
        edges = k if r.random() > 0.05 else r.randrange(0, k + 2)
        polys.append((top_y, edges, grad, vs, t))
    if aim and r.random() < 0.2:
        # the pool against the top of memory: a span store straddles
        pool = 0x2000000 - r.randrange(1, 0x30)
    if aim and r.random() < 0.1:
        # a vertex against the top of memory: the walker's read faults
        polys[-1][3][0][3] = True    # that vertex placed against the top
    return heads, width, pool, polys


def case2(r):
    """Aim block 2 (its own stream): ties - coplanar polygons at one
    constant depth (gradient 0) overlapping at different x, so depths meet
    exactly at every compare; edges 100h rows tall and more (row heads
    past 100h); edge counts of 40h and more (the list walked round again)."""
    kind = r.choice(['tie', 'tie', 'tie', 'tall', 'count'])
    heads = r.choice([200, 0x140]) if kind != 'tall' else r.randrange(0x101, 0x401)
    width = r.choice([0x140, r.randrange(16, 0x141)])
    polys = []
    z = r.randrange(1, 0x10000)
    # one centre for the case's polygons, each a little off it: they overlap
    x0, y0 = r.randrange(width * 32), r.randrange(heads)
    for _ in range(r.randrange(2, 7) if kind == 'tie' else r.randrange(1, 3)):
        if kind == 'tie':
            k = r.randrange(3, 6)
            cx, cy = x0 + r.randrange(-16 * 32, 16 * 32), y0 + r.randrange(-8, 9)
            w, h = r.randrange(32, 64 * 32), r.randrange(1, 40)
            vs = [[max(0, min(width * 32 + 31, cx + (w if i in (1, 2) else -w) + r.randrange(-64, 64))),
                   max(0, min(heads - 1, cy + (h if i >= 2 else -h))), z + r.choice([0, 0, 0, 1, -1]) * (r.random() < 0.2), False]
                  for i in range(k)]
            grad = r.choice([0, 0, 0, 1, 0xffffffff])
            if r.random() < 0.9:
                vs.reverse()        # wound so the list goes down the left side
        else:
            vs, _, grad = polygon(r, heads, width, False)
            if kind == 'tall':
                vs[0][1], vs[-1][1] = 0, heads - 1
        for v in vs:
            v[2] &= 0xffffffff
        t = min(range(len(vs)), key=lambda i: vs[i][1])
        edges = len(vs) if kind != 'count' else r.choice([0x40, 0x41, 0x7f, 0x80, 0x81, 0xff, r.randrange(0x40, 0x100)])
        polys.append((vs[t][1], edges, grad, vs, t))
    return heads, width, 0, polys


POLY = 0x3A2000
PROJ = (0xD1AC0, 0x1000)
RING = (0x158EA0, 0x200)


def block3(e, snap, r, n, seed):
    """Aim block 3 (its own stream): whole polygons through 158420 with
    their vertices already projected (EBX's high byte 0): the vertices at
    D1AC0 + offset (x, row, depth), the record (vertex count, then an
    offset every 8 bytes), the topmost vertex found and the walker run
    from it through the static lists at 159294. Line as above, the outcome
    'ok:EAX' (the pool's start before less after), and two more digests:
    the projected vertices and the ring 158EA0."""
    heads = r.choice([200, 0x140])
    width = r.choice([0x140, r.randrange(16, 0x141)])
    prepare(e, seed, heads, width, 0)
    e.write(PROJ[0], bytes(fill(seed ^ 0x99, PROJ[1])))
    e.write(RING[0], bytes(fill(seed ^ 0x98, RING[1])))
    polys, outs = [], []
    for _ in range(r.randrange(1, 7)):
        vs, t, grad = polygon(r, heads, width, False)
        k = len(vs)
        cnt = k if r.random() > 0.08 else r.choice([1, 2, 0x1b, k + 1])
        if r.random() < 0.06:
            # a vertex at a negative row (the clipper never leaves one): the
            # top search's signed compare
            vs[r.randrange(k)][1] = -r.randrange(1, 8) & 0xffffffff
        offs = r.sample(range(0, 0xF0), k)
        if r.random() < 0.05:
            offs[r.randrange(k)] = 0x2000000 - PROJ[0] - r.randrange(1, 12)   # a vertex past memory
        polys.append((cnt, grad, vs, offs))
        s_ = e.u32(0xCEA64)
        e.w32(s_ + 0x5C, grad)
        e.w32(0x15B980, grad)
        e.w8(POLY, cnt)
        for i, (x, y, z, _t) in enumerate(vs):
            e.w32(POLY + 8 + 8 * i, offs[i] * 16 if offs[i] < 0xF0 else offs[i])
            if offs[i] < 0xF0:
                a = PROJ[0] + offs[i] * 16
                e.w32(a, x)
                e.w32(a + 4, y)
                e.w32(a + 8, z & 0xffffffff)
        e.write(THUNK + 0x20, b'\x8b\x35' + (THUNK + 0x30).to_bytes(4, 'little') + b'\xe9'
                + ((0x158420 - (THUNK + 0x2b)) & 0xffffffff).to_bytes(4, 'little'))
        e.w32(THUNK + 0x30, POLY)
        try:
            eax = e.call(THUNK + 0x20, ebx=0, budget=20_000_000)
            outs.append('ok:%x' % (eax & 0xffffffff))
        except emu.Fault:
            outs.append('fault')
        except emu.Hang:
            outs.append('hang')
        e.w32(0xCEA64, (e.u32(0xCEA64) + 0x64) & 0xffffffff)
        if not outs[-1].startswith('ok'):
            break
    text = ' '.join('%x,%x;%s' % (cnt, grad, ';'.join('%x@%x/%x/%x' % (o * 16 if o < 0xF0 else o, x, y, z & 0xffffffff)
                                                          for o, (x, y, z, _t) in zip(offs, vs)))
                    for cnt, grad, vs, offs in polys)
    digs = '%08x %08x %08x %08x %08x %08x %08x %08x' % (
        fnv(e.read(*HEADS)), fnv(e.read(*SURF)), fnv(e.read(*CODE)),
        fnv(b''.join(e.read(a, 4) for a in GLOB)), fnv(e.read(*TOP)), fnv(e.read(*SCRATCH)),
        fnv(e.read(*PROJ)), fnv(e.read(*RING)))
    print('%d %x p | %x %x | 0 | %s | %s | %s' % (n, seed, heads, width, text, ' '.join(outs), digs))


def polys_text(polys):
    out = []
    for top, edges, grad, vs, t in polys:
        out.append('%x,%x,%x,%x;%s' % (top, edges, grad, t, ';'.join(
            '%s%x/%x/%x' % ('!' if at_top else '', x, y, z) for x, y, z, at_top in vs)))
    return ' '.join(out)


def prepare(e, seed, heads, width, pool):
    """The regions from the seed, the view, the real reset (tests/spans.rs
    does the same with render::reset_spans)."""
    e.write(HEADS[0], bytes(fill(seed, HEADS[1])))
    e.write(SURF[0], bytes(fill(seed ^ 0x77, SURF[1])))
    e.write(TOP[0], bytes(fill(seed ^ 0x3C3C3C3C, TOP[1])))
    e.write(SCRATCH[0], bytes(fill(seed ^ 0x5A5A5A5A, SCRATCH[1])))
    e.w32(0x142934, heads)
    e.w32(0x142948, width)
    e.w32(0x142930, 0x140)
    e.call(0x12a4f0, budget=1_000_000)
    if pool:
        e.w32(0xCEA60, pool)


def walk(e, top, edges, grad, vs, t):
    """One polygon through 15B9A0; 'ok', 'fault' or 'hang'."""
    s = e.u32(0xCEA64)
    e.w32(s + 0x5C, grad)
    e.w32(0x15B980, grad)
    e.w8(0x15B984, edges & 0xff)
    addrs = []
    for i, (x, y, z, at_top) in enumerate(vs):
        a = VERTS + 16 * i
        if at_top:
            a = 0x2000000 - 6          # its +4 read runs past the top
        else:
            e.w32(a, x)
            e.w32(a + 4, y)
            e.w32(a + 8, z)
        addrs.append(a)
    # the list: the top vertex's entry in the middle, the vertices
    # repeated round either side for as many entries as there are edges
    k = len(vs) if edges & 0xff < 0x40 else edges & 0xff
    for j in range(-k, k + 1):
        e.w32(LIST + 4 * (k + j), addrs[(t + j) % len(vs)])
    try:
        # emu.call sets EBP to 0: enter through a fixed thunk (outside the
        # digested regions) that loads EBP from a data word and jumps to the
        # walker - fixed code, so no stale translation of it is ever run
        e.write(THUNK, b'\x8b\x2d' + (THUNK + 0x10).to_bytes(4, 'little') + b'\xe9'
                + ((0x15b9a0 - (THUNK + 11)) & 0xffffffff).to_bytes(4, 'little'))
        e.w32(THUNK + 0x10, LIST + 4 * k)
        e.call(THUNK, eax=top, budget=20_000_000)
        out = 'ok'
    except emu.Fault:
        out = 'fault'
    except emu.Hang:
        out = 'hang'
    e.w32(0xCEA64, (e.u32(0xCEA64) + 0x64) & 0xffffffff)
    return out


if __name__ == '__main__':
    main()
