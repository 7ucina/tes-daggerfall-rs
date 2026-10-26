"""XnGine's polygon pass (src/poly.rs, tests/poly.rs): the queue sort
15810E and the queue walk 12A7D0, the model polygon loop 1403AF with its
vertex step 1404FA, and 158420's projecting branch with the clipper
158678.

The session is a booted one with XnGine's init run (harness/xninit.py):
the drawer table 12A009 and the projections' patched immediates are the
original's. Each case restores it, then writes what it sets up through
W() - every such dword goes into the line (`a=v` pairs), so the test,
which boots without the init, writes the same - fills the digested
regions from the seed and runs the real span reset 12A4F0 (heads, width
in the line), as gen_spans does.

Kinds of line (field 0: case seed kind):
- s: the sort 15810E on N entries at 13F784 (EAX the array, EDX 0, EBX
  the last entry's offset); keys sorted, reversed, tied or random.
- q: the walk 12A7D0 with 140284 stubbed (logged 'o ESI EDI', the carry
  scripted: it stops the walk).
- m: a model through 1403AF: vertices, normals and polygons in the
  scratch, the per-object immediates (translation, matrix, eye
  direction, gradient factors, object) written as 140284 would, 135D00
  stubbed ('p EAX EDX EBX', answering a record whose +10h picks the
  drawer, or the carry).
- c: one polygon straight into 158420 with its view-space vertices and
  outcodes planted (EBX: BL the AND, BH the OR) - the clipper's edges.

Line: n seed kind [a] | heads width | writes | outcome (ok:carry, ok,
fault, hang) | calls | digests: heads, surfaces, the vertex arrays
CEAC0..D7AC0, the rings, the clipper's globals, the globals, the patched
code 140400..140540, the walker's code, scratch, top of memory, queue."""
import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import xninit  # noqa: E402
from fill import fill, fnv  # noqa: E402
from unicorn.x86_const import UC_X86_REG_EFLAGS  # noqa: E402

HEADS = (0xF39E0, 0x10000)
SURF = (0xDB320, 0x2000)
VERTS = (0xCEAC0, 0x9000)
RINGS = (0x158EA0, 0x400)
CLIPG = (0x158200, 0x14)
GLOB = [0x15B980, 0x15B984, 0xCEA60, 0xCEA64, 0xCEA4C]
PATCH = (0x140400, 0x140)
WALKER = (0x15B9C0, 0xE0)
SCRATCH = (0x3A0000, 0x10000)
TOP = (0x1FF0000, 0x10000)
QUEUE = (0x13F784, 0x400)
CLEAR = (0x140A28, 0x1808)
MODEL = 0x3A0000
MATRIX = 0x3A8000
RECS = 0x3A9000
THUNK = 0x3B0000

NEAR, FAR = 0xCEA20, 0xCEA24
IMMS = dict(vx=0x14051C, tx=0x14052D, ty=0x140533, tz=0x140539, mat=0x14053E,
            ex=0x14040B, ey=0x140412, ez=0x140419, gx=0x140446, gy=0x14044D,
            gz=0x140454, obj=0x140497)
PROJ_IMMS = [0x1405B4, 0x1405BC, 0x1405CC, 0x1405D4, 0x1584AD, 0x1584B5, 0x1584C3, 0x1584CB]


def s32(v):
    v &= 0xffffffff
    return v - (1 << 32) if v & 0x80000000 else v


def outcode(x, y, z, near, far):
    """The frustum outcode as 1404FA and the clippers compute it."""
    x, y, z, near, far = s32(x), s32(y), s32(z), s32(near), s32(far)
    c = 0x3f
    if not z < near:
        c ^= 0x10
    if not z > far:
        c ^= 0x20
    if not x > z:
        c ^= 2
    if not y > z:
        c ^= 4
    nz = s32(-z)
    if not x < nz:
        c ^= 1
    if not y < nz:
        c ^= 8
    return c


class Case:
    def __init__(self, e):
        self.e = e
        self.writes = []

    def w(self, a, v):
        v &= 0xffffffff
        self.e.w32(a, v)
        self.writes.append((a, v))


def main():
    seed0 = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 2000
    r = random.Random(seed0)
    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    xninit.init(e)
    proj = [e.u32(a) for a in PROJ_IMMS]
    drawers = [e.u32(0x12A009 + 4 * i) for i in range(16)]
    snap = dos.Snapshot(e, d)
    print('init %s | %s' % (' '.join('%x' % v for v in proj), ' '.join('%x' % v for v in drawers)))
    for n in range(count + 400 + 200):
        aim = 0 if n < count else 1 if n < count + 400 else 2
        if n == count:
            r = random.Random(seed0 * 1000 + 1)
        if n == count + 400:
            r = random.Random(seed0 * 1000 + 2)
        snap.restore()
        e.uc.ctl_flush_tb()
        seed = r.getrandbits(32)
        kind = r.choice('sqmmmmcc' if not aim else 'sqmmmmmccccc' if aim == 1 else 'qmmmmccc')
        one(e, r, n, seed, kind, proj, aim)


def prepare(e, c, seed, heads, width, proj, r, aim):
    e.write(HEADS[0], bytes(fill(seed, HEADS[1])))
    e.write(SURF[0], bytes(fill(seed ^ 0x77, SURF[1])))
    e.write(VERTS[0], bytes(fill(seed ^ 0x11, VERTS[1])))
    e.write(RINGS[0], bytes(fill(seed ^ 0x98, RINGS[1])))
    e.write(CLIPG[0], bytes(fill(seed ^ 0x55, CLIPG[1])))
    e.write(TOP[0], bytes(fill(seed ^ 0x3C3C3C3C, TOP[1])))
    e.write(SCRATCH[0], bytes(fill(seed ^ 0x5A5A5A5A, SCRATCH[1])))
    e.write(QUEUE[0], bytes(fill(seed ^ 0x66, QUEUE[1])))
    e.w32(0x142934, heads)
    e.w32(0x142948, width)
    e.w32(0x142930, 0x140)
    e.call(0x12a4f0, budget=1_000_000)
    for a, v in zip(PROJ_IMMS, proj):
        c.w(a, v)
    c.w(NEAR, r.choice([0xa00, 0xa00, 0xa00, r.randrange(1, 0x2000)]))
    c.w(FAR, r.choice([0x60000, 0x60000, r.randrange(0x2000, 0x100000)]))


TRACE_N = [None]


def trace(e):
    """POLY_TRACE=n: log the clipper's passes and loop heads (stderr)."""
    from unicorn import UC_HOOK_CODE
    left = [int(os.environ.get("POLY_TRACE_N", "400"))]

    def hook(uc, addr, size, _):
        if left[0] <= 0:
            return
        left[0] -= 1
        g = lambda r: e.reg(r)
        print('T %x esi=%x edi=%x ebx=%x ebp=%x src=%x dst=%x end=%x fl=%04x' % (
            addr, g('esi'), g('edi'), g('ebx'), g('ebp'), e.u32(0x158200), e.u32(0x158204),
            e.u32(0x158208), e.u32(0x158210) & 0xffff), file=sys.stderr)
    for a in (0x1587d4, 0x158800, 0x15880d, 0x158842, 0x15882b, 0x15849a, 0x158678):
        e.uc.hook_add(UC_HOOK_CODE, hook, begin=a, end=a)
    e.uc.ctl_flush_tb()


def one(e, r, n, seed, kind, proj, aim):
    TRACE_N[0] = n
    c = Case(e)
    # the projection always maps onto 320x200: a narrower view sends spans
    # past the row's width, round the sentinel for ever (hang lines)
    odd = r.random() < (0.3 if kind in 'sq' else 0.04)
    heads = r.randrange(1, 201) if odd else 200
    width = r.randrange(8, 0x141) if odd else 0x140
    prepare(e, c, seed, heads, width, proj, r, aim)
    log = []
    try:
        if kind == 's':
            out = sort_case(e, c, r)
        elif kind == 'q':
            out = queue_case(e, c, r, log, aim)
        elif kind == 'm':
            out = model_case(e, c, r, log, aim)
        else:
            out = clip_case(e, c, r, aim)
    except emu.Fault:
        out = 'fault'
    except emu.Hang:
        out = 'hang'
    except emu.Bound:
        out = 'bound'
    digs = ' '.join('%08x' % fnv(e.read(*a)) for a in (HEADS, SURF, VERTS, RINGS, CLIPG)) + ' %08x ' % fnv(
        b''.join(e.read(a, 4) for a in GLOB)) + ' '.join('%08x' % fnv(e.read(*a)) for a in (
            PATCH, WALKER, SCRATCH, TOP, QUEUE, CLEAR))
    print('%d %x %s%s | %x %x | %s | %s | %s | %s' % (
        n, seed, kind, ' a' if aim == 1 else ' b' if aim else '', heads, width,
        ' '.join('%x=%x' % (a, v) for a, v in c.writes) or '-', out, ' ; '.join(log) or '-', digs))


def carry(e):
    return e.uc.reg_read(UC_X86_REG_EFLAGS) & 1


def sort_case(e, c, r):
    k = r.choice([1, 2, 3, r.randrange(1, 9), r.randrange(1, 40), r.randrange(40, 128)])
    pat = r.choice(['rand', 'rand', 'ties', 'sorted', 'reversed', 'equal'])
    keys = [r.choice([r.getrandbits(32), r.randrange(-50, 50) & 0xffffffff]) for _ in range(k)]
    if r.random() < 0.3:
        # the signed compares' ends: 7FFFFFFFh, 80000000h, -1, 0
        keys = [r.choice([0x7fffffff, 0x80000000, 0xffffffff, 0, 1, keys[i]]) for i in range(k)]
        k = min(k, 128)
    if pat == 'ties':
        keys = [r.choice(keys[:3]) for _ in range(k)]
    elif pat == 'sorted':
        keys.sort(key=s32)
    elif pat == 'reversed':
        keys.sort(key=s32, reverse=True)
    elif pat == 'equal':
        keys = [keys[0]] * k
    for i, key in enumerate(keys):
        c.w(QUEUE[0] + 8 * i, key)
        c.w(QUEUE[0] + 8 * i + 4, r.getrandbits(32))
    c.writes.append((0, 8 * (k - 1)))      # the last entry's offset, for the test
    e.call(0x15810e, eax=QUEUE[0], edx=0, ebx=8 * (k - 1), budget=5_000_000)
    return 'ok'


def queue_case(e, c, r, log, aim=False):
    k = r.choice([0, 1, 2, r.randrange(1, 12), r.randrange(1, 40)])
    c.w(0x13F76C, r.choice([1, 1, 1, 0, 0xffffffff]) if aim != 2 else r.choice([2, 0x100, 1, 0]))
    c.w(0x13F780, QUEUE[0] + 8 * k)
    for i in range(k):
        c.w(QUEUE[0] + 8 * i, r.choice([r.getrandbits(32), r.randrange(-9, 9) & 0xffffffff]))
        c.w(QUEUE[0] + 8 * i + 4, r.getrandbits(32))
    # the carry on the stop-th call (an empty queue walks 2^29 entries:
    # always stopped within 50)
    stop = r.choice([None, None, r.randrange(1, 6)]) if k else r.randrange(1, 50)
    calls = [0]

    def obj(m):
        calls[0] += 1
        log.append('o %x %x' % (m.reg('esi'), m.reg('edi')))
        fl = m.uc.reg_read(UC_X86_REG_EFLAGS) & ~1
        m.uc.reg_write(UC_X86_REG_EFLAGS, fl | (1 if calls[0] == stop else 0))
    e.stub(0x140284, obj)
    c.writes.append((0, stop or 0))       # the stop, for the test
    e.call(0x12a7d0, budget=5_000_000)
    return 'ok'


def rotation(r):
    a, b, g = (r.uniform(-math.pi, math.pi) for _ in range(3))
    ca, sa, cb, sb, cg, sg = math.cos(a), math.sin(a), math.cos(b), math.sin(b), math.cos(g), math.sin(g)
    return [[cb * cg, -cb * sg, sb],
            [sa * sb * cg + ca * sg, -sa * sb * sg + ca * cg, -sa * cb],
            [-ca * sb * cg + sa * sg, ca * sb * sg + sa * cg, ca * cb]]


def model_case(e, c, r, log, aim):
    """A model of a few polygons placed in view space, as 140284 leaves
    the immediates; then 1403AF."""
    R = rotation(r) if r.random() < 0.8 else [[1, 0, 0], [0, 1, 0], [0, 0, 1]]
    scale = r.choice([1 << 28, 1 << 28, 1 << 27, 1 << 29])
    for i in range(3):
        for j in range(3):
            c.w(MATRIX + 4 * (3 * i + j), int(R[i][j] * scale) if r.random() > 0.02 else r.getrandbits(32))
    f = scale / float(1 << 28)
    near, far = s32(e.u32(NEAR)), s32(e.u32(FAR))
    # vertices: view-space points mostly in front of the camera, some
    # straddling the frustum's planes, some behind
    nv = r.choice([3, 4, 6, 8, r.randrange(3, 24)])
    view = []
    for _ in range(nv):
        z = r.choice([r.randrange(near + 1, near + 0x4000), r.randrange(near, min(far, near + 0x40000)),
                      r.randrange(-0x2000, near + 0x100), r.randrange(far - 0x1000, far + 0x4000), near, far])
        lim = max(abs(z), 1)
        x = r.choice([r.randrange(-lim, lim + 1), r.randrange(-2 * lim - 9, 2 * lim + 9), z, -z])
        y = r.choice([r.randrange(-lim, lim + 1), r.randrange(-2 * lim - 9, 2 * lim + 9), z, -z])
        view.append((x, y, z))
    tx, ty, tz = (r.choice([0, 0, r.randrange(-0x4000, 0x4000)]) for _ in range(3))
    c.w(IMMS['tx'], tx)
    c.w(IMMS['ty'], ty)
    c.w(IMMS['tz'], tz)
    c.w(IMMS['mat'], MATRIX)
    # model space: R^T (view / (4 f)) - T (view = R (model + T) x 4f / 4)
    model = []
    for (x, y, z) in view:
        v = [x / f, y / f, z / f]
        mv = [sum(R[k][i] * v[k] for k in range(3)) for i in range(3)]
        model.append((int(round(mv[0])) - tx, int(round(mv[1])) - ty, int(round(mv[2])) - tz))
    np_ = r.choice([1, 2, 3, r.randrange(1, 8)])
    polys = []
    for _ in range(np_):
        k = r.choice([3, 3, 4, r.randrange(3, min(nv, 12) + 1)])
        vs = r.sample(range(nv), min(k, nv))
        if aim and r.random() < 0.1:
            vs = vs[:1] * len(vs)         # degenerate: one vertex over again
        polys.append(vs)
    voff, noff = 0x40, 0x40 + 12 * nv
    poff = noff + 12 * np_
    nvert = r.choice([nv, nv, nv, r.randrange(0, 0x40)])
    if aim and r.random() < 0.15:
        # the flag clear's ends: 3FFh, 400h (the ret at 142228), more
        nvert = r.choice([0x3ff, 0x400, 0x401, 0x555, 0])
    c.w(MODEL + 4, nvert)
    c.w(MODEL + 8, np_)
    c.w(MODEL + 0x30, voff)
    c.w(MODEL + 0x34, noff)
    c.w(MODEL + 0x3C, poff)
    for i, (x, y, z) in enumerate(model):
        c.w(MODEL + voff + 12 * i, x)
        c.w(MODEL + voff + 12 * i + 4, y)
        c.w(MODEL + voff + 12 * i + 8, z)
    ex, ey, ez = (r.choice([r.randrange(-0x400, 0x400), r.randrange(-0x40, 0x40)]) for _ in range(3))
    c.w(IMMS['ex'], ex)
    c.w(IMMS['ey'], ey)
    c.w(IMMS['ez'], ez)
    for key in ('gx', 'gy', 'gz'):
        c.w(IMMS[key], r.choice([r.randrange(-0x10000, 0x10000), r.randrange(-0x100, 0x100), 0]))
    c.w(IMMS['obj'], r.getrandbits(32))
    high = aim == 2 and r.random() < 0.4
    stale = aim == 2 and not high and r.random() < 0.6
    if high:
        # vertex offsets with a high half (FFFF0000h + 12 i): the model's
        # vertices copied to match; the texture id's EAX keeps that half
        for i, (x, y, z) in enumerate(model):
            b = (MODEL + voff + 12 * i - 0x10000) & 0xffffffff
            c.w(b, x)
            c.w(b + 4, y)
            c.w(b + 8, z)
            # its flag word too (C4AC0 on: outside the filled regions, where
            # the init session's memory and the test's boot state differ)
            c.w((0xD4AC0 + 12 * i - 0x10000) & 0xffffffff, 0)
    if stale:
        # vertices already done this model with a stale outcode of 80h
        # (and some low bits): the AND test's high bit
        c.w(MODEL + 4, 0)
        for vi in range(nv):
            a_ = 0xD4AC0 + 12 * vi
            c.w(a_, 1 | ((0x80 | r.choice([0, 0, 0, 0x10, 0x02])) << 16))
    at = MODEL + poff
    for i, vs in enumerate(polys):
        nx, ny, nz = (r.choice([r.randrange(-0x4000, 0x4000), r.randrange(-0x40, 0x40)]) for _ in range(3))
        c.w(MODEL + noff + 12 * i, nx)
        c.w(MODEL + noff + 12 * i + 4, ny)
        c.w(MODEL + noff + 12 * i + 8, nz)
        facing = s32(nx * ex + ny * ey + nz * ez)
        dd = r.choice([-facing - r.randrange(1, 0x10000), -facing - r.randrange(1, 0x100),
                       -facing + r.randrange(0, 0x100), r.getrandbits(32)])
        if aim and r.random() < 0.3:
            # the backface test's edge: facing exactly 0, -1, 1; and a sum
            # that overflows (the jge reads the exact sum's sign)
            dd = r.choice([-facing, -facing - 1, -facing + 1, 0x7fffffff - facing + r.randrange(1, 9)])
        tex = r.randrange(0x10000)
        c.w(at, len(vs) | (r.getrandbits(8) << 8) | (tex << 16))
        c.w(at + 4, r.getrandbits(32))
        for j, vi in enumerate(vs):
            c.w(at + 8 + 8 * j, (12 * vi + (0xFFFF0000 if high else 0)) & 0xffffffff)
            c.w(at + 12 + 8 * j, r.getrandbits(32))
        c.w(at + 0x14, dd)
        at += 8 + 8 * len(vs)
    # the picture records: +10h a drawer index (x4); one stub answer each
    for i in range(4):
        c.w(RECS + 0x20 * i + 0x10, 4 * r.randrange(16))
    fail = r.random() < (0.05 if not aim else 0.15)
    if aim and r.random() < 0.25:
        # faults: the vertex array, the matrix or a picture record's drawer
        # index against or past the top of memory
        what = r.choice(['verts', 'matrix', 'drawer', 'normals'])
        if high and what == 'verts':
            what = 'matrix'     # the high half's vertices would sit below TOP
        if what == 'verts':
            c.w(MODEL + 0x30, 0x2000000 - MODEL - r.randrange(1, 24))
        elif what == 'matrix':
            c.w(IMMS['mat'], 0x2000000 - r.randrange(1, 36))
        elif what == 'drawer':
            for i in range(4):
                c.w(RECS + 0x20 * i + 0x10, 0x2000000 - 0x12A009 - r.randrange(0, 4))
        else:
            c.w(MODEL + 0x34, 0x2000000 - MODEL - r.randrange(1, 12))
    if aim and r.random() < 0.2:
        # a gradient whose division overflows (idiv's #DE: 0)
        for key in ('gx', 'gy', 'gz'):
            c.w(IMMS[key], r.choice([0x7fffffff, 0x40000000, -0x40000000]))

    def pic(m):
        log.append('p %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx')))
        fl = m.uc.reg_read(UC_X86_REG_EFLAGS) & ~1
        if fail and len(log) >= 2:
            m.uc.reg_write(UC_X86_REG_EFLAGS, fl | 1)
            return
        m.set_reg('eax', RECS + 0x20 * ((m.reg('edx') + m.reg('eax')) & 3))
        m.uc.reg_write(UC_X86_REG_EFLAGS, fl)
    e.stub(0x135d00, pic)
    c.writes.append((0, 1 if fail else 0))   # the picture stub's mode, for the test
    e.write(THUNK, b'\x8b\x35' + (THUNK + 0x10).to_bytes(4, 'little') + b'\xe9'
            + ((0x1403af - (THUNK + 11)) & 0xffffffff).to_bytes(4, 'little'))
    e.w32(THUNK + 0x10, MODEL)
    e.call(THUNK, budget=15_000_000)
    return 'ok:%d' % carry(e)


def clip_case(e, c, r, aim):
    """One polygon into 158420 with view-space vertices and outcodes
    planted; BH (the OR) not 0 sends it through the clipper."""
    near, far = s32(e.u32(NEAR)), s32(e.u32(FAR))
    k = r.choice([3, 3, 4, 5, r.randrange(3, 12), r.randrange(3, 40)])
    if aim and r.random() < 0.3:
        k = r.choice([14, 16, 20, 24, 28])
    offs = r.sample(range(0, 0x100), k)
    big = r.random() < 0.1
    codes = []
    for i, o in enumerate(offs):
        z = r.choice([r.randrange(near - 0x800, near + 0x2000), r.randrange(-0x4000, 0x4000), near, far,
                      r.randrange(far - 0x400, far + 0x400), r.randrange(near, far)])
        lim = max(abs(z), 1)
        x = r.choice([r.randrange(-2 * lim, 2 * lim + 1), z, -z, z + 1, -z - 1, r.randrange(-lim, lim + 1)])
        y = r.choice([r.randrange(-2 * lim, 2 * lim + 1), z, -z, z - 1, -z + 1, r.randrange(-lim, lim + 1)])
        if big:
            x, y, z = r.getrandbits(32), r.getrandbits(32), r.getrandbits(32)
        if aim:
            pick = r.random()
            if pick < 0.3:
                # exactly on a plane (or one off it)
                z = r.choice([near, far, near - 1, far + 1, r.randrange(near, far)])
                x = r.choice([z, -z, z + 1, -z - 1, x])
                y = r.choice([z, -z, z - 1, -z + 1, y])
            elif pick < 0.5:
                # round the frustum's corners: many crossings per polygon
                a_ = 6.283 * i / k
                z = r.choice([near + 0x40, (near + far) // 2, far - 0x40])
                x = int(z * 2.2 * math.cos(a_))
                y = int(z * 2.2 * math.sin(a_))
        a = 0xCEAC0 + 12 * o
        c.w(a, x)
        c.w(a + 4, y)
        c.w(a + 8, z)
        oc = outcode(x, y, z, near, far)
        if r.random() < 0.03:
            oc = r.getrandbits(8)            # a stale outcode
        codes.append(oc)
        c.w(0xD4AC0 + 12 * o, (e.u32(0xD4AC0 + 12 * o) & 0xff00ffff) | (oc << 16))
    if aim == 2 and r.random() < 0.5:
        # every vertex inside with a stale outcode 40h; BH says near (10h):
        # the pass keeps them all and the AND and OR are 40h
        for o in offs:
            c.w(0xD4AC0 + 12 * o, (e.u32(0xD4AC0 + 12 * o) & 0xff00ffff) | (0x40 << 16))
            z = r.randrange(near + 0x100, near + 0x4000)
            c.w(0xCEAC0 + 12 * o, r.randrange(-z // 2, z // 2))
            c.w(0xCEAC0 + 12 * o + 4, r.randrange(-z // 2, z // 2))
            c.w(0xCEAC0 + 12 * o + 8, z)
        codes = [0x40] * len(offs)
    andc, orc = 0xff, 0
    for oc in codes:
        andc &= oc
        orc |= oc
    if r.random() < 0.05:
        orc = r.getrandbits(8)
    if aim == 2:
        orc = r.choice([0x10, 0x10, 0x80, 0x90, orc])
    poly = 0x3A2000
    c.w(poly, k if r.random() > 0.03 else r.choice([0, 1, 2, 0x21]))
    for i, o in enumerate(offs):
        c.w(poly + 8 + 8 * i, 12 * o)
    s_ = e.u32(0xCEA64)
    grad = r.choice([0, r.randrange(-0x400, 0x400) & 0xffffffff])
    c.w(s_ + 0x5C, grad)
    c.w(0x15B980, grad)
    ebx = (orc << 8) | andc
    c.writes.append((0, ebx))
    e.write(THUNK + 0x20, b'\x8b\x35' + (THUNK + 0x30).to_bytes(4, 'little') + b'\xe9'
            + ((0x158420 - (THUNK + 0x2b)) & 0xffffffff).to_bytes(4, 'little'))
    e.w32(THUNK + 0x30, poly)
    # a ring that never meets its end runs the projection loop to the top
    # of memory (about 40M instructions): a fault, given the budget; the
    # span insert's endless lists spend it (a hang line)
    if os.environ.get('POLY_TRACE') == str(TRACE_N[0]):
        trace(e)
    e.call(THUNK + 0x20, ebx=ebx, budget=50_000_000)
    return 'ok:%d' % carry(e)


if __name__ == '__main__':
    main()
