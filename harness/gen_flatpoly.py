"""XnGine's flat drawer 154E20 (src/flatpoly.rs, tests/flatpoly.rs): one
queued flat from its picture through its corners (154EDC / 154FD8 by
kind), the clipper and projection 158360, the edge walk 1552A0 with its
gradients 1550E0, and each row's spans 155200 drawing the flat where it
is nearer through the real drawers (155610 first, then flatdraw.rs's).

The session is a booted one with what XnGine's init leaves for these
routines and nothing else: the walker's reciprocal tables 147980/148980
(as spans::reciprocals writes them) and gen_flatdraw's reciprocal table
for the drawers. Each case fills the digested regions from its seed, runs
the real span reset 12A4F0 (heads, width in the line), lays out the screen
rows (142950.. at 140h a row from SCREEN, as the test does) and writes
what it sets up through W() - every such dword goes into the line (`a=v`
pairs): the heading's columns, the immediates the view's set-up and the
init patch (1583AF.., 1550ED.., 155110.., 155367), the frustum and centre,
the flat (+0 picture, +14h kind, +44h scale, +4Ch frame, +50h.. position),
its picture record and frame header, the shade pointer by the record's
+0Ah, the lights and fog of 155610, and planted spans in the rows the flat
covers (+5Ch gradient on their surfaces). 135D00 is stubbed ('p EAX EDX
EBX', answering the record, or the carry when scripted: param 1).

Bounds (flatpoly.rs and flatdraw.rs stop at the same points): kinds 17-31
call the dword the flats queue holds there (153C44.., 0 in this session:
the original runs off through memory) - stopped at the call; 155200
going round a row for ever (a span past the sentinel's x on a narrow view)
is stopped at its ROW_LIMIT+1-th visit in one call (the count restarts at
each call from 155342); a kind-8 light's repeats in 155610 at the
REPEATS+1-th visit of 1556DB in one call.

Blocks: COUNT random cases, then COUNT / 4 aimed (own stream seed x 1000 +
1): stale rings (the `ret` kinds), kind 17-31, spans planted at the flat's
own depth (each of 155200's compares), narrow views, flipped (+14h bit
20h), tiny depths (the division's overflow), flats across the frustum's
planes, and rows past 7FFFh (EBP left by the corners or the clipper).

Then COUNT / 5 ties (own stream seed x 1000 + 2): a 'dense' or 'cover' case run
once to read, at the spans 155200 weighs by depth, the flat's depth there
(ECX) and x (EBX). In most rows one of them (any: the visits before it
don't read the depth it changes; its compare drawn evenly from the row's
kinds - inside the span's end or not, the span starting at, after or
before the flat) has its depth set so the compare is a tie (the span's
depth = ECX, or, where the span starts left of the flat, ECX less its
gradient times the distance), and the case runs again with those writes
added.

Line: n seed kind [a] | heads width | writes | outcome (ok:carry, fault,
bound, hang) | calls | digests: heads+pool, surfaces, the ring, the
clipper's globals, the flat page, the globals 154C40.., the patched code
1550E0..155400, 120288.., the screen, top of memory, the lights."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bound  # noqa: E402
import dos  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402
from unicorn.x86_const import UC_X86_REG_EFLAGS  # noqa: E402

HEADS = (0xF39E0, 0x10000)
SURF = (0xDB320, 0x2000)
RINGS = (0x158EA0, 0x400)
CLIPG = (0x158200, 0x14)
PAGE = (0x3A0000, 0xA000)       # the flat, its record and frame header, planted spans
GLOBS = (0x154C40, 0x50)
CODE = (0x1550E0, 0x320)
CORNER = (0x120288, 0xC)
SCREEN = (0x3B0000, 0x11000)
TOP = (0x1FE0000, 0x20000)
LIGHTS = (0x136540, 0x3A0)
FLAT = 0x3A0000
REC = 0x3A0100
PIC = 0x3A0200
SPANS = 0x3A0400
TRAMP = 0x3AF000
DENSE = 0x3A2000                # aim 'dense': rows of spans one to three pixels wide
TEX = 0x1D00000
SHADES = 0x1E00000
TABLE2 = 0x1E10000
RECIP = 0x1C00000
RECIP0 = 0x1054028
RECIP_SITES = [0x15762E, 0x15780E, 0x157B2E, 0x157E2E]
DIVS = [0x15510B, 0x1583A4, 0x155697]
ROW_LIMIT = 0x10000
REPEATS = 1 << 20
SENTINEL = 0xF39E0
HEADING = 0x154C61
PROJ = [0x1583AF, 0x1583B7, 0x1583C5, 0x1583CD]
GRAD = [0x1550ED, 0x1550F7]
VIEW_IMMS = [0x155110, 0x155120, 0x15512A, 0x15514C, 0x155163, 0x15516D]
NEAR, FAR, CENTRE = 0xCEA20, 0xCEA24, 0xCEA34
SHADE_PTRS = 0x136921
COUNT, LIMIT, FOG, FOG_START, FOG_SCALE = 0x13690D, 0x13691D, 0x14CC0C, 0x14CC10, 0x14CC14
FACING, UPRIGHT = 0x154EDC, 0x154FD8
# the kinds' routines: facing, upright and three bare `ret`s
ROUTINES = (FACING, UPRIGHT, 0x154FD4, 0x1550BC, 0x1550C0)


def setup(e):
    """The init's tables these routines read (the test writes the same)."""
    t = bytearray(0x40000)
    for i in range(1, 0x10000):
        t[4 * i:4 * i + 4] = (0x1000000 // i).to_bytes(4, 'little')
    t[0:4] = RECIP0.to_bytes(4, 'little')
    e.write(RECIP, bytes(t))
    for a in RECIP_SITES:
        e.w32(a, RECIP)
    a16, a32 = bytearray(0x1000), bytearray(0x1000)
    for i in range(0x400):
        x, y = (0, 0) if i == 0x3FF else (0xFFFF // max(i, 1), 0xFFFFFFFF // max(i, 1))
        a16[4 * i:4 * i + 4] = x.to_bytes(4, 'little')
        a32[4 * i:4 * i + 4] = y.to_bytes(4, 'little')
    e.write(0x147980, bytes(a16))
    e.write(0x148980, bytes(a32))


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
    """The port's stops (gen_poly's frames install the same): 154E81's
    call by kind when the table's dword (kinds 17-31: the flats queue's
    entries from 153C44, 0 when empty) is none of the five routines,
    before the call; 155200's visits per call from 155342; and 155610's
    kind-8 light repeats (flatdraw.rs REPEATS: the loop writes nothing,
    so its next visit of 1556DB is where the port stops)."""
    from unicorn import UC_HOOK_CODE

    def kind(uc, a, s, _):
        if e.u32(0x153C00 + 4 * e.reg('ebx')) not in ROUTINES:
            e.bounded = '%x' % a
            uc.emu_stop()
    e.uc.hook_add(UC_HOOK_CODE, kind, begin=0x154E81, end=0x154E81)
    bound.count(e, 0x155200, ROW_LIMIT, reset_at=0x155342)
    bound.count(e, 0x1556db, REPEATS, reset_at=0x155610)


class Case:
    def __init__(self, e):
        self.e = e
        self.writes = []

    def w(self, a, v):
        v &= 0xffffffff
        self.e.w32(a, v)
        self.writes.append((a, v))


def sgn(r, bits):
    v = r.getrandbits(bits)
    return (v - (1 << bits) if r.random() < 0.5 else v) & 0xFFFFFFFF


def prepare(e, seed, heads, width):
    e.write(HEADS[0], bytes(fill(seed, HEADS[1])))
    e.write(SURF[0], bytes(fill(seed ^ 0x77, SURF[1])))
    e.write(RINGS[0], bytes(fill(seed ^ 0x98, RINGS[1])))
    e.write(CLIPG[0], bytes(fill(seed ^ 0x55, CLIPG[1])))
    e.write(PAGE[0], bytes(fill(seed ^ 0x11, PAGE[1])))
    e.write(SCREEN[0], bytes(fill(seed ^ 0x5A5A5A5A, SCREEN[1])))
    e.write(TOP[0], bytes(fill(seed ^ 0x3C3C3C3C, TOP[1])))
    e.write(TEX, bytes(fill(seed ^ 0x77777777, 0x20000)))
    e.write(SHADES, bytes(fill(seed ^ 0x13131313, 0x10000)))
    e.write(TABLE2, bytes(fill(seed ^ 0x21212121, 0x10000)))
    e.write(LIGHTS[0], bytes(fill(seed ^ 0x35353535, LIGHTS[1])))
    e.w32(0x142934, heads)
    e.w32(0x142948, width)
    e.w32(0x142930, 0x140)
    e.call(0x12a4f0, budget=1_000_000)
    for i in range(200):
        e.w32(0x142950 + 4 * i, 0x140 * i)
    e.w32(0x143550, SCREEN[0] + 0x400)


def s32(v):
    v &= 0xffffffff
    return v - (1 << 32) if v >> 31 else v


def view(c, r, aim):
    """The heading's columns, the projection, gradients and frustum."""
    import math
    a = r.uniform(-math.pi, math.pi)
    sx, sy = r.choice([(1, 1), (1, 1), (r.uniform(0.5, 2), r.uniform(0.5, 2))])
    m = [math.cos(a) * sx, 0, -math.sin(a) * sx, 0, sy, 0, math.sin(a), 0, math.cos(a)]
    if r.random() < 0.3:
        m = [r.uniform(-1, 1) for _ in range(9)]
    for i, v in enumerate(m):
        c.w(HEADING + 4 * i, int(v * 0x40000000) if r.random() < 0.97 else r.getrandbits(32))
    proj = [0xA0, 0xA080, 0x4D, 0x4D80]
    if r.random() < 0.15:
        proj = [r.choice([0xA0, r.randrange(0x40, 0x200)]), r.choice([0xA080, r.randrange(0x20000)]),
                r.choice([0x4D, 0x64, r.randrange(0x20, 0x100)]), r.choice([0x4D80, 0x6480, r.randrange(0x10000)])]
    if aim == 'top':
        proj[3] = r.choice([0x7FFF00, 0x800000, 0xFFFF00, 0x7FFE80 + r.randrange(0x200)])
    for a, v in zip(PROJ, proj):
        c.w(a, v)
    for a in GRAD:
        c.w(a, r.choice([r.randrange(1, 0x800), sgn(r, 12), r.getrandbits(32)]))
    for a in VIEW_IMMS:
        c.w(a, r.choice([sgn(r, 30), sgn(r, 24), 0x40000000, 0, r.getrandbits(32)]))
    c.w(0x155367, r.choice([0x140, 0x140, 0x140, r.randrange(0x400)]))
    c.w(NEAR, r.choice([0xa00, 0xa00, 0xa00, r.randrange(1, 0x2000)]))
    c.w(FAR, r.choice([0x60000, 0x60000, r.randrange(0x2000, 0x100000)]))
    c.w(CENTRE, r.choice([0x4D, 0x64, r.randrange(200)]))


def flat(c, r, aim):
    """The flat, its record and frame header, its shade pointer and the
    set-up's scene. Returns the flat's z."""
    kind = r.choice([0, 1, 4, 5, 6, 7] * 6 + [2, 3, 8, 12, 16, r.randrange(17, 32)])
    if aim == 'ret':
        kind = r.choice([2, 3] + list(range(8, 17)))
    elif aim == 'zero':
        kind = r.randrange(17, 32)
    elif aim == 'dense':
        kind = r.choice([0, 1, 4, 5])
    hi = r.getrandbits(32) & ~0x1F
    if aim == 'flip' or r.random() < 0.2:
        hi |= 0x20
    elif r.random() < 0.7:
        hi &= ~0x20
    c.w(FLAT + 0x14, hi | kind)
    c.w(FLAT, r.getrandbits(32))
    c.w(FLAT + 0x4C, r.getrandbits(32))
    c.w(FLAT + 0x44, (r.getrandbits(16) << 16) | r.choice([r.randrange(0x10, 0x200)] * 4 + [r.randrange(0x100),
                                                              r.getrandbits(16), 0]))
    z = r.choice([r.randrange(0x1000, 0x8000), r.randrange(0x800, 0x40000), r.randrange(0x100, 0x60000)])
    if aim == 'div':
        z = r.choice([r.randrange(0, 0x101), 0x100, 0x101, 0])
    if aim == 'clip' or r.random() < 0.1:
        z = r.choice([r.randrange(0, 0x1000), r.randrange(0x50000, 0x80000), z])
    x = (s32(r.choice([r.randrange(-z, z + 1), r.randrange(-2 * z - 1, 2 * z + 1)])))
    y = (s32(r.choice([r.randrange(-z, z + 1), r.randrange(-2 * z - 1, 2 * z + 1)])))
    if aim == 'clip':
        x = r.choice([x, z, -z, z + r.randrange(-0x100, 0x100)])
    if aim == 'dense':
        # near the middle of the view and big: wide rows over the tiles
        z = r.randrange(0x2000, 0x8000)
        x, y = r.randrange(-z // 8, z // 8), r.randrange(-z // 8, z // 8)
    c.w(FLAT + 0x50, x)
    c.w(FLAT + 0x54, y)
    c.w(FLAT + 0x58, z)
    if r.random() < 0.02:
        for k in (0x50, 0x54, 0x58):
            c.w(FLAT + k, r.getrandbits(32))
    # the record: +0Ah the shade index, +0Ch the frame header
    k = r.randrange(0x40)
    c.w(REC + 8, (k << 16) | r.getrandbits(16))
    c.w(REC + 0xC, PIC if r.random() < 0.98 else r.choice([0x1FFFFF0, r.getrandbits(32)]))
    c.w(SHADE_PTRS + 4 * k, 0 if r.random() < 0.8 else TABLE2 + r.randrange(0xFF00))
    w = r.choice([r.randrange(1, 0x80), 0x40, 0x20, r.randrange(1, 0x200)] * 5 + [0])
    h = r.choice([r.randrange(1, 0x80), 0x40, 0x20, r.randrange(1, 0x200)] * 5 + [0])
    if aim == 'dense':
        w, h = r.randrange(0x40, 0x100), r.randrange(0x40, 0x100)
        c.w(FLAT + 0x44, 0x80 + r.randrange(0x100))
    c.w(PIC + 4, (h << 16) | w)
    # +0Eh the texels' offset from the header
    c.w(PIC + 0xE, TEX + r.randrange(0x1000) - PIC)
    c.w(PIC + 0x18, r.choice([0, 0, r.getrandbits(16), r.randrange(0x100)]) | (r.getrandbits(16) << 16))
    # 155610's scene: a few lights and the fog
    n = r.choice([0, 0, 1, 2, 3])
    c.w(COUNT, n)
    c.w(LIMIT, r.choice([0x7FFFFFFF, r.getrandbits(32), 0x186A0 + r.randrange(0x40000)]))
    for i in range(n):
        rec = LIGHTS[0] + 0x1D * i
        for o, v in ((0, x + sgn(r, 12)), (4, y + sgn(r, 12)), (8, z + sgn(r, 12)),
                     (0xC, r.randrange(0x100, 0x10000)), (0x14, r.getrandbits(32)), (0x18, r.choice([0, 4, 0xC, 8]))):
            c.w(rec + o, v)
    c.w(FOG_START, r.choice([0x7FFFFFFF, (z >> 8) - r.randrange(-0x10, 0x10), r.getrandbits(32)]))
    c.w(FOG_SCALE, r.choice([0, 1, 2, 4]))
    c.w(FOG, TABLE2 + 0x8000 + r.randrange(0x100))
    return z


def plant(e, c, r, z, aim, width):
    """Spans in some rows (sorted, disjoint), of surfaces whose +5Ch is
    their gradient; with aim 'cover' their depths about the flat's own;
    with 'dense' a dozen rows tiled with spans one to three pixels wide
    (every compare of 155200's meets its equal case, and a wide flat
    visits over 100 spans a row)."""
    depth = (1 << 40) // max(z, 1) if z > 0x100 else 0
    if aim == 'dense':
        surfs = [SURF[0] + 0x64 * i for i in range(4)]
        for s in surfs:
            c.w(s + 0x5C, r.choice([0, sgn(r, 4), sgn(r, 8)]))
        at = DENSE
        first = r.randrange(0x40, 0x58)
        for y in range(first, first + 12):
            prev, x = 0xF39F0 + 16 * y, 0
            while x < width and at < PAGE[0] + PAGE[1] - 0x10:
                n = min(r.choice([1, 1, 2, 3]), width - x)
                c.w(prev, at)
                c.w(at + 4, (x << 16) | (x + n))
                c.w(at + 8, depth + r.choice([0, 1, -1, sgn(r, 8), sgn(r, 16)]))
                c.w(at + 0xC, r.choice(surfs))
                prev, x, at = at, x + n, at + 0x10
            c.w(prev, SENTINEL)
        return
    rows = r.choice([0, 0, 4, 16, 60, 200]) if aim != 'cover' else r.choice([60, 120, 200])
    if aim not in ('cover',) and r.random() < 0.4:
        return
    at = SPANS
    surfs = [SURF[0] + 0x64 * i for i in range(4)]
    for s in surfs:
        c.w(s + 0x5C, r.choice([0, sgn(r, 8), sgn(r, 16), sgn(r, 24)]))
    first = r.randrange(0, 200)
    for y in range(first, min(200, first + rows)):
        if at > PAGE[0] + PAGE[1] - 0x40 or r.random() < 0.3:
            continue
        k = r.choice([1, 1, 2, 3])
        xs = sorted(r.sample(range(0, width + 1), min(2 * k, width + 1)))
        prev = 0xF39F0 + 16 * y
        for i in range(0, len(xs) - 1, 2):
            c.w(prev, at)
            c.w(at + 4, (xs[i] << 16) | xs[i + 1])
            d = depth + r.choice([0, 1, -1, sgn(r, 8), sgn(r, 16), sgn(r, 24)]) if aim == 'cover' else \
                r.choice([r.getrandbits(32), depth + sgn(r, 20), r.getrandbits(24)])
            c.w(at + 8, d)
            c.w(at + 0xC, r.choice(surfs))
            prev = at
            at += 0x10
        c.w(prev, SENTINEL)


def s16(v):
    v &= 0xFFFF
    return v - 0x10000 if v >> 15 else v


def ties(e, r, c, snap, seed, heads, width):
    """A dry run reading, at the spans 155200 weighs by depth, ECX and
    EBX; then the case again (restored, prepared, its writes replayed)
    with one such span a row set to tie (a span's change can't move the
    visits before it)."""
    from unicorn import UC_HOOK_CODE
    seen = {}
    row = [None]

    def at(uc, a, size, _):
        esi = e.reg('esi')
        if HEADS[0] <= esi < HEADS[0] + HEADS[1]:
            row[0] = esi                 # a row's head: a new call
        span = e.u32(esi)
        if row[0] is None or not PAGE[0] <= span < PAGE[0] + PAGE[1] - 0x10:
            return
        bx, bp = e.reg('ebx'), e.reg('ebp')
        if s16(e.u16(span + 4)) > s16(bx) and s16(bp) > s16(e.u16(span + 6)):
            # the compare it meets: inside the span's end or not, by
            # where the span starts against the flat (=, after, before)
            edx = (e.u16(span + 6) - bx) & 0xFFFFFFFF
            kind = (s16(bp) < s16(e.u16(span + 4)), 0 if edx == 0 else 1 if edx >> 31 == 0 else 2)
            seen.setdefault(row[0], {}).setdefault(kind, []).append((span, bx, e.reg('ecx')))
    e.stub(0x135d00, lambda m: (m.set_reg('eax', REC), m.uc.reg_write(
        UC_X86_REG_EFLAGS, m.uc.reg_read(UC_X86_REG_EFLAGS) & ~1)))
    h = e.uc.hook_add(UC_HOOK_CODE, at, begin=0x155200, end=0x155200)
    try:
        trampoline(e)
        e.call(TRAMP, eax=0, budget=20_000_000)
    except (emu.Fault, emu.Hang, emu.Bound):
        pass
    e.uc.hook_del(h)
    tie = []
    for k in sorted(seen):
        if r.random() < 0.25:
            continue
        span, bx, ecx = r.choice(seen[k][r.choice(sorted(seen[k]))])
        edx = (e.u16(span + 6) - bx) & 0xFFFFFFFF
        if edx and edx >> 31:
            grad = e.u32(e.u32(span + 0xC) + 0x5C)
            tie.append((span + 8, ecx - ((-edx) & 0xFFFFFFFF) * grad))
        else:
            tie.append((span + 8, ecx))
    snap.restore()
    e.uc.ctl_flush_tb()
    prepare(e, seed, heads, width)
    for a, v in c.writes:
        e.w32(a, v)
    for a, v in tie:
        c.w(a, v)


def trampoline(e):
    """EDI the flat: mov edi, FLAT; jmp 154E20."""
    e.write(TRAMP, bytes([0xBF]) + FLAT.to_bytes(4, 'little') + bytes([0xE9])
            + ((0x154e20 - (TRAMP + 10)) & 0xFFFFFFFF).to_bytes(4, 'little'))
    e.uc.ctl_flush_tb()


def one(e, r, n, seed, aim, snap=None):
    c = Case(e)
    narrow = aim == 'narrow' or r.random() < 0.03
    heads = r.randrange(1, 201) if r.random() < 0.03 else 200
    width = r.randrange(8, 0x140) if narrow else 0x140
    prepare(e, seed, heads, width)
    log = []
    shape = r.choice(['dense', 'cover']) if aim == 'tie' else aim
    view(c, r, shape)
    z = flat(c, r, shape)
    plant(e, c, r, z, shape, width)
    if aim == 'tie':
        ties(e, r, c, snap, seed, heads, width)
    if aim == 'ret' and r.random() < 0.5:
        # a stale ring that passes: the AND clear, corners inside
        c.w(CLIPG[0] + 0x10, (e.u32(CLIPG[0] + 0x10) & 0xFFFF0000) | r.choice([0, 0x1000, 0x0100]))
        for i in range(4):
            for k, v in enumerate((sgn(r, 12), sgn(r, 12), r.randrange(0x1000, 0x8000), 0)):
                c.w(RINGS[0] + 0x10 * i + 4 * k, v)
    fail = r.random() < 0.05
    calls = [0]

    def pic(m):
        calls[0] += 1
        log.append('p %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx')))
        fl = m.uc.reg_read(UC_X86_REG_EFLAGS) & ~1
        if fail:
            m.uc.reg_write(UC_X86_REG_EFLAGS, fl | 1)
            return
        m.set_reg('eax', REC)
        m.uc.reg_write(UC_X86_REG_EFLAGS, fl)
    e.stub(0x135d00, pic)
    c.writes.append((1, int(fail)))
    e.uc.ctl_flush_tb()
    try:
        # EDI the flat: through a trampoline (mov edi, FLAT; jmp 154E20)
        e.write(TRAMP, bytes([0xBF]) + FLAT.to_bytes(4, 'little') + bytes([0xE9])
                + ((0x154e20 - (TRAMP + 10)) & 0xFFFFFFFF).to_bytes(4, 'little'))
        e.uc.ctl_flush_tb()
        e.call(TRAMP, eax=r.getrandbits(32), budget=20_000_000)
        out = 'ok:%d' % (e.uc.reg_read(UC_X86_REG_EFLAGS) & 1)
    except emu.Fault:
        out = 'fault'
    except emu.Hang:
        out = 'hang'
    except emu.Bound:
        out = 'bound'
    if os.environ.get('FP_DUMP') == str(n):
        for a, k in (PAGE, GLOBS, CODE, CORNER, RINGS, SCREEN):
            print('D %x %s' % (a, e.read(a, k).hex()), file=sys.stderr)
    digs = ' '.join('%08x' % fnv(e.read(*a)) for a in (HEADS, SURF, RINGS, CLIPG, PAGE, GLOBS, CODE, CORNER,
                                                        SCREEN, TOP, LIGHTS))
    print('%d %x %s | %x %x | %s | %s | %s | %s' % (
        n, seed, aim or '-', heads, width, ' '.join('%x=%x' % (a, v) for a, v in c.writes) or '-', out,
        ' ; '.join(log) or '-', digs))


def main():
    seed0 = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 1500
    r = random.Random(seed0)
    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    setup(e)
    divisions(e)
    bounds(e)
    kinds = [e.u32(0x153C00 + 4 * k) for k in range(32)]
    assert kinds[:17] == [FACING] * 2 + [0x154FD4] * 2 + [UPRIGHT] * 4 + [0x1550BC] * 8 + [0x1550C0], kinds
    snap = dos.Snapshot(e, d)
    for n in range(count + count // 4 + count // 5):
        if n == count:
            r = random.Random(seed0 * 1000 + 1)
        if n == count + count // 4:
            r = random.Random(seed0 * 1000 + 2)
        aim = None
        snap.restore()
        e.uc.ctl_flush_tb()
        seed = r.getrandbits(32)
        if n >= count + count // 4:
            aim = 'tie'
        elif n >= count:
            aim = r.choice(['ret', 'zero', 'cover', 'cover', 'cover', 'narrow', 'flip', 'div', 'clip', 'clip',
                            'top', 'dense', 'dense', 'dense'])
        one(e, r, n, seed, aim, snap)


if __name__ == '__main__':
    main()
