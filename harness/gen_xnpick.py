"""XnGine's pick 12A608 with the flats' pick 155508 (src/xnpick.rs,
tests/xnpick.rs).

Usage: gen_xnpick.py FALL.EXE [seed] [n]

Each case fills the regions the routines read or write from its seed
(the S-buffer's heads F39E0.., the span page, the ring and clipper
globals, the flats page, 120280..) and then writes, through W() (every
dword into the line as a=v pairs): the view rectangle, the projection's
centre and scales, [CEA98], the heading's columns and the frustum (the
corners' routines), the queue's count and entries, each flat (+0
picture, +14h kind, +44h scale, +50h.. position), its picture header
(135DE4 is stubbed: 'h EAX EDX answer', the header planted for that
flat, or 0), and the point's row: spans (+0 next, +4 right, +6 left, +8
depth, +0Ch surface) ending at a sentinel pointing to itself, their
surfaces' gradients (+5Ch). The point is mostly inside the view, at a
span or a flat.

Bounds (xnpick.rs stops at the same points): a point outside the view
(12A6C3 reached without the flats' answer pushed); 12A661's
SPAN_LIMIT+1-th visit in a call (a row made into a cycle); a kind past
the routines' table (155579's call: the dword none of the five).

Then COUNT / 5 aimed cases (`aimed`: the compares' edges, negative
points).

Line: n seed | x y | writes | outcome (result, fault, bound) | calls |
digests: 120280.., the ring, the clipper's globals, the globals
154C40.., the span page, the flats page."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bound  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

HEADS = (0xF39E0, 0x1000)
OUTS = (0x120280, 0x30)
RINGS = (0x158EA0, 0x80)
CLIPG = (0x158200, 0x14)
GLOBS = (0x154C40, 0x30)
SPANS = (0x3A0000, 0x2000)
FLATS = (0x3A4000, 0x1000)
HEADING = 0x154C61
NEAR, FAR = 0xCEA20, 0xCEA24
VIEWR = 0x142940
CX, CY, SX, SY = 0xCEA30, 0xCEA34, 0xCEA38, 0xCEA40
NO_FLATS = 0xCEA98
QUEUED, ENTRIES = 0x154C48, 0x153C3C
SPAN_LIMIT = 0x10000
FACING, UPRIGHT = 0x154EDC, 0x154FD8
ROUTINES = (FACING, UPRIGHT, 0x154FD4, 0x1550BC, 0x1550C0)
DIVS = [0x12A68A, 0x12A6A0, 0x12A6B8, 0x1555A0, 0x1555C8]
TOP = emu.MEM_TOP


def divisions(e):
    import capstone
    from unicorn import UC_HOOK_CODE
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)
    md.detail = True
    for a in DIVS:
        if a in emu._SITES:
            continue
        ins = next(md.disasm(e.read(a, 8), a))
        assert ins.mnemonic in ('div', 'idiv'), hex(a)
        emu._SITES[a] = emu.Division(ins)
        e.uc.hook_add(UC_HOOK_CODE, e._division, begin=a, end=a)


def bounds(e):
    from unicorn import UC_HOOK_CODE
    from unicorn.x86_const import UC_X86_REG_ESP
    entry = [0]

    def at_entry(uc, a, s, _):
        entry[0] = uc.reg_read(UC_X86_REG_ESP)

    def tail(uc, a, s, _):
        # reached from the view's checks: three registers pushed, not the
        # flats' answer
        if uc.reg_read(UC_X86_REG_ESP) == entry[0] - 12:
            e.bounded = '%x' % a
            uc.emu_stop()

    def kind(uc, a, s, _):
        if e.u32(0x153C00 + 4 * e.reg('ebx')) not in ROUTINES:
            e.bounded = '%x' % a
            uc.emu_stop()
    e.uc.hook_add(UC_HOOK_CODE, at_entry, begin=0x12A608, end=0x12A608)
    e.uc.hook_add(UC_HOOK_CODE, tail, begin=0x12A6C3, end=0x12A6C3)
    e.uc.hook_add(UC_HOOK_CODE, kind, begin=0x155579, end=0x155579)
    bound.count(e, 0x12A661, SPAN_LIMIT, reset_at=0x12A608)


class Case:
    def __init__(self, e):
        self.e = e
        self.writes = []

    def w(self, a, v):
        v &= 0xFFFFFFFF
        self.e.w32(a, v)
        self.writes.append((a, v))


def sgn(r, bits):
    v = r.getrandbits(bits)
    return (v - (1 << bits) if r.random() < 0.5 else v) & 0xFFFFFFFF


def one(e, r, n, seed):
    for i, (a, k) in enumerate((HEADS, OUTS, RINGS, CLIPG, GLOBS, SPANS, FLATS)):
        e.write(a, bytes(fill(seed ^ (0x1111 * (i + 1)), k)))
    c = Case(e)
    # the view and the projection
    left, top = r.choice([(0, 0), (0, 0), (r.randrange(40), r.randrange(40))])
    right, bottom = r.choice([(0x140, 0xA0), (0x140, 0x92), (left + r.randrange(1, 0x140), top + r.randrange(1, 0xC0))])
    for i, v in enumerate((left, top, right, bottom)):
        c.w(VIEWR + 4 * i, v)
    c.w(CX, r.choice([0xA0, 0xA0, r.randrange(0x140)]))
    c.w(CY, r.choice([0x4D, 0x64, r.randrange(0xC8)]))
    c.w(SX, r.choice([0xA0, 0xA0, r.randrange(1, 0x200), 0, 1]))
    c.w(SY, r.choice([0xA0, 0x4D, r.randrange(1, 0x200), 0]))
    # the point: inside mostly, sometimes on or past an edge
    x, y = r.randrange(left, right), r.randrange(top, bottom)
    k = r.random()
    if k < 0.04:
        x = r.choice([left - 1, right, right - 1, left, 0xFFFFFFFF, 0x7FFFFFFF])
    elif k < 0.08:
        y = r.choice([top - 1, bottom, bottom - 1, top, 0x80000000])
    elif k < 0.1:
        x |= r.getrandbits(16) << 16  # the high half (12A608 keeps it)
    x &= 0xFFFFFFFF
    y &= 0xFFFFFFFF
    # the heading and frustum the corners' routines read
    import math
    a = r.uniform(-math.pi, math.pi)
    mtx = [math.cos(a), 0, -math.sin(a), 0, 1, 0, math.sin(a), 0, math.cos(a)]
    if r.random() < 0.2:
        mtx = [r.uniform(-1, 1) for _ in range(9)]
    for i, v in enumerate(mtx):
        c.w(HEADING + 4 * i, int(v * 0x40000000))
    c.w(NEAR, r.choice([0xA00, 0xA00, r.randrange(1, 0x2000)]))
    c.w(FAR, r.choice([0x60000, r.randrange(0x2000, 0x100000)]))
    # the flats
    c.w(NO_FLATS - 2, (e.u32(NO_FLATS - 2) & 0xFF00FFFF) | ((1 if r.random() < 0.08 else 0) << 16))
    nflats = r.choice([0, 0, 1, 1, 2, 3, 5])
    c.w(QUEUED, nflats)
    headers = []
    for i in range(1, nflats + 1):
        f = FLATS[0] + 0x100 * (i - 1)
        rec = FLATS[0] + 0xC00 + 0x20 * (i - 1)
        c.w(ENTRIES + 8 * i, r.getrandbits(32))
        c.w(ENTRIES + 8 * i + 4, f if r.random() < 0.97 else r.choice([TOP - 2, r.getrandbits(32)]))
        c.w(f, r.getrandbits(32))
        kind = r.choice([0, 1, 4, 5, 6, 7] * 4 + [2, 3, 8, 16, r.randrange(17, 32)])
        c.w(f + 0x14, (r.getrandbits(27) << 5) | kind)
        c.w(f + 0x44, (r.getrandbits(16) << 16) | r.choice([0x100, 0x80, r.randrange(0x10, 0x200), 0]))
        z = r.choice([r.randrange(0x800, 0x8000), r.randrange(0x100, 0x40000), r.randrange(0, 0x100)])
        # placed near the point's ray mostly
        sxv = e.u32(SX) or 1
        syv = e.u32(SY) or 1
        fx = ((x & 0xFFFF) - e.u32(CX)) * z // sxv if r.random() < 0.7 else r.randrange(-z - 1, z + 1)
        fy = (y - e.u32(CY)) * z // syv if r.random() < 0.7 else r.randrange(-z - 1, z + 1)
        c.w(f + 0x50, fx + sgn(r, 6))
        c.w(f + 0x54, fy + sgn(r, 6))
        c.w(f + 0x58, z)
        c.w(rec + 4, (r.randrange(1, 0x100) << 16) | r.randrange(1, 0x100))
        c.w(rec + 0xC, r.getrandbits(32))
        headers.append(rec if r.random() < 0.95 else r.choice([0, TOP - 3]))
    # the point's row: spans in order, then the sentinel
    if r.random() < 0.95 and (y & 0xFFFFFFFF) < 0x100:
        sentinel = SPANS[0]
        c.w(sentinel, sentinel)
        prev = HEADS[0] + 0x10 + 0x10 * y
        nsp = r.choice([0, 1, 2, 3, 4, 6])
        xs = sorted(r.sample(range(0, 0x150), min(2 * nsp, 0x150)))
        if r.random() < 0.3 and nsp:  # one covering the point
            xs[0], xs[1] = (x & 0xFFFF) - r.randrange(3), (x & 0xFFFF) + r.randrange(3)
            xs = sorted(xs)
        for i in range(nsp):
            s = SPANS[0] + 0x20 + 0x20 * i
            surf = SPANS[0] + 0x1000 + 0x80 * i
            c.w(prev, s)
            # +4 the right end, +6 the left (words)
            c.w(s + 4, ((xs[2 * i] & 0xFFFF) << 16) | (xs[2 * i + 1] & 0xFFFF))
            c.w(s + 8, r.choice([r.randrange(0x100, 0x100000), r.getrandbits(32), 0, 1]))
            c.w(s + 0xC, surf if r.random() < 0.97 else TOP - 0x40)
            c.w(surf + 0x5C, r.choice([0, sgn(r, 8), sgn(r, 16), r.getrandbits(32)]))
            prev = s
        if r.random() < 0.03 and nsp >= 2:
            c.w(prev, SPANS[0] + 0x20)  # a cycle
        else:
            c.w(prev, sentinel)
    run(e, r, n, seed, c, x, y, headers)


def run(e, r, n, seed, c, x, y, headers):
    log = []

    def header(m):
        i = len(log)
        v = headers[i] if i < len(headers) else 0
        log.append('h %x %x %x' % (m.reg('eax'), m.reg('edx'), v))
        m.set_reg('eax', v)
    e.stub(0x135DE4, header)
    try:
        out = '%x' % e.call(0x12A608, eax=x, edx=y, ebx=r.getrandbits(32), budget=20_000_000)
    except emu.Fault:
        out = 'fault'
    except emu.Bound:
        out = 'bound'
    digs = ' '.join('%08x' % fnv(e.read(*a)) for a in (OUTS, RINGS, CLIPG, GLOBS, SPANS, FLATS))
    print('%d %x | %x %x | %s | %s | %s | %s' % (
        n, seed, x, y, ' '.join('%x=%x' % (a, v) for a, v in c.writes), out, ' ; '.join(log) or '-', digs))


def aimed(e, r, n, seed):
    """The compares' edges, with an identity heading and the scales the
    flat's depth (so the point unprojected is the point and the corners
    are the flat's position less and plus 4 x the half sizes): the point
    on a corner's x or y or one inside; the flat's depth (+80h) >> 8 a
    power of two t with the low byte 80h (its rounding), against a span
    of gradient 0 whose depth gives exactly t; a view whose left and top
    are negative, the point and the spans negative (the signed compares
    and x's high half)."""
    for i, (a, k) in enumerate((HEADS, OUTS, RINGS, CLIPG, GLOBS, SPANS, FLATS)):
        e.write(a, bytes(fill(seed ^ (0x1111 * (i + 1)), k)))
    c = Case(e)
    neg = r.random() < 0.4
    left, top = (-r.randrange(1, 0x40), -r.randrange(1, 0x20)) if neg else (0, 0)
    for i, v in enumerate((left, top, 0x140, 0xA0)):
        c.w(VIEWR + 4 * i, v)
    t = 1 << r.randrange(6, 10)
    z = (t << 8) - 0x80 + r.choice([0, 0, r.randrange(-0x40, 0x40)])
    c.w(CX, 0)
    c.w(CY, 0)
    c.w(SX, z)
    c.w(SY, z)
    x = r.randrange(left, 0x40) if neg else r.randrange(0x10, 0x130)
    y = r.randrange(top, 0x10) if neg else r.randrange(0x10, 0x90)
    for i, v in enumerate([1, 0, 0, 0, 1, 0, 0, 0, 1]):
        c.w(HEADING + 4 * i, v * 0x40000000)
    c.w(NEAR, 0x100)
    c.w(FAR, 0x100000)
    c.w(NO_FLATS - 2, e.u32(NO_FLATS - 2) & 0xFF00FFFF)
    nflats = r.choice([1, 1, 0])
    c.w(QUEUED, nflats)
    headers = []
    if nflats:
        f, rec = FLATS[0], FLATS[0] + 0xC00
        c.w(ENTRIES + 8, 0)
        c.w(ENTRIES + 0xC, f)
        c.w(f, r.getrandbits(32))
        c.w(f + 0x14, 0)
        c.w(f + 0x44, 1)
        hw, hh = r.randrange(1, 8), r.randrange(1, 8)
        c.w(rec + 4, ((2 * hh) << 16) | (2 * hw))
        dx = r.choice([4 * hw, -4 * hw, 4 * hw - 1, 1 - 4 * hw, 0])
        dy = r.choice([4 * hh, -4 * hh, 4 * hh - 1, 1 - 4 * hh, 0])
        c.w(f + 0x50, x + dx)
        c.w(f + 0x54, y + dy)
        c.w(f + 0x58, z)
        headers.append(rec)
    sentinel = SPANS[0]
    c.w(sentinel, sentinel)
    head = (HEADS[0] + 0x10 + 0x10 * y) & 0xFFFFFFFF
    if r.random() < 0.85:
        s, surf = SPANS[0] + 0x20, SPANS[0] + 0x1000
        c.w(head, s)
        lo, hi = x - r.randrange(3), x + r.randrange(3)
        if r.random() < 0.3:
            lo, hi = x + 1, x + 2  # just right of the point
        c.w(s + 4, ((lo & 0xFFFF) << 16) | (hi & 0xFFFF))
        c.w(s + 8, (1 << 32) // t if r.random() < 0.8 else r.randrange(0x100, 0x100000))
        c.w(s + 0xC, surf)
        c.w(surf + 0x5C, 0 if r.random() < 0.7 else sgn(r, 8))
        c.w(s, sentinel)
    else:
        c.w(head, sentinel)
    run(e, r, n, seed, c, x & 0xFFFFFFFF, y & 0xFFFFFFFF, headers)


def main():
    e = emu.Emu(sys.argv[1])
    r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
    count = int(sys.argv[3]) if len(sys.argv) > 3 else 1500
    divisions(e)
    bounds(e)
    kinds = [e.u32(0x153C00 + 4 * k) for k in range(17)]
    assert kinds == [FACING] * 2 + [0x154FD4] * 2 + [UPRIGHT] * 4 + [0x1550BC] * 8 + [0x1550C0], kinds
    for n in range(count):
        leakcheck.case(e)
        one(e, r, n, r.getrandbits(32))
    # the aimed block on its own stream
    r = random.Random(r.getrandbits(32) ^ 0xA1)
    for n in range(count, count + count // 5):
        leakcheck.case(e)
        aimed(e, r, n, r.getrandbits(32))


main()
